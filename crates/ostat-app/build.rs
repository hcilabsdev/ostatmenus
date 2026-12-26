use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/OStatMenus.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("../../assets/OStatMenus.ico");
    let Ok(ico_canon) = fs::canonicalize(&ico_path) else {
        println!("cargo:warning=OStatMenus.ico not found; skipping Windows PE icon resource");
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("ostatmenus.rc");
    let res_path = out_dir.join("ostatmenus.res");

    // Escape backslashes for .rc syntax
    let ico_escaped = ico_canon.to_string_lossy().replace('\\', "\\\\");
    let rc_content = format!("1 ICON \"{ico_escaped}\"\n");
    if fs::write(&rc_path, rc_content).is_err() {
        return;
    }

    // Prefer `zig rc` (works on macOS/Linux cross-compiles and Windows) or Windows SDK `rc.exe`
    let compiled = Command::new("zig")
        .arg("rc")
        .arg(&rc_path)
        .arg(&res_path)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
        || Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&res_path)
            .arg(&rc_path)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        || Command::new("llvm-rc")
            .arg("/FO")
            .arg(&res_path)
            .arg(&rc_path)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

    if compiled && res_path.exists() {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    } else {
        println!("cargo:warning=Could not compile Windows .rc icon resource (zig/rc.exe/llvm-rc unavailable); runtime icon still embedded");
    }
}
