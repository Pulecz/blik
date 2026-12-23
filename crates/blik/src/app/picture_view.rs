//! The picture and all that is painted over it (`content`), its zoom and place, and the lines at the window's edge.

use super::books::book_line;
use super::strip_view::StripTiles;
use super::video_view::Host;
#[cfg(feature = "video")]
use crate::video_tiles;
use crate::{
    chrome, color, compare, fmt_mtime_utc, format_line, grid, info_panel, loupe, stays_for,
    strip_parts, style, App,
};
use blik_core::colour::Space;
#[cfg(any(feature = "wasm", feature = "video"))]
use blik_core::ItemId;
use blik_core::{base_scale, units, Command, Limits, Mode, ScaleMode, ViewState};
use eframe::egui;
use std::path::Path;
use std::time::{Duration, Instant};

/// The texture filter mode (`n`, T-013, D-082).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Filter {
    /// Linear up to 200 % on screen, nearest above: smooth when fitting, real pixels when peeping.
    Auto,
    Nearest,
    Linear,
}

impl Filter {
    /// Whether the view wants sharp pixels at `screen_scale` (device pixels per image pixel).
    fn nearest_at(self, screen_scale: f32) -> bool {
        match self {
            Filter::Auto => screen_scale > 2.0,
            Filter::Nearest => true,
            Filter::Linear => false,
        }
    }
}

/// The checkerboard tile: 2 x 2 squares of 8 px, repeated over the image rect (D-083).
pub(crate) fn checker_image() -> egui::ColorImage {
    let (a, b) = (style::CHECKER_DARK, style::CHECKER_LIGHT);
    let pixels = (0..16 * 16)
        .map(|i| {
            if ((i % 16) / 8 + (i / 16) / 8) % 2 == 0 {
                a
            } else {
                b
            }
        })
        .collect();
    egui::ColorImage::new([16, 16], pixels)
}

/// What a view tile had before another tile's fill held it (T-363, D-276).
#[cfg(feature = "video")]
pub(crate) struct ViewHeld {
    /// Its video's pause before (None: no video then).
    pub(crate) video_paused: Option<bool>,
    /// Its video's mute before, when the fill muted it (`tile_sound = "all"`).
    pub(crate) video_muted: Option<bool>,
    /// The slideshow was on.
    pub(crate) slideshow: bool,
    /// The collage's cells that were playing.
    pub(crate) cells: Vec<ItemId>,
}

/// The time left before the information line `line` fades, or None once it is due.
pub(crate) fn fade_left(line: &str, age: Duration) -> Option<Duration> {
    stays_for(line).checked_sub(age).filter(|d| !d.is_zero())
}

impl App {
    /// One zoom input by `factor` around `anchor` (from the viewport's centre), inside the shown
    /// picture's limits; past one the picture stretches and comes back (T-452).
    fn zoom_step(&mut self, factor: f32, anchor: (f32, f32)) {
        self.zoom_band = self.view.zoom_step(
            factor,
            anchor,
            self.zoom_limits,
            self.zoom_band.take(),
            self.frame_start,
        );
    }

    /// `+` / `-`: x1.5 a press, x1.1 a repeat of a held one. A strip keeps its x1.1 (its width is
    /// what is read, T-085).
    pub(crate) fn zoom_key(&mut self, into: bool) {
        use blik_core::view::{ZOOM_KEY, ZOOM_KEY_HELD};
        let strip = self.strip_limit().is_some();
        let by = if strip || self.key_held {
            ZOOM_KEY_HELD
        } else {
            ZOOM_KEY
        };
        let factor = if into { by } else { 1.0 / by };
        if strip {
            self.view.zoom_by(factor);
        } else {
            self.zoom_step(factor, (0.0, 0.0));
        }
    }

    /// A stretched zoom goes to its limit at once: another command runs, or the picture leaves.
    pub(crate) fn zoom_settle(&mut self) {
        if let Some(b) = self.zoom_band.take() {
            let end = self.frame_start + 2 * blik_core::view::ZOOM_BACK;
            self.view.zoom_back(b, self.zoom_limits, end);
        }
    }

    /// T-333 (D-341 R3): the view of the picture the viewer leaves, kept under its file. A strip's
    /// view is its own (T-085), so a strip keeps nothing.
    pub(crate) fn keep_view(&mut self) {
        let Some(path) = self.view_of.take() else {
            return;
        };
        let Some(mem) = self.view_memory.as_mut() else {
            return;
        };
        let view = if self.strip_shown {
            ViewState::default()
        } else {
            self.view
        };
        mem.keep(&path, blik_core::sharpness::Stamp::of(&path), view);
    }

    /// T-333: the view kept for the picture now shown, when its file is the same as then.
    pub(crate) fn recall_view(&mut self) {
        let Some(mem) = self.view_memory.as_mut() else {
            return;
        };
        let Some(path) = self
            .playlist
            .current()
            .and_then(|it| it.source.path())
            .map(Path::to_path_buf)
        else {
            return;
        };
        if let Some(v) = mem.recall(&path, blik_core::sharpness::Stamp::of(&path)) {
            self.view = v;
            if self.verbose {
                println!(
                    "blik: view recalled zoom {:.3} pan {:.0},{:.0} quarters {} ({} kept)",
                    v.zoom,
                    v.pan.0,
                    v.pan.1,
                    v.rotation_quarters,
                    mem.len()
                );
            }
        }
        self.view_of = Some(path);
    }

    /// The status line (bottom-left of `area`): the last operation and its undo hint, a mark count, a
    /// warning, the first video's hint. Over a picture and over a video alike (T-124: a video
    /// returned before it, so the hint never showed).
    fn draw_status_line(&self, painter: &egui::Painter, area: egui::Rect) {
        if self.draw_rename(painter, area) {
            return;
        }
        if let Some(msg) = &self.status {
            // D-150: on a dark plate, readable over any picture; a failure or refusal in amber. A line
            // set this frame has not settled yet, so its own flag decides until it has.
            let alert = self.status_alert
                || (self.status_alert_shown && self.status.as_ref() == self.status_shown.as_ref());
            let color = if alert {
                color(self.palette.alert)
            } else {
                style::text(&self.palette)
            };
            let plate = style::plated(
                painter,
                area.left_bottom() + egui::vec2(style::MARGIN, -style::MARGIN),
                egui::Align2::LEFT_BOTTOM,
                msg,
                style::prop(style::BODY),
                color,
                &self.palette,
            );
            // a running video tool's share done: a bar along the plate's bottom edge (D-200)
            if let Some(f) = self.status_progress(msg) {
                let bar = egui::Rect::from_min_size(
                    egui::pos2(plate.min.x, plate.max.y - 3.0),
                    egui::vec2(plate.width() * f, 3.0),
                );
                painter.rect_filled(bar, 0.0, crate::color(self.palette.accent));
            }
        }
    }

    /// The share a video tool has done while the status line shows its progress line.
    pub(crate) fn status_progress(&self, line: &str) -> Option<f32> {
        #[cfg(feature = "video")]
        if let Some((f, shown)) = self.video_tool.as_ref().and_then(|r| r.progress.as_ref()) {
            return (shown == line).then_some(*f);
        }
        let _ = line;
        None
    }

    /// IPC text (T-063): `show-text`, then the `osd-overlay` panels, from `top` down at the left of
    /// `rect`. Over a picture and over a video alike (the controller's panel stays on a video,
    /// T-116).
    fn draw_ipc_text(&mut self, painter: &egui::Painter, rect: egui::Rect, mut top: f32) {
        if self
            .osd_text
            .as_ref()
            .is_some_and(|(_, until)| *until <= Instant::now())
        {
            self.osd_text = None;
        }
        let shown = self.osd_text.iter().map(|(t, _)| t);
        for text in shown.chain(self.osd_overlays.values()) {
            if text.is_empty() {
                continue;
            }
            let pad = style::PAD;
            let galley = painter.layout(
                text.clone(),
                style::prop(style::LARGE),
                style::OSD_TEXT,
                (rect.width() - 2.0 * style::MARGIN - pad * 2.0).max(100.0),
            );
            let at = egui::pos2(rect.min.x + style::MARGIN, top);
            let panel = egui::Rect::from_min_size(at, galley.size() + egui::vec2(pad, pad) * 2.0);
            painter.rect_filled(panel, 4.0, style::OSD_PLATE);
            painter.galley(at + egui::vec2(pad, pad), galley, style::OSD_TEXT);
            top = panel.max.y + 8.0;
        }
    }

    /// The display-image -> screen transform the viewer paints with: (center, scale, display dims).
    /// Shared by the crop pointer handling and the crop overlay so both see the same geometry.
    pub(crate) fn view_transform(
        &self,
        viewport: egui::Rect,
        dims: (u32, u32),
    ) -> (egui::Pos2, f32) {
        let scale = base_scale(
            self.view.mode,
            dims.0,
            dims.1,
            viewport.width(),
            viewport.height(),
        ) * self.view.zoom;
        let center = viewport.center() + egui::vec2(self.view.pan.0, self.view.pan.1);
        (center, scale)
    }
}

impl App {
    /// The content side of the window: the grid overview or the single-image viewer, painted into the
    /// area the tree panel leaves (the whole window when the panel is hidden).
    pub(crate) fn content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let ctx = ctx.clone();
        // Grid overview: draw the virtualized thumbnail grid and skip the viewer's draw + pointer handling.
        if self.mode == Mode::Grid {
            grid::draw(self, ui, &ctx);
            return;
        }
        // the grid's keyframe slideshows end with the grid (T-139)
        #[cfg(feature = "video")]
        self.grid_shows.clear(self.verbose);

        // --- draw region: reserve it so drag = pan and scroll = zoom ---
        let rect = ui.max_rect();
        // Collage (T-065): its page instead of one picture.
        self.collage_fix();
        let collage_rects = if self.collage_on() {
            Some(self.collage_rects(rect))
        } else {
            None
        };
        // Decode-to-fit: neighbours are cached at this region's size in physical pixels (O-8); in the
        // collage at the largest cell's (DESIGN 16). Cheap every frame; the worker only reacts when the
        // region grows.
        let ppp = ctx.pixels_per_point();
        let (fit_w, fit_h) = match &collage_rects {
            Some(r) => r
                .iter()
                .fold((1.0f32, 1.0f32), |(w, h), p| (w.max(p.w), h.max(p.h))),
            None => (rect.width(), rect.height()),
        };
        if !self.may_draw(self.tex_space) {
            // a picture past sRGB cannot stay in a view whose others are sRGB: decoded again for it
            self.tex = None;
            self.tiles = None;
            self.tex_key = None;
            self.tex_space = Space::Srgb;
        }
        self.limits = Limits {
            fit: (
                (fit_w * ppp).round().max(1.0) as u32,
                (fit_h * ppp).round().max(1.0) as u32,
            ),
            max_dim: self.max_tex,
            // A JPEG at least twice the window decodes at libjpeg-turbo's scale that still covers it,
            // in the viewer too (T-081, D-162) unless `[advanced] jpeg_scaled_first_paint = false`
            // (D-165): a zoom past it asks for the full decode below. The collage always does.
            scaled_jpeg: collage_rects.is_some() || self.jpeg_scaled_first_paint,
            // T-085: a tall strip is kept at the window's width, not as a fit sliver.
            strips: self.strip_detect && collage_rects.is_none(),
            reach: self.reach(),
        };
        // T-166: a grown region re-fits now; before, nothing asked until a key or the draw path's full
        // request below, whose full frame then stayed the entry (70 MB, radius 1, a LUT on 17.7 MP).
        if self.prefetch.set_limits(self.limits) {
            self.refocus();
        }
        let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        // Video tiles (T-161, D-226): each tile's frame in its cell, the mouse to the tile under it.
        #[cfg(feature = "video")]
        if self.video_tiles.is_some() {
            // T-364 (D-358): the bar's strip of its own; the tiles, the socket text and the status
            // plate keep the rest
            let edge = match self.video_tiles.as_ref() {
                Some(t) if t.clip_screens_open() => blik_core::config::TilesBar::Off,
                _ => self.tiles_cfg.bar,
            };
            let (area, bar) = video_tiles::bar_split(rect, edge);
            // T-391 (D-371): under `tiles_bar_hide_secs` the bar shows and hides; T-393 (D-376): while
            // it shows the tiles keep the window less its strip, so it covers no tile's seekbar or row,
            // and they take the whole window again once it hides (one reshape each way)
            if self.tiles_cfg.bar_hides.is_some() {
                let shown = bar.filter(|b| self.tiles_bar_shows(&ctx, *b));
                let now = if shown.is_some() { area } else { rect };
                self.tiles_content(ui, &ctx, now, area, &resp);
                match shown {
                    Some(b) => self.tiles_bar(ui, &ctx, b),
                    None => {
                        if let Some(t) = self.video_tiles.as_mut() {
                            t.bar_rect = None;
                        }
                    }
                }
                // the plate and the socket's text keep clear of the bar's strip, shown or not, so
                // they never jump with it
                self.draw_ipc_text(ui.painter(), area, area.min.y + 10.0);
                self.draw_status_line(ui.painter(), area);
                return;
            }
            if let Some(b) = bar {
                self.tiles_bar(ui, &ctx, b);
            } else if let Some(t) = self.video_tiles.as_mut() {
                t.bar_rect = None;
            }
            self.tiles_content(ui, &ctx, area, area, &resp);
            self.draw_ipc_text(ui.painter(), area, area.min.y + 10.0);
            self.draw_status_line(ui.painter(), area);
            return;
        }
        // A video plays in the whole area; the mouse is mpv's (T-116, D-180).
        #[cfg(feature = "video")]
        if collage_rects.is_none() && self.video_shown().is_some() {
            self.video_content(ui, &ctx, rect);
            let mut top = rect.min.y + 10.0;
            if self.show_info {
                let lines = self.video_info_lines();
                let panel = info_panel::Panel::of(&lines, None, false);
                let plate = info_panel::draw(ui.painter(), rect, &panel, &self.palette);
                top = plate.max.y.max(top);
            }
            self.draw_ipc_text(ui.painter(), rect, top);
            // the lines at the bottom stand above blik's strip
            let above = match self.vid_strip.rect {
                Some(strip) => rect.with_max_y(strip.min.y),
                None => rect,
            };
            self.draw_status_line(ui.painter(), above);
            self.draw_list_end(ui.painter(), above);
            return;
        }
        // Compare view (D-136): the active picture draws in the first cell, the reference in the second.
        self.compare_fix();
        let cells = self.compare_cells(rect);
        let view_rect = cells.as_ref().map_or(rect, |c| {
            egui::Rect::from_min_size(
                egui::pos2(c[0].picture.x, c[0].picture.y),
                egui::vec2(c[0].picture.w, c[0].picture.h),
            )
        });
        if collage_rects.is_some() {
            // The collage: a click puts the cursor on a cell, a double click opens it full size.
            if resp.clicked() || resp.double_clicked() {
                if let Some(at) = resp.interact_pointer_pos() {
                    self.collage_click(at, resp.double_clicked());
                }
            }
        } else if self.crop.is_some() {
            // Crop mode: the drag frames instead of panning, clicks never navigate; wheel zoom and
            // middle-click fit stay so the user can zoom while framing.
            let mods = ctx.input(|i| i.modifiers);
            self.crop_pointer(&resp, rect, mods);
        } else if resp.dragged() {
            let d = resp.drag_delta();
            self.view.pan_by(d.x, d.y);
        }
        // --- the strip view (T-085, D-177): open at the top, keep inside the ends, wheel scrolls ---
        self.view_area = (view_rect.width(), view_rect.height());
        if self.strip_pending
            && self
                .playlist
                .current_id()
                .is_some_and(|id| self.prefetch.get(id).is_some())
        {
            self.strip_pending = false;
            if self.strip_limit().is_some() {
                self.strip_shown = true;
                self.view.set_mode(ScaleMode::Width);
                if let Some(limit) = self.strip_limit() {
                    self.view.strip_end(true, limit);
                    self.note_strip("open", limit);
                    // its top screen gets a whole slideshow interval (D-191)
                    self.slide_timer.restart(Instant::now());
                }
            }
        }
        let strip = self.strip_limit();
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if let Some(unit) = ui.input(|i| {
            i.events.iter().rev().find_map(|e| match e {
                egui::Event::MouseWheel { unit, .. } => Some(*unit),
                _ => None,
            })
        }) {
            self.wheel_touch = unit == egui::MouseWheelUnit::Point;
        }
        if strip.is_some() {
            // Ctrl+wheel arrives as egui's zoom gesture: zoom the strip, 0.25x-4x of the width fit.
            let zoom = ui.input(|i| i.zoom_delta());
            if zoom != 1.0 && resp.hovered() {
                let anchor = resp.hover_pos().map_or((0.0, 0.0), |c| {
                    let a = c - view_rect.center();
                    (a.x, a.y)
                });
                let factor = (self.view.zoom * zoom).clamp(0.25, 4.0) / self.view.zoom;
                self.view.zoom_at(factor, anchor);
                if let Some(limit) = self.strip_limit() {
                    self.note_strip("zoom", limit);
                }
            }
            if let Some(limit) = self.strip_limit() {
                if scroll != 0.0 && resp.hovered() {
                    self.view.strip_scroll(-scroll, limit);
                    self.note_strip("wheel", limit);
                } else {
                    self.view.strip_scroll(0.0, limit);
                }
            }
        } else if scroll != 0.0 && resp.hovered() && collage_rects.is_none() {
            // T-452: a wheel's detent, or a touchpad's pixels; egui smooths a detent over a few frames
            let line = ctx.options(|o| o.input_options.line_scroll_speed);
            let amount = if self.wheel_touch {
                scroll
            } else {
                scroll / line
            };
            let factor = blik_core::view::wheel_factor(amount, self.wheel_touch);
            // Zoom toward the cursor: the image pixel under the mouse stays put. Anchor is the pointer
            // offset from the viewport center; fall back to center-zoom if the pointer is unavailable.
            match resp.hover_pos() {
                Some(cursor) => {
                    // comparing, the anchor is taken in the pane under the pointer
                    let pane = cells
                        .as_ref()
                        .filter(|_| !view_rect.contains(cursor))
                        .and_then(|c| {
                            c.iter().skip(1).find_map(|c| {
                                let r = egui::Rect::from_min_size(
                                    egui::pos2(c.picture.x, c.picture.y),
                                    egui::vec2(c.picture.w, c.picture.h),
                                );
                                r.contains(cursor).then_some(r)
                            })
                        })
                        .unwrap_or(view_rect);
                    let a = cursor - pane.center();
                    self.zoom_step(factor, (a.x, a.y));
                }
                None => self.zoom_step(factor, (0.0, 0.0)),
            }
        }
        // Mouse clicks (egui reports no click for a press that became a drag, so panning never steps):
        // middle = fit; with `[mouse] click_navigates`, left = next and right = prev; under
        // `--keys=mpv` right pauses the slideshow and middle is prev (D-337). Only fit works in a crop.
        let clicked = if resp.middle_clicked() {
            Some(blik_core::input::MouseButton::Middle)
        } else if resp.clicked() {
            Some(blik_core::input::MouseButton::Left)
        } else if resp.secondary_clicked() {
            Some(blik_core::input::MouseButton::Right)
        } else {
            None
        };
        // T-507: the menu's click; while it is up any other click closes it and does nothing else
        let menu_up = self.context_menu.is_some();
        let free = self.right_is_free();
        let menu_click = self.right_opens_menu(&ctx, free)
            && resp.secondary_clicked()
            && self.crop.is_none()
            && collage_rects.is_none();
        let clicked = clicked.filter(|_| !menu_up && !menu_click);
        if let Some(at) = resp.interact_pointer_pos().filter(|_| menu_click) {
            self.open_context_menu(at, &ctx);
        }
        // T-452: with `[mouse] click_navigates = false` a double click zooms to 2.5x at the pointer, and
        // back to fit from any other zoom (with it on, two clicks are two pictures)
        if resp.double_clicked()
            && !menu_up
            && !self.mouse_click_navigates
            && collage_rects.is_none()
            && cells.is_none()
            && strip.is_none()
            && self.crop.is_none()
        {
            if (self.view.zoom - 1.0).abs() < 0.001 {
                let at =
                    resp.interact_pointer_pos().unwrap_or(view_rect.center()) - view_rect.center();
                self.zoom_step(blik_core::view::ZOOM_DOUBLE_CLICK, (at.x, at.y));
            } else {
                self.execute(Command::Fit, &ctx);
            }
        }
        if let (Some(b), None) = (clicked, &collage_rects) {
            let profile = self.keymap.profile();
            if let Some(c) = blik_core::input::picture_click(profile, self.mouse_click_navigates, b)
            {
                if c == Command::Fit || self.crop.is_none() {
                    self.execute(c, &ctx);
                }
            }
        }

        // --- current-item facts (identity is the stable id now; the list can be empty after a cull) ---
        let len = self.playlist.len();
        let cursor = self.playlist.cursor();
        let cur_id = self.playlist.current_id();
        let cur_source = self.playlist.current().map(|it| it.source.clone());
        let marked_count = self.playlist.marked_count();
        let cur_marked = cur_id
            .map(|id| self.playlist.is_marked(id))
            .unwrap_or(false);

        // --- resolve the current image's active frame + upload it if changed ---
        // T-180 (D-241): a spread waits for its second page's size, drawn as a decode in progress
        let spread_wait = self.spread_pending();
        let space = self.frame_space(&ctx);
        let ready = cur_id
            .and_then(|id| self.prefetch.get(id))
            .filter(|r| self.may_draw(r.space()))
            .filter(|_| !spread_wait);
        let frames = ready.as_ref().map(|r| std::sync::Arc::clone(&r.frames));
        let have_tex = frames.is_some();
        // T-399: a new current picture starts its `shown` line's clock at this frame's start
        self.note_ask();
        if cur_id.is_some() && self.ev_shown.map(|e| e.0) != cur_id {
            self.ev_shown = cur_id.map(|id| (id, self.frame_start, have_tex, false));
        }
        if let (Some(frames), Some(id), Some(src)) = (&frames, cur_id, &cur_source) {
            let elapsed = self.elapsed_ms();
            let fidx = frames.frame_at(elapsed);
            let is_full = ready.as_ref().map(|r| r.is_full).unwrap_or(true);
            let new_image = self.tex_key.map(|(k, _, _)| k) != Some(id);
            // an sRGB picture compared with a wide one goes up converted (T-527)
            let have = ready.as_ref().map_or(Space::Srgb, |r| r.space());
            let to_space = space.unless(have);
            let tile_rows = self.strip_tile_rows(&frames.frames[fidx].image, frames.frames.len());
            #[cfg(feature = "wasm")]
            let lut_changed = self.lut_on != self.tex_lut || self.peaking_on != self.tex_peaking;
            #[cfg(not(feature = "wasm"))]
            let lut_changed = false;
            // T-166: a bigger fit copy (the window grew, `set_limits` re-fitted) replaces the smaller one
            // on screen; compared at the size `texture_of` uploads (at most `max_tex`), so a picture past
            // the GPU's limit never re-uploads every frame.
            let refit = !is_full && self.tiles.is_none() && tile_rows.is_none() && {
                let img = &frames.frames[fidx].image;
                let (w, h) = blik_core::fit_dims(img.width, img.height, self.max_tex, self.max_tex);
                w > self.tex_px.0 || h > self.tex_px.1
            };
            // Upload when the image / frame changed, or when a full entry replaced the fit copy on screen.
            // A full texture is KEPT when the entry shrinks back to its fit copy (nothing new to show).
            let upload = match self.tex_key {
                Some((k, f, tex_full)) => {
                    k != id
                        || f != fidx
                        || (is_full && !tex_full)
                        || self.want_nearest != self.tex_nearest
                        || space != self.tex_space
                        || tile_rows.is_some() != self.tiles.is_some()
                        || lut_changed
                        || refit
                }
                None => true,
            };
            // D-317: while the collage's page covers the window nobody sees this picture: it goes up when the
            // collage closes or a cell goes full size, and a page turn is spared the upload's 3 ms (T-529)
            let upload = upload && !self.collage_on();
            if upload {
                let img = &frames.frames[fidx].image;
                if self.tiles.is_some() {
                    self.note_strip_frames();
                }
                // `upload_ms` covers everything between the decoded frame and the texture handle: the
                // max_tex downscale below (a 1342x11035 PNG pays it), the ColorImage copy, and the upload.
                // A tiled strip uploads its tiles while it draws (T-115), so nothing is shrunk here.
                let t_upload = Instant::now();
                let tex_px = if let Some(rows) = tile_rows {
                    self.tex = None;
                    self.tiles = Some(StripTiles {
                        frames: std::sync::Arc::clone(frames),
                        frame: fidx,
                        tex: vec![None; rows.len()],
                        rows,
                        nearest: self.want_nearest,
                        pending: None,
                    });
                    (img.width, img.height)
                } else {
                    let previewed = self.lut_preview(img);
                    // T-092: peaking marks over the LUT's colours when both are on
                    let marked = self.peaking_preview(previewed.as_ref().unwrap_or(img));
                    let previewed = marked.or(previewed);
                    let shown = previewed.as_ref().unwrap_or(img);
                    let (tex, tex_px) = texture_of(
                        &ctx,
                        "current",
                        shown,
                        self.max_tex,
                        self.want_nearest,
                        to_space,
                    );
                    self.tex = Some(tex);
                    self.tiles = None;
                    tex_px
                };
                #[cfg(feature = "wasm")]
                {
                    self.tex_lut = self.lut_on;
                    self.tex_peaking = self.peaking_on;
                }
                self.tex_nearest = self.want_nearest;
                self.tex_space = space;
                let upload_ms = t_upload.elapsed().as_secs_f32() * 1000.0;
                self.tex_key = Some((id, fidx, is_full));
                self.tex_dims = ready
                    .as_ref()
                    .map(|r| r.full_dims)
                    .unwrap_or((img.width, img.height));
                self.tex_px = tex_px;
                let (decode_ms, read_ms, scale_ms) = ready
                    .as_ref()
                    .map(|r| (r.decode_ms, r.read_ms, r.scale_ms))
                    .unwrap_or((0.0, 0.0, 0.0));
                self.note_first_paint(Some((decode_ms, read_ms, scale_ms, upload_ms)));
                if new_image {
                    self.note_shown(id, src, ready.as_ref().map(|r| r.full_dims));
                    self.note_shown_picture(id, frames.is_animated());
                }
                if new_image {
                    if let Some(book) = src.path().filter(|_| src.is_book()) {
                        // T-182: the cover's line, its page count kept by the cover's read.
                        let line = book_line(book);
                        if self.verbose {
                            println!("blik: book line {line}");
                        }
                        self.status = Some(line);
                        // T-183: the mark's count, kept per item
                        if let Some(n) = blik_core::archive::page_count(book) {
                            self.book_pages.insert(id, n);
                        }
                    }
                }
                if self.verbose && self.verbose_id != Some(id) {
                    println!(
                        "blik: showing {} ({}/{}) {}x{} texture {}x{}{}{} decode_ms={decode_ms:.1} \
                         scale_ms={scale_ms:.1} upload_ms={upload_ms:.1}",
                        src.location(),
                        cursor + 1,
                        len,
                        self.tex_dims.0,
                        self.tex_dims.1,
                        tex_px.0,
                        tex_px.1,
                        self.tiles
                            .as_ref()
                            .map(|t| format!(" tiles {}", t.rows.len()))
                            .unwrap_or_default(),
                        if is_full { " full" } else { " fit" },
                    );
                    self.verbose_id = Some(id);
                    if is_full {
                        self.verbose_full_id = Some(id);
                    }
                } else if self.verbose && is_full && self.verbose_full_id != Some(id) {
                    // The full frame replaced the scaled first paint (T-081, DESIGN 19).
                    println!(
                        "blik: full {} texture {}x{}{} decode_ms={decode_ms:.1} upload_ms={upload_ms:.1}",
                        src.location(),
                        tex_px.0,
                        tex_px.1,
                        self.tiles
                            .as_ref()
                            .map(|t| format!(" tiles {}", t.rows.len()))
                            .unwrap_or_default(),
                    );
                    self.verbose_full_id = Some(id);
                } else if self.verbose && refit {
                    println!(
                        "blik: refit {} texture {}x{} upload_ms={upload_ms:.1}",
                        src.location(),
                        tex_px.0,
                        tex_px.1,
                    );
                }
            }
            // The centre's real size is known now (first upload) or changed (its full entry shrank to the
            // fit copy once the draw region was known, or a full decode landed): re-derive the read-ahead
            // radius from it - the budget reads 1 image ahead at 60 MB a frame, 8 at 10 MB.
            let bytes = frames.bytes();
            if new_image || bytes != self.cur_bytes {
                self.cur_bytes = bytes;
                self.refocus();
            }
            // Reactive animation: wake exactly at the next frame boundary (a still image never does).
            if self.playing && frames.is_animated() {
                let next = frames.ms_to_next_frame(elapsed).clamp(1, 1000);
                ctx.request_repaint_after(Duration::from_millis(next as u64));
            }
        }
        self.crop_when_ready();

        // T-180: the second page of a pair, beside the current one
        let pair_of = self.spread_partner();
        let partner = match (pair_of, cur_id) {
            (Some(second), Some(first)) if have_tex => self.spread_upload(&ctx, first, second),
            _ => None,
        };
        if pair_of.is_none() && have_tex && self.spreads_on_screen() {
            if let Some(id) = cur_id {
                self.spread_note_alone(id);
            }
        }

        // --- paint ---
        self.wide.drew(space);
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, color(self.palette.background));

        // T-459: the shown picture cannot open, and the window is its own
        let mut fail_here = false;
        // the active picture stays inside its pane while comparing
        let clipped = painter.with_clip_rect(view_rect);
        if let Some(r) = &collage_rects {
            self.draw_collage(painter, r, &ctx);
        } else if have_tex && (self.tex.is_some() || self.tiles.is_some()) {
            let tex = self.tex.clone();
            // T-180: a pair is one picture, the second page scaled to the first one's height
            let pair = partner.as_ref().filter(|_| tex.is_some()).map(|p| {
                let (w2, h2) = p.dims;
                let w2s = (w2 as f32 * self.tex_dims.1 as f32 / h2.max(1) as f32).round() as u32;
                (p.tex.clone(), w2s.max(1))
            });
            let (w, h) = match &pair {
                Some((_, w2s)) => (self.tex_dims.0 + w2s, self.tex_dims.1),
                None => self.tex_dims,
            };
            // Base scale uses rotation-adjusted dims so a rotated portrait still fits the viewport.
            let (fw, fh) = if self.view.rotation_swaps_axes() {
                (h, w)
            } else {
                (w, h)
            };
            let base = base_scale(
                self.view.mode,
                fw,
                fh,
                view_rect.width(),
                view_rect.height(),
            );
            self.zoom_limits = blik_core::view::ZoomLimits::of(base * ppp, w.min(h));
            if let Some(b) = self.zoom_band {
                self.zoom_band = self.view.zoom_back(b, self.zoom_limits, self.frame_start);
                ctx.request_repaint();
            }
            let scale = base * self.view.zoom;
            // Zoomed past the fit copy: the view draws more device pixels than the texture holds AND than
            // this region's fit copy holds. Ask for the full decode (a no-op once requested); it lands ~one
            // decode later and re-uploads. A texture smaller than the region's fit copy alone (the window
            // grew) is the re-fit's job, asked by `set_limits` above (T-166).
            let tex_full = self.tex_key.map(|(_, _, f)| f).unwrap_or(true);
            if !tex_full && pair.is_none() {
                let need = ((w as f32 * scale * ppp), (h as f32 * scale * ppp));
                let fit = self.limits.wanted(w, h);
                let have = (self.tex_px.0.max(fit.0), self.tex_px.1.max(fit.1));
                if need.0 > have.0 as f32 + 0.5 || need.1 > have.1 as f32 + 0.5 {
                    if let Some(id) = cur_id {
                        self.prefetch.want_full(id);
                    }
                }
            }
            let half = egui::vec2(w as f32, h as f32) * (scale * 0.5);
            let center = view_rect.center() + egui::vec2(self.view.pan.0, self.view.pan.1);
            let angle = self.view.rotation_quarters as f32 * std::f32::consts::FRAC_PI_2;
            // T-333: the first picture of a start reaches no `on_current_changed`; its view
            // belongs to it from its first frame
            if self.view_of.is_none() && self.view_memory.is_some() {
                self.view_of = self
                    .playlist
                    .current()
                    .and_then(|it| it.source.path())
                    .map(Path::to_path_buf);
            }
            if self.verbose {
                // where the picture is drawn, said when it changes (T-333's headless check)
                let now = [
                    center.x.round() as i32,
                    center.y.round() as i32,
                    half.x.round() as i32,
                    half.y.round() as i32,
                    self.view.rotation_quarters as i32,
                ];
                if self.drawn_said != Some(now) {
                    self.drawn_said = Some(now);
                    println!(
                        "blik: picture drawn centre {},{} half {}x{} quarters {}",
                        now[0], now[1], now[2], now[3], now[4]
                    );
                }
            }
            // T-013: the filter the next upload uses (a change re-uploads from the cached frame).
            let want = self.filter.nearest_at(scale * ppp);
            if want != self.want_nearest {
                self.want_nearest = want;
                ctx.request_repaint();
            }
            if let Some(checker) = self.checker_tex.as_ref().filter(|_| self.checker) {
                // tiles of 16 points: the uv runs past 1.0 and the texture repeats
                let uv = egui::pos2(half.x / 8.0, half.y / 8.0);
                draw_image_quad(&clipped, checker.id(), center, half, angle, uv);
            }
            if let Some(tex) = tex {
                match &pair {
                    Some((second, w2s)) => {
                        // each page's centre is its offset from the pair's, turned with the view
                        let (w1, w2) = (self.tex_dims.0 as f32, *w2s as f32);
                        let along = |dx: f32| {
                            let (sin, cos) = angle.sin_cos();
                            egui::vec2(dx * cos, dx * sin)
                        };
                        let total = w1 + w2;
                        // right to left (T-181, D-242) the first page sits on the right
                        let pages = if self.rtl {
                            [
                                (second.id(), w2, -total / 2.0 + w2 / 2.0),
                                (tex.id(), w1, total / 2.0 - w1 / 2.0),
                            ]
                        } else {
                            [
                                (tex.id(), w1, -total / 2.0 + w1 / 2.0),
                                (second.id(), w2, total / 2.0 - w2 / 2.0),
                            ]
                        };
                        for (id, pw, dx) in pages {
                            draw_image_quad(
                                &clipped,
                                id,
                                center + along(dx * scale),
                                egui::vec2(pw, h as f32) * (scale * 0.5),
                                angle,
                                egui::pos2(1.0, 1.0),
                            );
                        }
                    }
                    None => draw_image_quad(
                        &clipped,
                        tex.id(),
                        center,
                        half,
                        angle,
                        egui::pos2(1.0, 1.0),
                    ),
                }
                // what a slideshow fade starts from
                self.last_draw = vec![(egui::Rect::from_center_size(center, half * 2.0), tex)];
            } else {
                // T-115: a strip over the texture limit, in tiles (it is never rotated, `strip_tile_rows`)
                self.draw_strip_tiles(
                    &ctx,
                    &clipped,
                    egui::Rect::from_center_size(center, half * 2.0),
                    view_rect,
                );
            }
            // T-183 (D-238): a comic book's mark on its cover, once the cover is the texture shown
            let book = self
                .playlist
                .current()
                .filter(|it| it.source.is_book())
                .map(|it| it.id)
                .filter(|id| self.tex_key.is_some_and(|(k, _, _)| k == *id))
                .filter(|_| self.compare.is_none() && self.collage.is_none() && !self.tiles_on());
            if let Some(id) = book {
                let icons = self.load_icons(&ctx);
                let size = if self.view.rotation_swaps_axes() {
                    egui::vec2(half.y, half.x) * 2.0
                } else {
                    half * 2.0
                };
                let cover = egui::Rect::from_center_size(center, size).intersect(view_rect);
                chrome::draw_book_mark(
                    &clipped,
                    cover,
                    self.book_pages.get(&id).copied(),
                    icons,
                    &self.palette,
                    style::BOOK_MARK,
                );
            }
            self.draw_crop(painter, rect);
        } else if let Some(src) = &cur_source {
            let err = cur_id.and_then(|id| self.prefetch.error(id));
            if self.verbose && self.verbose_id != cur_id {
                if let Some(e) = &err {
                    eprintln!("blik: cannot decode {}: {e}", src.location());
                    self.verbose_id = cur_id;
                }
            }
            // Not decoded yet (or failed). The worker will wake us when it lands; no continuous repaint:
            // the late line's one wake is `Waits::wake`'s.
            match err {
                // T-302: a failed picture's line goes on the amber plate (D-150), raised again when the
                // plate is empty (a key that cleared it, a line that faded), never in the middle
                Some(e) => {
                    if self.alerted_fail != cur_id || self.status.is_none() {
                        self.alerted_fail = cur_id;
                        let line = self.cannot_open_line(&src.label(), &e);
                        self.alert(line);
                        ctx.request_repaint();
                    }
                    fail_here = cells.is_none();
                }
                // T-313: a URL picture says "fetching" until the worker has its bytes
                None => {
                    if cur_id.is_some_and(|id| self.waits.note(id)) {
                        let bytes_in = cur_id.is_some_and(|id| self.prefetch.fetched(id));
                        let line = src.waiting_line(bytes_in, &self.position_text());
                        let at = style::waiting(painter, view_rect.center(), &line, &self.palette);
                        self.say_waiting(cur_id, &line, at, ctx.pixels_per_point());
                    }
                }
            }
        } else {
            // The list is empty: an image-less folder, everything culled, or a filter hid it (T-303).
            let line = self.empty_list_line();
            self.say_empty_line(&line);
            style::plated(
                painter,
                rect.center(),
                egui::Align2::CENTER_CENTER,
                line,
                style::prop(style::LARGE),
                style::dim_text(&self.palette),
                &self.palette,
            );
        }

        if let Some(cells) = cells.clone() {
            let act = have_tex.then_some(self.tex_dims);
            self.draw_compare(painter, cells, act, &ctx);
        }
        self.draw_fade(painter, &ctx);

        // --- the overlay's plugins (T-210): asked once per picture on blik-core's two plugin lanes,
        // off the window thread (B-68: 52-105 ms of it per picture before); each result is stored
        // when it comes and its line drawn from the next frame (the plate says nothing meanwhile) ---
        #[cfg(feature = "wasm")]
        {
            use blik_core::plugin_jobs::{Kind, Value};
            let done = self
                .plugin_jobs
                .as_ref()
                .map(blik_core::plugin_jobs::Jobs::take)
                .unwrap_or_default();
            for d in done {
                if self.verbose {
                    println!("blik: {}", d.log);
                }
                let id = d.id;
                match d.value {
                    Value::Histogram(r) => self.histogram = Some((id, r)),
                    Value::Colours(r) => self.colours = Some((id, r, None)),
                    Value::Screenshot(r) => self.screenshot = Some((id, r)),
                    Value::Tilt(r) => self.tilt = Some((id, r)),
                    Value::Assess(r) => self.assess = Some((id, r)),
                    Value::Brisque(r) => self.brisque = Some((id, r)),
                    Value::Shake(r) => self.shake = Some((id, r)),
                    Value::Phone(r) => self.phone = Some((id, r)),
                }
            }
            let plugins_shown = self.show_info
                && self
                    .info_fields_now()
                    .contains(&blik_core::InfoField::Plugins);
            if let (true, Some(id)) = (plugins_shown, cur_id) {
                let missing = |on: bool, have: Option<ItemId>| on && have != Some(id);
                let mut kinds = Vec::new();
                for (kind, on, have) in [
                    (
                        Kind::Tilt,
                        self.show_tilt,
                        self.tilt.as_ref().map(|(i, _)| *i),
                    ),
                    (
                        Kind::Shake,
                        self.show_shake,
                        self.shake.as_ref().map(|(i, _)| *i),
                    ),
                    (
                        Kind::Phone,
                        self.show_phone,
                        self.phone.as_ref().map(|(i, _)| *i),
                    ),
                    (
                        Kind::Histogram,
                        self.show_histogram,
                        self.histogram.as_ref().map(|(i, _)| *i),
                    ),
                    (
                        Kind::Screenshot,
                        self.show_screenshot,
                        self.screenshot.as_ref().map(|(i, _)| *i),
                    ),
                    (
                        Kind::Colours,
                        self.show_colours,
                        self.colours.as_ref().map(|(i, _, _)| *i),
                    ),
                    (
                        Kind::Assess,
                        self.show_assess,
                        self.assess.as_ref().map(|(i, _)| *i),
                    ),
                    (
                        Kind::Brisque,
                        self.show_brisque,
                        self.brisque.as_ref().map(|(i, _)| *i),
                    ),
                ] {
                    if missing(on, have) {
                        kinds.push(kind);
                    }
                }
                if !kinds.is_empty() {
                    let path = self
                        .playlist
                        .current()
                        .and_then(|it| it.source.path().map(Path::to_path_buf));
                    let jobs = self.plugin_jobs.get_or_insert_with(|| {
                        let ctx = ctx.clone();
                        blik_core::plugin_jobs::Jobs::new(move || ctx.request_repaint())
                    });
                    jobs.want(
                        id,
                        ready.as_ref().map(|r| &r.frames),
                        path.as_deref(),
                        &kinds,
                    );
                }
            }
        }

        // --- the XMP sidecar (T-096) and the EXIF facts (T-106): once per picture, when a shown
        // field needs them ---
        if self.show_info {
            self.info_wants(cur_id, &ctx);
        }

        // --- info overlay (toggle with `i`) ---
        let mut info: Option<info_panel::Drawn> = None;
        let mut info_words = String::new();
        if self.show_info {
            if let Some(src) = &cur_source {
                use blik_core::InfoField as F;
                use info_panel::Of;
                // Dims / zoom come from the CURRENT decoded image's ORIGINAL size (None while it is still
                // decoding), never from `tex_dims`, which still describes the previous image at that point.
                let cur_dims = ready.as_ref().map(|r| r.full_dims);
                let elapsed = self.elapsed_ms();
                // One stat for the whole overlay, only if a field needs it (Size / MTime).
                let fields = self.info_fields_now();
                let needs_meta = fields.iter().any(|f| matches!(f, F::Size | F::MTime));
                let meta = needs_meta
                    .then(|| src.path().and_then(|p| std::fs::metadata(p).ok()))
                    .flatten();
                let mut lines = info_panel::Lines::new();
                for field in &fields {
                    let line = match field {
                        F::Plugins => {
                            let said = self.plugin_lines(cur_id, &fields);
                            lines.extend(said.into_iter().map(|(n, l)| (Of::Plugin(n), l)));
                            None
                        }
                        f @ (F::Camera
                        | F::Lens
                        | F::Exposure
                        | F::Aperture
                        | F::Iso
                        | F::Focal
                        | F::Taken
                        | F::Rating
                        | F::Label) => self.file_info_line(*f, cur_id),
                        F::Name => Some(src.label()),
                        F::Index => Some(self.position_text()),
                        F::Path => Some(src.location()),
                        F::Dims => cur_dims.map(|(w, h)| format!("{w} x {h} px")),
                        F::Format => Some(format_line(src, cur_dims)),
                        F::Colour => frames
                            .as_ref()
                            .and_then(|f| f.colour.as_ref())
                            .map(blik_core::colour::Colour::line),
                        F::Size => meta.as_ref().map(|m| units::bytes(m.len())),
                        F::MTime => meta
                            .as_ref()
                            .and_then(|m| m.modified().ok())
                            .map(fmt_mtime_utc),
                        // The EFFECTIVE on-screen scale (100% = one image pixel per point), not the bare
                        // zoom multiplier - "Fit 100%" used to read as 1:1 while meaning "100% of fit".
                        F::Zoom => Some(match cur_dims {
                            Some((w, h)) => {
                                let (fw, fh) = if self.view.rotation_swaps_axes() {
                                    (h, w)
                                } else {
                                    (w, h)
                                };
                                let scale =
                                    base_scale(self.view.mode, fw, fh, rect.width(), rect.height())
                                        * self.view.zoom;
                                format!("{:.0} % ({})", scale * 100.0, self.view.mode.words())
                            }
                            None => self.view.mode.words().to_string(),
                        }),
                        F::Rotation => (self.view.rotation_quarters != 0).then(|| {
                            format!("turned {} degrees", self.view.rotation_quarters as u32 * 90)
                        }),
                        F::Frame => frames.as_ref().filter(|f| f.is_animated()).map(|f| {
                            let paused = if self.playing { "" } else { " paused" };
                            format!(
                                "frame {}/{}{paused}",
                                f.frame_at(elapsed) + 1,
                                f.frames.len()
                            )
                        }),
                    };
                    if let Some(l) = line {
                        lines.push((Of::Picture(*field), l));
                    }
                }
                let words = info_panel::said(&lines);
                if self.verbose && self.info_said.as_ref() != Some(&words) {
                    println!("blik: picture info: {words}");
                    self.info_said = Some(words);
                }
                let read = self.info_facts.as_ref().map(|(i, _)| *i) == cur_id;
                let reading = fields.contains(&F::Taken) && !read;
                let panel = info_panel::Panel::of(&lines, Some(src), reading);
                if !panel.is_empty() {
                    info_words = panel.said();
                    let new = || info_panel::Drawn::new(painter, rect, &self.palette);
                    info.get_or_insert_with(new).text(painter, &panel);
                }
                // under the words, on the same plate
                #[cfg(feature = "wasm")]
                if fields.contains(&F::Plugins) {
                    let mine = |id: &ItemId| Some(*id) == cur_id;
                    let new = || info_panel::Drawn::new(painter, rect, &self.palette);
                    let hist = self.histogram.as_ref().filter(|(id, _)| mine(id));
                    if let (true, Some((_, res))) = (self.show_histogram, hist) {
                        info.get_or_insert_with(new).histogram(painter, res);
                    }
                    let colours = self.colours.as_mut().filter(|(id, _, _)| mine(id));
                    if let (true, Some((_, res, told))) = (self.show_colours, colours) {
                        let new = || info_panel::Drawn::new(painter, rect, &self.palette);
                        let row = info.get_or_insert_with(new).swatches(painter, res);
                        if let (true, Some((first, step))) = (self.verbose, row) {
                            if *told != Some(first.min) {
                                *told = Some(first.min);
                                println!(
                                    "blik: swatches drawn at {:.0} {:.0}, boxes {:.0} x {:.0} every {:.0}",
                                    first.min.x,
                                    first.min.y,
                                    first.width(),
                                    first.height(),
                                    step
                                );
                            }
                        }
                    }
                }
            }
        }

        // --- the loupe (T-461): one picture's pixels around the pointer, off the strip and the menus ---
        let one = cells.is_none() && collage_rects.is_none() && self.spread_partner().is_none();
        if let (true, Some(_), Some(p), Some(f), Some(r)) =
            (one, self.loupe, resp.hover_pos(), &frames, &ready)
        {
            let kept = self.loupe_picture(cur_id, r.is_full.then_some(f));
            let at = f.frame_at(self.elapsed_ms());
            let seen = loupe::Seen {
                img: kept.as_ref().map(|k| &k.frames[at].image),
                dims: r.full_dims,
                space: (kept.as_ref())
                    .and_then(|k| k.colour.as_ref())
                    .map_or(Space::Srgb, blik_core::colour::Colour::space),
            };
            self.draw_loupe(painter, rect, p, &mut info, &seen);
        }
        let mut info_bottom = rect.min.y;
        if let Some(d) = info {
            let plate = d.finish(painter);
            info_bottom = plate.max.y;
            if self.verbose && self.show_info {
                let at = strip_parts::px(plate, ctx.pixels_per_point());
                let line = format!("blik: info panel at {at}: {info_words}");
                if self.info_drawn.as_ref() != Some(&line) {
                    println!("{line}");
                    self.info_drawn = Some(line);
                }
            }
        }

        // --- IPC text (T-063): `show-text`, then the `osd-overlay` panels, top-left under the info ---
        self.draw_ipc_text(painter, rect, info_bottom + 10.0);

        // T-483 (D-412): the picture's own strip, drawn last; the lines at the bottom stand above it
        let plain = cells.is_none()
            && collage_rects.is_none()
            && strip.is_none()
            && self.crop.is_none()
            && self.spread_partner().is_none()
            && !spread_wait;
        let pic_strip = self.picture_strip_layout(&ctx, rect, plain);
        // Bottom overlays sit above the compare view's strips (the hint covered the ACTIVE strip).
        let overlay = if cells.is_some() {
            rect.with_max_y(rect.max.y - compare::STRIP_H)
        } else if let Some(at) = &pic_strip {
            rect.with_max_y(at.strip.min.y)
        } else {
            rect
        };
        // --- cull status line (bottom-left): last op + undo hint, or a warning ---
        let overlay = self.draw_crop_line(painter, overlay);
        self.draw_status_line(painter, overlay);
        self.draw_list_end(painter, overlay);
        if fail_here {
            self.fail_buttons(&ctx, overlay);
        }

        // --- colour management (T-052): `--verbose` names what it did for each shown picture ---
        if let (Some(id), Some(c)) = (cur_id, frames.as_ref().and_then(|f| f.colour.as_ref())) {
            // said again when a wide window decoded the picture again (T-460)
            let said = (id, c.line());
            if self.verbose && self.colour_said.as_ref() != Some(&said) {
                println!("blik: {}", said.1);
                self.colour_said = Some(said);
            }
        }
        // --- a damaged file that still decoded (T-045): say so above the status line - the view
        // decoder fills a cut-off JPEG's missing part with grey and reports nothing (spike S12);
        // a colour profile shown as decoded (T-052, D-285) says so in the same place ---
        let note = frames.as_ref().and_then(|f| {
            f.damage
                .as_deref()
                .map(|why| format!("damaged JPEG: {why} - the missing part shows grey"))
                .or_else(|| f.colour.as_ref().and_then(blik_core::colour::Colour::note))
        });
        if let Some(msg) = note {
            // above the status line's plate, a step apart
            let lift = if self.status.is_some() {
                7.0 * style::STEP
            } else {
                0.0
            };
            style::plated(
                painter,
                overlay.left_bottom() + egui::vec2(style::MARGIN, -style::MARGIN - lift),
                egui::Align2::LEFT_BOTTOM,
                &msg,
                style::prop(style::BODY),
                style::NOTE,
                &self.palette,
            );
        }

        // --- marks: a dot top-right when the current image is marked, a count bottom-right ---
        if cur_marked {
            // on the active picture's pane while comparing (the window's corner is the reference's)
            painter.circle_filled(
                view_rect.right_top() + egui::vec2(-16.0, 16.0),
                6.0,
                color(self.palette.mark),
            );
        }
        if marked_count > 0 {
            style::plated(
                painter,
                overlay.right_bottom() - egui::vec2(style::MARGIN, style::MARGIN),
                egui::Align2::RIGHT_BOTTOM,
                format!("{} marked", units::count(marked_count, self.playlist.len())),
                style::prop(style::BODY),
                color(self.palette.mark),
                &self.palette,
            );
        }

        // --- cull-armed badge (top-center): the 1-9 keys are live and will move files ---
        if self.cull_armed {
            style::plated(
                painter,
                rect.center_top() + egui::vec2(0.0, 12.0),
                egui::Align2::CENTER_TOP,
                "CULL ARMED",
                style::prop(style::BODY),
                color(self.palette.armed),
                &self.palette,
            );
        }

        // --- slideshow badge (bottom-center; none for a controller's mpv-style slideshow) ---
        if self.slideshow && !self.slideshow_quiet {
            style::plated(
                painter,
                overlay.center_bottom() - egui::vec2(0.0, style::MARGIN),
                egui::Align2::CENTER_BOTTOM,
                "SLIDESHOW",
                style::prop(style::BODY),
                color(self.palette.ok),
                &self.palette,
            );
        }

        // --- the slideshow's progress bar (D-138): a thin line along the bottom edge ---
        if self.progress_shows(&ctx) {
            let above = pic_strip.as_ref().map_or(rect.max.y, |at| at.strip.min.y);
            self.draw_progress(painter, rect.with_max_y(above));
        }
        if let Some(at) = &pic_strip {
            self.picture_strip(ui, &ctx, rect, at);
        }

        // --- window title reflects the current image ---
        // (a string compare: a rename or a cull changes it with the same id; IPC can force it)
        let title = match (&self.forced_title, &cur_source) {
            (Some(t), _) => t.clone(),
            (None, Some(src)) => format!("blik - {} ({})", src.label(), self.position_text()),
            (None, None) => "blik - (empty)".to_string(),
        };
        // the window's title: a view tile's picture names no window (T-208)
        if self.title_text != title && self.host == Host::Window {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title_text = title;
        }
    }
}

/// One tile's pixels as an egui image (`None` when its rows are outside the frame).
pub(crate) fn tile_image(
    img: &blik_core::DecodedImage,
    r: blik_core::view::TileRows,
) -> Option<egui::ColorImage> {
    let row = img.width as usize * 4;
    let px = img.rgba.get(r.t0 as usize * row..r.t1 as usize * row)?;
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [img.width as usize, (r.t1 - r.t0) as usize],
        px,
    ))
}

/// A decoded frame as a GPU texture, downscaled first when it is over the GPU's `max_tex` limit (the
/// real dims stay with the caller for the fit), and converted from sRGB to `to` when its window needs that;
/// returns the handle and the texture's pixels.
pub(crate) fn texture_of(
    ctx: &egui::Context,
    name: &str,
    img: &blik_core::DecodedImage,
    max_tex: u32,
    nearest: bool,
    to: Space,
) -> (egui::TextureHandle, (u32, u32)) {
    let (downscaled, converted);
    let mut src = if img.width > max_tex || img.height > max_tex {
        downscaled = blik_core::downscale_to_fit(img, max_tex);
        &downscaled
    } else {
        img
    };
    if to != Space::Srgb {
        converted = to.picture_from_srgb(src);
        src = &converted;
    }
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [src.width as usize, src.height as usize],
        &src.rgba,
    );
    let options = if nearest {
        egui::TextureOptions::NEAREST
    } else {
        egui::TextureOptions::LINEAR
    };
    (
        ctx.load_texture(name, color, options),
        (src.width, src.height),
    )
}

pub(crate) fn draw_image_quad(
    painter: &egui::Painter,
    tex: egui::TextureId,
    center: egui::Pos2,
    half: egui::Vec2,
    angle: f32,
    uv_max: egui::Pos2,
) {
    draw_image_quad_tinted(
        painter,
        tex,
        center,
        half,
        angle,
        uv_max,
        egui::Color32::WHITE,
    );
}

/// [`draw_image_quad`] with every vertex tinted: `from_white_alpha(a)` draws it `a / 255` opaque (a fade).
pub(crate) fn draw_image_quad_tinted(
    painter: &egui::Painter,
    tex: egui::TextureId,
    center: egui::Pos2,
    half: egui::Vec2,
    angle: f32,
    uv_max: egui::Pos2,
    tint: egui::Color32,
) {
    let (sin, cos) = angle.sin_cos();
    let corner = |dx: f32, dy: f32| {
        egui::pos2(
            center.x + dx * cos - dy * sin,
            center.y + dx * sin + dy * cos,
        )
    };
    let vert = |pos: egui::Pos2, uv: egui::Pos2| egui::epaint::Vertex {
        pos,
        uv,
        color: tint,
    };
    let mut mesh = egui::Mesh::with_texture(tex);
    mesh.vertices
        .push(vert(corner(-half.x, -half.y), egui::pos2(0.0, 0.0)));
    mesh.vertices
        .push(vert(corner(half.x, -half.y), egui::pos2(uv_max.x, 0.0)));
    mesh.vertices.push(vert(corner(half.x, half.y), uv_max));
    mesh.vertices
        .push(vert(corner(-half.x, half.y), egui::pos2(0.0, uv_max.y)));
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_auto_is_smooth_up_to_200_percent_and_the_checker_tile_alternates() {
        assert!(!Filter::Auto.nearest_at(1.0));
        assert!(!Filter::Auto.nearest_at(2.0));
        assert!(Filter::Auto.nearest_at(2.01));
        assert!(Filter::Nearest.nearest_at(0.5));
        assert!(!Filter::Linear.nearest_at(8.0));
        let c = checker_image();
        assert_eq!(c.resolution(), [16, 16]);
        assert_ne!(c.pixels()[0], c.pixels()[8], "squares of 8 px");
        assert_eq!(
            c.pixels()[0],
            c.pixels()[8 * 16 + 8],
            "diagonal squares match"
        );
    }

    #[test]
    fn an_information_line_stays_by_its_length() {
        let ms = Duration::from_millis;
        assert_eq!(stays_for(""), ms(1500));
        assert_eq!(stays_for("theme: grey"), ms(1500), "two words: the least");
        assert_eq!(stays_for("one two three four five six"), ms(2000));
        // a path's parts are words, a lone dash is none
        assert_eq!(
            stays_for("moved a.jpg to /home/user/pictures/2026 - u undoes"),
            ms(2750)
        );
        assert_eq!(stays_for(&"word ".repeat(30)), ms(8000));
        let line = "one two three four five six";
        assert_eq!(fade_left(line, ms(0)), Some(ms(2000)));
        assert_eq!(fade_left(line, ms(1500)), Some(ms(500)));
        assert_eq!(fade_left(line, ms(2000)), None);
        assert_eq!(fade_left(line, ms(60_000)), None);
    }
}
