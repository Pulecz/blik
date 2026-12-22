//! The filter's bar (T-462, D-423, DESIGN 46.4): over the grid or the picture, stars, label dots, kinds, marks and the
//! typed line. The line is the filter; an icon writes its word into it and is lit by it.

use blik_core::query;
use eframe::egui::{self, Key, Modifiers};

use crate::{chrome, color, style, tree_rows, App, Mode};

const HEIGHT: f32 = 40.0;
const CHIP: f32 = 26.0;
const GAP: f32 = 8.0;
/// A star's and a dot's place in its chip.
const STEP: f32 = 19.0;
/// The line keeps this much; what does not fit beside it leaves, the kinds first.
const LINE_MIN: f32 = 200.0;
const LIST_WIDTH: f32 = 460.0;

const KINDS: [(&str, &str, &str, &str, &str); 3] = [
    ("kind", "picture", "image", "pic", "Pictures only"),
    ("kind", "video", "film-strip", "vid", "Videos only"),
    ("marked", "yes", "check", "m", "The marked ones only"),
];

#[derive(Default)]
pub(crate) struct Bar {
    /// The line has the keyboard. Without a filter the bar is up only then.
    pub(crate) typing: bool,
    /// Give the line the keyboard, its text selected.
    grab: bool,
    /// The line when it got the keyboard: Esc puts it back.
    was: String,
    /// The word list's chosen row.
    sel: Option<usize>,
    said: String,
    list_said: String,
}

/// What a frame of the bar asks for.
enum Act {
    /// The line, and whether a word of it is half typed.
    Line(String, bool),
    Close,
}

impl App {
    /// ctrl+f: the bar with the keyboard in its line; there it shows every picture again and closes.
    pub(crate) fn filter_bar_key(&mut self, ctx: &egui::Context) {
        if self.tiles_on() {
            self.alert("the filter's bar stands over the grid or one picture, not over the tiles");
            return;
        }
        self.filter_bar.grab = true;
        self.filter_bar.typing = true;
        self.filter_bar.sel = None;
        self.filter_bar.was = self.list_filter.line.clone();
        ctx.request_repaint();
    }

    /// The bar, as a panel over what is right of the tree.
    pub(crate) fn draw_filter_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let fullscreen = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
        // a picture in full screen has the whole screen but while the line is typed
        self.filter_bar_room = !self.tiles_on() && (self.mode == Mode::Grid || !fullscreen);
        let typing = self.filter_bar.typing;
        let filled = !self.list_filter.line.trim().is_empty();
        if !(typing || filled && self.filter_bar_room) {
            if self.verbose && !std::mem::take(&mut self.filter_bar.said).is_empty() {
                println!("blik: filter bar hidden");
            }
            return;
        }
        let mut bar = std::mem::take(&mut self.filter_bar);
        let mut act = None;
        // before the line takes them
        if bar.typing {
            let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
            if hit(Modifiers::CTRL, Key::F) && !bar.grab {
                act = Some(Act::Close);
            } else if hit(Modifiers::NONE, Key::Escape) {
                self.filter_type(bar.was.clone(), false, ctx);
                bar.typing = false;
            }
        }
        let fill = color(self.palette.panel_background);
        egui::Panel::top("filter_bar")
            .frame(egui::Frame::NONE.fill(fill))
            .exact_size(HEIGHT)
            .show_separator_line(false)
            .show(ui, |ui| self.filter_bar_parts(ui, ctx, &mut bar, &mut act));
        match act {
            Some(Act::Line(line, half)) => self.filter_type(line, half, ctx),
            Some(Act::Close) => {
                self.filter_type(String::new(), false, ctx);
                bar.typing = false;
            }
            None => {}
        }
        if !bar.typing {
            bar.sel = None;
        }
        self.filter_bar = bar;
    }

    fn filter_bar_parts(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        bar: &mut Bar,
        act: &mut Option<Act>,
    ) {
        let p = self.palette;
        let on = ui.max_rect();
        let mid = on.center().y;
        let painter = ui.painter().clone();
        let edge = ui.visuals().widgets.noninteractive.bg_stroke;
        painter.hline(on.x_range(), on.max.y - 0.5, edge);
        let mut line = self.list_filter.line.clone();
        let icons = self.load_icons(ctx);
        let mut said = Vec::new();
        let (shown, total) = self.filter_count();
        let words = |k: usize| {
            let (font, ink) = (style::prop(style::BODY), style::text(&p));
            painter.layout_no_wrap(format!("{k} of {total}"), font, ink)
        };
        // as wide as its widest: the line keeps its place while the count changes
        let (count, wide) = (words(shown), words(total).size().x);
        // --- the right end: x, then the count ---
        let mut right = on.max.x - style::PAD;
        let close = egui::Rect::from_min_max(
            egui::pos2(right - CHIP, mid - CHIP / 2.0),
            egui::pos2(right, mid + CHIP / 2.0),
        );
        let r = chip(ui, close, "filter_close", false);
        chrome::paint_icon(
            &painter,
            close.center(),
            "x",
            "x",
            14.0,
            style::text(&p),
            icons,
        );
        if r.on_hover_text("Every picture again").clicked() {
            *act = Some(Act::Close);
        }
        said.push(("x", close));
        right = close.min.x - GAP;
        let at = egui::pos2(right - count.size().x, mid - count.size().y / 2.0);
        painter.galley(at.round(), count.clone(), style::text(&p));
        right = right - wide.max(count.size().x) - GAP * 1.5;
        // --- the left end: what room there is ---
        let mut left = on.min.x + style::PAD;
        let mut place = |w: f32| {
            let fits = right - (left + w + GAP) >= LINE_MIN;
            fits.then(|| {
                let at = egui::pos2(left, mid - CHIP / 2.0);
                left += w + GAP;
                egui::Rect::from_min_size(at, egui::vec2(w, CHIP))
            })
        };
        let stars = place(STEP * 5.0 + GAP);
        let dots = stars.and_then(|_| place(STEP * 5.0 + GAP));
        let kinds = KINDS.map(|_| dots.and_then(|_| place(CHIP + 6.0)));
        if let Some(rect) = stars {
            let lit = query::least_stars(&line);
            let word = query::value(&line, "rating").is_some_and(|v| {
                let problems = &self.list_filter.query.problems;
                !problems.iter().any(|b| b.word == format!("rating:{v}"))
            });
            let r = chip(ui, rect, "filter_stars", word);
            let over = r.hover_pos().map(|p| fifth(rect, p));
            for n in 1..=5u8 {
                let c = egui::pos2(rect.min.x + GAP / 2.0 + STEP * (f32::from(n) - 0.5), mid);
                let ink = match (n <= lit, over.is_some_and(|o| n <= o)) {
                    (true, _) => color(p.mark),
                    (false, true) => style::text(&p),
                    (false, false) => style::faint_text(&p),
                };
                star(&painter, c, 7.0, ink, n <= lit);
            }
            let r = r.on_hover_text("As many stars or more; the last lit one again: any");
            if let Some(n) = r.interact_pointer_pos().filter(|_| r.clicked()) {
                let n = fifth(rect, n);
                let v = (n != lit).then(|| format!(">={n}"));
                line = query::with_value(&line, "rating", v.as_deref());
            }
            said.push(("stars", rect));
        }
        if let Some(rect) = dots {
            let r = chip(
                ui,
                rect,
                "filter_labels",
                query::value(&line, "label").is_some(),
            );
            for (i, label) in query::LABELS.iter().enumerate() {
                let c = egui::pos2(rect.min.x + GAP / 2.0 + STEP * (i as f32 + 0.5), mid);
                painter.circle_filled(c, 6.0, style::LABEL_INKS[i]);
                if query::has_alternative(&line, "label", label) {
                    let ring = egui::Stroke::new(2.0, style::text(&p));
                    painter.circle_stroke(c, 8.0, ring);
                }
            }
            let r = r.on_hover_text("The colour label; more than one: any of them");
            if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked()) {
                let label = query::LABELS[usize::from(fifth(rect, at)) - 1];
                line = query::with_alternative(&line, "label", label);
            }
            said.push(("dots", rect));
        }
        for ((key, value, icon, word, tip), rect) in KINDS.iter().zip(kinds) {
            let Some(rect) = rect else { continue };
            let r = chip(ui, rect, value, query::has_alternative(&line, key, value));
            let ink = style::text(&p);
            chrome::paint_icon(&painter, rect.center(), icon, word, 16.0, ink, icons);
            if r.on_hover_text(*tip).clicked() {
                line = query::with_alternative(&line, key, value);
            }
            said.push((if *key == "marked" { key } else { value }, rect));
        }
        // an icon's word stands whole while the line is typed: what is typed next is another one
        let by_icon = bar.typing && line != self.list_filter.line;
        if by_icon && !line.is_empty() {
            line.push(' ');
        }
        // --- the line ---
        let field = egui::Rect::from_min_max(
            egui::pos2(left, mid - CHIP / 2.0),
            egui::pos2(right, mid + CHIP / 2.0),
        );
        said.push(("line", field));
        let bad = (!bar.typing).then(|| self.list_filter.query.problems.first());
        let bad = bad.flatten().map(|b| format!("{}: {}", b.word, b.why));
        let ink = match (&bad, bar.typing) {
            (Some(_), _) => style::alert(&p),
            (None, true) => color(p.accent),
            (None, false) => edge.color,
        };
        painter.rect(
            field,
            6.0,
            color(p.grid_background),
            egui::Stroke::new(1.0, ink),
            egui::StrokeKind::Inside,
        );
        let glass = field.min + egui::vec2(GAP + 6.0, CHIP / 2.0);
        let dim = style::dim_text(&p);
        chrome::paint_icon(&painter, glass, "magnifying-glass", "", 14.0, dim, icons);
        let mut inner = field.shrink2(egui::vec2(GAP, 1.0));
        inner.min.x += 20.0;
        // at the line's right end why a word filters nothing, else what is still to be read
        let ink = if bad.is_some() { style::alert(&p) } else { dim };
        if let Some(note) = bad.or_else(|| self.filter_reading()) {
            let typed = painter.layout_no_wrap(line.clone(), style::mono(style::BODY), dim);
            let room = inner.width() - typed.size().x - GAP * 2.0;
            let mut job =
                egui::text::LayoutJob::simple_singleline(note, style::prop(style::BODY), ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
            let g = painter.layout_job(job);
            if room > 60.0 {
                let at = egui::pos2(inner.max.x - g.size().x, mid - g.size().y / 2.0);
                painter.galley(at.round(), g, ink);
            }
        }
        let id = self.ui_id("filter_line");
        let up_down = |ctx: &egui::Context| {
            let hit = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            (hit(Key::ArrowUp), hit(Key::ArrowDown), hit(Key::Tab))
        };
        let (up, down, tab) = if bar.typing {
            up_down(ctx)
        } else {
            (false, false, false)
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        let out = egui::TextEdit::singleline(&mut line)
            .id(id)
            .frame(egui::Frame::NONE)
            .font(style::mono(style::BODY))
            .hint_text("a name, or a word of the filter")
            .align(egui::Align2::LEFT_CENTER)
            .lock_focus(true)
            .min_size(inner.size())
            .desired_width(f32::INFINITY)
            .show(&mut child);
        let mut state = out.state;
        let mut put_cursor = |ctx: &egui::Context, from: usize, to: usize| {
            use egui::text::{CCursor, CCursorRange};
            let range = CCursorRange::two(CCursor::new(from), CCursor::new(to));
            state.cursor.set_char_range(Some(range));
            state.clone().store(ctx, id);
        };
        if std::mem::take(&mut bar.grab) {
            out.response.request_focus();
            put_cursor(ctx, 0, line.chars().count());
        } else if out.response.gained_focus() && !bar.typing {
            bar.typing = true;
            bar.was = self.list_filter.line.clone();
        }
        // --- the words that can follow ---
        let mut cursor = out.cursor_range.map(|r| r.primary.index.into());
        if by_icon {
            let end = line.chars().count();
            put_cursor(ctx, end, end);
            cursor = Some(end);
        }
        let (mut typed, after) = split(&line, cursor);
        let mut words = if bar.typing {
            query::suggest(&typed)
        } else {
            Vec::new()
        };
        if line != self.list_filter.line {
            bar.sel = None;
        }
        if !words.is_empty() && (up || down) {
            let n = words.len();
            bar.sel = match bar.sel {
                None => Some(if down { 0 } else { n - 1 }),
                Some(at) if down => (at + 1 < n).then_some(at + 1),
                Some(at) => at.checked_sub(1),
            };
        }
        bar.sel = bar.sel.filter(|at| *at < words.len());
        let enter = bar.typing && ctx.input(|i| i.key_pressed(Key::Enter));
        let mut picked = bar
            .sel
            .filter(|_| enter)
            .or((tab && !words.is_empty()).then_some(bar.sel.unwrap_or(0)));
        let mut over_list = false;
        if bar.typing {
            let why = self.filter_problem(&line).filter(|_| words.is_empty());
            (over_list, picked) = self.filter_words_list(ctx, field, &words, why, bar, picked);
        } else if self.verbose && !std::mem::take(&mut bar.list_said).is_empty() {
            println!("blik: filter list hidden");
        }
        if let Some(k) = picked {
            typed = words.swap_remove(k).take(&typed);
            let end = typed.chars().count();
            line = format!("{typed}{after}");
            put_cursor(ctx, end, end);
            out.response.request_focus();
            bar.sel = None;
        } else if enter {
            bar.typing = false;
            out.response.surrender_focus();
            // its last word is whole now
            act.get_or_insert(Act::Line(line.clone(), false));
        } else if bar.typing && out.response.lost_focus() {
            // a press on the bar's own icons leaves the keyboard where it is
            let at = ctx.input(|i| i.pointer.interact_pos());
            if over_list || at.is_some_and(|at| on.contains(at)) {
                out.response.request_focus();
            } else {
                bar.typing = false;
                act.get_or_insert(Act::Line(line.clone(), false));
            }
        }
        if line != self.list_filter.line && act.is_none() {
            let half = bar.typing && query::half_typed(&typed);
            *act = Some(Act::Line(line, half));
            ctx.request_repaint();
        }
        if self.verbose {
            let at = |r: egui::Rect| tree_rows::px(ctx, r);
            let parts: Vec<String> = said
                .iter()
                .map(|(n, r)| format!("{n}={}", at(*r)))
                .collect();
            let now = format!("{}: {}", at(on), parts.join(" "));
            if bar.said != now {
                println!("blik: filter bar at {now}");
                bar.said = now;
            }
        }
    }

    /// The list under the line: why its last word is not read, then what can follow. Returns whether the pointer is
    /// over it, and the row that was picked.
    fn filter_words_list(
        &self,
        ctx: &egui::Context,
        field: egui::Rect,
        words: &[query::Suggestion],
        why: Option<String>,
        bar: &mut Bar,
        mut picked: Option<usize>,
    ) -> (bool, Option<usize>) {
        if words.is_empty() && why.is_none() {
            if self.verbose && !std::mem::take(&mut bar.list_said).is_empty() {
                println!("blik: filter list hidden");
            }
            return (false, picked);
        }
        let p = self.palette;
        let mut rows = Vec::new();
        let row_h = CHIP - 2.0;
        let shown = egui::Area::new(self.ui_id("filter_words"))
            .order(egui::Order::Foreground)
            .fixed_pos(field.left_bottom() + egui::vec2(0.0, 6.0))
            .show(ctx, |ui| {
                let front = style::list_frame(ui).inner_margin(4.0);
                style::floating(ui, style::Level::Menu, front, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let width = LIST_WIDTH.min(field.width().max(LINE_MIN));
                    let row = |ui: &mut egui::Ui, sense| {
                        ui.allocate_exact_size(egui::vec2(width, row_h), sense)
                    };
                    let write = |ui: &egui::Ui, r: egui::Rect, x: f32, s: &str, font, ink| {
                        let mut job =
                            egui::text::LayoutJob::simple_singleline(s.to_string(), font, ink);
                        let room = (r.width() - x - GAP).max(0.0);
                        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                        let g = ui.painter().layout_job(job);
                        let at = egui::pos2(r.min.x + x, r.center().y - g.size().y / 2.0);
                        ui.painter().galley(at.round(), g, ink);
                    };
                    if let Some(why) = &why {
                        let (r, _) = row(ui, egui::Sense::hover());
                        write(
                            ui,
                            r,
                            GAP,
                            why,
                            style::prop(style::BODY),
                            style::dim_text(&p),
                        );
                    }
                    for (k, w) in words.iter().enumerate() {
                        let (r, resp) = row(ui, egui::Sense::click());
                        let v = ui.visuals();
                        if bar.sel == Some(k) {
                            ui.painter().rect_filled(r, 3.0, v.selection.bg_fill);
                        } else if resp.hovered() {
                            let lift = v.widgets.hovered.weak_bg_fill;
                            ui.painter().rect_filled(r, 3.0, lift);
                        }
                        if resp.clicked() {
                            picked = Some(k);
                        }
                        // a word with its example, a value alone
                        let lead = w.tells.split("   ").next().filter(|e| !e.is_empty());
                        let mono = style::mono(style::BODY);
                        write(ui, r, GAP, lead.unwrap_or(&w.text), mono, style::text(&p));
                        if let Some((_, tells)) = w.tells.split_once("   ") {
                            let (font, ink) = (style::prop(style::BODY), style::dim_text(&p));
                            write(ui, r, 150.0, tells, font, ink);
                        }
                        rows.push(r);
                    }
                    if words.len() == query::WORDS.len() {
                        let (r, _) = row(ui, egui::Sense::hover());
                        let (font, ink) = (style::prop(style::BODY), style::dim_text(&p));
                        let more =
                            "Any other text is looked for in the name.  -word: not.  a|b: either.";
                        write(ui, r, GAP, more, font, ink);
                    }
                });
            });
        let rect = shown.response.rect;
        if self.verbose {
            let on = |r: egui::Rect| tree_rows::px(ctx, r);
            let names: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
            let now = format!(
                "at {}, first row {}, on {}: {}{}",
                on(rect),
                rows.first().map_or("-".into(), |r| on(*r)),
                bar.sel.map_or("-".into(), |k| k.to_string()),
                names.join(" "),
                why.map_or(String::new(), |w| format!(" | {w}")),
            );
            if bar.list_said != now {
                println!("blik: filter list {now}");
                bar.list_said = now;
            }
        }
        let over = ctx.input(|i| i.pointer.interact_pos().is_some_and(|p| rect.contains(p)));
        (over, picked)
    }
}

/// A button's ground.
fn chip(ui: &egui::Ui, rect: egui::Rect, id: &str, on: bool) -> egui::Response {
    let r = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, id));
    let v = ui.visuals();
    let fill = match (on, r.hovered()) {
        (true, _) => v.selection.bg_fill,
        (false, true) => v.widgets.hovered.weak_bg_fill,
        (false, false) => v.widgets.inactive.weak_bg_fill,
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    r
}

/// Which of a chip's five the pointer is on, 1 to 5.
fn fifth(rect: egui::Rect, at: egui::Pos2) -> u8 {
    (((at.x - rect.min.x - GAP / 2.0) / STEP).floor() + 1.0).clamp(1.0, 5.0) as u8
}

/// A star of radius `r`: the icon font has no filled one.
fn star(painter: &egui::Painter, c: egui::Pos2, r: f32, ink: egui::Color32, filled: bool) {
    let points: Vec<egui::Pos2> = (0..10)
        .map(|i| {
            let turn = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
            let r = if i % 2 == 0 { r } else { r * 0.45 };
            c + r * egui::vec2(turn.cos(), turn.sin())
        })
        .collect();
    if filled {
        let mut fan = egui::Mesh::default();
        fan.colored_vertex(c, ink);
        points.iter().for_each(|p| fan.colored_vertex(*p, ink));
        (1..=10u32).for_each(|i| fan.add_triangle(0, i, i % 10 + 1));
        painter.add(fan);
    }
    let edge = egui::Stroke::new(1.2, ink);
    painter.add(egui::Shape::closed_line(points, edge));
}

/// `line` before and after its text cursor, which counts characters.
fn split(line: &str, cursor: Option<usize>) -> (String, String) {
    let at = cursor.unwrap_or(usize::MAX);
    (
        line.chars().take(at).collect(),
        line.chars().skip(at).collect(),
    )
}
