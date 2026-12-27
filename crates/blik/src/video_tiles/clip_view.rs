//! A clip screen's one view (T-218, DESIGN 27): mpv's zoom keys (Alt++, Alt+-, Alt+BS), Ctrl+wheel
//! about the pointer and a Ctrl+drag zoom and pan every tile of the screen alike, so the same source
//! pixel sits at the same place in every tile at the reference's pixel scale; holding `b` shows the
//! reference's picture in the focused tile's place (the still compare's blink, D-136). None of these
//! reach a tile's own mpv on clip screens: its positioning script would zoom or pan that tile alone.

use blik_core::clip_screens::{self as cs, ViewOp};
use blik_core::input::Key;
use eframe::egui;

use super::Tiles;
use crate::App;

/// The screen's zoom (log2) and pan (mpv's units: the scaled picture's size), a Ctrl+drag in
/// progress, and the held flash key.
#[derive(Debug, Default)]
pub(crate) struct ClipView {
    zoom: f64,
    pan: [f64; 2],
    /// Bumped at each change: a core whose applied stamp differs is set again.
    gen: u64,
    /// The press point and the pan then.
    drag: Option<(egui::Pos2, [f64; 2])>,
    flash: Option<Key>,
}

/// A touchpad's scroll in points: this many make one wheel notch.
const POINTS_PER_NOTCH: f32 = 50.0;

/// What a tile was last given: the view's stamp and its fitted width (a resize changes its zoom).
pub(crate) type Applied = Option<(u64, i32)>;

impl ClipView {
    pub(crate) fn flashing(&self) -> bool {
        self.flash.is_some()
    }

    fn changed(&mut self, verbose: bool) {
        self.gen += 1;
        if verbose {
            println!(
                "blik: clip view zoom {:.2} pan {:.3} {:.3}",
                self.zoom, self.pan[0], self.pan[1]
            );
        }
    }
}

/// The reference's fitted picture width in points, and tile `i`'s; None while a size is unknown.
fn fits(t: &Tiles, i: usize) -> Option<(f32, f32)> {
    let fit = |k: usize| {
        let tile = t.tiles.get(k)?;
        let a = tile.video.as_ref()?.aspect()?;
        Some(cs::fit_size(tile.rect.width(), tile.rect.height(), a))
    };
    let r = t.tiles.iter().position(|x| x.clip == Some(0))?;
    Some((fit(r)?.0, fit(i)?.0))
}

impl Tiles {
    /// Each frame: every clip core gets the screen's view once per change (its own zoom offset so its
    /// pixel scale is the reference's while zoomed); the flash ends when its key is up.
    pub(crate) fn clip_view_frame(&mut self, ctx: &egui::Context, verbose: bool) {
        let Some(s) = self.screens.as_ref() else {
            return;
        };
        let (zoom, pan, gen) = (s.view.zoom, s.view.pan, s.view.gen);
        let flash = s.view.flash;
        for i in 0..self.tiles.len() {
            if self.tiles[i].clip.is_none() {
                continue;
            }
            let Some((fit_ref, fit)) = fits(self, i) else {
                continue;
            };
            let stamp = Some((gen, fit.round() as i32));
            let tile = &mut self.tiles[i];
            let Some(v) = tile.video.as_mut() else {
                continue;
            };
            if tile.view_applied == stamp {
                continue;
            }
            // the kept frames were drawn at the old zoom and pan (T-266)
            v.ring_clear();
            // zoomed, a smaller tile zooms further: every tile at the reference's pixel scale
            let z = if zoom == 0.0 {
                0.0
            } else {
                zoom + f64::from(fit_ref / fit).log2()
            };
            v.set_soon("video-zoom", &format!("{z:.6}"));
            v.set_soon("video-pan-x", &format!("{:.6}", pan[0]));
            v.set_soon("video-pan-y", &format!("{:.6}", pan[1]));
            tile.view_applied = stamp;
        }
        if let Some(k) = flash {
            let held = ctx.input(|i| {
                i.keys_down
                    .iter()
                    .any(|e| crate::to_core_key(*e) == Some(k))
            });
            if !held {
                if let Some(s) = self.screens.as_mut() {
                    s.view.flash = None;
                }
                if verbose {
                    println!("blik: clip flash off");
                }
                ctx.request_repaint();
            }
        }
    }

    /// The tile whose texture the focused tile shows while `b` is held: the reference's.
    pub(crate) fn clip_flash_source(&self, i: usize) -> usize {
        match self.screens.as_ref() {
            Some(s) if s.view.flashing() && i == self.focus => self
                .tiles
                .iter()
                .position(|x| x.clip == Some(0))
                .unwrap_or(i),
            _ => i,
        }
    }

    /// A pointer event on a clip screen: Ctrl+wheel zooms about the pointer, a Ctrl+left drag pans.
    /// True when taken (never passed on to the tile's mpv). Ctrl is the event's own: a notch and the
    /// key's release can come in one window frame, and the frame's state then says released.
    pub(crate) fn clip_pointer(
        &mut self,
        e: &egui::Event,
        area: egui::Rect,
        hover: Option<egui::Pos2>,
        verbose: bool,
    ) -> bool {
        if self.screens.is_none() {
            return false;
        }
        match e {
            egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } if (modifiers.ctrl || modifiers.mac_cmd) && delta.y != 0.0 => {
                let Some(p) = hover else {
                    return true;
                };
                let Some(i) = self.hit(p, area) else {
                    return true;
                };
                // mpv's 0.1 a notch; a frame can carry several notches in one event
                let notches = f64::from(match unit {
                    egui::MouseWheelUnit::Line => delta.y,
                    egui::MouseWheelUnit::Point => delta.y / POINTS_PER_NOTCH,
                    egui::MouseWheelUnit::Page => delta.y * 10.0,
                });
                let step = 0.1 * notches;
                self.clip_zoom_about(i, step, p, area, verbose);
                true
            }
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            } => {
                let on_tile = self.hit(*pos, area).is_some();
                let Some(s) = self.screens.as_mut() else {
                    return false;
                };
                if *pressed && (modifiers.ctrl || modifiers.mac_cmd) && on_tile {
                    s.view.drag = Some((*pos, s.view.pan));
                    return true;
                }
                // a release ends a drag (taken only on a release: `&&` stops at a press)
                !*pressed && s.view.drag.take().is_some()
            }
            egui::Event::PointerMoved(p) => {
                let Some((from, pan0)) = self.screens.as_ref().and_then(|s| s.view.drag) else {
                    return false;
                };
                let Some((fit_ref, _)) = self.focused_fit() else {
                    return true;
                };
                let Some(s) = self.screens.as_mut() else {
                    return true;
                };
                let (zoom, fit_h) = (s.view.zoom, f64::from(fit_ref.1));
                s.view.pan = [
                    cs::pan_by(pan0[0], zoom, f64::from(p.x - from.x), f64::from(fit_ref.0)),
                    cs::pan_by(pan0[1], zoom, f64::from(p.y - from.y), fit_h),
                ];
                s.view.changed(verbose);
                true
            }
            _ => false,
        }
    }

    /// The reference's fitted picture size in points (the pan's and the zoom's unit).
    fn focused_fit(&self) -> Option<((f32, f32), usize)> {
        let r = self.tiles.iter().position(|x| x.clip == Some(0))?;
        let tile = &self.tiles[r];
        let a = tile.video.as_ref()?.aspect()?;
        Some((cs::fit_size(tile.rect.width(), tile.rect.height(), a), r))
    }

    /// Zoom by `step` about `p`, a point in tile `i`: the source pixel under it stays there. The math
    /// is in the reference's units; tile `i` shows the same pixel scale, so the same offset from its
    /// centre is the same source pixel.
    fn clip_zoom_about(
        &mut self,
        i: usize,
        step: f64,
        p: egui::Pos2,
        area: egui::Rect,
        verbose: bool,
    ) {
        let Some(((fw, fh), _)) = self.focused_fit() else {
            return;
        };
        let Some(r) = self.shown(i, area) else {
            return;
        };
        let at = p - r.center();
        let Some(s) = self.screens.as_mut() else {
            return;
        };
        let v = &mut s.view;
        let to = (v.zoom + step).clamp(cs::ZOOM_MIN, cs::ZOOM_MAX);
        v.pan = [
            cs::pan_about(v.pan[0], v.zoom, to, f64::from(at.x), f64::from(fw)),
            cs::pan_about(v.pan[1], v.zoom, to, f64::from(at.y), f64::from(fh)),
        ];
        v.zoom = to;
        v.changed(verbose);
    }
}

impl App {
    /// A key on a clip screen: mpv's zoom keys and the flash's `b`. False without clip screens (the
    /// key is the tile's mpv's).
    pub(crate) fn clip_view_key(&mut self, chord: &blik_core::input::KeyChord) -> bool {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return false;
        };
        let Some(s) = t.screens.as_mut() else {
            return false;
        };
        if *chord == blik_core::input::KeyChord::plain(Key::Char('b')) {
            // the reference focused: nothing to flash, and `b` stays blik's (never mpv's deband)
            let on_ref = t.tiles.get(t.focus).is_some_and(|x| x.clip == Some(0));
            if !on_ref && s.view.flash.is_none() {
                s.view.flash = Some(Key::Char('b'));
                if verbose {
                    println!("blik: clip flash on");
                }
            }
            return true;
        }
        let Some(op) = chord.mpv_name().and_then(|n| cs::view_op_for_key(&n)) else {
            return false;
        };
        let v = &mut s.view;
        match op {
            ViewOp::Zoom(d) => {
                // about the centre: the pan scales with the zoom, the centre's source pixel stays
                v.zoom = (v.zoom + d).clamp(cs::ZOOM_MIN, cs::ZOOM_MAX);
            }
            ViewOp::Reset => {
                v.zoom = 0.0;
                v.pan = [0.0, 0.0];
            }
        }
        v.changed(verbose);
        true
    }
}
