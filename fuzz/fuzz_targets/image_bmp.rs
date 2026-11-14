//! T-295: the image crate's BMP decoder, the input given BMP's signature.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let bytes = blik_fuzz::with_magic(b"BM", data);
    let _ = blik_core::decode::decode_bytes(Some("bmp"), &bytes);
});
