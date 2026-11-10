//! Link the system libwebp for the `libwebp` feature (D-072). Every other C library blik uses is linked
//! by its own -sys crate; libwebp is reached through blik's own FFI (src/webp.rs), so the probe is here.
//! With the `wasm` feature (T-090, D-167), also build blik's own plugins (plugins/<name>/) for
//! wasm32-unknown-unknown into OUT_DIR, where src/plugin.rs embeds them.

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
    #[cfg(feature = "wasm")]
    build_plugins();
}

/// The plugins blik ships (DESIGN 14.1); src/plugin.rs `BUILT_IN` names the same ones.
#[cfg(feature = "wasm")]
const PLUGINS: &[&str] = &[
    "histogram",
    "shake",
    "tilt",
    "phone",
    "genre",
    "colours",
    "screenshot",
    "lut",
    "peaking",
    "assess",
    "brisque",
];

/// `cargo build --release --target wasm32-unknown-unknown` of each plugin crate (no dependencies,
/// so no network) into its own target dir under OUT_DIR, then the .wasm copied to OUT_DIR/<name>.wasm.
/// The parent's flags (RUSTFLAGS, a target dir) are dropped: they are for the host, not wasm32.
#[cfg(feature = "wasm")]
fn build_plugins() {
    use std::path::PathBuf;
    use std::process::Command;
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let target_dir = out.join("plugin-target");
    for name in PLUGINS {
        let dir = manifest.join("../../plugins").join(name);
        for f in ["Cargo.toml", "Cargo.lock", "src"] {
            println!("cargo:rerun-if-changed={}", dir.join(f).display());
        }
        let status = Command::new(&cargo)
            .args(["build", "--release", "--offline", "--locked", "--quiet"])
            .args(["--target", "wasm32-unknown-unknown", "--manifest-path"])
            .arg(dir.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target_dir)
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("RUSTFLAGS")
            .env_remove("CARGO_BUILD_RUSTFLAGS")
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("CARGO_BUILD_TARGET")
            .status()
            .unwrap_or_else(|e| panic!("plugin {name}: cannot run cargo: {e}"));
        if !status.success() {
            panic!(
                "plugin {name}: the wasm32 build failed (its errors above; under clippy they include \
                 its lints); a missing target reads \"can't find crate for `core`\": the `wasm` \
                 feature needs Rust's wasm32-unknown-unknown target (Arch: the rust-wasm package)"
            );
        }
        let wasm = format!("blik_plugin_{}.wasm", name.replace('-', "_"));
        let built = target_dir
            .join("wasm32-unknown-unknown/release")
            .join(&wasm);
        std::fs::copy(&built, out.join(format!("{name}.wasm")))
            .unwrap_or_else(|e| panic!("plugin {name}: {}: {e}", built.display()));
    }
}
