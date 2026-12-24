//! How blik writes a size, a time and a count in its window (T-446): one form each, so the same file is
//! the same words in `i`, in the compare strips and in a tile, and a counting line keeps its width.

/// A byte size, 1024-based and labelled as such: `512 B`, `3.4 MiB`. Exact bytes below 1 KiB.
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut f = n as f64;
    let mut i = 0;
    while f >= 1024.0 && i < UNITS.len() - 1 {
        f /= 1024.0;
        i += 1;
    }
    // 1023.96 KiB would round to "1024.0 KiB"
    if i > 0 && i < UNITS.len() - 1 && f >= 1023.95 {
        f /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{f:.1} {}", UNITS[i])
    }
}

/// Seconds as mpv's OSD writes a time: `H:MM:SS` from an hour, else `MM:SS`.
pub fn clock(secs: f64) -> String {
    let t = secs.max(0.0).floor() as u64;
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// `secs` as a time to wait: no odd number from a file or the socket ends the window (T-573, `Duration::from_secs_f64`
/// panics on one). A day at most; nothing for a NaN and below 0.
pub fn wait(secs: f64) -> std::time::Duration {
    let day = std::time::Duration::from_secs(86_400);
    if secs >= day.as_secs_f64() {
        return day;
    }
    std::time::Duration::try_from_secs_f64(secs).unwrap_or_default()
}

/// `k` as wide as `total`'s digits, so a line that counts up to `total` never changes its width in a
/// monospaced font.
pub fn count(k: usize, total: usize) -> String {
    let width = total.to_string().len();
    format!("{k:>width$}")
}

/// The most characters of a value a panel shows (T-453).
pub const VALUE_MOST: usize = 200;

/// `value` cut to `VALUE_MOST` characters, its last three `...` when it was longer: a camera can write
/// a lens name of any length, and a line of 100 000 characters is laid out before it is cut to fit.
pub fn value(value: &str) -> String {
    match value.char_indices().nth(VALUE_MOST) {
        None => value.to_string(),
        Some(_) => {
            let kept: String = value.chars().take(VALUE_MOST - 3).collect();
            format!("{}...", kept.trim_end())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_number_ends_the_window() {
        let secs = |s: f64| wait(s).as_secs_f64();
        assert_eq!((secs(1.5), secs(0.0)), (1.5, 0.0));
        assert_eq!((secs(-1.0), secs(f64::NEG_INFINITY)), (0.0, 0.0));
        assert_eq!((secs(1e300), secs(f64::INFINITY)), (86_400.0, 86_400.0));
        assert_eq!(secs(f64::NAN), 0.0);
    }

    #[test]
    fn a_size_is_1024_based_and_says_so() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1024), "1.0 KiB");
        assert_eq!(bytes(1_048_575), "1.0 MiB", "never 1024.0 KiB");
        assert_eq!(bytes(1_048_576), "1.0 MiB");
        assert_eq!(bytes(3 * 1024 * 1024 + 400 * 1024), "3.4 MiB");
        assert_eq!(bytes(5 << 40), "5.0 TiB");
        assert_eq!(bytes(5000 << 40), "5000.0 TiB");
    }

    #[test]
    fn a_time_has_hours_only_when_it_needs_them() {
        assert_eq!(clock(0.0), "00:00");
        assert_eq!(clock(-3.0), "00:00");
        assert_eq!(clock(59.9), "00:59");
        assert_eq!(clock(3599.0), "59:59");
        assert_eq!(clock(3600.0), "1:00:00");
        assert_eq!(clock(36_061.0), "10:01:01");
    }

    #[test]
    fn a_count_keeps_its_width_up_to_its_total() {
        let line = |k| format!("{} / {}", count(k, 120), 120);
        assert_eq!(line(9), "  9 / 120");
        assert_eq!(line(120), "120 / 120");
        for k in [1, 9, 10, 99, 100, 120] {
            assert_eq!(line(k).len(), line(1).len(), "{k}");
        }
        assert_eq!(count(3, 7), "3");
        assert_eq!(count(12, 7), "12", "past its total: whole, never cut");
    }

    #[test]
    fn a_long_value_is_cut_at_200_characters() {
        let long = "e\u{301}x ".repeat(75); // 300 characters, some two bytes long
        assert_eq!(long.chars().count(), 300);
        let cut = value(&long);
        assert!(cut.ends_with("..."), "{cut}");
        assert!(cut.chars().count() <= VALUE_MOST, "{}", cut.chars().count());
        assert!(cut.chars().count() > VALUE_MOST - 5);
        let fits = "x".repeat(VALUE_MOST);
        assert_eq!(value(&fits), fits, "200 fit");
        assert_eq!(value(""), "");
    }
}
