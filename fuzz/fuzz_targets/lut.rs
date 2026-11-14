//! T-295: a `.cube` 3D LUT from blik's `luts/` folder (often a pack from the web): the header, the size
//! (held to `SIZES`), the n^3 lines.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let text = String::from_utf8_lossy(data);
    let _ = blik_core::lut::parse(&text);
});
