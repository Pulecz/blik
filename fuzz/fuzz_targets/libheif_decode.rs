//! T-295: libheif's decode: HEIF / AVIF, a grid tile by tile (heif_tiles.rs) and the whole picture.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    if !blik_fuzz::stays_on(blik_core::check::Kind::Heif, "heic", data) {
        return;
    }
    let _ = blik_core::decode::decode_bytes(Some("heic"), data);
});
