//! No key is silent (T-601, D-499): a command whose effect is the picture itself says a word when nothing changed.
//! What each command owes is blik-core's table, `Command::answer`.

use crate::App;
use blik_core::input::Answer;
use blik_core::{base_scale, Command, Mode, ScaleMode};

/// What stood on screen before a command ran.
pub(crate) struct Before {
    shown: String,
    /// The plate's line, taken off it so that a command that says the same again is heard.
    line: Option<String>,
}

impl App {
    /// The state a command is about to change.
    pub(crate) fn answer_begin(&mut self) -> Before {
        Before {
            shown: self.on_screen(),
            line: self.status.take(),
        }
    }

    /// The command ran: its words, the table's when it changed nothing and said nothing, or the line that stood there.
    pub(crate) fn answer_end(&mut self, cmd: Command, before: Before) {
        let changed = self.on_screen() != before.shown;
        let plain = !matches!(cmd.answer(), Answer::File) && !self.status_alert;
        // `[view] key_answers = false`: only warnings, questions and what was done to a file
        if plain && !self.key_answers && !self.status_question_open() {
            self.status = None;
        }
        let said = self.status.is_some();
        if said {
            // the same words again: the plate starts its time anew
            self.status_again = self.status == before.line;
        } else if self.crop.is_some() {
            // the crop's own line stands there
        } else if let (Some(words), false) = (self.unchanged(cmd), changed) {
            if self.key_answers {
                self.status = Some(words);
                self.status_again = self.status == before.line;
            } else {
                self.status = before.line;
            }
        } else {
            self.status = before.line;
        }
        if self.verbose {
            let how = match (said, changed, cmd.answer()) {
                (true, ..) => "words",
                (_, true, _) => "shown",
                (.., Answer::Panel | Answer::File) if self.box_open(cmd) => "shown",
                _ if self.unchanged(cmd).is_some() => "unchanged",
                _ => "silent",
            };
            println!("blik: answer {} {how}", cmd.name());
        }
    }

    /// What a second press of a command that opens something meets: it is still there.
    fn box_open(&self, cmd: Command) -> bool {
        // mpv draws its own page, the compositor says later that the window is fullscreen
        matches!(cmd, Command::VideoStats | Command::ToggleFullscreen)
            || self.compare_blinks()
            || self.dialog.is_some()
            || self.palette_box.is_some()
            || self.settings.is_some()
            || self.open_menu.is_some()
            || self.help.is_some()
            || self.filter_bar.typing
            || self.convert_chooser.is_some()
            || self.shrink_prompt.is_some()
            || self.stats_plate.is_some()
            || self.crop.is_some()
            || self.tree.prompt_open()
    }

    /// The words of a command that changed nothing: the table's, but where the command has nothing to act on.
    fn unchanged(&self, cmd: Command) -> Option<String> {
        let opens = matches!(cmd.answer(), Answer::Panel | Answer::File);
        if opens && self.box_open(cmd) {
            return None;
        }
        let name = cmd.name();
        let of_tree = name.starts_with("tree_") || matches!(cmd, Command::SetTarget(_));
        if of_tree && !self.tree.open {
            return Some("the folder tree is hidden".to_string());
        }
        if self.playlist.is_empty() && !self.tiles_on() && !of_tree {
            return Some("no picture here".to_string());
        }
        let Answer::Shown(words) = cmd.answer() else {
            return None;
        };
        if name.starts_with("grid_") && self.mode != Mode::Grid {
            return Some("only in the grid".to_string());
        }
        if cmd.group() == "View" {
            let not = if self.tiles_on() {
                "not in the tiles"
            } else if self.collage_on() {
                "not in the collage"
            } else if self.video_shown().is_some() {
                "only on a picture"
            } else {
                ""
            };
            if !not.is_empty() {
                return Some(format!("{}: {not}", cmd.phrase()));
            }
        }
        let long = self.strip_limit().is_some();
        let words = match cmd {
            Command::ScrollTop if !long => "the first one already",
            Command::ScrollBottom if !long => "the last one already",
            Command::ScaleCycleNext | Command::ScaleCyclePrev => match self.view.mode {
                ScaleMode::Fit => "zoom: fit to window",
                ScaleMode::Fill => "zoom: fill window",
                ScaleMode::Actual => "zoom: actual size",
                ScaleMode::Width => "zoom: fit width",
                ScaleMode::Height => "zoom: fit height",
            },
            _ => words,
        };
        Some(words.to_string())
    }

    /// The picture's size on screen, as a factor: two scales that give the same one look the same.
    fn drawn_scale(&self) -> Option<f32> {
        let ready = self.prefetch.get(self.playlist.current_id()?)?;
        let (mut w, mut h) = ready.full_dims;
        if self.view.rotation_swaps_axes() {
            std::mem::swap(&mut w, &mut h);
        }
        let (aw, ah) = self.view_area;
        Some(base_scale(self.view.mode, w, h, aw, ah) * self.view.zoom)
    }

    /// Everything a command can change that the user sees, but for words: compared, never read.
    fn on_screen(&self) -> String {
        // a video does not move with the picture's view
        let picture = self.video_shown().is_none().then_some((
            self.drawn_scale(),
            self.view.pan,
            self.view.rotation_quarters,
        ));
        let view = (
            picture,
            self.tone,
            self.info_full,
            self.show_info,
            self.loupe,
        );
        let list = (
            self.playlist.generation(),
            self.playlist.cursor(),
            self.playlist.len(),
            self.playlist.marked_count(),
            self.mode,
            self.grid_names.on,
            self.grid_zoom.cell(),
            self.folder_view,
            (self.order_now(), self.turned),
        );
        let bars = (
            &self.list_filter.line,
            self.chrome,
            self.menu_bar_shown,
            self.filter_bar.typing,
            self.list_end.is_some(),
            self.help,
            self.pre_fullscreen_mode.is_some(),
            self.playing,
            self.paused,
        );
        let boxes = (
            self.palette_box.is_some(),
            self.settings.is_some(),
            self.open_menu.is_some(),
            self.dialog.is_some(),
            self.convert_chooser,
            self.shrink_prompt.is_some(),
            self.stats_plate.is_some(),
            self.exit_dialog,
            self.crop.is_some(),
        );
        let tree = (
            self.tree.open,
            self.tree.focused(),
            self.tree.cursor_dir(),
            self.tree.seen_rows(),
            self.tree.prompt_open(),
            self.tree.recent_open(),
        );
        let modes = (
            self.collage_seen(),
            self.compare_seen(),
            self.spreads.is_some(),
            self.tiles_seen(),
        );
        format!("{view:?}{list:?}{bars:?}{boxes:?}{tree:?}{modes:?}")
    }

    /// The compare view's panes, and which pane has which.
    fn compare_seen(&self) -> String {
        self.compare.as_ref().map_or_else(String::new, |c| {
            let pins: Vec<_> = c.pins.iter().map(|p| p.id).collect();
            format!(
                "{:?}{:?}{pins:?}{:?}{:?}",
                c.reference, c.view, c.slots, c.split
            )
        })
    }

    #[cfg(not(feature = "video"))]
    fn tiles_seen(&self) {}
}
