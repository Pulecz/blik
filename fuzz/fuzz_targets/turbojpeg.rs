//! T-295: libjpeg-turbo through blik's wrappers: the full decode, the scaled thumbnail, the cropped turn.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let _ = blik_core::jpeg_thumb::full(data);
    let _ = blik_core::jpeg_thumb::scaled_thumb(data, 64);
    let orient = data.last().map_or(1, |b| u32::from(b % 8) + 1);
    let _ = blik_core::jpeg_turn::decode(data, orient, 0);
});
