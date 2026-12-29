//! T-295: a web page's `blik://` link, the command line's URL, header fields and display duration, and an mpv EDL file.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let text = String::from_utf8_lossy(data);
    let _ = blik_core::source::is_url(&text);
    let _ = blik_core::link::path_of(&text);
    let _ = blik_core::source::parse_header_fields(&text);
    let _ = blik_core::source::parse_display_duration(&text);
    let src = blik_core::source::Source::from_arg(&text, &blik_fuzz::no_headers());
    let _ = (src.label(), src.location(), src.ext());
    let _ = blik_core::edl::check_text(data);
});
