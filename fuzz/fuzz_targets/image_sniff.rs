//! T-295: a file without an extension: blik's dispatch picks the decoder from the bytes alone.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let _ = blik_core::decode::decode_bytes(None, data);
});
