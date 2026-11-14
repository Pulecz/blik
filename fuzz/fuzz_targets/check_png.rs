//! T-295: `blik check` on a PNG: the chunk walk and the decode.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let bytes = blik_fuzz::with_magic(b"\x89PNG\r\n\x1a\n", data);
    let _ = blik_core::check::check_bytes(Some("png"), &bytes);
});
