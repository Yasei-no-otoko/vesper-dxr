use windows::{
    core::*,
    Win32::Graphics::{Direct3D::*, Direct3D12::*, Dxgi::*},
};

// Only this final Device16 method is absent from the generated 0.62 bindings.
// QueryInterface returns a reference held by IUnknown for the duration of probing.
#[repr(C)]
struct Device16VTable {
    inherited: [usize; 103],
    check: unsafe extern "system" fn(
        *mut std::ffi::c_void,
        D3D12_FEATURE,
        *mut std::ffi::c_void,
        u32,
        u32,
    ) -> HRESULT,
}
struct Features(IUnknown);
impl Features {
    unsafe fn new(device: &ID3D12Device) -> Result<Self> {
        let iid = GUID::from_u128(0xb34a50dd_e102_428f_82a0_82294a27bbe6);
        let mut object = std::ptr::null_mut();
        device.query(&iid, &mut object).ok()?;
        Ok(Self(IUnknown::from_raw(object)))
    }
    unsafe fn check<T>(&self, feature: D3D12_FEATURE, data: &mut T) -> Result<()> {
        let this = self.0.as_raw();
        let table = *(this as *const *const Device16VTable);
        ((*table).check)(
            this,
            feature,
            (data as *mut T).cast(),
            size_of::<T>() as u32,
            crate::D3D12SDKVersion,
        )
        .ok()
    }
}
unsafe fn query<T: Default>(device: &Features, feature: D3D12_FEATURE) -> Result<T> {
    let mut data = T::default();
    device.check(feature, &mut data)?;
    Ok(data)
}
pub unsafe fn open() -> Result<(IDXGIFactory6, ID3D12Device, String)> {
    let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
    let mut index = 0;
    loop {
        let adapter: IDXGIAdapter1 =
            factory.EnumAdapterByGpuPreference(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)?;
        index += 1;
        let desc = adapter.GetDesc1()?;
        let name = String::from_utf16_lossy(&desc.Description);
        let mut dev = None;
        if D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_2, &mut dev).is_err() {
            continue;
        }
        let device: ID3D12Device = dev.unwrap();
        let features = Features::new(&device)?;
        let mut sm = D3D12_FEATURE_DATA_SHADER_MODEL::default();
        for i in (0x65..=0x6a).rev() {
            sm.HighestShaderModel = D3D_SHADER_MODEL(i);
            if features.check(D3D12_FEATURE_SHADER_MODEL, &mut sm).is_ok() {
                break;
            }
        }
        let dxr: D3D12_FEATURE_DATA_D3D12_OPTIONS5 =
            query(&features, D3D12_FEATURE_D3D12_OPTIONS5)?;
        let mesh: D3D12_FEATURE_DATA_D3D12_OPTIONS7 =
            query(&features, D3D12_FEATURE_D3D12_OPTIONS7)?;
        let wave: D3D12_FEATURE_DATA_D3D12_OPTIONS1 =
            query(&features, D3D12_FEATURE_D3D12_OPTIONS1)?;
        let fp: D3D12_FEATURE_DATA_D3D12_OPTIONS4 = query(&features, D3D12_FEATURE_D3D12_OPTIONS4)?;
        let enhanced: D3D12_FEATURE_DATA_D3D12_OPTIONS12 =
            query(&features, D3D12_FEATURE_D3D12_OPTIONS12)?;
        let graph: Result<D3D12_FEATURE_DATA_D3D12_OPTIONS21> =
            query(&features, D3D12_FEATURE_D3D12_OPTIONS21);
        let report=format!("{} | {} MiB | FL 12_2 | SM 6.{} | DXR {}.{} | Mesh tier {} | Wave {}..{} | Native16 {} | Enhanced barriers {} | Work graphs {}",
            name.trim_end_matches('\0'), desc.DedicatedVideoMemory>>20,sm.HighestShaderModel.0-96,dxr.RaytracingTier.0/10,dxr.RaytracingTier.0%10,mesh.MeshShaderTier.0,wave.WaveLaneCountMin,wave.WaveLaneCountMax,fp.Native16BitShaderOpsSupported.as_bool(),enhanced.EnhancedBarriersSupported.as_bool(),graph.map(|v|v.WorkGraphsTier.0.to_string()).unwrap_or_else(|_|"unknown".into()));
        if sm.HighestShaderModel.0 < 0x68
            || dxr.RaytracingTier.0 < 11
            || !fp.Native16BitShaderOpsSupported.as_bool()
            || !enhanced.EnhancedBarriersSupported.as_bool()
        {
            eprintln!("Adapter lacks required features: {report}");
            continue;
        }
        return Ok((factory, device, report));
    }
}
