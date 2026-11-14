//! T-295: `blik check` on a JPEG: the marker walk, the MPF trailer, the decode, the damage line.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let bytes = blik_fuzz::with_magic(&[0xFF, 0xD8], data);
    let _ = blik_core::check::check_bytes(Some("jpg"), &bytes);
    let _ = blik_core::check::jpeg_damage(&bytes);
});
