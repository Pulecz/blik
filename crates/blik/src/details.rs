//! The details list (T-613, D-510): a line a file with a small picture and what `blik_core::details` says of it, under
//! headings that sort. For the keys, the clicks, the marks and the drags it is the grid with one column (`grid.rs`).

use blik_core::config::Palette;
use blik_core::details::{self, Column, Place, PAD};
use blik_core::input::{Mode, OrderPick};
use eframe::egui;

use crate::{chrome, color, grid, style, App};

/// The headings' height.
pub(crate) const HEAD: f32 = 26.0;
/// The mark's strip at a line's left edge.
const MARK_W: f32 = 4.0;

/// What the list last said under `--verbose`.
#[derive(Default)]
pub(crate) struct Said {
    headings: String,
    lines: String,
}

/// The words of a column in `at`: at its right edge for numbers, cut where it ends.
fn words_in(painter: &egui::Painter, at: egui::Rect, right: bool, words: &str, ink: egui::Color32) {
    let job = style::one_line(words, style::prop(style::BODY), ink, at.width());
    let galley = painter.layout_job(job);
    let x = match right {
        true => at.max.x - galley.size().x,
        false => at.min.x,
    };
    let y = at.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(x.round(), y.round()), galley, ink);
}

/// Where a column's words go on a line or in the headings at `at`.
fn inside(at: egui::Rect, p: &Place) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(at.min.x + p.x + PAD, at.min.y),
        egui::pos2(at.min.x + p.x + p.w - PAD, at.max.y),
    )
}

/// The headings across `at`, over lines `line` high: where each is, and the one clicked. `now` is the column the list
/// is sorted by, and whether from its largest or last.
fn headings(
    ui: &egui::Ui,
    at: egui::Rect,
    line: f32,
    now: Option<(Column, bool)>,
    icons: bool,
    p: &Palette,
) -> (Vec<(Column, egui::Rect)>, Option<Column>) {
    let painter = ui.painter();
    painter.rect_filled(at, 0.0, color(p.panel_background));
    let states = p.states(p.panel_background);
    let mut rects = Vec::new();
    let mut clicked = None;
    for place in details::places(at.width(), line) {
        let c = place.column;
        let on = egui::Rect::from_min_size(
            egui::pos2(at.min.x + place.x, at.min.y),
            egui::vec2(place.w, at.height()),
        );
        let id = ui.scope_id().with(("details heading", c.heading()));
        let resp = ui.interact(on, id, egui::Sense::CLICK);
        if resp.clicked() {
            clicked = Some(c);
        }
        if resp.hovered() {
            painter.rect_filled(on, 0.0, color(states.hover));
            ui.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let sorted = now.filter(|(by, _)| *by == c).map(|(_, down)| down);
        let ink = match sorted {
            Some(_) => style::text(p),
            None => style::dim_text(p),
        };
        let mut words = inside(at, &place);
        // the arrow behind the words, in front of them where they stand at the right
        if let Some(down) = sorted {
            let font = style::prop(style::BODY);
            let w = painter.layout_no_wrap(c.heading().into(), font, ink).size();
            let x = match c.at_the_right() {
                true => (words.max.x - w.x - 10.0).max(words.min.x),
                false => (words.min.x + w.x + 10.0).min(words.max.x),
            };
            let (icon, word) = if down {
                ("caret-down", "v")
            } else {
                ("caret-up", "^")
            };
            let mid = egui::pos2(x, words.center().y);
            chrome::paint_icon(painter, mid, icon, word, style::SUB, ink, icons);
        }
        words.max.x = words.max.x.max(words.min.x);
        words_in(painter, words, c.at_the_right(), c.heading(), ink);
        rects.push((c, on));
    }
    let edge = egui::Stroke::new(1.0, color(states.divider));
    painter.hline(at.x_range(), at.max.y - 0.5, edge);
    (rects, clicked)
}

impl App {
    /// The folder is on screen as the details list.
    pub(crate) fn details_shown(&self) -> bool {
        self.mode == Mode::Grid && self.folder_view == details::FolderView::Details
    }

    /// The column the list is sorted by, and whether from its largest or last. The list's own order counts as by name
    /// when it is.
    pub(crate) fn heading_now(&mut self) -> Option<(Column, bool)> {
        match self.order_now() {
            OrderPick::List if !self.turned => {
                self.list_known().named.map(|down| (Column::Name, down))
            }
            by => {
                let column = Column::ALL.into_iter().find(|c| c.order() == by)?;
                Some((column, by.largest_first() != self.turned))
            }
        }
    }

    /// The headings, before the lines take the rest of `ui`.
    pub(crate) fn details_headings(&mut self, ui: &mut egui::Ui, icons: bool) {
        let at = egui::Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            egui::vec2(ui.available_width(), HEAD),
        );
        ui.advance_cursor_after_rect(at);
        let now = self.heading_now();
        let line = self.grid_zoom.cell();
        let (rects, clicked) = headings(ui, at, line, now, icons, &self.palette);
        if let Some(c) = clicked {
            // the second click on one turns it round
            let turned = match (now, self.order_now()) {
                (Some((by, down)), OrderPick::List) if by == c => !down,
                (Some((by, _)), _) if by == c => !self.turned,
                _ => false,
            };
            self.order_facing(c.order(), turned, ui.ctx());
            ui.ctx().request_repaint();
        }
        if self.verbose {
            let each: Vec<String> = rects
                .iter()
                .map(|(c, r)| {
                    let by = match now {
                        Some((by, true)) if by == *c => " down",
                        Some((by, false)) if by == *c => " up",
                        _ => "",
                    };
                    let [x, y, w, h] = [r.min.x, r.min.y, r.width(), r.height()].map(f32::round);
                    format!("{}{by} {x},{y},{w},{h}", c.heading())
                })
                .collect();
            let said = each.join("; ");
            if said != self.details_said.headings {
                println!("blik: details headings: {said}");
                self.details_said.headings = said;
            }
        }
    }

    /// Picture `idx`'s line at `at`; what it says.
    pub(crate) fn details_line(
        &self,
        painter: &egui::Painter,
        at: egui::Rect,
        idx: usize,
        hovered: bool,
        icons: bool,
    ) -> String {
        let Some(it) = self.playlist.items().get(idx) else {
            return String::new();
        };
        let p = &self.palette;
        let states = p.states(p.grid_background);
        let cursor = idx == self.playlist.cursor();
        if cursor {
            painter.rect_filled(at, 0.0, color(states.selected));
        } else if hovered {
            painter.rect_filled(at, 0.0, color(states.hover));
        }
        let edge = egui::Stroke::new(1.0, color(states.divider));
        painter.hline(at.x_range(), at.max.y - 0.5, edge);
        let small = egui::Rect::from_min_size(
            at.min + egui::vec2(MARK_W + 2.0, 3.0),
            egui::vec2(
                details::picture_width(at.height()) - MARK_W - 2.0,
                at.height() - 7.0,
            ),
        );
        grid::draw_picture(painter, small, it, icons, self);
        let name = it.source.label();
        let stars = it
            .source
            .path()
            .and_then(|path| self.list_filter.stars(path));
        let none = blik_core::cell_name::Facts::default();
        let facts = self.file_facts.get(it.id).unwrap_or(&none);
        let places = details::places(
            at.width() + blik_core::grid_layout::SCROLLBAR_W,
            at.height(),
        );
        let mut said = Vec::with_capacity(places.len());
        for place in &places {
            let words = place.column.words(&name, facts, stars);
            let on = inside(at, place);
            match (place.column, stars) {
                (Column::Rating, Some(n)) if icons => {
                    chrome::paint_stars(painter, on, n, color(p.mark));
                }
                (Column::Name, _) => words_in(painter, on, false, &words, style::text(p)),
                (c, _) => words_in(painter, on, c.at_the_right(), &words, style::dim_text(p)),
            }
            said.push(words);
        }
        if cursor {
            painter.rect_stroke(
                at,
                0.0,
                egui::Stroke::new(2.0, color(p.accent)),
                egui::StrokeKind::Inside,
            );
        }
        // over the cursor's outline: the one line can be both
        if self.playlist.is_marked(it.id) {
            let strip = egui::Rect::from_min_size(at.min, egui::vec2(MARK_W, at.height()));
            painter.rect_filled(strip, 0.0, color(p.mark));
        }
        said.join(" | ")
    }

    /// `--verbose`: the lines on screen, when they changed.
    pub(crate) fn say_details(&mut self, first: usize, lines: &[String]) {
        let said = format!("from {first}: {}", lines.join(" / "));
        if !lines.is_empty() && said != self.details_said.lines {
            println!("blik: details {said}");
            self.details_said.lines = said;
        }
    }
}
