//! The Open dialog's right side (T-510; OPEN-A of round 5, D-427): the highlighted picture small, its
//! name, its size and date. Everything is read on threads, so a step in the list never waits for a
//! picture; one that is passed by before its turn is never read.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::UNIX_EPOCH;

use blik_core::config::Palette;
use blik_core::organize::{local_time, CaptureDate};
use blik_core::thumbs::{tier_for, Thumbnailer};
use blik_core::{units, ItemId, Source};
use eframe::egui;

use crate::strip_parts::draw_fitted;
use crate::style;

/// The panel's width, and the narrowest window that has it: the list keeps some 450 points.
pub(crate) const WIDTH: f32 = 270.0;
pub(crate) const LEAST_WINDOW: f32 = 900.0;
const PICTURE_H: f32 = 220.0;

/// The workers that read the previews, kept from one dialog to the next: ending them would wait for a
/// file on a network mount that does not answer.
pub(crate) struct Pool {
    thumbs: Thumbnailer,
    next: ItemId,
}

impl Pool {
    pub(crate) fn new(thumbs: Thumbnailer) -> Pool {
        Pool { thumbs, next: 0 }
    }

    /// The dialog closed: its pictures leave the memory, what still waits is not read.
    pub(crate) fn rest(&self) {
        self.thumbs.set_want(Vec::new(), tier_for(0.0));
        self.thumbs.clear();
    }
}

/// What one dialog shows at its right.
#[derive(Default)]
pub(crate) struct Preview {
    on: Option<PathBuf>,
    id: ItemId,
    tex: Option<egui::TextureHandle>,
    /// The size and date lines of `on`, once read.
    words: Option<[String; 2]>,
    /// The one file whose lines are being read; the next one starts when it answers.
    reading: Option<(PathBuf, Receiver<[String; 2]>)>,
    said: String,
}

/// Whether blik has a picture for the file: another kind of file is named, never opened.
fn has_picture(p: &Path) -> bool {
    blik_core::scan::is_image(p)
        || blik_core::scan::is_video(p)
        || blik_core::archive::is_book_name(p)
}

/// "4864 x 3648, 6.9 MiB" and the day it was taken, else the file's own.
fn read_words(p: &Path) -> [String; 2] {
    let Ok(meta) = std::fs::metadata(p) else {
        return ["cannot read it".to_string(), String::new()];
    };
    let facts = has_picture(p)
        .then(|| blik_core::stats::facts(p).ok())
        .flatten();
    let size = units::bytes(meta.len());
    let size = match facts.as_ref().and_then(|f| f.dims) {
        Some((w, h)) => format!("{w} x {h}, {size}"),
        None => size,
    };
    let when = |d: CaptureDate| {
        let (y, mo, day, h, mi) = (d.year, d.month, d.day, d.hour, d.minute);
        format!("{y:04}-{mo:02}-{day:02} {h:02}:{mi:02}")
    };
    let of_file = || {
        let secs = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        let day = local_time(i64::try_from(secs.as_secs()).ok()?)?;
        Some(format!("file of {}", when(day)))
    };
    let taken = facts.and_then(|f| f.date).map(when);
    [size, taken.or_else(of_file).unwrap_or_default()]
}

impl Preview {
    /// The panel for `entry`, the highlighted file (`None`: nothing, or a folder).
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        entry: Option<&Path>,
        pool: &mut Pool,
        p: &Palette,
        verbose: bool,
    ) {
        if self.on.as_deref() != entry {
            self.on = entry.map(Path::to_path_buf);
            (self.tex, self.words) = (None, None);
            pool.next += 1;
            self.id = pool.next;
        }
        let room = egui::vec2(ui.available_width(), PICTURE_H);
        let (slot, _) = ui.allocate_exact_size(room, egui::Sense::hover());
        let Some(path) = self.on.clone() else {
            let (font, ink) = (style::prop(style::SUB), style::faint_text(p));
            let words = "The highlighted picture\nis shown here";
            let middle = egui::Align2::CENTER_CENTER;
            ui.painter().text(slot.center(), middle, words, font, ink);
            return;
        };
        let ppp = ui.ctx().pixels_per_point();
        let mut shown = self.picture(ui, slot, &path, pool);
        if shown == "none" {
            let (font, ink) = (style::prop(style::SUB), style::faint_text(p));
            let middle = egui::Align2::CENTER_CENTER;
            ui.painter()
                .text(slot.center(), middle, "no picture", font, ink);
        } else if let (Some(tex), true) = (&self.tex, shown.is_empty()) {
            let r = draw_fitted(ui.painter(), slot, tex, ppp);
            let [x, y, w, h] = [r.min.x, r.min.y, r.width(), r.height()].map(|v| (v * ppp).round());
            shown = format!("picture at {x},{y},{w},{h}");
        }
        self.read(&path, ui.ctx());
        ui.add_space(8.0);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let line = |words: &str, size: f32, ink| {
            let text = egui::RichText::new(words).size(size).color(ink);
            egui::Label::new(text).truncate()
        };
        ui.add(line(&name, style::BODY, style::text(p)));
        let [size, date] = self.words.clone().unwrap_or_default();
        ui.add(line(&size, style::SUB, style::dim_text(p)));
        ui.add(line(&date, style::SUB, style::dim_text(p)));
        if verbose {
            let said = format!("{name}: {shown}; {size}; {date}");
            if said != self.said {
                println!("blik: dialog preview {said}");
                self.said = said;
            }
        }
    }

    /// The picture as a texture, asked for until it is there: "" once it is, else "waits" or "none".
    fn picture(&mut self, ui: &egui::Ui, slot: egui::Rect, path: &Path, pool: &Pool) -> String {
        if self.tex.is_some() {
            return String::new();
        }
        if !has_picture(path) || pool.thumbs.error(self.id).is_some() {
            return "none".to_string();
        }
        let tier = tier_for(slot.width().max(slot.height()) * ui.ctx().pixels_per_point());
        match pool.thumbs.get(self.id, tier) {
            Some(img) => {
                let size = [img.width as usize, img.height as usize];
                let mut rgba = std::borrow::Cow::Borrowed(&img.rgba);
                let space = crate::wide_colour::space();
                if space != blik_core::colour::Space::Srgb {
                    // the picture behind the dialog has the window in its space (T-460, T-526)
                    space.from_srgb(rgba.to_mut());
                }
                let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                let how = egui::TextureOptions::LINEAR;
                self.tex = Some(ui.ctx().load_texture("dialog-preview", pixels, how));
                String::new()
            }
            None => {
                let source = Source::File(path.to_path_buf());
                pool.thumbs.set_want(vec![(self.id, source)], tier);
                "waits".to_string()
            }
        }
    }

    /// The lines of `path`, from a thread; one file at a time, however fast the list is stepped through.
    fn read(&mut self, path: &Path, ctx: &egui::Context) {
        if let Some((of, rx)) = &self.reading {
            match rx.try_recv() {
                Ok(words) if of == path => self.words = Some(words),
                Err(TryRecvError::Empty) => return,
                // it ended without an answer: the same file would end the next one too, in every frame
                Err(TryRecvError::Disconnected) if of == path => {
                    self.words = Some(Default::default())
                }
                Ok(_) | Err(TryRecvError::Disconnected) => {}
            }
            self.reading = None;
        }
        if self.words.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (of, wake) = (path.to_path_buf(), ctx.clone());
        let spawned = std::thread::Builder::new()
            .name("blik-preview-facts".into())
            .spawn(move || {
                if tx.send(read_words(&of)).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => self.reading = Some((path.to_path_buf(), rx)),
            Err(_) => self.words = Some(Default::default()),
        }
    }
}
