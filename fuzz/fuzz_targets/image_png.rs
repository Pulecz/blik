//! T-295: the image crate's PNG decoder and its ICC read, the input given PNG's signature.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let bytes = blik_fuzz::with_magic(b"\x89PNG\r\n\x1a\n", data);
    let _ = blik_core::decode::decode_bytes(Some("png"), &bytes);
    let _ = blik_core::decode::profile_of(Some("png"), &bytes);
});
