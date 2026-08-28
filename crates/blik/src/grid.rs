//! The virtualized thumbnail grid overview (DESIGN.md section 5, "Grid"; v0.3 G2).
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
//! Keyboard grid nav + marks/cull-from-grid are G3; G2 scrolls with the wheel/scrollbar.

use std::collections::HashSet;

use eframe::egui;

use blik_core::{ItemId, Source};

use crate::App;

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
/// to the visible window (load new, unload off-screen), and paint only the rows inside the live viewport.
pub fn draw(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    let n = app.playlist.len();
    let full = ui.max_rect();
    let bg = ui.painter().clone();
    bg.rect_filled(full, 0.0, egui::Color32::from_rgb(0x16, 0x16, 0x1a));
    if n == 0 {
        bg.text(
            full.center(),
            egui::Align2::CENTER_CENTER,
            "no images",
            egui::FontId::proportional(18.0),
            egui::Color32::from_gray(180),
        );
        return;
    }

    let avail_w = ui.available_width().clamp(0.0, 10_000.0);
    let avail_h = ui.available_height().clamp(0.0, 10_000.0);
    // Occlusion / zero-size guard: never compute a window from a degenerate frame.
    if avail_w < CELL || avail_h < CELL {
        return;
    }

    let cols = (((avail_w - SCROLLBAR_W) / CELL).floor() as usize).max(1);
    let rows = n.div_ceil(cols);
    let total_h = rows as f32 * CELL;

    // --- bookkeeping window from last frame's scroll offset (drives thumb requests + textures) ---
    let first_row = (app.grid_scroll_y / CELL).floor() as isize;
    let vis_rows = ((avail_h / CELL).ceil() as isize).clamp(1, MAX_VIS_ROWS);
    let last_row = first_row + vis_rows;
    let clampidx = |row: isize| -> usize { (row.max(0) as usize).saturating_mul(cols).min(n) };
    let tex_start = clampidx(first_row - 1);
    let tex_end = clampidx(last_row + 1);
    let req_end = clampidx(last_row + READAHEAD_ROWS);

    // Request the read-ahead window (one row above, READAHEAD_ROWS below). The pool decodes in order; the
    // byte budget keeps the window warm and evicts what scrolled away. set_want is a no-op if unchanged.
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

    // --- paint only the rows inside the live viewport rect ---
    let out = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            let (area, _) = ui.allocate_exact_size(
                egui::vec2(avail_w - SCROLLBAR_W, total_h),
                egui::Sense::hover(),
            );
            let origin = area.min;
            let painter = ui.painter();
            let fr = (viewport.min.y / CELL).floor().max(0.0) as usize;
            let lr = ((viewport.max.y / CELL).ceil() as usize).min(rows);
            for row in fr..lr {
                for c in 0..cols {
                    let idx = row * cols + c;
                    if idx >= n {
                        break;
                    }
                    let cell = egui::Rect::from_min_size(
                        origin + egui::vec2(c as f32 * CELL, row as f32 * CELL),
                        egui::vec2(CELL, CELL),
                    );
                    draw_cell(painter, cell, idx, app);
                }
            }
        });
    app.grid_scroll_y = out.state.offset.y;
}

/// Upload a texture for each visible thumbnail that is ready and not yet uploaded; drop every texture outside
/// the visible window (RAII drop frees the GPU texture). Keyed by stable `ItemId` so a cull never mis-keys.
fn sync_textures(app: &mut App, ctx: &egui::Context, vis: std::ops::Range<usize>) {
    let vis_ids: Vec<ItemId> = vis
        .filter_map(|idx| app.playlist.items().get(idx).map(|it| it.id))
        .collect();
    let visset: HashSet<ItemId> = vis_ids.iter().copied().collect();
    app.grid_tex.retain(|id, _| visset.contains(id));
    for id in vis_ids {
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
        }
    }
}

/// Paint one grid cell: the aspect-fit thumbnail if its texture is ready, else a gray placeholder.
fn draw_cell(painter: &egui::Painter, cell: egui::Rect, idx: usize, app: &App) {
    let inner = cell.shrink(INSET);
    let Some(it) = app.playlist.items().get(idx) else {
        return;
    };
    if let Some(tex) = app.grid_tex.get(&it.id) {
        let size = tex.size();
        let (tw, th) = (size[0] as f32, size[1] as f32);
        let scale = (inner.width() / tw).min(inner.height() / th);
        let draw = egui::Rect::from_center_size(inner.center(), egui::vec2(tw * scale, th * scale));
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(tex.id(), draw, uv, egui::Color32::WHITE);
    } else {
        painter.rect_filled(inner, 2.0, egui::Color32::from_gray(0x2a));
    }
}
