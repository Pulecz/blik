//! Helpers shared by the CLI tests (T-112).

use std::path::Path;

/// Remove a test's scratch tree. A tree that is not there is fine; any other failure is printed, not
/// failed: a leftover scratch folder is harmless.
pub fn remove_tree(dir: &Path) {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => eprintln!("test: cannot remove {}: {e}", dir.display()),
    }
}

/// A small PNG.
#[allow(dead_code)] // not every test file that shares this module makes one
pub fn png(width: u32, height: u32) -> Vec<u8> {
    let rgba = (0..width * height).flat_map(|i| [i as u8, 90, 160, 255]);
    let img = blik_core::DecodedImage {
        width,
        height,
        rgba: rgba.collect(),
    };
    let settings = blik_core::encode::Settings {
        quality: 90,
        avif_speed: 8,
        webp_lossless: false,
    };
    let made = blik_core::encode::encode(&img, blik_core::encode::Format::Png, settings, None);
    made.expect("a PNG").bytes
}
