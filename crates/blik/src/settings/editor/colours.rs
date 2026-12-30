//! Single colours over the theme (`[colors]`): a swatch and a field for each, and three sliders under the one that is picked.

use super::*;
use crate::color;
use blik_core::config::{contrast, parse_hex_color, Palette};

/// A colour's key in the file, its name, and what it is for.
type Named = (&'static str, &'static str, &'static str);

const GROUPS: [(&str, &[Named]); 4] = [
    (
        "The picture",
        &[
            ("background", "Behind the picture", ""),
            ("grid_background", "Behind the grid", ""),
        ],
    ),
    (
        "The window",
        &[
            ("panel_background", "Bars, menus and boxes", "This one too"),
            (
                "accent",
                "Where you are",
                "The frame, what is switched on, how far a video is",
            ),
            ("mark", "Marked pictures", ""),
            ("alert", "What needs you", "Warnings, and all that deletes"),
            ("ok", "What went well", ""),
            ("armed", "Keys 1 to 9 are ready", ""),
        ],
    ),
    (
        "Words",
        &[
            ("text", "Words", ""),
            ("dim_text", "Words beside them", ""),
            ("faint_text", "Hints", ""),
        ],
    ),
    (
        "The folder tree",
        &[
            ("tree_other_fs", "A folder on another disk", ""),
            ("tree_unreadable", "A folder you may not read", ""),
            ("tree_gone", "A folder that is gone", ""),
            (
                "tree_cursor_idle",
                "The frame while the keys are elsewhere",
                "",
            ),
        ],
    ),
];

/// What stands on the bars and has to be read there: its name in the warning and the least contrast (WCAG 2.2, 1.4.3 and 1.4.11).
const READ: [(&str, &str, f64); 5] = [
    ("text", "words stand", 4.5),
    ("dim_text", "the words beside them stand", 4.5),
    ("faint_text", "hints stand", 4.5),
    ("alert", "warnings stand", 4.5),
    ("accent", "the frame where you are stands", 3.0),
];

/// The three sliders of the colour that is picked. They keep their places: a grey has no colour, black has neither colour nor
/// strength, and both come back with the light.
pub(super) struct Tracks {
    key: &'static str,
    at: [f32; 3],
    rgb: [u8; 3],
}

impl Tracks {
    pub(super) fn key(&self) -> &'static str {
        self.key
    }
}

const TRACKS: [(&str, f32, &str); 3] = [
    ("Colour", 360.0, "\u{b0}"),
    ("Strength", 100.0, " %"),
    ("Light", 100.0, " %"),
];

pub(super) fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn name_of(key: &str) -> &'static str {
    let all = GROUPS.iter().flat_map(|(_, rows)| rows.iter());
    all.into_iter()
        .find(|(k, ..)| *k == key)
        .map_or("", |(_, name, _)| name)
}

/// `rgb` as colour (degrees), strength and light (percent).
fn to_tracks(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(|v| f32::from(v) / 255.0);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let (light, span) = ((high + low) / 2.0, high - low);
    if span == 0.0 {
        return [0.0, 0.0, light * 100.0];
    }
    let turn = if high == r {
        ((g - b) / span).rem_euclid(6.0)
    } else if high == g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    let strength = span / (1.0 - (2.0 * light - 1.0).abs());
    [turn * 60.0, strength * 100.0, light * 100.0]
}

fn of_tracks([colour, strength, light]: [f32; 3]) -> [u8; 3] {
    let (s, l) = (strength / 100.0, light / 100.0);
    let span = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let turn = (colour / 60.0).rem_euclid(6.0);
    let between = span * (1.0 - (turn.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match turn as u8 {
        0 => (span, between, 0.0),
        1 => (between, span, 0.0),
        2 => (0.0, span, between),
        3 => (0.0, between, span),
        4 => (between, 0.0, span),
        _ => (span, 0.0, between),
    };
    [r, g, b].map(|v| ((v + l - span / 2.0) * 255.0).round().clamp(0.0, 255.0) as u8)
}

fn role(p: &Palette, key: &str) -> [u8; 3] {
    let mut p = *p;
    p.role_mut(key).map_or([0; 3], |c| *c)
}

/// What is hard to read with `key` as it is now, or nothing.
fn hard(p: &Palette, key: &str) -> Option<String> {
    let ground = p.panel_background;
    let of = |(k, words, least): &(&str, &str, f64)| {
        let share = contrast(role(p, k), ground);
        let (hard, why) = if *least > 4.0 {
            ("read", "for small ones")
        } else {
            ("see", "for a frame")
        };
        (share < *least).then(|| {
            format!(
                "Hard to {hard}: {words} out from the bars {share:.1} to 1, {least} is the least {why}. It is your choice."
            )
        })
    };
    let asked = READ
        .iter()
        .filter(|(k, ..)| *k == key || key == "panel_background");
    asked.into_iter().find_map(of)
}

impl Settings {
    pub(super) fn colour(&self, key: &str) -> [u8; 3] {
        role(&self.now.palette, key)
    }

    pub(super) fn colour_lines(&self) -> Vec<Vec<Spot>> {
        let mut out = Vec::new();
        for (key, ..) in GROUPS.iter().flat_map(|(_, rows)| rows.iter()) {
            out.push(vec![Spot::Swatch(key), Spot::Hex(key)]);
            if self.own.tracks.as_ref().is_some_and(|t| t.key == *key) {
                out.extend((0..3).map(|n| vec![Spot::Track(n)]));
            }
        }
        out
    }

    /// The line beside the buttons for a colour: where it stands, or that it is hard to read when it is the user's.
    pub(super) fn colour_line(&self, key: &str) -> (String, bool) {
        let own = self.draft.color(key).is_some();
        match hard(&self.now.palette, key).filter(|_| own) {
            Some(why) => (why, true),
            None => (format!("[colors] {key}"), false),
        }
    }

    /// A click on a swatch opens its sliders, and a second one closes them.
    pub(super) fn tracks_open(&mut self, key: &'static str) {
        let open = self.own.tracks.take().is_some_and(|t| t.key == key);
        if !open {
            let rgb = self.colour(key);
            self.own.tracks = Some(Tracks {
                key,
                at: to_tracks(rgb),
                rgb,
            });
            self.at = At::Own(Spot::Track(0));
        }
    }

    /// The sliders follow a colour that was changed beside them.
    pub(super) fn tracks_follow(&mut self) {
        let Some(key) = self.own.tracks.as_ref().map(|t| t.key) else {
            return;
        };
        let now = self.colour(key);
        if let Some(t) = self.own.tracks.as_mut().filter(|t| t.rgb != now) {
            (t.rgb, t.at) = (now, to_tracks(now));
        }
    }

    pub(super) fn track_says(&self, n: usize) -> String {
        let at = self.own.tracks.as_ref().map_or(0.0, |t| t.at[n]);
        format!("{}{}", at.round(), TRACKS[n].2)
    }

    pub(super) fn track_by(&mut self, n: usize, by: i32) -> Option<Result<Step, String>> {
        let now = self.own.tracks.as_ref()?.at[n];
        self.track_to(n, now.round() + by as f32)
    }

    pub(super) fn track_to(&mut self, n: usize, to: f32) -> Option<Result<Step, String>> {
        let t = self.own.tracks.as_mut()?;
        t.at[n] = to.clamp(0.0, TRACKS[n].1);
        let rgb = of_tracks(t.at);
        if rgb == t.rgb {
            return None;
        }
        t.rgb = rgb;
        let key = t.key;
        Some(self.draft.set_color(key, Some(rgb)))
    }

    pub(super) fn colour_typed(&mut self, key: &'static str, text: &str) -> Result<Step, String> {
        let to = match text.trim() {
            "" => None,
            typed => Some(parse_hex_color(typed).ok_or_else(|| {
                format!(
                    "{}: a colour is # and six digits or letters up to f, such as #54a0f0",
                    name_of(key)
                )
            })?),
        };
        self.draft.set_color(key, to)
    }

    pub(super) fn paint_colours(&mut self, ui: &mut egui::Ui, d: &mut Drawing) {
        let over = format!(
            "Each is laid over the theme {}. A change shows at once, here and behind this window.",
            self.draft.theme()
        );
        sentence(ui, d, &over);
        for (n, (head, rows)) in GROUPS.iter().enumerate() {
            heading(ui, d, head, n == 0);
            for row in *rows {
                self.paint_colour(ui, d, row);
            }
        }
    }

    fn paint_colour(&mut self, ui: &mut egui::Ui, d: &mut Drawing, (key, name, says_it): &Named) {
        let open = self.own.tracks.as_ref().is_some_and(|t| t.key == *key);
        let here = match self.at {
            At::Own(Spot::Swatch(k) | Spot::Hex(k)) => k == *key,
            At::Own(Spot::Track(_)) => open,
            _ => false,
        };
        let line = if d.narrow && !says_it.is_empty() {
            78.0
        } else {
            44.0
        };
        let high = line + if open { 3.0 * FIELD_H + 24.0 } else { 0.0 };
        let changed = self.own_marks(Spot::Swatch(key)).1;
        let Some(r) = self.own_row(ui, d, (Spot::Swatch(key), here, changed), high) else {
            return;
        };
        let mid = r.top() + if line > 44.0 { 56.0 } else { 22.0 };
        let field = Rect::from_center_size(pos2(r.right() - GAP - 46.0, mid), vec2(92.0, FIELD_H));
        let swatch = Rect::from_center_size(pos2(field.left() - GAP - 17.0, mid), vec2(34.0, 26.0));
        let own = self.draft.color(key).is_some();
        let left = r.with_min_x(r.left() + 21.0).with_max_x(if line > 44.0 {
            r.right() - GAP
        } else {
            swatch.left() - 2.0 * GAP - BACK
        });
        words(ui, d, left, name, says_it);
        if own {
            let c = pos2(swatch.left() - GAP - BACK / 2.0, mid);
            let words = format!("{name}: the theme's colour again");
            self.own_back(ui, d, c, Spot::Swatch(key), &words);
        }
        let rgb = self.colour(key);
        let id = Id::unique("settings swatch").with(key);
        let resp = ui.interact(swatch, id, Sense::click());
        let edge = if open {
            Stroke::new(2.0, d.text)
        } else {
            Stroke::new(1.0, d.faint)
        };
        ui.painter()
            .rect(swatch, 4.0, color(rgb), edge, egui::StrokeKind::Inside);
        d.outline(ui, swatch, self.at == At::Own(Spot::Swatch(key)));
        let words = format!("{name}: {}. Pick another one", hex(rgb));
        says(&resp, egui::Role::Button, words, Some(open));
        if resp.clicked() {
            d.acts.push(Act::Own(Do::Press(Spot::Swatch(key))));
        }
        d.place(ui, Spot::Swatch(key).name(), swatch);
        self.own_field(ui, d, field, Spot::Hex(key), (*name).to_string(), "", true);
        if open {
            let at = under(ui, r, r.top() + line, d.accent);
            for n in 0..TRACKS.len() {
                let line = Rect::from_min_size(
                    at.min + vec2(0.0, FIELD_H * n as f32),
                    vec2(at.width(), FIELD_H),
                );
                self.paint_track(ui, d, line, n);
            }
        }
    }

    fn paint_track(&self, ui: &egui::Ui, d: &mut Drawing, r: Rect, n: usize) {
        const HIGH: f32 = 12.0;
        let Some(t) = &self.own.tracks else {
            return;
        };
        let (name, most, _) = TRACKS[n];
        d.put(ui, r, name, style::prop(style::BODY), d.dim);
        let bar = Rect::from_min_size(
            pos2(r.left() + 86.0, r.center().y - HIGH / 2.0),
            vec2((r.width() - 86.0 - 60.0).clamp(40.0, 300.0), HIGH),
        );
        let [c, s, l] = t.at;
        let stops: Vec<[f32; 3]> = match n {
            0 => (0..=6).map(|i| [60.0 * i as f32, 100.0, 50.0]).collect(),
            1 => vec![[c, 0.0, l], [c, 100.0, l]],
            _ => vec![[c, s, 0.0], [c, s, 50.0], [c, s, 100.0]],
        };
        let inks: Vec<_> = stops.into_iter().map(|t| color(of_tracks(t))).collect();
        let ends = bar.shrink2(vec2(HIGH / 2.0, 0.0));
        let mut mesh = egui::Mesh::default();
        for (i, ink) in inks.iter().enumerate() {
            let x = ends.left() + ends.width() * i as f32 / (inks.len() - 1) as f32;
            mesh.colored_vertex(pos2(x, bar.top()), *ink);
            mesh.colored_vertex(pos2(x, bar.bottom()), *ink);
            if i > 0 {
                let at = 2 * i as u32;
                mesh.add_triangle(at - 2, at - 1, at);
                mesh.add_triangle(at - 1, at, at + 1);
            }
        }
        for (x, ink) in [(ends.left(), inks.first()), (ends.right(), inks.last())] {
            if let Some(ink) = ink {
                let c = pos2(x, bar.center().y);
                ui.painter().circle_filled(c, HIGH / 2.0, *ink);
            }
        }
        ui.painter().add(egui::Shape::mesh(mesh));
        let knob = pos2(ends.left() + ends.width() * t.at[n] / most, bar.center().y);
        let edge = Stroke::new(3.0, color(d.p.panel_background));
        ui.painter().circle(knob, 7.5, d.text, edge);
        let at = bar.expand2(vec2(0.0, 7.0));
        let id = Id::unique("settings track").with(n);
        let resp = ui.interact(at, id, Sense::click_and_drag());
        let name = format!("{}: {name}", name_of(t.key));
        resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(t.at[n]), name.clone()));
        if slid(&resp) {
            if let Some(p) = resp.interact_pointer_pos() {
                let to = (p.x - ends.left()) / ends.width() * most;
                d.acts.push(Act::Own(Do::Put(n, to.round())));
            }
        }
        d.outline(ui, bar.expand(3.0), self.at == At::Own(Spot::Track(n)));
        d.place(ui, Spot::Track(n).name(), at);
        let says = pos2(bar.right() + 60.0, bar.center().y);
        let (right, font) = (egui::Align2::RIGHT_CENTER, style::prop(style::BODY));
        ui.painter()
            .text(says, right, self.track_says(n), font, d.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blik_core::config::{parse_theme, COLOR_KEYS, THEMES};

    #[test]
    fn each_colour_of_the_file_has_a_row() {
        let rows = GROUPS.iter().flat_map(|(_, rows)| rows.iter());
        let mut here: Vec<&str> = rows.map(|(k, ..)| *k).collect();
        here.sort_unstable();
        let mut all = COLOR_KEYS;
        all.sort_unstable();
        assert_eq!(here, all);
    }

    /// The sliders say a colour and give the same one back.
    #[test]
    fn a_colour_goes_through_the_sliders_unchanged() {
        let some = [0, 1, 17, 84, 128, 160, 200, 254, 255];
        for r in some {
            for g in some {
                for b in some {
                    let t = to_tracks([r, g, b]);
                    assert_eq!(of_tracks(t), [r, g, b], "{t:?}");
                    assert!((0.0..=360.0).contains(&t[0]) && t[1] <= 100.01, "{t:?}");
                }
            }
        }
        let t = to_tracks([0xe0, 0x8a, 0x5a]).map(f32::round);
        assert_eq!(t, [21.0, 68.0, 62.0]);
    }

    /// The shipped themes ask nobody to look twice.
    #[test]
    fn a_warning_is_only_for_what_is_hard_to_see() {
        for (name, text) in THEMES {
            let p = parse_theme(text, name).unwrap();
            assert_eq!(hard(&p, "panel_background"), None, "{name}");
        }
        let p = Palette {
            text: [0x4a, 0x4a, 0x52],
            ..Palette::default()
        };
        let said = hard(&p, "text").unwrap();
        assert!(said.starts_with("Hard to read: words stand out from the bars 1.9 to 1, 4.5"));
        assert_eq!(hard(&p, "accent"), None);
        assert_eq!(hard(&p, "background"), None);
        assert_eq!(hard(&p, "panel_background").unwrap(), said);
    }
}
