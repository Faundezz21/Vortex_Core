use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=vortex.rc");
    println!("cargo:rerun-if-changed=../dist/VortexCoreHub/vortex_icon.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj_path = out_dir.join("vortex_res.o");

    let status = Command::new("windres")
        .args(["vortex.rc", "-O", "coff", "-o"])
        .arg(&obj_path)
        .status();

    if let Ok(st) = status
        && st.success()
    {
        println!("cargo:rustc-link-arg-bin=vortex_hub={}", obj_path.display());
    }
}
