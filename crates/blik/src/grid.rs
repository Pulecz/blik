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
//! from the grid (the same `cull::` functions as the viewer). Row/page nav is resolved in `app/commands.rs` against
//! the grid's [`Layout`] (D-421: the cells have the folder's shape, `grid_shape.rs`). v0.4.1 adds the mouse: click selects a cell, double-click opens it in
//! the viewer, right-click toggles its mark, ctrl + right click opens the menu (T-507; the same commands the
//! keys run - the mouse is never required).
//! T-307 (D-324) sizes the cells: `[grid] cell` at start, + / = / - and ctrl+wheel (a pinch too) for the
//! session, x1.25 a step; the cell under the pointer (the wheel) or the cursor's (a key) stays where it
//! was on screen; thumbnails come in a 256 and a 512 px tier by the cell times the screen's scale.

use std::collections::HashSet;

use eframe::egui;

use blik_core::details::{FolderView, LINES, LINE_START};
use blik_core::grid_layout::{Cell, Layout, INSET, SCROLLBAR_W};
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
    /// A click on a burst's plate (T-463): fold it, or open it.
    Burst,
    /// Ctrl + right click (T-507): select the cell and open the menu at the pointer.
    Menu(egui::Pos2),
}

/// One step of the cell's longer side (D-324).
const CELL_STEP: f32 = 1.25;
/// One ctrl+wheel notch is egui's zoom factor exp(40 / 200) (its line scroll speed times its scroll zoom
/// speed): a step per notch, half a notch's worth takes it; a pinch adds up the same way.
const NOTCH_LN: f32 = 0.2;
/// A wheel or pinch sum left this long is dropped, so a gesture's rest never starts the next one's step.
const ZOOM_IDLE_S: f64 = 0.5;
/// The cursor's ring and the hovered cell's ground, this far inside the cell.
const RING_INSET: f32 = 2.0;
/// Rows of thumbnails to decode below the visible window, for a smooth downward scroll.
const READAHEAD_ROWS: usize = 3;
/// Hard cap on the visible-row span used for bookkeeping. The S1 spike's headline bug: deriving the request
/// window from raw egui geometry let an occluded/maximized frame report a huge height and balloon the decode
/// set (inflight 0 -> ~196 at "rest", ~10fps). Bounding by a fixed ROW count makes that impossible.
const MAX_VIS_ROWS: usize = 40;
/// The same for the details list, whose lines are lower: a 4K screen full of the lowest ones.
const MAX_VIS_LINES: usize = 80;

/// Where a grid frame puts its scroll offset after the cell changed: the cell `idx`, `frac` of a cell
/// down from its top, stays `view_y` points below the grid's top (as far as the list's ends allow).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    idx: usize,
    frac: f32,
    view_y: f32,
}

/// The anchor that keeps the point `frac` down `idx`'s cell where it is now in `layout`, `scroll_y` down.
pub fn anchor_at(layout: &Layout, idx: usize, frac: f32, scroll_y: f32) -> Anchor {
    Anchor {
        idx,
        frac,
        view_y: anchor_y(layout, idx, frac) - scroll_y,
    }
}

/// How far down the list the point `frac` down `idx`'s cell is.
fn anchor_y(layout: &Layout, idx: usize, frac: f32) -> f32 {
    let at = layout.place(idx);
    at.y + frac * at.h
}

/// The scroll offset that puts `a` back in place in `layout`, inside `0..=max_off`.
fn anchored_offset(a: Anchor, layout: &Layout, max_off: f32) -> f32 {
    (anchor_y(layout, a.idx, a.frac) - a.view_y).clamp(0.0, max_off.max(0.0))
}

/// The cell's longer side for `k` steps from `start` (x1.25 each), inside `[grid] cell`'s range: k steps up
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
    /// The details list's own size: which of `LINES`, and whether it is the one in use.
    line: usize,
    lines: bool,
    /// Set by a step, taken by the next grid frame (the first step's, while several wait).
    pub(crate) anchor: Option<Anchor>,
    /// The step's source for the `--verbose` line ("key", "wheel"), taken by the frame that draws it.
    by: Option<&'static str>,
    /// ctrl+wheel and pinch as a sum of log zoom factors, and when it last moved (egui's input time).
    acc: f32,
    acc_t: f64,
    /// The last `--verbose` lines' states: the cell and tier, and the settled cell, tier, first cell on screen
    /// and the places of all of them.
    said: Option<(u32, u32)>,
    settled: Option<(u32, u32, usize, Vec<[i32; 4]>)>,
}

impl Zoom {
    pub fn new(start: usize, lines: bool) -> Zoom {
        Zoom {
            start: start as f32,
            k: 0,
            line: LINE_START,
            lines,
            anchor: None,
            by: None,
            acc: 0.0,
            acc_t: 0.0,
            said: None,
            settled: None,
        }
    }

    /// The cell's longer side in points now, or a line's height in the details list.
    pub fn cell(&self) -> f32 {
        match self.lines {
            true => LINES[self.line],
            false => cell_for(self.start, self.k),
        }
    }

    /// The same of a picture's cell, in the details list too.
    pub fn picture_cell(&self) -> f32 {
        cell_for(self.start, self.k)
    }

    /// `[grid] cell` changed: that size, and the steps count from it.
    pub fn start_at(&mut self, cell: usize) {
        (self.start, self.k) = (cell as f32, 0);
    }

    /// What has that size.
    pub fn what(&self) -> &'static str {
        match self.lines {
            true => "row height",
            false => "thumbnails",
        }
    }

    pub fn set_lines(&mut self, lines: bool) {
        self.lines = lines;
    }

    /// One step larger or smaller, anchored at `anchor` (kept when an earlier step's anchor still
    /// waits for its frame); false at the range's end, where nothing changes.
    pub fn step(&mut self, larger: bool, anchor: Anchor, by: &'static str) -> bool {
        if self.lines {
            let to = match larger {
                true => (self.line + 1).min(LINES.len() - 1),
                false => self.line.saturating_sub(1),
            };
            if to == self.line {
                return false;
            }
            self.line = to;
        } else {
            let k = self.k + if larger { 1 } else { -1 };
            if cell_for(self.start, k) == self.cell() {
                return false;
            }
            self.k = k;
        }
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
        style::plated(
            &bg,
            full.center(),
            egui::Align2::CENTER_CENTER,
            line,
            style::prop(style::LARGE),
            style::dim_text(&app.palette),
            &app.palette,
        );
        return;
    }

    let details = app.folder_view == FolderView::Details;
    let head = if details {
        let icons = app.load_icons(ctx);
        ui.spacing_mut().item_spacing.y = 0.0;
        app.details_headings(ui, icons);
        crate::details::HEAD
    } else {
        0.0
    };

    // ctrl+wheel or a pinch over the grid sizes the cells around the cell under the pointer (D-324);
    // the plain wheel scrolls the rows below. The anchor comes from the last frame's geometry.
    let (factor, pointer, t) = ctx.input(|i| (i.zoom_delta(), i.pointer.hover_pos(), i.time));
    if let Some(p) = pointer.filter(|p| full.contains(*p) && factor != 1.0) {
        let steps = app.grid_zoom.wheel(factor, t);
        if steps != 0 {
            let y = (p.y - full.min.y - head).max(0.0) + app.grid_scroll_y;
            let idx = app.grid_layout.near(p.x - full.min.x, y).min(n - 1);
            let at = app.grid_layout.place(idx);
            let frac = (y - at.y) / at.h.max(1.0);
            let anchor = anchor_at(&app.grid_layout, idx, frac, app.grid_scroll_y);
            for _ in 0..steps.unsigned_abs() {
                app.grid_zoom.step(steps > 0, anchor, "wheel");
            }
        }
    }
    let cell = app.grid_zoom.cell();
    let tier = blik_core::thumbs::tier_for(cell * ctx.pixels_per_point());

    let avail_w = ui.available_width().clamp(0.0, 10_000.0);
    // Occlusion / zero-size guard: never compute a window from a degenerate frame. `ui()` lays the grid out
    // BEFORE the key loop too, so a row move on the very first grid frame already knows the rows.
    if !lay(app, avail_w, ui.available_height(), ctx) {
        return;
    }
    app.grid_bars_h = (app.grid_frame_h - app.grid_view_h).max(0.0);
    let layout = std::mem::take(&mut app.grid_layout);
    let view_h = app.grid_view_h;
    // the cell changed: its anchor cell back where it was on screen, from this frame on
    let anchor = app.grid_zoom.anchor.take();
    let mut set_offset = anchor.map(|a| anchored_offset(a, &layout, layout.height() - view_h));
    // before the first painted frame the cursor's cell comes into view at once: egui's own way there is an
    // animation, over rows whose sizes nobody asked for yet
    if app.grid_scroll_to_cursor && !app.grid_painted {
        let at = layout.place(app.playlist.cursor());
        let off = set_offset.unwrap_or(app.grid_scroll_y);
        set_offset = Some(off.max(at.y + at.h - view_h).min(at.y).max(0.0));
    }
    if let Some(off) = set_offset {
        app.grid_scroll_y = off;
    }

    let cursor = app.playlist.cursor();
    let scroll_to_cursor = app.grid_scroll_to_cursor;

    // --- bookkeeping window from last frame's scroll offset (drives thumb requests + textures) ---
    let first_row = layout.row_at(app.grid_scroll_y);
    let last_row = layout
        .row_at(app.grid_scroll_y + view_h)
        .min(first_row + if details { MAX_VIS_LINES } else { MAX_VIS_ROWS });
    let tex_start = layout.row_items(first_row.saturating_sub(1)).start;
    let tex_end = layout.row_items(last_row + 1).end;
    let req_end = layout.row_items(last_row + READAHEAD_ROWS).end;

    // Request the read-ahead window (one row above, READAHEAD_ROWS below). set_want is a no-op if unchanged.
    // Of a folded burst the one picture its cell shows (T-463).
    let faces = |of: std::ops::Range<usize>| {
        let face = |i| crate::bursts::face(&layout, i, cursor);
        layout.cells(of).map(face).collect::<Vec<usize>>()
    };
    let want: Vec<(ItemId, Source)> = faces(tex_start..req_end)
        .into_iter()
        .filter_map(|idx| {
            app.playlist
                .items()
                .get(idx)
                .map(|it| (it.id, it.source.clone()))
        })
        .collect();
    app.thumbs.set_want(want, tier);

    // Load textures for the visible window, unload everything else (the RSS bound, S1-confirmed).
    let loaded = faces(tex_start..tex_end);
    sync_textures(app, ctx, &loaded, tier);
    // T-512: a folder of RAWs or videos has no header to read; its first thumbnails give the shape
    if !app.grid_shape.known() && app.thumbs.idle() {
        let items = loaded.iter().map(|i| &app.playlist.items()[*i]);
        let in_by_now = |it: &blik_core::playlist::Item| {
            app.grid_tex.contains_key(&it.id) || app.thumbs.error(it.id).is_some()
        };
        if items.clone().all(in_by_now) {
            let size = |it: &blik_core::playlist::Item| {
                let [w, h] = app.grid_tex.get(&it.id)?.1.resolution();
                Some((w as u32, h as u32))
            };
            app.grid_shape
                .by_thumbnails(items.filter_map(size), app.verbose);
            ctx.request_repaint();
        }
    }
    let on_now = layout.row_items(first_row).start..layout.row_items(last_row).end;
    let on_faces = faces(on_now.clone());
    let laid = app.grid_laid.map_or(0, |l| l.reads);
    let quiet = if app.grid_painted {
        None
    } else {
        app.grid_shape
            .quiet(on_faces.iter().map(|i| &app.playlist.items()[*i]), laid)
    };
    app.grid_painted = quiet.is_none();
    if let Some(d) = quiet {
        ctx.request_repaint_after(d);
    }
    // A comic book in view: the icon font joins egui's at the first one (T-183; live from the next pass).
    // T-330: the stars need the sidecars, read once per list off the window thread
    let sidecars = app.grid_stars || details || app.grid_names.wants_sidecars();
    if sidecars && !app.list_filter.sidecars_asked() {
        app.start_sidecar_read(ctx);
    }
    app.burst_sync(on_now.clone(), ctx);
    let icons = (loaded.iter().any(|i| {
        app.playlist.items().get(*i).is_some_and(|it| {
            it.source.is_book()
                || (app.grid_stars
                    && it
                        .source
                        .path()
                        .is_some_and(|p| app.list_filter.stars(p).is_some()))
        })
    }) || details
        || app.bursts.any())
        && app.load_icons(ctx);

    let foot = if details { 0.0 } else { app.grid_names.foot() };
    if details || app.grid_names.wants_facts() {
        let on = on_faces.iter().map(|i| &app.playlist.items()[*i]);
        app.file_facts.sync(on, ctx);
    }

    // --- paint only the rows inside the live viewport rect ---
    let mut click: Option<(GridClick, usize)> = None;
    // the cell under the pointer and the cells on screen, for the keyframe slideshows (T-139)
    let mut hovered: Option<usize> = None;
    let mut on_screen = 0..0;
    // the list's corner in the window (above it once scrolled), for the `--verbose` layout lines (T-329)
    let mut corner = egui::Pos2::ZERO;
    // the star plates drawn this frame (T-330), for the `--verbose` line
    let mut plates: Vec<(usize, egui::Rect)> = Vec::new();
    // the names drawn this frame, for the `--verbose` line
    let mut names: Vec<String> = Vec::new();
    // what the lines of the details list say, for theirs
    let mut lines: Vec<String> = Vec::new();
    // each cell's picture, and the width a plate takes in its top-left corner
    let mut pictures: Vec<(usize, egui::Rect, f32)> = Vec::new();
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
            egui::vec2(avail_w - SCROLLBAR_W / 2.0, layout.height()),
            egui::Sense::CLICK | egui::Sense::DRAG,
        );
        let origin = area.min;
        corner = origin;
        let cell_at = |idx: usize| on_window(&layout, idx, origin);
        // Mouse: the cell under the pointer (None in a wide margin or past the end).
        let idx_at = |pos: egui::Pos2| layout.at(pos.x - origin.x, pos.y - origin.y);
        // The modifiers at the press (T-360, D-355): `clicked()` comes at the release, and a
        // shift let go with the button (or just before it) must still make the range.
        if let Some(mods) = ui.input(|i| primary_press_mods(&i.events)) {
            app.grid_press_mods = mods;
        }
        let menu_click = app.right_opens_menu(ctx, false) && resp.secondary_clicked();
        // a click that closes the open menu does nothing else
        let pressed_at = resp
            .interact_pointer_pos()
            .filter(|_| app.context_menu.is_none() || menu_click);
        if let Some(pos) = pressed_at {
            let shift_now = ui.input(|i| i.modifiers.shift);
            let shift = app.grid_press_mods.shift || shift_now;
            if resp.clicked() && app.verbose {
                println!(
                    "blik: grid click shift at press {} at release {shift_now}",
                    app.grid_press_mods.shift
                );
            }
            // A double-click's second press also reports `clicked()`, so test the double first.
            let burst = app.bursts.plate_at(pos).filter(|_| resp.clicked());
            let action = if burst.is_some() {
                Some(GridClick::Burst)
            } else if resp.double_clicked() {
                Some(GridClick::Open)
            } else if resp.clicked() && shift {
                Some(GridClick::Range)
            } else if resp.clicked() {
                Some(GridClick::Select)
            } else if menu_click {
                Some(GridClick::Menu(pos))
            } else if resp.secondary_clicked() {
                Some(GridClick::Mark)
            } else {
                None
            };
            if let (Some(action), Some(idx)) = (action, burst.or_else(|| idx_at(pos))) {
                click = Some((action, idx));
            }
        }
        // A drag that started on a cell carries that cell's id - or the whole marked set when the
        // cell is marked (the "marked-if-any" rule, scoped to the cell you grabbed). By the left button alone: a right
        // click that slips onto a folder must move no file.
        if resp.drag_started_by(egui::PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin());
            if let Some(idx) = origin.and_then(idx_at) {
                let shown = crate::bursts::face(&layout, idx, cursor);
                if let Some(it) = app.playlist.items().get(shown) {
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
        if resp
            .hover_pos()
            .is_some_and(|p| app.bursts.plate_at(p).is_some())
        {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let painter = ui.painter();
        let states = app.palette.states(app.palette.grid_background);
        let (fr, lr) = (
            layout.row_at(viewport.min.y),
            layout.row_at(viewport.max.y - 0.01),
        );
        on_screen = layout.row_items(fr).start..layout.row_items(lr).end;
        if quiet.is_none() {
            for first in layout.cells(on_screen.clone()) {
                let at = cell_at(first);
                let idx = crate::bursts::face(&layout, first, cursor);
                if details {
                    let on = hovered == Some(first);
                    lines.push(app.details_line(painter, at, idx, on, icons));
                }
                // T-454: the cell under the pointer lifts off the grid and gets a thin line, inside
                // the place of the cursor's ring and outside the mark's
                if hovered == Some(first) && !details {
                    let on = at.shrink(RING_INSET);
                    painter.rect(
                        on,
                        2.0,
                        color(states.hover),
                        egui::Stroke::new(1.0, color(states.hover_edge)),
                        egui::StrokeKind::Inside,
                    );
                }
                let drawn = (!details)
                    .then(|| draw_cell(painter, at, foot, idx, cursor, icons, app))
                    .flatten();
                if let Some((shown, stars)) = drawn {
                    plates.extend(stars.map(|r| (idx, r)));
                    let taken = stars.map_or(0.0, |r| r.max.x - shown.min.x);
                    pictures.push((first, shown, taken));
                }
                // T-514: the name in the cell's foot
                if let Some(it) = app.playlist.items().get(idx).filter(|_| foot > 0.0) {
                    let side = it.source.path().and_then(|p| app.list_filter.sidecar(p));
                    let words = app.grid_names.words(it, app.file_facts.get(it.id), side);
                    let on = egui::Rect::from_min_max(
                        egui::pos2(at.min.x + INSET, at.max.y - INSET / 2.0 - foot),
                        egui::pos2(at.max.x - INSET, at.max.y - INSET / 2.0),
                    );
                    crate::grid_names::draw(painter, on, &words, &app.palette);
                    names.push(words);
                }
                // T-328 (D-341 R5): a bar in the left margin of each time group's first cell
                if first > 0 && app.group_starts.binary_search(&first).is_ok() {
                    let r = at;
                    let bar = egui::Rect::from_min_max(
                        egui::pos2(r.min.x, r.min.y + INSET),
                        egui::pos2(r.min.x + INSET * 0.5, r.max.y - INSET),
                    );
                    painter.rect_filled(bar, 1.0, color(app.palette.text));
                    breaks.push(first);
                }
            }
            app.draw_bursts(
                painter,
                &layout,
                origin,
                on_screen.clone(),
                &pictures,
                icons,
            );
        }
    });
    app.grid_scroll_y = out.state.clamped_offset().y;
    app.grid_layout = layout;
    app.grid_scroll_to_cursor &= quiet.is_some();
    if app.verbose {
        say_zoom(app, cell, tier, anchor, t0);
        say_settled(app, cell, tier, on_screen.clone(), corner);
        say_stars(app, &plates, icons);
        app.grid_names.say(on_screen.start, names);
        app.say_details(on_screen.start, &lines);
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
        if !matches!(action, GridClick::Burst) {
            app.grid_go(idx);
        }
        match action {
            GridClick::Select => {}
            GridClick::Burst => app.burst_turn(idx, ctx),
            GridClick::Open if app.burst_opens(ctx) => {}
            GridClick::Open => app.toggle_grid(),
            GridClick::Mark => app.execute(Command::MarkToggle, ctx),
            GridClick::Range => app.execute(Command::MarkRange, ctx),
            GridClick::Menu(at) => app.open_context_menu(at, ctx),
        }
        ctx.request_repaint();
    }

    // The video cells that flip through their keyframes (T-139, D-224): after the click, so a
    // clicked video starts now; none once a double click left the grid.
    #[cfg(feature = "video")]
    {
        let items = app.playlist.items();
        // a burst has no video in it, so a cell with one shows its own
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
    let line = |at: egui::Pos2, anchor: egui::Align2, words: &str, ink: egui::Color32| {
        let font = style::prop(style::BODY);
        style::plated(painter, at, anchor, words, font, ink, &app.palette);
    };
    let status = app
        .status
        .clone()
        .unwrap_or_else(|| format!("{} / {}", blik_core::units::count(cursor + 1, n), n));
    // with the line below the grid these two stand there
    let plates = !app.grid_line_on;
    if !app.draw_rename(painter, full) && plates {
        line(
            full.left_bottom() + egui::vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            &status,
            style::text(&app.palette),
        );
    }
    let marked = app.playlist.marked_count();
    if marked > 0 && plates {
        line(
            full.right_bottom() + egui::vec2(-10.0, -10.0),
            egui::Align2::RIGHT_BOTTOM,
            &format!("{} selected", blik_core::units::count(marked, n)),
            color(app.palette.mark),
        );
    }
    if app.cull_armed {
        line(
            full.center_top() + egui::vec2(0.0, 12.0),
            egui::Align2::CENTER_TOP,
            "KEYS 1-9 ON",
            color(app.palette.armed),
        );
    }
    if app.slideshow {
        line(
            full.center_bottom() + egui::vec2(0.0, -10.0),
            egui::Align2::CENTER_BOTTOM,
            "SLIDESHOW",
            color(app.palette.ok),
        );
    }
    // T-106 (D-282): the selected picture's panel at the grid's top left
    if app.show_info {
        let lines = app.grid_info_lines(ctx);
        let words = crate::info_panel::said(&lines);
        if app.verbose && app.info_said.as_ref() != Some(&words) {
            println!("blik: grid info: {words}");
            app.info_said = Some(words);
        }
        let reading = app.info_taken_unread();
        let src = app.playlist.current().map(|it| &it.source);
        let panel = crate::info_panel::Panel::of(&lines, src, reading);
        crate::info_panel::draw(painter, full, &panel, &app.palette);
    }
}

/// Picture `idx`'s cell in the window, the list's corner at `origin`.
fn on_window(layout: &Layout, idx: usize, origin: egui::Pos2) -> egui::Rect {
    let p = layout.place(idx);
    egui::Rect::from_min_size(origin + egui::vec2(p.x, p.y), egui::vec2(p.w, p.h))
}

/// Lay the grid out over `avail_w` x `avail_h` points, for the frame's drawing and its row and page keys.
/// False when the frame is degenerate (occluded / smaller than one cell), so no request window is ever
/// computed from it (the S1 spike's lesson: never trust raw egui geometry for a window). When the folder's
/// shape comes in, the cursor's cell keeps its place on screen, or the first one shown.
pub fn lay(app: &mut App, avail_w: f32, avail_h: f32, ctx: &egui::Context) -> bool {
    let (avail_w, avail_h) = (avail_w.clamp(0.0, 10_000.0), avail_h.clamp(0.0, 10_000.0));
    app.grid_shape.sync(&app.playlist, ctx, app.verbose);
    let folds = app.burst_folds();
    let (side, shape) = (app.grid_zoom.cell(), app.grid_shape.shape());
    let view = app.folder_view;
    let details = view == FolderView::Details;
    let cell = Cell {
        side,
        shape,
        foot: if details { 0.0 } else { app.grid_names.foot() },
    };
    let (w, h) = match details {
        true => (2.0 * SCROLLBAR_W, side),
        false => blik_core::grid_layout::cell_size(side, shape),
    };
    if avail_w < w || avail_h < h {
        return false;
    }
    let laid = Laid {
        avail_w,
        cell,
        reads: if app.grid_shape.rows() {
            app.grid_shape.reads()
        } else {
            0
        },
        changes: app.playlist.changes(),
        folds,
        view,
    };
    app.grid_view_h = avail_h;
    let was = app.grid_laid.replace(laid);
    let top = app.grid_scroll_y;
    let on =
        |l: &Layout| l.row_items(l.row_at(top)).start..l.row_items(l.row_at(top + avail_h)).end;
    let moved = || app.grid_layout.held() && on(&app.grid_layout) != app.grid_kept;
    if was == Some(laid) && !moved() {
        return true;
    }
    let old = std::mem::take(&mut app.grid_layout);
    // the same pictures in the same window: what is on screen stays there
    let same = was.is_some_and(|w| {
        (w.avail_w, w.cell.side, w.cell.foot, w.changes, w.view)
            == (avail_w, side, cell.foot, laid.changes, view)
    });
    // bursts folded or opened: the same pictures in other cells
    let refolded = was.is_some_and(|w| w.folds != folds);
    let shown = on(&old);
    app.grid_kept = shown.clone();
    // a picture blik turned gets its new cell at once, around the cursor's
    let edited = app.grid_shape.take_edited();
    let firsts = app.bursts.firsts().to_vec();
    let n = match firsts.len() {
        0 => app.playlist.len(),
        k => k - 1,
    };
    let layout = if app.grid_shape.rows() {
        let keep = if same && app.grid_painted && !edited && !refolded {
            shown.clone()
        } else {
            0..0
        };
        let mut ratios = app.grid_shape.ratios(app.playlist.items());
        if !firsts.is_empty() {
            ratios = firsts[..n].iter().map(|i| ratios[*i]).collect();
        }
        Layout::rows(&ratios, avail_w, cell, Some((&old, keep)))
    } else if details {
        Layout::lines(n, avail_w, side)
    } else {
        Layout::even(n, avail_w, cell)
    };
    app.grid_layout = layout.shared(firsts);
    // not painted yet: nothing to keep in place, the first painted frame starts at the cursor
    let jumps = app.grid_scroll_to_cursor && !app.grid_painted;
    if same && !jumps && !shown.is_empty() {
        let cursor = app.playlist.cursor();
        // rows keep what is on screen: its first cell tells how far everything moved
        let kept = app.grid_shape.rows() && !edited && !refolded;
        let at = if kept || !shown.contains(&cursor) {
            shown.start
        } else {
            cursor
        };
        app.grid_zoom
            .anchor
            .get_or_insert(anchor_at(&old, at, 0.0, top));
    }
    true
}

/// What the layout was worked out from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    avail_w: f32,
    cell: Cell,
    reads: u64,
    changes: u64,
    folds: u64,
    view: FolderView,
}

/// `--verbose`: the cell and tier on the first grid frame and after each change, with the step's source,
/// where its anchor cell sits on screen before and after (the same unless a list end held it), and the
/// frame's own time (the grid's part of it).
fn say_zoom(app: &mut App, cell: f32, tier: u32, anchor: Option<Anchor>, t0: std::time::Instant) {
    let now = (cell as u32, tier);
    if app.grid_zoom.said == Some(now) {
        return;
    }
    app.grid_zoom.said = Some(now);
    let by = app.grid_zoom.by.take().unwrap_or("start");
    let at = anchor.map_or(String::new(), |a| {
        let after = anchor_y(&app.grid_layout, a.idx, a.frac) - app.grid_scroll_y;
        format!(", anchor cell {} at y={:.0} -> {after:.0}", a.idx, a.view_y)
    });
    println!(
        "blik: grid cell {} px, tier {tier}, by {by}{at}, drawn in {:.1} ms",
        now.0,
        t0.elapsed().as_secs_f64() * 1000.0
    );
}

/// `--verbose`: once the folder's shape is known, every cell on screen shows its thumbnail at the tier (or failed) and the pool has
/// nothing left to decode for its window, the cell, the tier, the cells on screen and the pool's decodes
/// so far; again when a cell on screen moves. A zoom inside a tier adds no decode.
fn say_settled(
    app: &mut App,
    cell: f32,
    tier: u32,
    on_screen: std::ops::Range<usize>,
    corner: egui::Pos2,
) {
    // the shape came with this frame's thumbnails: the next frame lays the cells out by it
    if app
        .grid_laid
        .is_none_or(|l| l.cell.shape != app.grid_shape.shape())
    {
        return;
    }
    let place = |i: usize| {
        let r = on_window(&app.grid_layout, i, corner);
        [r.min.x, r.min.y, r.width(), r.height()].map(|v| v.round() as i32)
    };
    let cells: Vec<usize> = app.grid_layout.cells(on_screen.clone()).collect();
    let places: Vec<[i32; 4]> = cells.iter().map(|i| place(*i)).collect();
    let now = (cell as u32, tier, on_screen.start, places);
    if app.grid_zoom.settled.as_ref() == Some(&now)
        || !app.thumbs.idle()
        || !app.grid_shape.all_read()
    {
        return;
    }
    let cursor = app.playlist.cursor();
    let shown = cells.iter().all(|i| {
        let face = crate::bursts::face(&app.grid_layout, *i, cursor);
        app.playlist.items().get(face).is_none_or(|it| {
            app.grid_tex.get(&it.id).is_some_and(|(t, _)| *t == tier)
                || app.thumbs.error(it.id).is_some()
        })
    });
    if !shown {
        return;
    }
    println!(
        "blik: grid settled, cell {} px, tier {tier}, {} cells on screen, thumbnails decoded {}",
        cell as u32,
        cells.len(),
        app.thumbs.decoded_count()
    );
    // where a suite's pointer finds a cell (T-329): x,y,w,h of each cell on screen, in the window
    if let Some(columns) = app.grid_layout.columns() {
        let first = on_window(&app.grid_layout, 0, corner).min;
        println!(
            "blik: grid layout first cell at {:.0},{:.0}, {} columns, pitch {:.3}",
            first.x, first.y, columns.n, columns.pitch
        );
    } else {
        println!(
            "blik: grid layout {} rows filled",
            app.grid_layout.row_count()
        );
    }
    let each: Vec<String> = now
        .3
        .iter()
        .map(|[x, y, w, h]| format!("{x},{y},{w},{h}"))
        .collect();
    println!(
        "blik: grid places from {}: {}",
        on_screen.start,
        each.join(" ")
    );
    app.grid_zoom.settled = Some(now);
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
fn sync_textures(app: &mut App, ctx: &egui::Context, vis: &[usize], tier: u32) {
    // each visible item, with its path when it is a comic book (its page count is read once its cover is in)
    let vis_items: Vec<(ItemId, Option<std::path::PathBuf>)> = vis
        .iter()
        .filter_map(|idx| {
            app.playlist.items().get(*idx).map(|it| {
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
            app.grid_shape.thumbnail(id, thumb.width, thumb.height);
            // A `--grid` start: the first thumbnail on screen is the first paint.
            app.note_first_paint(None);
            // T-183: a book's thumbnail is its cover, read with its page count; kept per item, so no
            // frame stats the file
            if let Some(n) = book.and_then(|b| blik_core::archive::page_count(&b)) {
                app.book_pages.insert(id, n);
            }
        } else if !app.grid_tex.contains_key(&id) && app.thumbs.error(id).is_none() {
            // T-450: an empty cell; its mark comes after the silent second
            app.waits.note(id);
        }
    }
}

/// A cell whose thumbnail is on its way (T-444): a gradient from light at its top to dark, so it reads
/// as a picture to come, not as a grey one. It is still: no frame is drawn for it.
fn waiting_cell(r: egui::Rect, p: &blik_core::config::Palette) -> egui::Mesh {
    let (top, bottom) = style::thumb_waiting(p);
    let mut m = egui::Mesh::default();
    for (at, ink) in [
        (r.left_top(), top),
        (r.right_top(), top),
        (r.left_bottom(), bottom),
        (r.right_bottom(), bottom),
    ] {
        m.colored_vertex(at, ink);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(2, 1, 3);
    m
}

/// The letters' size on a plate in the corner of a cell of this size.
pub(crate) fn plate_size(cell: egui::Vec2) -> f32 {
    (cell.x.min(cell.y) * 0.09).clamp(10.0, 15.0)
}

/// Paint one grid cell: the aspect-fit thumbnail (or the waiting gradient), a video's play mark or a book's
/// plate, then a mark ring if marked and a cursor ring if it is the cursor cell. `icons`: the icon font is
/// live this pass. Returns where the picture is, and the star plate.
fn draw_cell(
    painter: &egui::Painter,
    cell: egui::Rect,
    foot: f32,
    idx: usize,
    cursor: usize,
    icons: bool,
    app: &App,
) -> Option<(egui::Rect, Option<egui::Rect>)> {
    let mut inner = cell.shrink(INSET);
    inner.max.y -= foot;
    let it = app.playlist.items().get(idx)?;
    let shown = draw_picture(painter, inner, it, icons, app);
    // a rated picture: a star and its rating in the top-left corner (T-330, D-341 R2)
    let plate = app
        .grid_stars
        .then(|| it.source.path().and_then(|p| app.list_filter.stars(p)))
        .flatten()
        .map(|rating| {
            let size = plate_size(inner.size());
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
            cell.shrink(RING_INSET),
            2.0,
            egui::Stroke::new(3.0, color(app.palette.accent)),
            egui::StrokeKind::Inside,
        );
    }
    Some((shown, plate))
}

/// `it`'s thumbnail fitted into `inner`, or what stands for it until it is there, with the mark of a video or a book on
/// it. Where it is.
pub(crate) fn draw_picture(
    painter: &egui::Painter,
    inner: egui::Rect,
    it: &blik_core::playlist::Item,
    icons: bool,
    app: &App,
) -> egui::Rect {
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
        painter.add(waiting_cell(inner, &app.palette));
        if app.waits.shows(it.id) {
            let h = inner.width().min(inner.height()) * 0.2;
            style::hourglass(
                painter,
                inner.center(),
                egui::vec2(h * 0.66, h),
                style::dim_text(&app.palette),
            );
        }
    }
    // a video: a small play mark in the corner (D-186), on its frame or on the placeholder
    if it.source.path().is_some_and(blik_core::scan::is_video) {
        // on a line of the details list no smaller than one sees
        let s = (inner.width().min(inner.height()) * 0.12).max(4.0);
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
        let size = plate_size(inner.size());
        crate::chrome::draw_book_mark(
            painter,
            shown,
            app.book_pages.get(&it.id).copied(),
            icons,
            &app.palette,
            size,
        );
    }
    shown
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
    use blik_core::grid_layout::{Cell, Layout};

    fn cells(avail_w: f32, side: f32, shape: f32) -> Layout {
        let foot = 0.0;
        Layout::even(1000, avail_w, Cell { side, shape, foot })
    }

    /// 1000 square cells of `side`.
    fn square(avail_w: f32, side: f32) -> Layout {
        cells(avail_w, side, 1.0)
    }

    #[test]
    fn steps_go_by_a_quarter_and_come_back_to_the_start() {
        let up: Vec<f32> = (0..=6).map(|k| cell_for(160.0, k)).collect();
        assert_eq!(up, [160.0, 200.0, 250.0, 313.0, 391.0, 488.0, 512.0]);
        assert_eq!(cell_for(160.0, -1), 128.0);
        assert_eq!(cell_for(160.0, -3), 96.0, "the range's bottom holds");
        let mut z = Zoom::new(160, false);
        let a = anchor_at(&square(200.0, 160.0), 0, 0.0, 0.0);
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
        let a = anchor_at(&square(600.0, 512.0), 0, 0.0, 0.0);
        let mut z = Zoom::new(512, false);
        assert!(!z.step(true, a, "key"), "512 is the top");
        assert!(z.step(false, a, "key"));
        let mut z = Zoom::new(96, false);
        assert!(!z.step(false, a, "key"), "96 is the bottom");
    }

    #[test]
    fn the_anchor_cell_stays_where_it_was_on_screen() {
        // cell 57 of a 21-column grid at 160, its top 30 % shown 412 px below the grid's top
        let (old, new) = (square(3440.0, 160.0), square(3440.0, 200.0));
        assert_eq!((old.row_of(57), new.row_of(57)), (2, 3));
        let a = anchor_at(&old, 57, 0.3, 100.0);
        assert!((a.view_y - ((2.0 + 0.3) * 160.0 - 100.0)).abs() < 1e-3);
        let off = anchored_offset(a, &new, 10_000.0);
        let after = 3.0_f32.mul_add(200.0, 0.3 * 200.0) - off;
        assert!((after - a.view_y).abs() < 1e-3, "{after} vs {}", a.view_y);
        // the folder's shape comes in: the same cell, the same place
        let off = anchored_offset(a, &cells(3440.0, 160.0, 0.75), 10_000.0);
        assert!((2.0_f32.mul_add(123.0, 0.3 * 123.0) - off - a.view_y).abs() < 1e-3);
        // at the list's top the offset stops at 0 (the top row is never cut)
        let top = anchor_at(&old, 0, 0.0, 0.0);
        assert_eq!(anchored_offset(top, &new, 10_000.0), 0.0);
        // and never past the end
        assert_eq!(anchored_offset(a, &new, 50.0), 50.0);
    }

    #[test]
    fn a_wheel_notch_is_one_step_and_a_pinch_adds_up() {
        let mut z = Zoom::new(160, false);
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
        let mut z = Zoom::new(160, false);
        assert_eq!(z.wheel((NOTCH_LN * 0.45).exp(), 5.0), 0);
        assert_eq!(
            z.wheel((NOTCH_LN * 0.1).exp(), 6.0),
            0,
            "the pause dropped the rest"
        );
    }
}
