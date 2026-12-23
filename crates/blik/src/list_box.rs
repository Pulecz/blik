//! The list of a small box (T-509; CONV-A and RECENT-A of round 5, D-427): a line per thing to pick, its
//! key at the left, its name, dim words after it, a word at the right. The export formats, the recent
//! folders and the "Open with..." apps are drawn by it, each with its own keys.

use blik_core::config::Palette;
use eframe::egui;

use crate::{color, style};

pub(crate) const LINE_H: f32 = 28.0;
const KEY: egui::Vec2 = egui::vec2(20.0, 18.0);

/// One line of a list.
#[derive(Default)]
pub(crate) struct Line {
    /// The key that picks it, "" for none.
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) words: String,
    pub(crate) right: String,
    /// It cannot be picked now; `right` says why.
    pub(crate) off: bool,
}

/// What the mouse did, and where the lines are (for `--verbose`).
pub(crate) struct Listed {
    pub(crate) clicked: Option<usize>,
    pub(crate) rects: Vec<egui::Rect>,
}

/// `lines` over the box's width, the one the keyboard is on filled; the words start in one column, `names_w`
/// wide for the names, or right after each name. Longer than `high` it scrolls, to line `to` when a key
/// moved the mark there. Only the lines in sight are drawn: a tile's menu has up to 5,000 (T-552).
pub(crate) fn list(
    ui: &mut egui::Ui,
    lines: &[Line],
    on: usize,
    names_w: Option<f32>,
    to: Option<usize>,
    high: f32,
    p: &Palette,
) -> Listed {
    let mut out = Listed {
        clicked: None,
        rects: Vec::with_capacity(lines.len()),
    };
    // no keys at all: the names begin at the edge
    let keys = lines.iter().any(|l| !l.key.is_empty());
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .max_height(high)
        .show(ui, |ui| {
            let size = egui::vec2(ui.available_width(), LINE_H * lines.len() as f32);
            let (whole, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let one = egui::Rect::from_min_size(whole.min, egui::vec2(whole.width(), LINE_H));
            for (i, line) in lines.iter().enumerate() {
                let rect = one.translate(egui::vec2(0.0, LINE_H * i as f32));
                out.rects.push(rect);
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let resp = ui.interact(rect, ui.scope_id().with(("line", i)), egui::Sense::click());
                draw(ui, rect, line, i == on, resp.hovered(), (names_w, keys), p);
                if resp.clicked() && !line.off {
                    out.clicked = Some(i);
                }
            }
            if let Some(rect) = to.and_then(|i| out.rects.get(i)) {
                ui.scroll_to_rect(*rect, None);
            }
        });
    out
}

fn draw(
    ui: &egui::Ui,
    rect: egui::Rect,
    line: &Line,
    on: bool,
    hovered: bool,
    (names_w, keys): (Option<f32>, bool),
    p: &Palette,
) {
    let painter = ui.painter();
    let states = p.states(p.panel_background);
    if on || hovered && !line.off {
        let fill = if on { states.selected } else { states.hover };
        painter.rect_filled(rect, 4.0, color(fill));
    }
    let faint = style::faint_text(p);
    let mid = rect.center().y;
    let left = rect.min.x + 6.0;
    if !line.key.is_empty() {
        let cap = egui::Rect::from_min_size(egui::pos2(left, mid - KEY.y / 2.0), KEY);
        painter.rect_filled(cap, 3.0, color(states.hover));
        let font = style::prop(style::SMALL);
        let ink = if line.off { faint } else { style::text(p) };
        let centre = egui::Align2::CENTER_CENTER;
        painter.text(cap.center(), centre, &line.key, font, ink);
    }
    let (sub, body) = (style::prop(style::SUB), style::prop(style::BODY));
    let right = rect.max.x - 6.0;
    let end = if line.right.is_empty() {
        right
    } else {
        let at = egui::pos2(right, mid);
        let r = painter.text(
            at,
            egui::Align2::RIGHT_CENTER,
            &line.right,
            sub.clone(),
            faint,
        );
        r.min.x - 12.0
    };
    let put = |x: f32, end: f32, words: &str, font: &egui::FontId, ink| -> f32 {
        let mut job =
            egui::text::LayoutJob::simple_singleline(words.to_string(), font.clone(), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((end - x).max(0.0));
        let galley = painter.layout_job(job);
        let w = galley.size().x;
        painter.galley(egui::pos2(x, mid - galley.size().y / 2.0), galley, ink);
        x + w
    };
    let start = if keys { left + KEY.x + 10.0 } else { left };
    let ink = if line.off { faint } else { style::text(p) };
    let after = put(start, end, &line.name, &body, ink);
    let words_at = names_w.map_or(after + 12.0, |w| start + w);
    put(words_at, end, &line.words, &sub, faint);
}

/// A box with one list: its title, the lines, a dim line of keys below. Returns what was done and whether
/// the box closes.
pub(crate) struct ListBox<'a> {
    pub(crate) id: egui::Id,
    pub(crate) title: &'a str,
    pub(crate) lines: &'a [Line],
    pub(crate) on: usize,
    pub(crate) names_w: Option<f32>,
    pub(crate) moved: bool,
    pub(crate) below: &'a str,
    pub(crate) width: f32,
}

impl ListBox<'_> {
    pub(crate) fn show(
        &self,
        ctx: &egui::Context,
        p: &Palette,
        verbose: bool,
    ) -> (Option<usize>, bool) {
        let mut sizing = false;
        let modal = style::modal(ctx, self.id, |ui| {
            sizing = ui.is_sizing_pass();
            egui::Frame::new()
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.set_width(self.width);
                    let title = egui::RichText::new(self.title).size(style::TITLE);
                    ui.label(title.color(style::text(p)));
                    ui.add_space(6.0);
                    let to = self.moved.then_some(self.on);
                    let high = ui.ctx().content_rect().height() * 0.6;
                    let r = list(ui, self.lines, self.on, self.names_w, to, high, p);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(self.below).size(style::SUB));
                    r
                })
                .inner
        });
        if verbose && !sizing {
            self.say(ctx, &modal.inner.rects);
        }
        (modal.inner.clicked, modal.should_close())
    }

    /// `blik: list TITLE at x,y,w,h of each line: key name; words; right`, said when it changes.
    fn say(&self, ctx: &egui::Context, rects: &[egui::Rect]) {
        let ppp = ctx.pixels_per_point();
        let each: Vec<String> = self
            .lines
            .iter()
            .zip(rects)
            .enumerate()
            .map(|(i, (l, r))| {
                let [x, y, w, h] =
                    [r.min.x, r.min.y, r.width(), r.height()].map(|v| (v * ppp).round());
                let on = if i == self.on { "*" } else { "" };
                let words = [&l.name, &l.words, &l.right].map(String::as_str).join("; ");
                format!("{on}{} {words} at {x},{y},{w},{h}", l.key)
            })
            .collect();
        let line = format!("{}: {} | {}", self.title, each.join(" | "), self.below);
        let id = self.id.with("said");
        let said: Option<String> = ctx.data(|d| d.get_temp(id));
        if said.as_ref() != Some(&line) {
            println!("blik: list {line}");
            ctx.data_mut(|d| d.insert_temp(id, line));
        }
    }
}
