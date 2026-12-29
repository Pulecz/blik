//! The picture and all that is painted over it (`content`), its zoom and place, and the lines at the window's edge.

use super::video_view::Host;
use crate::{color, compare, grid, stays_for, style, App};
#[cfg(feature = "video")]
use crate::{info_panel, video_tiles};
use blik_core::colour::Space;
use blik_core::compare::{Cell, Pane};
use blik_core::tone::Tone;
#[cfg(feature = "video")]
use blik_core::ItemId;
use blik_core::{base_scale, Command, Limits, Mode, ScaleMode, Source, ViewState};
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
    pub(super) fn nearest_at(self, screen_scale: f32) -> bool {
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

/// What a view tile showed when it was clicked (T-600): the file, and how far down a long picture was.
#[cfg(feature = "video")]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Clicked {
    item: ItemId,
    down: Option<f32>,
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

/// Where this frame paints: the whole region, the active picture's part of it, and the cells of the
/// collage or of the compare view when one of them is open.
pub(super) struct Area {
    pub(super) rect: egui::Rect,
    pub(super) view: egui::Rect,
    pub(super) collage: Option<Vec<Pane>>,
    pub(super) cells: Option<Vec<Cell>>,
}

impl Area {
    /// One picture in the whole region.
    pub(super) fn is_plain(&self) -> bool {
        self.collage.is_none() && self.cells.is_none()
    }
}

/// A compare cell's picture.
fn cell_rect(c: &Cell) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(c.picture.x, c.picture.y),
        egui::vec2(c.picture.w, c.picture.h),
    )
}

impl App {
    /// The content side of the window, in the area the tree panel leaves (all of it when the panel is
    /// hidden): the picture and what is painted over it, the steps in the order they are painted. The
    /// grid, the tiles and a video have a page of their own.
    pub(crate) fn content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.mode == Mode::Grid {
            grid::draw(self, ui, ctx);
            return;
        }
        // the grid's keyframe slideshows end with the grid (T-139)
        #[cfg(feature = "video")]
        self.grid_shows.clear(self.verbose);
        // the whole region is reserved, so drag = pan and scroll = zoom
        let rect = ui.max_rect();
        // Collage (T-065): its page instead of one picture.
        self.collage_fix();
        let collage = self.collage_on().then(|| self.collage_rects(rect));
        self.set_fit(ctx, rect, collage.as_deref());
        let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        #[cfg(feature = "video")]
        if self.video_tiles.is_some() {
            self.tiles_page(ui, ctx, rect, &resp);
            return;
        }
        // A video plays in the whole area; the mouse is mpv's (T-116, D-180).
        #[cfg(feature = "video")]
        if collage.is_none() && self.video_shown().is_some() {
            self.video_page(ui, ctx, rect);
            if self.video_fails() {
                let area = Area {
                    rect,
                    view: rect,
                    collage: None,
                    cells: None,
                };
                self.wheel(ui, ctx, &resp, &area, false);
                self.clicks(ctx, &resp, &area, false);
            }
            return;
        }
        // Compare view (D-136): the active picture draws in the first cell, the reference in the second.
        self.compare_fix();
        let cells = self.compare_cells(rect);
        let area = Area {
            rect,
            view: cells.as_ref().map_or(rect, |c| cell_rect(&c[0])),
            collage,
            cells,
        };
        self.press(ctx, &resp, &area);
        self.open_strip(area.view);
        let strip = self.strip_limit().is_some();
        self.wheel(ui, ctx, &resp, &area, strip);
        self.clicks(ctx, &resp, &area, strip);

        let now = self.current_picture(ctx);
        self.show_current(ctx, &now);
        self.crop_when_ready();
        let partner = self.second_page(ctx, &now);
        self.wide.drew(now.space);
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, color(self.palette.background));
        let failed = self.paint_page(painter, ctx, &area, &now, partner.as_ref());
        if let Some(cells) = area.cells.clone() {
            let act = now.frames.is_some().then_some(self.tex_dims);
            self.draw_compare(painter, cells, act, ctx);
        }
        self.draw_fade(painter, ctx);

        let top = self.paint_info(painter, ctx, &resp, &area, &now);
        self.draw_ipc_text(painter, rect, top + 10.0);
        // T-483 (D-412): the picture's own strip, drawn last; the lines at the bottom stand above it
        // tall pictures and double pages too (T-603)
        let plain = area.is_plain() && self.crop.is_none() && !now.spread_wait;
        let pic_strip = self.picture_strip_layout(ctx, rect, plain);
        // Bottom overlays sit above the compare view's strips (the hint covered the ACTIVE strip).
        let overlay = if area.cells.is_some() {
            rect.with_max_y(rect.max.y - compare::STRIP_H)
        } else if let Some(at) = &pic_strip {
            rect.with_max_y(at.strip.min.y)
        } else {
            rect
        };
        // the last thing done and its undo hint, or a warning (bottom left)
        let overlay = self.draw_crop_line(painter, overlay);
        self.draw_status_line(painter, overlay);
        self.draw_list_end(painter, overlay);
        if failed {
            self.fail_buttons(ctx, overlay);
        }
        self.colour_and_damage(painter, overlay, &now);
        self.badges(painter, &area, overlay, now.id);
        // the slideshow's progress bar (D-138): a thin line along the bottom edge
        if self.progress_shows(ctx) {
            let above = pic_strip.as_ref().map_or(rect.max.y, |at| at.strip.min.y);
            let line = rect.with_max_y(above);
            self.draw_progress(painter, line);
            if pic_strip.is_none() {
                self.draw_book_line(painter, line);
            }
        }
        if let Some(at) = &pic_strip {
            self.picture_strip(ui, ctx, rect, at);
        }
        self.set_title(ctx, now.source.as_ref());
    }

    /// The size pictures are decoded for: this region in physical pixels (O-8), in the collage its
    /// largest cell (DESIGN 16). Cheap every frame; the worker only reacts when the region grows.
    fn set_fit(&mut self, ctx: &egui::Context, rect: egui::Rect, collage: Option<&[Pane]>) {
        let ppp = ctx.pixels_per_point();
        let (fit_w, fit_h) = match collage {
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
            // (D-165): a zoom past it asks for the full decode (`place`). The collage always does.
            scaled_jpeg: collage.is_some() || self.jpeg_scaled_first_paint,
            // T-085: a tall strip is kept at the window's width, not as a fit sliver.
            strips: self.strip_detect && collage.is_none(),
            reach: self.reach(),
        };
        // T-166: a grown region re-fits now; before, nothing asked until a key or `place`'s full
        // request, whose full frame then stayed the entry (70 MB, radius 1, a LUT on 17.7 MP).
        if self.prefetch.set_limits(self.limits) {
            self.refocus();
        }
    }

    /// Video tiles (T-161, D-226): each tile's frame in its cell, the mouse to the tile under it.
    #[cfg(feature = "video")]
    fn tiles_page(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: egui::Rect,
        resp: &egui::Response,
    ) {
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
            let shown = bar.filter(|b| self.tiles_bar_shows(ctx, *b));
            let now = if shown.is_some() { area } else { rect };
            self.tiles_content(ui, ctx, now, area, resp);
            match shown {
                Some(b) => self.tiles_bar(ui, ctx, b),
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
            self.tiles_bar(ui, ctx, b);
        } else if let Some(t) = self.video_tiles.as_mut() {
            t.bar_rect = None;
        }
        self.tiles_content(ui, ctx, area, area, resp);
        self.draw_ipc_text(ui.painter(), area, area.min.y + 10.0);
        self.draw_status_line(ui.painter(), area);
    }

    /// A video alone in the window, and what stands over it.
    #[cfg(feature = "video")]
    fn video_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: egui::Rect) {
        self.video_content(ui, ctx, rect);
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
        let source = self.playlist.current().map(|it| it.source.clone());
        self.set_title(ctx, source.as_ref());
    }

    /// A press or a drag: a cell of the collage, the crop's frame, else the picture moves.
    fn press(&mut self, ctx: &egui::Context, resp: &egui::Response, area: &Area) {
        if area.collage.is_some() {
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
            self.crop_pointer(resp, area.rect, mods);
        } else if resp.dragged() {
            let d = resp.drag_delta();
            self.view.pan_by(d.x, d.y);
        }
    }

    /// A long picture (T-085, D-177) opens at its top, at the window's width, once it is decoded.
    fn open_strip(&mut self, view: egui::Rect) {
        let area = (view.width(), view.height());
        if area != self.view_area {
            // the row at the top edge stays there when the window or the tile changes its size
            let place = self.strip_place().filter(|_| self.strip_shown);
            self.view_area = area;
            if let Some(down) = place {
                self.strip_to(down);
            }
        }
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
                    if let Some(down) = self.strip_back.take() {
                        self.strip_to(down);
                    }
                    self.note_strip("open", limit);
                    // its top screen gets a whole slideshow interval (D-191)
                    self.slide_timer.restart(Instant::now());
                }
            }
        }
    }

    /// T-604: the shape (width by height) of what this view tile shows, for `mosaic`: its video's, its picture's as it
    /// is turned, both pages' of a double one; the grid and the pages of many are 16:9. None while it is read. A
    /// picture to read down is as tall as a page.
    #[cfg(feature = "video")]
    pub(crate) fn shape(&self) -> Option<f32> {
        if self.mode != Mode::Viewer || self.collage_on() || self.compare.is_some() {
            return Some(blik_core::collage::TILE_ASPECT);
        }
        if self.video_shown().is_some() {
            return self.video.as_ref()?.aspect();
        }
        let of = |id| {
            let (w, h) = self.prefetch.get(id)?.full_dims;
            (w > 0 && h > 0).then_some(w as f32 / h as f32)
        };
        let one = of(self.playlist.current_id()?)?;
        let both = one + self.spread_partner().and_then(of).unwrap_or(0.0);
        let shape = if self.view.rotation_quarters % 2 == 1 {
            1.0 / both
        } else {
            both
        };
        Some(shape.clamp(0.4, 4.0))
    }

    /// T-600 (D-498): what this view tile shows, when a click at `at` is on it: not on its strip, and not while
    /// something of its own takes the clicks.
    #[cfg(feature = "video")]
    pub(crate) fn clicked_at(&self, at: egui::Pos2) -> Option<Clicked> {
        let own = [
            self.pic_strip.rect,
            self.vid_strip.rect,
            self.vid_strip.column,
        ];
        let plain = self.mode == Mode::Viewer
            && !self.collage_on()
            && self.compare.is_none()
            && self.crop.is_none()
            && self.context_menu.is_none()
            && !self.prompt_open()
            && !own.iter().flatten().any(|r| r.contains(at));
        let item = self.playlist.current_id().filter(|_| plain)?;
        Some(Clicked {
            item,
            down: self.strip_place(),
        })
    }

    /// T-600: back to what was clicked, a long picture to where it was.
    #[cfg(feature = "video")]
    pub(crate) fn back_to(&mut self, clicked: Clicked) {
        if let Some(i) = self.playlist.index_of(clicked.item) {
            if i != self.playlist.cursor() {
                self.go(i);
                self.strip_back = clicked.down;
            }
        }
    }

    /// The wheel: a strip scrolls (with ctrl it zooms), a picture zooms.
    fn wheel(
        &mut self,
        ui: &egui::Ui,
        ctx: &egui::Context,
        resp: &egui::Response,
        area: &Area,
        strip: bool,
    ) {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if let Some(unit) = ui.input(|i| {
            i.events.iter().rev().find_map(|e| match e {
                egui::Event::MouseWheel { unit, .. } => Some(*unit),
                _ => None,
            })
        }) {
            self.wheel_touch = unit == egui::MouseWheelUnit::Point;
        }
        if strip {
            // Ctrl+wheel arrives as egui's zoom gesture: zoom the strip, 0.25x-4x of the width fit.
            let zoom = ui.input(|i| i.zoom_delta());
            if zoom != 1.0 && resp.hovered() {
                let anchor = resp.hover_pos().map_or((0.0, 0.0), |c| {
                    let a = c - area.view.center();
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
                    // a hand that scrolls gets a whole step's time to read (D-500)
                    self.slide_timer.restart(Instant::now());
                } else {
                    self.view.strip_scroll(0.0, limit);
                }
            }
        } else if scroll != 0.0 && resp.hovered() && area.collage.is_none() {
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
                    let pane = area
                        .cells
                        .as_ref()
                        .filter(|_| !area.view.contains(cursor))
                        .and_then(|c| {
                            c.iter().skip(1).find_map(|c| {
                                let r = cell_rect(c);
                                r.contains(cursor).then_some(r)
                            })
                        })
                        .unwrap_or(area.view);
                    let a = cursor - pane.center();
                    self.zoom_step(factor, (a.x, a.y));
                }
                None => self.zoom_step(factor, (0.0, 0.0)),
            }
        }
    }

    fn clicks(&mut self, ctx: &egui::Context, resp: &egui::Response, area: &Area, strip: bool) {
        // the second click of a double click on this tile (T-600)
        if self.click_taken {
            return;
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
        let menu_click = self.right_opens_menu(ctx, free)
            && resp.secondary_clicked()
            && self.crop.is_none()
            && area.collage.is_none();
        let clicked = clicked.filter(|_| !menu_up && !menu_click);
        if let Some(at) = resp.interact_pointer_pos().filter(|_| menu_click) {
            self.open_context_menu(at, ctx);
        }
        // T-452: with `[mouse] click_navigates = false` a double click zooms to 2.5x at the pointer, and
        // back to fit from any other zoom (with it on, two clicks are two pictures)
        if resp.double_clicked()
            && !menu_up
            && !self.mouse_click_navigates
            && area.is_plain()
            && !strip
            && self.crop.is_none()
        {
            if (self.view.zoom - 1.0).abs() < 0.001 {
                let at =
                    resp.interact_pointer_pos().unwrap_or(area.view.center()) - area.view.center();
                self.zoom_step(blik_core::view::ZOOM_DOUBLE_CLICK, (at.x, at.y));
            } else {
                self.execute(Command::Fit, ctx);
            }
        }
        if let (Some(b), None) = (clicked, &area.collage) {
            let profile = self.keymap.profile();
            if let Some(c) = blik_core::input::picture_click(profile, self.mouse_click_navigates, b)
            {
                if c == Command::Fit || self.crop.is_none() {
                    self.execute(c, ctx);
                }
            }
        }
    }

    /// The window's title names the picture or the video (a string compare: a rename or a cull changes it with the
    /// same id; a socket can force it). A view tile's picture names no window (T-208).
    fn set_title(&mut self, ctx: &egui::Context, source: Option<&Source>) {
        let title = match (&self.forced_title, source) {
            (Some(t), _) => t.clone(),
            (None, Some(src)) => format!("blik - {} ({})", src.label(), self.position_text()),
            (None, None) => "blik - (empty)".to_string(),
        };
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
    tone: Tone,
) -> Option<egui::ColorImage> {
    let row = img.width as usize * 4;
    let mut px = std::borrow::Cow::from(img.rgba.get(r.t0 as usize * row..r.t1 as usize * row)?);
    if !tone.is_plain() {
        tone.over(px.to_mut());
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [img.width as usize, (r.t1 - r.t0) as usize],
        &px,
    ))
}

/// A decoded frame as a GPU texture, downscaled first when it is over the GPU's `max_tex` limit (the
/// real dims stay with the caller for the fit), brightened by `tone`, and converted from sRGB to `to` when its
/// window needs that; returns the handle and the texture's pixels.
pub(crate) fn texture_of(
    ctx: &egui::Context,
    name: &str,
    img: &blik_core::DecodedImage,
    max_tex: u32,
    nearest: bool,
    to: Space,
    tone: Tone,
) -> (egui::TextureHandle, (u32, u32)) {
    let (downscaled, toned, converted);
    let mut src = if img.width > max_tex || img.height > max_tex {
        downscaled = blik_core::downscale_to_fit(img, max_tex);
        &downscaled
    } else {
        img
    };
    if !tone.is_plain() {
        toned = tone.picture(src);
        src = &toned;
    }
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
