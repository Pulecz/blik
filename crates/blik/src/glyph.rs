//! An icon button on a picture or a video (T-472): the look of a tile's button row, of a video tile's strip
//! and of a picture's, in a build with videos or without.

use std::time::Duration;

use eframe::egui;

use crate::style;

/// A tile's row, its strip and a picture's strip hide this long after the pointer stops.
pub(crate) const SHOWN_FOR: Duration = Duration::from_secs(2);

/// T-447 (D-397): how far the pointer moves, in points, from where the last counted move ended
/// before a move counts: a hand resting on the mouse neither wakes a hidden row nor holds one.
pub(crate) const WAKE_MOVE: f32 = 3.0;

/// How a tile button draws (T-472, PRESS-B): its resting fill (the row's plate; none on the strip's
/// bar), on the strip's dark bar (`bar`: a light icon, a 25 % white hover, whatever the theme), lit
/// (amber while its toggle is on: info's panel, a controller's `lit`), greyed (its controller turned
/// it off: grey, no click), its icon's own colour while it is none of these (T-445: a controller's
/// trash).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Look {
    pub(crate) rest: Option<egui::Color32>,
    pub(crate) bar: bool,
    pub(crate) lit: bool,
    pub(crate) off: bool,
    pub(crate) ink: Option<egui::Color32>,
}

/// The left button is held on it. egui's own words are true for any button: a right click on a timeline went to that place
/// before its menu opened (T-626).
pub(crate) fn held_left(resp: &egui::Response) -> bool {
    resp.is_pointer_button_down_on() && resp.ctx.input(|i| i.pointer.primary_down())
}

/// A tile button at `rect` (T-472): amber with a dark icon and 1 pt smaller while held, amber while
/// lit, the resting fill otherwise (egui's hovered fill under the pointer); its words as the
/// screen reader's label. A greyed one senses the hover only.
pub(crate) fn glyph_face(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    face: egui::RichText,
    words: &str,
    look: Look,
) -> egui::Response {
    let sense = if look.off {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let resp = ui.interact(rect, id, sense);
    let held = !look.off && held_left(&resp);
    let v = ui.visuals();
    let (fill, ink) = if look.off && look.bar {
        (look.rest, style::PROGRESS_MUTED)
    } else if look.off {
        (look.rest, v.weak_text_color())
    } else if held || look.lit {
        (Some(style::PRESS), style::PRESS_INK)
    } else if look.bar && resp.hovered() {
        (Some(style::BAND_PLAYED), style::OSD_TEXT)
    } else if look.bar {
        (look.rest, style::OSD_TEXT)
    } else if resp.hovered() {
        (
            Some(v.widgets.hovered.weak_bg_fill),
            look.ink.unwrap_or(v.widgets.hovered.fg_stroke.color),
        )
    } else {
        (
            look.rest,
            look.ink.unwrap_or(v.widgets.inactive.fg_stroke.color),
        )
    };
    let radius = v.widgets.inactive.corner_radius;
    // held: a point smaller (the canvas's 0.93 of 28)
    let shape = if held { rect.shrink(1.0) } else { rect };
    if ui.is_rect_visible(rect) {
        if let Some(f) = fill {
            ui.painter().rect_filled(shape, radius, f);
        }
        let galley = egui::WidgetText::from(face).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        );
        let at = shape.center() - galley.size() / 2.0;
        ui.painter().galley(at, galley, ink);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, !look.off, look.lit, words));
    resp
}

/// `glyph_face` with its words as the tooltip too.
pub(crate) fn glyph_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    face: egui::RichText,
    words: &str,
    look: Look,
) -> egui::Response {
    glyph_face(ui, rect, id, face, words, look).on_hover_text(words)
}

#[cfg(test)]
mod tests {
    use super::held_left;
    use eframe::egui::{self, PointerButton};

    /// T-626: a right or middle press on a timeline is none of its own.
    #[test]
    fn only_the_left_button_pulls() {
        let pressed = |button: Option<PointerButton>| {
            let ctx = egui::Context::default();
            let pos = egui::pos2(10.0, 10.0);
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(40.0, 40.0));
            let mut held = (false, false);
            let press = button.map(|button| egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            });
            // the first pass places the widget, the second one presses on it
            for events in [
                vec![egui::Event::PointerMoved(pos)],
                press.into_iter().collect(),
            ] {
                let raw = egui::RawInput {
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| {
                    let id = egui::Id::unique("band");
                    let r = ui.interact(rect, id, egui::Sense::click_and_drag());
                    held = (r.is_pointer_button_down_on(), held_left(&r));
                });
                out.textures_delta.clear();
            }
            held
        };
        assert_eq!(pressed(None), (false, false));
        assert_eq!(pressed(Some(PointerButton::Primary)), (true, true));
        for other in [PointerButton::Secondary, PointerButton::Middle] {
            assert_eq!(pressed(Some(other)), (true, false), "{other:?}");
        }
    }
}
