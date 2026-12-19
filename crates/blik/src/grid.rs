//! The virtualized thumbnail grid overview (DESIGN.md section 5, "Grid"; v0.3 G2 render, G3 nav + cull).
//!
//! Fresh production code lifting the S1 grid spike patterns (spikes/grid, PASS: idle/occluded 0.0% @ 40k,
//! scroll 0.66ms/frame, RSS bounded to the visible window). Spike code is never promoted - the patterns are:
//! - VIRTUALIZE: paint only the rows inside the live viewport rect (`ScrollArea::show_viewport`), so a 150k
//!   grid costs the same as a screenful.
//! - BOUND THE REQUEST WINDOW BY ROWS, never raw egui geometry (the spike's headline bug - an occluded frame
//!   reported a huge height and ballooned the decode set). Hence the `MAX_VIS_ROWS` cap.
//! - LOAD/UNLOAD textures to the visible window: `grid_tex.retain(visible)` drops off-screen handles and RAII
//!   frees the GPU texture, so RSS stays flat at any folder size (the O-4 memory bound, GPU side).
//!
//! The thumbnails themselves decode off-thread in [`blik_core::Thumbnailer`] (the CPU-side byte-budget bound).
//! G3 adds the keyboard cursor (the grid cursor IS the playlist cursor), cursor + mark highlights, and cull
//! from the grid (the same `cull::` functions as the viewer). Row/page nav is resolved in `main.rs` against
//! the column count from [`geometry`]. v0.4.1 adds the mouse: click selects a cell, double-click opens it in
//! the viewer, right-click toggles its mark (the same commands the keys run - the mouse is never required).
//! T-307 (D-324) sizes the cells: `[grid] cell` at start, + / = / - and ctrl+wheel (a pinch too) for the
//! session, x1.25 a step; the cell under the pointer (the wheel) or the cursor's (a key) stays where it
//! was on screen; thumbnails come in a 256 and a 512 px tier by the cell times the screen's scale.

use std::collections::HashSet;

use eframe::egui;

use blik_core::{Command, ItemId, Source};

use crate::tree::DragPayload;
use crate::{color, style, App};

/// What a mouse click on a cell asks for; applied after the paint pass (the paint closure only reads `App`).
#[derive(Clone, Copy)]
enum GridClick {
    /// Left click: move the cursor to the cell.
    Select,
    /// Double click: select the cell and open it in the viewer (like Enter).
    Open,
    /// Right click: select the cell and toggle its mark (like `m`).
    Mark,
    /// Shift+click (T-329): select the cell and mark from the last marked one to it (alt+shift+m).
    Range,
}

/// One step of the cell's side (D-324).
const CELL_STEP: f32 = 1.25;
/// One ctrl+wheel notch is egui's zoom factor exp(40 / 200) (its line scroll speed times its scroll zoom
/// speed): a step per notch, half a notch's worth takes it; a pinch adds up the same way.
const NOTCH_LN: f32 = 0.2;
/// A wheel or pinch sum left this long is dropped, so a gesture's rest never starts the next one's step.
const ZOOM_IDLE_S: f64 = 0.5;
/// Reserve for the vertical scrollbar so the last column is not clipped.
const SCROLLBAR_W: f32 = 16.0;
/// Padding inside each cell around the thumbnail.
const INSET: f32 = 6.0;
/// Rows of thumbnails to decode below the visible window, for a smooth downward scroll.
const READAHEAD_ROWS: isize = 3;
/// Hard cap on the visible-row span used for bookkeeping. The S1 spike's headline bug: deriving the request
/// window from raw egui geometry let an occluded/maximized frame report a huge height and balloon the decode
/// set (inflight 0 -> ~196 at "rest", ~10fps). Bounding by a fixed ROW count makes that impossible.
const MAX_VIS_ROWS: isize = 40;

/// Where a grid frame puts its scroll offset after the cell changed: the cell `idx`, `frac` of a cell
/// down from its top, stays `view_y` points below the grid's top (as far as the list's ends allow).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    idx: usize,
    frac: f32,
    view_y: f32,
}

/// The anchor that keeps the point `frac` down `idx`'s cell where it is now, from the last frame's
/// geometry (`cols`, `cell`, `scroll_y`).
pub fn anchor_at(idx: usize, frac: f32, cols: usize, cell: f32, scroll_y: f32) -> Anchor {
    let row = (idx / cols.max(1)) as f32;
    Anchor {
        idx,
        frac,
        view_y: (row + frac) * cell - scroll_y,
    }
}

/// The scroll offset that puts `a` back in place with `cols` columns of `cell`, inside `0..=max_off`.
fn anchored_offset(a: Anchor, cols: usize, cell: f32, max_off: f32) -> f32 {
    let row = (a.idx / cols.max(1)) as f32;
    ((row + a.frac) * cell - a.view_y).clamp(0.0, max_off.max(0.0))
}

/// The cell's side for `k` steps from `start` (x1.25 each), inside `[grid] cell`'s range: k steps up
/// and k down come back to `start` exactly.
pub fn cell_for(start: f32, k: i32) -> f32 {
    let r = &blik_core::config::GRID_CELL_RANGE;
    (start * CELL_STEP.powi(k))
        .round()
        .clamp(*r.start() as f32, *r.end() as f32)
}

/// The grid's cell size for the session (T-307, D-324) and what its next frame says and does about it.
pub struct Zoom {
    /// `[grid] cell`, the size the steps count from.
    start: f32,
    k: i32,
    /// Set by a step, taken by the next grid frame (the first step's, while several wait).
    anchor: Option<Anchor>,
    /// The step's source for the `--verbose` line ("key", "wheel"), taken by the frame that draws it.
    by: Option<&'static str>,
    /// ctrl+wheel and pinch as a sum of log zoom factors, and when it last moved (egui's input time).
    acc: f32,
    acc_t: f64,
    /// The last `--verbose` lines' states: the cell and tier, and the settled cell, tier and cells on screen.
    said: Option<(u32, u32)>,
    settled: Option<(u32, u32, usize, usize)>,
}

impl Zoom {
    pub fn new(start: usize) -> Zoom {
        Zoom {
            start: start as f32,
            k: 0,
            anchor: None,
            by: None,
            acc: 0.0,
            acc_t: 0.0,
            said: None,
            settled: None,
        }
    }

    /// The cell's side in points now.
    pub fn cell(&self) -> f32 {
        cell_for(self.start, self.k)
    }

    /// One step larger or smaller, anchored at `anchor` (kept when an earlier step's anchor still
    /// waits for its frame); false at the range's end, where nothing changes.
    pub fn step(&mut self, larger: bool, anchor: Anchor, by: &'static str) -> bool {
        let k = self.k + if larger { 1 } else { -1 };
        if cell_for(self.start, k) == self.cell() {
            return false;
        }
        self.k = k;
        self.anchor.get_or_insert(anchor);
        self.by = Some(by);
        true
    }

    /// Add this frame's ctrl+wheel or pinch factor at egui time `t`: the steps it makes, + larger.
    fn wheel(&mut self, factor: f32, t: f64) -> i32 {
        if t - self.acc_t > ZOOM_IDLE_S {
            self.acc = 0.0;
        }
        self.acc_t = t;
        self.acc += factor.ln();
        let mut steps = 0;
        while self.acc >= NOTCH_LN / 2.0 {
            self.acc -= NOTCH_LN;
            steps += 1;
        }
        while self.acc <= -NOTCH_LN / 2.0 {
            self.acc += NOTCH_LN;
            steps -= 1;
        }
        steps
    }
}

/// Draw the grid overview for this frame: request the visible-plus-read-ahead thumbnails, sync GPU textures
/// to the visible window (load new, unload off-screen), paint the rows inside the live viewport with cursor +
/// mark highlights, keep the keyboard cursor scrolled into view, and draw the cull HUD.
pub fn draw(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    let t0 = std::time::Instant::now();
    let n = app.playlist.len();
    let full = ui.max_rect();
    let bg = ui.painter().clone();
    bg.rect_filled(full, 0.0, color(app.palette.grid_background));
    if n == 0 {
        let line = app.empty_list_line();
        app.say_empty_line(&line);
        bg.text(
            full.center(),
            egui::Align2::CENTER_CENTER,
            line,
            style::prop(style::LARGE),
            style::dim_text(&app.palette),
        );
        return;
    }

    // ctrl+wheel or a pinch over the grid sizes the cells around the cell under the pointer (D-324);
    // the plain wheel scrolls the rows below. The anchor comes from the last frame's geometry.
    let (factor, pointer, t) = ctx.input(|i| (i.zoom_delta(), i.pointer.hover_pos(), i.time));
    if let Some(p) = pointer.filter(|p| full.contains(*p) && factor != 1.0) {
        let steps = app.grid_zoom.wheel(factor, t);
        if steps != 0 {
            let (cols, cell) = (app.grid_cols.max(1), app.grid_zoom.cell());
            let y = p.y - full.min.y + app.grid_scroll_y;
            let col = (((p.x - full.min.x) / cell) as usize).min(cols - 1);
            let idx = ((y / cell) as usize * cols + col).min(n - 1);
            let frac = y / cell - (idx / cols) as f32;
            let anchor = anchor_at(idx, frac, cols, cell, app.grid_scroll_y);
            for _ in 0..steps.unsigned_abs() {
                app.grid_zoom.step(steps > 0, anchor, "wheel");
            }
        }
    }
    let cell = app.grid_zoom.cell();
    let tier = blik_core::thumbs::tier_for(cell * ctx.pixels_per_point());

    let avail_w = ui.available_width().clamp(0.0, 10_000.0);
    // Occlusion / zero-size guard: never compute a window from a degenerate frame.
    let Some((cols, vis_rows)) = geometry(avail_w, ui.available_height(), cell) else {
        return;
    };
    let rows = n.div_ceil(cols);
    let total_h = rows as f32 * cell;
    let vis_rows = vis_rows as isize;
    // the cell changed: its anchor cell back where it was on screen, from this frame on
    let anchor = app.grid_zoom.anchor.take();
    let set_offset = anchor.map(|a| {
        let off = anchored_offset(a, cols, cell, total_h - ui.available_height());
        app.grid_scroll_y = off;
        off
    });

    // Hand the geometry back so execute() can resolve the row/page nav commands against it. (`ui()` also
    // refreshes it BEFORE the key loop, so a row move on the very first grid frame already knows the columns.)
    app.grid_cols = cols;
    app.grid_vis_rows = vis_rows as usize;
    let cursor = app.playlist.cursor();
    let scroll_to_cursor = app.grid_scroll_to_cursor;

    // --- bookkeeping window from last frame's scroll offset (drives thumb requests + textures) ---
    let first_row = (app.grid_scroll_y / cell).floor() as isize;
    let last_row = first_row + vis_rows;
    let clampidx = |row: isize| -> usize { (row.max(0) as usize).saturating_mul(cols).min(n) };
    let tex_start = clampidx(first_row - 1);
    let tex_end = clampidx(last_row + 1);
    let req_end = clampidx(last_row + READAHEAD_ROWS);

    // Request the read-ahead window (one row above, READAHEAD_ROWS below). set_want is a no-op if unchanged.
    let want: Vec<(ItemId, Source)> = (tex_start..req_end)
        .filter_map(|idx| {
            app.playlist
                .items()
                .get(idx)
                .map(|it| (it.id, it.source.clone()))
        })
        .collect();
    app.thumbs.set_want(want, tier);

    // Load textures for the visible window, unload everything else (the RSS bound, S1-confirmed).
    sync_textures(app, ctx, tex_start..tex_end, tier);
    // A comic book in view: the icon font joins egui's at the first one (T-183; live from the next pass).
    // T-330: the stars need the sidecars, read once per list off the window thread
    if app.grid_stars && !app.list_filter.sidecars_asked() {
        app.start_sidecar_read(ctx);
    }
    let icons = (tex_start..tex_end).any(|i| {
        app.playlist.items().get(i).is_some_and(|it| {
            it.source.is_book()
                || (app.grid_stars
                    && it
                        .source
                        .path()
                        .is_some_and(|p| app.list_filter.stars(p).is_some()))
        })
    }) && app.load_icons(ctx);

    // --- paint only the rows inside the live viewport rect ---
    let mut click: Option<(GridClick, usize)> = None;
    // the cell under the pointer and the cells on screen, for the keyframe slideshows (T-139)
    let mut hovered: Option<usize> = None;
    let mut on_screen = 0..0;
    // cell 0's corner in the window (above it once scrolled), for the `--verbose` layout line (T-329)
    let mut first_cell = egui::Pos2::ZERO;
    // the star plates drawn this frame (T-330), for the `--verbose` line
    let mut plates: Vec<(usize, egui::Rect)> = Vec::new();
    // the time group bars drawn this frame (T-328)
    let mut breaks: Vec<usize> = Vec::new();
    #[cfg(feature = "video")]
    app.grid_shows.take(ctx);
    let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(off) = set_offset {
        area = area.vertical_scroll_offset(off);
    }
    let out = area.show_viewport(ui, |ui, viewport| {
        // CLICK | DRAG (not `click_and_drag()`, which adds FOCUSABLE): a cell selects on click and is
        // a drag source for the tree's folders; egui decides click vs drag after 6 pt / 0.8 s.
        let (area, resp) = ui.allocate_exact_size(
            egui::vec2(avail_w - SCROLLBAR_W, total_h),
            egui::Sense::CLICK | egui::Sense::DRAG,
        );
        let origin = area.min;
        first_cell = origin;
        let cell_at = |idx: usize| -> egui::Rect {
            let (row, col) = (idx / cols, idx % cols);
            egui::Rect::from_min_size(
                origin + egui::vec2(col as f32 * cell, row as f32 * cell),
                egui::vec2(cell, cell),
            )
        };
        // Mouse: the cell under the pointer (None in the gap right of the last column or past the end).
        let idx_at = |pos: egui::Pos2| -> Option<usize> {
            let rel = pos - origin;
            if rel.x < 0.0 || rel.y < 0.0 {
                return None;
            }
            let (col, row) = ((rel.x / cell) as usize, (rel.y / cell) as usize);
            (col < cols)
                .then(|| row * cols + col)
                .filter(|&idx| idx < n)
        };
        // The modifiers at the press (T-360, D-355): `clicked()` comes at the release, and a
        // shift let go with the button (or just before it) must still make the range.
        if let Some(mods) = ui.input(|i| primary_press_mods(&i.events)) {
            app.grid_press_mods = mods;
        }
        if let Some(pos) = resp.interact_pointer_pos() {
            let shift_now = ui.input(|i| i.modifiers.shift);
            let shift = app.grid_press_mods.shift || shift_now;
            if resp.clicked() && app.verbose {
                println!(
                    "blik: grid click shift at press {} at release {shift_now}",
                    app.grid_press_mods.shift
                );
            }
            // A double-click's second press also reports `clicked()`, so test the double first.
            let action = if resp.double_clicked() {
                Some(GridClick::Open)
            } else if resp.clicked() && shift {
                Some(GridClick::Range)
            } else if resp.clicked() {
                Some(GridClick::Select)
            } else if resp.secondary_clicked() {
                Some(GridClick::Mark)
            } else {
                None
            };
            if let (Some(action), Some(idx)) = (action, idx_at(pos)) {
                click = Some((action, idx));
            }
        }
        // A drag that started on a cell carries that cell's id - or the whole marked set when the
        // cell is marked (the "marked-if-any" rule, scoped to the cell you grabbed).
        if resp.drag_started() {
            let origin = ui.input(|i| i.pointer.press_origin());
            if let Some(idx) = origin.and_then(idx_at) {
                if let Some(it) = app.playlist.items().get(idx) {
                    let ids: Vec<ItemId> = if app.playlist.is_marked(it.id) {
                        app.playlist
                            .items()
                            .iter()
                            .filter(|i| app.playlist.is_marked(i.id))
                            .map(|i| i.id)
                            .collect()
                    } else {
                        vec![it.id]
                    };
                    resp.dnd_set_drag_payload(DragPayload { ids });
                }
            }
        }
        // Bring the keyboard cursor into view (only after a keyboard move, never a wheel scroll).
        if scroll_to_cursor {
            ui.scroll_to_rect(cell_at(cursor), None);
        }
        hovered = resp.hover_pos().and_then(idx_at);
        let painter = ui.painter();
        let fr = (viewport.min.y / cell).floor().max(0.0) as usize;
        let lr = ((viewport.max.y / cell).ceil() as usize).min(rows);
        on_screen = (fr * cols).min(n)..(lr * cols).min(n);
        for row in fr..lr {
            for c in 0..cols {
                let idx = row * cols + c;
                if idx >= n {
                    break;
                }
                if let Some(plate) = draw_cell(painter, cell_at(idx), idx, cursor, icons, app) {
                    plates.push((idx, plate));
                }
                // T-328 (D-341 R5): a bar in the left margin of each time group's first cell
                if idx > 0 && app.group_starts.binary_search(&idx).is_ok() {
                    let r = cell_at(idx);
                    let bar = egui::Rect::from_min_max(
                        egui::pos2(r.min.x, r.min.y + INSET),
                        egui::pos2(r.min.x + INSET * 0.5, r.max.y - INSET),
                    );
                    painter.rect_filled(bar, 1.0, color(app.palette.text));
                    breaks.push(idx);
                }
            }
        }
    });
    app.grid_scroll_y = out.state.clamped_offset().y;
    app.grid_scroll_to_cursor = false;
    if app.verbose {
        say_zoom(app, cell, tier, anchor, cols, t0);
        say_settled(app, cell, tier, on_screen.clone(), (first_cell, cols));
        say_stars(app, &plates, icons);
        if breaks != app.grid_breaks_said {
            let each: Vec<String> = breaks.iter().map(|i| (i + 1).to_string()).collect();
            println!(
                "blik: grid group bars on {} cells: {}",
                breaks.len(),
                each.join(" ")
            );
            app.grid_breaks_said = breaks;
        }
    }

    // Apply the click after the paint pass (the closure only reads `app`). The state changed after this
    // frame was painted, so ask for one more frame to show it - one repaint per click, never a spin.
    if let Some((action, idx)) = click {
        app.go(idx);
        match action {
            GridClick::Select => {}
            GridClick::Open => app.toggle_grid(),
            GridClick::Mark => app.execute(Command::MarkToggle, ctx),
            GridClick::Range => app.execute(Command::MarkRange, ctx),
        }
        ctx.request_repaint();
    }

    // The video cells that flip through their keyframes (T-139, D-224): after the click, so a
    // clicked video starts now; none once a double click left the grid.
    #[cfg(feature = "video")]
    {
        let items = app.playlist.items();
        let video_at = |idx: usize| -> Option<std::path::PathBuf> {
            let p = items.get(idx)?.source.path()?;
            // an EDL plays as one video but gets no slideshow (its parts are other files)
            (blik_core::scan::is_video(p) && !blik_core::edl::is_edl(p)).then(|| p.to_path_buf())
        };
        let cells = if app.videos_on && app.mode == crate::Mode::Grid {
            slideshow_cells(
                app.grid_slideshow,
                app.playlist.cursor(),
                hovered,
                on_screen,
                |i| video_at(i).is_some(),
            )
        } else {
            Vec::new()
        };
        let want: Vec<(ItemId, std::path::PathBuf)> = cells
            .into_iter()
            .filter_map(|i| Some((items.get(i)?.id, video_at(i)?)))
            .collect();
        app.grid_shows.sync(&want, tier, ctx, app.verbose);
    }
    #[cfg(not(feature = "video"))]
    let _ = (hovered, on_screen);

    // --- HUD (on top): cursor position or cull status bottom-left, marked count bottom-right ---
    let painter = ui.painter();
    let status = app
        .status
        .clone()
        .unwrap_or_else(|| format!("{} / {}", cursor + 1, n));
    shadow_text(
        painter,
        full.left_bottom() + egui::vec2(10.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        &status,
        style::text(&app.palette),
    );
    let marked = app.playlist.marked_count();
    if marked > 0 {
        shadow_text(
            painter,
            full.right_bottom() + egui::vec2(-10.0, -10.0),
            egui::Align2::RIGHT_BOTTOM,
            &format!("{marked} marked"),
            color(app.palette.mark),
        );
    }
    if app.cull_armed {
        shadow_text(
            painter,
            full.center_top() + egui::vec2(0.0, 12.0),
            egui::Align2::CENTER_TOP,
            "CULL ARMED",
            color(app.palette.armed),
        );
    }
    if app.slideshow {
        shadow_text(
            painter,
            full.center_bottom() + egui::vec2(0.0, -10.0),
            egui::Align2::CENTER_BOTTOM,
            "SLIDESHOW",
            color(app.palette.ok),
        );
    }
    // T-106 (D-282): the selected picture's panel at the grid's top left
    if app.show_info {
        let lines = app.grid_info_lines(ctx);
        if app.verbose && app.info_said.as_ref() != Some(&lines) {
            println!("blik: grid info: {}", lines.join(" | "));
            app.info_said = Some(lines.clone());
        }
        if !lines.is_empty() {
            crate::draw_info_panel(painter, full, &lines, &app.palette);
        }
    }
}

/// Grid geometry for a viewport of `avail_w` x `avail_h` points with cells of `cell`: (columns, visible
/// rows). `None` when the frame is degenerate (occluded / smaller than one cell), so no request window is
/// ever computed from it. Rows are capped at `MAX_VIS_ROWS` (the S1 spike's lesson: never trust raw egui
/// geometry for a window).
pub fn geometry(avail_w: f32, avail_h: f32, cell: f32) -> Option<(usize, usize)> {
    let avail_w = avail_w.clamp(0.0, 10_000.0);
    let avail_h = avail_h.clamp(0.0, 10_000.0);
    if avail_w < cell || avail_h < cell {
        return None;
    }
    let cols = (((avail_w - SCROLLBAR_W) / cell).floor() as usize).max(1);
    let vis_rows = ((avail_h / cell).ceil() as isize).clamp(1, MAX_VIS_ROWS) as usize;
    Some((cols, vis_rows))
}

/// `--verbose`: the cell and tier on the first grid frame and after each change, with the step's source,
/// where its anchor cell sits on screen before and after (the same unless a list end held it), and the
/// frame's own time (the grid's part of it).
fn say_zoom(
    app: &mut App,
    cell: f32,
    tier: u32,
    anchor: Option<Anchor>,
    cols: usize,
    t0: std::time::Instant,
) {
    let now = (cell as u32, tier);
    if app.grid_zoom.said == Some(now) {
        return;
    }
    app.grid_zoom.said = Some(now);
    let by = app.grid_zoom.by.take().unwrap_or("start");
    let at = anchor.map_or(String::new(), |a| {
        let row = (a.idx / cols.max(1)) as f32;
        let after = (row + a.frac) * cell - app.grid_scroll_y;
        format!(", anchor cell {} at y={:.0} -> {after:.0}", a.idx, a.view_y)
    });
    println!(
        "blik: grid cell {} px, tier {tier}, by {by}{at}, drawn in {:.1} ms",
        now.0,
        t0.elapsed().as_secs_f64() * 1000.0
    );
}

/// `--verbose`: once every cell on screen shows its thumbnail at the tier (or failed) and the pool has
/// nothing left to decode for its window, the cell, the tier, the cells on screen and the pool's decodes
/// so far; again when any of the first three moves. A zoom inside a tier adds no decode.
fn say_settled(
    app: &mut App,
    cell: f32,
    tier: u32,
    on_screen: std::ops::Range<usize>,
    (first_cell, cols): (egui::Pos2, usize),
) {
    let now = (cell as u32, tier, on_screen.start, on_screen.end);
    if app.grid_zoom.settled == Some(now) || !app.thumbs.idle() {
        return;
    }
    let shown = on_screen.clone().all(|i| {
        app.playlist.items().get(i).is_none_or(|it| {
            app.grid_tex.get(&it.id).is_some_and(|(t, _)| *t == tier)
                || app.thumbs.error(it.id).is_some()
        })
    });
    if !shown {
        return;
    }
    app.grid_zoom.settled = Some(now);
    println!(
        "blik: grid settled, cell {} px, tier {tier}, {} cells on screen, thumbnails decoded {}",
        now.0,
        on_screen.len(),
        app.thumbs.decoded_count()
    );
    // where a suite's pointer finds a cell (T-329): cell i's corner is first + (i % cols, i / cols)
    // times the cell
    println!(
        "blik: grid layout first cell at {:.0},{:.0}, {cols} columns",
        first_cell.x, first_cell.y
    );
}

/// `--verbose`: the cells that show a star plate, where, and whether it is the glyph or the word (the
/// icon font not live yet), said again when they change, so a suite finds a plate on screen (T-330).
fn say_stars(app: &mut App, plates: &[(usize, egui::Rect)], icons: bool) {
    let now: Vec<(usize, [i32; 4])> = plates
        .iter()
        .map(|(i, r)| {
            let n = |v: f32| v.round() as i32;
            (*i, [n(r.min.x), n(r.min.y), n(r.width()), n(r.height())])
        })
        .collect();
    if now == app.grid_stars_said {
        return;
    }
    let each: Vec<String> = now
        .iter()
        .map(|(i, [x, y, w, h])| format!("{i} at {x},{y},{w},{h}"))
        .collect();
    let mark = if icons { "star glyph" } else { "word" };
    println!(
        "blik: grid stars on {} cells ({mark}): {}",
        now.len(),
        each.join("; ")
    );
    app.grid_stars_said = now;
}

/// The grid cells whose video flips through its keyframes (T-139, D-224): the cursor's cell
/// (`selected`, `both`) and the pointer's (`hover`, `both`), each only when it is on screen and a
/// video; at most two, never the same cell twice.
#[cfg(feature = "video")]
fn slideshow_cells(
    mode: blik_core::config::GridSlideshow,
    cursor: usize,
    hovered: Option<usize>,
    on_screen: std::ops::Range<usize>,
    is_video: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let mut out = Vec::new();
    let picks = [
        mode.selected().then_some(cursor),
        hovered.filter(|_| mode.hover()),
    ];
    for i in picks.into_iter().flatten() {
        if on_screen.contains(&i) && is_video(i) && !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// Upload a texture for each visible thumbnail that is ready and not yet uploaded at `tier`; drop every
/// texture outside the visible window (RAII drop frees the GPU texture). Keyed by stable `ItemId` so a cull
/// never mis-keys. A cell keeps its other-tier texture until its own tier's thumbnail is in, so a tier change
/// never flashes the grey placeholder over a cell that had a picture.
fn sync_textures(app: &mut App, ctx: &egui::Context, vis: std::ops::Range<usize>, tier: u32) {
    // each visible item, with its path when it is a comic book (its page count is read once its cover is in)
    let vis_items: Vec<(ItemId, Option<std::path::PathBuf>)> = vis
        .filter_map(|idx| {
            app.playlist.items().get(idx).map(|it| {
                let book = it.source.is_book().then(|| it.source.path()).flatten();
                (it.id, book.map(std::path::Path::to_path_buf))
            })
        })
        .collect();
    let visset: HashSet<ItemId> = vis_items.iter().map(|(id, _)| *id).collect();
    app.grid_tex.retain(|id, _| visset.contains(id));
    for (id, book) in vis_items {
        if app.grid_tex.get(&id).is_some_and(|(t, _)| *t == tier) {
            continue;
        }
        if let Some(thumb) = app.thumbs.get(id, tier) {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [thumb.width as usize, thumb.height as usize],
                &thumb.rgba,
            );
            let tex = ctx.load_texture(format!("thumb{id}"), color, egui::TextureOptions::LINEAR);
            app.grid_tex.insert(id, (tier, tex));
            // A `--grid` start: the first thumbnail on screen is the first paint.
            app.note_first_paint(None);
            // T-183: a book's thumbnail is its cover, read with its page count; kept per item, so no
            // frame stats the file
            if let Some(n) = book.and_then(|b| blik_core::archive::page_count(&b)) {
                app.book_pages.insert(id, n);
            }
        }
    }
}

/// Paint one grid cell: the aspect-fit thumbnail (or a gray placeholder), a video's play mark or a book's
/// plate, then a mark ring if marked and a cursor ring if it is the cursor cell. `icons`: the icon font is
/// live this pass.
fn draw_cell(
    painter: &egui::Painter,
    cell: egui::Rect,
    idx: usize,
    cursor: usize,
    icons: bool,
    app: &App,
) -> Option<egui::Rect> {
    let inner = cell.shrink(INSET);
    let it = app.playlist.items().get(idx)?;
    // where the picture sits in the cell (the play mark goes on its corner)
    let mut shown = inner;
    // a video cell in its keyframe slideshow shows that keyframe instead of its grid frame (T-139)
    #[cfg(feature = "video")]
    let tex = app
        .grid_shows
        .texture(it.id)
        .or_else(|| app.grid_tex.get(&it.id).map(|(_, t)| t));
    #[cfg(not(feature = "video"))]
    let tex = app.grid_tex.get(&it.id).map(|(_, t)| t);
    if let Some(tex) = tex {
        let size = tex.resolution();
        let (tw, th) = (size[0] as f32, size[1] as f32);
        let scale = (inner.width() / tw).min(inner.height() / th);
        let draw = egui::Rect::from_center_size(inner.center(), egui::vec2(tw * scale, th * scale));
        shown = draw;
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        if let Some(checker) = app.checker_tex.as_ref().filter(|_| app.checker) {
            let tiles = egui::Rect::from_min_max(
                egui::pos2(0.0, 0.0),
                egui::pos2(draw.width() / 16.0, draw.height() / 16.0),
            );
            painter.image(checker.id(), draw, tiles, egui::Color32::WHITE);
        }
        painter.image(tex.id(), draw, uv, egui::Color32::WHITE);
    } else if app.thumbs.error(it.id).is_some() {
        // A thumbnail that failed to decode: a dim red cell with a cross, not a placeholder that looks
        // like "still loading" forever.
        painter.rect_filled(inner, 2.0, style::THUMB_FAILED);
        let stroke = egui::Stroke::new(2.0, style::THUMB_FAILED_CROSS);
        let c = inner.center();
        let r = inner.width().min(inner.height()) * 0.18;
        painter.line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, r)], stroke);
        painter.line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, -r)], stroke);
    } else {
        painter.rect_filled(inner, 2.0, style::THUMB_WAITING);
    }
    // a video: a small play mark in the corner (D-186), on its frame or on the placeholder
    if it.source.path().is_some_and(blik_core::scan::is_video) {
        let s = inner.width().min(inner.height()) * 0.12;
        let c = shown.left_bottom() + egui::vec2(s * 1.4, -s * 1.4);
        painter.circle_filled(c, s * 1.15, style::PLAY_DISC);
        painter.add(egui::Shape::convex_polygon(
            vec![
                c + egui::vec2(-s * 0.45, -s * 0.6),
                c + egui::vec2(s * 0.65, 0.0),
                c + egui::vec2(-s * 0.45, s * 0.6),
            ],
            style::PLAY_GLYPH,
            egui::Stroke::NONE,
        ));
    }
    // a comic book: its glyph and page count on a plate in the cover's corner (T-183, D-238)
    if it.source.is_book() {
        let size = (inner.width().min(inner.height()) * 0.09).clamp(10.0, 15.0);
        crate::chrome::draw_book_mark(
            painter,
            shown,
            app.book_pages.get(&it.id).copied(),
            icons,
            &app.palette,
            size,
        );
    }
    // a rated picture: a star and its rating in the top-left corner (T-330, D-341 R2)
    let plate = app
        .grid_stars
        .then(|| it.source.path().and_then(|p| app.list_filter.stars(p)))
        .flatten()
        .map(|rating| {
            let size = (inner.width().min(inner.height()) * 0.09).clamp(10.0, 15.0);
            crate::chrome::draw_rating_mark(painter, shown, rating, icons, &app.palette, size)
        });
    if app.playlist.is_marked(it.id) {
        painter.rect_stroke(
            inner,
            2.0,
            egui::Stroke::new(3.0, color(app.palette.mark)),
            egui::StrokeKind::Inside,
        );
    }
    if idx == cursor {
        painter.rect_stroke(
            cell.shrink(2.0),
            2.0,
            egui::Stroke::new(3.0, color(app.palette.accent)),
            egui::StrokeKind::Inside,
        );
    }
    plate
}

/// Draw `text` with a 1px black shadow for legibility over any thumbnail (matches the viewer's HUD style).
fn shadow_text(
    painter: &egui::Painter,
    at: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    color: egui::Color32,
) {
    let font = style::mono(style::BODY);
    painter.text(
        at + egui::vec2(1.0, 1.0),
        anchor,
        text,
        font.clone(),
        style::SHADOW,
    );
    painter.text(at, anchor, text, font, color);
}

#[cfg(all(test, feature = "video"))]
mod tests {
    use super::slideshow_cells;
    use blik_core::config::GridSlideshow;

    /// Cells 0..10 on screen, the even ones videos.
    fn cells(mode: GridSlideshow, cursor: usize, hovered: Option<usize>) -> Vec<usize> {
        slideshow_cells(mode, cursor, hovered, 0..10, |i| i % 2 == 0)
    }

    #[test]
    fn the_active_cells_follow_the_mode() {
        assert_eq!(cells(GridSlideshow::Selected, 2, Some(4)), vec![2]);
        assert_eq!(cells(GridSlideshow::Hover, 2, Some(4)), vec![4]);
        assert_eq!(cells(GridSlideshow::Both, 2, Some(4)), vec![2, 4]);
        assert_eq!(cells(GridSlideshow::Off, 2, Some(4)), Vec::<usize>::new());
        assert_eq!(
            cells(GridSlideshow::Hover, 2, None),
            Vec::<usize>::new(),
            "no pointer"
        );
    }

    #[test]
    fn only_a_video_on_screen_flips_and_never_twice() {
        assert_eq!(
            cells(GridSlideshow::Both, 3, Some(5)),
            Vec::<usize>::new(),
            "pictures"
        );
        assert_eq!(
            cells(GridSlideshow::Both, 2, Some(2)),
            vec![2],
            "one cell once"
        );
        assert_eq!(
            cells(GridSlideshow::Selected, 12, None),
            Vec::<usize>::new(),
            "off screen"
        );
        assert_eq!(cells(GridSlideshow::Both, 12, Some(6)), vec![6]);
    }
}

/// The modifiers of the last primary-button press among one frame's `events` (T-360, D-355).
fn primary_press_mods(events: &[egui::Event]) -> Option<egui::Modifiers> {
    events.iter().rev().find_map(|e| match e {
        egui::Event::PointerButton {
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
            ..
        } => Some(*modifiers),
        _ => None,
    })
}

#[cfg(test)]
mod press_tests {
    use super::primary_press_mods;
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2};

    fn button(button: PointerButton, pressed: bool, modifiers: Modifiers) -> Event {
        Event::PointerButton {
            pos: Pos2::new(10.0, 10.0),
            button,
            pressed,
            modifiers,
        }
    }

    #[test]
    fn a_shift_let_go_before_the_release_still_counts_from_the_press() {
        let frame = [
            button(PointerButton::Primary, true, Modifiers::SHIFT),
            button(PointerButton::Primary, false, Modifiers::NONE),
        ];
        assert_eq!(primary_press_mods(&frame), Some(Modifiers::SHIFT));
    }

    #[test]
    fn only_a_primary_press_counts() {
        let frame = [
            button(PointerButton::Primary, false, Modifiers::SHIFT),
            button(PointerButton::Secondary, true, Modifiers::SHIFT),
        ];
        assert_eq!(
            primary_press_mods(&frame),
            None,
            "a release or a right press is no press"
        );
        assert_eq!(primary_press_mods(&[]), None);
        let two = [
            button(PointerButton::Primary, true, Modifiers::SHIFT),
            button(PointerButton::Primary, true, Modifiers::NONE),
        ];
        assert_eq!(
            primary_press_mods(&two),
            Some(Modifiers::NONE),
            "the last press wins"
        );
    }
}

#[cfg(test)]
mod zoom_tests {
    use super::{anchor_at, anchored_offset, cell_for, Zoom, NOTCH_LN};

    #[test]
    fn steps_go_by_a_quarter_and_come_back_to_the_start() {
        let up: Vec<f32> = (0..=6).map(|k| cell_for(160.0, k)).collect();
        assert_eq!(up, [160.0, 200.0, 250.0, 313.0, 391.0, 488.0, 512.0]);
        assert_eq!(cell_for(160.0, -1), 128.0);
        assert_eq!(cell_for(160.0, -3), 96.0, "the range's bottom holds");
        let mut z = Zoom::new(160);
        let a = anchor_at(0, 0.0, 1, 160.0, 0.0);
        for _ in 0..3 {
            assert!(z.step(true, a, "key"));
        }
        for _ in 0..3 {
            assert!(z.step(false, a, "key"));
        }
        assert_eq!(z.cell(), 160.0, "three up and three down is the start");
    }

    #[test]
    fn a_step_at_either_end_changes_nothing() {
        let a = anchor_at(0, 0.0, 1, 512.0, 0.0);
        let mut z = Zoom::new(512);
        assert!(!z.step(true, a, "key"), "512 is the top");
        assert!(z.step(false, a, "key"));
        let mut z = Zoom::new(96);
        assert!(!z.step(false, a, "key"), "96 is the bottom");
    }

    #[test]
    fn the_anchor_cell_stays_where_it_was_on_screen() {
        // cell 57 of a 21-column grid at 160, its top 30 % shown 412 px below the grid's top
        let (cols, cell, scroll) = (21, 160.0, 100.0);
        let a = anchor_at(57, 0.3, cols, cell, scroll);
        assert!((a.view_y - ((2.0 + 0.3) * 160.0 - 100.0)).abs() < 1e-3);
        // after the step: 17 columns of 200
        let off = anchored_offset(a, 17, 200.0, 10_000.0);
        let after = (57.0_f32 / 17.0).floor().mul_add(200.0, 0.3 * 200.0) - off;
        assert!((after - a.view_y).abs() < 1e-3, "{after} vs {}", a.view_y);
        // at the list's top the offset stops at 0 (the top row is never cut)
        let top = anchor_at(0, 0.0, cols, cell, 0.0);
        assert_eq!(anchored_offset(top, 17, 200.0, 10_000.0), 0.0);
        // and never past the end
        assert_eq!(anchored_offset(a, 17, 200.0, 50.0), 50.0);
    }

    #[test]
    fn a_wheel_notch_is_one_step_and_a_pinch_adds_up() {
        let mut z = Zoom::new(160);
        // egui spreads one notch over frames: exp(0.2) in five parts
        let part = (NOTCH_LN / 5.0).exp();
        let steps: i32 = (0..5)
            .map(|i| z.wheel(part, 1.0 + f64::from(i) * 0.016))
            .sum();
        assert_eq!(steps, 1);
        let steps: i32 = (0..5)
            .map(|i| z.wheel(1.0 / part, 2.0 + f64::from(i) * 0.016))
            .sum();
        assert_eq!(steps, -1, "a notch the other way");
        // a slow pinch: twenty small parts, two notches' worth
        let pinch = (2.0 * NOTCH_LN / 20.0).exp();
        let steps: i32 = (0..20)
            .map(|i| z.wheel(pinch, 3.0 + f64::from(i) * 0.05))
            .sum();
        assert_eq!(steps, 2);
        // a rest left over is dropped after a pause: a small later motion takes no step
        let mut z = Zoom::new(160);
        assert_eq!(z.wheel((NOTCH_LN * 0.45).exp(), 5.0), 0);
        assert_eq!(
            z.wheel((NOTCH_LN * 0.1).exp(), 6.0),
            0,
            "the pause dropped the rest"
        );
    }
}
