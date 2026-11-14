//! T-295: `blik check` on a GIF: the block walk and the decode.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init_mb(4);
    let bytes = blik_fuzz::with_magic(b"GIF89a", data);
    let _ = blik_core::check::check_bytes(Some("gif"), &bytes);
});
