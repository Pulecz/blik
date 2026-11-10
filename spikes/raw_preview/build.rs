// Compile shim.c with the system cc into a static library and link the system LibRaw (S7 only).
use std::process::Command;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let obj = format!("{out}/shim.o");
    let ok = Command::new("cc")
        .args(["-O2", "-fPIC", "-c", "shim.c", "-o", &obj])
        .status()
        .unwrap();
    assert!(ok.success(), "cc shim.c");
    let ok = Command::new("ar")
        .args(["rcs", &format!("{out}/libs7shim.a"), &obj])
        .status()
        .unwrap();
    assert!(ok.success(), "ar");
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=s7shim");
    println!("cargo:rustc-link-lib=raw");
    println!("cargo:rerun-if-changed=shim.c");
}
