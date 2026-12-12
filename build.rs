use std::{env,path::PathBuf,process::Command,fs};
fn main() {
    println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKVersion,DATA");
    println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKPath,DATA");
    println!("cargo:rerun-if-changed=shaders");
    println!("cargo:rerun-if-changed=work/d3d12/build/native/bin/x64/D3D12Core.dll");
    println!("cargo:rerun-if-changed=work/dxc/build/native/bin/x64/dxc.exe");
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let dest=out.ancestors().nth(3).unwrap().join("D3D12");
    fs::create_dir_all(&dest).unwrap();
    fs::copy("work/d3d12/build/native/bin/x64/D3D12Core.dll",dest.join("D3D12Core.dll"))
        .expect("Run tools/setup.ps1 first");
    for stage in ["trace","fog","resolve","blur","finish"] {
        let sh=Command::new("work/dxc/build/native/bin/x64/dxc.exe")
            .args(["-HV","2021","-T","cs_6_8","-enable-16bit-types","-O3","-WX","-Qstrip_debug","-Qstrip_reflect","-E",stage,"shaders/vesper.hlsl","-Fo"])
            .arg(out.join(format!("{stage}.dxil"))).status().expect("Run tools/setup.ps1 first");
        assert!(sh.success(),"Shader {stage} failed");
    }
}
