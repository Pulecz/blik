//! T-295: an XMP sidecar's rating, label and keywords.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let text = String::from_utf8_lossy(data);
    let s = blik_core::xmp::parse(&text);
    let _ = (s.line(), s.rating_line(), s.label_line());
});
