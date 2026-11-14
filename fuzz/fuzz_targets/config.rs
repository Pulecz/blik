//! T-295: config.toml, a colour value and a .cube LUT.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let text = String::from_utf8_lossy(data);
    let _ = blik_core::config::parse(&text, "fuzz");
    let _ = blik_core::config::parse_hex_color(&text);
    let _ = blik_core::lut::parse(&text);
});
