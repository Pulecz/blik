//! T-295: the image crate's TIFF decoder and the ICC tag's read, the input given TIFF's little-endian
//! signature unless it starts with either.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let bytes = if data.starts_with(b"MM\0*") {
        std::borrow::Cow::Borrowed(data)
    } else {
        blik_fuzz::with_magic(b"II*\0", data)
    };
    let _ = blik_core::decode::decode_bytes(Some("tif"), &bytes);
    let _ = blik_core::decode::profile_of(Some("tif"), &bytes);
});
