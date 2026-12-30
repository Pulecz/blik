//! What the tiles window paints, in its order: the pictures, the view tiles, the labels, the focus outline, the hovered tile's
//! buttons and strip. Then the mouse goes to the tile under it (`tiles_mouse`).

use super::pointer::{
    hide_pointer, input_active, row_since, show_pointer, take_presses_in, PressRects,
};
use super::{buttons, more, snap_px, tiles_area, timeline, Tiles, OUTLINE, PLATE_INSET, PLATE_PAD};
use crate::{color, style, video, App};
use blik_core::config::TileSound;
use blik_core::{tiles, Command};
use eframe::egui;
use std::time::Instant;

/// A tile's index, its rect, and when the pointer last moved over it (or a key woke it).
type Under = (usize, egui::Rect, Instant);

impl App {
    /// The tiles on screen: each core's texture in its cell (or the focused one over the whole area),
    /// the focus outline; a click focuses a tile, a double click fills the window with it and back,
    /// and the pointer goes to the tile under it (the wheel, a view tile's controls). `room` is what the
    /// bar leaves while it shows, `rect` what the tiles have now.
    pub(crate) fn tiles_content(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: egui::Rect,
        room: egui::Rect,
        resp: &egui::Response,
    ) {
        self.keep_tiles_on_a_press_elsewhere(ctx);
        let (accent, plate) = (
            color(self.palette.accent),
            color(self.palette.panel_background),
        );
        let verbose = self.verbose;
        let info = if self.show_info {
            self.tile_info_lines()
        } else {
            None
        };
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        let rect = snap_px(tiles_area(rect), ctx.pixels_per_point());
        t.area = Some(rect);
        t.room = Some(snap_px(tiles_area(room), ctx.pixels_per_point()));
        let toggle_window = t.fullscreen_asked(verbose);
        let painter = ui.painter().clone();
        t.draw_pictures(&painter, rect);
        let double = t.double_click(ctx, rect, ui.layer_id());
        let turned = t.zoom_wheel(ctx, rect);
        let sound_all = self.tiles_cfg.sound == TileSound::All;
        let view_click = t.draw_views(ui, ctx, rect, sound_all, double.map(|(i, _)| i));
        // T-365: in the reorder mode one sense over the whole area, made after the view tiles: egui
        // gives a click to the last widget made under the pointer, so `resp` (made before them) never
        // saw a click on a view tile, the kind the controller starts for every list
        let reorder_id = egui::Id::unique("blik-tiles-reorder");
        let reorder_resp = t
            .reorder
            .is_some()
            .then(|| ui.interact(rect, reorder_id, egui::Sense::click_and_drag()));
        t.draw_labels(&painter, rect, plate);
        t.draw_broken(&painter, rect, plate);
        t.draw_outline(&painter, ctx, accent, verbose);
        t.draw_reorder(&painter, rect, accent);
        // `i` (T-231, D-278): blik's panel in the focused tile's cell, as on a single video
        if let (Some(lines), Some(r)) = (info.as_ref(), t.shown(t.focus, rect)) {
            let panel = crate::info_panel::Panel::of(lines, None, false);
            crate::info_panel::draw(&painter.with_clip_rect(r), r, &panel, &self.palette);
        }
        t.draw_waiting(&painter, ctx, rect, &self.palette);
        // a click on a tile's button is that and nothing else
        let Some(over) = self.tile_controls(ui, ctx, rect, view_click) else {
            return;
        };
        let (by_pointer, profile) = (self.tiles_cfg.pointer_focus, self.keymap.profile());
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        // T-552: a tile's open menu has the pointer and the keys, no tile sees either
        if t.menu.is_some() {
            self.tile_menu(ctx, rect);
        // T-365: in the reorder mode a click picks, a right click undoes; nothing reaches a tile's mpv
        } else if t.reorder.is_some() {
            let resp = reorder_resp.as_ref().unwrap_or(resp);
            self.reorder_click(resp, rect);
            if resp.clicked() || resp.secondary_clicked() {
                ctx.request_repaint();
            }
        } else {
            t.click(resp, rect, verbose);
            t.mouse(ctx, rect, over, by_pointer, profile, verbose);
            if let Some((i, shown)) = double {
                t.double_clicked(i, shown, verbose);
                ctx.request_repaint();
            }
        }
        if toggle_window {
            self.execute(Command::ToggleFullscreen, ctx);
        }
        for _ in 0..turned.abs() {
            let zoom = if turned > 0 {
                Command::TilesFewer
            } else {
                Command::TilesMore
            };
            self.execute(zoom, ctx);
        }
    }

    /// T-388 (D-375): a press off the close-all button keeps the tiles the question asked about.
    fn keep_tiles_on_a_press_elsewhere(&mut self, ctx: &egui::Context) {
        let pressed_at = ctx.input(|i| {
            i.pointer
                .any_pressed()
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        if let (Some(p), Some(t)) = (pressed_at, self.video_tiles.as_ref()) {
            if t.close_all_asked && !t.close_all_ok.iter().any(|r| r.contains(p)) {
                self.tiles_close_all_keep();
            }
        }
    }

    /// The tile the button row and the strip stand on: the one whose more list is open, else the one the
    /// pointer moved over (T-366, D-360).
    fn tile_under(&mut self, ctx: &egui::Context, rect: egui::Rect) -> Option<Under> {
        let hover_now = ctx.input(|i| i.pointer.hover_pos());
        let t = self.video_tiles.as_mut()?;
        // A tile whose more list is open keeps its row, wherever the pointer is (T-390)
        let listed = t.more.and_then(|m| match m.at {
            more::MoreAt::Tile(n) => t.tiles.iter().position(|x| x.n == n),
            more::MoreAt::Bar => None,
        });
        if t.more
            .is_some_and(|m| matches!(m.at, more::MoreAt::Tile(_)))
            && listed.is_none()
        {
            t.more = None;
        }
        // so does one with a menu under a button of its row (T-552)
        let menu = t.menu.as_ref().filter(|m| m.button).map(|m| m.n);
        let listed = listed.or_else(|| t.tiles.iter().position(|x| Some(x.n) == menu));
        match listed {
            Some(i) => t.shown(i, rect).map(|r| (i, r, std::time::Instant::now())),
            // T-447 (D-397): a row and its strip under a resting pointer stay
            None => t.hover_moved.and_then(|(i, at)| {
                let r = t.shown(i, rect)?;
                let p = hover_now.filter(|p| r.contains(*p))?;
                let held_on = [t.row_prev, t.line_prev, t.column_prev];
                Some((i, r, row_since(at, p, held_on, std::time::Instant::now())))
            }),
        }
    }

    /// The hovered tile's button row, top-right inside it, and its strip along the bottom; their clicks
    /// reach no mpv. The rects a press is told against, None when a button was clicked.
    fn tile_controls(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: egui::Rect,
        view_click: Option<(usize, buttons::TileButton)>,
    ) -> Option<PressRects> {
        let verbose = self.verbose;
        let row_for = self.tile_under(ctx, rect);
        // T-481 (D-404): rings past their wait end in "no answer", plates past their time go
        self.tick_answers(ctx);
        let (row_rect, row_click) = match row_for {
            Some((i, r, at)) => {
                let (rr, click) = self.tile_row(ui, ctx, i, r, at);
                (rr, click.map(|b| (i, b)))
            }
            None => (None, None),
        };
        // T-369 (D-394), T-479 (D-403): blik's strip along the hovered tile's bottom, with its row
        // T-524: a key's strip on the focused tile, wherever the pointer is
        let woken = self.video_tiles.as_mut().and_then(|t| t.woken(rect));
        let strip = row_for.or(woken).and_then(|x| {
            let s = self.tile_strip(ui, ctx, x, timeline::Which::Pointed)?;
            Some((x.0, s))
        });
        let other = woken.filter(|w| row_for.is_some_and(|x| x.0 != w.0));
        let drew = other.and_then(|x| self.tile_strip(ui, ctx, x, timeline::Which::Woken));
        let with_strip = [
            strip.as_ref().map(|(i, _)| *i),
            other.filter(|_| drew.is_some()).map(|x| x.0),
        ];
        self.tile_lines(ui.painter(), rect, with_strip);
        if let (None, true, Some(t)) = (drew, verbose, self.video_tiles.as_mut()) {
            t.said[timeline::Which::Woken as usize].say(None, None);
        }
        // a view tile's picture or video drew its own strip (T-483, T-495): the row stays with it, its
        // presses are its
        let of_view = row_for.and_then(|(i, _, _)| {
            let v = self.video_tiles.as_ref()?.tiles.get(i)?.view.as_ref()?;
            Some((v.pic_strip.rect.or(v.vid_strip.rect), v.vid_strip.column))
        });
        let (view_line, view_column) = of_view.unwrap_or_default();
        let line_rect = strip.as_ref().map(|(_, s)| s.rect).or(view_line);
        let column_rect = strip.as_ref().and_then(|(_, s)| s.column).or(view_column);
        let strip_click = strip.and_then(|(i, s)| s.click.map(|b| (i, b)));
        if let Some((i, b)) = row_click.or(strip_click).or(view_click) {
            self.tile_button(i, b, ctx);
            return None;
        }
        let t = self.video_tiles.as_mut()?;
        // T-471: the row as the frame before drew it, the one egui hit-tests this frame's presses on
        let row_last = t.row_prev;
        let row_n = row_for.and_then(|(i, _, _)| t.tiles.get(i)).map(|x| x.n);
        t.row_prev = row_rect;
        t.line_prev = line_rect;
        t.column_prev = column_rect;
        if row_rect.is_none()
            && t.more
                .is_some_and(|m| matches!(m.at, more::MoreAt::Tile(_)))
        {
            t.more = None;
        }
        if row_rect.is_none() && t.row_logged.take().is_some() && verbose {
            println!("blik: tile buttons hidden");
        }
        if line_rect.is_none() {
            t.slider_for = None;
            if verbose {
                t.said[timeline::Which::Pointed as usize].say(None, None);
            }
        }
        // the row's presses, its list's, the bar's list's and the bar's over the tiles (T-391) are
        // theirs, never a tile's mpv (T-390)
        Some(PressRects {
            row: row_n.zip(row_rect),
            row_last,
            line: line_rect,
            column: column_rect,
            list: t.more.and_then(|m| m.rect),
            bar: t.bar_rect,
        })
    }

    /// T-607 (D-504): the thin line of each bare video tile that has no strip up; a view tile's video draws
    /// its own. Clip screens have one transport for all.
    fn tile_lines(&self, painter: &egui::Painter, area: egui::Rect, strips: [Option<usize>; 2]) {
        let Some(t) = self
            .video_tiles
            .as_ref()
            .filter(|t| self.video_progress.shows(false) && !t.clip_screens_open())
        else {
            return;
        };
        for (i, tile) in t.tiles.iter().enumerate() {
            let bare = tile.view.is_none() && tile.tex.is_some() && !strips.contains(&Some(i));
            let v = tile.video.as_ref().filter(|_| bare);
            if let Some((f, r)) = v.and_then(video::Video::share_done).zip(t.shown(i, area)) {
                self.thin_line(&painter.with_clip_rect(r), r, f);
            }
        }
    }

    /// The reorder mode's own clicks (T-365).
    fn reorder_click(&mut self, resp: &egui::Response, rect: egui::Rect) {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        let mut applied = false;
        if resp.clicked() {
            if let Some(i) = resp.interact_pointer_pos().and_then(|p| t.hit(p, rect)) {
                applied = t.reorder_pick(i, verbose);
            }
        } else if resp.secondary_clicked() {
            // T-384: the undo said on the plate, a number dimmed alone went unseen (H-168)
            self.status = Some(match t.reorder_undo(verbose) {
                Some(place) => format!("rearrange tiles: place {place} taken back"),
                None => "rearrange tiles: nothing to take back; Esc cancels".to_string(),
            });
        }
        if applied {
            self.status = Some("rearrange tiles: the new order applied".to_string());
        }
    }
}

impl Tiles {
    /// A bare tile's core asking for fullscreen (mpv's f, T-341, D-334): the tiles window toggles (true),
    /// the core is told it is windowed, so uosc's `progress=windowed` bar stays (a view tile does
    /// the same in its own frame).
    fn fullscreen_asked(&mut self, verbose: bool) -> bool {
        let mut toggle_window = false;
        for tile in self.tiles.iter_mut() {
            let Some(v) = tile.video.as_ref() else {
                continue;
            };
            let heard = v.fullscreen();
            if heard != tile.fs_heard {
                let act = tiles::core_fullscreen(tile.fs_heard, heard);
                tile.fs_heard = heard;
                if act.tell_windowed {
                    v.set_soon("fullscreen", "no");
                }
                if act.toggle_window {
                    toggle_window = true;
                    if verbose {
                        println!(
                            "blik: tile {} asked for fullscreen: the window toggles",
                            tile.n
                        );
                    }
                }
            }
        }
        toggle_window
    }

    /// Each tile's newest picture in its cell, on black.
    fn draw_pictures(&self, painter: &egui::Painter, rect: egui::Rect) {
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
        // libmpv draws the framebuffer top row first and letterboxes inside it
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        // a clip screen being shown: its tiles stay black (their plates drawn) until every tile has
        // drawn the screen's frame (h129 2c)
        let hold = self.screens.as_ref().is_some_and(|s| s.tr.showing());
        for i in 0..self.tiles.len() {
            if hold && self.tiles[i].clip.is_some() {
                continue;
            }
            let src = self.clip_flash_source(i);
            if let (Some(r), Some(id)) = (self.shown(i, rect), self.tiles[src].tex) {
                painter.image(id, r, uv, egui::Color32::WHITE);
            }
        }
    }

    /// The view tiles (T-208, D-260): each a whole blik view drawn in its cell (or over the whole
    /// area when it fills the window), clipped to it, its egui ids its own; the one whose sound button was
    /// clicked. `double` is the tile whose double click ends now. In the reorder mode no view sees the pointer (T-384): its video passed every click to its
    /// mpv, and mpv 0.42's right click opened its context menu over the tile; the pointer is back for the
    /// reorder's own sense.
    fn draw_views(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: egui::Rect,
        sound_all: bool,
        double: Option<usize>,
    ) -> Option<(usize, buttons::TileButton)> {
        let hidden = (self.reorder.is_some() || self.menu.is_some()).then(|| hide_pointer(ctx));
        // a press or the wheel on the row, its more list or the bar's is theirs, never a view's (T-390)
        let over: Vec<egui::Rect> = self
            .row_prev
            .into_iter()
            .chain(self.more.and_then(|m| m.rect))
            .chain(self.bar_rect)
            .collect();
        let kept = (hidden.is_none() && !over.is_empty()).then(|| take_presses_in(ctx, &over));
        let mut view_click = None;
        for i in 0..self.tiles.len() {
            let Some(r) = self.shown(i, rect) else {
                continue;
            };
            let n = self.tiles[i].n;
            let has_sound = self.focus == i;
            if let Some(v) = self.tiles[i].view.as_mut() {
                v.vid_strip.sound = Some(buttons::sound_click(sound_all, has_sound));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(r)
                        .id_salt(("blik-view-tile", n)),
                );
                child.set_clip_rect(r);
                // egui still tells the view of the double click's second one (T-600)
                v.click_taken = double == Some(i);
                v.frame_ui(&mut child, None);
                v.click_taken = false;
                if std::mem::take(&mut v.vid_strip.sound_clicked) {
                    view_click = Some((i, buttons::TileButton::Sound));
                }
            }
        }
        if let Some(h) = hidden {
            show_pointer(ctx, h);
        }
        if let Some(events) = kept {
            ctx.input_mut(|i| i.events.extend(events));
        }
        view_click
    }

    /// Clip screens (T-216): each tile's label on an opaque plate at its top left, the reference's
    /// prefixed REF; drawn over the video, under the focus outline.
    fn draw_labels(&self, painter: &egui::Painter, rect: egui::Rect, plate_fill: egui::Color32) {
        for i in 0..self.tiles.len() {
            let src = self.clip_flash_source(i);
            let (Some(r), Some(label)) = (self.shown(i, rect), self.tiles[src].label.as_ref())
            else {
                continue;
            };
            let galley =
                painter.layout_no_wrap(label.clone(), style::prop(style::BODY), style::TILE_INK);
            let plate = egui::Rect::from_min_size(
                r.min + egui::vec2(PLATE_INSET, PLATE_INSET),
                galley.size() + 2.0 * PLATE_PAD,
            )
            .intersect(r);
            painter.rect_filled(plate, 3.0, plate_fill);
            painter
                .with_clip_rect(plate)
                .galley(plate.min + PLATE_PAD, galley, style::TILE_INK);
        }
    }

    /// A tile whose core could not play its file says so, in its middle (audit entry 11).
    fn draw_broken(&self, painter: &egui::Painter, rect: egui::Rect, plate_fill: egui::Color32) {
        for i in 0..self.tiles.len() {
            let (Some(r), Some(why)) = (self.shown(i, rect), self.tiles[i].broken()) else {
                continue;
            };
            let room = (r.width() - 2.0 * (PLATE_INSET + PLATE_PAD.x)).max(1.0);
            let font = style::prop(style::BODY);
            let galley = painter.layout(why.to_string(), font, style::TILE_INK, room);
            let plate = egui::Rect::from_center_size(r.center(), galley.size() + 2.0 * PLATE_PAD);
            let painter = painter.with_clip_rect(r);
            painter.rect_filled(plate, 3.0, plate_fill);
            painter.galley(plate.min + PLATE_PAD, galley, style::TILE_INK);
        }
    }

    /// The focused tile's outline. T-344 (D-336): a key or the pointer this frame keeps it; it hides after
    /// its seconds. T-448: a motion that moved no pixel is no pointer at work.
    fn draw_outline(
        &mut self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        accent: egui::Color32,
        verbose: bool,
    ) {
        let active = ctx.input(|i| input_active(&i.events, self.last_pointer, i.pixels_per_point));
        // T-364 (DESIGN 40.2): the pointer over the bar holds the outline, so grow / shrink show which
        let over_bar = self
            .bar_rect
            .zip(ctx.input(|i| i.pointer.hover_pos()))
            .is_some_and(|(b, p)| b.contains(p));
        let (outline, changed, wait) =
            self.outline
                .update(std::time::Instant::now(), self.focus, active || over_bar);
        if changed && verbose {
            println!(
                "blik: tile outline {}",
                if outline { "shown" } else { "hidden" }
            );
        }
        if let Some(wait) = wait {
            ctx.request_repaint_after(wait);
        }
        if outline && !self.filled && self.tiles.len() > 1 {
            if let Some(f) = self.focused() {
                painter.rect_stroke(
                    f.rect,
                    0.0,
                    egui::Stroke::new(OUTLINE, accent),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }

    /// T-365 (D-359): the reorder mode dims every tile and shows its place large in its middle,
    /// a picked tile its new place in the accent colour.
    fn draw_reorder(&self, painter: &egui::Painter, rect: egui::Rect, accent: egui::Color32) {
        if self.reorder.is_some() {
            for i in 0..self.tiles.len() {
                let Some(r) = self.shown(i, rect) else {
                    continue;
                };
                painter.rect_filled(r, 0.0, style::REORDER_DIM);
                let (text, ink) = match self.picked_as(i) {
                    Some(k) => (k.to_string(), accent),
                    None => ((i + 1).to_string(), style::TILE_INK),
                };
                painter.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional((r.height() / 3.0).max(style::BODY)),
                    ink,
                );
            }
        }
    }

    /// What stands there while there is no tile, or while they start.
    fn draw_waiting(
        &self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        rect: egui::Rect,
        palette: &blik_core::Palette,
    ) {
        let starting = self.tiles.iter().any(|tile| tile.pending);
        let waiting = if starting {
            Some("starting the tiles")
        } else if self.tiles.is_empty() {
            Some("no tiles yet: blik --tile-into=THIS_SOCKET adds one")
        } else {
            None
        };
        if let Some(text) = waiting {
            style::plated(
                painter,
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                style::prop(style::LARGE),
                color(palette.accent),
                palette,
            );
        }
        // a starting tile draws in the next frame; a window waiting for its first tile sleeps (the
        // socket's line wakes it)
        if starting {
            ctx.request_repaint();
        }
    }
}
