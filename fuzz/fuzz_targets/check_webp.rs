//! T-295: `blik check` on a WebP: the RIFF chunk walk and the decode; an input that is not
//! `RIFF` size `WEBP` gets that header with its true size.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let bytes = if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        data.to_vec()
    } else {
        let size = u32::try_from(data.len() + 4).unwrap_or(u32::MAX);
        [b"RIFF".as_slice(), &size.to_le_bytes(), b"WEBP", data].concat()
    };
    let _ = blik_core::check::check_bytes(Some("webp"), &bytes);
});
