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

use std::collections::HashSet;

use eframe::egui;

use blik_core::{Command, ItemId, Source};

use crate::tree::DragPayload;
use crate::{color, App};

/// What a mouse click on a cell asks for; applied after the paint pass (the paint closure only reads `App`).
#[derive(Clone, Copy)]
enum GridClick {
    /// Left click: move the cursor to the cell.
    Select,
    /// Double click: select the cell and open it in the viewer (like Enter).
    Open,
    /// Right click: select the cell and toggle its mark (like `m`).
    Mark,
}

/// Square cell side, in points.
const CELL: f32 = 160.0;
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

/// Draw the grid overview for this frame: request the visible-plus-read-ahead thumbnails, sync GPU textures
/// to the visible window (load new, unload off-screen), paint the rows inside the live viewport with cursor +
/// mark highlights, keep the keyboard cursor scrolled into view, and draw the cull HUD.
pub fn draw(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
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
            egui::FontId::proportional(18.0),
            egui::Color32::from_gray(180),
        );
        return;
    }

    let avail_w = ui.available_width().clamp(0.0, 10_000.0);
    // Occlusion / zero-size guard: never compute a window from a degenerate frame.
    let Some((cols, vis_rows)) = geometry(avail_w, ui.available_height()) else {
        return;
    };
    let rows = n.div_ceil(cols);
    let total_h = rows as f32 * CELL;
    let vis_rows = vis_rows as isize;

    // Hand the geometry back so execute() can resolve the row/page nav commands against it. (`ui()` also
    // refreshes it BEFORE the key loop, so a row move on the very first grid frame already knows the columns.)
    app.grid_cols = cols;
    app.grid_vis_rows = vis_rows as usize;
    let cursor = app.playlist.cursor();
    let scroll_to_cursor = app.grid_scroll_to_cursor;

    // --- bookkeeping window from last frame's scroll offset (drives thumb requests + textures) ---
    let first_row = (app.grid_scroll_y / CELL).floor() as isize;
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
    app.thumbs.set_want(want);

    // Load textures for the visible window, unload everything else (the RSS bound, S1-confirmed).
    sync_textures(app, ctx, tex_start..tex_end);
    // A comic book in view: the icon font joins egui's at the first one (T-183; live from the next pass).
    let icons = (tex_start..tex_end).any(|i| {
        app.playlist
            .items()
            .get(i)
            .is_some_and(|it| it.source.is_book())
    }) && app.load_icons(ctx);

    // --- paint only the rows inside the live viewport rect ---
    let mut click: Option<(GridClick, usize)> = None;
    // the cell under the pointer and the cells on screen, for the keyframe slideshows (T-139)
    let mut hovered: Option<usize> = None;
    let mut on_screen = 0..0;
    #[cfg(feature = "video")]
    app.grid_shows.take(ctx);
    let out = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            // CLICK | DRAG (not `click_and_drag()`, which adds FOCUSABLE): a cell selects on click and is
            // a drag source for the tree's folders; egui decides click vs drag after 6 pt / 0.8 s.
            let (area, resp) = ui.allocate_exact_size(
                egui::vec2(avail_w - SCROLLBAR_W, total_h),
                egui::Sense::CLICK | egui::Sense::DRAG,
            );
            let origin = area.min;
            let cell_at = |idx: usize| -> egui::Rect {
                let (row, col) = (idx / cols, idx % cols);
                egui::Rect::from_min_size(
                    origin + egui::vec2(col as f32 * CELL, row as f32 * CELL),
                    egui::vec2(CELL, CELL),
                )
            };
            // Mouse: the cell under the pointer (None in the gap right of the last column or past the end).
            let idx_at = |pos: egui::Pos2| -> Option<usize> {
                let rel = pos - origin;
                if rel.x < 0.0 || rel.y < 0.0 {
                    return None;
                }
                let (col, row) = ((rel.x / CELL) as usize, (rel.y / CELL) as usize);
                (col < cols)
                    .then(|| row * cols + col)
                    .filter(|&idx| idx < n)
            };
            if let Some(pos) = resp.interact_pointer_pos() {
                // A double-click's second press also reports `clicked()`, so test the double first.
                let action = if resp.double_clicked() {
                    Some(GridClick::Open)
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
            let fr = (viewport.min.y / CELL).floor().max(0.0) as usize;
            let lr = ((viewport.max.y / CELL).ceil() as usize).min(rows);
            on_screen = (fr * cols).min(n)..(lr * cols).min(n);
            for row in fr..lr {
                for c in 0..cols {
                    let idx = row * cols + c;
                    if idx >= n {
                        break;
                    }
                    draw_cell(painter, cell_at(idx), idx, cursor, icons, app);
                }
            }
        });
    app.grid_scroll_y = out.state.clamped_offset().y;
    app.grid_scroll_to_cursor = false;

    // Apply the click after the paint pass (the closure only reads `app`). The state changed after this
    // frame was painted, so ask for one more frame to show it - one repaint per click, never a spin.
    if let Some((action, idx)) = click {
        app.go(idx);
        match action {
            GridClick::Select => {}
            GridClick::Open => app.toggle_grid(),
            GridClick::Mark => app.execute(Command::MarkToggle, ctx),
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
        app.grid_shows.sync(&want, ctx, app.verbose);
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
        egui::Color32::from_gray(235),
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
            egui::Color32::from_rgb(0xf0, 0x70, 0x40),
        );
    }
    if app.slideshow {
        shadow_text(
            painter,
            full.center_bottom() + egui::vec2(0.0, -10.0),
            egui::Align2::CENTER_BOTTOM,
            "SLIDESHOW",
            egui::Color32::from_rgb(0x80, 0xd0, 0x80),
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
            crate::draw_info_panel(painter, full, &lines, app.palette.panel_background);
        }
    }
}

/// Grid geometry for a viewport of `avail_w` x `avail_h` points: (columns, visible rows). `None` when the
/// frame is degenerate (occluded / smaller than one cell), so no request window is ever computed from it.
/// Rows are capped at `MAX_VIS_ROWS` (the S1 spike's lesson: never trust raw egui geometry for a window).
pub fn geometry(avail_w: f32, avail_h: f32) -> Option<(usize, usize)> {
    let avail_w = avail_w.clamp(0.0, 10_000.0);
    let avail_h = avail_h.clamp(0.0, 10_000.0);
    if avail_w < CELL || avail_h < CELL {
        return None;
    }
    let cols = (((avail_w - SCROLLBAR_W) / CELL).floor() as usize).max(1);
    let vis_rows = ((avail_h / CELL).ceil() as isize).clamp(1, MAX_VIS_ROWS) as usize;
    Some((cols, vis_rows))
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

/// Upload a texture for each visible thumbnail that is ready and not yet uploaded; drop every texture outside
/// the visible window (RAII drop frees the GPU texture). Keyed by stable `ItemId` so a cull never mis-keys.
fn sync_textures(app: &mut App, ctx: &egui::Context, vis: std::ops::Range<usize>) {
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
        if app.grid_tex.contains_key(&id) {
            continue;
        }
        if let Some(thumb) = app.thumbs.get(id) {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [thumb.width as usize, thumb.height as usize],
                &thumb.rgba,
            );
            let tex = ctx.load_texture(format!("thumb{id}"), color, egui::TextureOptions::LINEAR);
            app.grid_tex.insert(id, tex);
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
) {
    let inner = cell.shrink(INSET);
    let Some(it) = app.playlist.items().get(idx) else {
        return;
    };
    // where the picture sits in the cell (the play mark goes on its corner)
    let mut shown = inner;
    // a video cell in its keyframe slideshow shows that keyframe instead of its grid frame (T-139)
    #[cfg(feature = "video")]
    let tex = app
        .grid_shows
        .texture(it.id)
        .or_else(|| app.grid_tex.get(&it.id));
    #[cfg(not(feature = "video"))]
    let tex = app.grid_tex.get(&it.id);
    if let Some(tex) = tex {
        let size = tex.size();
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
        painter.rect_filled(inner, 2.0, egui::Color32::from_rgb(0x3a, 0x22, 0x22));
        let stroke = egui::Stroke::new(2.0, egui::Color32::from_rgb(0xb0, 0x40, 0x40));
        let c = inner.center();
        let r = inner.width().min(inner.height()) * 0.18;
        painter.line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, r)], stroke);
        painter.line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, -r)], stroke);
    } else {
        painter.rect_filled(inner, 2.0, egui::Color32::from_gray(0x2a));
    }
    // a video: a small play mark in the corner (D-186), on its frame or on the placeholder
    if it.source.path().is_some_and(blik_core::scan::is_video) {
        let s = inner.width().min(inner.height()) * 0.12;
        let c = shown.left_bottom() + egui::vec2(s * 1.4, -s * 1.4);
        painter.circle_filled(c, s * 1.15, egui::Color32::from_black_alpha(0xa0));
        painter.add(egui::Shape::convex_polygon(
            vec![
                c + egui::vec2(-s * 0.45, -s * 0.6),
                c + egui::vec2(s * 0.65, 0.0),
                c + egui::vec2(-s * 0.45, s * 0.6),
            ],
            egui::Color32::from_gray(0xee),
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
            app.palette.panel_background,
            size,
        );
    }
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
}

/// Draw `text` with a 1px black shadow for legibility over any thumbnail (matches the viewer's HUD style).
fn shadow_text(
    painter: &egui::Painter,
    at: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    color: egui::Color32,
) {
    let font = egui::FontId::monospace(13.0);
    painter.text(
        at + egui::vec2(1.0, 1.0),
        anchor,
        text,
        font.clone(),
        egui::Color32::from_black_alpha(200),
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
