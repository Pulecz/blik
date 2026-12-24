//! T-295: the system libjxl, through blik's JPEG XL module's own decode (crates/blik-jxl, T-347):
//! called in-process as a Rust library, so the fuzzer sees the module's code and libjxl together.
//! The buffer is refused past 256 MiB, as a ceiling would (the picture's size is the fuzzer's).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let mut rgba: Vec<u8> = Vec::new();
    let _ = blik_jxl::decode_into(data, 256 << 20, &mut |_w, _h, size| {
        if size > 256 << 20 {
            return std::ptr::null_mut();
        }
        rgba = vec![0u8; size];
        rgba.as_mut_ptr()
    });
});
