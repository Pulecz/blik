//! The space blik's window is tagged with, and blik's own colours in it (T-460, T-526, DESIGN 30.1): the whole window has one
//! colour space, so they are converted on the finished shapes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};

use blik_core::colour::Space;
use eframe::egui::{self, Color32};

/// The space blik's one window is tagged with, as `Space as u8`.
pub(crate) static TAGGED: AtomicU8 = AtomicU8::new(Space::Srgb as u8);

/// The space the window is tagged with now: an sRGB texture made for it is converted (`Space::from_srgb`).
pub(crate) fn space() -> Space {
    let code = TAGGED.load(Ordering::Relaxed);
    [Space::Wide, Space::Hdr]
        .into_iter()
        .find(|s| *s as u8 == code)
        .unwrap_or(Space::Srgb)
}

/// blik's own colours for a tagged window, on the shapes egui has finished.
pub(crate) struct OwnColours;

impl egui::Plugin for OwnColours {
    fn debug_name(&self) -> &'static str {
        "blik-own-colours"
    }

    fn output_hook(&mut self, _: &egui::Context, output: &mut egui::FullOutput) {
        match space() {
            Space::Srgb => {}
            Space::Wide => {
                for s in &mut output.shapes {
                    egui::epaint::shape_transform::adjust_colors(&mut s.shape, own_colour);
                }
            }
            Space::Hdr => {
                for s in &mut output.shapes {
                    in_pq(&mut s.shape);
                }
            }
        }
    }
}

/// A shape's own colours in PQ. A picture's tint stays: its pixels are in PQ already, and white means "as it
/// is" there, where a button's white means SDR's white.
fn in_pq(shape: &mut egui::Shape) {
    use egui::epaint::shape_transform::adjust_colors;
    let own_atlas = egui::TextureId::default();
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter_mut().for_each(in_pq),
        egui::Shape::Mesh(m) if m.texture_id != own_atlas => {}
        egui::Shape::Rect(r) if r.brush.is_some() => own_pq(&mut r.stroke.color),
        other => adjust_colors(other, own_pq),
    }
}

thread_local! {
    /// As `KNOWN`, for a window in PQ.
    static KNOWN_PQ: RefCell<HashMap<Color32, Color32>> = RefCell::default();
}

#[expect(
    clippy::disallowed_methods,
    reason = "a role's colour in the window's colour space, not a new colour"
)]
fn own_pq(c: &mut Color32) {
    if c.a() == 0 || *c == Color32::PLACEHOLDER {
        return;
    }
    KNOWN_PQ.with_borrow_mut(|known| {
        if known.len() > 4096 {
            known.clear();
        }
        *c = *known.entry(*c).or_insert_with(|| {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            let [r, g, b, a] = blik_core::hdr::own_see_through([r, g, b], a);
            Color32::from_rgba_premultiplied(r, g, b, a)
        });
    });
}

thread_local! {
    /// The colours converted so far: a frame has a few dozen, each on many shapes.
    static KNOWN: RefCell<HashMap<Color32, Color32>> = RefCell::default();
}

/// A picture's tint and every grey stay as they are.
#[expect(
    clippy::disallowed_methods,
    reason = "a role's colour in the window's colour space, not a new colour"
)]
fn own_colour(c: &mut Color32) {
    // PLACEHOLDER is egui's mark for "the text's fallback colour", which is converted on its own
    if (c.r() == c.g() && c.g() == c.b()) || *c == Color32::PLACEHOLDER {
        return;
    }
    KNOWN.with_borrow_mut(|known| {
        if known.len() > 4096 {
            known.clear();
        }
        *c = *known.entry(*c).or_insert_with(|| {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            let [r, g, b] = blik_core::wide::own_colour([r, g, b]);
            Color32::from_rgba_unmultiplied(r, g, b, a)
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greys_and_a_pictures_tint_stay_and_a_colour_moves() {
        for c in [
            Color32::WHITE,
            Color32::TRANSPARENT,
            Color32::PLACEHOLDER,
            Color32::WHITE.gamma_multiply(0.4),
            Color32::BLACK.gamma_multiply(0.8),
        ] {
            let mut d = c;
            own_colour(&mut d);
            assert_eq!(c, d);
        }
        let mut accent = crate::style::color([0x54, 0xa0, 0xf0]);
        own_colour(&mut accent);
        let [r, g, b, a] = accent.to_array();
        assert_eq!([r, g, b], blik_core::wide::own_colour([0x54, 0xa0, 0xf0]));
        assert_eq!(a, 255);
    }

    #[test]
    fn in_pq_a_button_moves_and_a_picture_does_not() {
        let r = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(9.0, 9.0));
        let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        let white = |s: &egui::Shape| match s {
            egui::Shape::Rect(r) => r.fill,
            egui::Shape::Mesh(m) => m.vertices[0].color,
            other => panic!("{other:?}"),
        };
        let mut button = egui::Shape::rect_filled(r, 0.0, Color32::WHITE);
        in_pq(&mut button);
        assert_eq!(white(&button).to_array(), [148, 148, 148, 255]);
        let mut picture = egui::Shape::image(egui::TextureId::User(7), r, whole, Color32::WHITE);
        in_pq(&mut picture);
        assert_eq!(white(&picture), Color32::WHITE);
        let mut quad = egui::Mesh::with_texture(egui::TextureId::User(7));
        quad.add_rect_with_uv(r, whole, Color32::WHITE);
        let mut both = egui::Shape::Vec(vec![
            quad.into(),
            egui::Shape::rect_filled(r, 0.0, Color32::WHITE),
        ]);
        in_pq(&mut both);
        let egui::Shape::Vec(v) = &both else {
            panic!("{both:?}")
        };
        assert_eq!(white(&v[0]), Color32::WHITE);
        assert_eq!(white(&v[1]).to_array(), [148, 148, 148, 255]);
        let mut mark = Color32::PLACEHOLDER;
        own_pq(&mut mark);
        assert_eq!(mark, Color32::PLACEHOLDER);
    }
}
