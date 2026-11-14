//! T-295: a line on the mpv JSON socket, and the key names and text it carries.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let text = String::from_utf8_lossy(data);
    let _ = blik_core::ipc::parse_request(&text);
    let _ = blik_core::ipc::mpv_key(&text);
    let _ = blik_core::ipc::ass_to_plain(&text);
    let _ = blik_core::ipc::playlist_lines(&text);
    let _ = blik_core::ipc::split_words(&text);
});
