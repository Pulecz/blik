//! The mouse over the tiles: a click focuses, a double click fills, everything else goes to the mpv of the tile under it.

use super::pointer::{pointer_focus, press_target, row_wakes, Pairs, PressRects};
use super::Tiles;
use crate::app::picture_view::Clicked;
use crate::video;
use blik_core::KeyProfile;
use eframe::egui;
use std::time::Instant;

/// A touchpad's way for one step of the zoom, in points (a wheel's detent is one step).
const PIXELS_PER_STEP: f32 = 60.0;

impl Tiles {
    /// T-600 (D-498): the tile whose double click ends in this frame, and what its view showed at the first click.
    /// The second press and its release leave the frame's events, before any view or mpv reads them.
    pub(super) fn double_click(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        ground: egui::LayerId,
    ) -> Option<(usize, Option<Clicked>)> {
        // one tile has nothing to fill, and in the reorder mode or a menu a click is theirs
        if self.reorder.is_some() || self.menu.is_some() || self.tiles.len() < 2 {
            self.pairs = Pairs::default();
            return None;
        }
        let left = |e: &egui::Event| match e {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                ..
            } => Some((*pos, *pressed)),
            _ => None,
        };
        if !ctx.input(|i| i.events.iter().any(|e| left(e).is_some())) {
            return None;
        }
        let (now, mut events) = ctx.input_mut(|i| (i.time, std::mem::take(&mut i.events)));
        let mut done = None;
        events.retain(|e| match left(e) {
            Some((pos, true)) => {
                let on = self
                    .clicked_on(pos, rect)
                    .filter(|_| ctx.layer_id_at(pos) == Some(ground));
                !self.pairs.press(on, pos, now)
            }
            Some((pos, false)) => match self.pairs.release(pos) {
                Some(pair) => {
                    done = pair;
                    false
                }
                None => true,
            },
            None => true,
        });
        ctx.input_mut(|i| i.events = events);
        let (n, shown) = done?;
        let i = self.tiles.iter().position(|t| t.n == n)?;
        Some((i, shown))
    }

    /// The tile a press at `pos` is on, by its number, and what its view shows. None on a button, a strip, an open
    /// list or the bar, and in a view whose own double click means something (its grid, its collage).
    fn clicked_on(&self, pos: egui::Pos2, rect: egui::Rect) -> Option<(usize, Option<Clicked>)> {
        let own = [
            self.row_prev,
            self.line_prev,
            self.column_prev,
            self.more.and_then(|m| m.rect),
            self.bar_rect,
        ];
        if own.iter().flatten().any(|r| r.contains(pos)) {
            return None;
        }
        let tile = &self.tiles[self.hit(pos, rect)?];
        let shown = match tile.view.as_ref() {
            Some(v) => Some(v.clicked_at(pos)?),
            None => None,
        };
        Some((tile.n, shown))
    }

    /// T-604 (D-497): alt and the wheel, up for fewer and larger tiles: the steps of this frame, taken before any
    /// view or mpv reads them. Off the tiles' area and on clip screens the wheel stays what it is.
    pub(super) fn zoom_wheel(&mut self, ctx: &egui::Context, rect: egui::Rect) -> i32 {
        let on = |p: egui::Pos2| rect.contains(p);
        if self.screens.is_some()
            || self.menu.is_some()
            || !ctx.input(|i| i.pointer.hover_pos()).is_some_and(on)
        {
            return 0;
        }
        let turned = |e: &egui::Event| match e {
            egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } if modifiers.alt && !modifiers.ctrl && !modifiers.mac_cmd && delta.y != 0.0 => {
                Some(match unit {
                    egui::MouseWheelUnit::Line => delta.y,
                    egui::MouseWheelUnit::Point => delta.y / PIXELS_PER_STEP,
                    egui::MouseWheelUnit::Page => delta.y.signum(),
                })
            }
            _ => None,
        };
        let sum: Option<f32> =
            ctx.input(|i| i.events.iter().filter_map(turned).reduce(|a, b| a + b));
        if let Some(sum) = sum {
            self.zoom_turned += sum;
            ctx.input_mut(|i| i.events.retain(|e| turned(e).is_none()));
        } else if !ctx.input(|i| i.modifiers.alt) {
            self.zoom_turned = 0.0;
            return 0;
        }
        // what egui smooths a turn into would scroll or zoom a view for some frames more
        ctx.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        let steps = self.zoom_turned.trunc();
        self.zoom_turned -= steps;
        steps as i32
    }

    /// The double click on tile `i` (D-498): back to what was clicked, and the fill on or off.
    pub(super) fn double_clicked(&mut self, i: usize, shown: Option<Clicked>, verbose: bool) {
        self.focus = i;
        if verbose {
            println!("blik: tile {} double click", self.tiles[i].n);
        }
        if let (Some(v), Some(shown)) = (self.tiles[i].view.as_mut(), shown) {
            v.back_to(shown);
        }
        self.set_fill(!self.filled, verbose);
    }

    /// A click focuses (egui reports it on the release).
    pub(super) fn click(&mut self, resp: &egui::Response, rect: egui::Rect, verbose: bool) {
        if resp.clicked() {
            if let Some(i) = resp.interact_pointer_pos().and_then(|p| self.hit(p, rect)) {
                if i != self.focus && verbose {
                    println!("blik: tile focus {}", self.tiles[i].n);
                }
                self.focus = i;
            }
        }
    }

    /// This frame's events of the mouse, each to the tile it belongs to. What `over` covers is no tile's.
    pub(super) fn mouse(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        over: PressRects,
        by_pointer: bool,
        profile: Option<KeyProfile>,
        verbose: bool,
    ) {
        let ppp = ctx.pixels_per_point();
        let events = ctx.input(|i| i.events.clone());
        let hover = ctx.input(|i| i.pointer.hover_pos());
        for e in events {
            if verbose {
                self.say_press(&e, rect, over);
            }
            if self.clip_pointer(&e, rect, hover, verbose) {
                continue;
            }
            match e {
                egui::Event::PointerGone => self.mouse_gone(),
                egui::Event::PointerMoved(p) => self.mouse_moved(ctx, p, rect, by_pointer, verbose),
                // T-366: a press or release on the tile's button row is the row's, never the mpv's
                egui::Event::PointerButton { pos, .. } if over.covers(pos) => {}
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => self.mouse_button((pos, button, pressed), rect, ppp, profile, verbose),
                egui::Event::MouseWheel { unit, delta, .. }
                    if delta.y != 0.0 && !hover.is_some_and(|p| over.covers(p)) =>
                {
                    let over = ctx.pointer_hover_pos().and_then(|p| self.hit(p, rect));
                    if let Some(v) = over.and_then(|i| self.tiles[i].video.as_ref()) {
                        for up in crate::strip_parts::wheel_step(ctx, "tiles", unit, delta.y) {
                            v.key(if up { "WHEEL_UP" } else { "WHEEL_DOWN" });
                        }
                        ctx.request_repaint();
                    }
                }
                _ => {}
            }
        }
    }

    /// T-471: every press and release says what it landed on (a frame whose row click fired
    /// draws no further: its button's line says it).
    fn say_press(&self, e: &egui::Event, rect: egui::Rect, over: PressRects) {
        let egui::Event::PointerButton {
            pos,
            button,
            pressed,
            ..
        } = e
        else {
            return;
        };
        let under = self
            .hit(*pos, rect)
            .and_then(|i| self.tiles.get(i))
            .map(|x| x.n);
        let moved = self
            .hover_moved
            .and_then(|(i, at)| Some((self.tiles.get(i)?.n, at.elapsed().as_millis())));
        println!(
            "blik: tiles {} {} at {:.0},{:.0}: {}",
            if *pressed { "press" } else { "release" },
            video::button_name(*button),
            pos.x,
            pos.y,
            press_target(*pos, over, under, moved)
        );
    }

    fn mouse_gone(&mut self) {
        self.last_pointer = None;
        // out of the window: no tile has the pointer (T-343), a held button's tile too
        for tile in &self.tiles {
            if let Some(v) = tile.video.as_ref() {
                v.mouse_leave();
            }
        }
    }

    fn mouse_moved(
        &mut self,
        ctx: &egui::Context,
        p: egui::Pos2,
        rect: egui::Rect,
        by_pointer: bool,
        verbose: bool,
    ) {
        let ppp = ctx.pixels_per_point();
        // T-366: the row shows for 2 s after a move over a tile; T-447 (D-397): a
        // move under WAKE_MOVE from the last one that counted is a resting hand's
        if let Some(i) = self.hit(p, rect) {
            if row_wakes(self.hover_moved.map(|(k, _)| k), self.woke_at, i, p) {
                self.hover_moved = Some((i, Instant::now()));
                self.woke_at = Some(p);
            }
        }
        // T-271 (D-313): the pointer moving into a tile focuses it
        let held = self.pressed.is_some() || ctx.input(|i| i.pointer.any_down());
        let moved = self.last_pointer.is_some_and(|q| q != p);
        self.last_pointer = Some(p);
        let under = self.hit(p, rect);
        if let Some(i) = pointer_focus(by_pointer, self.focus, under, held, moved) {
            self.focus = i;
            if verbose {
                println!("blik: tile focus {} (pointer)", self.tiles[i].n);
            }
            ctx.request_repaint();
        }
        let to = self.pressed.or_else(|| self.hit(p, rect));
        // the tiles the pointer is not over hear that it left (T-343): uosc's bars hide
        // there; a drag keeps its tile (the press's) until the release
        for (k, tile) in self.tiles.iter().enumerate() {
            if Some(k) != to {
                if let Some(v) = tile.video.as_ref() {
                    v.mouse_leave();
                }
            }
        }
        if let Some(i) = to {
            if let (Some(r), Some(v)) = (self.shown(i, rect), self.tiles[i].video.as_ref()) {
                v.mouse_move(
                    ((p.x - r.min.x) * ppp).round() as i32,
                    ((p.y - r.min.y) * ppp).round() as i32,
                );
            }
        }
    }

    fn mouse_button(
        &mut self,
        (pos, button, pressed): (egui::Pos2, egui::PointerButton, bool),
        rect: egui::Rect,
        ppp: f32,
        profile: Option<KeyProfile>,
        verbose: bool,
    ) {
        // a press on a view tile focuses it: its own widgets take the click (T-208)
        if pressed {
            if let Some(i) = self.hit(pos, rect) {
                if self.tiles[i].view.is_some() && i != self.focus {
                    self.focus = i;
                    if verbose {
                        println!("blik: tile focus {}", self.tiles[i].n);
                    }
                }
            }
        }
        // a release goes to the tile the press went to, so no button stays down in mpv
        let to = if pressed {
            self.hit(pos, rect)
        } else {
            self.pressed
        };
        self.pressed = if pressed { to } else { None };
        if let Some(i) = to {
            if let (Some(r), Some(v)) = (self.shown(i, rect), self.tiles[i].video.as_ref()) {
                v.mouse_move(
                    ((pos.x - r.min.x) * ppp).round() as i32,
                    ((pos.y - r.min.y) * ppp).round() as i32,
                );
                // `--keys=mpv`: the right click is blik's pause (D-337)
                if blik_core::input::video_click_pauses(profile, crate::mouse_button(button)) {
                    if pressed {
                        v.cycle_pause();
                    }
                } else {
                    v.button(video::button_name(button), pressed);
                }
            }
        }
    }
}
