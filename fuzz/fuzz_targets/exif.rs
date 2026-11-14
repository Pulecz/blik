//! T-295: EXIF orientation and DPI from a file's bytes (kamadak-exif behind blik's readers).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let _ = blik_core::exif::read_orientation_bytes(data);
    let _ = blik_core::exif::read_dpi_bytes(data);
});
