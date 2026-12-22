//! The line below the grid (T-514, D-422): the place and the name of the selected picture, the marked ones with
//! their size, the filter, the order and the cells' size. A message stands in it instead of the name. The minimal
//! chrome and full screen show it only while something is marked or filtered; else they keep the plates.

use std::collections::HashMap;
use std::path::PathBuf;

use blik_core::chrome::Chrome;
use blik_core::filter::ListFilter;
use blik_core::pass::Pass;
use blik_core::playlist::Playlist;
use blik_core::{units, ItemId, SortKey};
use eframe::egui;

use crate::{color, style, App, Mode, SortBy};

const HEIGHT: f32 = 24.0;
const GAP: f32 = 16.0;
const WORKERS: usize = 4;

/// The marked files' size together, read off the window's thread once a file.
#[derive(Default)]
pub(crate) struct MarkedSize {
    sizes: HashMap<ItemId, u64>,
    pass: Option<Pass<u64>>,
    ids: HashMap<PathBuf, ItemId>,
    /// The marks' change count the sum is for.
    at: Option<u64>,
    sum: Option<u64>,
}

/// A file's size, 0 for one that is gone.
fn size_of(path: &std::path::Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

impl MarkedSize {
    /// The marked files' bytes; `None` while some are not read yet.
    fn of(&mut self, list: &Playlist, ctx: &egui::Context) -> Option<u64> {
        let mut came = false;
        if let Some(pass) = &mut self.pass {
            for r in pass.take() {
                if let Some(id) = self.ids.get(&r.path) {
                    self.sizes.insert(*id, r.got);
                    came = true;
                }
            }
            if pass.finished() {
                self.pass = None;
            }
        }
        if self.at == Some(list.marked_changes()) && !came {
            return self.sum;
        }
        self.at = Some(list.marked_changes());
        let marked = || list.items().iter().filter(|it| list.is_marked(it.id));
        let unread: HashMap<PathBuf, ItemId> = marked()
            .filter(|it| !self.sizes.contains_key(&it.id))
            .filter_map(|it| Some((it.source.path()?.to_path_buf(), it.id)))
            .collect();
        if unread.is_empty() {
            self.pass = None;
            self.sum = Some(marked().filter_map(|it| self.sizes.get(&it.id)).sum());
        } else {
            self.sum = None;
            if self.pass.is_none() || unread.keys().any(|p| !self.ids.contains_key(p)) {
                let paths = unread.keys().cloned().collect();
                self.ids = unread;
                let wake = ctx.clone();
                self.pass = Pass::start("blik-marked", paths, WORKERS, size_of, move || {
                    wake.request_repaint()
                })
                .ok();
            }
        }
        self.sum
    }

    /// blik changed the file of `id`.
    pub(crate) fn edited(&mut self, id: ItemId) {
        self.sizes.remove(&id);
        self.at = None;
    }

    /// Another list.
    pub(crate) fn forget(&mut self) {
        *self = MarkedSize::default();
    }
}

impl App {
    /// The list's order in two words, on the line and on the toolbar's button.
    pub(crate) fn order_words(&self) -> &'static str {
        if self.sharp_base.is_none() {
            return match self.sort {
                SortKey::Natural | SortKey::Name => "by name",
                SortKey::MTime => "by file time",
                SortKey::Size => "by size",
            };
        }
        match self.sort_by {
            SortBy::Sharp => "sharpest first",
            SortBy::Colour => "by colour",
            SortBy::Time => "by time",
        }
    }

    /// Whether the line stands below the grid in this frame.
    fn grid_line_shows(&self, fullscreen: bool) -> bool {
        let bare = fullscreen || self.chrome == Chrome::Minimal;
        self.grid_line
            && self.mode == Mode::Grid
            && !self.tiles_on()
            && !self.playlist.is_empty()
            && (!bare
                || self.playlist.marked_count() > 0
                || self.list_filter.state != ListFilter::All)
    }

    /// The line, as a panel across the whole window: before the tree and the content are laid out.
    pub(crate) fn draw_grid_line(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let fullscreen = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
        self.grid_line_on = self.grid_line_shows(fullscreen);
        if !self.grid_line_on {
            if self.verbose && self.grid_line_said.take().is_some() {
                println!("blik: grid line hidden");
            }
            return;
        }
        let marked = self.playlist.marked_count();
        let size = if marked > 0 {
            self.marked_size.of(&self.playlist, ctx)
        } else {
            None
        };
        let p = self.palette;
        let n = self.playlist.len();
        let place = |k: usize| format!("{k} of {n}");
        let at = place(self.playlist.cursor() + 1);
        let marks = match (marked, size) {
            (0, _) => String::new(),
            (m, None) => format!("{m} marked"),
            (m, Some(s)) => format!("{m} marked, {}", units::bytes(s)),
        };
        let filter = match self.list_filter.state {
            ListFilter::All => String::new(),
            f => {
                let total = n + self.list_filter.hidden();
                format!("{}, {n} of {total}", f.label(self.rated_min))
            }
        };
        let order = self.order_words();
        let cells = format!("cells {}", self.grid_zoom.cell());
        let name = self
            .playlist
            .current()
            .map_or_else(String::new, |it| it.source.label());
        let alert = self.status_alert
            || (self.status_alert_shown && self.status.as_ref() == self.status_shown.as_ref());
        // left to right: words and ink; the first gives way when room is short
        let left = match &self.status {
            Some(line) if alert => vec![(line.clone(), style::alert(&p))],
            Some(line) => vec![(line.clone(), style::text(&p))],
            None => vec![(name, style::dim_text(&p)), (marks, color(p.mark))],
        };
        let right = [
            (cells, style::faint_text(&p)),
            (order.to_string(), style::dim_text(&p)),
            (filter, color(p.accent)),
        ];
        let progress = self.status.as_deref().and_then(|s| self.status_progress(s));
        if self.verbose {
            let words: Vec<&str> = std::iter::once(at.as_str())
                .chain(left.iter().map(|l| l.0.as_str()))
                .chain(right.iter().rev().map(|r| r.0.as_str()))
                .filter(|w| !w.is_empty())
                .collect();
            let said = words.join(" | ");
            if self.grid_line_said.as_ref() != Some(&said) {
                println!("blik: grid line: {said}");
                self.grid_line_said = Some(said);
            }
        }
        let frame = egui::Frame::NONE.fill(color(p.panel_background));
        egui::Panel::bottom("grid_line")
            .frame(frame)
            .exact_size(HEIGHT)
            .show_separator_line(false)
            .show(ui, |ui| {
                let on = ui.max_rect();
                let painter = ui.painter();
                painter.hline(
                    on.x_range(),
                    on.min.y + 0.5,
                    ui.visuals().widgets.noninteractive.bg_stroke,
                );
                let text = |words: &str, ink, room: f32| {
                    let font = style::prop(style::BODY);
                    let mut job =
                        egui::text::LayoutJob::simple_singleline(words.to_string(), font, ink);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
                    painter.layout_job(job)
                };
                let put = |x: f32, g: std::sync::Arc<egui::Galley>| {
                    let y = (on.center().y - g.size().y / 2.0).round();
                    painter.galley(egui::pos2(x.round(), y), g, style::text(&p));
                };
                // the place as wide as its widest, so the rest stays where it is while the cursor moves
                let wide = text(&place(n), style::text(&p), on.width()).size().x;
                let mut x = on.min.x + style::MARGIN;
                put(x, text(&at, style::text(&p), on.width()));
                x += wide + GAP;
                let mut end = on.max.x - style::MARGIN;
                for (words, ink) in right.iter().filter(|(w, _)| !w.is_empty()) {
                    let g = text(words, *ink, on.width());
                    if end - g.size().x < x + on.width() * 0.25 {
                        break;
                    }
                    end -= g.size().x;
                    put(end, g);
                    end -= GAP;
                }
                // the marks keep their width, a long name is cut in front of them
                let after = left.get(1).filter(|(w, _)| !w.is_empty());
                let after = after.map(|(words, ink)| text(words, *ink, end - x));
                let kept = after.as_ref().map_or(0.0, |g| g.size().x + GAP);
                let (words, ink) = &left[0];
                let g = text(words, *ink, end - x - kept);
                let w = g.size().x;
                put(x, g);
                if let Some(g) = after {
                    put(x + w + GAP, g);
                }
                // a running tool's share done, along the line's bottom edge as on the plate (D-200)
                if let Some(f) = progress {
                    let bar = egui::Rect::from_min_size(
                        egui::pos2(on.min.x, on.max.y - 3.0),
                        egui::vec2(on.width() * f, 3.0),
                    );
                    painter.rect_filled(bar, 0.0, color(p.accent));
                }
            });
    }
}
