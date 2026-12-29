//! The names under the grid's pictures (T-514, D-422): shift+n and `[grid] names` show them, `[grid] name_format`
//! says what stands there. What a name needs from the file is `file_facts.rs`'s.

use blik_core::cell_name::{Facts, Format};
use blik_core::playlist::Item;
use eframe::egui;

use crate::style;

/// The height a name takes under its picture.
pub(crate) const FOOT: f32 = 18.0;

pub(crate) struct Names {
    pub(crate) on: bool,
    pub(crate) format: Format,
    /// The words last said in the `--verbose` line.
    said: Vec<String>,
}

impl Names {
    pub(crate) fn new(on: bool, format: Format) -> Names {
        Names {
            on,
            format,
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

    /// Whether they say something that stands in the files.
    pub(crate) fn wants_facts(&self) -> bool {
        self.on && self.format.reads_files()
    }

    /// The words under `it` with what its file told; its rating and label come from the XMP file `side`.
    pub(crate) fn words(
        &self,
        it: &Item,
        facts: Option<&Facts>,
        side: Option<&blik_core::filter::Facts>,
    ) -> String {
        let none = Facts::default();
        self.format.fill(
            &it.source.label(),
            facts.unwrap_or(&none),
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
    let job = style::one_line(
        words,
        style::prop(style::SUB),
        style::dim_text(p),
        at.width(),
    );
    let galley = painter.layout_job(job);
    let x = at.center().x - galley.size().x / 2.0;
    let y = at.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(x.round(), y.round()), galley, style::dim_text(p));
}
