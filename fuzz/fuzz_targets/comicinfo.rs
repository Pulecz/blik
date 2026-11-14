//! T-295: a book's ComicInfo.xml reading order.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let _ = blik_core::archive::comicinfo_right_to_left(data);
});
