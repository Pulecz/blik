//! T-295: blik's own JPEG header walk (the size before a decode).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let _ = blik_core::jpeg_thumb::sof_size(data);
    let _ = blik_core::jpeg_thumb::header_walk(data);
});
