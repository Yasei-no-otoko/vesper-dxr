//! Static DXR scene. PrimitiveIndex follows the input triangle order.
use std::mem::{ManuallyDrop, size_of, size_of_val};
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        Graphics::{Direct3D12::*, Dxgi::Common::*},
    },
    core::{Error, Interface, Result},
};

pub struct SceneAs {
    tlas: ID3D12Resource,
    // The TLAS contains a GPU address and does not retain the BLAS itself.
    _blas: ID3D12Resource,
    temporary: Option<[ID3D12Resource; 3]>,
}

impl SceneAs {
    pub fn address(&self) -> u64 {
        unsafe { self.tlas.GetGPUVirtualAddress() }
    }

    /// Call only after the build submission's fence completes.
    pub fn release_build_buffers(&mut self) {
        self.temporary = None;
    }
}

fn buffer(
    device: &ID3D12Device,
    bytes: u64,
    state: D3D12_RESOURCE_STATES,
) -> Result<ID3D12Resource> {
    let upload = state == D3D12_RESOURCE_STATE_GENERIC_READ;
    let heap = D3D12_HEAP_PROPERTIES {
        Type: if upload {
            D3D12_HEAP_TYPE_UPLOAD
        } else {
            D3D12_HEAP_TYPE_DEFAULT
        },
        CreationNodeMask: 1,
        VisibleNodeMask: 1,
        ..Default::default()
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: if upload {
            D3D12_RESOURCE_FLAG_NONE
        } else {
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS
        },
        ..Default::default()
    };
    let mut resource = None;
    unsafe {
        device.CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            state,
            None,
            &mut resource,
        )?;
    }
    resource.ok_or_else(|| Error::new(E_FAIL, "DXR buffer creation returned no resource"))
}

fn upload<T: Copy>(device: &ID3D12Device, data: &[T]) -> Result<ID3D12Resource> {
    let bytes = size_of_val(data);
    let buffer = buffer(device, bytes as u64, D3D12_RESOURCE_STATE_GENERIC_READ)?;
    unsafe {
        let mut dest = std::ptr::null_mut();
        buffer.Map(0, Some(&D3D12_RANGE::default()), Some(&mut dest))?;
        std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), dest.cast::<u8>(), bytes);
        buffer.Unmap(0, None);
    }
    Ok(buffer)
}

fn allocate_as(
    device: &ID3D12Device5,
    inputs: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS,
) -> Result<(ID3D12Resource, u64)> {
    let mut info = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO::default();
    unsafe { device.GetRaytracingAccelerationStructurePrebuildInfo(inputs, &mut info) };
    if info.ResultDataMaxSizeInBytes == 0 {
        return Err(Error::new(E_FAIL, "DXR prebuild returned an invalid size"));
    }
    // Whole committed buffers are already aligned to the AS address requirement.
    let storage = buffer(
        device,
        info.ResultDataMaxSizeInBytes,
        D3D12_RESOURCE_STATE_RAYTRACING_ACCELERATION_STRUCTURE,
    )?;
    Ok((storage, info.ScratchDataSizeInBytes))
}

/// Record both AS builds into an open direct or compute list.
///
/// # Safety
/// The list must belong to this DXR-capable device. Retain the returned scene
/// until its last GPU use, including every ray query which uses its address.
pub unsafe fn build(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    vertices: &[[f32; 3]],
) -> Result<SceneAs> {
    if vertices.is_empty()
        || !vertices.len().is_multiple_of(3)
        || vertices.len() / 3
            > D3D12_RAYTRACING_MAX_PRIMITIVES_PER_BOTTOM_LEVEL_ACCELERATION_STRUCTURE as usize
    {
        return Err(Error::new(E_INVALIDARG, "Invalid DXR triangle count"));
    }
    let device: ID3D12Device5 = device.cast()?;
    let list: ID3D12GraphicsCommandList4 = list.cast()?;
    let positions = upload(&device, vertices)?;
    let geometry = D3D12_RAYTRACING_GEOMETRY_DESC {
        Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,
        Flags: D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE,
        Anonymous: D3D12_RAYTRACING_GEOMETRY_DESC_0 {
            Triangles: D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC {
                VertexFormat: DXGI_FORMAT_R32G32B32_FLOAT,
                VertexCount: vertices.len() as u32,
                VertexBuffer: D3D12_GPU_VIRTUAL_ADDRESS_AND_STRIDE {
                    StartAddress: unsafe { positions.GetGPUVirtualAddress() },
                    StrideInBytes: size_of::<[f32; 3]>() as u64,
                },
                ..Default::default()
            },
        },
    };
    let bottom = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
        Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL,
        Flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE,
        NumDescs: 1,
        DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
        Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 {
            pGeometryDescs: &geometry,
        },
    };
    let (blas, blas_scratch) = allocate_as(&device, &bottom)?;
    let instance = D3D12_RAYTRACING_INSTANCE_DESC {
        Transform: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.],
        // InstanceID and hit-group offset occupy the low 24 bits of each word.
        _bitfield1: 0xff << 24,
        _bitfield2: (D3D12_RAYTRACING_INSTANCE_FLAG_TRIANGLE_CULL_DISABLE.0 as u32) << 24,
        AccelerationStructure: unsafe { blas.GetGPUVirtualAddress() },
    };
    let instances = upload(&device, &[instance])?;
    let top = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
        Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL,
        Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 {
            InstanceDescs: unsafe { instances.GetGPUVirtualAddress() },
        },
        ..bottom
    };
    let (tlas, tlas_scratch) = allocate_as(&device, &top)?;
    // A default-heap buffer in COMMON promotes to UAV on first GPU access.
    let scratch = buffer(
        &device,
        blas_scratch.max(tlas_scratch).max(256),
        D3D12_RESOURCE_STATE_COMMON,
    )?;
    // A global UAV barrier orders both the AS result and reuse of the same
    // scratch buffer. No cloned COM references are stored in the union.
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                pResource: ManuallyDrop::new(None),
            }),
        },
    };
    for (inputs, dest) in [(bottom, &blas), (top, &tlas)] {
        unsafe {
            list.BuildRaytracingAccelerationStructure(
                &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC {
                    Inputs: inputs,
                    DestAccelerationStructureData: dest.GetGPUVirtualAddress(),
                    ScratchAccelerationStructureData: scratch.GetGPUVirtualAddress(),
                    SourceAccelerationStructureData: 0,
                },
                None,
            );
            list.ResourceBarrier(std::slice::from_ref(&barrier));
        }
    }
    Ok(SceneAs {
        tlas,
        _blas: blas,
        temporary: Some([positions, instances, scratch]),
    })
}
