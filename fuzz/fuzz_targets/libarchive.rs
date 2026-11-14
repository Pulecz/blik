//! T-295: the system libarchive (dlopen, src/archive.rs): a book's entries, its ComicInfo, its cover.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    blik_fuzz::init();
    let Some(book) = blik_fuzz::as_book(data) else {
        return;
    };
    let _ = blik_core::archive::book(&book);
    let _ = blik_core::archive::cover(&book);
});
