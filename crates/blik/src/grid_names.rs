//! The names under the grid's pictures (T-514, D-422): shift+n and `[grid] names` show them, `[grid] name_format`
//! says what stands there. What a name needs from the file is read off the window's thread, for the
//! pictures on screen only.

use std::collections::HashMap;
use std::path::PathBuf;

use blik_core::cell_name::{self, Facts, Format};
use blik_core::pass::Pass;
use blik_core::playlist::Item;
use blik_core::ItemId;
use eframe::egui;

use crate::style;

/// The height a name takes under its picture.
pub(crate) const FOOT: f32 = 18.0;
const WORKERS: usize = 4;

pub(crate) struct Names {
    pub(crate) on: bool,
    format: Format,
    facts: HashMap<ItemId, Facts>,
    pass: Option<Pass<Facts>>,
    /// The pictures the pass reads, by their file.
    ids: HashMap<PathBuf, ItemId>,
    /// The words last said in the `--verbose` line.
    said: Vec<String>,
}

impl Names {
    pub(crate) fn new(on: bool, format: Format) -> Names {
        Names {
            on,
            format,
            facts: HashMap::new(),
            pass: None,
            ids: HashMap::new(),
            said: Vec::new(),
        }
    }

    /// What each cell is higher by.
    pub(crate) fn foot(&self) -> f32 {
        if self.on {
            FOOT
        } else {
            0.0
        }
    }

    /// Whether the names wait for the XMP files (the stars' and the filter's read).
    pub(crate) fn wants_sidecars(&self) -> bool {
        self.on && self.format.reads_sidecars()
    }

    /// Another list, or its files changed: read again.
    pub(crate) fn forget(&mut self) {
        self.facts.clear();
        self.pass = None;
        self.ids.clear();
    }

    /// blik changed the file of `id`.
    pub(crate) fn edited(&mut self, id: ItemId) {
        self.facts.remove(&id);
    }

    /// A grid frame: take what was read, ask for the pictures `on_screen` not read yet. Scrolled away, the
    /// read before stops.
    pub(crate) fn sync<'a>(
        &mut self,
        on_screen: impl Iterator<Item = &'a Item>,
        ctx: &egui::Context,
    ) {
        if !self.on || !self.format.reads_files() {
            return;
        }
        if let Some(pass) = &mut self.pass {
            for r in pass.take() {
                if let Some(id) = self.ids.get(&r.path) {
                    self.facts.insert(*id, r.got);
                }
            }
            if pass.finished() {
                self.pass = None;
                self.ids.clear();
            }
        }
        let unread: Vec<(PathBuf, ItemId)> = on_screen
            .filter(|it| !self.facts.contains_key(&it.id))
            .filter_map(|it| Some((it.source.path()?.to_path_buf(), it.id)))
            .collect();
        if unread.iter().all(|(p, _)| self.ids.contains_key(p)) {
            return;
        }
        let paths = unread.iter().map(|(p, _)| p.clone()).collect();
        self.ids = unread.into_iter().collect();
        let wake = ctx.clone();
        // no thread to be had: the names stay without the file's part
        self.pass = Pass::start("blik-names", paths, WORKERS, cell_name::read, move || {
            wake.request_repaint()
        })
        .ok();
    }

    /// The words under `it`; its rating and label come from the XMP file `side`.
    pub(crate) fn words(&self, it: &Item, side: Option<&blik_core::filter::Facts>) -> String {
        let none = Facts::default();
        self.format.fill(
            &it.source.label(),
            self.facts.get(&it.id).unwrap_or(&none),
            side.and_then(|s| s.rating),
            side.and_then(|s| s.label.as_deref()),
        )
    }

    /// `--verbose`: the words on screen, when they changed.
    pub(crate) fn say(&mut self, first: usize, words: Vec<String>) {
        if words == self.said {
            return;
        }
        if words.is_empty() {
            println!("blik: grid names off");
        } else {
            println!("blik: grid names from {first}: {}", words.join(" | "));
        }
        self.said = words;
    }
}

/// One name in the foot of the cell `at`: centred, one line, its end cut.
pub(crate) fn draw(
    painter: &egui::Painter,
    at: egui::Rect,
    words: &str,
    p: &blik_core::config::Palette,
) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        words.to_string(),
        style::prop(style::SUB),
        style::dim_text(p),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(at.width());
    let galley = painter.layout_job(job);
    let x = at.center().x - galley.size().x / 2.0;
    let y = at.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(x.round(), y.round()), galley, style::dim_text(p));
}
