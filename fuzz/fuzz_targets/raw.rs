//! T-295: the RAW walk to the embedded preview JPEG (TIFF IFDs, CR3 / RAF boxes).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let _ = blik_core::raw::is_raw(Some("dng"), data);
    let _ = blik_core::raw::format_name(None, data);
    let _ = blik_core::raw::find_preview(data);
    let _ = blik_core::raw::preview_jpeg(Some("cr3"), data);
});
