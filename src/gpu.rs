//! Five compute passes. All inter-pass data stays in device-local buffers.
//! DXR geometry is immutable, with the moving orbits and ocean solved analytically.
use crate::{accel, camera, caps, mesh};
use std::{mem::ManuallyDrop, ptr};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D12::*,
            Dxgi::{Common::*, *},
        },
        System::Threading::*,
    },
};

pub struct Renderer {
    w: u32,
    h: u32,
    hdr_peak: f32,
    youtube: bool,
    debug: Option<ID3D12InfoQueue>,
    queue: ID3D12CommandQueue,
    list: ID3D12GraphicsCommandList7,
    alloc: ID3D12CommandAllocator,
    fence: ID3D12Fence,
    event: HANDLE,
    serial: u64,
    swap: Option<IDXGISwapChain3>,
    root: ID3D12RootSignature,
    pipelines: Vec<ID3D12PipelineState>,
    scene: accel::SceneAs,
    surfaces: ID3D12Resource,
    buffers: Vec<ID3D12Resource>,
    readback: ID3D12Resource,
    timestamps: ID3D12QueryHeap,
    ticks: ID3D12Resource,
    freq: f64,
    last: Option<f32>,
    frame: u32,
}

unsafe fn buffer(
    dev: &ID3D12Device,
    n: u64,
    heap: D3D12_HEAP_TYPE,
    uav: bool,
) -> Result<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: n,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: if uav {
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS
        } else {
            D3D12_RESOURCE_FLAG_NONE
        },
        ..Default::default()
    };
    let props = D3D12_HEAP_PROPERTIES {
        Type: heap,
        CreationNodeMask: 1,
        VisibleNodeMask: 1,
        ..Default::default()
    };
    let state = match heap {
        D3D12_HEAP_TYPE_READBACK => D3D12_RESOURCE_STATE_COPY_DEST,
        D3D12_HEAP_TYPE_UPLOAD => D3D12_RESOURCE_STATE_GENERIC_READ,
        _ => D3D12_RESOURCE_STATE_COMMON,
    };
    let mut res = None;
    dev.CreateCommittedResource(&props, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut res)?;
    Ok(res.unwrap())
}

unsafe fn sync(
    list: &ID3D12GraphicsCommandList7,
    before: D3D12_BARRIER_SYNC,
    after: D3D12_BARRIER_SYNC,
    src: D3D12_BARRIER_ACCESS,
    dst: D3D12_BARRIER_ACCESS,
) {
    let item = D3D12_GLOBAL_BARRIER {
        SyncBefore: before,
        SyncAfter: after,
        AccessBefore: src,
        AccessAfter: dst,
    };
    list.Barrier(&[D3D12_BARRIER_GROUP {
        Type: D3D12_BARRIER_TYPE_GLOBAL,
        NumBarriers: 1,
        Anonymous: D3D12_BARRIER_GROUP_0 {
            pGlobalBarriers: &item,
        },
    }])
}
unsafe fn swap_barrier(list: &ID3D12GraphicsCommandList7, tex: &ID3D12Resource, into_copy: bool) {
    let a = (
        D3D12_BARRIER_SYNC_NONE,
        D3D12_BARRIER_ACCESS_NO_ACCESS,
        D3D12_BARRIER_LAYOUT_PRESENT,
    );
    let b = (
        D3D12_BARRIER_SYNC_COPY,
        D3D12_BARRIER_ACCESS_COPY_DEST,
        D3D12_BARRIER_LAYOUT_COPY_DEST,
    );
    let (s, e) = if into_copy { (a, b) } else { (b, a) };
    let mut item = D3D12_TEXTURE_BARRIER {
        SyncBefore: s.0,
        SyncAfter: e.0,
        AccessBefore: s.1,
        AccessAfter: e.1,
        LayoutBefore: s.2,
        LayoutAfter: e.2,
        pResource: ManuallyDrop::new(Some(tex.clone())),
        Subresources: D3D12_BARRIER_SUBRESOURCE_RANGE {
            IndexOrFirstMipLevel: u32::MAX,
            ..Default::default()
        },
        Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
    };
    list.Barrier(&[D3D12_BARRIER_GROUP {
        Type: D3D12_BARRIER_TYPE_TEXTURE,
        NumBarriers: 1,
        Anonymous: D3D12_BARRIER_GROUP_0 {
            pTextureBarriers: &item,
        },
    }]);
    ManuallyDrop::drop(&mut item.pResource);
}

impl Renderer {
    pub unsafe fn new(
        w: u32,
        h: u32,
        hwnd: Option<HWND>,
        hdr: Option<bool>,
        debug_mode: bool,
    ) -> Result<Self> {
        if debug_mode {
            let mut debug = None;
            D3D12GetDebugInterface::<ID3D12Debug>(&mut debug)?;
            debug.unwrap().EnableDebugLayer();
        }
        let (factory, dev, report) = caps::open()?;
        let debug = if debug_mode {
            Some(dev.cast::<ID3D12InfoQueue>()?)
        } else {
            None
        };
        println!("{report}");
        let queue: ID3D12CommandQueue =
            dev.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC::default())?;
        let freq = queue.GetTimestampFrequency()? as f64;
        let mut timestamps = None;
        dev.CreateQueryHeap(
            &D3D12_QUERY_HEAP_DESC {
                Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP,
                Count: 2,
                NodeMask: 0,
            },
            &mut timestamps,
        )?;
        let timestamps = timestamps.unwrap();
        let ticks = buffer(&dev, 16, D3D12_HEAP_TYPE_READBACK, false)?;
        let mut hdr_peak = 0.;
        let swap = if let Some(hwnd) = hwnd {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: if hdr == Some(false) {
                    DXGI_FORMAT_R8G8B8A8_UNORM
                } else {
                    DXGI_FORMAT_R16G16B16A16_FLOAT
                },
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 3,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                ..Default::default()
            };
            let chain = factory.CreateSwapChainForHwnd(&queue, hwnd, &desc, None, None)?;
            factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)?;
            let chain: IDXGISwapChain3 = chain.cast()?;
            let monitor = chain
                .GetContainingOutput()?
                .cast::<IDXGIOutput6>()?
                .GetDesc1()?;
            println!(
                "Display {} | {} bpc | DXGI color space {} | peak {:.1} nits",
                String::from_utf16_lossy(&monitor.DeviceName).trim_end_matches('\0'),
                monitor.BitsPerColor,
                monitor.ColorSpace.0,
                monitor.MaxLuminance
            );
            let active = monitor.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
            let color = DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709;
            if hdr.unwrap_or(active) && chain.CheckColorSpaceSupport(color)? & 1 != 0 {
                chain.SetColorSpace1(color)?;
                hdr_peak = if monitor.MaxLuminance >= 250. {
                    monitor.MaxLuminance.min(2000.)
                } else {
                    800.
                };
            } else if hdr != Some(false) {
                chain.ResizeBuffers(
                    3,
                    w,
                    h,
                    DXGI_FORMAT_R8G8B8A8_UNORM,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )?;
            }
            Some(chain)
        } else {
            if hdr == Some(true) {
                hdr_peak = 1000.;
            }
            None
        };
        if hdr_peak > 0. {
            println!("Output: FP16 scRGB | peak {hdr_peak} nits");
        } else {
            println!("Output: SDR sRGB");
        }
        let alloc = dev.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList7 =
            dev.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None)?;
        let fence = dev.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        let code: [&[u8]; 5] = [
            include_bytes!(concat!(env!("OUT_DIR"), "/trace.dxil")),
            include_bytes!(concat!(env!("OUT_DIR"), "/fog.dxil")),
            include_bytes!(concat!(env!("OUT_DIR"), "/resolve.dxil")),
            include_bytes!(concat!(env!("OUT_DIR"), "/blur.dxil")),
            include_bytes!(concat!(env!("OUT_DIR"), "/finish.dxil")),
        ];
        let root: ID3D12RootSignature = dev.CreateRootSignature(0, code[0])?;
        let mut pipelines = Vec::new();
        for shader in code {
            let mut pso = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: ManuallyDrop::new(Some(root.clone())),
                CS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: shader.as_ptr().cast(),
                    BytecodeLength: shader.len(),
                },
                ..Default::default()
            };
            let p = dev.CreateComputePipelineState(&pso);
            ManuallyDrop::drop(&mut pso.pRootSignature);
            pipelines.push(p?);
        }
        let m = mesh::generate();
        println!("{} triangles | {w} x {h}", m.surfaces.len());
        let scene = accel::build(&dev, &list, &m.vertices)?;
        let size = m.surfaces.len() as u64 * 16;
        let upload = buffer(&dev, size, D3D12_HEAP_TYPE_UPLOAD, false)?;
        let mut ptr = ptr::null_mut();
        upload.Map(0, Some(&D3D12_RANGE::default()), Some(&mut ptr))?;
        ptr::copy_nonoverlapping(m.surfaces.as_ptr(), ptr.cast(), m.surfaces.len());
        upload.Unmap(0, None);
        let surfaces = buffer(&dev, size, D3D12_HEAP_TYPE_DEFAULT, false)?;
        list.CopyBufferRegion(&surfaces, 0, &upload, 0, size);
        list.Close()?;
        let pixels = w as u64 * h as u64;
        let small = w.div_ceil(4) as u64 * h.div_ceil(4) as u64;
        let mut buffers = Vec::new();
        for bytes in [
            pixels * 8,
            pixels * 8,
            pixels * 8,
            small * 8,
            small * 8,
            pixels * if hdr_peak > 0. { 8 } else { 4 },
        ] {
            buffers.push(buffer(&dev, bytes, D3D12_HEAP_TYPE_DEFAULT, true)?);
        }
        let readback = buffer(
            &dev,
            pixels * if hdr_peak > 0. { 8 } else { 4 },
            D3D12_HEAP_TYPE_READBACK,
            false,
        )?;
        let event = CreateEventW(None, false, false, None)?;
        let mut r = Self {
            w,
            h,
            hdr_peak,
            youtube: false,
            debug,
            queue,
            list,
            alloc,
            fence,
            event,
            serial: 0,
            swap,
            root,
            pipelines,
            scene,
            surfaces,
            buffers,
            readback,
            timestamps,
            ticks,
            freq,
            last: None,
            frame: 0,
        };
        r.submit(false)?;
        r.scene.release_build_buffers();
        Ok(r)
    }

    unsafe fn submit(&mut self, present: bool) -> Result<()> {
        self.queue.ExecuteCommandLists(&[Some(self.list.cast()?)]);
        if present {
            if let Some(chain) = &self.swap {
                chain.Present(1, DXGI_PRESENT(0)).ok()?;
            }
        }
        self.drain()
    }
    // DXGI queues its own work on the direct queue during Present. Fence that
    // work too, so neither the back buffers nor the allocator are retired early.
    unsafe fn drain(&mut self) -> Result<()> {
        self.serial += 1;
        self.queue.Signal(&self.fence, self.serial)?;
        if self.fence.GetCompletedValue() < self.serial {
            self.fence.SetEventOnCompletion(self.serial, self.event)?;
            if WaitForSingleObject(self.event, 30000) != WAIT_OBJECT_0 {
                return Err(Error::new(E_FAIL, "GPU fence timeout"));
            }
        }
        if self.fence.GetCompletedValue() == u64::MAX {
            return Err(Error::new(E_FAIL, "D3D12 device removed"));
        }
        Ok(())
    }
    unsafe fn present_copy(&self, chain: &IDXGISwapChain3) -> Result<()> {
        let (format, pitch) = if self.hdr_peak > 0. {
            (DXGI_FORMAT_R16G16B16A16_FLOAT, self.w * 8)
        } else {
            (DXGI_FORMAT_R8G8B8A8_UNORM, self.w * 4)
        };
        let tex: ID3D12Resource = chain.GetBuffer(chain.GetCurrentBackBufferIndex())?;
        swap_barrier(&self.list, &tex, true);
        let mut dst = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(tex.clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: 0,
            },
        };
        let mut src = D3D12_TEXTURE_COPY_LOCATION {
            pResource: ManuallyDrop::new(Some(self.buffers[5].clone())),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: format,
                        Width: self.w,
                        Height: self.h,
                        Depth: 1,
                        RowPitch: pitch,
                    },
                },
            },
        };
        self.list.CopyTextureRegion(&dst, 0, 0, 0, &src, None);
        ManuallyDrop::drop(&mut src.pResource);
        ManuallyDrop::drop(&mut dst.pResource);
        swap_barrier(&self.list, &tex, false);
        Ok(())
    }

    pub fn enable_pq_export(&mut self) {
        assert!(self.swap.is_none() && self.hdr_peak == 1000. && self.w == 3840 && self.h == 2160);
        self.youtube = true;
    }
    fn image_bytes(&self) -> usize {
        self.w as usize
            * self.h as usize
            * if self.youtube {
                3
            } else if self.hdr_peak > 0. {
                8
            } else {
                4
            }
    }
    /// Read the actual packed pixels submitted to DXGI. Verify that the FP16 path
    /// has finite RGB values, correct alpha and super-white highlights.
    pub unsafe fn check_output(&mut self, t: f32) -> Result<()> {
        let hdr = self.hdr_peak > 0.;
        let mut data = vec![0u8; self.w as usize * self.h as usize * if hdr { 8 } else { 4 }];
        let ms = self.draw(t, Some(&mut data))?;
        let mut bright = 0usize;
        let mut peak = 0u16;
        if hdr {
            for p in data.as_chunks::<8>().0 {
                let u = |k| u16::from_le_bytes([p[k], p[k + 1]]);
                let v = u(0).max(u(2)).max(u(4));
                if v >= 0x7c00 || u(6) != 0x3c00 {
                    return Err(Error::new(E_FAIL, "Invalid scRGB readback"));
                }
                peak = peak.max(v);
                bright += usize::from(v > 0x3c00);
            }
            let max_nits =
                80. * (1. + f32::from(peak & 1023) / 1024.) * 2f32.powi(i32::from(peak >> 10) - 15);
            println!(
                "{t:.2}s scRGB peak {max_nits:.1} nits, {bright} pixels > 80 nits, {ms:.2} GPU ms"
            );
        } else {
            bright = data
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0] > 200 || p[1] > 200 || p[2] > 200)
                .count();
            println!("{t:.2}s SDR bright pixels {bright}, {ms:.2} GPU ms");
        }
        if bright == 0 {
            return Err(Error::new(E_FAIL, "No highlights in frame"));
        }
        Ok(())
    }
    /// Returns GPU milliseconds for the complete compute pipeline (copy excluded).
    pub unsafe fn draw(&mut self, time: f32, output: Option<&mut [u8]>) -> Result<f64> {
        let mut c = camera::constants(self.w, self.h, time, self.last, self.frame);
        c[28] = self.hdr_peak;
        c[29] = if self.youtube { 1. } else { 0. };
        let list = &self.list;
        self.alloc.Reset()?;
        list.Reset(&self.alloc, None)?;
        list.EndQuery(&self.timestamps, D3D12_QUERY_TYPE_TIMESTAMP, 0);
        list.SetComputeRootSignature(&self.root);
        list.SetComputeRoot32BitConstants(0, c.len() as _, c.as_ptr().cast(), 0);
        list.SetComputeRootShaderResourceView(1, self.scene.address());
        list.SetComputeRootShaderResourceView(2, self.surfaces.GetGPUVirtualAddress());
        for (i, b) in self.buffers.iter().enumerate() {
            list.SetComputeRootUnorderedAccessView(3 + i as u32, b.GetGPUVirtualAddress());
        }
        let cs = D3D12_BARRIER_SYNC_COMPUTE_SHADING;
        let ua = D3D12_BARRIER_ACCESS_UNORDERED_ACCESS;
        for (i, p) in self.pipelines.iter().enumerate() {
            let group = if i == 1 || i == 3 { 32 } else { 8 };
            list.SetPipelineState(p);
            list.Dispatch(self.w.div_ceil(group), self.h.div_ceil(group), 1);
            if i < 4 {
                sync(list, cs, cs, ua, ua);
            }
        }
        list.EndQuery(&self.timestamps, D3D12_QUERY_TYPE_TIMESTAMP, 1);
        list.ResolveQueryData(
            &self.timestamps,
            D3D12_QUERY_TYPE_TIMESTAMP,
            0,
            2,
            &self.ticks,
            0,
        );
        if output.is_some() || self.swap.is_some() {
            sync(
                list,
                cs,
                D3D12_BARRIER_SYNC_COPY,
                ua,
                D3D12_BARRIER_ACCESS_COPY_SOURCE,
            );
            if output.is_some() {
                list.CopyBufferRegion(
                    &self.readback,
                    0,
                    &self.buffers[5],
                    0,
                    self.image_bytes() as u64,
                );
            }
            if let Some(chain) = &self.swap {
                self.present_copy(chain)?;
            }
        }
        list.Close()?;
        self.submit(true)?;
        if let Some(queue) = &self.debug {
            let mut errors = 0;
            for index in 0..queue.GetNumStoredMessages() {
                let mut len = 0;
                queue.GetMessage(index, None, &mut len)?;
                let mut data = vec![0u64; len.div_ceil(8)];
                let msg = data.as_mut_ptr().cast::<D3D12_MESSAGE>();
                queue.GetMessage(index, Some(msg), &mut len)?;
                let msg = &*msg;
                let bytes = std::slice::from_raw_parts(msg.pDescription, msg.DescriptionByteLength);
                eprintln!(
                    "D3D12 [{}]: {}",
                    msg.ID.0,
                    String::from_utf8_lossy(bytes).trim_end_matches('\0')
                );
                if msg.Severity.0 <= D3D12_MESSAGE_SEVERITY_ERROR.0 {
                    errors += 1;
                }
            }
            queue.ClearStoredMessages();
            if errors != 0 {
                return Err(Error::new(E_FAIL, "D3D12 validation errors"));
            }
        }
        if let Some(bytes) = output {
            assert_eq!(bytes.len(), self.image_bytes());
            let mut p = ptr::null_mut();
            self.readback.Map(0, None, Some(&mut p))?;
            ptr::copy_nonoverlapping(p.cast(), bytes.as_mut_ptr(), bytes.len());
            self.readback.Unmap(0, Some(&D3D12_RANGE::default()));
        }
        self.buffers.swap(1, 2);
        self.frame += 1;
        self.last = Some(time);
        let mut p = ptr::null_mut();
        self.ticks.Map(0, None, Some(&mut p))?;
        let pair = ptr::read(p.cast::<[u64; 2]>());
        self.ticks.Unmap(0, Some(&D3D12_RANGE::default()));
        Ok((pair[1] - pair[0]) as f64 * 1000. / self.freq)
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.drain();
            drop(self.swap.take());
            let _ = CloseHandle(self.event);
        }
    }
}
