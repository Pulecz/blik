//! The loupe (T-461, D-414, DESIGN 44.3): the pixels around the pointer, each 16 screen pixels wide, the one
//! under the pointer framed, and its place and colour in numbers. Two forms: a panel under the histogram at
//! the top left, or a lens beside the pointer. It reads the decoded picture itself, so it asks for the full
//! decode while the viewer holds a copy fitted to the window. Nothing is read or drawn while it is off or the
//! pointer is off the picture.

use std::sync::Arc;

use blik_core::config::{Loupe, LoupeForm};
use blik_core::playlist::ItemId;
use blik_core::{DecodedImage, Frames};
use eframe::egui;

use crate::info_panel::Drawn;
use crate::{style, App};

/// Picture pixels across, an odd number so one is in the middle; screen pixels for each.
const ACROSS: i64 = 11;
const EACH: f32 = 16.0;
/// The lens's distance from the pointer.
const BESIDE: f32 = 6.0 * style::STEP;

/// The form after `now` when the key is pressed, None = off: off, panel, lens, off with both allowed.
pub(crate) fn next_form(now: Option<LoupeForm>, allowed: Loupe) -> Option<LoupeForm> {
    match (now, allowed) {
        (None, Loupe::Both | Loupe::Panel) => Some(LoupeForm::Panel),
        (None, Loupe::Lens) | (Some(LoupeForm::Panel), Loupe::Both) => Some(LoupeForm::Lens),
        _ => None,
    }
}

/// The picture's own pixel shown at `(x, y)` of the view when it is turned `quarters` times clockwise, or
/// None past its edge. `dims`: the picture's own width and height.
pub(crate) fn source_at((x, y): (i64, i64), dims: (u32, u32), quarters: u8) -> Option<(u32, u32)> {
    let (w, h) = (i64::from(dims.0), i64::from(dims.1));
    let (sx, sy) = match quarters % 4 {
        0 => (x, y),
        1 => (y, h - 1 - x),
        2 => (w - 1 - x, h - 1 - y),
        _ => (w - 1 - y, x),
    };
    let inside = (0..w).contains(&sx) && (0..h).contains(&sy);
    inside.then_some((sx as u32, sy as u32))
}

/// The decoded pixel at `(x, y)`, red, green, blue and opacity.
pub(crate) fn pixel(img: &DecodedImage, (x, y): (u32, u32)) -> Option<[u8; 4]> {
    let at = (y as usize * img.width as usize + x as usize) * 4;
    img.rgba.get(at..at + 4)?.try_into().ok()
}

/// The two lines under the squares: the place, then the colour in numbers and as a config writes it; the
/// opacity only where the pixel is not opaque.
pub(crate) fn words((x, y): (u32, u32), [r, g, b, a]: [u8; 4]) -> [String; 2] {
    let clear = if a == 255 {
        String::new()
    } else {
        format!("  alpha {a}")
    };
    [
        format!("x {x}  y {y}"),
        format!("{r} {g} {b}  #{r:02x}{g:02x}{b:02x}{clear}"),
    ]
}

/// The picture as the loupe reads it this frame.
pub(crate) struct Seen<'a> {
    /// The full decode, or None while only a copy fitted to the window is there.
    pub(crate) img: Option<&'a DecodedImage>,
    /// The picture's own size.
    pub(crate) dims: (u32, u32),
    /// The decode's space (T-460, T-526): the numbers and the squares are its sRGB ones, as elsewhere.
    pub(crate) space: blik_core::colour::Space,
}

impl Seen<'_> {
    fn pixel(&self, at: (u32, u32)) -> Option<[u8; 4]> {
        let [r, g, b, a] = pixel(self.img?, at)?;
        let [r, g, b] = self.space.to_srgb([r, g, b]);
        Some([r, g, b, a])
    }
}

impl App {
    /// `loupe`: off, panel, lens, off, or on and off with one form allowed.
    pub(crate) fn loupe_step(&mut self) {
        self.loupe = next_form(self.loupe, self.loupe_allowed);
        let line = match self.loupe {
            Some(LoupeForm::Panel) => "magnifying lens: panel",
            Some(LoupeForm::Lens) => "magnifying lens: lens",
            None => "magnifying lens off",
        };
        if self.verbose {
            println!("blik: {line}");
        }
        (self.loupe_said, self.loupe_full) = (None, None);
        self.status = Some(line.to_string());
    }

    /// The full decode of the picture `id` for the loupe: `now` when the cache has it, else the one kept from
    /// the frame that had it, else None while it is asked for.
    pub(crate) fn loupe_picture(
        &mut self,
        id: Option<ItemId>,
        now: Option<&Arc<Frames>>,
    ) -> Option<Arc<Frames>> {
        let id = id?;
        if let Some(f) = now {
            self.loupe_full = Some((id, Arc::clone(f)));
        } else if self.loupe_full.as_ref().is_none_or(|(k, _)| *k != id) {
            self.loupe_full = None;
            self.prefetch.want_full(id);
        }
        self.loupe_full.as_ref().map(|(_, f)| Arc::clone(f))
    }

    /// The loupe for the pointer at `p` over the picture drawn in `view`: the panel's form is a block of the
    /// `i` panel's plate (`info`), on one of its own when that is not shown.
    pub(crate) fn draw_loupe(
        &mut self,
        painter: &egui::Painter,
        view: egui::Rect,
        p: egui::Pos2,
        info: &mut Option<Drawn>,
        seen: &Seen<'_>,
    ) {
        let Some(form) = self.loupe else {
            return;
        };
        let turned = if self.view.rotation_swaps_axes() {
            (seen.dims.1, seen.dims.0)
        } else {
            seen.dims
        };
        let (center, scale) = self.view_transform(view, turned);
        if scale <= 0.0 {
            return;
        }
        let at = (
            ((p.x - center.x) / scale + turned.0 as f32 / 2.0).floor() as i64,
            ((p.y - center.y) / scale + turned.1 as f32 / 2.0).floor() as i64,
        );
        let quarters = self.view.rotation_quarters;
        let Some(here) = source_at(at, seen.dims, quarters) else {
            return;
        };
        let ppp = painter.pixels_per_point();
        let side = EACH / ppp;
        let squares = side * ACROSS as f32;
        let font = style::mono(style::BODY);
        let ink = style::text(&self.palette);
        let colour = seen.pixel(here);
        let lines = colour.map_or_else(
            || {
                [
                    format!("x {}  y {}", here.0, here.1),
                    "reading the picture ...".to_string(),
                ]
            },
            |c| words(here, c),
        );
        let laid = lines
            .clone()
            .map(|l| painter.layout_no_wrap(l, font.clone(), ink));
        let pad = style::PAD;
        let line_h = laid[0].size().y;
        // whole screen pixels, so every square is as wide as the next
        let whole =
            |p: egui::Pos2| egui::pos2((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp);
        // the plate's corner, the squares' and the words' one: beside the squares in the panel, under in the lens
        let (plate, first, words_at) = match form {
            LoupeForm::Panel => {
                let new = || Drawn::new(painter, view, &self.palette);
                let part = info.get_or_insert_with(new).part(painter, squares);
                let first = whole(part.min);
                (first, first, first + egui::vec2(squares + pad, 0.0))
            }
            LoupeForm::Lens => {
                let size = egui::vec2(
                    squares.max(laid[0].size().x).max(laid[1].size().x) + 2.0 * pad,
                    squares + 2.0 * line_h + 3.0 * pad,
                );
                // right and below, on the other side where the view ends
                let beside = |p: f32, size: f32, low: f32, high: f32| {
                    if p + BESIDE + size <= high {
                        p + BESIDE
                    } else {
                        (p - BESIDE - size).max(low)
                    }
                };
                let min = whole(egui::pos2(
                    beside(p.x, size.x, view.min.x, view.max.x),
                    beside(p.y, size.y, view.min.y, view.max.y),
                ));
                let fill = style::plate_on(self.palette.panel_background);
                painter.rect_filled(egui::Rect::from_min_size(min, size), 4.0, fill);
                let first = min + egui::vec2(pad, pad);
                (min, first, first + egui::vec2(0.0, squares + pad))
            }
        };
        let mid = ACROSS / 2;
        let canvas = self.palette.background;
        for row in 0..ACROSS {
            for col in 0..ACROSS {
                let spot = (at.0 + col - mid, at.1 + row - mid);
                let c = source_at(spot, seen.dims, quarters)
                    .and_then(|p| seen.pixel(p))
                    .map_or(canvas, |[r, g, b, a]| {
                        blik_core::config::blend(canvas, [r, g, b], f32::from(a) / 255.0)
                    });
                let corner = first + egui::vec2(col as f32 * side, row as f32 * side);
                let square = egui::Rect::from_min_size(corner, egui::vec2(side, side));
                painter.rect_filled(square, 0.0, style::color(c));
            }
        }
        // the frame reads on any colour: light around dark
        let middle = first + egui::vec2(mid as f32 * side, mid as f32 * side);
        let middle = egui::Rect::from_min_size(middle, egui::vec2(side, side));
        for (grow, c) in [(1.0, egui::Color32::BLACK), (2.0, egui::Color32::WHITE)] {
            let stroke = egui::Stroke::new(1.0 / ppp, c);
            let r = middle.expand((grow - 0.5) / ppp);
            painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
        }
        if form == LoupeForm::Panel {
            // the numbers and the config's form of the colour on a line each: beside the squares is less room
            let words = lines[1].split("  ").map(str::to_string);
            for (k, l) in std::iter::once(lines[0].clone()).chain(words).enumerate() {
                let y = k as f32 * (line_h + style::STEP);
                let at = words_at + egui::vec2(0.0, y);
                painter.text(at, egui::Align2::LEFT_TOP, l, font.clone(), ink);
            }
        } else {
            for (k, g) in laid.into_iter().enumerate() {
                painter.galley(words_at + egui::vec2(0.0, k as f32 * line_h), g, ink);
            }
        }
        if self.verbose {
            let line = format!(
                "blik: loupe {} at {:.0},{:.0}, squares from {:.0},{:.0}: {}; {}",
                if form == LoupeForm::Panel {
                    "panel"
                } else {
                    "lens"
                },
                plate.x * ppp,
                plate.y * ppp,
                first.x * ppp,
                first.y * ppp,
                lines[0],
                lines[1]
            );
            if self.loupe_said.as_ref() != Some(&line) {
                println!("{line}");
                self.loupe_said = Some(line);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3 wide, 2 high: each pixel says its own place.
    fn small() -> DecodedImage {
        let mut rgba = Vec::new();
        for y in 0..2u8 {
            for x in 0..3u8 {
                rgba.extend([x * 10, y * 10, 7, 255]);
            }
        }
        DecodedImage {
            width: 3,
            height: 2,
            rgba,
        }
    }

    #[test]
    fn a_picture_past_srgb_says_its_srgb_numbers() {
        use blik_core::colour::Space;
        // blik's own accent as a window past sRGB holds it comes back as it is written in the config
        let accent = [0x54, 0xa0, 0xf0];
        // PQ's 8 bits are coarser than gamma's
        for (space, within) in [(Space::Wide, 1), (Space::Hdr, 3)] {
            let mut rgba = vec![accent[0], accent[1], accent[2], 200];
            space.from_srgb(&mut rgba);
            let held = [rgba[0], rgba[1], rgba[2], 200];
            let img = DecodedImage {
                width: 1,
                height: 1,
                rgba,
            };
            let seen = |space| Seen {
                img: Some(&img),
                dims: (1, 1),
                space,
            };
            assert_eq!(seen(Space::Srgb).pixel((0, 0)), Some(held));
            let [r, g, b, a] = seen(space).pixel((0, 0)).unwrap();
            assert_eq!(a, 200);
            for (got, want) in [r, g, b].into_iter().zip(accent) {
                assert!(got.abs_diff(want) <= within, "{space:?}: {r} {g} {b}");
            }
        }
    }

    #[test]
    fn the_key_steps_through_what_is_allowed() {
        use LoupeForm::{Lens, Panel};
        let steps = |allowed| {
            let mut now = None;
            [(); 4].map(|()| {
                now = next_form(now, allowed);
                now
            })
        };
        assert_eq!(
            steps(Loupe::Both),
            [Some(Panel), Some(Lens), None, Some(Panel)]
        );
        assert_eq!(steps(Loupe::Panel), [Some(Panel), None, Some(Panel), None]);
        assert_eq!(steps(Loupe::Lens), [Some(Lens), None, Some(Lens), None]);
    }

    /// The corners of a turned picture are the ones the eye sees there.
    #[test]
    fn a_turned_view_reads_the_pixel_it_shows() {
        let img = small();
        let dims = (3, 2);
        let at = |x, y, q| {
            source_at((x, y), dims, q)
                .and_then(|p| pixel(&img, p))
                .map(|c| (c[0], c[1]))
        };
        // upright: the top left is (0, 0), the bottom right (2, 1)
        assert_eq!((at(0, 0, 0), at(2, 1, 0)), (Some((0, 0)), Some((20, 10))));
        // a quarter clockwise: the old bottom left is at the top left, the old top left at the top right
        assert_eq!((at(0, 0, 1), at(1, 0, 1)), (Some((0, 10)), Some((0, 0))));
        assert_eq!((at(0, 0, 2), at(2, 1, 2)), (Some((20, 10)), Some((0, 0))));
        // a quarter counter-clockwise: the old top right is at the top left
        assert_eq!((at(0, 0, 3), at(0, 2, 3)), (Some((20, 0)), Some((0, 0))));
        for q in 0..4 {
            assert_eq!(at(-1, 0, q), None);
            assert_eq!(at(3, 3, q), None);
        }
        assert_eq!(
            (at(2, 0, 1), at(0, 2, 0)),
            (None, None),
            "past the turned edge"
        );
    }

    #[test]
    fn the_words_name_the_place_and_the_colour() {
        assert_eq!(
            words((2121, 931), [79, 87, 76, 255]),
            ["x 2121  y 931", "79 87 76  #4f574c"]
        );
        assert_eq!(words((0, 0), [1, 2, 3, 0])[1], "1 2 3  #010203  alpha 0");
        assert_eq!(pixel(&small(), (0, 2)), None);
    }
}
