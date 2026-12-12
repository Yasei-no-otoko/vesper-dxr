mod caps;
fn main(){println!("{}",unsafe{caps::open().unwrap().2})}

#[no_mangle]
pub static D3D12SDKVersion: u32 = 621;
#[no_mangle]
pub static D3D12SDKPath: &[u8; 9] = b".\\D3D12\\\0";
