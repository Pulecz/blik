//! The mouse over the tiles: a click focuses, a double click fills, everything else goes to the mpv of the tile under it.

use super::pointer::{pointer_focus, press_target, row_wakes, PressRects};
use super::Tiles;
use crate::video;
use blik_core::KeyProfile;
use eframe::egui;
use std::time::Instant;

impl Tiles {
    /// A click focuses, a double click fills (egui reports both on the release).
    pub(super) fn click(&mut self, resp: &egui::Response, rect: egui::Rect, verbose: bool) {
        if resp.clicked() || resp.double_clicked() {
            if let Some(i) = resp.interact_pointer_pos().and_then(|p| self.hit(p, rect)) {
                if i != self.focus && verbose {
                    println!("blik: tile focus {}", self.tiles[i].n);
                }
                self.focus = i;
                if resp.double_clicked() && self.tiles.len() > 1 {
                    let on = !self.filled;
                    self.set_fill(on, verbose);
                }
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
                egui::Event::MouseWheel { delta, .. }
                    if delta.y != 0.0 && !hover.is_some_and(|p| over.covers(p)) =>
                {
                    let over = ctx.pointer_hover_pos().and_then(|p| self.hit(p, rect));
                    if let Some(v) = over.and_then(|i| self.tiles[i].video.as_ref()) {
                        v.key(if delta.y > 0.0 {
                            "WHEEL_UP"
                        } else {
                            "WHEEL_DOWN"
                        });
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
