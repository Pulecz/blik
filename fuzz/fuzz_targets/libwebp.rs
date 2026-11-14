//! T-295: the system libwebp through blik's own FFI (src/webp.rs).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let _ = blik_core::webp::decode_still(data);
});
