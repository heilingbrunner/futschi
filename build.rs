//! Puts the icon into futschi.exe, for Explorer, the window and the taskbar.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR")).join("icon.res");
    let status = Command::new("llvm-rc").args(["/no-preprocess", "/FO"]).arg(&out).arg("assets/icon.rc").status();
    match status {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg-bins={}", out.display()),
        Ok(status) => panic!("llvm-rc can't compile assets/icon.rc: {status}"),
        Err(error) => panic!("llvm-rc, which comes with LLVM's tools, doesn't start: {error}"),
    }
}
