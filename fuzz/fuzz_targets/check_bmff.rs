//! T-295: `blik check` on a HEIF / AVIF: the box size walk and libheif's decode; an input without
//! `ftyp` at byte 4 gets it there, its first four bytes the box size.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    if data.len() < 4 {
        return;
    }
    let bytes = if data.get(4..8) == Some(b"ftyp".as_slice()) {
        data.to_vec()
    } else {
        [&data[..4], b"ftyp".as_slice(), &data[4..]].concat()
    };
    let _ = blik_core::check::check_bytes(Some("heic"), &bytes);
});
