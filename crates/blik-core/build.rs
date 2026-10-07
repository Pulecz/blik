//! Link the system libwebp for the `libwebp` feature (D-072). Every other C library blik uses is linked
//! by its own -sys crate; libwebp is reached through blik's own FFI (src/webp.rs), so the probe is here.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "libwebp")]
    if let Err(e) = pkg_config::Config::new()
        .atleast_version("1.0")
        .probe("libwebp")
    {
        panic!("the `libwebp` feature needs the system libwebp (pkg-config libwebp): {e}");
    }
    // Animated WebP output (T-043, D-098): WebPAnimEncoder lives in libwebpmux, same package.
    #[cfg(feature = "libwebp")]
    if let Err(e) = pkg_config::Config::new()
        .atleast_version("1.0")
        .probe("libwebpmux")
    {
        panic!("the `libwebp` feature needs the system libwebpmux (pkg-config libwebpmux): {e}");
    }
}
