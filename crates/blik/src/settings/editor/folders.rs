//! The folders of the keys 1 to 9 (`[targets]`): a field and a way to look for one. Whether a folder is there is asked on a thread
//! of its own, for a disk in the network may take its time.

use super::*;
use blik_core::config::draft::as_written;
use blik_core::input::Command;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

type News = (PathBuf, bool);

/// What is known of the folders so far: `None` while it is asked.
#[derive(Default)]
pub(super) struct Looks {
    seen: HashMap<PathBuf, Option<bool>>,
    news: Option<(mpsc::Sender<News>, mpsc::Receiver<News>)>,
}

impl Looks {
    /// Whether `dir` is there; asks once.
    fn is_there(&mut self, dir: &Path, ctx: &egui::Context) -> Option<bool> {
        let (tx, rx) = self.news.get_or_insert_with(mpsc::channel);
        while let Ok((dir, there)) = rx.try_recv() {
            self.seen.insert(dir, Some(there));
        }
        if let Some(known) = self.seen.get(dir) {
            return *known;
        }
        self.seen.insert(dir.to_path_buf(), None);
        let (dir, tx, ctx) = (dir.to_path_buf(), tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let there = dir.is_dir();
            blik_core::besteffort::send(&tx, (dir, there));
            ctx.request_repaint();
        });
        None
    }
}

pub(super) fn lines() -> Vec<Vec<Spot>> {
    (1..=9)
        .map(|n| vec![Spot::Folder(n), Spot::Choose(n)])
        .collect()
}

impl Settings {
    pub(super) fn paint_folders(&mut self, ui: &mut egui::Ui, d: &mut Drawing) {
        let ready = self.key_of(Command::ToggleCullArm);
        let ready = ready.map_or(String::new(), |k| {
            format!(" {k} switches the keys on and off.")
        });
        let says_it = format!(
            "The key moves the picture there, shift + key copies it.{ready} A missing folder is created with the first picture."
        );
        sentence(ui, d, &says_it);
        ui.add_space(4.0);
        for n in 1..=9 {
            self.paint_folder(ui, d, n);
        }
    }

    fn paint_folder(&mut self, ui: &mut egui::Ui, d: &mut Drawing, n: u8) {
        let is = self.draft.folder(n);
        let there = is.dir.as_ref();
        let there = there.and_then(|dir| self.own.looks.is_there(dir, ui.ctx()));
        let mut notes = Vec::new();
        if there == Some(false) {
            notes.push("Does not exist yet".to_string());
        }
        if is.by_tree {
            notes.push("Set in the folder tree".to_string());
        }
        let here = matches!(self.at, At::Own(Spot::Folder(k) | Spot::Choose(k)) if k == n);
        let high = if notes.is_empty() { 44.0 } else { 62.0 };
        let changed = self.own_marks(Spot::Folder(n)).1;
        let Some(r) = self.own_row(ui, d, (Spot::Folder(n), here, changed), high) else {
            return;
        };
        let mid = r.top() + 22.0;
        let key = Rect::from_center_size(pos2(r.left() + 33.0, mid), egui::Vec2::splat(BACK));
        ui.painter()
            .rect(key, 4.0, d.rest, d.line, egui::StrokeKind::Inside);
        let font = style::mono(style::BODY);
        let centre = egui::Align2::CENTER_CENTER;
        ui.painter()
            .text(key.center(), centre, n.to_string(), font, d.text);
        let w = wide(ui, words::BROWSE, style::BODY) + 24.0;
        let choose = Rect::from_center_size(pos2(r.right() - GAP - w / 2.0, mid), vec2(w, FIELD_H));
        self.own_button(ui, d, choose, Spot::Choose(n), words::BROWSE, Face::Plain);
        let arrow = pos2(choose.left() - GAP - BACK / 2.0, mid);
        if is.dir.is_some() {
            let words = format!("Key {n}: remove the folder");
            self.own_back(ui, d, arrow, Spot::Folder(n), &words);
        }
        let field = Rect::from_x_y_ranges(
            key.right() + 10.0..=arrow.x - BACK / 2.0 - GAP,
            mid - FIELD_H / 2.0..=mid + FIELD_H / 2.0,
        );
        let name = format!("Folder for key {n}");
        let empty = words::NONE;
        self.own_field(ui, d, field, Spot::Folder(n), name, empty, true);
        if !notes.is_empty() {
            let at = Rect::from_x_y_ranges(
                field.left()..=r.right() - GAP,
                r.top() + 40.0..=r.top() + 56.0,
            );
            let font = style::prop(style::SUB);
            d.put(ui, at, &notes.join(". "), font, d.faint);
        }
    }
}

impl App {
    /// The list of folders, for the key `n`. The settings step back while it is up.
    pub(super) fn settings_choose(&mut self, s: &mut Settings, n: u8, ctx: &egui::Context) {
        let is = s.draft.folder(n).dir;
        let known = is.filter(|d| s.own.looks.is_there(d, ctx) == Some(true));
        self.open_slot_dialog(n, known, ctx);
        s.away = self.dialog.is_some();
    }

    /// A folder was picked there.
    pub(crate) fn settings_chosen(&mut self, n: u8, dir: &Path, ctx: &egui::Context) {
        let Some(mut s) = self.settings.take() else {
            return;
        };
        let step = s.draft.set_folder(n, &as_written(dir));
        self.settings_step(&mut s, step, ctx);
        self.settings = Some(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answer comes from another thread, and a folder is asked about once.
    #[test]
    fn a_folder_is_looked_for_beside_the_window() {
        let ctx = egui::Context::default();
        let dir = std::env::temp_dir();
        let mut looks = Looks::default();
        assert_eq!(looks.is_there(&dir, &ctx), None);
        let gone = dir.join("blik-no-such-folder");
        assert_eq!(looks.is_there(&gone, &ctx), None);
        let (_, rx) = looks.news.as_ref().unwrap();
        // the second question has the first answer already where that thread was the quicker one
        while looks.seen.values().any(Option::is_none) {
            let (d, there) = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
            looks.seen.insert(d, Some(there));
        }
        assert_eq!(looks.is_there(&dir, &ctx), Some(true));
        assert_eq!(looks.is_there(&gone, &ctx), Some(false));
        let (_, rx) = looks.news.as_ref().unwrap();
        assert!(rx.try_recv().is_err(), "asked again");
    }
}
