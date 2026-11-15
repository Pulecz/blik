//! A line cut to the width it is drawn in (T-304, T-308): in its middle for a path, which keeps its
//! start and its file name, or at its end for a name. Each cut measures the text in the drawing's
//! own font, so a wide character is not taken for one column.

/// `line` as it fits in `max_w` (T-304): whole when it does, else cut in its middle with `...`, as
/// many characters kept on each side as fit (`width_of` measures a text in the panel's font). A
/// path keeps its start and its file name.
pub(crate) fn fit_middle(line: &str, max_w: f32, width_of: &dyn Fn(&str) -> f32) -> String {
    if width_of(line) <= max_w {
        return line.to_string();
    }
    let chars: Vec<char> = line.chars().collect();
    // the most characters kept that still fit: fewer kept always measure narrower
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width_of(&cut_middle(&chars, mid)) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    cut_middle(&chars, lo)
}

/// The first and the last of `chars` around `...`, `keep` of them in all (the start gets the odd one).
fn cut_middle(chars: &[char], keep: usize) -> String {
    let keep = keep.min(chars.len());
    let head = keep.div_ceil(2);
    let tail = keep - head;
    let mut s: String = chars[..head].iter().collect();
    s.push_str("...");
    s.extend(&chars[chars.len() - tail..]);
    s
}

/// `line` as it fits in `max_w` (T-308): whole when it does, else its start with `...` at the end,
/// as many characters as fit (`width_of` measures a text in the drawing's font).
pub(crate) fn fit_end(line: &str, max_w: f32, width_of: &dyn Fn(&str) -> f32) -> String {
    if width_of(line) <= max_w {
        return line.to_string();
    }
    let chars: Vec<char> = line.chars().collect();
    let cut = |keep: usize| chars[..keep].iter().collect::<String>() + "...";
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width_of(&cut(mid)) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    cut(lo)
}

#[cfg(test)]
mod tests {
    use super::{fit_end, fit_middle};

    fn chars(s: &str) -> f32 {
        s.chars().count() as f32
    }

    #[test]
    fn a_line_that_fits_stays_whole() {
        assert_eq!(fit_middle("cam.jpg", 7.0, &chars), "cam.jpg");
    }

    #[test]
    fn a_long_path_keeps_its_start_and_its_name() {
        let path = "/home/user/pictures/2026/a-trip/IMG_0001.jpg";
        let got = fit_middle(path, 20.0, &chars);
        assert_eq!(got, "/home/use...0001.jpg");
        assert_eq!(chars(&got), 20.0);
    }

    #[test]
    fn wide_characters_are_measured_not_counted() {
        // a measure that takes each non-ASCII character as two columns
        let wide = |s: &str| {
            s.chars()
                .map(|c| if c.is_ascii() { 1.0 } else { 2.0 })
                .sum::<f32>()
        };
        let got = fit_middle("abc\u{3042}\u{3044}\u{3046}\u{3048}xyz", 10.0, &wide);
        assert!(wide(&got) <= 10.0, "{got}");
        assert!(got.starts_with("abc") && got.contains("..."), "{got}");
    }

    #[test]
    fn nothing_fits_but_the_mark() {
        assert_eq!(fit_middle("abcdef", 3.0, &chars), "...");
    }

    #[test]
    fn a_long_name_keeps_its_start() {
        assert_eq!(fit_end("holidays", 8.0, &chars), "holidays");
        let got = fit_end("a-folder-with-a-long-name", 12.0, &chars);
        assert_eq!(got, "a-folder-...");
        assert_eq!(fit_end("abcdef", 2.0, &chars), "...");
    }
}
