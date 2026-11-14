//! T-295: libheif's colour read: a HEIF / AVIF's ICC profile or colour tag, headers only.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    if !blik_fuzz::stays_on(blik_core::check::Kind::Heif, "heic", data) {
        return;
    }
    let _ = blik_core::decode::profile_of(Some("heic"), data);
});
