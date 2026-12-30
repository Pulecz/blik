//! How the settings window looks (the drawing of T-627; DESIGN 63). Every part gets its place by hand, from the box inwards;
//! what a click asks for goes back as an `Act`.

use super::*;
use crate::{color, list_box};
use blik_core::config::Palette;
use egui::emath::GuiRounding as _;
use egui::{pos2, vec2, Align2, Color32, Id, Rect, Sense, Stroke};

/// The box, at most, and how far it stays from the window's edge.
const MOST: egui::Vec2 = vec2(1040.0, 720.0);
const EDGE: f32 = 12.0;
/// Under this width of the window a control stands under its words: beside them the longest sentence has no room.
const NARROW: f32 = 960.0;
const HEAD: f32 = 50.0;
pub(super) const FIELD_H: f32 = 28.0;
/// The room a setting's control has, its way back to the default among it.
const CONTROL: f32 = 362.0;
pub(super) const BACK: f32 = 24.0;
pub(super) const GAP: f32 = 8.0;

/// What a frame of it did.
pub(super) struct Painted {
    pub(super) acts: Vec<Act>,
    /// egui only measured: nothing was seen, and nothing could be clicked.
    pub(super) sizing: bool,
    /// `--verbose`: each part and its rectangle in pixels.
    pub(super) places: String,
    /// The words that had no room.
    pub(super) cut: Vec<String>,
}

/// How a button looks.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Face {
    Plain,
    /// It is on.
    Lit,
    /// The one that ends well.
    Main,
    /// It takes something away.
    Away,
}

/// The colours of one frame, and what comes together while it is drawn.
pub(super) struct Drawing<'a> {
    pub(super) p: &'a Palette,
    pub(super) text: Color32,
    pub(super) dim: Color32,
    pub(super) faint: Color32,
    pub(super) line: Stroke,
    pub(super) rest: Color32,
    pub(super) hover: Color32,
    pub(super) selected: Color32,
    pub(super) accent: Color32,
    pub(super) field: Color32,
    pub(super) narrow: bool,
    /// The pointer moved, clicked or scrolled since the last frame.
    pub(super) pointed: bool,
    pub(super) over: Option<At>,
    pub(super) kept: bool,
    /// The control whose list is open.
    pub(super) list_at: Option<Rect>,
    pub(super) acts: Vec<Act>,
    pub(super) places: Vec<(String, Rect)>,
    pub(super) cut: Vec<String>,
}

impl<'a> Drawing<'a> {
    fn new(p: &'a Palette, narrow: bool, pointed: bool) -> Drawing<'a> {
        let s = p.states(p.panel_background);
        Drawing {
            p,
            text: style::text(p),
            dim: style::dim_text(p),
            faint: style::faint_text(p),
            line: Stroke::new(1.0, color(s.divider)),
            rest: color(s.rest),
            hover: color(s.hover),
            selected: color(s.selected),
            accent: color(p.accent),
            field: style::field_ground(p),
            narrow,
            pointed,
            over: None,
            kept: false,
            list_at: None,
            acts: Vec::new(),
            places: Vec::new(),
            cut: Vec::new(),
        }
    }

    pub(super) fn place(&mut self, ui: &egui::Ui, name: impl Into<String>, rect: Rect) {
        let seen = rect.intersect(ui.clip_rect());
        if seen.is_positive() {
            self.places.push((name.into(), seen));
        }
    }

    /// `words` as one line in `rect`, its height's middle; where it ends. blik's own words have room: one that is cut is a fault.
    pub(super) fn put(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        words: &str,
        font: egui::FontId,
        ink: Color32,
    ) -> f32 {
        let (end, cut) = Self::line_of(ui, rect, words, font, ink);
        if cut {
            self.cut.push(words.to_string());
        }
        end
    }

    /// The same for words of the user's, which can be longer than any place.
    pub(super) fn put_any(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        words: &str,
        font: egui::FontId,
        ink: Color32,
    ) -> f32 {
        Self::line_of(ui, rect, words, font, ink).0
    }

    fn line_of(
        ui: &egui::Ui,
        rect: Rect,
        words: &str,
        font: egui::FontId,
        ink: Color32,
    ) -> (f32, bool) {
        let job = style::one_line(words, font, ink, rect.width());
        let galley = ui.painter().layout_job(job);
        let at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
        let said = (at.x + galley.size().x, galley.elided);
        ui.painter().galley(at, galley, ink);
        said
    }

    /// The arrow that takes something back; whether it was clicked.
    pub(super) fn back_arrow(&self, ui: &egui::Ui, at: Rect, id: &str, words: &str) -> bool {
        let resp = ui.interact(at, Id::unique("settings back").with(id), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(at, 4.0, self.hover);
        }
        let ink = Stroke::new(1.6, color(self.p.mark));
        let to = |x: f32, y: f32| at.min + vec2(4.0 + x, 4.0 + y);
        let head = vec![to(6.0, 2.0), to(2.5, 5.5), to(6.0, 9.0)];
        ui.painter().add(egui::Shape::line(head, ink));
        // the bow: along the top, half around, back below
        let mut bow = vec![to(2.5, 5.5)];
        for step in 0..=12 {
            let turn = std::f32::consts::PI * step as f32 / 12.0;
            bow.push(to(9.5 + 4.0 * turn.sin(), 9.5 - 4.0 * turn.cos()));
        }
        bow.push(to(6.0, 13.5));
        ui.painter().add(egui::Shape::line(bow, ink));
        says(&resp, egui::Role::Button, words.to_string(), None);
        resp.on_hover_text(words).clicked()
    }

    /// `lines` over everything else, under `from` or above it: the line that was clicked, and whether a click beside them
    /// closes the list.
    pub(super) fn list(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        from: Rect,
        lines: &[list_box::Line],
        on: usize,
    ) -> (Option<usize>, bool) {
        let pad = style::STEP;
        let all = list_box::LINE_H * lines.len() as f32;
        let screen = ctx.content_rect().shrink(EDGE);
        let (below, above) = (screen.bottom() - from.bottom(), from.top() - screen.top());
        let around = 2.0 * pad + 6.0;
        let up = below < all + around && above > below;
        let high = all
            .min(if up { above } else { below } - around)
            .max(list_box::LINE_H);
        let y = if up {
            from.top() - high - around + 2.0
        } else {
            from.bottom() + 2.0
        };
        let id = Id::unique("settings list").with(id);
        let shown = style::modal_list(ctx, id, pos2(from.left(), y), pad, |ui, around| {
            ui.set_width(from.width() - around.x);
            let sizing = ui.is_sizing_pass();
            let listed = list_box::list(ui, lines, on, None, on, high, self.p);
            (listed, sizing)
        });
        let (listed, sizing) = shown.inner;
        if !sizing {
            for (n, r) in listed.rects.iter().enumerate() {
                self.places.push((format!("line{n}"), *r));
            }
        }
        (listed.clicked, shown.backdrop_response.clicked())
    }

    /// The keys are here.
    pub(super) fn outline(&self, ui: &egui::Ui, rect: Rect, on: bool) {
        if on {
            let edge = Stroke::new(2.0, self.accent);
            ui.painter()
                .rect_stroke(rect.expand(1.0), 5.0, edge, egui::StrokeKind::Outside);
        }
    }

    pub(super) fn button(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        id: Id,
        words: &str,
        face: Face,
        keys: bool,
    ) -> egui::Response {
        let resp = ui.interact(rect, id, Sense::click());
        let fill = match face {
            Face::Lit | Face::Main => self.selected,
            _ if resp.hovered() => self.hover,
            _ => self.rest,
        };
        let edge = match face {
            Face::Plain => self.line,
            Face::Away => Stroke::new(1.0, style::alert(self.p)),
            _ => Stroke::new(1.0, self.accent),
        };
        ui.painter()
            .rect(rect, 4.0, fill, edge, egui::StrokeKind::Inside);
        let font = style::prop(style::BODY);
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, words, font, self.text);
        self.outline(ui, rect, keys);
        resp
    }

    /// A field with `text` in it.
    pub(super) fn typed(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        id: Id,
        text: &mut String,
        field: Field,
    ) -> egui::Response {
        let has = ui.memory(|m| m.has_focus(id));
        let edge = match (field.bad, has) {
            (true, _) => Stroke::new(1.0, style::alert(self.p)),
            (_, true) => Stroke::new(1.0, self.accent),
            _ => self.line,
        };
        ui.painter()
            .rect(rect, 4.0, self.field, edge, egui::StrokeKind::Inside);
        let before = text.clone();
        // in a child: `put` moves the cursor of the page it is on
        let mut on = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let resp = on.put(
            rect,
            egui::TextEdit::singleline(text)
                .id(id)
                .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 5)))
                .desired_width(rect.width() - 16.0)
                .min_size(rect.size())
                .align(field.align)
                .font(field.font)
                .text_color(self.text)
                .hint_text(egui::RichText::new(field.empty).color(self.faint))
                // the window has these keys
                .event_filter(egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                }),
        );
        resp.widget_info(|| {
            let mut info = egui::WidgetInfo::text_edit(true, &before, &*text, field.empty);
            info.label = Some(field.name.clone());
            info
        });
        resp
    }
}

/// What a text field shows beside its text.
pub(super) struct Field {
    pub(super) name: String,
    pub(super) empty: &'static str,
    pub(super) font: egui::FontId,
    pub(super) align: Align2,
    pub(super) bad: bool,
}

/// Whether the pointer moves what `resp` is: in the frame it lets go too, for its last way comes with that one.
pub(super) fn slid(resp: &egui::Response) -> bool {
    let left = egui::PointerButton::Primary;
    resp.dragged_by(left) || resp.drag_stopped_by(left) || resp.clicked()
}

/// How wide `words` are on a button or a line.
pub(super) fn wide(ui: &egui::Ui, words: &str, size: f32) -> f32 {
    let galley =
        ui.painter()
            .layout_no_wrap(words.to_string(), style::prop(size), Color32::PLACEHOLDER);
    galley.size().x.ceil()
}

/// What its owner presses there does.
pub(super) fn says(resp: &egui::Response, role: egui::Role, name: String, on: Option<bool>) {
    resp.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(role, true, on, &name),
        None => egui::WidgetInfo::labeled(role, true, &name),
    });
}

impl Settings {
    pub(super) fn paint(&mut self, ctx: &egui::Context, p: &Palette) -> Painted {
        let screen = ctx.content_rect();
        let size = (screen.size() - egui::Vec2::splat(2.0 * EDGE))
            .min(MOST)
            .max(vec2(160.0, 160.0));
        let rect = Rect::from_center_size(screen.center(), size).round_ui();
        let pointed = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO
                || i.pointer.any_pressed()
                || i.smooth_scroll_delta != egui::Vec2::ZERO
        });
        let mut d = Drawing::new(p, screen.width() < NARROW, pointed);
        let mut sizing = false;
        let id = Id::unique("settings window");
        let shown = style::modal_in(ctx, id, rect, |ui, inside| {
            sizing = ui.is_sizing_pass();
            d.place(ui, "box", inside);
            let foot = if d.narrow { 80.0 } else { 52.0 };
            let (head, rest) = inside.split_top_bottom_at_y(inside.top() + HEAD);
            let (body, foot) = rest.split_top_bottom_at_y(rest.bottom() - foot);
            let (nav, rows) =
                body.split_left_right_at_x(body.left() + if d.narrow { 170.0 } else { 186.0 });
            self.paint_head(ui, &mut d, head);
            self.paint_pages(ui, &mut d, nav);
            match self.own.door {
                Some(door) => self.paint_own(ui, &mut d, rows, door),
                None => self.paint_rows(ui, &mut d, rows),
            }
            self.paint_foot(ui, &mut d, foot);
            for (a, b) in [
                (head.left_bottom(), head.right_bottom()),
                (nav.right_top(), nav.right_bottom()),
                (foot.left_top(), foot.right_top()),
            ] {
                ui.painter().line_segment([a, b], d.line);
            }
        });
        if shown.backdrop_response.clicked() {
            d.acts.push(Act::Leave);
        }
        if d.pointed && shown.is_top_modal {
            (self.over, self.kept) = (d.over, d.kept);
        }
        if !sizing {
            self.follow = false;
            if self.own.door.is_some() {
                self.paint_add(ctx, &mut d);
            } else {
                self.paint_list(ctx, &mut d);
            }
        }
        let ppp = ctx.pixels_per_point();
        let places = d.places.iter().map(|(name, r)| {
            let [x, y, w, h] = [r.min.x, r.min.y, r.width(), r.height()].map(|v| (v * ppp).round());
            format!("{name}={x},{y},{w},{h}")
        });
        Painted {
            places: places.collect::<Vec<_>>().join(" "),
            cut: d.cut,
            acts: d.acts,
            sizing,
        }
    }

    /// The title, what is not blik's default alone, the search.
    fn paint_head(&mut self, ui: &mut egui::Ui, d: &mut Drawing, r: Rect) {
        let r = r.shrink2(vec2(16.0, (HEAD - FIELD_H) / 2.0));
        let search_w = if d.narrow { 200.0 } else { 290.0 };
        let (_, search) = r.split_left_right_at_x((r.right() - search_w).max(r.left()));
        let words = words::MODIFIED_ONLY;
        let only_w = wide(ui, words, style::BODY) + 24.0;
        let only = Rect::from_min_size(
            pos2(search.left() - 12.0 - only_w, r.top()),
            vec2(only_w, FIELD_H),
        );
        let title = r.with_max_x(only.left() - GAP);
        d.put(ui, title, "Settings", style::prop(style::TITLE), d.text);
        // an editor shows one thing only
        if self.own.door.is_none() {
            let face = if self.only { Face::Lit } else { Face::Plain };
            let id = Id::unique("settings only");
            let resp = d.button(ui, only, id, words, face, self.at == At::Only);
            let role = egui::Role::Button;
            says(&resp, role, words.to_string(), Some(self.only));
            if resp.clicked() {
                d.acts.push(Act::Only);
            }
            d.place(ui, "only", only);
        }
        let mut text = self.search.clone();
        let what = match self.own.door {
            Some(Door::Keys) => words::SEARCH_KEYS,
            _ => words::SEARCH,
        };
        let field = Field {
            name: what.to_string(),
            empty: what,
            font: style::prop(style::BODY),
            align: Align2::LEFT_CENTER,
            bad: false,
        };
        let resp = d.typed(ui, search, search_id(), &mut text, field);
        if text != self.search {
            (self.search, self.asked, self.said) = (text, None, None);
        }
        if resp.has_focus() && self.at != At::Search {
            d.acts.push(Act::Go(At::Search));
        }
        d.place(ui, "search", search);
    }

    /// The pages, one above the other. A dot: something on it is changed and not saved.
    fn paint_pages(&mut self, ui: &mut egui::Ui, d: &mut Drawing, r: Rect) {
        let high = if d.narrow { 29.0 } else { 34.0 };
        let mut pane = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(GAP)));
        let area = egui::ScrollArea::vertical()
            .id_salt("settings pages")
            .auto_shrink([false, false]);
        area.show(&mut pane, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for n in pages_here() {
                let page = &PAGES[n];
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::click());
                let here = n == self.page && (self.own.door.is_some() || !self.over_all());
                if here && self.at == At::Pages && self.follow {
                    ui.scroll_to_rect_animation(rect, None, egui::style::ScrollAnimation::none());
                }
                let fill = match (here, resp.hovered()) {
                    (true, _) => d.selected,
                    (_, true) => d.hover,
                    _ => Color32::TRANSPARENT,
                };
                ui.painter().rect_filled(rect, 4.0, fill);
                let words = rect.shrink2(vec2(if d.narrow { 8.0 } else { 12.0 }, 0.0));
                let words = words.with_max_x(words.right() - 14.0);
                d.put(ui, words, page.name, style::prop(style::BODY), d.text);
                let mut rows = page.groups.iter().flat_map(|g| g.rows);
                let dot = rows.any(|r| self.draft.is_changed(r));
                if dot {
                    ui.painter().circle_filled(
                        pos2(words.right() + 10.0, rect.center().y),
                        3.5,
                        d.accent,
                    );
                }
                d.outline(ui, rect.shrink(2.0), self.at == At::Pages && n == self.page);
                let name = format!("{}{}", page.name, if dot { ", changed" } else { "" });
                says(&resp, egui::Role::Tab, name, Some(here));
                if resp.clicked() {
                    d.acts.push(Act::Page(n));
                }
                d.place(ui, format!("page:{}", page.id), rect);
            }
        });
    }

    fn paint_rows(&mut self, ui: &mut egui::Ui, d: &mut Drawing, r: Rect) {
        let groups = self.shown();
        let mut area = egui::ScrollArea::vertical()
            .id_salt("settings rows")
            .auto_shrink([false, false])
            .animated(false);
        let view = format!("{} {} {}", self.page, self.only, self.search);
        if self.view != view {
            area = area.vertical_scroll_offset(0.0);
            self.view = view;
        }
        let mut pane = ui.new_child(egui::UiBuilder::new().max_rect(r));
        area.show(&mut pane, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let across = ui.max_rect().x_range().shrink(12.0);
            if groups.is_empty() {
                let words = match self.search.trim() {
                    "" => "Every setting is at its default.".to_string(),
                    typed => format!("No setting found for \"{typed}\". Esc clears the search."),
                };
                ui.add_space(28.0);
                let width = across.span() - 40.0;
                let galley = ui
                    .painter()
                    .layout(words, style::prop(style::BODY), d.dim, width);
                let (at, _) =
                    ui.allocate_exact_size(vec2(across.span(), galley.size().y), Sense::hover());
                ui.painter()
                    .galley(pos2(across.min + 20.0, at.top()), galley, d.dim);
            }
            let mut first = true;
            for (head, rows) in &groups {
                ui.add_space(if first { 14.0 } else { 18.0 });
                let (at, _) = ui.allocate_exact_size(vec2(across.span(), 21.0), Sense::hover());
                let at = Rect::from_x_y_ranges(across.min + 21.0..=across.max, at.y_range());
                d.put(ui, at, head, style::prop(style::SUB), d.dim);
                for row in rows {
                    let high = if d.narrow { 80.0 } else { 44.0 };
                    let (_, at) = ui.allocate_space(vec2(across.span(), high));
                    let at = Rect::from_x_y_ranges(across, at.y_range());
                    if self.follow && self.at == At::Row(row.key) {
                        // the first one with its heading
                        let sight = at.with_min_y(at.top() - if first { 40.0 } else { GAP });
                        ui.scroll_to_rect_animation(
                            sight.with_max_y(at.bottom() + GAP),
                            None,
                            egui::style::ScrollAnimation::none(),
                        );
                    }
                    first = false;
                    if ui.is_rect_visible(at) {
                        self.paint_row(ui, d, row, at);
                    }
                }
            }
            ui.add_space(16.0);
        });
    }

    /// One setting: its mark, its name, its sentence and its control.
    fn paint_row(&mut self, ui: &mut egui::Ui, d: &mut Drawing, row: &'static Row, r: Rect) {
        let id = Id::unique("settings row").with(row.key);
        let resp = ui.interact(r, id, Sense::click());
        if resp.clicked() {
            d.acts.push(Act::Go(At::Row(row.key)));
        }
        if ui.rect_contains_pointer(r) {
            d.over = Some(At::Row(row.key));
        }
        d.place(ui, format!("row:{}", row.key), r);
        if self.at == At::Row(row.key) || self.over == Some(At::Row(row.key)) {
            ui.painter().rect_filled(r, 4.0, style::row_ground(d.p));
        }
        let own = !is_door(row) && self.draft.is_own(row);
        let left = r.left() + 21.0;
        // the words, and the control beside or below them
        let (words, line) = if d.narrow {
            let (top, low) = r.split_top_bottom_at_y(r.top() + 42.0);
            (
                top.with_min_x(left),
                low.with_min_x(left).with_max_y(low.bottom() - 6.0),
            )
        } else {
            let split = (r.right() - 8.0 - CONTROL).max(left);
            (
                r.with_min_x(left).with_max_x(split - GAP),
                r.with_min_x(split),
            )
        };
        let line = line.with_max_x(r.right() - 8.0);
        if self.draft.is_changed(row) {
            ui.painter()
                .circle_filled(pos2(r.left() + 7.5, words.center().y), 3.5, d.accent);
        }
        let mid = if row.says.is_empty() {
            words.center().y
        } else {
            words.center().y - 8.0
        };
        let name = Rect::from_x_y_ranges(words.x_range(), mid - 9.0..=mid + 9.0);
        let end = d.put(ui, name, row.name, style::prop(style::BODY), d.text);
        if row.next_start {
            let at = name.with_min_x((end + 10.0).min(name.right()));
            d.put(ui, at, words::RESTART, style::prop(style::SMALL), d.dim);
        }
        let below = name.translate(vec2(0.0, 17.0));
        d.put(ui, below, row.says, style::prop(style::SUB), d.faint);

        let room = line.width() - if own { BACK + GAP } else { 0.0 };
        let width = self.control_width(ui, row).min(room);
        let x = match (d.narrow, own) {
            (false, _) => line.right() - width,
            (true, true) => line.left() + BACK + GAP,
            (true, false) => line.left(),
        };
        let at =
            Rect::from_center_size(pos2(x + width / 2.0, line.center().y), vec2(width, FIELD_H))
                .round_ui();
        if own {
            self.paint_back(
                ui,
                d,
                row,
                pos2(at.left() - GAP - BACK / 2.0, at.center().y),
            );
        }
        self.paint_control(ui, d, row, at);
        let keys = self.at == At::Row(row.key) && !self.typing() && self.list.is_none();
        d.outline(ui, at, keys);
        d.place(ui, format!("control:{}", row.key), at);
    }

    /// Back to blik's own value.
    fn paint_back(&self, ui: &egui::Ui, d: &mut Drawing, row: &'static Row, c: egui::Pos2) {
        let at = Rect::from_center_size(c, egui::Vec2::splat(BACK));
        let default = row.control.words(row.default().as_ref());
        let words = format!("{}. Back to the default: {default}", row.name);
        if d.back_arrow(ui, at, row.key, &words) {
            d.acts.push(Act::Set(row, None));
        }
        d.place(ui, format!("back:{}", row.key), at);
    }

    fn control_width(&self, ui: &egui::Ui, row: &Row) -> f32 {
        match row.control {
            Control::Switch(..) => 68.0,
            Control::Beside(words) => words
                .iter()
                .map(|(_, w)| wide(ui, w, style::BODY) + 24.0)
                .sum(),
            Control::One(_) | Control::Theme(_) | Control::Door(_) => {
                (wide(ui, &self.words(row), style::BODY) + 42.0).clamp(200.0, 330.0)
            }
            Control::Number(_) => 282.0,
            Control::Text(_) | Control::Names(_) | Control::Command(_) => 330.0,
        }
    }

    fn paint_control(&mut self, ui: &mut egui::Ui, d: &mut Drawing, row: &'static Row, at: Rect) {
        let value = self.draft.value(row);
        let id = Id::unique("settings control").with(row.key);
        let name = self.name(row);
        match row.control {
            Control::Switch(..) => {
                let on = row.control.is_on(value.as_ref());
                let resp = ui.interact(at, id, Sense::click());
                says(&resp, egui::Role::Switch, name, Some(on));
                let track = Rect::from_center_size(
                    pos2(at.right() - 20.0, at.center().y),
                    vec2(32.0, 18.0),
                );
                let word = Align2::RIGHT_CENTER;
                let left = pos2(track.left() - GAP, at.center().y);
                let font = style::prop(style::BODY);
                ui.painter()
                    .text(left, word, if on { "On" } else { "Off" }, font, d.dim);
                let (fill, edge, knob) = if on {
                    (d.accent, d.accent, color(d.p.panel_background))
                } else {
                    (
                        if resp.hovered() { d.hover } else { d.rest },
                        d.faint,
                        d.text,
                    )
                };
                let edge = Stroke::new(1.0, edge);
                ui.painter()
                    .rect(track, 9.0, fill, edge, egui::StrokeKind::Inside);
                let x = if on {
                    track.right() - 9.0
                } else {
                    track.left() + 9.0
                };
                ui.painter()
                    .circle_filled(pos2(x, track.center().y), 6.0, knob);
                if resp.clicked() {
                    d.acts.extend(self.press(row));
                }
            }
            Control::Beside(words) => {
                let chosen = self.chosen(row);
                let mut x = at.left();
                for (n, (_, word)) in words.iter().enumerate() {
                    let w = wide(ui, word, style::BODY) + 24.0;
                    let part = Rect::from_min_size(pos2(x, at.top()), vec2(w, at.height()));
                    let resp = ui.interact(part, id.with(n), Sense::click());
                    let on = chosen == Some(n);
                    says(
                        &resp,
                        egui::Role::RadioButton,
                        format!("{name}: {word}"),
                        Some(on),
                    );
                    if on || resp.hovered() {
                        ui.painter()
                            .rect_filled(part, 4.0, if on { d.selected } else { d.hover });
                    }
                    if n > 0 {
                        ui.painter()
                            .line_segment([part.left_top(), part.left_bottom()], d.line);
                    }
                    let font = style::prop(style::BODY);
                    ui.painter()
                        .text(part.center(), Align2::CENTER_CENTER, *word, font, d.text);
                    if resp.clicked() {
                        d.acts.extend(self.pick(row, n));
                    }
                    d.place(ui, format!("part{n}:{}", row.key), part);
                    x += w;
                }
                ui.painter()
                    .rect_stroke(at, 4.0, d.line, egui::StrokeKind::Inside);
            }
            Control::One(_) | Control::Theme(_) => {
                let resp = self.paint_box(
                    ui,
                    d,
                    row,
                    at,
                    id,
                    [vec2(-3.5, -2.0), vec2(0.0, 2.0), vec2(3.5, -2.0)],
                );
                says(
                    &resp,
                    egui::Role::ComboBox,
                    format!("{name}: {}", self.words(row)),
                    None,
                );
                if resp.clicked() {
                    d.acts.push(Act::List(row));
                }
                if self.at == At::Row(row.key) {
                    d.list_at = Some(at);
                }
            }
            Control::Door(door) => {
                let resp = self.paint_box(
                    ui,
                    d,
                    row,
                    at,
                    id,
                    [vec2(-2.0, -3.5), vec2(2.0, 0.0), vec2(-2.0, 3.5)],
                );
                says(
                    &resp,
                    egui::Role::Button,
                    format!("{name}: {}", self.words(row)),
                    None,
                );
                if resp.clicked() {
                    d.acts.push(Act::Door(row, door));
                }
            }
            Control::Number(s) => {
                let (bar, field) = at.split_left_right_at_x(at.right() - 124.0);
                let bar = bar.with_max_x(bar.right() - GAP);
                let now = value.as_ref().and_then(number).unwrap_or(s.low);
                self.paint_slider(ui, d, row, bar, id, now, s);
                self.paint_field(ui, d, row, field, value.as_ref());
            }
            Control::Text(_) | Control::Names(_) | Control::Command(_) => {
                self.paint_field(ui, d, row, at, value.as_ref());
            }
        }
    }

    /// A button with what the setting is and a small arrow.
    fn paint_box(
        &self,
        ui: &egui::Ui,
        d: &mut Drawing,
        row: &Row,
        at: Rect,
        id: Id,
        arrow: [egui::Vec2; 3],
    ) -> egui::Response {
        let resp = ui.interact(at, id, Sense::click());
        let fill = if resp.hovered() { d.hover } else { d.rest };
        ui.painter()
            .rect(at, 4.0, fill, d.line, egui::StrokeKind::Inside);
        let words = at
            .with_min_x(at.left() + 10.0)
            .with_max_x(at.right() - 28.0);
        d.put(
            ui,
            words,
            &self.words(row),
            style::prop(style::BODY),
            d.text,
        );
        let c = pos2(at.right() - 15.0, at.center().y);
        let points = arrow.iter().map(|v| c + *v).collect();
        ui.painter()
            .add(egui::Shape::line(points, Stroke::new(1.5, d.text)));
        resp
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "one place, its value and its limits"
    )]
    fn paint_slider(
        &self,
        ui: &egui::Ui,
        d: &mut Drawing,
        row: &'static Row,
        at: Rect,
        id: Id,
        now: f64,
        s: pages::Slider,
    ) {
        const KNOB: f32 = 7.0;
        let resp = ui.interact(at, id, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::slider(true, now, self.name(row)));
        let bar = at.shrink2(vec2(KNOB, at.height() / 2.0 - 2.0));
        let share = ((now - s.low) / (s.high - s.low)).clamp(0.0, 1.0) as f32;
        let x = bar.left() + bar.width() * share;
        ui.painter().rect_filled(bar, 2.0, d.hover);
        ui.painter().rect_filled(bar.with_max_x(x), 2.0, d.accent);
        let held = slid(&resp);
        let knob = if resp.hovered() || held {
            d.text
        } else {
            d.accent
        };
        ui.painter()
            .circle_filled(pos2(x, bar.center().y), KNOB, knob);
        if held {
            if let Some(p) = resp.interact_pointer_pos() {
                let to = f64::from((p.x - bar.left()) / bar.width().max(1.0));
                let to = s.near(s.low + to * (s.high - s.low));
                if to != now {
                    d.acts.push(Act::Set(row, Some(s.value(to))));
                }
            }
        }
        d.place(ui, format!("slider:{}", row.key), at);
    }

    fn paint_field(
        &mut self,
        ui: &mut egui::Ui,
        d: &mut Drawing,
        row: &'static Row,
        at: Rect,
        value: Option<&Value>,
    ) {
        let place = At::Row(row.key);
        let typed = self.typed.as_ref().filter(|t| t.at == place);
        let mut text = typed.map_or_else(|| field_text(row, value), |t| t.text.clone());
        let was = text.clone();
        let here = typed.is_some();
        let (font, align) = match row.control {
            Control::Number(_) => (style::prop(style::BODY), Align2::RIGHT_CENTER),
            _ => (style::mono(style::SUB), Align2::LEFT_CENTER),
        };
        let field = Field {
            name: self.name(row),
            empty: match row.control {
                Control::Text(e) | Control::Names(e) | Control::Command(e) => e,
                _ => "",
            },
            font,
            align,
            bad: typed.is_some_and(|t| t.why.is_some()),
        };
        let resp = d.typed(ui, at, field_id(place), &mut text, field);
        if text != was {
            if let Some(t) = self.typed.as_mut().filter(|t| t.at == place) {
                (t.text, t.why) = (text, None);
                (self.asked, self.said) = (None, None);
            }
        }
        if !here && resp.has_focus() {
            d.acts.push(Act::Type(row, false));
        }
        d.place(ui, format!("field:{}", row.key), at);
    }

    /// The words to pick from, over everything else.
    fn paint_list(&mut self, ctx: &egui::Context, d: &mut Drawing) {
        let (Some(on), Some(from), At::Row(key)) = (self.list, d.list_at, self.at) else {
            return;
        };
        let Some(row) = row_of(key) else {
            return;
        };
        let words = self.choices(row);
        let lines: Vec<_> = words
            .iter()
            .map(|(_, said)| list_box::Line {
                name: said.clone(),
                ..Default::default()
            })
            .collect();
        let (clicked, beside) = d.list(ctx, key, from, &lines, on);
        if let Some(act) = clicked.and_then(|n| self.pick(row, n)) {
            d.acts.push(act);
        } else if beside {
            d.acts.push(Act::List(row));
        }
    }

    /// blik's defaults at the left, the way out at the right, what there is to say between them.
    fn paint_foot(&mut self, ui: &mut egui::Ui, d: &mut Drawing, r: Rect) {
        let r = r.shrink2(vec2(16.0, 11.0));
        let high = 30.0;
        let buttons = r.with_min_y(r.bottom() - high);
        let page = if self.over_all() {
            words::RESET_FOUND
        } else {
            words::RESET_PAGE
        };
        let mut left = buttons.left();
        let mut right = buttons.right();
        for (button, words, face) in [
            (Button::PageDefaults, page, Face::Plain),
            (Button::AllDefaults, words::RESET_ALL, Face::Plain),
            (Button::Save, "Save", Face::Main),
            (Button::Cancel, "Cancel", Face::Plain),
        ] {
            let keeps = matches!(button, Button::PageDefaults | Button::AllDefaults);
            if keeps && self.own.door.is_some() {
                continue;
            }
            let w = wide(ui, words, style::BODY) + if keeps { 24.0 } else { 34.0 };
            let at = if keeps {
                left += w + GAP;
                pos2(left - w - GAP, buttons.top())
            } else {
                right -= w + GAP;
                pos2(right + GAP, buttons.top())
            };
            let at = Rect::from_min_size(at, vec2(w, high));
            let id = Id::unique("settings button").with(words);
            let resp = d.button(ui, at, id, words, face, self.at == At::Button(button));
            says(&resp, egui::Role::Button, words.to_string(), None);
            d.kept |= keeps && resp.hovered();
            if resp.clicked() {
                d.acts.push(match button {
                    Button::Save => Act::Save,
                    Button::Cancel => Act::Cancel,
                    b => Act::Defaults(b),
                });
            }
            d.place(ui, format!("button:{button:?}"), at);
        }
        let (words, loud) = self.line_said();
        let at = if d.narrow {
            r.with_max_y(buttons.top() - 6.0).expand2(vec2(0.0, 3.0))
        } else {
            r.with_min_x(left + GAP)
                .with_max_x(right - GAP)
                .expand2(vec2(0.0, 6.0))
        };
        let ink = if loud { style::alert(d.p) } else { d.dim };
        let font = if words.starts_with('[') {
            style::mono(style::SUB)
        } else {
            style::prop(style::SUB)
        };
        let mut job = egui::text::LayoutJob::simple(words.clone(), font, ink, at.width().max(1.0));
        job.wrap.max_rows = if d.narrow { 1 } else { 2 };
        let galley = ui.painter().layout_job(job);
        let top = pos2(at.left(), at.center().y - galley.size().y / 2.0);
        ui.painter().galley(top, galley, ink);
        let resp = ui.interact(at, Id::unique("settings line"), Sense::hover());
        says(&resp, egui::Role::Status, words, None);
        d.place(ui, "line", at);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::collections::HashMap;

    /// One frame of `s` in a window of `size`, after the one that only measures.
    pub(in crate::settings) fn painted(s: &mut Settings, size: egui::Vec2) -> Painted {
        painted_in(&egui::Context::default(), s, size)
    }

    /// The same in a window that is there already: its letters are not made anew each time.
    pub(in crate::settings) fn painted_in(
        ctx: &egui::Context,
        s: &mut Settings,
        size: egui::Vec2,
    ) -> Painted {
        let p = Palette::default();
        let mut last = None;
        for _ in 0..3 {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| last = Some(s.paint(ui.ctx(), &p)));
            out.textures_delta.clear();
        }
        last.unwrap()
    }

    fn open(page: usize) -> Settings {
        let draft = Draft::open(None).unwrap();
        let before = draft.config();
        Settings::new(draft, before, page)
    }

    pub(in crate::settings) fn places(seen: &Painted) -> HashMap<&str, Rect> {
        let parts = seen.places.split(' ').filter_map(|p| p.rsplit_once('='));
        parts
            .map(|(name, at)| {
                let v: Vec<f32> = at.split(',').map(|v| v.parse().unwrap()).collect();
                (
                    name,
                    Rect::from_min_size(pos2(v[0], v[1]), vec2(v[2], v[3])),
                )
            })
            .collect()
    }

    /// `test` in a window of each width, side by side: the package tests an unoptimised egui, where one after the other took 39 s.
    pub(in crate::settings) fn in_each(widths: &[f32], test: impl Fn(egui::Vec2) + Sync) {
        std::thread::scope(|all| {
            for wide in widths {
                all.spawn(|| test(vec2(*wide, 800.0)));
            }
        });
    }

    /// Every name, sentence, heading and choice of every page, in the full box and in the narrow window.
    #[test]
    fn no_word_of_a_page_is_cut_and_every_control_is_in_its_row() {
        in_each(&[1280.0, NARROW, NARROW - 1.0, 660.0], |size| {
            let ctx = egui::Context::default();
            for page in pages_here() {
                let mut s = open(page);
                let keys: Vec<_> = s.order().iter().map(|r| r.key).collect();
                let mut met = 0;
                for key in keys {
                    // each comes into sight when the keys are on it
                    (s.at, s.follow) = (At::Row(key), true);
                    let seen = painted_in(&ctx, &mut s, size);
                    assert!(
                        !seen.sizing && seen.cut.is_empty(),
                        "{size}: {:?}",
                        seen.cut
                    );
                    let at = places(&seen);
                    let (row, control) =
                        (at[&*format!("row:{key}")], at[&*format!("control:{key}")]);
                    assert!(
                        row.contains_rect(control),
                        "{size} {key}: {control} in {row}"
                    );
                    assert!(row.height() >= 44.0, "{size} {key}: cut to {row}");
                    met += 1;
                }
                assert!(met > 0);
            }
        });
    }

    /// The box stays in a small window, and the way out in the box.
    #[test]
    fn a_small_window_keeps_the_way_out() {
        let mut s = open(1);
        for size in [vec2(480.0, 320.0), vec2(1280.0, 720.0)] {
            let window = Rect::from_min_size(egui::Pos2::ZERO, size);
            let seen = painted(&mut s, size);
            let at = places(&seen);
            assert!(window.contains_rect(at["box"]), "{size}: {}", at["box"]);
            for name in ["button:Save", "button:Cancel", "search", "line"] {
                assert!(
                    at["box"].contains_rect(at[name]),
                    "{size} {name}: {}",
                    at[name]
                );
            }
            let (left, right) = (at["button:AllDefaults"], at["button:Cancel"]);
            assert!(left.right() < right.left(), "{size}: {left} {right}");
        }
    }
}
