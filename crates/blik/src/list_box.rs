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
/// wide for the names, or right after each name. Longer than `high` it scrolls; line `to` is the one the
/// mark needs in sight. The list says itself when it goes there, so no caller can hold it fast against the
/// wheel (T-634). Only the lines in sight are drawn: a tile's menu has up to 5,000 (T-552).
pub(crate) fn list(
    ui: &mut egui::Ui,
    lines: &[Line],
    on: usize,
    names_w: Option<f32>,
    to: usize,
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
        // the box around it has the height it had in the last frame (T-640)
        .min_scrolled_height(high)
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
            if goes_to(ui, to, lines.len()) {
                if let Some(rect) = out.rects.get(to) {
                    ui.scroll_to_rect(*rect, None);
                }
            }
        });
    out
}

/// Whether line `to` has to come into sight now: the list has just opened, the mark is on another line, there are other lines, or
/// a key was pressed. Between these the wheel has the list.
fn goes_to(ui: &egui::Ui, to: usize, lines: usize) -> bool {
    if ui.is_sizing_pass() {
        return false;
    }
    let id = ui.scope_id().with("in sight");
    let ctx = ui.ctx();
    let frame = ctx.cumulative_frame_nr();
    // egui takes some keys away from its own list before a widget sees them
    let key = |e: &egui::Event| {
        matches!(
            e,
            egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }
        )
    };
    let keyed = ctx.input(|i| i.raw.events.iter().any(key));
    ctx.data_mut(|d| {
        let last: Option<(usize, usize, u64)> = d.get_temp(id);
        d.insert_temp(id, (to, lines, frame));
        keyed || last.is_none_or(|(t, n, f)| (t, n) != (to, lines) || f + 1 < frame)
    })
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
        let job = style::one_line(words, font.clone(), ink, end - x);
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
                    let high = ui.ctx().content_rect().height() * 0.6;
                    let r = list(ui, self.lines, self.on, self.names_w, self.on, high, p);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// T-640: a box with more lines than fit grew by a line with each frame, and stood still when none was drawn.
    #[test]
    fn a_long_list_opens_at_its_full_height() {
        let ctx = egui::Context::default();
        let lines: Vec<Line> = (0..40).map(|_| Line::default()).collect();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 800.0));
        let id = egui::Id::unique("long");
        let mut high = Vec::new();
        for _ in 0..12 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let list = ListBox {
                    id,
                    title: "Open with...",
                    lines: &lines,
                    on: usize::MAX,
                    names_w: None,
                    below: "keys",
                    width: 360.0,
                };
                list.show(ui.ctx(), &Palette::default(), false);
            });
            out.textures_delta.clear();
            high.extend(ctx.memory(|m| m.area_rect(id)).map(|r| r.height()));
        }
        // the first frame only measures
        assert!(high[1] >= 800.0 * 0.6, "{high:?}");
        assert!(high[2..].iter().all(|h| *h == high[1]), "{high:?}");
    }

    /// T-634: the wheel moves a list away from its mark, and only a key, another mark or a new opening takes it back.
    #[test]
    fn the_wheel_has_the_list() {
        let ctx = egui::Context::default();
        let lines: Vec<Line> = (0..40)
            .map(|n| Line {
                name: format!("line {n}"),
                ..Line::default()
            })
            .collect();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 400.0));
        let mut time = 0.0;
        // where line 0 is after `frames` frames, the first of them with `events`
        let mut at = |on: usize, events: Vec<egui::Event>, frames: usize, shown: bool| {
            let mut top = f32::NAN;
            let mut events = Some(events);
            for _ in 0..frames {
                time += 0.05;
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    events: events.take().unwrap_or_default(),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    if shown {
                        let p = Palette::default();
                        top = list(ui, &lines, on, None, on, 200.0, &p).rects[0].top();
                    }
                });
                out.textures_delta.clear();
            }
            top
        };
        let first = at(0, Vec::new(), 3, true);
        let over = egui::Event::PointerMoved(egui::pos2(100.0, 100.0));
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -300.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        };
        let away = at(0, vec![over, wheel], 40, true);
        assert!(away < first - 250.0, "the wheel moves it: {first} {away}");
        assert_eq!(at(0, Vec::new(), 40, true), away, "and it stays there");
        let down = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let back = at(0, vec![down(egui::Key::Home)], 40, true);
        assert_eq!(back, first, "a key brings the mark back");
        assert!(at(39, Vec::new(), 40, true) < away, "so does another mark");
        at(0, Vec::new(), 2, false);
        assert_eq!(at(0, Vec::new(), 40, true), first, "and a new opening");
    }
}
