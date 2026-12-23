//! From a decoded picture to the screen: its upload, its size and place, and what stands there while there is none.

use super::books::book_line;
use super::picture_view::{draw_image_quad, texture_of, Area};
use super::strip_view::StripTiles;
use crate::spreads::Partner;
use crate::{chrome, style, App};
use blik_core::colour::Space;
use blik_core::prefetch::Ready;
use blik_core::view::TileRows;
use blik_core::{base_scale, Frames, ItemId, Source};
use eframe::egui;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The list's current picture as this frame finds it: which one, and what of it is decoded. `source` is
/// None in an empty list, `ready` and `frames` until its decode is there.
pub(super) struct Now {
    pub(super) id: Option<ItemId>,
    pub(super) source: Option<Source>,
    pub(super) ready: Option<Ready>,
    pub(super) frames: Option<Arc<Frames>>,
    /// T-180 (D-241): a spread waits for its second page's size, drawn as a decode in progress.
    pub(super) spread_wait: bool,
    /// The colours the window shows this frame.
    pub(super) space: Space,
}

/// What a shown picture cost, in milliseconds.
struct Took {
    decode_ms: f32,
    scale_ms: f32,
    upload_ms: f32,
}

/// How large the picture is drawn, and where.
struct Place {
    /// Points per picture pixel.
    scale: f32,
    center: egui::Pos2,
    half: egui::Vec2,
    angle: f32,
    height: u32,
}

impl App {
    /// The current picture, and the start of its `shown` line's clock when it is a new one (T-399).
    pub(super) fn current_picture(&mut self, ctx: &egui::Context) -> Now {
        let id = self.playlist.current_id();
        let source = self.playlist.current().map(|it| it.source.clone());
        let spread_wait = self.spread_pending();
        let space = self.frame_space(ctx);
        let ready = id
            .and_then(|id| self.prefetch.get(id))
            .filter(|r| self.may_draw(r.space()))
            .filter(|_| !spread_wait);
        let frames = ready.as_ref().map(|r| Arc::clone(&r.frames));
        self.note_ask();
        if id.is_some() && self.ev_shown.map(|e| e.0) != id {
            self.ev_shown = id.map(|id| (id, self.frame_start, frames.is_some(), false));
        }
        Now {
            id,
            source,
            ready,
            frames,
            spread_wait,
            space,
        }
    }

    /// The current picture's frame goes up as a texture when it is another than the one there; the
    /// read-ahead follows its size, an animation asks for its next frame.
    pub(super) fn show_current(&mut self, ctx: &egui::Context, now: &Now) {
        let (Some(frames), Some(id), Some(src)) = (&now.frames, now.id, &now.source) else {
            return;
        };
        let elapsed = self.elapsed_ms();
        let fidx = frames.frame_at(elapsed);
        let new_image = self.tex_key.map(|(k, _, _)| k) != Some(id);
        self.upload_current(ctx, now, frames, id, src, fidx);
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

    /// Uploads when the picture or its frame changed, or when a full entry replaced the fit copy on screen.
    /// A full texture is KEPT when the entry shrinks back to its fit copy (nothing new to show).
    fn upload_current(
        &mut self,
        ctx: &egui::Context,
        now: &Now,
        frames: &Arc<Frames>,
        id: ItemId,
        src: &Source,
        fidx: usize,
    ) {
        let (ready, space) = (&now.ready, now.space);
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
        let upload = match self.tex_key {
            Some((k, f, tex_full)) => {
                k != id
                    || f != fidx
                    || (is_full && !tex_full)
                    || self.want_nearest != self.tex_nearest
                    || space != self.tex_space
                    || tile_rows.is_some() != self.tiles.is_some()
                    || lut_changed
                    || self.tone != self.tex_tone
                    || refit
            }
            None => true,
        };
        // D-317: while the collage's page covers the window nobody sees this picture: it goes up when the
        // collage closes or a cell goes full size, and a page turn is spared the upload's 3 ms (T-529)
        let upload = upload && !self.collage_on();
        if !upload {
            return;
        }
        let img = &frames.frames[fidx].image;
        if self.tiles.is_some() {
            self.note_strip_frames();
        }
        // `upload_ms` covers everything between the decoded frame and the texture handle: the
        // max_tex downscale below (a 1342x11035 PNG pays it), the ColorImage copy, and the upload.
        // A tiled strip uploads its tiles while it draws (T-115), so nothing is shrunk here.
        let t_upload = Instant::now();
        let tex_px = self.texture_now(ctx, frames, fidx, tile_rows, to_space);
        #[cfg(feature = "wasm")]
        {
            self.tex_lut = self.lut_on;
            self.tex_peaking = self.peaking_on;
        }
        self.tex_nearest = self.want_nearest;
        self.tex_tone = self.tone;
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
            self.note_new_picture(now, id, src, frames.is_animated());
        }
        let took = Took {
            decode_ms,
            scale_ms,
            upload_ms,
        };
        self.say_upload(id, src, &took, is_full, refit);
    }

    /// The frame as a texture, or as the tiles of a strip past the texture limit; the size of what the
    /// graphics card holds.
    fn texture_now(
        &mut self,
        ctx: &egui::Context,
        frames: &Arc<Frames>,
        fidx: usize,
        tile_rows: Option<Vec<TileRows>>,
        to_space: Space,
    ) -> (u32, u32) {
        let img = &frames.frames[fidx].image;
        if let Some(rows) = tile_rows {
            self.tex = None;
            self.tiles = Some(StripTiles {
                frames: Arc::clone(frames),
                frame: fidx,
                tex: vec![None; rows.len()],
                rows,
                nearest: self.want_nearest,
                tone: self.tone,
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
                ctx,
                "current",
                shown,
                self.max_tex,
                self.want_nearest,
                to_space,
                self.tone,
            );
            self.tex = Some(tex);
            self.tiles = None;
            tex_px
        }
    }

    /// What a picture sets once, when it first shows.
    fn note_new_picture(&mut self, now: &Now, id: ItemId, src: &Source, animated: bool) {
        self.note_shown(id, src, now.ready.as_ref().map(|r| r.full_dims));
        self.note_shown_picture(id, animated);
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

    /// `--verbose`: a line for each picture shown, for its full frame, for a bigger fit copy.
    fn say_upload(&mut self, id: ItemId, src: &Source, took: &Took, is_full: bool, refit: bool) {
        if !self.verbose {
            return;
        }
        let Took {
            decode_ms,
            scale_ms,
            upload_ms,
        } = took;
        let tex_px = self.tex_px;
        let tiles = self
            .tiles
            .as_ref()
            .map(|t| format!(" tiles {}", t.rows.len()))
            .unwrap_or_default();
        if self.verbose_id != Some(id) {
            println!(
                "blik: showing {} ({}/{}) {}x{} texture {}x{}{}{} decode_ms={decode_ms:.1} \
                 scale_ms={scale_ms:.1} upload_ms={upload_ms:.1}",
                src.location(),
                self.playlist.cursor() + 1,
                self.playlist.len(),
                self.tex_dims.0,
                self.tex_dims.1,
                tex_px.0,
                tex_px.1,
                tiles,
                if is_full { " full" } else { " fit" },
            );
            self.verbose_id = Some(id);
            if is_full {
                self.verbose_full_id = Some(id);
            }
        } else if is_full && self.verbose_full_id != Some(id) {
            // The full frame replaced the scaled first paint (T-081, DESIGN 19).
            println!(
                "blik: full {} texture {}x{}{} decode_ms={decode_ms:.1} upload_ms={upload_ms:.1}",
                src.location(),
                tex_px.0,
                tex_px.1,
                tiles,
            );
            self.verbose_full_id = Some(id);
        } else if refit {
            println!(
                "blik: refit {} texture {}x{} upload_ms={upload_ms:.1}",
                src.location(),
                tex_px.0,
                tex_px.1,
            );
        }
    }

    /// T-180: the second page of a pair, beside the current one.
    pub(super) fn second_page(&mut self, ctx: &egui::Context, now: &Now) -> Option<Partner> {
        let pair_of = self.spread_partner();
        let have_tex = now.frames.is_some();
        let partner = match (pair_of, now.id) {
            (Some(second), Some(first)) if have_tex => self.spread_upload(ctx, first, second),
            _ => None,
        };
        if pair_of.is_none() && have_tex && self.spreads_on_screen() {
            if let Some(id) = now.id {
                self.spread_note_alone(id);
            }
        }
        partner
    }

    /// The collage, the picture, why there is none yet, or that the list is empty. True when the shown
    /// picture cannot open and the window is its own (T-459).
    pub(super) fn paint_page(
        &mut self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        area: &Area,
        now: &Now,
        partner: Option<&Partner>,
    ) -> bool {
        if let Some(r) = &area.collage {
            self.draw_collage(painter, r, ctx);
        } else if now.frames.is_some() && (self.tex.is_some() || self.tiles.is_some()) {
            // the active picture stays inside its pane while comparing
            let clipped = painter.with_clip_rect(area.view);
            self.paint_picture(&clipped, ctx, area.view, now.id, partner);
            self.draw_crop(painter, area.rect);
        } else if let Some(src) = &now.source {
            return self.paint_missing(painter, ctx, area, now.id, src);
        } else {
            self.paint_empty(painter, area.rect);
        }
        false
    }

    fn paint_picture(
        &mut self,
        clipped: &egui::Painter,
        ctx: &egui::Context,
        view_rect: egui::Rect,
        cur_id: Option<ItemId>,
        partner: Option<&Partner>,
    ) {
        let tex = self.tex.clone();
        // T-180: a pair is one picture, the second page scaled to the first one's height
        let pair = partner.filter(|_| tex.is_some()).map(|p| {
            let (w2, h2) = p.dims;
            let w2s = (w2 as f32 * self.tex_dims.1 as f32 / h2.max(1) as f32).round() as u32;
            (p.tex.clone(), w2s.max(1))
        });
        let (w, h) = match &pair {
            Some((_, w2s)) => (self.tex_dims.0 + w2s, self.tex_dims.1),
            None => self.tex_dims,
        };
        let at = self.place(
            ctx,
            view_rect,
            (w, h),
            pair.is_none().then_some(cur_id).flatten(),
        );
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
                at.center.x.round() as i32,
                at.center.y.round() as i32,
                at.half.x.round() as i32,
                at.half.y.round() as i32,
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
        let want = self.filter.nearest_at(at.scale * ctx.pixels_per_point());
        if want != self.want_nearest {
            self.want_nearest = want;
            ctx.request_repaint();
        }
        if let Some(checker) = self.checker_tex.as_ref().filter(|_| self.checker) {
            // tiles of 16 points: the uv runs past 1.0 and the texture repeats
            let uv = egui::pos2(at.half.x / 8.0, at.half.y / 8.0);
            draw_image_quad(clipped, checker.id(), at.center, at.half, at.angle, uv);
        }
        if let Some(tex) = tex {
            match &pair {
                Some((second, w2s)) => {
                    self.draw_pair(clipped, tex.id(), second.id(), *w2s, &at);
                }
                None => draw_image_quad(
                    clipped,
                    tex.id(),
                    at.center,
                    at.half,
                    at.angle,
                    egui::pos2(1.0, 1.0),
                ),
            }
            // what a slideshow fade starts from
            self.last_draw = vec![(egui::Rect::from_center_size(at.center, at.half * 2.0), tex)];
        } else {
            // T-115: a strip over the texture limit, in tiles (it is never rotated, `strip_tile_rows`)
            self.draw_strip_tiles(
                ctx,
                clipped,
                egui::Rect::from_center_size(at.center, at.half * 2.0),
                view_rect,
            );
        }
        self.draw_cover_mark(clipped, ctx, view_rect, &at);
    }

    /// Where a picture of `(w, h)` pixels is drawn, and how large. `whole`: the picture whose full decode
    /// this may ask for (a pair of pages asks for none).
    fn place(
        &mut self,
        ctx: &egui::Context,
        view_rect: egui::Rect,
        (w, h): (u32, u32),
        whole: Option<ItemId>,
    ) -> Place {
        let ppp = ctx.pixels_per_point();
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
        // grew) is the re-fit's job, asked in `set_fit` (T-166).
        let tex_full = self.tex_key.map(|(_, _, f)| f).unwrap_or(true);
        if let Some(id) = whole.filter(|_| !tex_full) {
            let need = ((w as f32 * scale * ppp), (h as f32 * scale * ppp));
            let fit = self.limits.wanted(w, h);
            let have = (self.tex_px.0.max(fit.0), self.tex_px.1.max(fit.1));
            if need.0 > have.0 as f32 + 0.5 || need.1 > have.1 as f32 + 0.5 {
                self.prefetch.want_full(id);
            }
        }
        Place {
            scale,
            center: view_rect.center() + egui::vec2(self.view.pan.0, self.view.pan.1),
            half: egui::vec2(w as f32, h as f32) * (scale * 0.5),
            angle: self.view.rotation_quarters as f32 * std::f32::consts::FRAC_PI_2,
            height: h,
        }
    }

    /// Two pages side by side: `first` the current one, `second` `w2s` pixels wide at its height.
    fn draw_pair(
        &self,
        clipped: &egui::Painter,
        first: egui::TextureId,
        second: egui::TextureId,
        w2s: u32,
        at: &Place,
    ) {
        // each page's centre is its offset from the pair's, turned with the view
        let (w1, w2) = (self.tex_dims.0 as f32, w2s as f32);
        let along = |dx: f32| {
            let (sin, cos) = at.angle.sin_cos();
            egui::vec2(dx * cos, dx * sin)
        };
        let total = w1 + w2;
        // right to left (T-181, D-242) the first page sits on the right
        let pages = if self.rtl {
            [
                (second, w2, -total / 2.0 + w2 / 2.0),
                (first, w1, total / 2.0 - w1 / 2.0),
            ]
        } else {
            [
                (first, w1, -total / 2.0 + w1 / 2.0),
                (second, w2, total / 2.0 - w2 / 2.0),
            ]
        };
        for (id, pw, dx) in pages {
            draw_image_quad(
                clipped,
                id,
                at.center + along(dx * at.scale),
                egui::vec2(pw, at.height as f32) * (at.scale * 0.5),
                at.angle,
                egui::pos2(1.0, 1.0),
            );
        }
    }

    /// T-183 (D-238): a comic book's mark on its cover, once the cover is the texture shown.
    fn draw_cover_mark(
        &mut self,
        clipped: &egui::Painter,
        ctx: &egui::Context,
        view_rect: egui::Rect,
        at: &Place,
    ) {
        let book = self
            .playlist
            .current()
            .filter(|it| it.source.is_book())
            .map(|it| it.id)
            .filter(|id| self.tex_key.is_some_and(|(k, _, _)| k == *id))
            .filter(|_| self.compare.is_none() && self.collage.is_none() && !self.tiles_on());
        if let Some(id) = book {
            let icons = self.load_icons(ctx);
            let size = if self.view.rotation_swaps_axes() {
                egui::vec2(at.half.y, at.half.x) * 2.0
            } else {
                at.half * 2.0
            };
            let cover = egui::Rect::from_center_size(at.center, size).intersect(view_rect);
            chrome::draw_book_mark(
                clipped,
                cover,
                self.book_pages.get(&id).copied(),
                icons,
                &self.palette,
                style::BOOK_MARK,
            );
        }
    }

    /// Not decoded yet (or failed). The worker wakes the window when it lands; no continuous repaint: the
    /// late line's one wake is `Waits::wake`'s. True when it failed and the window is its own (T-459).
    fn paint_missing(
        &mut self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        area: &Area,
        cur_id: Option<ItemId>,
        src: &Source,
    ) -> bool {
        let mut fail_here = false;
        let err = cur_id.and_then(|id| self.prefetch.error(id));
        if self.verbose && self.verbose_id != cur_id {
            if let Some(e) = &err {
                eprintln!("blik: cannot decode {}: {e}", src.location());
                self.verbose_id = cur_id;
            }
        }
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
                fail_here = area.cells.is_none();
            }
            // T-313: a URL picture says "fetching" until the worker has its bytes
            None => {
                if cur_id.is_some_and(|id| self.waits.note(id)) {
                    let bytes_in = cur_id.is_some_and(|id| self.prefetch.fetched(id));
                    let line = src.waiting_line(bytes_in, &self.position_text());
                    let at = style::waiting(painter, area.view.center(), &line, &self.palette);
                    self.say_waiting(cur_id, &line, at, ctx.pixels_per_point());
                }
            }
        }
        fail_here
    }

    /// The list is empty: an image-less folder, everything culled, or a filter hid it (T-303).
    fn paint_empty(&mut self, painter: &egui::Painter, rect: egui::Rect) {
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
}
