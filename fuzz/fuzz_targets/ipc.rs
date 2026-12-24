//! T-295: a line on the mpv JSON socket, and the key names, lists and menus it carries.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let text = String::from_utf8_lossy(data);
    let _ = blik_core::ipc::parse_request(&text);
    let _ = blik_core::ipc::mpv_key(&text);
    let _ = blik_core::ipc::ass_to_plain(&text);
    let _ = blik_core::turns::list_lines(&text, std::path::Path::new("/p"));
    let _ = blik_core::ipc::split_words(&text);
    // a menu on a tile (T-552): the lines, then a search with the first one's text
    if let Ok(mut menu) = blik_core::tile_menu::Menu::parse("id", "title", &text) {
        menu.find(text.lines().next().unwrap_or_default());
        menu.step(1);
        let _ = menu.marked();
        let _ = menu.lines().count();
    }
});
