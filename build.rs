use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKVersion,DATA");
    println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKPath,DATA");
    println!("cargo:rerun-if-changed=shaders");
    println!("cargo:rerun-if-changed=work/d3d12/build/native/bin/x64/D3D12Core.dll");
    println!("cargo:rerun-if-changed=work/dxc/build/native/bin/x64/dxc.exe");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // windows-rs 0.62 predates Device16. Check the sole extension method we
    // bind directly against the exact SDK header used for this build.
    let header = fs::read_to_string("work/d3d12/build/native/include/d3d12.h")
        .expect("Run tools/setup.ps1 first");
    let vt = header
        .split_once("typedef struct ID3D12Device16Vtbl")
        .expect("Device16 header")
        .1;
    // Struct-valued methods have two mutually exclusive declarations in the
    // header. Count unique names, not preprocessor alternatives.
    let mut names = std::collections::HashSet::new();
    for decl in vt.split("STDMETHODCALLTYPE").skip(1) {
        let method = decl
            .trim_start()
            .trim_start_matches('*')
            .trim_start()
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap();
        if method == "CheckFeatureSupport1" {
            break;
        }
        names.insert(method);
    }
    // x64 offsetof(ID3D12Device16Vtbl, CheckFeatureSupport1) == 824.
    assert_eq!(names.len(), 103, "D3D12 Device16 ABI changed");
    let dest = out.ancestors().nth(3).unwrap().join("D3D12");
    fs::create_dir_all(&dest).unwrap();
    fs::copy(
        "work/d3d12/build/native/bin/x64/D3D12Core.dll",
        dest.join("D3D12Core.dll"),
    )
    .expect("Run tools/setup.ps1 first");
    for stage in ["trace", "fog", "resolve", "blur", "finish"] {
        let sh = Command::new("work/dxc/build/native/bin/x64/dxc.exe")
            .args([
                "-HV",
                "2021",
                "-T",
                "cs_6_8",
                "-enable-16bit-types",
                "-O3",
                "-WX",
                "-Qstrip_debug",
                "-Qstrip_reflect",
                "-E",
                stage,
                "shaders/vesper.hlsl",
                "-Fo",
            ])
            .arg(out.join(format!("{stage}.dxil")))
            .status()
            .expect("Run tools/setup.ps1 first");
        assert!(sh.success(), "Shader {stage} failed");
    }
}
