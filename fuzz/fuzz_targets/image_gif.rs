//! T-295: the image crate's GIF decoder, every frame of an animation, the input given GIF's signature.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init_mb(4);
    let bytes = blik_fuzz::with_magic(b"GIF89a", data);
    let _ = blik_core::decode::decode_bytes(Some("gif"), &bytes);
});
