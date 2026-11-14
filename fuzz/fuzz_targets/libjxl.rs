//! T-295: the system libjxl (jpegxl-rs).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let _ = blik_core::decode::decode_bytes(Some("jxl"), data);
});
