//! What blik prints (T-572, D-470). A file name, a camera, a title or an error can hold characters that a terminal obeys:
//! they clear it, name its window, hide a line or write one that looks like blik's. So `println!` and its three sisters are
//! blik's own in both crates: such a character is written as `\u{1b}`, and a line stays one line. A text of several lines
//! that is blik's own (the help, a theme) goes through `print_text!` or `eprint_text!`; what stands in it from outside is
//! made plain first, with [`line`].

use std::borrow::Cow;

/// Whether a terminal does something with `c` instead of drawing it: a control character, or one that turns the direction
/// of the text around it, so a name reads as another one. The line and paragraph separators start a new line for some.
pub fn acts(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `text` as one line that only says something. A tab stays.
pub fn line(text: &str) -> Cow<'_, str> {
    plain(text, "\t")
}

/// `text` with its line breaks.
pub fn text(text: &str) -> Cow<'_, str> {
    plain(text, "\t\n")
}

fn plain<'a>(text: &'a str, keep: &str) -> Cow<'a, str> {
    let odd = |c: char| acts(c) && !keep.contains(c);
    if !text.contains(odd) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        match odd(c) {
            true => out.extend(c.escape_default()),
            false => out.push(c),
        }
    }
    Cow::Owned(out)
}

#[macro_export]
macro_rules! println {
    () => { ::std::println!() };
    ($($t:tt)*) => { ::std::println!("{}", $crate::say::line(&::std::format!($($t)*))) };
}

#[macro_export]
macro_rules! eprintln {
    () => { ::std::eprintln!() };
    ($($t:tt)*) => { ::std::eprintln!("{}", $crate::say::line(&::std::format!($($t)*))) };
}

#[macro_export]
macro_rules! print {
    ($($t:tt)*) => { ::std::print!("{}", $crate::say::line(&::std::format!($($t)*))) };
}

#[macro_export]
macro_rules! eprint {
    ($($t:tt)*) => { ::std::eprint!("{}", $crate::say::line(&::std::format!($($t)*))) };
}

/// Several lines of blik's own, its last line break included.
#[macro_export]
macro_rules! print_text {
    ($($t:tt)*) => { ::std::println!("{}", $crate::say::text(::std::format!($($t)*).trim_end_matches('\n'))) };
}

#[macro_export]
macro_rules! eprint_text {
    ($($t:tt)*) => { ::std::eprintln!("{}", $crate::say::text(::std::format!($($t)*).trim_end_matches('\n'))) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_terminal_obeys_is_written_out() {
        assert_eq!(line("a b\tc \u{e9}\u{4e2d}"), "a b\tc \u{e9}\u{4e2d}");
        assert_eq!(line("a\u{1b}[2Jb"), "a\\u{1b}[2Jb");
        assert_eq!(line("a.jpg\nblik: 3 moved\r"), "a.jpg\\nblik: 3 moved\\r");
        assert_eq!(line("\u{9b}31m\u{7f}"), "\\u{9b}31m\\u{7f}");
        assert_eq!(line("gpj.\u{202e}exe"), "gpj.\\u{202e}exe");
        // auditer 956c6d8e (T-584): the Arabic letter mark turns the text as the others do
        assert_eq!(line("a\u{61c}b\u{2028}c"), "a\\u{61c}b\\u{2028}c");
        assert_eq!(text("a\nb\u{7}"), "a\nb\\u{7}");
    }
}
