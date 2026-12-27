//! Long pictures (webtoon strips): shown in tiles, so that only what is on screen lies in the graphics card.

use super::picture_view::tile_image;
use crate::App;
use blik_core::{base_scale, Command, ScaleMode};
use eframe::egui;
use std::time::{Duration, Instant};

impl App {
    /// A list of the video's strip takes letters (T-496).
    pub(crate) fn strip_types(&self) -> bool {
        #[cfg(feature = "video")]
        return self.strip_list_typed();
        #[cfg(not(feature = "video"))]
        false
    }

    /// The frame that first puts image pixels on screen: print the `--verbose` first-paint line once. The
    /// wall-clock stamp (unix ms) lets an EXTERNAL screen probe subtract its own latency; `mono_ms` is
    /// the time since the top of `main` (window + GPU init + decode + upload). Printed at texture upload,
    /// i.e. one present (a frame) before the pixels are actually on the output.
    ///
    /// `stamps` = (decode_ms, scale_ms, upload_ms) of that first image (None from the grid's first thumb),
    /// so one line splits the open into toolkit init (`t_app_new`), decode, and upload (O-13).
    /// The strip view (T-085, D-177): when the current picture is a tall strip shown in the viewer, how far
    /// its centre may move up or down (`view::strip_pan_limit`); `None` for any other picture, while it is
    /// still decoding, in the collage or when comparing, or with `[view] strip_detect = false`.
    /// A comic's page at the scale "the width" is one too when it is taller than the window (T-602, D-500).
    pub(crate) fn strip_limit(&self) -> Option<f32> {
        if self.collage.is_some() || self.compare.is_some() {
            return None;
        }
        let item = self.playlist.current()?;
        let ready = self.prefetch.get(item.id)?;
        let (w, h) = ready.full_dims;
        let tall = self.strip_detect && blik_core::view::is_strip(w, h);
        let page = item.source.is_page()
            && self.view.mode == ScaleMode::Width
            && self.view.rotation_quarters == 0
            && self.spread_partner().is_none();
        if !tall && !page {
            return None;
        }
        let (aw, ah) = self.view_area;
        if aw <= 0.0 || ah <= 0.0 {
            return None;
        }
        let shown_h = h as f32 * base_scale(self.view.mode, w, h, aw, ah) * self.view.zoom;
        let limit = blik_core::view::strip_pan_limit(shown_h, ah);
        (tall || limit > 0.5).then_some(limit)
    }

    /// A scale chosen on a comic's page holds for the whole book (D-501); at the width the page starts at its top.
    pub(crate) fn page_scaled(&mut self) {
        let page = self.playlist.current().filter(|it| it.source.is_page());
        let Some(book) = page.and_then(|it| it.source.made_of()) else {
            return;
        };
        self.book_scale = Some((book.to_path_buf(), self.view.mode));
        if self.view.mode == ScaleMode::Width {
            self.strip_pending = true;
        } else if std::mem::take(&mut self.strip_shown) {
            self.view.pan = (0.0, 0.0);
        }
    }

    /// The scale the reader chose for the book whose page is shown now.
    pub(crate) fn page_scale(&self) -> Option<ScaleMode> {
        let page = self.playlist.current().filter(|it| it.source.is_page())?;
        let (book, mode) = self.book_scale.as_ref()?;
        (page.source.made_of() == Some(book.as_path())).then_some(*mode)
    }

    /// How much of a strip lies above the window's top edge, as a share of its height.
    pub(crate) fn strip_place(&self) -> Option<f32> {
        let limit = self.strip_limit()?;
        Some((limit - self.view.pan.1) / (2.0 * limit + self.view_area.1))
    }

    /// The strip with `down` of its height above the window's top edge, as near as its ends allow.
    pub(crate) fn strip_to(&mut self, down: f32) {
        if let Some(limit) = self.strip_limit() {
            self.view.strip_end(true, limit);
            let above = down * (2.0 * limit + self.view_area.1);
            self.view.strip_scroll(above, limit);
            self.note_strip("back", limit);
        }
    }

    /// `--verbose`: where a strip stands, 0 = its top (the headless strip test reads it).
    pub(crate) fn note_strip(&self, what: &str, limit: f32) {
        if self.verbose {
            println!(
                "blik: strip {what} at {:.0} of {:.0} zoom {:.2}",
                limit - self.view.pan.1,
                2.0 * limit,
                self.view.zoom
            );
        }
    }

    /// The tile rows for the current frame when it is a strip taller than the texture limit (T-115, D-178):
    /// one frame, not rotated, its width within the limit; `None` draws it as one texture. bench-knobs'
    /// `BLIK_BENCH_TILE_ROWS` tiles any strip at its row count (the seam check).
    pub(crate) fn strip_tile_rows(
        &self,
        img: &blik_core::DecodedImage,
        n_frames: usize,
    ) -> Option<Vec<blik_core::view::TileRows>> {
        if n_frames != 1
            || self.view.rotation_quarters != 0
            || img.width > self.max_tex
            || self.strip_limit().is_none()
        {
            return None;
        }
        let tile = match self.tile_rows_knob {
            Some(rows) => rows,
            None if img.height > self.max_tex => 4096,
            None => return None,
        };
        let tile = tile.min(self.max_tex.saturating_sub(2)).max(1);
        Some(blik_core::view::strip_tiles(img.height, tile, 1))
    }

    /// Draws a tiled strip into `img_rect` (its whole picture on screen): the tiles in view are uploaded
    /// at once, at most one neighbour a frame ahead, the rest freed (D-178). Each tile shows its own rows
    /// through the UV; the overlap rows only feed the filter at its edges.
    pub(crate) fn draw_strip_tiles(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        img_rect: egui::Rect,
        view_rect: egui::Rect,
    ) {
        let Some(st) = self.tiles.as_mut() else {
            return;
        };
        let Some(frame) = st.frames.frames.get(st.frame) else {
            return;
        };
        let img = &frame.image;
        let k = img_rect.height() / img.height.max(1) as f32; // screen points per decoded row
        let top = (view_rect.top() - img_rect.top()) / k;
        let bottom = (view_rect.bottom() - img_rect.top()) / k;
        let Some((lo, hi)) = blik_core::view::tiles_near(&st.rows, top, bottom) else {
            return;
        };
        let options = if st.nearest {
            egui::TextureOptions::NEAREST
        } else {
            egui::TextureOptions::LINEAR
        };
        // a neighbour's pixels are prepared on a worker (D-178: the copy, ~4 ms a tile, stays off the
        // window thread); one at a time, dropped when it is no longer near
        if st.pending.as_ref().is_some_and(|(j, _)| *j < lo || *j > hi) {
            st.pending = None;
        }
        let mut drawn = Vec::new();
        for (i, (r, slot)) in st.rows.iter().zip(st.tex.iter_mut()).enumerate() {
            if i < lo || i > hi {
                *slot = None;
                continue;
            }
            let visible = (r.y1 as f32) > top && (r.y0 as f32) < bottom;
            if slot.is_none() {
                let t_upload = Instant::now();
                let ready = match &st.pending {
                    Some((j, rx)) if *j == i => match rx.try_recv() {
                        Ok(color) => Some(color),
                        Err(std::sync::mpsc::TryRecvError::Empty) if !visible => None,
                        // in view now, or the worker is gone: make it here
                        _ => tile_image(img, *r, st.tone),
                    },
                    _ if visible => tile_image(img, *r, st.tone),
                    None => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let (frames, frame, rows, ctx) =
                            (std::sync::Arc::clone(&st.frames), st.frame, *r, ctx.clone());
                        let tone = st.tone;
                        std::thread::spawn(move || {
                            if let Some(color) = frames
                                .frames
                                .get(frame)
                                .and_then(|f| tile_image(&f.image, rows, tone))
                            {
                                // the receiver may be gone (the view moved on): nothing to do then
                                let sent = tx.send(color);
                                if sent.is_ok() {
                                    ctx.request_repaint();
                                }
                            }
                        });
                        st.pending = Some((i, rx));
                        None
                    }
                    Some(_) => None,
                };
                if let Some(color) = ready {
                    if st.pending.as_ref().is_some_and(|(j, _)| *j == i) {
                        st.pending = None;
                    }
                    *slot = Some(ctx.load_texture(format!("tile{i}"), color, options));
                    if self.verbose {
                        println!(
                            "blik: strip tile {i} upload_ms {:.1}",
                            t_upload.elapsed().as_secs_f32() * 1000.0
                        );
                    }
                }
            }
            let (Some(tex), true) = (slot.as_ref(), visible) else {
                continue;
            };
            let th = (r.t1 - r.t0) as f32;
            let uv = egui::Rect::from_min_max(
                egui::pos2(0.0, (r.y0 - r.t0) as f32 / th),
                egui::pos2(1.0, (r.y1 - r.t0) as f32 / th),
            );
            let rect = egui::Rect::from_min_max(
                egui::pos2(img_rect.left(), img_rect.top() + r.y0 as f32 * k),
                egui::pos2(img_rect.right(), img_rect.top() + r.y1 as f32 * k),
            );
            // the same two triangles as `draw_image_quad` (corner order and diagonal), so the GPU samples
            // a tile exactly as it samples the one-texture picture
            let mut mesh = egui::Mesh::with_texture(tex.id());
            let white = egui::Color32::WHITE;
            for (pos, uv) in [
                (rect.left_top(), uv.left_top()),
                (rect.right_top(), uv.right_top()),
                (rect.right_bottom(), uv.right_bottom()),
                (rect.left_bottom(), uv.left_bottom()),
            ] {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv,
                    color: white,
                });
            }
            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
            painter.add(egui::Shape::mesh(mesh));
            drawn.push((rect, tex.clone()));
        }
        // what a slideshow fade starts from
        self.last_draw = drawn;
        if self.verbose {
            let now = Instant::now();
            let pan = self.view.pan.1;
            if let Some((t, prev_pan, prev_moving)) = self.strip_prev {
                let moving = pan != prev_pan;
                if moving && prev_moving {
                    self.strip_intervals
                        .push(now.duration_since(t).as_secs_f32() * 1000.0);
                }
                self.strip_prev = Some((now, pan, moving));
            } else {
                self.strip_prev = Some((now, pan, false));
            }
        }
    }

    /// `--verbose`, leaving a tiled strip: its scroll frames and how many came late (over 1.5x the median
    /// interval, a missed refresh; T-115's done-when allows 1 %).
    pub(crate) fn note_strip_frames(&mut self) {
        let mut v = std::mem::take(&mut self.strip_intervals);
        self.strip_prev = None;
        if !self.verbose || v.is_empty() {
            return;
        }
        v.sort_by(f32::total_cmp);
        let median = v[v.len() / 2];
        let late = v.iter().filter(|&&i| i > 1.5 * median).count();
        println!(
            "blik: strip frames {} late {late} median_ms {median:.2} max_ms {:.2}",
            v.len(),
            v[v.len() - 1]
        );
    }

    /// Space / PageDown / PageUp / Home / End in a strip (D-177); `false` when the picture is not a strip
    /// (or a page step is already at that end), so the caller does the ordinary next / prev / first / last.
    pub(crate) fn strip_key(&mut self, cmd: Command) -> bool {
        let Some(limit) = self.strip_limit() else {
            return false;
        };
        let page = blik_core::view::strip_page(self.view_area.1);
        match cmd {
            Command::ScrollPageDown if !self.view.strip_at_end(false, limit) => {
                self.view.strip_scroll(page, limit)
            }
            Command::ScrollPageUp if !self.view.strip_at_end(true, limit) => {
                self.view.strip_scroll(-page, limit)
            }
            Command::ScrollTop => self.view.strip_end(true, limit),
            Command::ScrollBottom => self.view.strip_end(false, limit),
            _ => return false,
        }
        self.note_strip("key", limit);
        self.slide_timer.restart(Instant::now());
        true
    }

    /// How much of the list has been read, 0 ..= 1: up to the end of the shown picture, or of a page that goes on
    /// below the window's edge, up to that edge (T-603).
    pub(crate) fn read_share(&self) -> f32 {
        let (cursor, len) = (self.playlist.cursor(), self.playlist.len().max(1));
        let shown = 1 + usize::from(self.spread_partner().is_some());
        let below = self.strip_limit().map_or(0.0, |limit| {
            (limit + self.view.pan.1).max(0.0) / (2.0 * limit + self.view_area.1).max(1.0)
        });
        (((cursor + shown) as f32 - below) / len as f32).clamp(0.0, 1.0)
    }

    /// What is left of the time that runs now: of the page's, of a step's, or in even motion until the page's end
    /// is on screen.
    pub(crate) fn slide_left(&self, now: Instant) -> Duration {
        let gliding = self.strip_limit().filter(|_| self.strip_glide.is_some());
        match gliding {
            Some(limit) => {
                let step = blik_core::view::strip_slide_step(self.view_area.1).max(1.0);
                let secs =
                    (limit + self.view.pan.1).max(0.0) / step * self.slideshow_cfg.scroll_secs;
                blik_core::units::wait(secs.into())
            }
            None => self.slide_timer.left(now, self.slide_interval()),
        }
    }

    /// The slideshow reads (D-500): the page on screen goes on below the window's edge.
    pub(crate) fn reads_on(&self) -> bool {
        self.strip_limit()
            .is_some_and(|limit| !self.view.strip_at_end(false, limit))
    }

    /// The time that runs now: a step's while there is more of the page below, else the page's own.
    pub(crate) fn slide_interval(&self) -> Duration {
        let secs = if self.reads_on() {
            self.slideshow_cfg.scroll_secs
        } else {
            self.slideshow_secs
        };
        blik_core::units::wait(secs.max(0.1).into())
    }

    /// The slideshow on a page longer than the window (D-191, D-500), its step's time over: 75 % of the window
    /// down, at once, or with `slideshow_scroll = "smooth"` in even motion from here to the bottom, a frame's part
    /// of it now. False = not such a page, or at its bottom, so the slideshow moves on.
    pub(crate) fn strip_slide(&mut self, now: Instant) -> bool {
        let Some(limit) = self.strip_limit().filter(|_| self.reads_on()) else {
            return false;
        };
        let step = blik_core::view::strip_slide_step(self.view_area.1);
        if !self.slideshow_cfg.smooth {
            self.view.strip_scroll(step, limit);
            self.note_strip("slide", limit);
            self.slide_timer.restart(now);
            return true;
        }
        match self.strip_glide.replace(now) {
            None => self.note_strip("glide", limit),
            Some(last) => {
                // a window nobody drew for a while goes on from where it stood
                let s = now.duration_since(last).as_secs_f32().min(0.1);
                let part = s / self.slideshow_cfg.scroll_secs.max(0.1);
                self.view.strip_scroll(step * part, limit);
            }
        }
        if !self.reads_on() {
            self.strip_glide = None;
            self.note_strip("slide", limit);
            // the last screen has the page's own time
            self.slide_timer.restart(now);
        }
        true
    }
}

/// Draw a textured quad centered at `center` with half-extents `half`, rotated by `angle` radians. A mesh
/// (not `Painter::image`) so 90-degree view rotation is a transform on the once-uploaded texture (D-010),
/// never a re-decode.
/// A strip over the texture limit (T-115, D-178): the decoded frame stays shared with the prefetch cache,
/// cut into tile rows; only the tiles near the view hold a texture.
pub(crate) struct StripTiles {
    pub(crate) frames: std::sync::Arc<blik_core::Frames>,
    pub(crate) frame: usize,
    pub(crate) rows: Vec<blik_core::view::TileRows>,
    pub(crate) tex: Vec<Option<egui::TextureHandle>>,
    /// The brightness and contrast its tiles are made with (T-554).
    pub(crate) tone: blik_core::tone::Tone,
    pub(crate) nearest: bool,
    /// The neighbour tile whose pixels a worker is preparing.
    pub(crate) pending: Option<(usize, std::sync::mpsc::Receiver<egui::ColorImage>)>,
}

/// bench-knobs `BLIK_BENCH_TILE_ROWS` (D-176): whole rows, 16-8192; anything else (and every other build)
/// is none.
pub(crate) fn tile_rows_knob() -> Option<u32> {
    #[cfg(feature = "bench-knobs")]
    {
        let rows: u32 = std::env::var("BLIK_BENCH_TILE_ROWS")
            .ok()?
            .trim()
            .parse()
            .ok()?;
        (16..=8192).contains(&rows).then_some(rows)
    }
    #[cfg(not(feature = "bench-knobs"))]
    None
}
