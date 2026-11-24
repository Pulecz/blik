//! The lines blik shows where there is no picture to show (T-272's F1 and F2, DESIGN 35.1, D-323).
//!
//! A picture that cannot open goes on the status plate in amber (D-150) with the decoder's reason
//! on one line and the keys that lead on (T-302); it used to be the decoder's own text in grey in
//! the middle, an escaped `\n` and all. A list that a filter emptied says the filter hid it and
//! names the filter's key (T-303); "no images in" is left for a folder that holds no picture.

use std::path::Path;

use blik_core::input::Command;

use crate::App;

/// A decoder's message on one line: its line breaks and tabs (escaped `\n`, `\r`, `\t` from a
/// `{:?}` inside the message, or real ones) become one space, an escaped quote a single quote, and
/// no space is left just inside a pair of quotes.
pub(crate) fn one_line(reason: &str) -> String {
    let unescaped = reason
        .replace("\\r", " ")
        .replace("\\n", " ")
        .replace("\\t", " ")
        .replace("\\\"", "'");
    let mut out = String::with_capacity(unescaped.len());
    let mut quoted = false;
    for c in unescaped.chars() {
        if c == '"' {
            if quoted && out.ends_with(' ') {
                out.pop();
            }
            quoted = !quoted;
            out.push(c);
        } else if c.is_whitespace() || c.is_control() {
            let after_open = quoted && out.ends_with('"');
            if !out.is_empty() && !out.ends_with(' ') && !after_open {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out.trim_end().to_string()
}

/// The status plate's line for a picture that cannot open: its name, the reason, and the keys to
/// the next and previous picture when the list has another (an unbound key is left out).
pub(crate) fn cannot_open(name: &str, reason: &str, next: &str, prev: &str, alone: bool) -> String {
    let way = match (alone, next.is_empty(), prev.is_empty()) {
        (true, _, _) | (false, true, true) => String::new(),
        (false, false, false) => format!(" - {next} / {prev} the next / previous picture"),
        (false, false, true) => format!(" - {next} the next picture"),
        (false, true, false) => format!(" - {prev} the previous picture"),
    };
    format!("cannot open: {name} - {}{way}", one_line(reason))
}

/// The middle line of an empty list: the filter's when it hid every picture, else the folder's.
pub(crate) fn empty_list(dir: &Path, filter: Option<(&str, usize)>, key: &str) -> String {
    let way = if key.is_empty() {
        String::new()
    } else {
        format!(" - {key} changes it")
    };
    match filter {
        Some((rule, 1)) => format!("the filter ({rule}) hides the one picture{way}"),
        Some((rule, hidden)) if hidden > 1 => {
            format!("the filter ({rule}) hides all {hidden} pictures{way}")
        }
        _ => format!("no images in {}", dir.display()),
    }
}

impl App {
    /// The middle line of an empty list (the viewer's and the grid's).
    pub(crate) fn empty_list_line(&self) -> String {
        let hidden = self.list_filter.hidden();
        let rule = self.list_filter.state.label(self.rated_min);
        empty_list(
            &self.cur_dir,
            (hidden > 0).then_some((rule.as_str(), hidden)),
            &self.key_of(Command::FilterNext),
        )
    }

    /// `--verbose`: the empty list's line, said again only when it changes (T-303).
    pub(crate) fn say_empty_line(&mut self, line: &str) {
        if self.verbose && self.empty_said.as_deref() != Some(line) {
            println!("blik: empty list: {line}");
            self.empty_said = Some(line.to_string());
        }
    }

    /// The status plate's line for the shown picture that cannot open.
    pub(crate) fn cannot_open_line(&self, name: &str, reason: &str) -> String {
        cannot_open(
            name,
            reason,
            &self.key_of(Command::Next),
            &self.key_of(Command::Prev),
            self.playlist.len() < 2,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decoders_escaped_break_is_folded() {
        // the image crate's JPEG message as 0.6.104 showed it (DESIGN 35.1 F1)
        let e =
            r#"decode error: Format error decoding Jpeg: "Found a marker with invalid length:0\n""#;
        assert_eq!(
            one_line(e),
            r#"decode error: Format error decoding Jpeg: "Found a marker with invalid length:0""#
        );
    }

    #[test]
    fn real_breaks_tabs_and_escaped_quotes_are_folded() {
        assert_eq!(one_line("a\n\tb\r\n c"), "a b c");
        assert_eq!(one_line(r#"tag \"ICC\" bad"#), "tag 'ICC' bad");
        assert_eq!(one_line(r#"x " y " z"#), r#"x "y" z"#);
        assert_eq!(one_line("plain"), "plain");
    }

    #[test]
    fn cannot_open_names_the_way_on() {
        assert_eq!(
            cannot_open("a.jpg", "bad\\n", "Right", "Left", false),
            "cannot open: a.jpg - bad - Right / Left the next / previous picture"
        );
        assert_eq!(
            cannot_open("a.jpg", "bad", "Right", "", false),
            "cannot open: a.jpg - bad - Right the next picture"
        );
        assert_eq!(
            cannot_open("a.jpg", "bad", "", "Left", false),
            "cannot open: a.jpg - bad - Left the previous picture"
        );
        // nothing to lead on to: a list of one, or both keys unbound
        assert_eq!(
            cannot_open("a.jpg", "bad", "Right", "Left", true),
            "cannot open: a.jpg - bad"
        );
        assert_eq!(
            cannot_open("a.jpg", "bad", "", "", false),
            "cannot open: a.jpg - bad"
        );
    }

    #[test]
    fn an_emptied_list_blames_the_filter_not_the_folder() {
        let dir = Path::new("/x/pics");
        assert_eq!(
            empty_list(dir, Some(("rated", 10)), "ctrl+f"),
            "the filter (rated) hides all 10 pictures - ctrl+f changes it"
        );
        assert_eq!(
            empty_list(dir, Some(("rated", 1)), "ctrl+f"),
            "the filter (rated) hides the one picture - ctrl+f changes it"
        );
        assert_eq!(
            empty_list(dir, Some(("labelled", 3)), ""),
            "the filter (labelled) hides all 3 pictures"
        );
        // a folder without pictures, with or without a filter state that hid none
        assert_eq!(empty_list(dir, None, "ctrl+f"), "no images in /x/pics");
        assert_eq!(
            empty_list(dir, Some(("rated", 0)), "ctrl+f"),
            "no images in /x/pics"
        );
    }
}
