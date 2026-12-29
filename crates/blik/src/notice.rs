//! The lines blik shows where there is no picture to show (T-272's F1 and F2, DESIGN 35.1, D-323).
//!
//! A picture that cannot open goes on the status plate in amber (D-150) with the decoder's reason
//! on one line and the keys that lead on (T-302); it used to be the decoder's own text in grey in
//! the middle, an escaped `\n` and all. A list that a filter emptied says the filter hid it and
//! names the filter's key (T-303); "no images in" is left for a folder that holds no picture.

use std::path::Path;

use blik_core::input::{Command, Key, KeyChord};
use blik_core::{ItemId, Source};
use eframe::egui;

use crate::{style, App, Copied, Mode};

/// What a picture that cannot open has beside its amber line (T-459): two buttons, and the box one of
/// them opens.
#[derive(Default)]
pub(crate) struct FailUi {
    /// The box is up for this item.
    about: Option<ItemId>,
    /// `--verbose`: what was said last of the buttons, the box and the waiting line.
    said: String,
}

/// Where a picture is, for the box: a file's path, a page's book and name; of a URL its last part and
/// its host only, for a URL may carry a login.
fn place(src: &Source) -> String {
    match src.plain() {
        Source::Url { .. } => match src.host() {
            Some(host) => format!("{} at {host}", src.label()),
            None => src.label(),
        },
        _ => src.location(),
    }
}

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
        let rule = self.list_filter.line.trim();
        empty_list(
            &self.cur_dir,
            (hidden > 0).then_some((rule, hidden)),
            &self.key_of(Command::FilterBar),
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

    /// `--verbose`: a line of this module said once per change.
    fn say_once(&mut self, line: String) {
        if self.verbose && self.fail.said != line {
            println!("blik: {line}");
            self.fail.said = line;
        }
    }

    /// `--verbose`: the late line is on screen for `id`, at `at` in pixels (T-450).
    pub(crate) fn say_waiting(&mut self, id: Option<ItemId>, line: &str, at: egui::Rect, ppp: f32) {
        if self.verbose {
            let (id, at) = (id.unwrap_or_default(), pixels(at, ppp));
            self.say_once(format!("waiting line of item {id} at {at}: {line}"));
        }
    }

    /// The shown picture and its error, when it cannot open and the window shows it alone.
    fn failed_shown(&self) -> Option<(ItemId, String)> {
        let alone = self.mode == Mode::Viewer && self.collage.is_none() && !self.tiles_on();
        let id = self.playlist.current_id().filter(|_| alone)?;
        Some((id, self.prefetch.error(id)?))
    }

    /// Reload and More information, above the amber line in `area`'s corner.
    pub(crate) fn fail_buttons(&mut self, ctx: &egui::Context, area: egui::Rect) {
        // the plate's height and a gap: the line under them is one line of `style::BODY`
        const ABOVE: f32 = 30.0;
        let rows = [
            (Command::Reload, "Reload", self.key_of(Command::Reload)),
            (
                Command::ToggleInfo,
                "More information",
                self.key_of(Command::ToggleInfo),
            ),
        ];
        let (mut run, mut at) = (None, Vec::new());
        let dim = style::dim_text(&self.palette);
        egui::Area::new(self.ui_id("cannot_open"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(area.left_bottom() + egui::vec2(style::MARGIN, -style::MARGIN - ABOVE))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (cmd, words, key) in rows {
                        let r = ui.add(keyed(words, &key, dim));
                        at.push(format!(
                            "{} {}",
                            cmd.name(),
                            pixels(r.rect, ctx.pixels_per_point())
                        ));
                        if r.clicked() {
                            run = Some(cmd);
                        }
                    }
                });
            });
        if self.fail.about.is_none() {
            self.say_once(format!("cannot open: {}", at.join("; ")));
        }
        if let Some(cmd) = run {
            self.execute(cmd, ctx);
        }
    }

    /// `i` on a picture that cannot open: its box. False when the shown picture is fine.
    pub(crate) fn open_failure(&mut self) -> bool {
        let Some((id, _)) = self.failed_shown() else {
            return false;
        };
        self.fail.about = Some(id);
        true
    }

    /// Whether the box is up: it owns the keyboard then.
    pub(crate) fn failure_up(&self) -> bool {
        self.fail.about.is_some()
    }

    /// The box's keys: Esc or `i` closes it, the reload key reads the picture again, c copies its text.
    pub(crate) fn failure_keys(&mut self, chords: &[(KeyChord, bool)], ctx: &egui::Context) {
        for (chord, _) in chords.iter().filter(|(_, repeat)| !repeat) {
            match self.keymap.lookup(self.key_mode(), chord) {
                _ if chord.key == Key::Esc => self.fail.about = None,
                Some(Command::ToggleInfo) => self.fail.about = None,
                Some(Command::Reload) => {
                    self.fail.about = None;
                    self.execute(Command::Reload, ctx);
                }
                _ if chord.key == Key::Char('c') => self.copy_failure(ctx),
                _ => {}
            }
        }
    }

    /// The box's text to the clipboard: where the picture is, and the decoder's words as they came.
    fn copy_failure(&mut self, ctx: &egui::Context) {
        let Some(place) = self.playlist.current().map(|it| place(&it.source)) else {
            return;
        };
        if let Some((_, error)) = self.failed_shown() {
            let (place, error) = (blik_core::say::line(&place), blik_core::say::text(&error));
            let words = Copied::Words {
                text: format!("{place}\n{error}\n"),
                done: "copied the error".to_string(),
            };
            self.copy_out(words, ctx);
        }
    }

    /// The box while it is up. It closes by itself when its picture is another one or opened.
    pub(crate) fn show_failure(&mut self, ctx: &egui::Context) {
        let Some(about) = self.fail.about else {
            return;
        };
        let here = self.playlist.current().map(|it| place(&it.source));
        let (Some(place), Some((_, error))) =
            (here, self.failed_shown().filter(|(id, _)| *id == about))
        else {
            self.fail.about = None;
            return;
        };
        let width = (ctx.content_rect().width() * 0.8).min(640.0);
        let tall = ctx.content_rect().height() * 0.5;
        let reload = self.key_of(Command::Reload);
        let (mut again, mut copy, mut close) = (false, false, false);
        let (ink, dim) = (style::text(&self.palette), style::dim_text(&self.palette));
        let modal = style::modal(ctx, self.ui_id("failure"), |ui| {
            ui.set_width(width);
            ui.heading("This picture cannot open");
            ui.add(egui::Label::new(egui::RichText::new(&place).color(dim)).wrap());
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(tall)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&error).monospace().color(ink)).wrap(),
                    );
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                again = ui.add(keyed("Reload", &reload, dim)).clicked();
                copy = ui.add(keyed("Copy", "c", dim)).clicked();
                close = ui.add(keyed("Close", "esc", dim)).clicked();
            });
        });
        let at = pixels(modal.response.rect, ctx.pixels_per_point());
        self.say_once(format!("failure box at {at}: {}", one_line(&error)));
        if copy {
            self.copy_failure(ctx);
        }
        if again || close || modal.should_close() {
            self.fail.about = None;
        }
        if again {
            self.execute(Command::Reload, ctx);
        }
    }
}

/// A button that names its key; an unbound command's names none.
fn keyed(words: &'static str, key: &str, dim: egui::Color32) -> egui::Button<'static> {
    let b = egui::Button::new(words);
    if key.is_empty() {
        b
    } else {
        b.shortcut_text(egui::RichText::new(key).color(dim))
    }
}

/// A rectangle in whole pixels, for a suite's pointer: `x,y,w,h`.
fn pixels(r: egui::Rect, ppp: f32) -> String {
    let [x, y, w, h] = [r.min.x, r.min.y, r.width(), r.height()].map(|v| (v * ppp).round());
    format!("{x},{y},{w},{h}")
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
    fn the_box_names_a_file_whole_and_a_url_without_its_login() {
        let file = Source::File("/a/b c.jpg".into());
        assert_eq!(place(&file), "/a/b c.jpg");
        let url = Source::from_arg(
            "https://me:secret@example.org/x/y.jpg?key=1",
            &Default::default(),
        );
        let said = place(&url);
        assert_eq!(said, "y.jpg at example.org");
    }

    #[test]
    fn a_rectangle_is_said_in_whole_pixels() {
        let r = egui::Rect::from_min_size(egui::pos2(10.4, 3.0), egui::vec2(20.0, 8.25));
        assert_eq!(pixels(r, 2.0), "21,6,40,17");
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
