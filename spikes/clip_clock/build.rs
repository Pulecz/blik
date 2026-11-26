// Spike S33 (S32's build): the C shim (src/shim.c) against the system's libav and libplacebo, through pkg-config and the
// system C compiler (no build crate), and libEGL for eglGetProcAddress / eglGetCurrent*.
use std::process::Command;

fn pkg(args: &[&str]) -> Vec<String> {
    let out = Command::new("pkg-config").args(args).args(["libplacebo", "libavformat", "libavcodec", "libavutil"])
        .output().expect("pkg-config");
    assert!(out.status.success(), "pkg-config: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().split_whitespace().map(str::to_owned).collect()
}

fn main() {
    println!("cargo:rerun-if-changed=src/shim.c");
    let out = std::env::var("OUT_DIR").unwrap();
    let obj = format!("{out}/shim.o");
    let st = Command::new("cc").args(["-O2", "-std=c11", "-D_GNU_SOURCE", "-fPIC", "-Wall", "-Werror", "-c", "src/shim.c", "-o", &obj])
        .args(pkg(&["--cflags"])).status().expect("cc");
    assert!(st.success(), "cc failed");
    let st = Command::new("ar").args(["rcs", &format!("{out}/libs33shim.a"), &obj]).status().expect("ar");
    assert!(st.success(), "ar failed");
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=s33shim");
    for f in pkg(&["--libs"]) {
        if let Some(l) = f.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={l}");
        } else if let Some(p) = f.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={p}");
        }
    }
    println!("cargo:rustc-link-lib=EGL");
}
