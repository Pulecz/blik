//! T-535: an mpv EDL and the files it names, read before libmpv sees it.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let _ = blik_core::edl::check_text(data);
    let with = [blik_core::edl::HEADER.as_bytes(), b"\n", data].concat();
    let _ = blik_core::edl::check_text(&with);
});
