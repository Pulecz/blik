//! The view selector and the pictures and videos switch (T-612, D-509): which view a folder has, and what the toolbar
//! shows for it.

use blik_core::chrome::{KINDS, VIEWS};
use blik_core::details::FolderView;
use blik_core::filter::ListFilter;
use blik_core::input::{Command, Mode};
use blik_core::natural_path_cmp;
use eframe::egui;

use crate::chrome::face;
use crate::{style, App};

/// The gap between the buttons of one choice: they read as one.
const JOINED: f32 = 1.0;
/// The groups behind the selector take about this much, until a frame has told.
pub(crate) const REST: f32 = 700.0;

/// What the toolbar and the headings ask of the whole list, worked out once a change of it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ListKnown {
    at: Option<u64>,
    /// Pictures and videos, the ones a filter hides too.
    pub(crate) both_kinds: bool,
    /// It stands by name: from the last one or from the first.
    pub(crate) named: Option<bool>,
}

/// Whether `names` stand in order, from the last one or from the first; `None` for neither.
fn stands_by_name<'a>(paths: impl Iterator<Item = &'a std::path::Path> + Clone) -> Option<bool> {
    let pairs = || paths.clone().zip(paths.clone().skip(1));
    if pairs().all(|(a, b)| natural_path_cmp(a, b).is_le()) {
        return Some(false);
    }
    pairs()
        .all(|(a, b)| natural_path_cmp(a, b).is_ge())
        .then_some(true)
}

impl App {
    pub(crate) fn list_known(&mut self) -> ListKnown {
        let now = Some(self.playlist.changes());
        if self.list_known.at != now {
            let shown = || self.playlist.items().iter();
            let all = shown().chain(self.list_filter.aside_items());
            let (mut videos, mut others) = (false, false);
            for it in all {
                let video = it.source.path().is_some_and(blik_core::scan::is_video);
                videos |= video;
                others |= !video;
            }
            let paths = shown().filter_map(|it| it.source.path());
            self.list_known = ListKnown {
                at: now,
                both_kinds: videos && others,
                named: stands_by_name(paths),
            };
        }
        self.list_known
    }

    /// The picture, or its folder in `view`.
    pub(crate) fn view_to(&mut self, view: Option<FolderView>) {
        if let Some(v) = view {
            self.set_folder_view(v);
            // a controller's window is no choice of the user's
            if !self.controlled {
                self.session.view = Some(v);
                self.view_picked = true;
            }
        }
        if view.is_some() != (self.mode == Mode::Grid) {
            self.toggle_grid();
        }
    }

    /// What a folder looks like from now on.
    pub(crate) fn set_folder_view(&mut self, v: FolderView) {
        if self.folder_view == v {
            return;
        }
        self.folder_view = v;
        self.grid_shape.set_rows(v == FolderView::Rows);
        self.grid_zoom.set_lines(v == FolderView::Details);
        // the cursor's picture comes into view at once, in cells nobody has seen yet
        self.grid_scroll_to_cursor = true;
        self.grid_painted = false;
        if self.verbose {
            println!("blik: view {}", v.name());
        }
    }

    /// The view picked last, where neither the config names one nor a controller has the window.
    pub(crate) fn take_last_view(&mut self) {
        if self.controlled || self.folder_view_set {
            return;
        }
        if let Some(v) = self.session.view {
            self.set_folder_view(v);
        }
    }

    /// The command that is on in the selector.
    fn view_now(&self) -> Command {
        match self.mode {
            Mode::Grid => Command::ViewTo(self.folder_view),
            _ => Command::ViewPicture,
        }
    }

    /// How wide the selector is with a button for each view.
    pub(crate) fn views_width(&self, ui: &egui::Ui) -> f32 {
        let s = ui.spacing();
        let each = 2.0 * s.button_padding.x + style::LARGE + s.icon_spacing;
        let words: f32 = VIEWS
            .iter()
            .map(|c| {
                let font = style::prop(style::BODY);
                let ink = style::text(&self.palette);
                let galley = ui.painter().layout_no_wrap(word(*c), font, ink);
                galley.size().x + each
            })
            .sum();
        words + JOINED * (VIEWS.len() - 1) as f32 + 1.0
    }

    /// The selector: a button for each view, or one that opens the list of them.
    pub(crate) fn view_buttons(
        &self,
        ui: &mut egui::Ui,
        wide: bool,
        icons: bool,
        picked: &mut Option<Command>,
        rects: &mut Vec<(&'static str, egui::Rect)>,
    ) {
        if wide {
            self.joined(ui, VIEWS, icons, picked, rects);
            return;
        }
        let now = self.view_now();
        let words = egui::RichText::new(word(now)).size(style::BODY);
        let button = match now.icon().filter(|_| icons) {
            Some(icon) => egui::Button::new((
                face(icon, "", true, style::LARGE),
                words,
                face("caret-down", "", true, style::SUB),
            )),
            None => egui::Button::new(words),
        };
        let rows = |ui: &mut egui::Ui| {
            let mut row = |c: &Command| self.menu_row(ui, *c, false, picked);
            let rows = VIEWS.iter().map(&mut row).collect();
            self.say_rows(ui, "menu views", &rows);
        };
        let (resp, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, rows);
        let r = resp.on_hover_text("How the folder is shown").rect;
        rects.push(("views", r));
    }

    /// The pictures and videos switch.
    pub(crate) fn kind_buttons(
        &self,
        ui: &mut egui::Ui,
        picked: &mut Option<Command>,
        rects: &mut Vec<(&'static str, egui::Rect)>,
    ) {
        self.joined(ui, KINDS, false, picked, rects);
    }

    /// Buttons with words of which one is on.
    fn joined(
        &self,
        ui: &mut egui::Ui,
        all: &[Command],
        icons: bool,
        picked: &mut Option<Command>,
        rects: &mut Vec<(&'static str, egui::Rect)>,
    ) {
        let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, JOINED);
        for &cmd in all {
            let words = egui::RichText::new(word(cmd)).size(style::BODY);
            let button = match cmd.icon().filter(|_| icons) {
                Some(icon) => egui::Button::new((face(icon, "", true, style::LARGE), words)),
                None => egui::Button::new(words),
            };
            let label = match cmd {
                Command::ViewTo(FolderView::Rows) => "Rows, every picture in its own shape".into(),
                Command::ViewTo(FolderView::Details) => {
                    "Details, a line for each file and headings that sort".into()
                }
                _ => cmd.label(),
            };
            let key = self.key_of(cmd);
            let tip = match key.is_empty() {
                true => label,
                false => format!("{label} ({key})"),
            };
            let on = self.command_on(cmd, false);
            // as high as its neighbours with an icon
            let button = button.min_size(egui::vec2(0.0, style::LARGE + style::STEP));
            let resp = ui.add(button.selected(on)).on_hover_text(tip);
            if resp.clicked() {
                *picked = Some(cmd);
            }
            rects.push((cmd.name(), resp.rect));
        }
        ui.spacing_mut().item_spacing.x = gap;
    }
}

/// A choice's word on its button.
fn word(cmd: Command) -> String {
    match cmd {
        Command::FilterTo(ListFilter::AnyKind) => "all".into(),
        Command::FilterTo(ListFilter::Pictures) => "pictures".into(),
        Command::FilterTo(ListFilter::Videos) => "videos".into(),
        _ => cmd.label().to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_list_stands_by_name_from_either_end_or_not_at_all() {
        let of = |names: &[&'static str]| {
            let names = names.to_vec();
            stands_by_name(names.iter().map(|n| Path::new(*n)))
        };
        assert_eq!(of(&["/a/2.jpg", "/a/10.jpg", "/a/b.jpg"]), Some(false));
        assert_eq!(of(&["/a/b.jpg", "/a/10.jpg", "/a/2.jpg"]), Some(true));
        assert_eq!(of(&["/a/2.jpg", "/a/b.jpg", "/a/10.jpg"]), None);
        assert_eq!(of(&["/a/2.jpg"]), Some(false));
    }

    #[test]
    fn every_choice_has_a_word_of_its_own() {
        let all: Vec<String> = VIEWS.iter().chain(KINDS).map(|c| word(*c)).collect();
        let want = [
            "picture", "grid", "rows", "details", "all", "pictures", "videos",
        ];
        assert_eq!(all, want);
    }
}
