//! T-295: resvg through blik's vector path (an SVG reads no outside file, D-320).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    if !blik_fuzz::stays_on(blik_core::check::Kind::Svg, "svg", data) {
        return;
    }
    let _ = blik_core::decode::decode_bytes(Some("svg"), data);
});
