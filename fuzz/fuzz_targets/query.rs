//! T-516: the words of the filter bar, and what blik suggests for a line of them.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    blik_fuzz::plant(data);
    let text = String::from_utf8_lossy(data);
    let query = blik_core::query::Query::parse(&text, 20_810);
    let _ = query.needs();
    let _ = blik_core::query::suggest(&text);
});
