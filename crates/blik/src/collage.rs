//! The collage's front-end (T-065, D-133, D-141, DESIGN 16): opening and closing it, its commands, the
//! page of cells, their textures, the cursor, and the slideshow's pages / rolling cells and fade. The
//! layouts live in blik-core's `collage`, the order and the timer in blik-core's `slideshow`.

use std::time::Instant;

use eframe::egui;

use blik_core::collage::{self, Dir, Layout};
use blik_core::compare::Pane;
use blik_core::{Command, ItemId, Mode};

use crate::compare::PaneKey;
use crate::{color, draw_image_quad_tinted, style, App};

/// The collage on screen: its cells (in placement order), the layout, whether the cursor's picture is
/// open full size, and the rectangles drawn last frame (the cursor's up / down and a click use them).
pub(crate) struct State {
    pub(crate) cells: Vec<ItemId>,
    layout: usize,
    pub(crate) zoomed: bool,
    rects: Vec<Pane>,
    /// Rolling slideshow: the cell that changes next, and the picture placed last.
    oldest: usize,
    newest: Option<ItemId>,
}

/// A cross-fade in progress (`[view] slideshow_transition = "fade"`): what was on screen, fading out.
pub(crate) struct Fade {
    from: Vec<(egui::Rect, egui::TextureHandle)>,
    start: Instant,
    ms: u32,
}

fn to_rect(p: Pane) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(p.x, p.y), egui::vec2(p.w, p.h))
}

/// A progress line along the bottom edge of `rect` (D-369): `style::PROGRESS_TRACK` across the width,
/// one pixel taller than the fill, under a fill of height `h` from the left over fraction `f` of it.
/// The picture slideshow's line and a video tile's timeline and volume (T-369) draw with it.
pub(crate) fn progress_line(
    painter: &egui::Painter,
    rect: egui::Rect,
    h: f32,
    f: f32,
    fill: egui::Color32,
) {
    let track = egui::Rect::from_min_max(egui::pos2(rect.min.x, rect.max.y - h - 1.0), rect.max);
    painter.rect_filled(track, 0.0, crate::style::PROGRESS_TRACK);
    let bar = egui::Rect::from_min_size(
        egui::pos2(rect.min.x, rect.max.y - h),
        egui::vec2(rect.width() * f.clamp(0.0, 1.0), h),
    );
    if bar.width() >= 0.5 {
        painter.rect_filled(bar, 0.0, fill);
    }
}

impl App {
    /// Whether the collage's page is on screen (open and not showing one picture full size).
    pub(crate) fn collage_on(&self) -> bool {
        self.collage.as_ref().is_some_and(|c| !c.zoomed)
    }

    /// What a command of the collage changes on screen (T-601).
    pub(crate) fn collage_seen(&self) -> String {
        self.collage.as_ref().map_or_else(String::new, |c| {
            format!("{:?}{}{}", c.cells, c.layout, c.zoomed)
        })
    }

    /// The playlist indexes the collage page draws, in placement order: the cells that got a
    /// rectangle last frame (a layout may fit fewer). Empty without a page on screen (T-158, D-211:
    /// the `blik-collage` property the controller shares engaged time over).
    #[cfg(feature = "ipc")]
    pub(crate) fn collage_indexes(&self) -> Vec<usize> {
        let Some(c) = self.collage.as_ref().filter(|c| !c.zoomed) else {
            return Vec::new();
        };
        c.cells
            .iter()
            .take(c.rects.len())
            .filter_map(|id| self.playlist.index_of(*id))
            .collect()
    }

    /// The cells the page drew last frame with their rectangles, in placement order; empty without a
    /// page on screen (T-209: the video cells' cores render at these, never before they exist).
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    pub(crate) fn collage_shown_cells(&self) -> Vec<(ItemId, egui::Rect)> {
        let Some(c) = self.collage.as_ref().filter(|c| !c.zoomed) else {
            return Vec::new();
        };
        c.cells
            .iter()
            .zip(&c.rects)
            .map(|(id, r)| (*id, to_rect(*r)))
            .collect()
    }

    /// The cells the slideshow's next step replaces: the oldest (rolling) or the whole page (T-209).
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    pub(crate) fn collage_replaced_ids(&self) -> Vec<ItemId> {
        let Some(c) = self.collage.as_ref().filter(|c| !c.zoomed) else {
            return Vec::new();
        };
        if self.collage_cfg.rolling {
            c.cells.get(c.oldest).copied().into_iter().collect()
        } else {
            c.cells.clone()
        }
    }

    /// "8 a page", on its bar.
    pub(crate) fn collage_count_words(&self) -> String {
        format!("{} a page", self.collage_cfg.count)
    }

    /// "page 1 of 3", the page of the cursor's picture, on its bar.
    pub(crate) fn collage_page_words(&self) -> String {
        let (len, count) = (self.playlist.len(), self.collage_cfg.count.max(1));
        let page = collage::page_of(self.playlist.cursor(), count, len);
        format!(
            "page {} of {}",
            page.start / count + 1,
            len.div_ceil(count).max(1)
        )
    }

    pub(crate) fn layout_kind(&self) -> Layout {
        let i = self.collage.as_ref().map_or(0, |c| c.layout);
        self.collage_cfg
            .layouts
            .get(i)
            .copied()
            .unwrap_or(Layout::Justified)
    }

    /// The ids of the contiguous page holding the cursor.
    fn page_ids(&self) -> Vec<ItemId> {
        let items = self.playlist.items();
        collage::page_of(self.playlist.cursor(), self.collage_cfg.count, items.len())
            .map(|i| items[i].id)
            .collect()
    }

    /// `w`: open over the folder (the marked pictures when there are marks), or close.
    fn collage_toggle(&mut self) {
        if self.collage.take().is_some() {
            return self.collage_end("collage closed".to_string());
        }
        if self.compare.is_some() {
            self.alert("collage: close compare first (d)".to_string());
            return;
        }
        if self.mode != Mode::Viewer {
            self.alert("collage: only in the picture view (Enter)".to_string());
            return;
        }
        if self.playlist.is_empty() {
            self.alert("the collage needs pictures".to_string());
            return;
        }
        // Marks: the collage starts on the first marked picture's page.
        if let Some(first) = self.playlist.action_targets().first().copied() {
            if self.playlist.marked_count() > 0 {
                if let Some(i) = self.playlist.index_of(first) {
                    self.go(i);
                }
            }
        }
        self.crop = None;
        let cells = self.page_ids();
        self.collage = Some(State {
            newest: cells.last().copied(),
            cells,
            layout: 0,
            zoomed: false,
            rects: Vec::new(),
            oldest: 0,
        });
        self.refocus();
        self.status = Some(
            "collage: w / Esc closes, arrows move, space pages, + / - count, v layout, Enter full size"
                .to_string(),
        );
        if self.verbose {
            println!("blik: collage on");
        }
    }

    fn collage_end(&mut self, why: String) {
        self.collage = None;
        self.cell_tex.clear();
        self.collage_printed.clear();
        self.status = Some(why);
        self.view.reset();
        self.refocus();
        if self.verbose {
            println!("blik: collage off");
        }
    }

    /// The collage's own commands (the `[keys.collage]` table). Without a collage they only say so.
    pub(crate) fn collage_command(&mut self, cmd: Command) {
        if cmd == Command::CollageToggle {
            return self.collage_toggle();
        }
        let Some(c) = self.collage.as_ref() else {
            self.alert(format!(
                "{}: the collage is closed (w opens it)",
                cmd.name()
            ));
            return;
        };
        let zoomed = c.zoomed;
        let cursor = self.playlist.cursor();
        let last = self.playlist.len().saturating_sub(1);
        let at = self
            .playlist
            .current_id()
            .and_then(|id| c.cells.iter().position(|x| *x == id));
        let cell_index = |app: &App, i: usize| {
            app.collage
                .as_ref()
                .and_then(|c| c.cells.get(i))
                .and_then(|id| app.playlist.index_of(*id))
        };
        match cmd {
            Command::CollageLeft | Command::CollageRight => {
                let right = cmd == Command::CollageRight;
                let target = match at {
                    Some(i) if !zoomed => {
                        let j = if right {
                            i.checked_add(1)
                        } else {
                            i.checked_sub(1)
                        };
                        j.and_then(|j| cell_index(self, j))
                    }
                    _ => None,
                };
                // At the page's edge (or full size): the list's neighbour, whose page then shows.
                let next = target.unwrap_or(if right {
                    (cursor + 1).min(last)
                } else {
                    cursor.saturating_sub(1)
                });
                self.go(next);
            }
            Command::CollageUp | Command::CollageDown if !zoomed => {
                let dir = if cmd == Command::CollageUp {
                    Dir::Up
                } else {
                    Dir::Down
                };
                if let Some(j) = at.and_then(|i| collage::neighbour(&c.rects, i, dir)) {
                    if let Some(next) = cell_index(self, j) {
                        self.go(next);
                    }
                }
            }
            Command::CollagePageNext | Command::CollagePagePrev => {
                let count = self.collage_cfg.count;
                let page = collage::page_of(cursor, count, self.playlist.len());
                let next = if cmd == Command::CollagePageNext {
                    (page.end < self.playlist.len()).then_some(page.end)
                } else {
                    page.start.checked_sub(count)
                };
                if let Some(n) = next {
                    self.go(n);
                    self.collage_set_page();
                }
            }
            Command::CollageMore | Command::CollageFewer if zoomed => {
                let f = if cmd == Command::CollageMore {
                    1.1
                } else {
                    1.0 / 1.1
                };
                self.view.zoom_by(f);
            }
            Command::CollageMore | Command::CollageFewer => {
                let more = cmd == Command::CollageMore;
                let n = self.collage_cfg.count;
                self.collage_cfg.count = if more {
                    (n + 1).min(24)
                } else {
                    n.saturating_sub(1).max(1)
                };
                self.collage_set_page();
                self.status = Some(format!("collage: {} a page", self.collage_cfg.count));
            }
            Command::CollageLayout => {
                let n = self.collage_cfg.layouts.len().max(1);
                if let Some(c) = self.collage.as_mut() {
                    c.layout = (c.layout + 1) % n;
                }
                self.status = Some(format!("collage: {}", self.layout_kind().name()));
            }
            Command::CollageLayoutTo(l) => {
                // a layout `[collage] layouts` leaves out joins the cycle for the session (T-332)
                let i = match self.collage_cfg.layouts.iter().position(|x| *x == l) {
                    Some(i) => i,
                    None => {
                        self.collage_cfg.layouts.push(l);
                        self.collage_cfg.layouts.len() - 1
                    }
                };
                if let Some(c) = self.collage.as_mut() {
                    c.layout = i;
                }
                self.status = Some(format!("collage: {}", l.name()));
                if self.verbose {
                    println!("blik: collage layout {}", l.name());
                }
            }
            Command::CollageSlideshowMode => {
                self.collage_cfg.rolling = !self.collage_cfg.rolling;
                self.status = Some(format!(
                    "collage slideshow: {}",
                    if self.collage_cfg.rolling {
                        "one picture at a time"
                    } else {
                        "pages"
                    }
                ));
            }
            Command::CollageOpen => {
                if let Some(c) = self.collage.as_mut() {
                    c.zoomed = !c.zoomed;
                }
                self.view.reset();
                self.refocus();
                if self.verbose {
                    println!(
                        "blik: collage {}",
                        if zoomed { "page" } else { "full size" }
                    );
                }
            }
            _ => {}
        }
        self.refocus();
    }

    /// `[collage] layouts` changed: an open collage takes the first of them.
    pub(crate) fn collage_layouts_to(&mut self, layouts: &[Layout]) {
        self.collage_cfg.layouts = layouts.to_vec();
        if let Some(c) = self.collage.as_mut() {
            c.layout = 0;
        }
    }

    /// The cells become the contiguous page holding the cursor (a manual page turn, a new count).
    pub(crate) fn collage_set_page(&mut self) {
        let page = self.page_ids();
        if let Some(c) = self.collage.as_mut() {
            c.newest = page.last().copied();
            c.oldest = 0;
            c.cells = page;
        }
        self.refocus();
    }

    /// Once a frame before drawing: cells whose picture left the list go; the cursor outside the cells
    /// (a click, a controller's `playlist-next`, a cull elsewhere) brings its page.
    pub(crate) fn collage_fix(&mut self) {
        let Some(c) = self.collage.as_mut() else {
            return;
        };
        if self.playlist.is_empty() {
            return self.collage_end("collage closed: no pictures left".to_string());
        }
        let pl = &self.playlist;
        c.cells.retain(|id| pl.index_of(*id).is_some());
        if c.oldest >= c.cells.len() {
            c.oldest = 0;
        }
        let cur = self.playlist.current_id();
        if cur.is_none_or(|id| !c.cells.contains(&id)) {
            self.collage_set_page();
        }
    }

    /// The read-ahead list while the page shows: the cursor first (the worker serves it first), the
    /// other cells, then the next page.
    pub(crate) fn collage_want(&self) -> Option<Vec<ItemId>> {
        let c = self.collage.as_ref().filter(|c| !c.zoomed)?;
        let cur = self.playlist.current_id()?;
        let mut ids = vec![cur];
        ids.extend(c.cells.iter().copied().filter(|id| *id != cur));
        let after = c
            .cells
            .iter()
            .filter_map(|id| self.playlist.index_of(*id))
            .max()
            .map_or(0, |i| i + 1);
        let items = self.playlist.items();
        ids.extend(
            items
                .iter()
                .skip(after)
                .take(self.collage_cfg.count)
                .map(|it| it.id),
        );
        Some(ids)
    }

    /// The cells' rectangles inside `rect` for the current layout (3:2 for a picture not decoded yet).
    pub(crate) fn collage_rects(&mut self, rect: egui::Rect) -> Vec<Pane> {
        let kind = self.layout_kind();
        let Some(c) = self.collage.as_ref() else {
            return Vec::new();
        };
        let aspects: Vec<f32> = c
            .cells
            .iter()
            .map(|id| {
                // T-209: a video cell at its video's shape (its core's, else its still frame's)
                #[cfg(feature = "video")]
                if let Some(a) = self.collage_video_aspect(*id) {
                    return a;
                }
                self.prefetch
                    .get(*id)
                    .map(|r| r.full_dims)
                    .filter(|(w, h)| *w > 0 && *h > 0)
                    .map_or(collage::UNKNOWN_ASPECT, |(w, h)| w as f32 / h as f32)
            })
            .collect();
        let area = Pane::new(rect.min.x, rect.min.y, rect.width(), rect.height());
        let rects = collage::layout(kind, area, &aspects, collage::GAP);
        if self.verbose {
            let cur = self.playlist.current_id();
            let at = c.cells.iter().position(|id| Some(*id) == cur).unwrap_or(0);
            let line = format!(
                "blik: collage {} {} cells cursor {at}: {}",
                kind.name(),
                rects.len(),
                rects
                    .iter()
                    .map(|r| format!(
                        "{},{},{},{}",
                        r.x.round(),
                        r.y.round(),
                        r.w.round(),
                        r.h.round()
                    ))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            if line != self.collage_printed {
                println!("{line}");
                self.collage_printed = line;
            }
        }
        if let Some(c) = self.collage.as_mut() {
            c.rects = rects.clone();
        }
        rects
    }

    /// A click on a cell moves the cursor there; a double click opens it full size.
    pub(crate) fn collage_click(&mut self, at: egui::Pos2, double: bool) {
        let Some(c) = self.collage.as_ref() else {
            return;
        };
        let hit = c
            .rects
            .iter()
            .position(|r| to_rect(*r).contains(at))
            .and_then(|i| c.cells.get(i))
            .and_then(|id| self.playlist.index_of(*id));
        if let Some(i) = hit {
            self.go(i);
            if double {
                self.collage_command(Command::CollageOpen);
            }
        }
    }

    /// Paint the page: each cell's picture (its own texture, kept while it shows), placeholders for
    /// the ones still decoding, the cursor's border. Remembers what it drew for a fade.
    pub(crate) fn draw_collage(
        &mut self,
        painter: &egui::Painter,
        rects: &[Pane],
        ctx: &egui::Context,
    ) {
        let Some(cells) = self.collage.as_ref().map(|c| c.cells.clone()) else {
            return;
        };
        self.cell_tex.retain(|id, _| cells.contains(id));
        let cur = self.playlist.current_id();
        let mut drawn = Vec::new();
        for (id, r) in cells.iter().zip(rects) {
            let r = to_rect(*r);
            // T-209 (D-262): a video cell shows its core's frame, else the grid's still frame
            #[cfg(feature = "video")]
            if let Some(shows) = self.collage_video_cell(*id, ctx) {
                use crate::collage_video::VideoCell;
                match shows {
                    VideoCell::Playing(tex) => {
                        // libmpv draws the framebuffer top row first and letterboxes inside it
                        let uv =
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                        painter.rect_filled(r, 0.0, egui::Color32::BLACK);
                        painter.image(tex, r, uv, egui::Color32::WHITE);
                    }
                    VideoCell::Still(tex) => {
                        draw_image_quad_tinted(
                            painter,
                            tex.id(),
                            r.center(),
                            r.size() / 2.0,
                            0.0,
                            egui::pos2(1.0, 1.0),
                            egui::Color32::WHITE,
                        );
                        drawn.push((r, tex));
                    }
                    VideoCell::Waiting => {
                        painter.rect_filled(r, 2.0, style::COLLAGE_WAITING);
                    }
                }
                if Some(*id) == cur {
                    painter.rect_stroke(
                        r,
                        0.0,
                        egui::Stroke::new(3.0, color(self.palette.accent)),
                        egui::StrokeKind::Outside,
                    );
                }
                continue;
            }
            match self.ready_srgb(*id) {
                Some(ready) => {
                    let srgb = blik_core::colour::Space::Srgb;
                    let key = Some(PaneKey::of(*id, 0, &ready, false, srgb));
                    if self.cell_tex.get(id).is_none_or(|(_, k)| *k != key) {
                        let tex = key.map(|k| {
                            k.texture(ctx, "cell", &ready, self.max_tex, Default::default())
                        });
                        self.cell_tex.extend(tex.map(|tex| (*id, (tex, key))));
                    }
                    if let Some((tex, _)) = self.cell_tex.get(id) {
                        draw_image_quad_tinted(
                            painter,
                            tex.id(),
                            r.center(),
                            r.size() / 2.0,
                            0.0,
                            egui::pos2(1.0, 1.0),
                            egui::Color32::WHITE,
                        );
                        drawn.push((r, tex.clone()));
                    }
                }
                None => {
                    painter.rect_filled(r, 2.0, style::COLLAGE_WAITING);
                    let msg = match self.prefetch.error(*id) {
                        Some(_) => "cannot decode",
                        None => "...",
                    };
                    painter.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        msg,
                        style::prop(style::BODY),
                        style::COLLAGE_LINE,
                    );
                }
            }
            if Some(*id) == cur {
                painter.rect_stroke(
                    r,
                    0.0,
                    egui::Stroke::new(3.0, color(self.palette.accent)),
                    egui::StrokeKind::Outside,
                );
            }
        }
        self.last_draw = drawn;
    }

    // ----- the slideshow (single picture and collage) -----

    /// Whether the progress bar shows now (D-138): a slideshow runs, nothing holds it on one GIF, and
    /// the window state matches `[view] slideshow_progress`.
    pub(crate) fn progress_shows(&self, ctx: &egui::Context) -> bool {
        // a view tile is windowed for its line whatever the tiles window is (T-341, D-334)
        let fullscreen = self.host == crate::Host::Window
            && ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
        self.slideshow
            && !self.loop_hold
            && self.video_shown().is_none()
            && self.slideshow_cfg.progress.shows(fullscreen)
    }

    /// The thin line along the bottom edge of `rect`, filled as far as the picture's time has run:
    /// uosc's look on a video (D-369, DESIGN 41), a black track at 90 % across the width, one pixel
    /// taller than the fill, under a white fill from the left (`slideshow_progress_color` recolours
    /// the fill only).
    pub(crate) fn draw_progress(&self, painter: &egui::Painter, rect: egui::Rect) {
        let f = match self.strip_limit().filter(|_| self.strip_glide.is_some()) {
            // in even motion: how far down the page
            Some(limit) => (limit - self.view.pan.1) / (2.0 * limit),
            None => self
                .slide_timer
                .fraction(Instant::now(), self.slide_interval()),
        };
        self.thin_line(painter, rect, f);
    }

    /// Over the time's line, while a comic's slideshow runs, the place in the book in amber (T-603, D-502).
    pub(crate) fn draw_book_line(&self, painter: &egui::Painter, rect: egui::Rect) {
        let h = self.slideshow_cfg.progress_px;
        let page = self
            .playlist
            .current()
            .is_some_and(|it| it.source.is_page());
        if page {
            // the time's track is a pixel taller than its fill, and a pixel stays free between the two
            let over = rect.with_max_y(rect.max.y - h - 2.0);
            progress_line(
                painter,
                over,
                h,
                self.read_share(),
                color(self.palette.alert),
            );
        }
    }

    /// The thin line in the configured height and colour, filled over fraction `f`.
    pub(crate) fn thin_line(&self, painter: &egui::Painter, rect: egui::Rect, f: f32) {
        let h = self.slideshow_cfg.progress_px;
        let c = self
            .slideshow_cfg
            .progress_color
            .unwrap_or(crate::style::PROGRESS_FILL);
        progress_line(painter, rect, h, f, color(c));
    }

    /// The old picture(s) fading out over the new ones, while a fade runs.
    pub(crate) fn draw_fade(&mut self, painter: &egui::Painter, ctx: &egui::Context) {
        let Some(f) = &self.fade else {
            return;
        };
        let t = f.start.elapsed().as_secs_f32() * 1000.0 / f.ms.max(1) as f32;
        if t >= 1.0 {
            self.fade = None;
            return;
        }
        let a = ((1.0 - t) * 255.0) as u8;
        for (r, tex) in &f.from {
            draw_image_quad_tinted(
                painter,
                tex.id(),
                r.center(),
                r.size() / 2.0,
                0.0,
                egui::pos2(1.0, 1.0),
                style::fade(a),
            );
        }
        ctx.request_repaint();
    }

    /// One slideshow step: the next picture (single), the next page or the next rolling cell
    /// (collage), in the slideshow's order. Fades what was on screen when the fade is on.
    pub(crate) fn slideshow_advance(&mut self) {
        let len = self.playlist.len();
        let wrap = self.slideshow_loop;
        if let Some(ms) = self.slideshow_cfg.fade_ms {
            self.fade = Some(Fade {
                from: self.last_draw.clone(),
                start: Instant::now(),
                ms,
            });
        }
        let in_collage = self.collage_on();
        let step = if !in_collage {
            self.slide_order
                .after(self.playlist.cursor(), len, wrap)
                .map(|n| vec![n])
        } else if self.collage_cfg.rolling {
            let newest = self
                .collage
                .as_ref()
                .and_then(|c| c.newest)
                .and_then(|id| self.playlist.index_of(id))
                .unwrap_or(self.playlist.cursor());
            self.slide_order.after(newest, len, wrap).map(|n| vec![n])
        } else {
            // The next page: `count` pictures after the page's last one, in the order.
            let mut from = self
                .collage
                .as_ref()
                .and_then(|c| c.cells.last())
                .and_then(|id| self.playlist.index_of(*id))
                .unwrap_or(self.playlist.cursor());
            let mut page = Vec::new();
            while page.len() < self.collage_cfg.count {
                match self.slide_order.after(from, len, wrap) {
                    Some(n) if !page.contains(&n) => {
                        page.push(n);
                        from = n;
                    }
                    _ => break,
                }
            }
            (!page.is_empty()).then_some(page)
        };
        let Some(step) = step else {
            self.fade = None;
            if self.slideshow_quiet {
                // mpv's image-display-duration: the last picture stays; look again in one interval.
                self.slide_timer.restart(Instant::now());
            } else {
                self.slideshow = false;
                self.status = Some("slideshow finished".to_string());
            }
            return;
        };
        let ids: Vec<ItemId> = step.iter().map(|i| self.playlist.items()[*i].id).collect();
        if in_collage {
            if let Some(c) = self.collage.as_mut() {
                if self.collage_cfg.rolling {
                    if c.cells.is_empty() {
                        c.cells.push(ids[0]);
                    } else {
                        let at = c.oldest % c.cells.len();
                        c.cells[at] = ids[0];
                        c.oldest = (at + 1) % c.cells.len();
                    }
                    c.newest = Some(ids[0]);
                } else {
                    c.cells = ids.clone();
                    c.oldest = 0;
                    c.newest = ids.last().copied();
                }
            }
        }
        // The cursor goes to the new picture (rolling) or the page's first (pages, DESIGN 16).
        self.go(step[0]);
        if self.mode == Mode::Grid {
            self.grid_scroll_to_cursor = true;
        }
        self.slide_timer.restart(Instant::now());
        if self.verbose && in_collage {
            println!("blik: collage slideshow step");
        }
    }
}
