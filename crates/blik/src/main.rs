//! blik - v0.2 viewer + cull (walking skeleton + the O-1 input architecture).
//!
//! `blik <path...>`: one DIRECTORY opens its images; one FILE opens its folder positioned at that file
//! (riffle); several FILES are an explicit playlist (mpv-style). `--single` opens just the one file without
//! scanning its folder (fast on huge/slow dirs). The folder scan is non-recursive (immediate dir only).
//! Open fit-to-window (upright via EXIF), riffle with a background prefetch window, basic zoom/pan/rotate;
//! reactive GPU render (egui/eframe 0.36.2, which carries PR #8398).
//!
//! Keys route through blik-core's command keymap (DESIGN O-1). Defaults: arrows / hjkl / Space / Backspace
//! navigate, Home/End (g / shift+g) first/last, +/- zoom, f fit, 0 / shift+0 cycle scale mode, r / shift+r
//! rotate, p play/pause, i info overlay, Shift+arrows pan, q/Esc quit. Cull (v0.2): Delete trashes,
//! Shift+Delete deletes permanently, u undoes; c arms the 1-9 move keys (locked by default, v0.4 safety),
//! then 1-9 move the current/marked image into target slot N (shift+1-9 copies); target dirs are set under
//! `[targets]` in the config. Override keys under `[keys.viewer]`
//! (`blik init` seeds the config); `--config PATH` for a one-off. Held nav / zoom / pan keys auto-repeat;
//! cull keys never do. Mouse (never required): drag pans, wheel zooms at the pointer, middle click fits,
//! left / right click next / prev (`[mouse] click_navigates`); in the grid click selects, double-click
//! opens, right-click marks.
//!
//! `--verbose` (`-v`) prints the resolved list + each shown image's path to stdout. `blik --selftest <path>`
//! is a headless scan + prefetch benchmark (no window); `blik --selftest-thumbs <dir> [max]` is a headless,
//! READ-ONLY grid-thumbnail benchmark (scan + decode throughput + flat RSS); `blik --selftest-cull
//! <sandbox>` is a headless, DESTRUCTIVE cull round-trip check (guarded by a `.blik-cull-sandbox` sentinel).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;

use blik_core::batch;
use blik_core::edit_undo::{self, EditUndo, SystemTrash, UndoPolicy};
use blik_core::history::{Action, History, Redo};
use blik_core::{
    base_scale, crop_grid, cull, prefetch_radius, scan_dir, scan_dir_with, sort_paths, units,
    write_crop_undoable, write_transform_undoable, Command, CropRect, EditOp, EditOptions, ItemId,
    Key, KeyChord, KeyProfile, Keymap, Limits, Mode, Mods, Nav, Palette, Playlist, Prefetcher,
    ScaleMode, SortKey, Source, Thumbnailer, ViewState, WriteOutcome, FRAME_BYTES_ESTIMATE,
};

mod chrome;
mod cli;
mod collage;
#[cfg(feature = "video")]
mod collage_video;
mod compare;
mod config_stop;
mod dialog;
mod fit;
mod folder_watch;
mod glyph;
mod grid;
mod held_keys;
mod info_view;
#[cfg(feature = "ipc")]
mod ipc;
mod list_end;
mod list_filter;
mod loupe;
mod notice;
mod palette_ui;
mod picture_strip;
mod rename;
mod signals;
#[cfg(feature = "video")]
mod single_strip;
mod spreads;
mod stats_ui;
#[cfg(feature = "video")]
mod strip_lists;
mod strip_parts;
mod style;
#[cfg(all(feature = "ipc", feature = "video"))]
mod tile_into;
mod tree;
#[cfg(feature = "video")]
mod video;
#[cfg(feature = "video")]
mod video_tiles;
mod waits;

use tree::Focus;

/// A palette entry (RGB bytes from blik-core's `[colors]`) as an egui color (style.rs, T-309).
pub use style::color;

/// The prefetch window the UI wants, nearest-first: each id paired with a fresh clone of its source (so a
/// moved item's new path is what a later re-decode uses). Shared by the App and the headless benchmarks.
/// The colours plugin's swatches for a picture, or its error (T-103).
#[cfg(feature = "wasm")]
type SwatchResult = Result<Vec<blik_core::plugin::Swatch>, String>;

/// T-399 (DESIGN 43.2): a window pass this long or longer is a `stall` line in the event log.
const STALL: Duration = Duration::from_millis(100);

fn window_items(pl: &Playlist, radius: usize) -> Vec<(ItemId, Source)> {
    pl.window_ids(radius)
        .into_iter()
        .filter_map(|id| pl.get(id).map(|it| (id, it.source.clone())))
        // a video plays through libmpv, never through the picture decoders (T-116)
        .filter(|(_, src)| video_path(src).is_none())
        .collect()
}

/// The `format` line of `i`: the extension in capitals, or for a camera RAW `RAW (RW2), preview
/// 1920 x 1440` (T-053, DESIGN 31; the size the preview is shown at, when known).
fn format_line(src: &Source, dims: Option<(u32, u32)>) -> String {
    let ext = src.ext().unwrap_or_default().to_uppercase();
    if !blik_core::raw::is_raw_ext(Some(&ext)) {
        return ext;
    }
    match dims {
        Some((w, h)) => format!("RAW ({ext}), preview {w} x {h}"),
        None => format!("RAW ({ext})"),
    }
}

/// The file of `src` when it is a video blik plays (a local file with a video extension, T-116).
fn video_path(src: &Source) -> Option<&Path> {
    src.path()
        .filter(|p| cfg!(feature = "video") && blik_core::scan::is_video(p))
}

/// What goes to the clipboard: a file's bytes, or words with the line that says so.
enum Copied {
    File(PathBuf),
    Words { text: String, done: String },
}

/// The prefetch radius the budget allows around `id`: sized by the CURRENT entry's decoded bytes when it
/// is ready (a screenshot folder reads far ahead, a 16 MP folder does not), else by the 16 MP estimate.
fn radius_for(pf: &Prefetcher, id: Option<ItemId>, cache_bytes: usize) -> usize {
    let frame = id
        .and_then(|id| pf.get(id))
        .map(|r| r.frames.bytes())
        .unwrap_or(FRAME_BYTES_ESTIMATE);
    prefetch_radius(cache_bytes, frame)
}
/// Pixels moved per keyboard pan step.
const PAN_STEP: f32 = 60.0;

/// The texture filter mode (`n`, T-013, D-082).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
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
fn checker_image() -> egui::ColorImage {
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

/// The shift+alt+s size prompt's state (T-042).
struct ShrinkPrompt {
    text: String,
    first_frame: bool,
    /// Why the last Enter was refused, shown under the field.
    error: Option<String>,
}

/// What the pointer is doing to the crop rect (coords in display-image pixels, f32 so a slow drag
/// does not accumulate rounding).
enum CropDrag {
    /// Drawing a new rect from this anchor.
    Draw { anchor: (f32, f32) },
    /// Moving the whole rect; `grab` is the pointer offset from the rect origin at press time.
    Grab { grab: (f32, f32), orig: CropRect },
    /// Resizing by a handle: (hx, hy) in {-1, 0, 1} names which edge(s) follow the pointer; the
    /// opposite corner of `orig` stays put.
    Resize { handle: (i8, i8), orig: CropRect },
}

/// A bulk rotate / flip over the marked images on its worker thread (T-046, D-091).
struct BulkRun {
    rx: std::sync::mpsc::Receiver<BulkMsg>,
    op: EditOp,
    total: usize,
    done: usize,
}

enum BulkMsg {
    Progress,
    Finished(Box<blik_core::BulkResult>),
}

/// The count prompt before a bulk write, shown only when some JPEG cannot turn losslessly.
struct BulkPrompt {
    op: EditOp,
    paths: Vec<PathBuf>,
    lossless: usize,
    reencode: usize,
    unsupported: usize,
}

/// A GUI export on its worker thread (alt+s / alt+x, D-070): the UI polls `rx` every frame.
struct ExportRun {
    rx: std::sync::mpsc::Receiver<ExportMsg>,
    op: &'static str,
    total: usize,
    done: usize,
    /// A redo run: its history entry must keep the rest of the redo chain.
    redo: bool,
}

/// A video tool on its worker thread (alt+x on a video, D-197): ffmpeg, or the contact sheet.
/// Progress comes back as it goes (T-133, D-200), the result once.
#[cfg(feature = "video")]
struct VideoToolRun {
    rx: std::sync::mpsc::Receiver<VideoToolMsg>,
    tool: blik_core::videotools::Tool,
    dest: PathBuf,
    /// How far it is, 0..1, once the worker has said; with the status line it was written into,
    /// so the bar shows only under that line.
    progress: Option<(f32, String)>,
}

#[cfg(feature = "video")]
enum VideoToolMsg {
    /// The share done, 0..1: ffmpeg's output time over the whole, or the sheet's frames.
    Progress(f32),
    /// The end: a note for the status line, or why it failed.
    Done(Result<String, String>),
}

enum ExportMsg {
    /// One image finished (any outcome).
    Progress,
    /// The run is over: its counts and the files it made, for the history.
    Finished(Box<(batch::Summary, batch::Export)>),
}

/// shift+o's order (T-164, T-232, T-327): sharpest first, by the largest swatch's hue (D-280), or
/// by capture time (D-341 R4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortBy {
    Sharp,
    Colour,
    Time,
}

/// T-327's capture-time pass and its counts for the plate and the `--verbose` line.
struct TimeRun {
    pass: blik_core::capture::Pass,
    started: Instant,
    /// When reads last re-sorted the list (at most every `TIME_RESORT`).
    sorted_at: Instant,
    /// Times read since the list was last sorted.
    dirty: bool,
    exif: usize,
    file_time: usize,
    without: usize,
}

/// How often the time pass's reads re-sort the list while it runs, as `SHARP_RESORT`.
const TIME_RESORT: Duration = Duration::from_millis(500);

/// T-164's folder pass and its numbers for the `--verbose` line at the end.
#[cfg(feature = "wasm")]
struct SharpRun {
    pass: blik_core::sharpness::Pass,
    started: Instant,
    /// When landings last re-sorted the list (at most every `SHARP_RESORT`).
    sorted_at: Instant,
    /// Numbers landed since the list was last sorted.
    dirty: bool,
    measured: usize,
    without: usize,
    unchanged: usize,
    measure_ms: f64,
    longest_frame: Duration,
}

/// How often landings re-sort the list while the pass runs (D-257): often enough to watch it fill,
/// rarely enough that the grid does not jump under the pointer each picture.
#[cfg(feature = "wasm")]
const SHARP_RESORT: Duration = Duration::from_millis(500);

/// A cull op - move / copy / trash, or its undo or redo - on its worker thread (T-049, D-107): a
/// move to another drive is a full copy, so the window keeps drawing while it runs. The list and
/// the history change when the result lands (`poll_cull`).
struct CullRun {
    rx: std::sync::mpsc::Receiver<CullMsg>,
    verb: &'static str,
    total: usize,
    done: usize,
    after: CullAfter,
    /// For the `--verbose` line at the landing: how long it ran, and the longest frame meanwhile
    /// (the T-049 proof: the file work no longer runs inside a frame).
    started: Instant,
    longest_frame: Duration,
}

enum CullMsg {
    /// One image done (any outcome).
    Progress,
    Finished(Box<cull::CullDone>),
}

/// What the landing does besides `cull::apply`.
enum CullAfter {
    /// A key: the new record goes on the history.
    Act,
    /// A drag onto a tree folder: also re-read the two folders.
    Drop { dir: PathBuf, n: usize },
    /// `u`: what could not come back returns to the history, what did becomes redoable.
    Undo { attached: bool },
    /// `U`: the new record keeps the rest of the redo chain.
    Redo,
}

/// A single write-back (rotate / flip / crop) on its worker thread (T-049): the write and its
/// fsync (T-030 F4) can take a second on a slow card.
struct EditRun {
    rx: std::sync::mpsc::Receiver<EditDone>,
    id: ItemId,
    /// The viewer rotation baked into the file; the landing takes it off the view.
    quarters: u8,
    started: Instant,
}

enum EditDone {
    Transform {
        op: EditOp,
        result: Result<(WriteOutcome, Option<EditUndo>), String>,
    },
    Crop(Result<(String, Option<EditUndo>), String>),
}

/// Interactive crop mode (v0.6.x, DESIGN sec 5): the rect lives in DISPLAY-image pixels - what is on
/// screen with EXIF orientation and the view rotation applied. Spike S9 pinned that turbojpeg's crop
/// region is exactly that space (destination, after the op), so no coordinate mapping is needed.
struct CropState {
    /// The framed region; None until the first drag.
    rect: Option<CropRect>,
    /// Origin snap grid: the JPEG MCU in display space (edit::crop_grid), (1, 1) for PNG.
    grid: (u32, u32),
    /// Display-space image dimensions (full resolution), for clamping.
    dims: (u32, u32),
    drag: Option<CropDrag>,
}

/// Build a float rect (x0, y0, x1, y1) from a drag anchor to the pointer with the satty modifier
/// grammar: Ctrl = square, Shift = snap the aspect to one of `aspects` (`[edit] crop_aspect_ratios`,
/// inverses included, width leads; an empty list does not snap), Alt = centered on the anchor instead
/// of cornered.
fn drag_rect(
    anchor: (f32, f32),
    cur: (f32, f32),
    m: &egui::Modifiers,
    aspects: &[(f32, f32)],
) -> (f32, f32, f32, f32) {
    let mut dx = cur.0 - anchor.0;
    let mut dy = cur.1 - anchor.1;
    let (sx, sy) = (
        if dx < 0.0 { -1.0f32 } else { 1.0 },
        if dy < 0.0 { -1.0f32 } else { 1.0 },
    );
    if m.ctrl || m.command {
        let s = dx.abs().max(dy.abs());
        dx = s * sx;
        dy = s * sy;
    } else if m.shift && !aspects.is_empty() {
        let (adx, ady) = (dx.abs().max(1.0), dy.abs().max(1.0));
        let ratio = adx / ady;
        let mut best = (1.0f32, 1.0f32);
        let mut best_err = f32::INFINITY;
        for &(a, b) in aspects {
            for (a, b) in [(a, b), (b, a)] {
                let err = (ratio.ln() - (a / b).ln()).abs();
                if err < best_err {
                    best_err = err;
                    best = (a, b);
                }
            }
        }
        dy = adx * best.1 / best.0 * sy;
        dx = adx * sx;
    }
    if m.alt {
        (
            anchor.0 - dx.abs(),
            anchor.1 - dy.abs(),
            anchor.0 + dx.abs(),
            anchor.1 + dy.abs(),
        )
    } else {
        (
            anchor.0.min(anchor.0 + dx),
            anchor.1.min(anchor.1 + dy),
            anchor.0.max(anchor.0 + dx),
            anchor.1.max(anchor.1 + dy),
        )
    }
}

/// Clamp a float rect into the image and snap its ORIGIN to the grid (the right/bottom edges stay -
/// turbojpeg only constrains x/y, spike S9 R2). Returns None while the rect is degenerate.
fn clamp_snap(fr: (f32, f32, f32, f32), dims: (u32, u32), grid: (u32, u32)) -> Option<CropRect> {
    let (dw, dh) = (dims.0 as f32, dims.1 as f32);
    let x0 = fr.0.clamp(0.0, dw);
    let y0 = fr.1.clamp(0.0, dh);
    let x1 = fr.2.clamp(0.0, dw);
    let y1 = fr.3.clamp(0.0, dh);
    let (gw, gh) = (grid.0 as f32, grid.1 as f32);
    let sx = ((x0 / gw).round() * gw).clamp(0.0, dw - 1.0);
    let sy = ((y0 / gh).round() * gh).clamp(0.0, dh - 1.0);
    let w = (x1 - sx).round().max(0.0).min(dw - sx);
    let h = (y1 - sy).round().max(0.0).min(dh - sy);
    if w < 1.0 || h < 1.0 {
        return None;
    }
    Some(CropRect {
        x: sx as u32,
        y: sy as u32,
        w: w as u32,
        h: h as u32,
    })
}

struct App {
    /// The mutable image list + cursor (v0.2: the identity is the stable `ItemId`, not the position).
    playlist: Playlist,
    prefetch: Prefetcher,
    /// Cull target folders (slots 1..=9, index 0 -> slot 1) from `[targets]` in the config.
    targets: [Option<std::path::PathBuf>; 9],
    /// Where a cull function leaves the op it just did; `apply_outcome` moves it into `history`.
    last_undo: Option<cull::CullOp>,
    /// Whether the cull digit keys (1-9 move / shift+1-9 copy) are armed. Locked (false) by default,
    /// toggled by `c` - a safety against accidental moves. Trash/Delete/Undo are never gated by this.
    cull_armed: bool,
    /// `[mouse] click_navigates`: a plain left / right click in the viewer steps next / prev.
    mouse_click_navigates: bool,
    /// The cull status line shown at the bottom-left (last op + undo hint, or a warning).
    status: Option<String>,
    view: ViewState,
    keymap: Keymap,
    mode: Mode,
    /// The uploaded texture.
    tex: Option<egui::TextureHandle>,
    /// A strip taller than the texture limit, drawn in tiles instead of `tex` (T-115, D-178).
    tiles: Option<StripTiles>,
    /// `--verbose`: frame intervals while a tiled strip scrolls (`blik: strip frames`), and the last
    /// frame's time and pan.
    strip_intervals: Vec<f32>,
    strip_prev: Option<(Instant, f32, bool)>,
    /// bench-knobs `BLIK_BENCH_TILE_ROWS` (D-176): tile every strip at this many rows (the seam check).
    tile_rows_knob: Option<u32>,
    /// (image id, frame index, is_full) the current texture holds - keyed by stable id so a cull mutation
    /// re-uploads; `is_full` = the texture has every pixel (a fit-size upload is replaced when the full
    /// entry lands, a full texture is kept when the cache entry shrinks to its fit copy).
    tex_key: Option<(ItemId, usize, bool)>,
    /// Two-page spreads while `b` has them on (T-180, D-241), and the second page's texture.
    spreads: Option<spreads::Spreads>,
    spread_tex: Option<egui::TextureHandle>,
    spread_tex_key: Option<(ItemId, usize, bool)>,
    /// The list reads right to left (T-181, D-242): a book's ComicInfo.xml says manga, or `alt+b`.
    /// Every new list starts left to right, a book from its own ComicInfo.xml.
    rtl: bool,
    /// Size of the ORIGINAL image: what fit / 1:1 / the overlay use. The texture may be smaller.
    tex_dims: (u32, u32),
    /// Pixel size of the uploaded texture (a fit-size copy, or full).
    tex_px: (u32, u32),
    /// `[view] transparency = "checker"` (D-083) and its 16 px tile, made on first use.
    checker: bool,
    checker_tex: Option<egui::TextureHandle>,
    /// `n` (T-013): the filter mode; `want_nearest` is what the view asks for this frame,
    /// `tex_nearest` what the uploaded texture has - a mismatch re-uploads.
    filter: Filter,
    want_nearest: bool,
    tex_nearest: bool,
    /// F11 (T-009): `[view] fullscreen_fit`, and the mode to restore while fullscreen is on.
    fullscreen_fit: ScaleMode,
    pre_fullscreen_mode: Option<ScaleMode>,
    /// `[view] recursive`: a dropped folder loads its subfolders too, like the command line (T-011).
    view_recursive: bool,
    /// `[view] open_folder_recursive` (D-146): File > Open folder... loads subfolders too.
    open_folder_recursive: bool,
    /// `[advanced] open_folder_limit` (D-148): Open folder refuses more pictures than this; 0 = no limit.
    open_folder_limit: usize,
    /// `[advanced] jpeg_scaled_first_paint` (D-165): the viewer's JPEGs paint first from the scaled decode.
    jpeg_scaled_first_paint: bool,
    /// `[view] strip_detect` (T-085, D-177): tall strips open fitted to the width at their top.
    strip_detect: bool,
    /// Set by a picture change: the next frame that knows the picture's size puts a strip at its top.
    strip_pending: bool,
    /// The shown picture opened as a strip (T-085): its view is the strip's own, never kept (T-333).
    strip_shown: bool,
    /// T-333 (D-341 R3): each picture's view for the session, with `[view] remember = "session"`.
    view_memory: Option<blik_core::view::ViewMemory>,
    /// The file the viewer's view belongs to now, kept under it when the viewer leaves (T-333).
    view_of: Option<PathBuf>,
    /// `--verbose`: the picture's drawn centre, half size and quarters last said (T-333's check).
    drawn_said: Option<[i32; 5]>,
    /// The viewer's last picture area (points), for the strip math between frames.
    view_area: (f32, f32),
    /// `[plugins] wasm` and `histogram` (T-090, T-098): the RGB histogram in the `i` overlay.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_histogram: bool,
    /// The WASM runtime, made on the first histogram (nothing at start), or why it could not be.
    #[cfg(feature = "wasm")]
    plugin_rt: Option<Result<blik_core::plugin::Runtime, String>>,
    /// The `i` overlay's plugins on their worker lanes (T-210), started at the first want.
    #[cfg(feature = "wasm")]
    plugin_jobs: Option<blik_core::plugin_jobs::Jobs>,
    /// The histogram of the picture it was measured for, or the plugin's error line.
    #[cfg(feature = "wasm")]
    histogram: Option<(ItemId, Result<blik_core::plugin::Histogram, String>)>,
    /// `[plugins] wasm` and `shake` (T-100): the shake-risk line in the `i` overlay.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_shake: bool,
    /// The shake-risk line of the picture it was read for (empty = none), or the plugin's error.
    #[cfg(feature = "wasm")]
    shake: Option<(ItemId, Result<String, String>)>,
    /// `[plugins] wasm` and `tilt` (T-099): the tilt hint in the `i` overlay.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_tilt: bool,
    /// The tilt hint of the picture it was measured for (None: level or unsure), or the plugin's error.
    #[cfg(feature = "wasm")]
    tilt: Option<(ItemId, Result<Option<String>, String>)>,
    /// `[plugins] wasm` and `assess` (T-091): the sharpness, exposure and noise line in the `i` overlay.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_assess: bool,
    /// The assess line of the picture it was measured for, or the plugin's error.
    #[cfg(feature = "wasm")]
    assess: Option<(ItemId, Result<String, String>)>,
    /// `[plugins] wasm` and `brisque` (T-199, D-287): OpenCV's BRISQUE score in the `i` overlay.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_brisque: bool,
    /// The BRISQUE line of the picture it was measured for, or the plugin's error.
    #[cfg(feature = "wasm")]
    brisque: Option<(ItemId, Result<String, String>)>,
    /// T-164 (D-253): the session's sharpness numbers by path, size and mtime (memory only).
    sharp_results: blik_core::sharpness::Results,
    /// The folder pass over this list (shift+o), until it ends or the list is replaced.
    #[cfg(feature = "wasm")]
    sharp_pass: Option<SharpRun>,
    /// alt+d (T-101) was pressed while the pass ran: its marks follow when the pass is done.
    #[cfg(feature = "wasm")]
    keep_sharp_pending: bool,
    /// Where this list's pass stands, for alt+m.
    sharp_state: blik_core::sharpness::PassState,
    /// Sharpest first is on: the list's own order (ids) to go back to, which also orders the
    /// pictures without a number.
    sharp_base: Option<Vec<ItemId>>,
    /// The list's length when the order was last applied: an undo or a new file re-applies it.
    sharp_len: usize,
    /// T-200 (D-279): ctrl+f's filter, the pictures it hides and the order they left in.
    list_filter: list_filter::FilterRun,
    /// T-330 (D-341 R2): the lowest rating `rated` shows, 1 .. 5 (alt+f), for the session.
    rated_min: i32,
    /// `[grid] stars` (T-330): a rated cell shows its stars.
    grid_stars: bool,
    /// The grid's star plates last said under `--verbose` (cell, rounded rect), for the suite.
    grid_stars_said: Vec<(usize, [i32; 4])>,
    /// The modifiers held at the grid's last primary press (T-360, D-355): a click is reported at
    /// the release, when shift may already be up.
    grid_press_mods: egui::Modifiers,
    /// shift+o's order while `sharp_base` is set: sharpest first, by colour (T-232, D-280) or by
    /// capture time (T-327).
    sort_by: SortBy,
    /// T-327: this list's capture times by path (`None`: neither EXIF nor a file time could be read).
    cap_times: HashMap<PathBuf, Option<blik_core::organize::CaptureDate>>,
    /// T-328 (D-341 R5): `[cull] group_gap_s`, and the list's time groups (the first index of each)
    /// while shift+o's time order is on, empty otherwise; set again at each reorder.
    group_gap_s: u32,
    group_starts: Vec<usize>,
    /// The group breaks the grid last said under `--verbose`, for the suite.
    grid_breaks_said: Vec<usize>,
    /// The time pass over this list, until it ends or the list is replaced; its counts after.
    cap_pass: Option<TimeRun>,
    /// The finished pass's line for the plate: how many times came from the file's time.
    cap_note: Option<String>,
    /// T-227 (D-281): F2's rename, planning, waiting for Enter or moving files.
    rename: Option<rename::RenameRun>,
    /// `[organize] rename_pattern` (D-272), F2's pattern.
    rename_pattern: String,
    /// `[organize] folder_pattern` (D-074), `datefolders_marked`'s (T-338).
    folder_pattern: String,
    /// The genre plugin is on (`[plugins] wasm` and `genre`, a `wasm` build): `{genre}` works.
    genre_on: bool,
    /// The pass's width: `[perf] thumb_workers`, the same kind of work (D-257).
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    sharp_workers: usize,
    /// `[plugins] wasm` and `colours` (T-103): the dominant-colour swatches in the `i` overlay.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_colours: bool,
    /// The swatches of the picture they were measured for, or the plugin's error; and where
    /// `--verbose` last said they were drawn (plugin-test reads the boxes' pixels there). Said again
    /// when they move: since T-210 the lines above them come in one by one.
    #[cfg(feature = "wasm")]
    colours: Option<(ItemId, SwatchResult, Option<egui::Pos2>)>,
    /// `[plugins] wasm` and `screenshot` (T-102): "looks like a screenshot" in the `i` overlay.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_screenshot: bool,
    /// The screenshot line of the picture it was measured for (None: a photo), or the error.
    #[cfg(feature = "wasm")]
    screenshot: Option<(ItemId, Result<Option<String>, String>)>,
    /// `[plugins] xmp` (T-096): the sidecar's rating and label in the `i` overlay (built in).
    show_xmp: bool,
    /// The sidecar line of the picture it was read for (None: no sidecar, or nothing in it).
    xmp: Option<(ItemId, Option<blik_core::xmp::Sidecar>)>,
    /// `[plugins] wasm` and `phone` (T-095): the phone-processing line in the `i` overlay.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_phone: bool,
    /// The phone-processing line of the picture it was read for (empty = a camera), or the error.
    #[cfg(feature = "wasm")]
    phone: Option<(ItemId, Result<String, String>)>,
    /// `[plugins] wasm` and `lut` (T-093): shift+l previews the LUTs in `luts/`.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_lut: bool,
    /// The LUTs read from `luts/` on the first shift+l (name, the plugin's block); read again
    /// after the cycle comes back to off, so a file added meanwhile shows.
    #[cfg(feature = "wasm")]
    luts: Option<Vec<(String, std::sync::Arc<Vec<u8>>)>>,
    /// The LUT shown (an index into `luts`), and the one the texture on screen was made with.
    #[cfg(feature = "wasm")]
    lut_on: Option<usize>,
    #[cfg(feature = "wasm")]
    tex_lut: Option<usize>,
    /// `[plugins] wasm` and `peaking` (T-092): shift+f marks focus and clipping.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    show_peaking: bool,
    /// Peaking is on, and whether the texture on screen was made with it.
    #[cfg(feature = "wasm")]
    peaking_on: bool,
    #[cfg(feature = "wasm")]
    tex_peaking: bool,
    /// `[ui] picker_path_line` (D-149): Open / Open folder start with the picker's path line ready.
    picker_path_line: bool,
    /// `[clipboard]` argv templates and the copy in flight (its success message, or why it failed).
    clipboard_image: Vec<String>,
    clipboard_text: Vec<String>,
    clipboard_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// Animation clock: elapsed = anim_offset_ms + (playing ? since anim_base : 0).
    anim_base: Instant,
    anim_offset_ms: u32,
    playing: bool,
    /// Slideshow auto-advance: `s` toggles it; `slideshow_secs` (from `[view]`) is the interval;
    /// `slide_timer` the time of the current picture or page. Off = no repaint scheduled (idle stays 0%).
    slideshow: bool,
    slideshow_secs: f32,
    /// `[view] slideshow_loop`: wrap to the first image after the last (true) or stop there.
    slideshow_loop: bool,
    /// `[view] slideshow_*` (T-065): order, fade, step, progress bar, hover pause.
    slideshow_cfg: blik_core::config::SlideshowConfig,
    slide_order: blik_core::slideshow::Order,
    /// The time of the current picture or page: a pause keeps it, resume continues (D-138).
    slide_timer: blik_core::slideshow::Timer,
    /// The slideshow is held because the pointer is over the window (`slideshow_hover_pause`).
    hover_held: bool,
    /// A cross-fade in progress, and what the last frame drew (the next fade starts from it).
    fade: Option<collage::Fade>,
    last_draw: Vec<(egui::Rect, egui::TextureHandle)>,
    /// The window title last sent (sent again only when it changes; cleared = send again).
    title_text: String,
    /// IPC `force-media-title` (T-063): the window title instead of blik's own while set.
    forced_title: Option<String>,
    /// IPC `pause` (mpv's): holds the slideshow and the animation, across item changes.
    paused: bool,
    /// IPC `loop-file inf` (mpv's): the slideshow does not leave the current item (a media library organizer's GIFs: a media library organizer
    /// decides when they move on).
    loop_hold: bool,
    /// The slideshow runs by mpv's `image-display-duration` (the flag or IPC): no badge, never wraps,
    /// and it holds on the last picture instead of switching off (a later `append` moves on).
    slideshow_quiet: bool,
    /// IPC `show-text`: a text top-left until its deadline.
    osd_text: Option<(String, Instant)>,
    /// IPC `osd-overlay` panels by id (ASS reduced to plain text), drawn top-left in id order.
    osd_overlays: BTreeMap<i64, String>,
    /// The IPC socket, its controllers' observers and key binds (T-063); None without the flag.
    #[cfg(feature = "ipc")]
    ipc: Option<ipc::IpcState>,
    /// Videos (T-116, D-180): `[plugins] video` and the build feature.
    videos_on: bool,
    /// `[video] at_end` (D-184): a video's end goes on to the next file, or stays.
    #[cfg(feature = "video")]
    video_at_end: blik_core::config::VideoEnd,
    /// `[video] single_ui` (T-495, D-415): whose controls a single video has, and blik's strip.
    #[cfg(feature = "video")]
    single_ui: blik_core::config::SingleUi,
    /// The config names it: nothing to say about scripts that do not run (T-504).
    #[cfg(feature = "video")]
    single_ui_named: bool,
    #[cfg(feature = "video")]
    vid_strip: single_strip::VideoStrip,
    /// Started with `--input-ipc-server` (D-244): a controller drives blik, so the last item's video
    /// holds its last frame (as a media library organizer runs mpv with `--idle=yes --keep-open=yes`); without one blik
    /// quits there, as `mpv --no-config` does. The `[ipc] server = "auto"` socket is no controller.
    controlled: bool,
    /// `[grid] video_slideshow` (T-139, D-224): which grid cells cycle a video's keyframes.
    #[cfg(feature = "video")]
    grid_slideshow: blik_core::config::GridSlideshow,
    /// The grid cells' keyframe slideshows; empty outside the grid and with no active video cell.
    #[cfg(feature = "video")]
    grid_shows: video::GridShows,
    /// Video tiles (T-161, D-226): several videos, each its own mpv, in this window.
    #[cfg(feature = "video")]
    video_tiles: Option<video_tiles::Tiles>,
    /// `[video] tiles`, `tiles_layout`, `tile_sound`.
    #[cfg(feature = "video")]
    tiles_cfg: video_tiles::TilesCfg,
    /// What the mpv core needs from eframe's OpenGL renderer; None on wgpu (videos need glow).
    #[cfg(feature = "video")]
    video_setup: Option<video::GlSetup>,
    /// The mpv core, made on the first video.
    #[cfg(feature = "video")]
    video: Option<video::Video>,
    /// Where the mpv config comes from (`--mpv-config`, `--mpv-profile`).
    #[cfg(feature = "video")]
    mpv_cfg: video::MpvConfig,
    /// The window's `--http-header-fields` and `--image-display-duration` for its own tiles (D-232).
    #[cfg(feature = "video")]
    tiles_flags: video_tiles::OwnFlags,
    /// `--tile-starter=PID` (T-251): the helper that started this tiles window; the window quits when
    /// it ends before any tile came. Taken by the first `tiles_open` that opens none.
    #[cfg(feature = "video")]
    tile_starter: Option<u32>,
    /// `--clip-picks FILE` (T-219): the file each pick on clip screens is appended to, made new at the
    /// start (D-019), and its path for the error line.
    #[cfg(feature = "video")]
    clip_picks_out: Option<(PathBuf, std::fs::File)>,
    /// Why videos cannot play (no glow, libmpv refused): shown on the video's plate.
    #[cfg(feature = "video")]
    video_err: Option<String>,
    /// An EDL `edl::check` refused, and why: never handed to libmpv, its reason on the plate
    /// (T-157, D-211). Checked once per file shown.
    #[cfg(feature = "video")]
    edl_refused: Option<(PathBuf, String)>,
    /// The video texture this frame, and the area it was drawn for (logical points).
    #[cfg(feature = "video")]
    video_tex: Option<egui::TextureId>,
    /// `--verbose`'s `blik: video text starting` said for the current stretch of frames without a
    /// video texture (T-415).
    #[cfg(feature = "video")]
    video_text_said: bool,
    #[cfg(feature = "video")]
    video_area: Option<egui::Rect>,
    /// Since when Left has been held at a video's start (D-185: a second of it goes back).
    #[cfg(feature = "video")]
    video_left_held: Option<Instant>,
    /// The one-line hint on the first video of this list was shown (D-180, D-245: once per list).
    #[cfg(feature = "video")]
    video_hint_shown: bool,
    /// `[video] hint = "once"` (D-245): the first video of each list shows the hint; false = `?` only.
    #[cfg(feature = "video")]
    video_hint_once: bool,
    /// The open help lists mpv's keys too: the list held a video when `?` opened it (D-245).
    #[cfg(feature = "video")]
    help_video: bool,
    /// The window's fullscreen last told to the viewer's libmpv (T-196); None for a new core.
    #[cfg(feature = "video")]
    video_fs_win: Option<bool>,
    /// libmpv's `fullscreen` last heard (T-196); None for a new core, whose first value only sets it.
    #[cfg(feature = "video")]
    video_fs_heard: Option<bool>,
    /// The compare view (T-051, D-136): the reference picture, its view and the link; None = one pane.
    compare: Option<blik_core::compare::Compare>,
    /// The split the compare view last drew (`v` flips it).
    compare_split: blik_core::compare::Split,
    /// The reference pane's texture and the (item, frame, full) it holds.
    ref_tex: Option<egui::TextureHandle>,
    ref_tex_key: Option<(ItemId, usize, bool)>,
    /// The pinned panes' textures (T-331), by the (item, frame, full) each holds.
    pin_tex: Vec<((ItemId, usize, bool), egui::TextureHandle)>,
    /// While the blink key is held: that key (released = the active picture again).
    compare_blink: Option<Key>,
    /// File size and date taken of the compared pictures, read once each (the strips).
    compare_facts: Vec<compare::Facts>,
    /// The collage (T-065, D-141): its cells and layout; None = not open.
    collage: Option<collage::State>,
    /// `[collage]`: the count (+ / - change it), the layout cycle, pages or rolling (`r`).
    collage_cfg: blik_core::config::CollageConfig,
    /// The cells' textures and whether each holds the full decode.
    cell_tex: HashMap<ItemId, (egui::TextureHandle, bool)>,
    /// The last `--verbose` collage line (printed again only when it changes).
    collage_printed: String,
    /// `--verbose`: egui's repaint causes counted per second (T-056, unda's `why:` line).
    repaint_tally: RepaintTally,
    /// Toggleable on-canvas info overlay (key `i`).
    show_info: bool,
    /// Which fields the `i` overlay shows, in order (from `[info] fields`).
    info_fields: Vec<blik_core::InfoField>,
    /// T-106 (D-282): the second `i` on a picture shows `[info] full_fields`.
    info_full: bool,
    info_full_fields: Vec<blik_core::InfoField>,
    /// The EXIF facts of the picture they were read for (T-106), and the read on its thread.
    info_facts: Option<(ItemId, Option<blik_core::stats::Facts>)>,
    info_facts_rx: Option<(
        ItemId,
        std::sync::mpsc::Receiver<Option<blik_core::stats::Facts>>,
    )>,
    /// The picture panel's lines `--verbose` said last (`blik: picture info:` / `blik: grid info:`).
    info_said: Option<Vec<String>>,
    /// The shown picture's colour line `--verbose` said last (T-052), with its id.
    colour_said: Option<(ItemId, String)>,
    /// The same on a video (`[info] video_fields`, T-211, D-274).
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    video_info_fields: Vec<blik_core::VideoInfoField>,
    /// A video's overlay lines and when they were made: at most once a second (D-274).
    #[cfg(feature = "video")]
    video_info: Option<(Instant, Vec<String>)>,
    /// `--verbose`: print each shown image's path to stdout.
    verbose: bool,
    /// Last image id a `--verbose` "showing" line was printed for.
    verbose_id: Option<ItemId>,
    /// The picture whose "cannot open" line went to the status plate last (T-302).
    alerted_fail: Option<ItemId>,
    /// T-459: what a picture that cannot open has on screen beside its line.
    fail: notice::FailUi,
    /// T-452: the zoom's limits for the picture drawn last, and the zoom past one of them on its way back.
    zoom_limits: blik_core::view::ZoomLimits,
    zoom_band: Option<blik_core::view::ZoomBand>,
    /// The last wheel event came from a touchpad (pixels), not from a wheel (lines).
    wheel_touch: bool,
    /// The key being run is a held key's repeat.
    key_held: bool,
    /// T-450: what is not on screen yet, and since when.
    waits: waits::Waits,
    /// The empty list's line `--verbose` said last (T-303).
    empty_said: Option<String>,
    /// The last picture whose full frame `--verbose` reported (T-081: it can follow a scaled one).
    verbose_full_id: Option<ItemId>,
    /// The first prefetch want waits for the first frame, which knows the window's size, so a big
    /// JPEG's first decode can already be the scaled one (T-081, DESIGN 19).
    want_pending: bool,
    /// Process start (top of `main`), for the `--verbose` first-paint timestamp.
    started: Instant,
    /// Whether the `--verbose` first-paint line was printed (once per process: the first frame that puts
    /// image pixels on screen, viewer or grid). The external benchmark probe compares against it.
    first_paint_done: bool,
    /// Whether the `--verbose` `t_first_frame` stamp was printed (the first `ui()` call).
    first_frame_done: bool,
    /// T-399: the picture the event log's next `shown` line is for: its id, the start of the frame
    /// that took its key (`frame_start`), whether it was decoded then, and whether its line is written.
    ev_shown: Option<(ItemId, Instant, bool, bool)>,
    /// T-418: the item the `--verbose` `shown` line waits for (the window's own list only).
    shown_ask: Option<ShownAsk>,
    /// T-486 (D-405): a view tile's `shown` lines for the window to send to its helper.
    shown_queue: Vec<Shown>,
    /// A picture's strip (T-483): `[view] picture_strip`, `strip_neighbour_preview`, its state.
    picture_strip_on: bool,
    /// `[view] strip_height` (T-505): the window's strip, on pictures and videos.
    strip_height: f32,
    strip_neighbour_preview: bool,
    pic_strip: picture_strip::PictureStrip,
    /// The end of the list (T-458): its card, `[view] list_end`, the list that is `cur_dir`'s own (by its
    /// generation), the fresh key presses so far and the key whose command runs now.
    list_end: Option<list_end::Card>,
    list_end_goes: blik_core::config::ListEnd,
    folder_list: Option<u64>,
    presses: u64,
    key_now: Option<blik_core::input::KeyChord>,
    /// The loupe (T-461): the form shown, what its key steps through, its `--verbose` line said last.
    loupe: Option<blik_core::config::LoupeForm>,
    loupe_allowed: blik_core::config::Loupe,
    loupe_said: Option<String>,
    /// The shown picture's full decode while the loupe is on: the cache goes back to the fitted copy
    /// as soon as the window has seen the full one.
    loupe_full: Option<(ItemId, std::sync::Arc<blik_core::Frames>)>,
    /// T-492: the keys that are down, by their place on the keyboard.
    held_keys: held_keys::HeldKeys,
    /// T-399: when q (or a signal, or the window's close) asked to quit, for the `quit` line.
    quit_at: Option<Instant>,
    /// T-399: the process's first `shown` line was written (it counts from main()).
    ev_first_shown: bool,
    /// GPU max texture dimension - images larger get downscaled before upload (else wgpu panics).
    max_tex: u32,
    /// `[perf] cache_mb` in bytes: the prefetch cache cap, and what the radius is derived from (O-14).
    cache_bytes: usize,
    /// The radius the last `refocus` used (printed under `--verbose` when it changes).
    prefetch_radius: usize,
    /// The bounds the last frame gave the prefetch worker: the draw path asks for a full decode only for a
    /// view past their fit copy (T-166).
    limits: Limits,
    /// Decoded bytes of the centre entry the radius was last derived from (0 = none yet): a change (the
    /// full frame shrank to its fit copy, a full decode landed) re-derives the read-ahead radius.
    cur_bytes: usize,
    /// The grid thumbnail worker-pool (v0.3 G2): decodes visible thumbnails off the UI thread.
    thumbs: Thumbnailer,
    /// The grid's vertical scroll offset, persisted across frames to compute the visible window.
    grid_scroll_y: f32,
    /// Uploaded grid-cell textures and their thumbnail tier, keyed by stable id; bounded to the visible
    /// window (load/unload).
    grid_tex: HashMap<ItemId, (u32, egui::TextureHandle)>,
    /// A comic book's page count by item, kept once its cover is read (T-183: the mark's count; a frame
    /// never stats the file for it).
    book_pages: HashMap<ItemId, usize>,
    /// Grid geometry from the last grid frame: columns and fully-visible rows. `execute()` resolves the
    /// grid row/page nav commands against these (blik-core cannot know the runtime column count).
    grid_cols: usize,
    grid_vis_rows: usize,
    /// Set when a keyboard move changed the grid cursor, so the next grid frame scrolls it into view. Not
    /// set by a mouse-wheel scroll, so the wheel never fights the cursor.
    grid_scroll_to_cursor: bool,
    /// The grid's cell size for the session (T-307, D-324): `[grid] cell` at start, then the grid's
    /// keys and ctrl+wheel.
    grid_zoom: grid::Zoom,
    /// The folder the list was scanned from (absolute): what the tree reveals and `load_dir` replaces.
    cur_dir: PathBuf,
    /// `[view] sort` / `sort_reverse`, applied to every folder `load_dir` scans (main applied them to the
    /// first one).
    sort: SortKey,
    sort_reverse: bool,
    /// `[cull] companions` + `companion_exts`: the sidecars that travel with an image on move / copy /
    /// trash / undo (D-056).
    companions: blik_core::fileops::CompanionRule,
    /// `[edit] rotate_keeps_mtime` (v0.6): a write-back rotate/flip restores the file's original mtime.
    rotate_keeps_mtime: bool,
    /// `[edit] jpeg_lossy_fallback` + `jpeg_fallback_quality`: warn-then-re-encode for JPEGs that
    /// cannot be rotated losslessly (edges not MCU-aligned).
    jpeg_lossy_fallback: bool,
    jpeg_fallback_quality: u8,
    /// `[edit] crop_aspect_ratios` (T-004): what Shift snaps a crop to.
    crop_aspects: Vec<(f32, f32)>,
    /// `[edit] undo` + `undo_memory_mb` (D-048, D-053): where a crop / lossy re-encode keeps the original.
    undo_policy: UndoPolicy,
    /// The undo / redo history of cull ops and on-disk edits (D-061). The newest edit record is
    /// also persisted, and loaded at start, so it survives a restart (D-053).
    history: History,
    /// A lossy re-encode waiting for its confirming second key press: (image, op). Cleared by any other
    /// command and by navigation, so a stale confirm can never fire.
    pending_lossy: Option<(ItemId, EditOp)>,
    /// Crop mode (alt+c): Some while the rubber-band overlay is up. It owns the keyboard (Enter
    /// writes, Esc cancels) and the pointer (drag frames instead of panning). Cleared on navigation.
    crop: Option<CropState>,
    /// `[colors]` (v0.5.1).
    palette: Palette,
    /// The folder-tree side panel (v0.5): model, rows, counts pool, focus.
    tree: tree::Panel,
    /// The targets as loaded (config + state file): the exit prompt fires when `targets` differs.
    targets_loaded: [Option<PathBuf>; 9],
    /// The Save / Forget / Stay modal is up.
    exit_dialog: bool,
    /// `[batch]` (v0.7): defaults of the GUI exports (alt+s / alt+x) as of the start.
    batch_cfg: blik_core::config::BatchConfig,
    /// A GUI export running on its worker thread (one at a time, D-070).
    export: Option<ExportRun>,
    /// A bulk rotate / flip running (T-046), and its count prompt while it is up.
    bulk: Option<BulkRun>,
    bulk_prompt: Option<BulkPrompt>,
    /// A fix verb's confirm line on the plate (T-337): its op and the line; Enter runs it.
    fix_confirm: Option<(batch::Op, String)>,
    /// A cull op or a single write-back on its worker (T-049, D-107); at most one of each, and
    /// never both (`disk_busy`).
    cull: Option<CullRun>,
    edit_run: Option<EditRun>,
    /// q or the close button while one of those runs: blik closes when it lands.
    quit_after_work: bool,
    /// SIGTERM, SIGINT or SIGHUP came (T-204): the quit skips the targets prompt.
    signalled: bool,
    /// When this frame's `ui` began (the longest-frame stamp of a cull run).
    frame_start: Instant,
    /// The previous frame's start, for the `--verbose` frame line (T-187).
    frame_prev_start: Option<Instant>,
    /// The alt+x format chooser is up: it owns the keyboard (j / p / w / a / Esc).
    convert_chooser: bool,
    /// alt+x on a video: the video tools chooser is up and owns the keyboard (D-197).
    #[cfg(feature = "video")]
    video_chooser: bool,
    /// The video tool running now (one at a time).
    #[cfg(feature = "video")]
    video_tool: Option<VideoToolRun>,
    /// `[sheet]`'s colours, for a video's contact sheet (alt+x s).
    #[cfg(feature = "video")]
    sheet_theme: blik_core::sheet::Theme,
    /// `?` / F1: the key help overlay for this mode while it is up (T-028).
    help: Option<Mode>,
    /// The stats plate (T-339): its files read on a worker, then the report's box.
    stats_plate: Option<stats_ui::StatsPlate>,
    /// `:` / ctrl+p: the command palette while it is up (T-332, DESIGN 36).
    palette_box: Option<palette_ui::PaletteBox>,
    /// The commands run through the palette this session, newest first (DESIGN 36.4).
    palette_recent: Vec<Command>,
    /// The `[colors]` roles the config set over its theme, kept over a theme switch (T-332).
    colors_over: Vec<String>,
    /// The folder of the owner's own themes (T-494).
    themes_dir: Option<PathBuf>,
    /// `--verbose`: the help's layout line said for this opening (T-305).
    help_said: bool,
    /// `--verbose`: the help's frames shown since it opened, each one's size said (T-321).
    help_frames: u32,
    /// shift+alt+s: the typed shrink size prompt while it is up (T-042).
    shrink_prompt: Option<ShrinkPrompt>,
    /// Our own `ViewportCommand::Close` is on its way: `close_requested` must not be intercepted again
    /// (it is a one-frame flag that our own close raises too - spike S6 gotcha 4).
    quit_confirmed: bool,
    /// `[session]` (T-012, D-088): where the viewer was, written on a folder switch and on quit;
    /// `resume = false` = never read or written.
    session: blik_core::session::Session,
    session_resume: bool,
    session_remember: usize,
    /// The shown folder was loaded with its subfolders (remembered with the session).
    cur_recursive: bool,
    /// The watch on the list's folder (T-326, D-349): the list follows it.
    folder_watch: Option<folder_watch::FolderWatchRun>,
    /// `[files] watch` (T-326).
    files_watch: bool,
    /// The context, for a repaint wake from a thread started after `App::new` (the folder watch).
    wake_ctx: egui::Context,
    /// Inside a comic book (T-182, D-237): the folder list it was opened from, for alt+Up.
    book_return: Option<BookReturn>,
    /// `[open_with]` (T-021, D-089): the user's programs; `e` runs the first.
    open_with: Vec<blik_core::open_with::Entry>,
    /// The "Open with..." chooser while it is up (it owns the keyboard: 1-9 / a-z pick, Esc).
    open_menu: Option<Vec<blik_core::open_with::Entry>>,
    /// The file handed to a program: reloaded when its mtime changes, until another image is shown.
    watch: Option<Watch>,
    /// A `copy = "png"` edit copy being written on its worker (T-356, D-354); the program starts
    /// when it is there.
    png_copy: Option<PngCopyRun>,
    /// PNG edits whose program is still open, or whose way back to the original's format runs
    /// (T-362, D-356).
    png_backs: Vec<PngBack>,
    /// `[ui] chrome` for this session (T-062, D-124); View > Chrome switches it.
    chrome: blik_core::chrome::Chrome,
    /// F10: the menu bar floating over the picture where it is not shown already.
    menu_bar_shown: bool,
    /// The pass in which the toolbar's icon font joined egui's fonts (D-144: the first time the
    /// toolbar shows); egui binds it from the next pass (T-419).
    icons_pass: Option<u64>,
    /// What the bars showed, logged once per change under `--verbose`.
    chrome_logged: Option<chrome::Shown>,
    /// Each command's shortest key in the viewer table, beside its menu row and in its tooltip.
    key_text: HashMap<&'static str, String>,
    /// The tiles' table's shortest key per command (the tiles bar's tooltips, T-364).
    #[cfg(feature = "video")]
    tile_key_text: HashMap<&'static str, String>,
    /// A controller's own buttons (T-367, D-361): the window's bar and every tile's, or a view tile's
    /// own (its view's socket adds them).
    #[cfg(feature = "video")]
    ctl_buttons: Vec<video_tiles::Ctl>,
    /// A view tile's view: the IDs its socket greyed (T-402, D-382), its own buttons or the window's.
    #[cfg(feature = "video")]
    ctl_off: std::collections::BTreeSet<String>,
    /// The controller's answers (T-481, D-404): the bar's in a tiles window, a view tile's view's
    /// own.
    #[cfg(feature = "video")]
    ctl_answers: video_tiles::Answers,
    /// A view tile's view: the window's tile button IDs, set before each socket pass (T-402).
    #[cfg(all(feature = "video", feature = "ipc"))]
    ctl_outer: Vec<String>,
    /// The first-run question (D-125, D-126) is up: it owns the keyboard (1-4, Enter, Esc).
    first_run: bool,
    /// The mode the first-run question shows behind it (1-4), written on OK / Enter.
    first_run_pick: blik_core::chrome::Chrome,
    /// The status line's fade (H-59): `alert` marks a line that stays until the next command; a
    /// progress line (" ...") stays until replaced; every other line fades after `stays_for` it.
    status_alert: bool,
    /// The line on screen is an alert (D-150: drawn amber); set when the line settles.
    status_alert_shown: bool,
    status_sticky: bool,
    status_shown: Option<String>,
    status_since: Instant,
    /// File > Open / Open folder / Save a copy as (T-079): the picker while it is up (it owns the
    /// keyboard), a save on its way, and the folders used last this session.
    dialog: Option<dialog::Dialog>,
    save_rx: Option<dialog::SaveRx>,
    last_open_dir: Option<PathBuf>,
    last_save_dir: Option<PathBuf>,
    /// The whole window, or one view tile of the tiles window (T-208, D-260).
    host: Host,
    /// A view tile's keys this frame: what the tiles window's own table left (the window reads the
    /// keyboard once and feeds the focused view).
    fed_chords: Vec<(KeyChord, bool)>,
    /// A view tile: the window has the keyboard and this tile the focus (`focused` on its socket).
    tile_focused: bool,
    /// A view tile asked to close (its quit key, `quit` on its socket): the window closes it.
    tile_quit: bool,
    /// The window's: what a view tile is built from (eframe's context and GL, the config).
    #[cfg(feature = "video")]
    view_seed: Option<(ViewSeed, Box<blik_core::LoadedConfig>)>,
    /// A view tile: the mute last set on its video's core for `tile_sound = "focused"` (None = a new
    /// core, set it again).
    #[cfg(feature = "video")]
    tile_mute_set: Option<bool>,
    /// A view tile's own mute (m, a script's button) across focus moves (T-223, D-269).
    #[cfg(feature = "video")]
    tile_own_mute: video::OwnMute,
    /// A view tile without the sound under `tile_sound = "focused"` (T-208): its collage's cells stay
    /// muted too (T-209). Always false for the window.
    #[cfg(feature = "video")]
    view_muted: bool,
    /// The collage's playing video cells (T-209, D-262).
    #[cfg(feature = "video")]
    cell_cores: collage_video::CellCores,
    /// A view tile held for another tile's fill (T-363): what it had, given back at the fill's end.
    #[cfg(feature = "video")]
    fill_held: Option<ViewHeld>,
}

/// What a view tile had before another tile's fill held it (T-363, D-276).
#[cfg(feature = "video")]
struct ViewHeld {
    /// Its video's pause before (None: no video then).
    video_paused: Option<bool>,
    /// Its video's mute before, when the fill muted it (`tile_sound = "all"`).
    video_muted: Option<bool>,
    /// The slideshow was on.
    slideshow: bool,
    /// The collage's cells that were playing.
    cells: Vec<ItemId>,
}

/// Where a blik view draws (T-208, D-260): the whole window, or one tile of the tiles window (its
/// number in the open order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// a view tile is made only through the socket (video_tiles' `socket` module)
#[cfg_attr(not(all(feature = "video", feature = "ipc")), allow(dead_code))]
enum Host {
    Window,
    Tile(usize),
}

/// What a blik view takes from eframe's start: the context (repaint wakes), the texture limit and,
/// for videos, the OpenGL setup. The window keeps one to build view tiles later.
#[derive(Clone)]
struct ViewSeed {
    ctx: egui::Context,
    max_tex: u32,
    #[cfg(feature = "video")]
    video_setup: Option<video::GlSetup>,
}

/// How long an information line stays on the status line (T-451; H-59: "it stayed on for too long"):
/// a quarter of a second a word and half a second more, never under 1.5 s. A path's parts are words.
fn stays_for(line: &str) -> Duration {
    let words = line
        .split(|c: char| c.is_whitespace() || c == '/')
        .filter(|w| w.contains(char::is_alphanumeric))
        .count() as u64;
    Duration::from_millis((250 * words + 500).max(1500))
}

/// The time left before the information line `line` fades, or None once it is due.
fn fade_left(line: &str, age: Duration) -> Option<Duration> {
    stays_for(line).checked_sub(age).filter(|d| !d.is_zero())
}

/// Where alt+Up goes from inside a comic book (T-182, D-237): the folder list the book was opened
/// from (recursive as it was) and the book itself, for the cursor.
struct BookReturn {
    dir: PathBuf,
    recursive: bool,
    book: PathBuf,
}

/// A file an external program may rewrite (T-021): polled every 500 ms while it is the shown image.
struct Watch {
    id: ItemId,
    path: PathBuf,
    mtime: Option<std::time::SystemTime>,
    next_check: Instant,
}

/// A `copy = "png"` edit copy on its worker (T-356): the entry to start, the picture it copies.
struct PngCopyRun {
    rx: std::sync::mpsc::Receiver<Result<PathBuf, String>>,
    entry: blik_core::open_with::Entry,
    original: ItemId,
    /// The original's path, for the way back at the program's exit (T-362).
    original_path: PathBuf,
}

/// A `copy = "png"` edit handed to its program (T-362, D-356): at the program's exit a saved PNG goes
/// back to the original's format on a worker, an unsaved one is deleted.
struct PngBack {
    /// Hears once when the program has exited.
    exit: std::sync::mpsc::Receiver<()>,
    /// The entry's name, for the alerts.
    name: String,
    png: PathBuf,
    /// The PNG's list item.
    png_id: ItemId,
    original: PathBuf,
    /// The PNG's mtime as blik wrote it: another at the exit means the program saved.
    written: Option<std::time::SystemTime>,
    /// The way back's worker, once the program exited after a save.
    job: Option<std::sync::mpsc::Receiver<Result<blik_core::open_with::Back, String>>>,
}

/// Each command's key in the viewer table for the menu rows and the toolbar's tooltips (T-062): a
/// plain named key first (right, delete, f11 - what a mouse user finds on the keyboard), then a plain
/// letter, then a chord with modifiers; the shorter wins within each.
/// egui's pointer button as blik-core names it (D-337); the video forwards are its users.
#[cfg(feature = "video")]
fn mouse_button(b: egui::PointerButton) -> blik_core::input::MouseButton {
    use blik_core::input::MouseButton as M;
    match b {
        egui::PointerButton::Primary => M::Left,
        egui::PointerButton::Secondary => M::Right,
        egui::PointerButton::Middle => M::Middle,
        egui::PointerButton::Extra1 => M::Back,
        egui::PointerButton::Extra2 => M::Forward,
    }
}

fn key_texts(keymap: &Keymap, mode: Mode) -> HashMap<&'static str, String> {
    let rank = |chord: &str| match (chord.contains('+'), chord.chars().count() > 1) {
        (false, true) => 0,
        (false, false) => 1,
        (true, _) => 2,
    };
    let mut out: HashMap<&'static str, String> = HashMap::new();
    for (chord, cmd) in keymap.bindings(mode) {
        let better = out
            .get(cmd.name())
            .is_none_or(|have| (rank(&chord), chord.len()) < (rank(have), have.len()));
        if better {
            out.insert(cmd.name(), chord);
        }
    }
    out
}

fn bulk_verb(op: EditOp) -> &'static str {
    match op {
        EditOp::RotateCW => "Rotate CW",
        EditOp::RotateCCW => "Rotate CCW",
        EditOp::Rotate180 => "Rotate 180",
        EditOp::FlipHorizontal => "Flip horizontally",
        EditOp::FlipVertical => "Flip vertically",
    }
}

/// What the mpv core needs from eframe at start: its OpenGL context, the GL loader and the window's
/// Wayland display (T-116). None on wgpu or off Wayland: videos then show why they cannot play.
#[cfg(feature = "video")]
fn video_setup(cc: &eframe::CreationContext<'_>) -> Option<video::GlSetup> {
    use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    let wl_display = match cc.display_handle().map(|d| d.as_raw()) {
        Ok(RawDisplayHandle::Wayland(h)) => h.display.as_ptr() as usize,
        _ => return None,
    };
    Some(video::GlSetup {
        gl: cc.gl.clone()?,
        get_proc_address: cc.get_proc_address.clone()?,
        wl_display,
    })
}

fn mtime_of(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// A path's last component for a status line (the whole path when it has none).
fn file_name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        playlist: Playlist,
        loaded: blik_core::LoadedConfig,
        cur_dir: PathBuf,
        verbose: bool,
        start_grid: bool,
        started: Instant,
    ) -> Self {
        // O-13 stamp: eframe has the window, the wgpu adapter / device / surface up by now; everything
        // before this line is toolkit init, everything after is blik's own.
        if verbose {
            println!("blik: t_app_new={}", started.elapsed().as_millis());
            if let Some(rs) = cc.wgpu_render_state.as_ref() {
                let info = rs.adapter.get_info();
                println!(
                    "blik: renderer {} ({:?}, {:?})",
                    info.name, info.device_type, info.backend
                );
            }
            if let Some(gl) = cc.gl.as_ref() {
                use eframe::glow::HasContext;
                // SAFETY: a plain string query on eframe's current context
                let name = unsafe { gl.get_parameter_string(eframe::glow::RENDERER) };
                println!("blik: renderer {name} (glow)");
            }
        }
        // The four style knobs between "reactive" and a 2-12 Hz idle trickle (spike S6 gotcha 2): no
        // panel / popup / modal animation, no text-cursor blink, no scroll animation. Tooltips are simply
        // never used.
        cc.egui_ctx.all_styles_mut(|s| {
            s.animation_time = 0.0;
            s.visuals.text_cursor.blink = false;
            s.scroll_animation = egui::style::ScrollAnimation::none();
            style::apply_visuals(s, &loaded.palette);
        });
        if verbose {
            let over = if loaded.colors_over.is_empty() {
                String::new()
            } else {
                format!(", [colors] over it: {}", loaded.colors_over.join(", "))
            };
            println!(
                "blik: theme {} ({}){over}",
                loaded.theme, loaded.theme_source
            );
        }
        // GPU max texture dimension (wgpu defaults to 8192); larger images are downscaled before
        // upload or shown in tiles (T-115). glow asks the driver and keeps at most wgpu's 8192, so
        // both renderers take the same, tested path (radeonsi took a 1600x32000 strip whole: strip-test
        // failed on it, journal 0170).
        let max_tex = cc
            .wgpu_render_state
            .as_ref()
            .map(|rs| rs.device.limits().max_texture_dimension_2d)
            .or_else(|| {
                use eframe::glow::HasContext;
                // SAFETY: a plain integer query on eframe's current context
                cc.gl.as_ref().map(|gl| unsafe {
                    (gl.get_parameter_i32(eframe::glow::MAX_TEXTURE_SIZE) as u32).min(8192)
                })
            })
            .unwrap_or(8192);
        let seed = ViewSeed {
            ctx: cc.egui_ctx.clone(),
            max_tex,
            // Videos play through libmpv on eframe's OpenGL renderer (D-179): keep what it needs.
            #[cfg(feature = "video")]
            video_setup: video_setup(cc),
        };
        // the tiles window builds each view tile from the window's config (T-208, D-260)
        #[cfg(feature = "video")]
        let view_cfg = Box::new(loaded.clone());
        #[cfg_attr(not(feature = "video"), allow(unused_mut))]
        let mut app = Self::build(
            seed.clone(),
            Host::Window,
            playlist,
            loaded,
            cur_dir,
            verbose,
            start_grid,
            started,
        );
        #[cfg(feature = "video")]
        {
            app.view_seed = Some((seed, view_cfg));
        }
        app
    }

    /// A blik view from the config: the window's own (`new`), or a view tile of the tiles window (T-208,
    /// D-260), which shows no tree and remembers no folder.
    #[allow(clippy::too_many_arguments)]
    fn build(
        seed: ViewSeed,
        host: Host,
        playlist: Playlist,
        loaded: blik_core::LoadedConfig,
        cur_dir: PathBuf,
        verbose: bool,
        start_grid: bool,
        started: Instant,
    ) -> Self {
        // The config-derived settings (the keymap, cull bins, and the [perf]/[cull]/[view] tunables).
        let keymap = loaded.keymap;
        let key_text = key_texts(&keymap, Mode::Viewer);
        #[cfg(feature = "video")]
        let tile_key_text = key_texts(&keymap, Mode::Tiles);
        let ui_chrome = loaded.ui_chrome;
        let plugins_video = loaded.plugins_video;
        #[cfg(feature = "video")]
        let video_at_end = loaded.video_at_end;
        #[cfg(feature = "video")]
        let single_ui = loaded.video_single_ui;
        #[cfg(feature = "video")]
        let single_ui_named = loaded.video_single_ui_named;
        #[cfg(feature = "video")]
        let video_hint_once = loaded.video_hint_once;
        #[cfg(feature = "video")]
        let grid_slideshow = loaded.grid_video_slideshow;
        let grid_cell = loaded.grid_cell;
        let grid_stars = loaded.grid_stars;
        #[cfg(feature = "video")]
        let tiles_cfg = video_tiles::TilesCfg {
            count: loaded.video_tiles,
            layout: loaded.video_tiles_layout,
            sound: loaded.video_tile_sound,
            fill_pauses: loaded.video_tile_fill_pause,
            clip_framedrop: loaded.video_clip_framedrop,
            clip_back_frames_mib: loaded.video_clip_back_frames_mib,
            pointer_focus: loaded.video_tile_focus == blik_core::config::TileFocus::Pointer,
            outline_hides: (loaded.video_tile_outline_secs > 0.0)
                .then(|| std::time::Duration::from_secs_f32(loaded.video_tile_outline_secs)),
            bar: loaded.video_tiles_bar,
            close_all_confirm: loaded.video_tiles_close_all_confirm,
            bar_hides: (loaded.video_tiles_bar_hide_secs > 0.0)
                .then(|| std::time::Duration::from_secs_f32(loaded.video_tiles_bar_hide_secs)),
            bar_start_hidden: false,
        };
        #[cfg(feature = "video")]
        let video_setup = seed.video_setup.clone();
        let targets = loaded.targets;
        let thumb_workers = loaded.thumb_workers;
        let thumb_cache = loaded.perf_thumb_cache;
        let cache_bytes = loaded.cache_mb * 1024 * 1024;
        let cull_arm_on_start = loaded.cull_arm_on_start;
        let group_gap_s = loaded.cull_group_gap_s;
        let companions = loaded.cull_companions;
        let rename_pattern = loaded.organize_rename_pattern.clone();
        let folder_pattern = loaded.organize_folder_pattern.clone();
        let genre_on = cfg!(feature = "wasm") && loaded.plugins_wasm && loaded.plugins_genre;
        let rotate_keeps_mtime = loaded.edit_rotate_keeps_mtime;
        let jpeg_lossy_fallback = loaded.edit_jpeg_lossy_fallback;
        let jpeg_fallback_quality = loaded.edit_jpeg_fallback_quality;
        let crop_aspects = loaded
            .edit_crop_aspects
            .iter()
            .map(|&(a, b)| (a as f32, b as f32))
            .collect();
        let undo_policy = UndoPolicy::new(loaded.edit_undo, loaded.edit_undo_memory_mb);
        let undo_depth = loaded.undo_depth;
        let batch_cfg = loaded.batch.clone();
        let palette = loaded.palette;
        let slideshow_secs = loaded.slideshow_secs;
        let checker = loaded.view_checker;
        let fullscreen_fit = loaded.view_fullscreen_fit;
        let view_recursive = loaded.view_recursive;
        let open_folder_recursive = loaded.open_folder_recursive;
        let open_folder_limit = loaded.open_folder_limit;
        let jpeg_scaled_first_paint = loaded.jpeg_scaled_first_paint;
        let show_histogram = loaded.plugins_wasm && loaded.plugins_histogram;
        let show_shake = loaded.plugins_wasm && loaded.plugins_shake;
        let show_tilt = loaded.plugins_wasm && loaded.plugins_tilt;
        let show_assess = loaded.plugins_wasm && loaded.plugins_assess;
        let show_brisque = loaded.plugins_wasm && loaded.plugins_brisque;
        let show_phone = loaded.plugins_wasm && loaded.plugins_phone;
        let show_colours = loaded.plugins_wasm && loaded.plugins_colours;
        let show_screenshot = loaded.plugins_wasm && loaded.plugins_screenshot;
        let show_xmp = loaded.plugins_xmp;
        let show_lut = loaded.plugins_wasm && loaded.plugins_lut;
        let show_peaking = loaded.plugins_wasm && loaded.plugins_peaking;
        let strip_detect = loaded.view_strip_detect;
        let view_remember = loaded.view_remember;
        let picker_path_line = loaded.ui_picker_path_line;
        let open_with = loaded.open_with.clone();
        let session_resume = loaded.session_resume;
        let session_remember = loaded.session_remember;
        let files_watch = loaded.files_watch;
        let session = if session_resume {
            blik_core::session::load()
        } else {
            Default::default()
        };
        let clipboard_image = loaded.clipboard_image.clone();
        let clipboard_text = loaded.clipboard_text.clone();
        let slideshow_loop = loaded.slideshow_loop;
        let collage_cfg = loaded.collage.clone();
        let slideshow_cfg = loaded.slideshow.clone();
        let slide_order = blik_core::slideshow::Order::new(
            slideshow_cfg.shuffle,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |d| d.as_nanos() as u64),
        );
        let info_fields = loaded.info_fields;
        let info_full_fields = loaded.info_full_fields.clone();
        let video_info_fields = loaded.video_info_fields.clone();
        let mouse_click_navigates = loaded.mouse_click_navigates;
        let (sort, sort_reverse) = (loaded.sort, loaded.sort_reverse);
        let mut tree_panel = tree::Panel::new(
            {
                let ctx = seed.ctx.clone();
                move || ctx.request_repaint()
            },
            loaded.tree_counts,
            loaded.tree_show_hidden,
            loaded.tree_width,
            verbose,
        );
        tree_panel.recent_max = loaded.tree_recent;
        // A view tile has no tree and is no folder of the recent list (T-208, D-260).
        if host == Host::Window {
            // A folder with no images shows the panel regardless: the tree is how the user leaves it.
            if loaded.tree_open_on_start || playlist.is_empty() {
                tree_panel.show(&cur_dir);
            }
            // The start folder is the most recent one (unless `[tree] recent = 0`).
            if let Some(e) = tree_panel.remember(&cur_dir) {
                eprintln!("blik: recent: {e}");
            }
        }
        // Wake the UI (a repaint) whenever a background decode lands - keeps idle CPU at ~0.
        let ctx = seed.ctx.clone();
        let wake_ctx = ctx.clone();
        let max_tex = seed.max_tex;
        let prefetch = Prefetcher::new(
            {
                let ctx = ctx.clone();
                move || ctx.request_repaint()
            },
            cache_bytes,
        );
        if verbose {
            // T-156: one line per decode that lands, read-ahead or the picture on screen; the bench counts
            // the read-ahead ones that finished before its peak-memory read (bench.py `open_ahead_done`)
            prefetch.set_on_landed(|l| {
                let unix_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                println!(
                    "blik: landed unix_ms={unix_ms} id={} center={} ok={} decode_ms={:.1}",
                    l.id,
                    u8::from(l.center),
                    u8::from(l.ok),
                    l.decode_ms
                );
            });
        }
        // The grid pool shares the same reactive wake (a repaint per landed thumbnail). Its width bounds peak
        // RSS (each worker holds a full-size decode); it comes from `[perf] thumb_workers` (default 6).
        let thumbs = Thumbnailer::new(move || ctx.request_repaint(), thumb_workers, thumb_cache);
        // T-124, D-186: a video's grid frame through libmpv in software, never its bytes
        #[cfg(feature = "video")]
        if plugins_video {
            thumbs.set_video(std::sync::Arc::new(move |p: &std::path::Path, px: u32| {
                video::grid_frame(p, px, verbose)
            }));
        }
        let targets_loaded = targets.clone();
        let app = App {
            playlist,
            prefetch,
            targets,
            last_undo: None,
            cull_armed: cull_arm_on_start,
            mouse_click_navigates,
            status: None,
            view: ViewState::default(),
            keymap,
            mode: if start_grid { Mode::Grid } else { Mode::Viewer },
            tex: None,
            tex_key: None,
            spreads: None,
            spread_tex: None,
            spread_tex_key: None,
            rtl: false,
            tiles: None,
            strip_intervals: Vec::new(),
            strip_prev: None,
            tile_rows_knob: tile_rows_knob(),
            tex_dims: (0, 0),
            tex_px: (0, 0),
            checker,
            checker_tex: None,
            filter: Filter::Auto,
            want_nearest: false,
            tex_nearest: false,
            fullscreen_fit,
            pre_fullscreen_mode: None,
            view_recursive,
            open_folder_recursive,
            open_folder_limit,
            jpeg_scaled_first_paint,
            show_histogram,
            strip_detect,
            strip_pending: true,
            strip_shown: false,
            view_memory: view_remember.then(blik_core::view::ViewMemory::default),
            view_of: None,
            drawn_said: None,
            view_area: (0.0, 0.0),
            #[cfg(feature = "wasm")]
            plugin_rt: None,
            #[cfg(feature = "wasm")]
            plugin_jobs: None,
            #[cfg(feature = "wasm")]
            histogram: None,
            show_shake,
            #[cfg(feature = "wasm")]
            shake: None,
            show_tilt,
            show_assess,
            show_brisque,
            show_phone,
            show_colours,
            show_screenshot,
            show_xmp,
            xmp: None,
            #[cfg(feature = "wasm")]
            tilt: None,
            #[cfg(feature = "wasm")]
            assess: None,
            #[cfg(feature = "wasm")]
            brisque: None,
            sharp_results: blik_core::sharpness::Results::default(),
            #[cfg(feature = "wasm")]
            sharp_pass: None,
            #[cfg(feature = "wasm")]
            keep_sharp_pending: false,
            sharp_state: blik_core::sharpness::PassState::None,
            sharp_base: None,
            list_filter: list_filter::FilterRun::default(),
            rated_min: 1,
            grid_stars,
            grid_stars_said: Vec::new(),
            grid_press_mods: egui::Modifiers::NONE,
            sort_by: SortBy::Sharp,
            cap_times: HashMap::new(),
            group_gap_s,
            group_starts: Vec::new(),
            grid_breaks_said: Vec::new(),
            cap_pass: None,
            cap_note: None,
            rename: None,
            rename_pattern,
            folder_pattern,
            genre_on,
            sharp_len: 0,
            sharp_workers: thumb_workers,
            #[cfg(feature = "wasm")]
            phone: None,
            #[cfg(feature = "wasm")]
            colours: None,
            #[cfg(feature = "wasm")]
            screenshot: None,
            show_lut,
            #[cfg(feature = "wasm")]
            luts: None,
            #[cfg(feature = "wasm")]
            lut_on: None,
            #[cfg(feature = "wasm")]
            tex_lut: None,
            show_peaking,
            #[cfg(feature = "wasm")]
            peaking_on: false,
            #[cfg(feature = "wasm")]
            tex_peaking: false,
            picker_path_line,
            session,
            session_resume,
            session_remember,
            cur_recursive: false,
            folder_watch: None,
            files_watch,
            wake_ctx,
            book_return: None,
            open_with,
            open_menu: None,
            watch: None,
            png_copy: None,
            png_backs: Vec::new(),
            clipboard_image,
            clipboard_text,
            clipboard_rx: None,
            anim_base: Instant::now(),
            anim_offset_ms: 0,
            playing: true,
            slideshow: false,
            slideshow_secs,
            slideshow_loop,
            slideshow_cfg,
            slide_order,
            slide_timer: blik_core::slideshow::Timer::new(Instant::now()),
            hover_held: false,
            fade: None,
            last_draw: Vec::new(),
            title_text: String::new(),
            forced_title: None,
            paused: false,
            loop_hold: false,
            slideshow_quiet: false,
            osd_text: None,
            osd_overlays: BTreeMap::new(),
            #[cfg(feature = "ipc")]
            ipc: None,
            videos_on: cfg!(feature = "video") && plugins_video,
            #[cfg(feature = "video")]
            video_at_end,
            #[cfg(feature = "video")]
            single_ui,
            #[cfg(feature = "video")]
            single_ui_named,
            #[cfg(feature = "video")]
            vid_strip: single_strip::VideoStrip::default(),
            controlled: false,
            #[cfg(feature = "video")]
            grid_slideshow,
            #[cfg(feature = "video")]
            grid_shows: video::GridShows::default(),
            #[cfg(feature = "video")]
            video_tiles: None,
            #[cfg(feature = "video")]
            tiles_cfg,
            #[cfg(feature = "video")]
            video_setup,
            #[cfg(feature = "video")]
            video: None,
            #[cfg(feature = "video")]
            mpv_cfg: video::MpvConfig::default(),
            #[cfg(feature = "video")]
            tiles_flags: video_tiles::OwnFlags::default(),
            #[cfg(feature = "video")]
            tile_starter: None,
            #[cfg(feature = "video")]
            clip_picks_out: None,
            #[cfg(feature = "video")]
            video_err: None,
            #[cfg(feature = "video")]
            edl_refused: None,
            #[cfg(feature = "video")]
            video_tex: None,
            #[cfg(feature = "video")]
            video_text_said: false,
            #[cfg(feature = "video")]
            video_area: None,
            #[cfg(feature = "video")]
            video_hint_shown: false,
            #[cfg(feature = "video")]
            video_hint_once,
            #[cfg(feature = "video")]
            help_video: false,
            #[cfg(feature = "video")]
            video_fs_win: None,
            #[cfg(feature = "video")]
            video_fs_heard: None,
            #[cfg(feature = "video")]
            video_left_held: None,
            compare: None,
            compare_split: blik_core::compare::Split::SideBySide,
            ref_tex: None,
            pin_tex: Vec::new(),
            ref_tex_key: None,
            compare_blink: None,
            compare_facts: Vec::new(),
            collage: None,
            collage_cfg,
            cell_tex: HashMap::new(),
            collage_printed: String::new(),
            repaint_tally: RepaintTally::new(Instant::now()),
            show_info: false,
            info_fields,
            info_full: false,
            info_full_fields,
            info_facts: None,
            info_facts_rx: None,
            info_said: None,
            colour_said: None,
            video_info_fields,
            #[cfg(feature = "video")]
            video_info: None,
            verbose,
            verbose_id: None,
            alerted_fail: None,
            fail: notice::FailUi::default(),
            zoom_limits: blik_core::view::ZoomLimits::default(),
            zoom_band: None,
            wheel_touch: false,
            key_held: false,
            waits: waits::Waits::default(),
            empty_said: None,
            verbose_full_id: None,
            want_pending: true,
            started,
            first_paint_done: false,
            first_frame_done: false,
            ev_shown: None,
            shown_ask: None,
            shown_queue: Vec::new(),
            picture_strip_on: loaded.view_picture_strip,
            strip_height: loaded.view_strip_height as f32,
            strip_neighbour_preview: loaded.view_strip_neighbour_preview,
            pic_strip: picture_strip::PictureStrip::default(),
            list_end: None,
            list_end_goes: loaded.view_list_end,
            folder_list: None,
            presses: 0,
            key_now: None,
            loupe: None,
            loupe_allowed: loaded.view_loupe,
            loupe_said: None,
            loupe_full: None,
            held_keys: held_keys::HeldKeys::default(),
            quit_at: None,
            ev_first_shown: false,
            max_tex,
            cache_bytes,
            prefetch_radius: 0,
            limits: Limits::default(),
            cur_bytes: 0,
            thumbs,
            grid_scroll_y: 0.0,
            grid_tex: HashMap::new(),
            book_pages: HashMap::new(),
            grid_cols: 0,
            grid_vis_rows: 1,
            grid_scroll_to_cursor: false,
            grid_zoom: grid::Zoom::new(grid_cell),
            cur_dir,
            sort,
            sort_reverse,
            companions,
            rotate_keeps_mtime,
            jpeg_lossy_fallback,
            jpeg_fallback_quality,
            crop_aspects,
            undo_policy,
            history: {
                let mut h = History::new(undo_depth, undo_policy.memory_cap_bytes);
                if let Some(rec) = edit_undo::load() {
                    h.push(Action::Edit(rec));
                }
                h
            },
            pending_lossy: None,
            crop: None,
            palette,
            tree: tree_panel,
            targets_loaded,
            exit_dialog: false,
            batch_cfg,
            export: None,
            bulk: None,
            bulk_prompt: None,
            fix_confirm: None,
            cull: None,
            edit_run: None,
            quit_after_work: false,
            signalled: false,
            frame_start: Instant::now(),
            frame_prev_start: None,
            convert_chooser: false,
            #[cfg(feature = "video")]
            video_chooser: false,
            #[cfg(feature = "video")]
            video_tool: None,
            #[cfg(feature = "video")]
            sheet_theme: loaded.sheet.resolve(None, None, None),
            shrink_prompt: None,
            help: None,
            stats_plate: None,
            palette_box: None,
            palette_recent: Vec::new(),
            colors_over: loaded.colors_over.clone(),
            themes_dir: loaded.themes_dir.clone(),
            help_said: false,
            help_frames: 0,
            quit_confirmed: false,
            chrome: ui_chrome,
            menu_bar_shown: false,
            icons_pass: None,
            chrome_logged: None,
            key_text,
            #[cfg(feature = "video")]
            tile_key_text,
            #[cfg(feature = "video")]
            ctl_buttons: Vec::new(),
            #[cfg(feature = "video")]
            ctl_off: Default::default(),
            #[cfg(feature = "video")]
            ctl_answers: video_tiles::Answers::default(),
            #[cfg(all(feature = "video", feature = "ipc"))]
            ctl_outer: Vec::new(),
            first_run: false,
            first_run_pick: blik_core::chrome::Chrome::Minimal,
            status_alert: false,
            status_alert_shown: false,
            status_sticky: false,
            status_shown: None,
            status_since: Instant::now(),
            dialog: None,
            save_rx: None,
            last_open_dir: None,
            last_save_dir: None,
            host,
            fed_chords: Vec::new(),
            tile_focused: false,
            tile_quit: false,
            #[cfg(feature = "video")]
            view_seed: None,
            #[cfg(feature = "video")]
            tile_mute_set: None,
            #[cfg(feature = "video")]
            tile_own_mute: video::OwnMute::default(),
            #[cfg(feature = "video")]
            view_muted: false,
            #[cfg(feature = "video")]
            cell_cores: collage_video::CellCores::default(),
            #[cfg(feature = "video")]
            fill_held: None,
        };
        // No refocus here: the first frame does it once the window's size is known (`want_pending`).
        app
    }

    /// Quit, unless a target slot changed this session and the user has not yet said what to do with it:
    /// then the Save / Forget / Stay prompt opens instead (DESIGN sec 5 Cull: runtime targets persist in
    /// the state file only on request).
    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.wait_before_quit() {
            return;
        }
        // a view tile closes without the targets prompt: the window's own quit asks it (T-208); a
        // signal quits without it too, as mpv does (T-204)
        if self.targets != self.targets_loaded
            && !self.exit_dialog
            && self.host == Host::Window
            && !self.signalled
        {
            self.exit_dialog = true;
        } else {
            self.quit_now(ctx);
        }
    }

    /// A cull op or a write-back still running: quitting now would cut a copy in half, so blik
    /// closes when it lands instead (`poll_cull`, `poll_edit`).
    fn wait_before_quit(&mut self) -> bool {
        if self.cull.is_none() && self.edit_run.is_none() {
            return false;
        }
        self.quit_after_work = true;
        self.alert("blik closes when the running file operation ends".to_string());
        true
    }

    /// The shown video's `i` lines, made again at most once a second (D-274); `--verbose` prints them
    /// when they change, for the headless check.
    #[cfg(feature = "video")]
    fn video_info_lines(&mut self) -> Vec<String> {
        if let Some((at, lines)) = &self.video_info {
            if at.elapsed() < Duration::from_secs(1) {
                return lines.clone();
            }
        }
        let Some(v) = self.video.as_ref() else {
            return Vec::new();
        };
        let info = v.info();
        let get = |name: &str| {
            video::INFO_PROPS
                .iter()
                .position(|p| *p == name)
                .and_then(|i| info[i].clone())
        };
        let src = self.playlist.current().map(|it| it.source.clone());
        let meta = src
            .as_ref()
            .and_then(|s| s.path())
            .and_then(|p| std::fs::metadata(p).ok());
        let position = self.position_text();
        let own = |f: blik_core::VideoInfoField| {
            use blik_core::VideoInfoField as F;
            match f {
                F::Name => src.as_ref().map(|s| s.label()),
                F::Index => Some(position.clone()),
                F::Size => meta.as_ref().map(|m| units::bytes(m.len())),
                F::MTime => meta
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .map(fmt_mtime_utc),
                _ => None,
            }
        };
        let ext = src.as_ref().and_then(Source::ext);
        let lines = video_info_text(
            &self.video_info_fields,
            &get,
            &own,
            (v.time_pos(), v.duration()),
            ext.as_deref(),
        );
        if self.verbose && self.video_info.as_ref().is_none_or(|(_, l)| *l != lines) {
            println!("blik: video info: {}", lines.join(" | "));
        }
        self.video_info = Some((Instant::now(), lines.clone()));
        lines
    }

    /// SIGTERM, SIGINT or SIGHUP (T-204): quit as q does, so every libmpv core shuts down and its
    /// scripts' `shutdown` runs; a running file operation still lands first (`wait_before_quit`).
    fn signal_quit(&mut self, sig: i32, ctx: &egui::Context) {
        if self.verbose {
            println!("blik: {}: quitting as q does", signals::name(sig));
        }
        self.signalled = true;
        self.exit_dialog = false;
        self.request_quit(ctx);
    }

    /// The landing of a cull op or a write-back: quit if q came meanwhile.
    fn quit_if_asked(&mut self, ctx: &egui::Context) {
        if self.quit_after_work && self.cull.is_none() && self.edit_run.is_none() {
            self.quit_after_work = false;
            self.request_quit(ctx);
        }
    }

    /// T-049, D-107: a cull op or a write-back on its worker owns the files it touches and the list
    /// it was planned on until it lands, so anything else that writes files or replaces the list is
    /// refused meanwhile (said in the status line). Viewing, riffling, zoom and the grid stay live.
    fn disk_busy(&mut self) -> bool {
        if matches!(self.rename, Some(rename::RenameRun::Working(_))) {
            self.alert("still renaming ... - wait for it to finish".to_string());
            return true;
        }
        let text = match (&self.cull, &self.edit_run) {
            (Some(r), _) => format!(
                "still {} {}/{} ... - wait for it to finish",
                r.verb, r.done, r.total
            ),
            (None, Some(_)) => "still writing the edit ... - wait for it to finish".to_string(),
            (None, None) => return false,
        };
        self.alert(text);
        true
    }

    /// The reverse (D-107): a bulk write or an export is reading the files a cull would move away.
    fn batch_busy(&mut self) -> bool {
        let text = if self.bulk.is_some() {
            "a bulk rotate / flip is still running"
        } else if self.export.is_some() {
            "an export is still running"
        } else {
            return false;
        };
        self.alert(text.to_string());
        true
    }

    fn quit_now(&mut self, ctx: &egui::Context) {
        // a view tile's quit closes the tile, never the window (T-208, D-260)
        if self.host != Host::Window {
            self.tile_quit = true;
            ctx.request_repaint();
            return;
        }
        self.quit_confirmed = true;
        self.quit_at.get_or_insert_with(Instant::now);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// D-328: the close of every video core this window holds begun (the viewer's, the collage's
    /// cells, the tiles and their view tiles), so their waits for a stuck core overlap.
    #[cfg(feature = "video")]
    pub(crate) fn begin_video_closes(&mut self) {
        if let Some(v) = self.video.as_mut() {
            v.begin_close();
        }
        self.cell_cores.begin_closes();
        self.tiles_begin_closes();
    }

    /// A view tile's end (T-208): its video's core and its socket go (`shutdown` to its clients), as
    /// the window's do at its exit.
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    pub(crate) fn view_close(&mut self) {
        #[cfg(feature = "video")]
        self.begin_video_closes();
        #[cfg(feature = "video")]
        if let Some(v) = self.video.as_mut() {
            v.close("view tile");
        }
        #[cfg(feature = "video")]
        self.cell_cores.close_all(self.verbose);
        #[cfg(feature = "ipc")]
        if let Some(st) = self.ipc.take() {
            st.server.shutdown(Duration::from_millis(100));
        }
    }

    /// A prompt with a text field is up (egui's widget focus is its).
    fn prompt_open(&self) -> bool {
        self.tree.prompt_open()
            || self.shrink_prompt.is_some()
            || self.dialog.is_some()
            || self.palette_box.is_some()
            || self.strip_types()
    }

    /// A list of the video's strip takes letters (T-496).
    fn strip_types(&self) -> bool {
        #[cfg(feature = "video")]
        return self.strip_list_typed();
        #[cfg(not(feature = "video"))]
        false
    }

    /// A prompt, picker, chooser or the help is up and takes every key (the key loop's gate): a view
    /// tile then gets every key, the tiles' own included (T-208).
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    pub(crate) fn owns_keys(&self) -> bool {
        #[cfg(feature = "video")]
        if self.strip_list_open() {
            return true;
        }
        self.prompt_open()
            || self.exit_dialog
            || self.crop.is_some()
            || self.convert_chooser
            || self.video_chooser_up()
            || self.open_menu.is_some()
            || self.bulk_prompt.is_some()
            || self.help.is_some()
            || self.first_run
            || self.tree.recent_open()
            || self.rename_waits()
            || self.fix_confirm.is_some()
            || self.failure_up()
    }

    /// The slideshow waits for a video cell's one full play (T-209, D-262); never without videos.
    fn collage_videos_wait(&self) -> bool {
        #[cfg(feature = "video")]
        return self.collage_videos_hold();
        #[cfg(not(feature = "video"))]
        false
    }

    /// A view tile's sound under `tile_sound = "focused"` (T-208): set on its video's core when it
    /// changes, and again on a new core; a tile's own `m` holds across focus moves (T-223, D-269).
    #[cfg(feature = "video")]
    pub(crate) fn tile_mute(&mut self, mute: bool) {
        // the collage's cells follow it (T-209), with or without a viewer core
        self.view_muted = mute;
        let Some(v) = self.video.as_ref() else {
            return;
        };
        if self.tile_mute_set == Some(mute) {
            if !mute {
                self.tile_own_mute.follow(v.muted());
            }
            return;
        }
        let m = self.tile_own_mute.set(!mute);
        v.set_soon("mute", if m { "yes" } else { "no" });
        self.tile_mute_set = Some(mute);
    }

    /// Another tile fills the tiles window (T-363, D-276): this view tile's video, slideshow and
    /// collage cells pause (its video muted too when `mute`, `tile_sound = "all"`); what each had is
    /// kept for `fill_release`. A second hold keeps the first's state.
    #[cfg(feature = "video")]
    pub(crate) fn fill_hold(&mut self, mute: bool) {
        if self.fill_held.is_some() {
            return;
        }
        let (video_paused, video_muted) = match self.video.as_ref() {
            Some(v) => {
                let paused = v.paused() == Some(true);
                let muted = mute.then(|| v.muted() == Some(true));
                v.set_soon("pause", "yes");
                if mute {
                    v.set_soon("mute", "yes");
                }
                (Some(paused), muted)
            }
            None => (None, None),
        };
        let slideshow = std::mem::replace(&mut self.slideshow, false);
        let cells = self.cell_cores.hold();
        if self.verbose {
            println!(
                "blik: view held video {} slideshow {slideshow} cells {}",
                video_paused.is_some(),
                cells.len()
            );
        }
        self.fill_held = Some(ViewHeld {
            video_paused,
            video_muted,
            slideshow,
            cells,
        });
    }

    /// The fill ended (T-363): each part `fill_hold` held gets its own state back; the slideshow's
    /// interval starts again.
    #[cfg(feature = "video")]
    pub(crate) fn fill_release(&mut self) {
        let Some(held) = self.fill_held.take() else {
            return;
        };
        if let Some(v) = self.video.as_ref() {
            if held.video_paused == Some(false) {
                v.set_soon("pause", "no");
            }
            if let Some(m) = held.video_muted {
                v.set_soon("mute", if m { "yes" } else { "no" });
            }
        }
        if held.slideshow {
            self.slideshow = true;
            self.slide_timer.restart(Instant::now());
        }
        self.cell_cores.release(&held.cells);
    }

    /// T-364 (D-358): this view tile plays: its video not paused, or its slideshow on; under a fill,
    /// by what the fill gives back.
    #[cfg(feature = "video")]
    pub(crate) fn view_playing(&self) -> bool {
        if let Some(h) = self.fill_held.as_ref() {
            return h.video_paused == Some(false) || h.slideshow;
        }
        self.video
            .as_ref()
            .is_some_and(|v| v.paused() == Some(false))
            || self.slideshow
    }

    /// T-364 (D-358): the tiles bar's pause / play every tile, on this view tile: its video, else its
    /// slideshow (a picture list plays as a slideshow); under a fill, what the fill gives back. Its
    /// collage's video cells are left as they are.
    #[cfg(feature = "video")]
    pub(crate) fn view_pause(&mut self, pause: bool) {
        if let Some(h) = self.fill_held.as_mut() {
            if h.video_paused.is_some() {
                h.video_paused = Some(pause);
            } else {
                h.slideshow = !pause;
            }
            return;
        }
        if let Some(v) = self.video.as_ref() {
            v.set_soon("pause", if pause { "yes" } else { "no" });
            return;
        }
        if self.slideshow == pause {
            self.slideshow_quiet = false;
            self.slideshow = !pause;
            self.slide_timer.restart(Instant::now());
        }
    }

    /// A modal's or picker's egui id: the window's plain name, a view tile's salted with its number, so
    /// two tiles' prompts never share egui's memory (T-208).
    fn ui_id(&self, name: &'static str) -> egui::Id {
        match self.host {
            Host::Window => egui::Id::unique(name),
            Host::Tile(n) => egui::Id::unique(name).with(n),
        }
    }

    /// The exit prompt's "save": write the state file, then quit; on failure stay open and say why.
    fn save_targets_and_quit(&mut self, ctx: &egui::Context) {
        match blik_core::config::save_targets_state(&self.targets) {
            Ok(path) => {
                if self.verbose {
                    println!("blik: saved targets to {}", path.display());
                }
                self.quit_now(ctx);
            }
            Err(e) => {
                self.alert(format!("cannot save targets: {e}"));
                self.exit_dialog = false;
            }
        }
    }

    /// Open `dir` from the tree / the recent picker: load it, reveal it in the tree, remember it.
    fn open_folder(&mut self, dir: PathBuf, recursive: bool) {
        if self.disk_busy() {
            return;
        }
        self.load_dir(dir.clone(), recursive);
        self.tree.reveal(&dir);
        if let Some(e) = self.tree.remember(&dir) {
            self.alert(format!("recent: {e}"));
        }
    }

    /// F5 (T-459): the shown picture from the disk again, its cached decode and thumbnail dropped.
    fn reload_shown(&mut self) {
        let Some((id, video, name)) = self
            .playlist
            .current()
            .map(|it| (it.id, video_path(&it.source).is_some(), it.source.label()))
        else {
            self.alert("reload: no picture here");
            return;
        };
        if video {
            self.alert("reload: a picture only, a video reads its file as it plays");
            return;
        }
        self.after_disk_edit(id);
        (self.alerted_fail, self.verbose_id) = (None, None);
        (self.info_facts, self.xmp) = (None, None);
        self.status = Some(format!("read again: {name}"));
        if self.verbose {
            println!("blik: reload {name}");
        }
    }

    /// ctrl+c / ctrl+shift+c (T-008, D-081): pipe the shown file (or its path) into the clipboard
    /// command; how it ended lands in the status line once the helper thread reports.
    fn copy_to_clipboard(&mut self, image: bool) {
        let Some(path) = self
            .playlist
            .current()
            .and_then(|it| it.source.path())
            .map(Path::to_path_buf)
        else {
            self.alert("nothing to copy".to_string());
            return;
        };
        if image {
            self.copy_out(Copied::File(path));
        } else {
            let text = path.display().to_string();
            let done = format!("copied the path {text}");
            self.copy_out(Copied::Words { text, done });
        }
    }

    /// Pipe a file or words into the clipboard command, on its helper thread. The read runs there too
    /// (T-049): a big file on a slow card must not stall the window.
    fn copy_out(&mut self, what: Copied) {
        let template = match &what {
            Copied::File(_) => self.clipboard_image.clone(),
            Copied::Words { .. } => self.clipboard_text.clone(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let copy = || -> Result<String, String> {
                let (argv, bytes, done) = match what {
                    Copied::File(path) => {
                        let bytes = std::fs::read(&path)
                            .map_err(|e| format!("read {}: {e}", path.display()))?;
                        let mime = blik_core::clipboard::mime_of(&bytes);
                        let done = format!(
                            "copied {} ({mime}, {}) to the clipboard",
                            path.file_name().unwrap_or_default().to_string_lossy(),
                            units::bytes(bytes.len() as u64)
                        );
                        (blik_core::clipboard::argv(&template, mime), bytes, done)
                    }
                    Copied::Words { text, done } => (template, text.into_bytes(), done),
                };
                match blik_core::clipboard::copy(&argv, bytes)?.recv() {
                    Ok(result) => result.map(|()| done),
                    Err(_) => Err("the clipboard helper stopped".to_string()),
                }
            };
            blik_core::besteffort::send(&tx, copy());
        });
        self.clipboard_rx = Some(rx);
        self.status = Some("copying to the clipboard ...".to_string());
    }

    /// Files or folders dropped onto the window from outside (T-011, D-084): opened as the command
    /// line opens them - one file = its folder positioned at it, one folder = the folder (with
    /// `[view] recursive`), several = exactly that set.
    fn open_dropped(&mut self, paths: Vec<PathBuf>) {
        if self.disk_busy() {
            return;
        }
        match paths.as_slice() {
            [] => {}
            [p] if p.is_dir() => self.open_folder(p.clone(), self.view_recursive),
            // Open (ctrl+o) on a comic book opens it as Enter does (T-182, D-237).
            [p] if p.is_file() && blik_core::archive::is_book_name(p) => self.open_book(p.clone()),
            [p] if p.is_file() => {
                let dir = p
                    .parent()
                    .filter(|d| !d.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new("."))
                    .to_path_buf();
                self.open_folder(dir, false);
                let at = self
                    .playlist
                    .items()
                    .iter()
                    .position(|it| it.source.path() == Some(p.as_path()));
                match at {
                    Some(i) => {
                        self.playlist.go(i);
                        self.on_current_changed();
                    }
                    None => self.alert(format!("not an image blik opens: {}", p.display())),
                }
            }
            many => match resolve_sources(many, false, self.view_recursive) {
                Ok((files, start)) => {
                    let n = files.len();
                    self.playlist
                        .replace(files.into_iter().map(Source::File), start);
                    self.forget_list();
                    self.status = Some(format!("{n} dropped images"));
                    self.on_current_changed();
                }
                Err(e) => self.alert(e),
            },
        }
    }

    /// Images dropped on a tree folder: move (or copy, shift held) them there through the same cull
    /// code as the digit keys, then re-read the folders whose contents changed. Not gated by the cull
    /// arm-lock: a drag onto a folder is a deliberate gesture; the lock guards accidental digit presses.
    fn drop_onto(&mut self, dir: &Path, ids: &[ItemId], copy: bool, ctx: &egui::Context) {
        if self.disk_busy() || self.batch_busy() {
            return;
        }
        let job = cull::plan_send(
            &self.playlist,
            ids,
            dir,
            copy,
            "dropped, u to undo",
            &self.companions,
        );
        let after = CullAfter::Drop {
            dir: dir.to_path_buf(),
            n: ids.len(),
        };
        self.run_cull(job, after, ctx);
    }

    /// Run a planned cull op on a worker (T-049, D-107); `Err` (nothing to do on disk: "no
    /// image", an unset slot) is said at once.
    fn run_cull(
        &mut self,
        job: Result<cull::CullJob, cull::Outcome>,
        after: CullAfter,
        ctx: &egui::Context,
    ) {
        let job = match job {
            Ok(job) => job,
            Err(o) => {
                self.apply_outcome(o);
                return;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let (verb, total) = (job.verb(), job.len());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tick = || {
                blik_core::besteffort::send(&tx, CullMsg::Progress);
                ctx.request_repaint();
            };
            let done = job.run(&tick);
            blik_core::besteffort::send(&tx, CullMsg::Finished(Box::new(done)));
            ctx.request_repaint();
        });
        self.status = Some(format!("{verb} 0/{total} ..."));
        self.cull = Some(CullRun {
            rx,
            verb,
            total,
            done: 0,
            after,
            started: Instant::now(),
            longest_frame: Duration::ZERO,
        });
    }

    /// Drain the cull worker: progress into the status line; at the end the result lands in the list
    /// and the history.
    fn poll_cull(&mut self, ctx: &egui::Context) {
        let Some(mut run) = self.cull.take() else {
            return;
        };
        run.longest_frame = run.longest_frame.max(self.frame_start.elapsed());
        loop {
            match run.rx.try_recv() {
                Ok(CullMsg::Progress) => {
                    run.done += 1;
                    self.status = Some(format!("{} {}/{} ...", run.verb, run.done, run.total));
                }
                Ok(CullMsg::Finished(done)) => {
                    if self.verbose {
                        println!(
                            "blik: cull {} {}: {:.0} ms, longest frame {:.1} ms",
                            run.verb,
                            run.total,
                            run.started.elapsed().as_secs_f64() * 1000.0,
                            run.longest_frame.as_secs_f64() * 1000.0
                        );
                    }
                    self.land_cull(*done, run.after);
                    self.quit_if_asked(ctx);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert(format!(
                        "the {} worker stopped - reopen the folder, the list may name files it moved",
                        run.verb
                    ));
                    self.quit_if_asked(ctx);
                    return;
                }
            }
        }
        self.cull = Some(run);
    }

    fn land_cull(&mut self, done: cull::CullDone, after: CullAfter) {
        let (mut o, redo) = cull::apply(&mut self.playlist, &mut self.last_undo, done);
        match after {
            CullAfter::Act => self.apply_outcome(o),
            CullAfter::Drop { dir, n } => {
                if self.verbose {
                    println!("blik: drop {n} -> {}: {}", dir.display(), o.status);
                }
                self.apply_outcome(o);
                self.tree.refresh_dir(&dir);
                let cur = self.cur_dir.clone();
                self.tree.refresh_dir(&cur);
            }
            CullAfter::Undo { attached } => {
                // What did not come back stays on top (`u` retries it), not as a new action.
                if let Some(failed) = self.last_undo.take() {
                    self.history
                        .push_back_failed(Action::Cull(failed), attached);
                }
                if let Some(r) = redo {
                    self.history.push_redo(Redo::Cull(r));
                }
                if !attached {
                    o.status = format!("{}  (back on disk - not in this folder)", o.status);
                }
                self.apply_outcome(o);
            }
            CullAfter::Redo => {
                let mut status = o.status.clone();
                if let Some(op) = self.last_undo.take() {
                    if let Some(note) = self.history.push_keep_redo(Action::Cull(op)) {
                        status = format!("{status}  ({note})");
                    }
                }
                self.apply_outcome(cull::Outcome { status, ..o });
            }
        }
    }

    /// Set cull target slot `n` (1..=9) to `dir` at runtime (a tree digit or the row menu).
    fn set_target(&mut self, n: u8, dir: PathBuf) {
        let n = n.clamp(1, 9);
        self.status = Some(format!("target {n} = {}", dir.display()));
        self.targets[(n - 1) as usize] = Some(dir);
    }

    /// The Save / Forget / Stay modal (keys s / f / Escape, or the buttons).
    fn show_exit_dialog(&mut self, ctx: &egui::Context) {
        if !self.exit_dialog {
            return;
        }
        let mut save = false;
        let mut forget = false;
        let mut stay = false;
        let targets = self.targets.clone();
        let modal = style::modal(ctx, self.ui_id("exit_prompt"), |ui| {
            ui.heading("Cull targets changed this session");
            for (i, t) in targets.iter().enumerate() {
                if let Some(p) = t {
                    ui.monospace(format!("{} = {}", i + 1, p.display()));
                }
            }
            ui.label("s = save to the state file    f = forget    Esc = stay");
            ui.horizontal(|ui| {
                save |= ui.button("Save").clicked();
                forget |= ui.button("Forget").clicked();
                stay |= ui.button("Stay").clicked();
            });
        });
        if save {
            self.save_targets_and_quit(ctx);
        } else if forget {
            self.quit_now(ctx);
        } else if stay || modal.should_close() {
            self.exit_dialog = false;
        }
    }

    /// Load another folder (the tree's Enter / click, v0.5): scan + sort it, swap the list in with fresh
    /// ids, drop every id-keyed cache (prefetch, thumbs, grid textures, the viewer texture) and the undo
    /// record (a restore into a different list would desync it, R-8), then show the first image. The
    /// mode stays (grid stays grid). An empty folder is a legal state: the canvas says so. `recursive`
    /// takes the subfolders too (the tree's shift+Enter).
    fn load_dir(&mut self, dir: PathBuf, recursive: bool) {
        self.load_dir_at(dir, recursive, None);
    }

    /// `load_dir` on the folder's first file (`Some(true)`), its last (`Some(false)`), or the one last
    /// shown there.
    fn load_dir_at(&mut self, dir: PathBuf, recursive: bool, first: Option<bool>) {
        // Remember the folder being left (T-012), then return to the file last shown in the new one.
        self.note_session();
        let t = Instant::now();
        let mut files = scan_dir_with(&dir, recursive);
        sort_paths(&mut files, self.sort, self.sort_reverse);
        let n = files.len();
        let scan_ms = t.elapsed().as_secs_f64() * 1000.0;
        let start = match first {
            Some(true) => 0,
            Some(false) => n.saturating_sub(1),
            None => self
                .session
                .cursor_for(&dir)
                .and_then(|rel| files.iter().position(|f| *f == dir.join(rel)))
                .unwrap_or(0),
        };
        self.playlist
            .replace(files.into_iter().map(Source::File), start);
        self.forget_list();
        self.status = Some(format!(
            "{}: {n} image{}{}",
            dir.display(),
            if n == 1 { "" } else { "s" },
            if recursive { " (recursive)" } else { "" }
        ));
        if self.verbose {
            println!(
                "blik: load_dir {} ({n} images, recursive={recursive}, scan {scan_ms:.1} ms)",
                dir.display()
            );
        }
        self.cur_dir = dir;
        self.cur_recursive = recursive;
        if let Some(why) = self.start_watch() {
            if let Some(s) = &mut self.status {
                s.push_str(&format!(" ({why})"));
            }
        }
        self.on_current_changed();
    }

    /// A new list replaced the old one: drop every id-keyed cache (prefetch, thumbs, grid textures, the
    /// viewer texture) and the way back out of a book. The history stays (files can still go back on
    /// disk), detached from this new list.
    fn forget_list(&mut self) {
        self.prefetch.clear();
        self.thumbs.clear();
        self.grid_tex.clear();
        self.book_pages.clear();
        self.loupe_full = None;
        self.tex = None;
        self.tiles = None;
        self.tex_key = None;
        self.title_text.clear();
        self.history.detach_all();
        self.grid_scroll_y = 0.0;
        self.grid_scroll_to_cursor = true;
        self.book_return = None;
        self.rtl = false;
        #[cfg(feature = "video")]
        {
            self.video_hint_shown = false; // once per list (D-245)
        }
        // T-164: the pass and the order belong to the list; the numbers stay for the session
        #[cfg(feature = "wasm")]
        {
            self.sharp_pass = None;
            self.keep_sharp_pending = false;
        }
        self.sharp_state = blik_core::sharpness::PassState::None;
        self.sharp_base = None;
        self.sort_by = SortBy::Sharp;
        // T-327: the capture times belong to the list too, and T-328's groups with them
        self.cap_pass = None;
        self.cap_times.clear();
        self.group_starts.clear();
        self.cap_note = None;
        // T-200: a new list starts unfiltered; the hidden items named the old one
        self.list_filter = list_filter::FilterRun::default();
        // T-227: a plan waiting for Enter belonged to the list that was shown
        if self.rename_waits() {
            self.rename = None;
        }
        // T-337: so did a fix verb's confirm line
        self.fix_confirm = None;
    }

    /// Open a comic book from a folder's list, the Open dialog or the start (T-182, D-237): its pages
    /// replace the list, the mode stays. alt+Up goes back to the list the book sat in (recursive as it
    /// was), else to the book's own folder. A book blik cannot read leaves the list as it was.
    fn open_book(&mut self, book: PathBuf) {
        if self.disk_busy() {
            return;
        }
        let book = std::path::absolute(&book).unwrap_or(book);
        let (pages, order) = match book_sources(&book) {
            Ok(got) => got,
            Err(e) => {
                if self.verbose {
                    println!("blik: open_book refused: {e}");
                }
                self.alert(e);
                return;
            }
        };
        let parent = book
            .parent()
            .map(absolute_dir)
            .unwrap_or_else(|| absolute_dir(Path::new(".")));
        let listed = self
            .playlist
            .items()
            .iter()
            .any(|it| it.source.path() == Some(book.as_path()));
        let back = if listed && self.book_return.is_none() {
            BookReturn {
                dir: self.cur_dir.clone(),
                recursive: self.cur_recursive,
                book: book.clone(),
            }
        } else {
            BookReturn {
                dir: parent.clone(),
                recursive: false,
                book: book.clone(),
            }
        };
        // The folder at the book first, so a quit inside the book resumes at it (T-012).
        self.note_session();
        let n = pages.len();
        self.playlist.replace(pages, 0);
        self.forget_list();
        self.book_return = Some(back);
        if self.verbose {
            println!("blik: open_book {} ({n} pages)", book.display());
        }
        self.book_opened(&book, n, order);
        self.cur_dir = parent;
        self.cur_recursive = false;
        self.on_current_changed();
    }

    /// Whether the picture under the cursor is not on screen yet (D-240): neither its texture nor
    /// its error line is up.
    fn picture_pending(&self) -> bool {
        self.playlist.current_id().is_some_and(|id| {
            self.tex_key.map(|(k, _, _)| k) != Some(id) && self.prefetch.error(id).is_none()
        })
    }

    /// The line when a book opens (T-189, D-239): its pages and the key back to its folder.
    fn book_opened(&mut self, book: &Path, n: usize, order: Result<bool, String>) {
        // T-181 (D-242): the book's own reading order; a damaged ComicInfo.xml reads left to right
        self.rtl = match order {
            Ok(rtl) => rtl,
            Err(why) => {
                if self.verbose {
                    println!("blik: book ComicInfo.xml: {why}; left to right");
                }
                false
            }
        };
        let key = self.key_text.get(Command::LeaveBook.name());
        let line = opened_book_line(&file_name_of(book), n, self.rtl, key.map(String::as_str));
        if self.verbose {
            println!("blik: book opened {line}");
        }
        self.status = Some(line);
    }

    /// alt+Up (T-182, D-237): leave the book for its folder's list, the cursor on the book.
    fn leave_book(&mut self) {
        if self.disk_busy() {
            return;
        }
        let Some(back) = self.book_return.take() else {
            if self.verbose {
                println!("blik: leave_book: not inside a comic book");
            }
            self.alert("not inside a comic book");
            return;
        };
        self.load_dir(back.dir, back.recursive);
        let at = self
            .playlist
            .items()
            .iter()
            .position(|it| it.source.path() == Some(back.book.as_path()));
        match at {
            Some(i) => {
                self.playlist.go(i);
                self.on_current_changed();
                if self.verbose {
                    println!(
                        "blik: leave_book at {} ({}/{})",
                        back.book.display(),
                        i + 1,
                        self.playlist.len()
                    );
                }
            }
            None => self.alert(format!(
                "{} is no longer in {}",
                file_name_of(&back.book),
                self.cur_dir.display()
            )),
        }
    }

    /// Remember where the viewer is (T-012, D-088): the shown file becomes the newest place and its
    /// folder's cursor, written to the state file at once. Nothing shown, or `resume = false` = no-op.
    fn note_session(&mut self) {
        if !self.session_resume {
            return;
        }
        let Some(path) = self.playlist.current().and_then(|it| it.source.path()) else {
            return;
        };
        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let Some(spot) = blik_core::session::Spot::of(&self.cur_dir, &abs, self.cur_recursive)
        else {
            return;
        };
        self.session.remember(spot, self.session_remember);
        if let Err(e) = blik_core::session::save(&self.session) {
            eprintln!("blik: session not saved: {e}");
        }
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
    fn strip_limit(&self) -> Option<f32> {
        if !self.strip_detect || self.collage.is_some() || self.compare.is_some() {
            return None;
        }
        let ready = self.prefetch.get(self.playlist.current_id()?)?;
        let (w, h) = ready.full_dims;
        if !blik_core::view::is_strip(w, h) {
            return None;
        }
        let (aw, ah) = self.view_area;
        if aw <= 0.0 || ah <= 0.0 {
            return None;
        }
        let shown_h = h as f32 * base_scale(self.view.mode, w, h, aw, ah) * self.view.zoom;
        Some(blik_core::view::strip_pan_limit(shown_h, ah))
    }

    /// `--verbose`: where a strip stands, 0 = its top (the headless strip test reads it).
    fn note_strip(&self, what: &str, limit: f32) {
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
    fn strip_tile_rows(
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
    fn draw_strip_tiles(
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
                        _ => tile_image(img, *r),
                    },
                    _ if visible => tile_image(img, *r),
                    None => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let (frames, frame, rows, ctx) =
                            (std::sync::Arc::clone(&st.frames), st.frame, *r, ctx.clone());
                        std::thread::spawn(move || {
                            if let Some(color) = frames
                                .frames
                                .get(frame)
                                .and_then(|f| tile_image(&f.image, rows))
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
    fn note_strip_frames(&mut self) {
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
    fn strip_key(&mut self, cmd: Command) -> bool {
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
        true
    }

    /// The slideshow on a strip (D-191): an interval scrolls it 75 % of the window down from where it
    /// stands. False = not a strip, or at its bottom, so the slideshow moves on.
    fn strip_slide(&mut self) -> bool {
        let Some(limit) = self.strip_limit() else {
            return false;
        };
        if self.view.strip_at_end(false, limit) {
            return false;
        }
        let step = blik_core::view::strip_slide_step(self.view_area.1);
        self.view.strip_scroll(step, limit);
        self.note_strip("slide", limit);
        self.slide_timer.restart(Instant::now());
        true
    }

    /// The current picture is still decoding (no entry, no error yet); never a video or the collage.
    fn current_decoding(&self) -> bool {
        if self.collage.is_some() {
            return false;
        }
        let Some(it) = self.playlist.current() else {
            return false;
        };
        video_path(&it.source).is_none()
            && self.prefetch.get(it.id).is_none()
            && self.prefetch.error(it.id).is_none()
    }

    /// T-399 (DESIGN 43.2): the event log's `shown` line for picture `id`, once, at its first upload:
    /// ms from the start of the frame that took its key, its format's word, its megapixels, and
    /// whether the read-ahead had it decoded in that frame (`ahead=1`). `first=1` on the first picture
    /// of the process, whose ms count from main().
    /// T-418: a new current item starts its `shown` line's wait at this frame's start. Called before
    /// the video's load and before the picture's upload, so a move by a socket command (taken before
    /// the frame) and one by a key (taken in it) both count from the frame they landed in.
    /// T-486 (D-405): a view tile notes its items whatever `--verbose`, its lines going to its helper.
    fn note_ask(&mut self) {
        if !self.verbose && self.host == Host::Window {
            return;
        }
        let Some(it) = self.playlist.current() else {
            return;
        };
        if self.shown_ask.is_some_and(|a| a.id == it.id) {
            return;
        }
        let video = it.source.path().is_some_and(blik_core::scan::is_video);
        self.shown_ask = Some(ShownAsk {
            id: it.id,
            index: self.playlist.cursor(),
            asked_ms: unix_ms_now().saturating_sub(self.frame_start.elapsed().as_millis()),
            video,
            loads: None,
            done: false,
        });
    }

    /// T-418: the asked picture `id` was uploaded this frame.
    fn note_shown_picture(&mut self, id: ItemId, animated: bool) {
        let Some(a) = self
            .shown_ask
            .as_mut()
            .filter(|a| a.id == id && !a.done && !a.video)
        else {
            return;
        };
        a.done = true;
        let kind = if animated { "animated" } else { "picture" };
        let (index, asked_ms) = (a.index, a.asked_ms);
        self.shown_out(index, kind, asked_ms, unix_ms_now());
    }

    /// T-418: the window's `shown` line on its stdout; T-486: a view tile's queued for its helper.
    fn shown_out(&mut self, index: usize, kind: &'static str, asked_ms: u128, shown_ms: u128) {
        if self.host == Host::Window {
            println!("{}", shown_line(index, kind, asked_ms, shown_ms));
        } else {
            self.shown_queue.push(Shown {
                index,
                kind,
                asked_ms,
                shown_ms,
            });
        }
    }

    /// T-418: the viewer core drew the asked video's first frame (a load counted after the ask's).
    #[cfg(feature = "video")]
    fn note_shown_video(&mut self) {
        let first = self.video.as_ref().and_then(video::Video::first_frame);
        let Some(a) = self.shown_ask.as_mut().filter(|a| a.video && !a.done) else {
            return;
        };
        if let (Some(before), Some((loads, ms))) = (a.loads, first) {
            if loads > before {
                a.done = true;
                let (index, asked_ms) = (a.index, a.asked_ms);
                self.shown_out(index, "video", asked_ms, ms);
            }
        }
    }

    fn note_shown(&mut self, id: ItemId, src: &Source, dims: Option<(u32, u32)>) {
        let Some(ev) = self.ev_shown.as_mut().filter(|e| e.0 == id && !e.3) else {
            return;
        };
        ev.3 = true;
        let (at, ahead) = (ev.1, ev.2);
        if !blik_core::events::on() {
            return;
        }
        use blik_core::events::{format_word, Event, Val};
        let first = !self.ev_first_shown;
        self.ev_first_shown = true;
        let ms = if first { self.started } else { at }.elapsed().as_millis() as i64;
        let fmt = match src.path() {
            Some(p) => format_word(p.extension().and_then(|e| e.to_str())),
            None => "url",
        };
        let mut fields = vec![("ms", Val::Int(ms)), ("fmt", Val::Word(fmt))];
        if let Some((w, h)) = dims {
            fields.push(("mp", Val::Num(f64::from(w) * f64::from(h) / 1e6)));
        }
        fields.push(("ahead", Val::Int(i64::from(ahead))));
        if first {
            fields.push(("first", Val::Int(1)));
        }
        blik_core::events::emit(Event::Shown, &fields);
    }

    /// T-399: the event log's word for what the window shows now (a `stall` line's `screen`).
    fn screen_word(&self) -> &'static str {
        if self.tiles_on() {
            "tiles"
        } else if self.collage_on() {
            "collage"
        } else if self.compare.is_some() {
            "compare"
        } else if self.mode == Mode::Grid {
            "grid"
        } else if self.tiles.is_some() {
            "strip"
        } else {
            "view"
        }
    }

    /// T-399 (DESIGN 43.2): one window pass done; a pass over `STALL` is a `stall` line.
    fn note_pass(&self, t0: Instant) {
        blik_core::events::painted();
        let took = t0.elapsed();
        if took >= STALL && blik_core::events::on() {
            use blik_core::events::{emit, Event, Val};
            emit(
                Event::Stall,
                &[
                    ("ms", Val::Int(took.as_millis() as i64)),
                    ("screen", Val::Word(self.screen_word())),
                ],
            );
        }
    }

    fn note_first_paint(&mut self, stamps: Option<(f32, f32, f32, f32)>) {
        if self.first_paint_done {
            return;
        }
        self.first_paint_done = true;
        if self.verbose {
            let unix_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let (decode_ms, read_ms, scale_ms, upload_ms) = stamps.unwrap_or((0.0, 0.0, 0.0, 0.0));
            // T-371: read_ms is the part of decode_ms spent reading the file; with the early read
            // taken (T-386) it is the wait left for that read
            println!(
                "blik: first-paint unix_ms={unix_ms} mono_ms={} decode_ms={decode_ms:.1} \
                 read_ms={read_ms:.1} scale_ms={scale_ms:.1} upload_ms={upload_ms:.1} preread={}",
                self.started.elapsed().as_millis(),
                blik_core::source::preread_state().name()
            );
        }
        // D-176: a bench build holds this frame X ms after its stamp, before it is presented.
        #[cfg(feature = "bench-knobs")]
        if let Some(d) =
            bench_present_delay(std::env::var("BLIK_BENCH_PRESENT_DELAY_MS").ok().as_deref())
        {
            std::thread::sleep(d);
        }
    }

    /// Hand the prefetch worker the window around the current cursor. Called after every cursor move or list
    /// mutation, and after the current image lands (its size may widen the radius); a no-op wake when the
    /// id-set is unchanged (the gen-gate keeps idle at ~0).
    fn refocus(&mut self) {
        let radius = radius_for(&self.prefetch, self.playlist.current_id(), self.cache_bytes);
        if radius != self.prefetch_radius {
            self.prefetch_radius = radius;
            if self.verbose {
                println!(
                    "blik: prefetch radius {radius} (cache_mb {})",
                    self.cache_bytes / (1024 * 1024)
                );
            }
        }
        // The collage's page (T-065): the cursor, the other cells, the next page.
        if let Some(ids) = self.collage_want() {
            let items = ids
                .into_iter()
                .filter_map(|id| self.playlist.get(id).map(|it| (id, it.source.clone())))
                .collect();
            self.prefetch.set_want(items);
            return;
        }
        let mut items = window_items(&self.playlist, radius);
        // The compare view's reference and pinned panes stay decoded while the active pane riffles
        // (D-136, T-331).
        if let Some(c) = &self.compare {
            for held in c.held() {
                if !items.iter().any(|(id, _)| *id == held) {
                    if let Some(it) = self.playlist.get(held) {
                        items.push((it.id, it.source.clone()));
                    }
                }
            }
        }
        self.prefetch.set_want(items);
    }

    /// Move the cursor to `next`, resetting the view + re-centering prefetch if it actually changed.
    fn go(&mut self, next: usize) {
        let next = match self.compare_pairs_target(next) {
            Some(active) => active,
            None => self.compare_skip(next),
        };
        if next != self.playlist.cursor() {
            self.playlist.go(next);
            // Mouse navigation bypasses execute(): neither a lossy-confirm nor a half-framed crop
            // survives leaving the image.
            self.pending_lossy = None;
            self.crop = None;
            self.on_current_changed();
        }
    }

    /// Move the grid cursor by `delta` cells (clamped to the list), for the grid row/page nav commands.
    fn grid_move(&mut self, delta: isize) {
        let len = self.playlist.len() as isize;
        if len == 0 {
            return;
        }
        let next = (self.playlist.cursor() as isize + delta).clamp(0, len - 1) as usize;
        self.go(next);
    }

    /// The current image changed (nav OR a cull auto-advance): reset the view to fit, restart the animation
    /// clock, and re-center the prefetch window.
    fn on_current_changed(&mut self) {
        self.zoom_settle();
        // Comparing, the view stays across pictures: riffle candidates at the zoom you check (D-136).
        if self.compare.is_none() {
            self.keep_view();
            self.view.reset();
            self.recall_view();
        }
        self.strip_pending = true;
        self.strip_shown = false;
        self.anim_base = Instant::now();
        self.anim_offset_ms = 0;
        self.playing = !self.paused;
        // Each picture gets its full slideshow interval, however it was reached (mpv's
        // image-display-duration counts per picture; a controller moves the cursor too).
        self.slide_timer.restart(Instant::now());
        self.refocus();
    }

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
    fn zoom_key(&mut self, into: bool) {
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
    fn zoom_settle(&mut self) {
        if let Some(b) = self.zoom_band.take() {
            let end = self.frame_start + 2 * blik_core::view::ZOOM_BACK;
            self.view.zoom_back(b, self.zoom_limits, end);
        }
    }

    /// T-333 (D-341 R3): the view of the picture the viewer leaves, kept under its file. A strip's
    /// view is its own (T-085), so a strip keeps nothing.
    fn keep_view(&mut self) {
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
    fn recall_view(&mut self) {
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

    /// The current item when it is a comic book in a folder's list and the plain viewer or grid shows it
    /// (T-182): Enter opens it there. The compare view, the collage and the tiles keep Enter's own use.
    fn book_under_cursor(&self) -> Option<PathBuf> {
        if self.compare.is_some() || self.collage.is_some() || self.tiles_on() {
            return None;
        }
        self.playlist
            .current()
            .filter(|it| it.source.is_book())
            .and_then(|it| it.source.path())
            .map(Path::to_path_buf)
    }

    /// The current file when it is a video the viewer shows whole (not the grid, the compare view, the
    /// collage or a crop): it plays through libmpv (T-116).
    fn video_shown(&self) -> Option<PathBuf> {
        if !self.videos_on
            || self.tiles_on()
            || self.mode != Mode::Viewer
            || self.compare.is_some()
            // a collage cell open full size plays in the viewer's core (T-209, D-262); the page's
            // video cells play in their own cores (collage_video.rs)
            || self.collage_on()
            || self.crop.is_some()
        {
            return None;
        }
        self.playlist
            .current()
            .and_then(|it| video_path(&it.source))
            .map(Path::to_path_buf)
    }

    /// Video tiles are open (T-161, D-226): the viewer's one core and its keys stand aside.
    /// A view tile with the focus has a text field up (T-208): the window leaves egui's focus alone.
    #[cfg(not(feature = "video"))]
    fn tiles_view_prompt_open(&self) -> bool {
        false
    }

    fn tiles_on(&self) -> bool {
        #[cfg(feature = "video")]
        return self.video_tiles.is_some();
        #[cfg(not(feature = "video"))]
        return false;
    }

    /// Before the frame draws: start the mpv core on the first video, load the current one, draw its
    /// frame into the texture `video_content` shows; leaving a video stops it (T-116, D-180).
    #[cfg(feature = "video")]
    fn video_frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // the collage's video cells (T-209): before the viewer's core, which stops on a collage page
        self.collage_video_frame(ctx, frame);
        // a released Left ends the hold at the start (D-185)
        if self.video_left_held.is_some() && !ctx.input(|i| i.key_down(egui::Key::ArrowLeft)) {
            self.video_left_held = None;
        }
        let Some(path) = self.video_shown() else {
            if let Some(v) = self.video.as_mut() {
                v.stop();
            }
            self.video_tex = None;
            self.vid_strip.frames = None;
            return;
        };
        // An EDL is read before libmpv sees it (T-157, D-211): once per file shown
        if blik_core::edl::is_edl(&path) {
            let known = self.edl_refused.as_ref().is_some_and(|(p, _)| *p == path);
            if !known {
                self.edl_refused = None;
                if let Err(why) = blik_core::edl::check(&path) {
                    if self.verbose {
                        println!("blik: edl refused: {why}");
                    }
                    self.alert(format!("cannot open: {why}"));
                    self.edl_refused = Some((path.clone(), why));
                }
            }
            if self.edl_refused.is_some() {
                if let Some(v) = self.video.as_mut() {
                    v.stop();
                }
                self.video_tex = None;
                return;
            }
        }
        if self.video.is_none() && self.video_err.is_none() {
            let made = match &self.video_setup {
                None => Err(
                    "videos play on the OpenGL renderer: set [perf] renderer = \"glow\""
                        .to_string(),
                ),
                Some(setup) => video::Video::new(
                    setup,
                    ctx,
                    &self.mpv_cfg,
                    match self.single_ui {
                        blik_core::config::SingleUi::Uosc => video::Role::Viewer,
                        blik_core::config::SingleUi::Blik => video::Role::Strip,
                    },
                    self.mpv_cfg.log_file.as_deref(),
                    self.verbose,
                ),
            };
            match made {
                Ok(v) => {
                    // D-244: under keep-open, mpv's keyframe seek past the end (Right, Up) lands on
                    // the last keyframe paused, with eof-reached false, so no end ever comes; with
                    // keep-open-pause=no the tail plays to the real end and the end rule acts. A
                    // controller keeps mpv's default, as a media library organizer runs mpv itself (keep-open=yes).
                    if !self.controlled {
                        let r = v.set("keep-open-pause", "no");
                        if self.verbose {
                            println!("blik: video keep-open-pause=no {r}");
                        }
                    }
                    self.video_fs_win = None;
                    self.video_fs_heard = None;
                    self.tile_mute_set = None;
                    self.video = Some(v);
                }
                Err(e) => {
                    eprintln!("blik: {e}");
                    self.alert(e.clone());
                    self.video_err = Some(e);
                }
            }
        }
        if self.video.as_ref().is_some_and(|v| v.shut_down()) {
            // mpv's own quit (a binding or a script): blik follows, as the mpv window would close.
            // The last frame stays up until the window goes (T-415: clearing it drew "starting the
            // video" over black for as long as the exit took; the texture is blik's own framebuffer,
            // alive until `close`)
            self.request_quit(ctx);
            return;
        }
        let Some(v) = self.video.as_mut() else {
            self.video_tex = None;
            return;
        };
        // A slideshow has one pause, mpv's way (a media library organizer's handoff 2026-10-17): a video it reaches plays
        // unless the slideshow is paused (libmpv's `pause` outlives a loadfile), and a pause made on
        // the video (space, a click, IPC) is the slideshow's. Not at the end: keep-open pauses there.
        // T-353: uosc's prev / next pressed before blik's neighbours were in loaded the folder's
        // file in the core itself: blik's list goes to it, or blik's own file plays again
        if let Some(to) = v.strayed() {
            let at = self
                .playlist
                .items()
                .iter()
                .position(|it| it.source.path() == Some(to.as_path()));
            if self.verbose {
                println!(
                    "blik: video core strayed to {} ({})",
                    to.display(),
                    if at.is_some() {
                        "in the list"
                    } else {
                        "not in the list: blik's file again"
                    }
                );
            }
            match at {
                Some(i) => self.go(i),
                None => {
                    if let Some(v) = self.video.as_mut() {
                        v.reload();
                    }
                }
            }
            return;
        }
        // uosc's prev / next (T-129) moved the core onto a neighbour: blik's list follows
        if let Some(dir) = v.moved() {
            if self.verbose {
                println!("blik: video core moved {dir}");
            }
            self.execute(
                if dir > 0 {
                    Command::Next
                } else {
                    Command::Prev
                },
                ctx,
            );
            return;
        }
        let at = self.playlist.cursor();
        // a neighbour EDL blik would refuse never joins libmpv's playlist (uosc's next would play it)
        let near = |i: Option<usize>| {
            i.and_then(|i| self.playlist.items().get(i))
                .filter(|it| {
                    it.source.path().is_none_or(|p| {
                        !blik_core::edl::is_edl(p) || blik_core::edl::check(p).is_ok()
                    })
                })
                .map(|it| it.source.location())
        };
        // only for a new load (`load` ignores them otherwise): the EDL check reads a file
        let fresh = self.video.as_ref().is_some_and(|v| !v.is_current(&path));
        let (prev, next) = if fresh {
            (near(at.checked_sub(1)), near(at.checked_add(1)))
        } else {
            (None, None)
        };
        let Some(v) = self.video.as_mut() else {
            return;
        };
        // T-418: the count before this file's load, so its `shown` line takes only its own first frame
        if fresh {
            if let Some(a) = self
                .shown_ask
                .as_mut()
                .filter(|a| a.video && !a.done && a.loads.is_none())
            {
                a.loads = Some(v.loads());
            }
        }
        if v.load(&path, prev.as_deref(), next.as_deref()) {
            if self.slideshow {
                v.set_soon("pause", if self.paused { "yes" } else { "no" });
            }
        } else if self.slideshow && !v.at_end() {
            // T-192: as the event thread heard it; the window thread never waits on the core
            if let Some(p) = v.paused() {
                if p != self.paused {
                    self.set_paused(p);
                }
            }
        }
        // T-196: mpv's f and double click set libmpv's `fullscreen` (D-180 hands them over); the
        // window follows it, and libmpv hears the window's own changes (F11, Esc's fullscreen_off,
        // sway), so its f cycles from the window's state. A new core's first value only sets the
        // baseline: the window's state is told to it at once.
        // In a view tile (T-341, D-334) the core is windowed whatever the window is: a cell is not the
        // screen, so uosc's `progress=windowed` bar shows; its f toggles the tiles window and the core
        // is told back.
        let mut follow = None;
        if let Some(v) = self.video.as_ref() {
            let win = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
            let told = win && self.host == Host::Window;
            if self.video_fs_win != Some(told) {
                self.video_fs_win = Some(told);
                v.set_soon("fullscreen", if told { "yes" } else { "no" });
            }
            let heard = v.fullscreen();
            if heard != self.video_fs_heard {
                let first = self.video_fs_heard.is_none();
                let before = self.video_fs_heard;
                self.video_fs_heard = heard;
                if self.host == Host::Window {
                    follow = heard.filter(|fs| !first && *fs != win);
                } else {
                    let act = blik_core::tiles::core_fullscreen(before, heard);
                    if act.tell_windowed {
                        v.set_soon("fullscreen", "no");
                    }
                    follow = act.toggle_window.then_some(!win);
                }
            }
        }
        if let Some(fs) = follow {
            if self.verbose {
                println!("blik: video fullscreen {}", if fs { "on" } else { "off" });
            }
            self.execute(Command::ToggleFullscreen, ctx);
        }
        // T-409 (D-387): the core's screenshot of an HDR video is not tone-mapped (mpv's software
        // path under libmpv), brighter than the window; blik's own tone-mapped one is T-410
        let shot = self.video.as_mut().and_then(|v| {
            v.take_screenshot()
                .then(|| (v.hdr() == Some(true), v.transfer()))
        });
        if let Some((hdr, transfer)) = shot {
            if hdr {
                self.alert("screenshot: HDR is not tone-mapped (mpv's software path)");
            }
            if self.verbose {
                let transfer = transfer.as_deref().unwrap_or("unknown");
                let toned = if hdr { ", not tone-mapped" } else { "" };
                println!("blik: video screenshot, transfer {transfer}{toned}");
            }
        }
        let Some(v) = self.video.as_mut() else {
            return;
        };
        let ppp = ctx.pixels_per_point();
        // A view tile's area is its cell, known once its content has run (T-208): it never renders
        // at the window's size first. libmpv drew broken frames for good after a first render at the
        // window's size and the next at the cell's (H-112, POSTMORTEM 2026-11-08); the content asks
        // for the next frame while the video has no texture. T-256 found the same black for good in
        // plain tiles on a texture resized in place before libmpv's first frame, which `Video::target`
        // no longer does (journal 0316); whether that was H-112's cause is not pinned (T-258).
        let Some(area) = self
            .video_area
            .or_else(|| (self.host == Host::Window).then(|| ctx.content_rect()))
        else {
            return;
        };
        let size = (
            (area.width() * ppp).round() as i32,
            (area.height() * ppp).round() as i32,
        );
        self.video_tex = Some(v.frame(frame, size));
        // D-184: the end goes on to the next file by itself (once per load); "stay" leaves it to Right
        let goes_on = self.video_at_end == blik_core::config::VideoEnd::Next
            || self.vid_strip.loop_list
            || self.vid_strip.order.shuffle;
        if goes_on && v.take_end() {
            if self.verbose {
                println!("blik: video end, next");
            }
            self.video_end(ctx);
            return;
        }
        // T-504 (D-419): scripts that ran before 0.6.148 do not under the strip; said at a start's first video,
        // in the hint's place, until the config names the setting. A controller picked its scripts itself.
        let idle = v.take_idle_scripts();
        if idle > 0 && !self.single_ui_named && !self.controlled {
            self.video_hint_shown = true;
            let (s, does) = if idle == 1 { ("", "does") } else { ("s", "do") };
            self.alert(format!(
                "{idle} mpv script{s} {does} not run under blik's strip - [video] single_ui = \"uosc\" in the config \
                 runs them, \"blik\" there ends this line"
            ));
        }
        if self.video_hint_once && !self.video_hint_shown {
            self.video_hint_shown = true;
            if self.verbose {
                println!("blik: video hint");
            }
            self.status = Some(
                "video: mpv's keys - arrows seek, space pause, m mute, 9 / 0 volume, < > next file, \
                 ctrl+m mark; ? lists them"
                    .into(),
            );
        }
    }

    /// A video's end (D-184, D-244): the next file; on the list's last, with no slideshow and no
    /// controller, blik quits as mpv's keep-open=no does (a running cull lands first and changed
    /// targets ask, as q does).
    #[cfg(feature = "video")]
    fn video_end(&mut self, ctx: &egui::Context) {
        let at = self.playlist.cursor();
        // T-497: more's "loop the list" and "shuffle"
        let s = &mut self.vid_strip;
        if s.loop_list || s.order.shuffle {
            let to = s.order.after(at, self.playlist.len(), s.loop_list);
            if to == Some(at) {
                if let Some(v) = self.video.as_mut() {
                    v.again();
                }
                return;
            }
            self.go(to.unwrap_or(at));
        } else {
            // no press: it never goes on past the list's end (T-458)
            self.go(self.step_target(1));
        }
        if self.playlist.cursor() == at && !self.slideshow && !self.controlled {
            if self.verbose {
                println!("blik: video end, last file, quit");
            }
            self.request_quit(ctx);
        }
    }

    /// A key on a video (D-180): blik's `[keys.video]` keys run as usual (false); the digits only
    /// while the cull is armed; Right on the last frame goes to the next file; every other key goes
    /// to mpv by its input.conf name (true = taken).
    #[cfg(feature = "video")]
    fn video_key(&mut self, chord: &KeyChord, repeat: bool, ctx: &egui::Context) -> bool {
        if self.keymap.video_takes(chord, self.cull_armed) {
            return false;
        }
        let Some(v) = self.video.as_ref() else {
            return true;
        };
        // D-185: Left held for a second at the start goes to the previous file, the mirror of Right
        // running into the end; the first Lefts still seek back (to 0) as mpv's
        if chord.key == Key::Left && chord.mods == Mods::NONE {
            let at_start = v.time_pos().is_some_and(|t| t < 0.5);
            if at_start {
                let since = *self.video_left_held.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_secs(1) {
                    self.video_left_held = None;
                    if self.verbose {
                        println!("blik: video start held, prev");
                    }
                    // held: it may put up the card of the list's start, never go past it (T-458)
                    self.key_held = true;
                    self.execute(Command::Prev, ctx);
                    self.key_held = false;
                    return true;
                }
            } else {
                self.video_left_held = None;
            }
        } else {
            self.video_left_held = None;
        }
        let Some(v) = self.video.as_ref() else {
            return true;
        };
        if chord.key == Key::Right && chord.mods == Mods::NONE && v.at_end() {
            if !repeat {
                self.execute(Command::Next, ctx);
            }
            return true;
        }
        let Some(name) = chord.mpv_name() else {
            return true;
        };
        // T-197: a seek past the end ends the video at once, as mpv without keep-open; the core
        // would first decode its way to the last frame. A controller's mpv holds there (D-244),
        // "stay" too.
        if !self.controlled
            && self.video_at_end == blik_core::config::VideoEnd::Next
            && v.seek_past_end(&name)
        {
            if self.verbose {
                println!("blik: video seek past the end, {name}");
            }
            if let Some(v) = self.video.as_mut() {
                v.end_now();
            }
            self.video_end(ctx);
            return true;
        }
        self.vid_strip.keyed = Some((v.seek_starts(), Instant::now()));
        v.key(&name);
        true
    }

    /// The viewer on a video: its frame over black, the mouse handed to mpv (its OSC, right click
    /// pause, the wheel's volume, D-180).
    #[cfg(feature = "video")]
    fn video_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: egui::Rect) {
        self.video_area = Some(rect);
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
        match self.video_tex {
            Some(id) => {
                self.video_text_said = false;
                // libmpv draws the framebuffer top row first and letterboxes inside it
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(id, rect, uv, egui::Color32::WHITE);
            }
            None => {
                let refused = self
                    .edl_refused
                    .as_ref()
                    .filter(|(p, _)| self.video_shown().as_ref() == Some(p))
                    .map(|(_, why)| format!("cannot open: {why}"));
                // A move onto the video after this frame's `video_frame` (the slideshow's tick, a
                // command) loads it in the next frame: ask for it now, never wait for input
                // (a media library organizer's handoff 2026-10-17: the text stayed until a mouse move).
                if self.video_err.is_none() && refused.is_none() {
                    ctx.request_repaint();
                }
                let why = refused
                    .as_deref()
                    .or(self.video_err.as_deref())
                    .unwrap_or("starting the video");
                // T-415: once per stretch of frames that draw the start text, for video-test's
                // `quitlist` (none may follow a quit's key)
                if self.verbose
                    && !self.video_text_said
                    && refused.is_none()
                    && self.video_err.is_none()
                {
                    println!("blik: video text starting");
                    self.video_text_said = true;
                }
                style::plated(
                    painter,
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    why,
                    style::prop(style::LARGE),
                    color(self.palette.accent),
                    &self.palette,
                );
            }
        }
        let strip = self.video_strip_layout(ctx, rect);
        let wheel_is_strips = strip
            .as_ref()
            .zip(ctx.pointer_hover_pos())
            .is_some_and(|(at, p)| self.video_strip_wheel(at, p));
        let Some(v) = self.video.as_ref() else {
            return;
        };
        let ppp = ctx.pixels_per_point();
        let px = |p: egui::Pos2| {
            (
                ((p.x - rect.min.x) * ppp).round() as i32,
                ((p.y - rect.min.y) * ppp).round() as i32,
            )
        };
        let hovered = ctx.pointer_hover_pos().is_some_and(|p| rect.contains(p));
        let events = ctx.input(|i| i.events.clone());
        let held = ctx.input(|i| i.pointer.any_down());
        let pauses_profile = self.keymap.profile();
        for e in events {
            match e {
                egui::Event::PointerMoved(p) if rect.contains(p) => {
                    let (x, y) = px(p);
                    v.mouse_move(x, y);
                }
                // the pointer left the video's area (another tile, the window's edge; T-343): mpv's
                // leave, so uosc and the OSC hide their bars; a drag keeps it until the release
                egui::Event::PointerMoved(_) if !held => v.mouse_leave(),
                egui::Event::PointerGone => v.mouse_leave(),
                // a press on blik's strip, and its release, are the strip's (T-495)
                egui::Event::PointerButton { pos, pressed, .. }
                    if self.vid_strip.takes(pos, pressed) => {}
                // a release always goes, so no button stays down in mpv
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } if !pressed || rect.contains(pos) => {
                    let (x, y) = px(pos);
                    v.mouse_move(x, y);
                    // under `--keys=mpv` the right click is blik's pause, never mpv's menu (D-337)
                    if blik_core::input::video_click_pauses(pauses_profile, mouse_button(button)) {
                        if pressed {
                            v.cycle_pause();
                        }
                    } else {
                        v.button(video::button_name(button), pressed);
                    }
                }
                egui::Event::MouseWheel { delta, .. }
                    if hovered && delta.y != 0.0 && !wheel_is_strips =>
                {
                    v.key(if delta.y > 0.0 {
                        "WHEEL_UP"
                    } else {
                        "WHEEL_DOWN"
                    });
                }
                _ => {}
            }
        }
        if let Some(at) = &strip {
            self.video_strip(ui, ctx, rect, at);
        }
    }

    /// The status line (bottom-left of `area`): the last operation and its undo hint, a mark count, a
    /// warning, the first video's hint. Over a picture and over a video alike (T-124: a video
    /// returned before it, so the hint never showed).
    fn draw_status_line(&self, painter: &egui::Painter, area: egui::Rect) {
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
                style::mono(style::BODY),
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
    fn status_progress(&self, line: &str) -> Option<f32> {
        #[cfg(feature = "video")]
        if let Some((f, shown)) = self.video_tool.as_ref().and_then(|r| r.progress.as_ref()) {
            return (shown == line).then_some(*f);
        }
        let _ = line;
        None
    }

    /// `--verbose`: how many of an IPC text's characters blik's text font cannot draw (a box on
    /// screen), and the first of them as a code point, never the text itself (T-392: a media library organizer's U+2605 /
    /// U+2606 drew as boxes from eframe 0.37 until its emoji fonts came back, D-379).
    #[cfg(feature = "ipc")]
    fn log_missing_glyphs(&self, ctx: &egui::Context, what: &str, text: &str) {
        if !self.verbose {
            return;
        }
        let font = style::prop(style::LARGE);
        let missing: Vec<char> = ctx.fonts_mut(|f| {
            text.chars()
                .filter(|c| !c.is_whitespace() && !f.has_glyph(&font, *c))
                .collect()
        });
        let first = missing.first().map_or_else(
            || "none".to_string(),
            |c| format!("U+{:04X}", u32::from(*c)),
        );
        println!(
            "blik: {what} glyphs missing {} (first {first})",
            missing.len()
        );
    }

    /// IPC text (T-063): `show-text`, then the `osd-overlay` panels, from `top` down at the left of
    /// `rect`. Over a picture and over a video alike (a media library organizer's panel stays on a video, T-116).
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

    /// `p` and IPC `pause` (mpv's): hold or release the slideshow and the animation together. The
    /// picture's time stands still and resume continues from it (D-138).
    fn set_paused(&mut self, paused: bool) {
        if paused == self.paused {
            return;
        }
        self.paused = paused;
        if paused == self.playing {
            self.toggle_play();
        }
        if paused {
            self.slide_timer.pause(Instant::now());
        } else if !self.hover_held {
            self.slide_timer.resume(Instant::now());
        }
    }

    /// mpv's `image-display-duration` (the flag or IPC): seconds per picture, or `None` = `inf` (hold).
    fn set_display_duration(&mut self, secs: Option<f32>) {
        self.slideshow_quiet = true;
        match secs {
            Some(s) => {
                self.slideshow = true;
                self.slideshow_secs = s;
                self.slideshow_loop = false;
                self.slide_timer.restart(Instant::now());
            }
            None => self.slideshow = false,
        }
    }

    /// Apply a cull [`Outcome`](cull::Outcome): forget cached decodes for ids whose file came back (an undo
    /// restored it - a cached FAILURE would otherwise pin a "read error" on a file that now exists), record
    /// the status line, and if the CURRENT image changed reset the view + prefetch for it; otherwise only
    /// re-center the prefetch window (the neighbours moved). `forget` runs before `refocus` so the one
    /// `set_want` the refocus issues is what wakes the worker for the re-decode.
    fn apply_outcome(&mut self, o: cull::Outcome) {
        // A cull op that recorded an undo is the newest action in the history.
        let mut status = o.status;
        if let Some(op) = self.last_undo.take() {
            if let Some(note) = self.history.push(Action::Cull(op)) {
                status = format!("{status}  ({note})");
            }
        }
        for id in &o.invalidated_ids {
            self.prefetch.forget(*id);
            self.thumbs.forget(*id);
            self.loupe_full = None;
        }
        self.status = Some(status);
        if o.changed {
            self.on_current_changed();
        } else {
            self.refocus();
        }
    }

    /// The cull arm-lock: returns whether the digit move/copy keys may fire, setting a "locked" status when
    /// they may not. Trash/Delete/Undo do not call this - only the accident-prone 1-9 sends are gated.
    fn cull_gate(&mut self) -> bool {
        if !self.cull_armed {
            self.alert("cull locked - press c to arm".to_string());
        }
        self.cull_armed
    }

    /// Rotate/flip the current image ON DISK (v0.6, `edit::write_transform`): what is on screen - the
    /// baked EXIF orientation plus the viewer's own rotation - composes with `op` into one lossless
    /// transform. On success the view rotation is reset (it is in the file now) and every cache holding
    /// the old pixels for this image is dropped so the re-decode shows the written file. The write runs
    /// on a worker (T-049) and lands in `poll_edit`.
    fn write_edit(&mut self, op: EditOp, ctx: &egui::Context) {
        if self.disk_busy() {
            return;
        }
        if self.bulk.is_some() {
            self.alert("a bulk rotate / flip is still running".to_string());
            return;
        }
        // Marked images (T-046, D-091): one bulk write instead of the one-image path below.
        let targets = self.playlist.action_targets();
        if targets.len() > 1 {
            self.start_bulk(op, &targets, ctx);
            return;
        }
        let Some(item) = self.playlist.current() else {
            return;
        };
        let id = item.id;
        let Some(path) = item.source.path().map(Path::to_path_buf) else {
            self.alert("write-back needs a file on disk".to_string());
            return;
        };
        // The grid shows thumbnails without the viewer's rotation, so only Viewer mode bakes it.
        let view_quarters = if self.mode == Mode::Viewer {
            self.view.rotation_quarters
        } else {
            0
        };
        // A second press of the SAME op on the SAME image confirms a pending lossy re-encode.
        let allow_lossy = self.pending_lossy == Some((id, op));
        self.pending_lossy = None;
        let options = EditOptions {
            keep_mtime: self.rotate_keeps_mtime,
            jpeg_lossy_fallback: self.jpeg_lossy_fallback,
            jpeg_fallback_quality: self.jpeg_fallback_quality,
            allow_lossy,
        };
        let policy = self.undo_policy;
        self.run_edit(id, view_quarters, ctx, move || EditDone::Transform {
            op,
            result: write_transform_undoable(
                &path,
                op,
                view_quarters,
                &options,
                policy,
                &SystemTrash,
            ),
        });
    }

    /// Run one write-back on a worker (T-049); `quarters` = the view rotation it bakes in.
    fn run_edit(
        &mut self,
        id: ItemId,
        quarters: u8,
        ctx: &egui::Context,
        write: impl FnOnce() -> EditDone + Send + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            blik_core::besteffort::send(&tx, write());
            ctx.request_repaint();
        });
        self.status = Some("writing ...".to_string());
        self.edit_run = Some(EditRun {
            rx,
            id,
            quarters,
            started: Instant::now(),
        });
    }

    /// A write-back landed: the view loses the rotation now in the file (only while that image is
    /// still shown; a rotation pressed meanwhile stays), the caches drop the old pixels, the undo
    /// record goes on the history.
    fn poll_edit(&mut self, ctx: &egui::Context) {
        let Some(run) = &self.edit_run else {
            return;
        };
        let done = match run.rx.try_recv() {
            Ok(done) => done,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.edit_run = None;
                self.alert("the write worker stopped".to_string());
                self.quit_if_asked(ctx);
                return;
            }
        };
        let (id, quarters, started) = (run.id, run.quarters, run.started);
        self.edit_run = None;
        if self.verbose {
            // The kind and the outcome only, never the file name (the owner tests on real photos).
            let (what, how) = match &done {
                EditDone::Transform { op, result } => (
                    format!("{op:?}"),
                    match result {
                        Ok((WriteOutcome::Done(_), _)) => "written",
                        Ok((WriteOutcome::NeedsLossyConfirm(_), _)) => "asks to re-encode",
                        Err(_) => "refused",
                    },
                ),
                EditDone::Crop(result) => (
                    "crop".to_string(),
                    if result.is_ok() { "written" } else { "refused" },
                ),
            };
            println!(
                "blik: edit {what}: {how}, {:.0} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        let wrote = |app: &mut Self, msg: String, rec: Option<EditUndo>| {
            if app.playlist.current_id() == Some(id) {
                app.view.rotation_quarters = (app.view.rotation_quarters + 4 - quarters) % 4;
            }
            app.after_disk_edit(id);
            app.status = Some(app.record_edit_undo(rec, msg));
        };
        match done {
            EditDone::Transform { op, result } => match result {
                Ok((WriteOutcome::Done(msg), rec)) => wrote(self, msg, rec),
                Ok((WriteOutcome::NeedsLossyConfirm(msg), _)) => {
                    self.pending_lossy = Some((id, op));
                    self.status = Some(msg);
                }
                Err(e) => self.alert(e),
            },
            EditDone::Crop(result) => match result {
                Ok((msg, rec)) => {
                    self.crop = None;
                    wrote(self, msg, rec);
                }
                Err(e) => self.alert(e),
            },
        }
        self.quit_if_asked(ctx);
    }

    /// Classify the marked files by header (T-046): all lossless = write at once; otherwise the
    /// count prompt decides (Enter all / s lossless only / Esc).
    fn start_bulk(&mut self, op: EditOp, ids: &[ItemId], ctx: &egui::Context) {
        let paths: Vec<PathBuf> = ids
            .iter()
            .filter_map(|id| self.playlist.get(*id))
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        let (mut lossless, mut reencode, mut unsupported) = (0, 0, 0);
        for p in &paths {
            match blik_core::bulk_class(p, op) {
                blik_core::BulkClass::Lossless | blik_core::BulkClass::Png => lossless += 1,
                blik_core::BulkClass::Reencode => reencode += 1,
                blik_core::BulkClass::Unsupported(_) => unsupported += 1,
            }
        }
        if reencode == 0 {
            self.run_bulk(op, paths, false, ctx);
        } else {
            self.bulk_prompt = Some(BulkPrompt {
                op,
                paths,
                lossless,
                reencode,
                unsupported,
            });
        }
    }

    /// Write `op` into `paths` on a worker; `lossy` = re-encode the unaligned JPEGs too.
    fn run_bulk(&mut self, op: EditOp, paths: Vec<PathBuf>, lossy: bool, ctx: &egui::Context) {
        // The count prompt can be answered after a tree drop started a move (D-107).
        if self.disk_busy() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let total = paths.len();
        let options = EditOptions {
            keep_mtime: self.rotate_keeps_mtime,
            jpeg_lossy_fallback: self.jpeg_lossy_fallback,
            jpeg_fallback_quality: self.jpeg_fallback_quality,
            allow_lossy: false,
        };
        let policy = self.undo_policy;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tick = || {
                blik_core::besteffort::send(&tx, BulkMsg::Progress);
                ctx.request_repaint();
            };
            let r = blik_core::write_bulk(&paths, op, &options, lossy, policy, &SystemTrash, &tick);
            blik_core::besteffort::send(&tx, BulkMsg::Finished(Box::new(r)));
            ctx.request_repaint();
        });
        let rotated = self.mode == Mode::Viewer && self.view.rotation_quarters != 0;
        self.status = Some(format!(
            "writing 0/{total} ...{}",
            if rotated {
                "  (the view rotation is not applied to a marked set)"
            } else {
                ""
            }
        ));
        self.bulk = Some(BulkRun {
            rx,
            op,
            total,
            done: 0,
        });
    }

    /// Drain the bulk worker: progress into the status line; at the end, the caches of the written
    /// files dropped and ONE history step for all of them.
    fn poll_bulk(&mut self) {
        let Some(mut run) = self.bulk.take() else {
            return;
        };
        loop {
            match run.rx.try_recv() {
                Ok(BulkMsg::Progress) => {
                    run.done += 1;
                    self.status = Some(format!("writing {}/{} ...", run.done, run.total));
                }
                Ok(BulkMsg::Finished(r)) => {
                    for p in &r.written {
                        self.refresh_path(p);
                    }
                    let mut status = r.line(run.op);
                    if !r.records.is_empty() {
                        // The persisted single-edit record is no longer the newest action.
                        edit_undo::clear();
                        status.push_str("  (u to undo all)");
                        if let Some(n) = self.history.push(Action::Edits(r.records)) {
                            status = format!("{status}  ({n})");
                        }
                    }
                    self.status = Some(status);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert("the bulk rotate worker stopped".to_string());
                    return;
                }
            }
        }
        self.bulk = Some(run);
    }

    /// The bulk count prompt (keys handled with the other modals in `ui`).
    fn show_bulk_prompt(&mut self, ctx: &egui::Context) {
        let Some(p) = &self.bulk_prompt else {
            return;
        };
        let fallback = self.jpeg_lossy_fallback;
        let quality = self.jpeg_fallback_quality;
        let (mut all, mut only, mut cancel) = (false, false, false);
        let modal = style::modal(ctx, self.ui_id("bulk_prompt"), |ui| {
            ui.heading(format!(
                "{} {} images",
                bulk_verb(p.op),
                p.lossless + p.reencode + p.unsupported
            ));
            ui.label(format!(
                "{} lossless, {} need a re-encode at quality {quality} (not MCU-aligned), {} not \
                 written back (format)",
                p.lossless, p.reencode, p.unsupported
            ));
            ui.horizontal(|ui| {
                if fallback {
                    all |= ui.button("Enter  all").clicked();
                }
                only |= ui.button("s  lossless only").clicked();
                cancel |= ui.button("Esc  cancel").clicked();
            });
            if !fallback {
                ui.label("[edit] jpeg_lossy_fallback = false: the unaligned ones are skipped");
            }
        });
        if all || only {
            self.confirm_bulk(all, ctx);
        } else if cancel || modal.should_close() {
            self.bulk_prompt = None;
            self.status = Some("bulk rotate / flip cancelled".to_string());
        }
    }

    fn confirm_bulk(&mut self, lossy: bool, ctx: &egui::Context) {
        if let Some(p) = self.bulk_prompt.take() {
            self.run_bulk(p.op, p.paths, lossy && self.jpeg_lossy_fallback, ctx);
        }
    }

    /// An on-disk edit is the newest action: its record (if any) goes on the history and is persisted
    /// (the newest edit survives a restart). Returns the status line.
    fn record_edit_undo(&mut self, rec: Option<EditUndo>, msg: String) -> String {
        let Some(rec) = rec else {
            edit_undo::clear();
            return msg;
        };
        let saved = edit_undo::save(&rec);
        let note = self.history.push(Action::Edit(rec));
        let mut out = match saved {
            Ok(()) => format!("{msg}  (u to undo)"),
            Err(e) => format!("{msg}  (u to undo until quit: {e})"),
        };
        if let Some(note) = note {
            out = format!("{out}  ({note})");
        }
        out
    }

    /// `u`: undo the newest action in the history. A cull op put back only in part stays on top (`u`
    /// retries the rest); an edit refused while its file is still unchanged stays too. What came back
    /// becomes redoable with `U`.
    fn undo(&mut self, ctx: &egui::Context) {
        let Some((action, attached)) = self.history.pop_undo() else {
            self.alert("nothing to undo".to_string());
            return;
        };
        match action {
            Action::Cull(op) => {
                let job = cull::plan_undo(&mut Some(op), attached);
                self.run_cull(job, CullAfter::Undo { attached }, ctx);
            }
            Action::Renamed { log, moves, kind } => {
                self.rename_undo(log, moves, kind, attached, ctx)
            }
            Action::Saved(saved) => match blik_core::save::undo(&saved) {
                Ok((msg, trashed)) => {
                    if self.verbose {
                        println!("blik: {msg}");
                    }
                    self.history.push_redo(Redo::Saved(trashed));
                    self.status = Some(msg);
                }
                Err(e) => {
                    if self.verbose {
                        println!("blik: undo save failed: {e}");
                    }
                    self.alert(e);
                }
            },
            Action::Export(ex) => {
                let (msg, _kept) = batch::undo_export(&ex.made);
                if self.verbose {
                    println!("blik: export undone {msg}");
                }
                // Kept files changed since the export: they are the user's now, never retried.
                self.history.push_redo(Redo::Export(batch::Export {
                    made: Vec::new(),
                    ..ex
                }));
                self.status = Some(msg);
            }
            Action::Edits(recs) => {
                let (msg, reverses, retry) = edit_undo::undo_all(&recs, &SystemTrash, false);
                self.stamp_undo("undo edits", reverses.len(), recs.len());
                for r in &reverses {
                    self.refresh_path(r.path());
                }
                if !retry.is_empty() {
                    self.history
                        .push_back_failed(Action::Edits(retry), attached);
                }
                if !reverses.is_empty() {
                    self.history.push_redo(Redo::Edits(reverses));
                }
                self.status = Some(msg);
            }
            Action::Edit(rec) => match edit_undo::undo(&rec, &SystemTrash, false) {
                Ok((msg, reverse)) => {
                    self.stamp_undo("undo edit", 1, 1);
                    edit_undo::clear();
                    self.refresh_path(rec.path());
                    self.history.push_redo(Redo::Edit(reverse));
                    self.status = Some(msg);
                }
                Err(e) => {
                    self.stamp_undo("undo edit", 0, 1);
                    if rec.still_matches() {
                        self.history.push_back_failed(Action::Edit(rec), attached);
                    } else {
                        edit_undo::clear();
                    }
                    self.alert(e);
                }
            },
        }
    }

    /// `U`: redo what the last undo brought back (until a new action or a folder switch).
    fn redo(&mut self, ctx: &egui::Context) {
        let Some(r) = self.history.pop_redo() else {
            self.alert("nothing to redo".to_string());
            return;
        };
        match r {
            Redo::Cull(r) => {
                let job = cull::plan_redo(&self.playlist, &r, &self.companions);
                self.run_cull(job, CullAfter::Redo, ctx);
            }
            Redo::Renamed(moves, kind) => self.rename_redo(moves, kind, ctx),
            Redo::Saved(saved) => match blik_core::save::redo(&saved) {
                Ok((msg, back)) => {
                    if self.verbose {
                        println!("blik: {msg}");
                    }
                    let note = self.history.push_keep_redo(Action::Saved(back));
                    self.status = Some(match note {
                        Some(n) => format!("{msg}  ({n})"),
                        None => msg,
                    });
                }
                Err(e) => self.alert(e),
            },
            Redo::Export(ex) => {
                if self.export.is_some() {
                    self.history.push_redo(Redo::Export(ex));
                    self.alert("an export is still running".to_string());
                } else {
                    self.run_export(ex.job, ex.items, true, ctx);
                }
            }
            Redo::Edits(recs) => {
                let (mut msg, reverses, retry) = edit_undo::undo_all(&recs, &SystemTrash, true);
                self.stamp_undo("redo edits", reverses.len(), recs.len());
                for r in &reverses {
                    self.refresh_path(r.path());
                }
                if !retry.is_empty() {
                    self.history.push_redo(Redo::Edits(retry));
                }
                if !reverses.is_empty() {
                    if let Some(n) = self.history.push_keep_redo(Action::Edits(reverses)) {
                        msg = format!("{msg}  ({n})");
                    }
                }
                self.status = Some(msg);
            }
            Redo::Edit(rec) => match edit_undo::undo(&rec, &SystemTrash, true) {
                Ok((msg, reverse)) => {
                    self.stamp_undo("redo edit", 1, 1);
                    let msg = match edit_undo::save(&reverse) {
                        Ok(()) => msg,
                        Err(e) => format!("{msg}  (u to undo until quit: {e})"),
                    };
                    self.refresh_path(rec.path());
                    let note = self.history.push_keep_redo(Action::Edit(reverse));
                    self.status = Some(match note {
                        Some(n) => format!("{msg}  ({n})"),
                        None => msg,
                    });
                }
                Err(e) => {
                    self.stamp_undo("redo edit", 0, 1);
                    if rec.still_matches() {
                        self.history.push_redo(Redo::Edit(rec));
                    }
                    self.alert(e);
                }
            },
        }
    }

    /// `--verbose`: `blik: undo edit: 1/1 back` - counts only, no file names.
    fn stamp_undo(&self, what: &str, back: usize, of: usize) {
        if self.verbose {
            println!("blik: {what}: {back}/{of} back");
        }
    }

    /// The file at `path` changed on disk: if it is in the list, drop its cached pixels.
    fn refresh_path(&mut self, path: &Path) {
        let id = self
            .playlist
            .items()
            .iter()
            .find(|it| it.source.path() == Some(path))
            .map(|it| it.id);
        if let Some(id) = id {
            self.after_disk_edit(id);
        }
    }

    /// After a successful on-disk edit of image `id`: drop every cache holding the old pixels and
    /// re-center prefetch, so the next frame re-decodes the written file.
    fn after_disk_edit(&mut self, id: ItemId) {
        self.prefetch.forget(id);
        self.thumbs.forget(id);
        self.grid_tex.remove(&id);
        self.loupe_full = None;
        if self.tex_key.map(|(k, _, _)| k) == Some(id) {
            self.tex = None;
            self.tiles = None;
            self.tex_key = None;
        }
        self.refocus();
    }

    /// Enter crop mode (alt+c, viewer only): needs a decoded on-disk JPEG/PNG. The rect is framed on
    /// the DISPLAY image; `edit::crop_grid` gives the snap grid for the origin (JPEG MCU, 1x1 PNG).
    fn enter_crop(&mut self) {
        if self.mode != Mode::Viewer || self.crop.is_some() || self.disk_busy() {
            return;
        }
        let Some(item) = self.playlist.current() else {
            return;
        };
        let Some(path) = item.source.path().map(Path::to_path_buf) else {
            self.alert("crop needs a file on disk".to_string());
            return;
        };
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if !matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
            self.alert(format!(
                "write-back is lossless-only (JPEG, PNG) - .{ext} kept as is"
            ));
            return;
        }
        if self.tex.is_none() && self.tiles.is_none() {
            self.alert("crop: wait for the image to decode".to_string());
            return;
        }
        let (w, h) = self.tex_dims;
        let dims = if self.view.rotation_quarters % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        };
        let grid = crop_grid(&path, self.view.rotation_quarters);
        self.status = Some(if grid.0 > 1 || grid.1 > 1 {
            format!(
                "crop: drag to frame (origin snaps to the {}x{} grid) - Enter writes, Esc cancels",
                grid.0, grid.1
            )
        } else {
            "crop: drag to frame - Enter writes, Esc cancels".to_string()
        });
        self.crop = Some(CropState {
            rect: None,
            grid,
            dims,
            drag: None,
        });
    }

    /// Enter in crop mode: write the framed region to disk and leave the mode. A failure (for
    /// example an unaligned JPEG under a rotated view) keeps the mode up so the user can adjust.
    fn apply_crop(&mut self, ctx: &egui::Context) {
        if self.disk_busy() {
            return;
        }
        let Some(rect) = self.crop.as_ref().and_then(|c| c.rect) else {
            self.alert("crop: drag to frame a region first".to_string());
            return;
        };
        let Some(item) = self.playlist.current() else {
            return;
        };
        let id = item.id;
        let Some(path) = item.source.path().map(Path::to_path_buf) else {
            return;
        };
        let (quarters, policy) = (self.view.rotation_quarters, self.undo_policy);
        self.run_edit(id, quarters, ctx, move || {
            EditDone::Crop(write_crop_undoable(
                &path,
                rect,
                quarters,
                policy,
                &SystemTrash,
            ))
        });
    }

    /// The display-image -> screen transform the viewer paints with: (center, scale, display dims).
    /// Shared by the crop pointer handling and the crop overlay so both see the same geometry.
    fn view_transform(&self, viewport: egui::Rect, dims: (u32, u32)) -> (egui::Pos2, f32) {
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

    /// Crop-mode pointer handling: press starts a draw / grab / handle-resize, drag updates the rect
    /// (modifiers applied live), release ends the gesture. All math in display-image pixels.
    fn crop_pointer(&mut self, resp: &egui::Response, viewport: egui::Rect, mods: egui::Modifiers) {
        let (center, scale) = {
            let Some(cs) = self.crop.as_ref() else { return };
            self.view_transform(viewport, cs.dims)
        };
        let Some(cs) = self.crop.as_mut() else { return };
        let (dw, dh) = (cs.dims.0 as f32, cs.dims.1 as f32);
        let to_img = |p: egui::Pos2| {
            (
                (p.x - center.x) / scale + dw / 2.0,
                (p.y - center.y) / scale + dh / 2.0,
            )
        };
        let to_screen = |x: f32, y: f32| {
            egui::pos2(
                (x - dw / 2.0) * scale + center.x,
                (y - dh / 2.0) * scale + center.y,
            )
        };
        if resp.drag_started() {
            if let Some(p) = resp.interact_pointer_pos() {
                let ip = to_img(p);
                cs.drag = Some(match cs.rect {
                    Some(r) => {
                        let mut hit = None;
                        for hx in [-1i8, 0, 1] {
                            for hy in [-1i8, 0, 1] {
                                if hx == 0 && hy == 0 {
                                    continue;
                                }
                                let px = match hx {
                                    -1 => r.x as f32,
                                    0 => r.x as f32 + r.w as f32 / 2.0,
                                    _ => (r.x + r.w) as f32,
                                };
                                let py = match hy {
                                    -1 => r.y as f32,
                                    0 => r.y as f32 + r.h as f32 / 2.0,
                                    _ => (r.y + r.h) as f32,
                                };
                                if to_screen(px, py).distance(p) <= 12.0 {
                                    hit = Some((hx, hy));
                                }
                            }
                        }
                        let inside = ip.0 >= r.x as f32
                            && ip.0 < (r.x + r.w) as f32
                            && ip.1 >= r.y as f32
                            && ip.1 < (r.y + r.h) as f32;
                        match hit {
                            Some(handle) => CropDrag::Resize { handle, orig: r },
                            None if inside => CropDrag::Grab {
                                grab: (ip.0 - r.x as f32, ip.1 - r.y as f32),
                                orig: r,
                            },
                            None => CropDrag::Draw { anchor: ip },
                        }
                    }
                    None => CropDrag::Draw { anchor: ip },
                });
            }
        }
        if resp.dragged() {
            if let (Some(drag), Some(p)) = (&cs.drag, resp.interact_pointer_pos()) {
                let cur = to_img(p);
                let fr = match drag {
                    CropDrag::Draw { anchor } => drag_rect(*anchor, cur, &mods, &self.crop_aspects),
                    CropDrag::Grab { grab, orig } => {
                        let x0 = (cur.0 - grab.0).clamp(0.0, dw - orig.w as f32);
                        let y0 = (cur.1 - grab.1).clamp(0.0, dh - orig.h as f32);
                        (x0, y0, x0 + orig.w as f32, y0 + orig.h as f32)
                    }
                    CropDrag::Resize { handle, orig } => {
                        let (hx, hy) = *handle;
                        if hx != 0 && hy != 0 {
                            // A corner behaves like drawing from the OPPOSITE corner, so the
                            // modifier grammar applies naturally.
                            let ax = if hx < 0 {
                                (orig.x + orig.w) as f32
                            } else {
                                orig.x as f32
                            };
                            let ay = if hy < 0 {
                                (orig.y + orig.h) as f32
                            } else {
                                orig.y as f32
                            };
                            drag_rect((ax, ay), cur, &mods, &self.crop_aspects)
                        } else if hx != 0 {
                            // Edge: only that edge follows; the other axis keeps its bounds.
                            let ax = if hx < 0 {
                                (orig.x + orig.w) as f32
                            } else {
                                orig.x as f32
                            };
                            (
                                ax.min(cur.0),
                                orig.y as f32,
                                ax.max(cur.0),
                                (orig.y + orig.h) as f32,
                            )
                        } else {
                            let ay = if hy < 0 {
                                (orig.y + orig.h) as f32
                            } else {
                                orig.y as f32
                            };
                            (
                                orig.x as f32,
                                ay.min(cur.1),
                                (orig.x + orig.w) as f32,
                                ay.max(cur.1),
                            )
                        }
                    }
                };
                if let Some(r) = clamp_snap(fr, cs.dims, cs.grid) {
                    cs.rect = Some(r);
                }
            }
        }
        if resp.drag_stopped() {
            cs.drag = None;
        }
    }

    /// Toggle between the single-image viewer and the grid overview. Returning to the viewer re-centers the
    /// prefetch window on the (possibly moved) grid cursor.
    fn toggle_grid(&mut self) {
        self.mode = match self.mode {
            Mode::Grid => Mode::Viewer,
            _ => Mode::Grid,
        };
        if self.mode == Mode::Viewer {
            self.on_current_changed();
        }
        // For headless key checks (the mpv profile's F8 / Shift+Enter, D-155).
        if self.verbose {
            println!(
                "blik: grid {}",
                if self.mode == Mode::Grid { "on" } else { "off" }
            );
        }
    }

    /// A line that stays until the next command: a failure, a refusal, a wait (H-59).
    /// shift+l (T-093): off, then each LUT in `luts/` by name, then off again; the status line
    /// names it. A preview only: the file on disk never changes.
    fn lut_next(&mut self) {
        #[cfg(feature = "wasm")]
        if self.show_lut {
            let mut warn = None;
            if self.luts.is_none() {
                let Some(dir) = blik_core::lut::dir() else {
                    self.alert("no LUTs: blik has no config folder");
                    return;
                };
                let mut good = Vec::new();
                let mut bad = Vec::new();
                for (name, lut) in blik_core::lut::load_dir(&dir) {
                    match lut {
                        Ok(l) => good.push((name, std::sync::Arc::new(l.block()))),
                        Err(e) => {
                            eprintln!("blik: lut {name}: {e}");
                            bad.push(format!("{name}: {e}"));
                        }
                    }
                }
                // loud; the good ones still cycle
                warn = bad
                    .first()
                    .map(|first| format!("{} LUT(s) not read, first {first}", bad.len()));
                if good.is_empty() {
                    self.alert(warn.unwrap_or_else(|| {
                        format!("no LUTs: put .cube files in {}", dir.display())
                    }));
                    return;
                }
                self.luts = Some(good);
            }
            let n = self.luts.as_ref().map_or(0, Vec::len);
            self.lut_on = match self.lut_on {
                None => Some(0),
                Some(i) if i + 1 < n => Some(i + 1),
                Some(_) => None,
            };
            match self.lut_on {
                Some(i) => {
                    let name = self
                        .luts
                        .as_ref()
                        .map(|l| l[i].0.clone())
                        .unwrap_or_default();
                    let tiled = if self.tiles.is_some() {
                        ", not on a tiled strip"
                    } else {
                        ""
                    };
                    let line = format!("LUT: {name} (preview, not saved{tiled})");
                    match warn {
                        Some(w) => self.alert(format!("{line}; {w}")),
                        None => self.status = Some(line),
                    }
                }
                None => {
                    self.luts = None;
                    self.status = Some("LUT off".to_string());
                }
            }
            return;
        }
        self.alert("LUT preview is off: [plugins] wasm and lut");
    }

    /// The shown frame through the LUT that is on (T-093), shrunk to `max_tex` first so the plugin
    /// works on no more pixels than the screen gets; None when no LUT is on or it failed (the
    /// failure is said, and the LUT turned off).
    fn lut_preview(&mut self, img: &blik_core::DecodedImage) -> Option<blik_core::DecodedImage> {
        #[cfg(feature = "wasm")]
        if let Some(i) = self.lut_on {
            let (name, block) = self.luts.as_ref()?.get(i)?.clone();
            let t = Instant::now();
            let mut copy = if img.width > self.max_tex || img.height > self.max_tex {
                blik_core::downscale_to_fit(img, self.max_tex)
            } else {
                img.clone()
            };
            let rt = self.plugin_rt.get_or_insert_with(|| {
                blik_core::plugin::Runtime::new().map_err(|e| e.to_string())
            });
            let res = match rt {
                Ok(rt) => rt.lut(&mut copy, &block).map_err(|e| e.to_string()),
                Err(e) => Err(e.clone()),
            };
            if self.verbose {
                println!(
                    "blik: lut {name} {}x{} {:.1} ms{}",
                    copy.width,
                    copy.height,
                    t.elapsed().as_secs_f64() * 1000.0,
                    res.as_ref()
                        .err()
                        .map(|e| format!(" ({e})"))
                        .unwrap_or_default()
                );
            }
            return match res {
                Ok(_) => Some(copy),
                Err(e) => {
                    self.lut_on = None;
                    self.luts = None;
                    self.alert(format!("LUT {name}: {e}"));
                    None
                }
            };
        }
        #[cfg(not(feature = "wasm"))]
        let _ = img;
        None
    }

    /// shift+f (T-092): focus peaking and clipping on / off; the status line says which colour is what.
    /// A preview only: the file on disk never changes.
    fn peaking_toggle(&mut self) {
        #[cfg(feature = "wasm")]
        if self.show_peaking {
            self.peaking_on = !self.peaking_on;
            self.status = Some(if self.peaking_on {
                let tiled = if self.tiles.is_some() {
                    ", not on a tiled strip"
                } else {
                    ""
                };
                format!(
                    "Focus peaking: sharp edges green, blown red, crushed blue (preview, not saved{tiled})"
                )
            } else {
                "Focus peaking off".to_string()
            });
            return;
        }
        self.alert("Focus peaking is off: [plugins] wasm and peaking");
    }

    /// `img` (the shown frame, or its LUT preview) with focus peaking and clipping marked (T-092),
    /// shrunk to `max_tex` first; None when peaking is off or failed (the failure is said, and
    /// peaking turned off).
    fn peaking_preview(
        &mut self,
        img: &blik_core::DecodedImage,
    ) -> Option<blik_core::DecodedImage> {
        #[cfg(feature = "wasm")]
        if self.peaking_on {
            let t = Instant::now();
            let mut copy = if img.width > self.max_tex || img.height > self.max_tex {
                blik_core::downscale_to_fit(img, self.max_tex)
            } else {
                img.clone()
            };
            let rt = self.plugin_rt.get_or_insert_with(|| {
                blik_core::plugin::Runtime::new().map_err(|e| e.to_string())
            });
            let res = match rt {
                Ok(rt) => rt.peaking(&mut copy).map_err(|e| e.to_string()),
                Err(e) => Err(e.clone()),
            };
            if self.verbose {
                println!(
                    "blik: peaking {}x{} {:.1} ms{}",
                    copy.width,
                    copy.height,
                    t.elapsed().as_secs_f64() * 1000.0,
                    res.as_ref()
                        .err()
                        .map(|e| format!(" ({e})"))
                        .unwrap_or_default()
                );
            }
            return match res {
                Ok(_) => Some(copy),
                Err(e) => {
                    self.peaking_on = false;
                    self.alert(format!("Focus peaking: {e}"));
                    None
                }
            };
        }
        #[cfg(not(feature = "wasm"))]
        let _ = img;
        None
    }

    /// shift+o (T-164, D-253; T-232, D-280; T-327, D-341 R4): sharpest first, measured by the folder
    /// pass, then by colour (the pass's largest swatch), then by capture time, then the list's own
    /// order again. The pass starts at the first shift+o on a list and keeps running when the order
    /// goes back (its numbers serve alt+m). A step whose plugin is off (or a build without plugins)
    /// is left out, and the line says so; the time step needs no plugin.
    fn sort_next(&mut self, ctx: &egui::Context) {
        if self.sharp_base.is_some() && self.sort_by == SortBy::Colour {
            self.sort_by_time(ctx, "");
            return;
        }
        if self.sharp_base.is_some() && self.sort_by == SortBy::Sharp && !self.show_colours {
            self.sort_by_time(
                ctx,
                " (by colour needs the colours plugin: [plugins] wasm, colours)",
            );
            return;
        }
        if self.sharp_base.is_some() && self.sort_by == SortBy::Sharp && self.show_colours {
            self.sort_by = SortBy::Colour;
            self.apply_sharp_order();
            self.status = Some(match self.sharp_state {
                blik_core::sharpness::PassState::Running { done, total } => {
                    format!("order: by colour, measuring {done} / {total} ...")
                }
                _ => "order: by colour".into(),
            });
            if self.verbose {
                println!("blik: order by colour");
            }
            return;
        }
        if self.sharp_base.is_some() {
            self.order_list_own();
            return;
        }
        #[cfg(not(feature = "wasm"))]
        {
            self.sort_by_time(
                ctx,
                " (sharpest first and by colour need a build with plugins, cargo feature `wasm`)",
            );
        }
        #[cfg(feature = "wasm")]
        {
            use blik_core::sharpness::PassState;
            if !self.show_assess {
                self.sort_by_time(
                    ctx,
                    " (sharpest first needs the assess plugin: [plugins] wasm, assess)",
                );
                return;
            }
            if let Err(e) = self.start_sharp_pass(ctx) {
                self.alert(format!("sort by sharpness: {e}"));
                return;
            }
            // with a filter on, the hidden pictures keep their places in the base (T-200)
            self.sharp_base = Some(self.own_order_all());
            self.apply_sharp_order();
            self.status = Some(match self.sharp_state {
                PassState::Running { done, total } => {
                    format!("sharpest first: measuring {done} / {total} ...")
                }
                _ => "sharpest first".into(),
            });
            if self.verbose {
                println!("blik: order sharpest first");
            }
        }
    }

    /// shift+o back to the list's own order, from any of its other states (and `order_list`).
    fn order_list_own(&mut self) {
        if let Some(base) = self.sharp_base.take() {
            self.sort_by = SortBy::Sharp;
            self.playlist.reorder(&base);
            self.after_reorder();
        }
        self.status = Some("order: the list's own".into());
        if self.verbose {
            println!("blik: order list");
        }
    }

    /// shift+o's time step (T-327, D-341 R4): oldest first by capture time (EXIF, else the file's
    /// time), read on the workers; `skipped` names a step left out on the way here.
    fn sort_by_time(&mut self, ctx: &egui::Context, skipped: &str) {
        if self.cap_pass.is_none() && self.cap_note.is_none() {
            if let Err(e) = self.start_time_pass(ctx) {
                self.alert(format!("order by time: {e}"));
                return;
            }
        }
        if self.sharp_base.is_none() {
            // with a filter on, the hidden pictures keep their places in the base (T-200)
            self.sharp_base = Some(self.own_order_all());
        }
        self.sort_by = SortBy::Time;
        self.apply_sharp_order();
        self.status = Some(match &self.cap_pass {
            Some(run) => format!(
                "order: by time, reading {} / {} ...{skipped}",
                units::count(run.pass.done(), run.pass.total()),
                run.pass.total()
            ),
            None => format!(
                "order: by time{}{skipped}",
                self.cap_note.as_deref().unwrap_or("")
            ),
        });
        if self.verbose {
            println!("blik: order by time{skipped}");
        }
    }

    /// T-328 (D-341 R5): the shown list's time groups, only in shift+o's time order (the list is then
    /// oldest first, so a gap is a pause in shooting); none in any other order.
    fn refresh_groups(&mut self) {
        self.group_starts.clear();
        if self.sharp_base.is_none() || self.sort_by != SortBy::Time {
            return;
        }
        let times: Vec<Option<blik_core::organize::CaptureDate>> = self
            .playlist
            .items()
            .iter()
            .map(|it| {
                it.source
                    .path()
                    .and_then(|p| self.cap_times.get(p).copied().flatten())
            })
            .collect();
        self.group_starts = blik_core::capture::group_starts(&times, self.group_gap_s);
    }

    /// ctrl+right / ctrl+left (T-328, D-341 R5): the first picture of the next / previous time group;
    /// the plate names the group the cursor lands in.
    fn group_jump(&mut self, forward: bool) {
        let len = self.playlist.len();
        let cursor = self.playlist.cursor();
        let Some((g, _, _)) = blik_core::capture::group_of(&self.group_starts, len, cursor) else {
            self.alert("time groups: in the time order only (shift+o until \"order: by time\")");
            return;
        };
        let target = if forward {
            self.group_starts.get(g + 1).copied()
        } else {
            g.checked_sub(1).map(|k| self.group_starts[k])
        };
        let Some(target) = target else {
            let end = if forward { "the last" } else { "the first" };
            self.status = Some(format!("{end} time group"));
            if self.verbose {
                println!("blik: group jump: {end} time group already");
            }
            return;
        };
        self.go(target);
        let at = self.playlist.cursor();
        if let Some((g, first, size)) = blik_core::capture::group_of(&self.group_starts, len, at) {
            let of = self.group_starts.len();
            let pictures = if size == 1 { "picture" } else { "pictures" };
            self.status = Some(format!("group {} of {of}, {size} {pictures}", g + 1));
            if self.verbose {
                println!(
                    "blik: group {} of {of}, {size} {pictures}, first at {}",
                    g + 1,
                    first + 1
                );
            }
        }
    }

    /// The capture-time pass over the whole list, the pictures a filter hides included (T-327).
    fn start_time_pass(&mut self, ctx: &egui::Context) -> std::io::Result<()> {
        let mut paths: Vec<PathBuf> = self
            .playlist
            .items()
            .iter()
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        paths.extend(self.list_filter.aside_paths());
        let wake = ctx.clone();
        let pass = blik_core::capture::Pass::start(paths, self.sharp_workers, move || {
            wake.request_repaint()
        })?;
        let now = Instant::now();
        self.cap_pass = Some(TimeRun {
            pass,
            started: now,
            sorted_at: now,
            dirty: false,
            exif: 0,
            file_time: 0,
            without: 0,
        });
        Ok(())
    }

    /// Each frame while the time pass runs: its reads into `cap_times`, the order again at most
    /// every `TIME_RESORT` and at the end, the plate's line.
    fn poll_time_pass(&mut self) {
        use blik_core::capture::Source;
        let Some(mut run) = self.cap_pass.take() else {
            return;
        };
        let got = run.pass.take();
        let landed = !got.is_empty();
        for r in got {
            match r.captured.map(|c| c.source) {
                Some(Source::Exif) => run.exif += 1,
                Some(Source::FileTime) => run.file_time += 1,
                None => run.without += 1,
            }
            self.cap_times.insert(r.path, r.captured.map(|c| c.date));
            run.dirty = true;
        }
        let finished = run.pass.finished();
        let by_time = self.sharp_base.is_some() && self.sort_by == SortBy::Time;
        if by_time && run.dirty && (finished || run.sorted_at.elapsed() >= TIME_RESORT) {
            self.apply_sharp_order();
            run.sorted_at = Instant::now();
            run.dirty = false;
        }
        if finished {
            let mut note = Vec::new();
            if run.file_time > 0 {
                note.push(format!("{} by the file's time", run.file_time));
            }
            if run.without > 0 {
                note.push(format!("{} without a time, last", run.without));
            }
            let note = if note.is_empty() {
                String::new()
            } else {
                format!(" ({})", note.join(", "))
            };
            if self.verbose {
                println!(
                    "blik: time pass {} read, {} by EXIF, {} by file time, {} without, {:.0} ms",
                    run.pass.total(),
                    run.exif,
                    run.file_time,
                    run.without,
                    run.started.elapsed().as_secs_f64() * 1000.0
                );
            }
            if by_time {
                self.status = Some(format!("order: by time{note}"));
            }
            self.cap_note = Some(note);
            return;
        }
        if landed && by_time {
            self.status = Some(format!(
                "order: by time, reading {} / {} ...",
                units::count(run.pass.done(), run.pass.total()),
                run.pass.total()
            ));
        }
        self.cap_pass = Some(run);
    }

    /// The folder pass over the list (T-164), unless it already ran or runs for this list: shift+o
    /// and alt+d start it.
    #[cfg(feature = "wasm")]
    fn start_sharp_pass(&mut self, ctx: &egui::Context) -> std::io::Result<()> {
        use blik_core::sharpness::{Pass, PassState};
        if self.sharp_pass.is_some() || self.sharp_state != PassState::None {
            return Ok(());
        }
        // the shown pictures first, then those a filter hides (T-200): the order covers them all
        let mut paths: Vec<PathBuf> = self
            .playlist
            .items()
            .iter()
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        paths.extend(self.list_filter.aside_paths());
        let total = paths.len();
        let wake = ctx.clone();
        let pass = Pass::start(
            paths,
            self.sharp_results.stamps(),
            self.sharp_workers,
            blik_core::sharpness::Extra {
                screenshot: self.show_screenshot,
                colours: self.show_colours,
            },
            move || wake.request_repaint(),
        )?;
        let now = Instant::now();
        self.sharp_state = PassState::Running { done: 0, total };
        self.sharp_pass = Some(SharpRun {
            pass,
            started: now,
            sorted_at: now,
            dirty: false,
            measured: 0,
            without: 0,
            unchanged: 0,
            measure_ms: 0.0,
            longest_frame: Duration::ZERO,
        });
        Ok(())
    }

    /// Sort the list sharpest first over `sharp_base` (the list's own order): pictures without a
    /// number follow in that order. Ids that left the list drop out of the base; ids that arrived
    /// join its end.
    fn apply_sharp_order(&mut self) {
        let Some(base) = self.sharp_base.as_mut() else {
            return;
        };
        let mut present: std::collections::HashSet<ItemId> =
            self.playlist.items().iter().map(|it| it.id).collect();
        // the pictures a filter hides keep their places in the base (T-200)
        present.extend(self.list_filter.aside_ids());
        base.retain(|id| present.contains(id));
        let known: std::collections::HashSet<ItemId> = base.iter().copied().collect();
        base.extend(
            self.playlist
                .items()
                .iter()
                .map(|it| it.id)
                .filter(|id| !known.contains(id)),
        );
        // by id once per ordering, not a scan of the list per picture
        let mut by_id = self.list_filter.aside_by_id();
        by_id.extend(self.playlist.items().iter().map(|it| (it.id, it)));
        let path_of = |id: &ItemId| by_id.get(id).and_then(|it| it.source.path());
        let order = match self.sort_by {
            SortBy::Sharp => {
                let values: Vec<Option<f32>> = base
                    .iter()
                    .map(|id| path_of(id).and_then(|p| self.sharp_results.sharpness(p)))
                    .collect();
                blik_core::sharpness::order(&values)
            }
            SortBy::Colour => {
                let swatches: Vec<Option<[u8; 3]>> = base
                    .iter()
                    .map(|id| path_of(id).and_then(|p| self.sharp_results.swatch(p)))
                    .collect();
                blik_core::sharpness::colour_order(&swatches)
            }
            SortBy::Time => {
                let times: Vec<Option<blik_core::organize::CaptureDate>> = base
                    .iter()
                    .map(|id| path_of(id).and_then(|p| self.cap_times.get(p).copied().flatten()))
                    .collect();
                blik_core::capture::time_order(&times)
            }
        };
        let ids: Vec<ItemId> = order.into_iter().map(|i| base[i]).collect();
        self.playlist.reorder(&ids);
        self.after_reorder();
    }

    /// The list's order changed under the cursor (which stays on its picture): the prefetch window
    /// follows, the grid scrolls to the cursor.
    fn after_reorder(&mut self) {
        self.refresh_groups();
        self.sharp_len = self.playlist.len();
        self.grid_scroll_to_cursor = true;
        self.refocus();
    }

    /// Each frame: the pass's landings, and the order again after an undo or a new file.
    fn poll_sharpness(&mut self) {
        #[cfg(feature = "wasm")]
        self.poll_pass();
        self.poll_time_pass();
        if self.sharp_base.is_some() && self.playlist.len() != self.sharp_len {
            self.apply_sharp_order();
        }
    }

    #[cfg(feature = "wasm")]
    fn poll_pass(&mut self) {
        use blik_core::sharpness::PassState;
        let Some(mut run) = self.sharp_pass.take() else {
            return;
        };
        run.longest_frame = run.longest_frame.max(self.frame_start.elapsed());
        let got = run.pass.take();
        let landed = !got.is_empty();
        for l in got {
            if l.skipped {
                run.unchanged += 1;
                continue;
            }
            run.measure_ms += l.ms;
            match l.stamp {
                Some(stamp) => {
                    let n = l.sharpness.ok();
                    if n.is_some() {
                        run.measured += 1;
                    } else {
                        run.without += 1;
                    }
                    let measured = blik_core::sharpness::Measured {
                        sharpness: n,
                        dhash: l.dhash,
                        screenshot: l.screenshot,
                        swatch: l.swatch,
                    };
                    self.sharp_results.insert(l.path, stamp, measured);
                }
                None => run.without += 1,
            }
            run.dirty = true;
        }
        let (done, total) = (run.pass.done(), run.pass.total());
        let finished = run.pass.finished();
        self.sharp_state = if finished {
            PassState::Done
        } else {
            PassState::Running { done, total }
        };
        let sorted = self.sharp_base.is_some();
        if sorted && run.dirty && (finished || run.sorted_at.elapsed() >= SHARP_RESORT) {
            self.apply_sharp_order();
            run.sorted_at = Instant::now();
            run.dirty = false;
        }
        let what = match (sorted, self.sort_by) {
            (true, SortBy::Sharp) => "sharpest first",
            (true, SortBy::Colour) => "by colour",
            (true, SortBy::Time) | (false, _) => "sharpness",
        };
        if finished {
            if self.verbose {
                let each = run.measure_ms / (run.measured + run.without).max(1) as f64;
                println!(
                    "blik: sharpness pass {} measured, {} without a number, {} unchanged, {:.0} ms, \
                     {each:.1} ms each, longest frame {:.1} ms",
                    run.measured,
                    run.without,
                    run.unchanged,
                    run.started.elapsed().as_secs_f64() * 1000.0,
                    run.longest_frame.as_secs_f64() * 1000.0
                );
            }
            self.status = Some(format!(
                "{what}: {} of {total} measured",
                run.measured + run.unchanged
            ));
            if std::mem::take(&mut self.keep_sharp_pending) {
                self.keep_sharpest_now();
            }
            return;
        }
        if landed {
            self.status = Some(format!("{what}: measuring {done} / {total} ..."));
        }
        self.sharp_pass = Some(run);
    }

    /// alt+m (T-164, D-253): mark every picture less sharp than the shown one; the marks it finds
    /// set are added to those already there. Refused until the pass is done.
    fn mark_below(&mut self) {
        let ids: Vec<ItemId> = self.playlist.items().iter().map(|it| it.id).collect();
        let values: Vec<Option<f32>> = self
            .playlist
            .items()
            .iter()
            .map(|it| {
                it.source
                    .path()
                    .and_then(|p| self.sharp_results.sharpness(p))
            })
            .collect();
        let shown = self.playlist.cursor();
        match blik_core::sharpness::below(self.sharp_state, &values, shown) {
            Ok(below) => {
                for &i in &below {
                    if !self.playlist.is_marked(ids[i]) {
                        self.playlist.mark_toggle(ids[i]);
                    }
                }
                let line = values[shown].unwrap_or_default();
                self.status = Some(format!(
                    "{} below sharp {line:.0} marked ({} marked)",
                    below.len(),
                    self.playlist.marked_count()
                ));
                if self.verbose {
                    let at: Vec<String> = below.iter().map(usize::to_string).collect();
                    println!(
                        "blik: mark_below {} marked at positions {}",
                        below.len(),
                        at.join(" ")
                    );
                }
            }
            Err(refusal) => {
                let line = refusal.line();
                if self.verbose {
                    println!("blik: mark_below refused: {line}");
                }
                self.alert(line);
            }
        }
    }

    /// alt+d (T-101, D-271): every picture of a near-duplicate group but its sharpest is marked,
    /// added to the marks already there. The pass starts when the list is not measured, and the
    /// marks follow when it is done.
    fn mark_dupes_keep_sharpest(&mut self, ctx: &egui::Context) {
        #[cfg(not(feature = "wasm"))]
        {
            let _ = ctx;
            self.alert("keep the sharpest needs a build with plugins (cargo feature `wasm`)");
        }
        #[cfg(feature = "wasm")]
        {
            use blik_core::sharpness::PassState;
            if !self.show_assess {
                self.alert("alt+d: the assess plugin is off ([plugins] wasm, assess)");
                return;
            }
            if self.sharp_state == PassState::Done {
                self.keep_sharpest_now();
                return;
            }
            if let Err(e) = self.start_sharp_pass(ctx) {
                self.alert(format!("alt+d: {e}"));
                return;
            }
            self.keep_sharp_pending = true;
            if let PassState::Running { done, total } = self.sharp_state {
                self.status = Some(format!(
                    "alt+d: measuring {done} / {total}, the marks follow"
                ));
            }
            if self.verbose {
                println!("blik: mark_dupes_keep_sharpest waits for the pass");
            }
        }
    }

    /// alt+d's marks, the pass done.
    #[cfg(feature = "wasm")]
    fn keep_sharpest_now(&mut self) {
        let ids: Vec<ItemId> = self.playlist.items().iter().map(|it| it.id).collect();
        let (values, hashes): (Vec<Option<f32>>, Vec<Option<u64>>) = self
            .playlist
            .items()
            .iter()
            .map(|it| match it.source.path() {
                Some(p) => (self.sharp_results.sharpness(p), self.sharp_results.dhash(p)),
                None => (None, None),
            })
            .unzip();
        match blik_core::sharpness::keep_sharpest(
            self.sharp_state,
            &values,
            &hashes,
            blik_core::dupes::DEFAULT_THRESHOLD,
        ) {
            Ok(kept) => {
                for &i in &kept.marks {
                    if !self.playlist.is_marked(ids[i]) {
                        self.playlist.mark_toggle(ids[i]);
                    }
                }
                self.status = Some(if kept.groups == 0 {
                    "alt+d: no near duplicates in the list".to_string()
                } else {
                    format!(
                        "{} near duplicates marked, the sharpest of {} groups kept ({} marked)",
                        kept.marks.len(),
                        kept.groups,
                        self.playlist.marked_count()
                    )
                });
                if self.verbose {
                    let at: Vec<String> = kept.marks.iter().map(usize::to_string).collect();
                    println!(
                        "blik: mark_dupes_keep_sharpest {} marked in {} groups at positions {}",
                        kept.marks.len(),
                        kept.groups,
                        at.join(" ")
                    );
                }
            }
            Err(refusal) => {
                let line = refusal.line_for("alt+d");
                if self.verbose {
                    println!("blik: mark_dupes_keep_sharpest refused: {line}");
                }
                self.alert(line);
            }
        }
    }

    fn alert(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        if self.verbose {
            println!("blik: alert {msg}");
        }
        self.status = Some(msg);
        self.status_alert = true;
    }

    /// End of frame: start a new line's clock, fade an information line after `stays_for` it (one
    /// repaint wake at the fade, so an idle window draws nothing in between).
    fn settle_status(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.status_alert || self.status != self.status_shown {
            self.status_shown = self.status.clone();
            self.status_since = now;
            self.status_alert_shown = std::mem::take(&mut self.status_alert);
            self.status_sticky = self.status_alert_shown
                || self.status.as_deref().is_some_and(|s| s.contains(" ..."))
                || self.status_question_open();
            // which line the plate holds and whether it fades (h171: a question that faded)
            if self.verbose {
                if let Some(s) = self.status.as_deref() {
                    let how = if self.status_sticky {
                        "sticky"
                    } else {
                        "fades"
                    };
                    println!("blik: status line {how}: {s}");
                }
            }
        }
        let Some(line) = self.status.as_deref().filter(|_| !self.status_sticky) else {
            return;
        };
        match fade_left(line, now.duration_since(self.status_since)) {
            Some(left) => ctx.request_repaint_after(left),
            None => {
                self.status = None;
                self.status_shown = None;
                if self.verbose {
                    println!("blik: status faded");
                }
                ctx.request_repaint();
            }
        }
    }

    /// A question on the plate waits for its answer (T-388's close every tile): its line stays until it
    /// is answered, never faded (h171: a faded question's next click closed every tile unasked).
    fn status_question_open(&self) -> bool {
        #[cfg(feature = "video")]
        return self.tiles_question_open();
        #[cfg(not(feature = "video"))]
        false
    }

    /// Run one named command - the key -> command -> fn seam (DESIGN O-1).
    fn execute(&mut self, cmd: Command, ctx: &egui::Context) {
        // An alert stays until the next command (H-59); the command may set its own line.
        if self.status_sticky && !self.status.as_deref().is_some_and(|s| s.contains(" ...")) {
            self.status = None;
            self.status_shown = None;
            self.status_sticky = false;
            self.status_alert_shown = false;
        }
        // the card of the list's end (T-458) stands for its own key only
        if !matches!(cmd, Command::Next | Command::Prev) {
            self.list_end = None;
        }
        // Anything but an immediate write-back press drops a pending lossy confirm (write_edit itself
        // re-checks the image + op, so a different write key simply raises a fresh warning).
        if !matches!(
            cmd,
            Command::WriteRotateCW
                | Command::WriteRotateCCW
                | Command::WriteFlipHorizontal
                | Command::WriteFlipVertical
        ) {
            self.pending_lossy = None;
        }
        // D-333 (T-332): every guard in one function, which the palette's dimmed rows read too: a
        // view tile has no tree (D-260); compare (D-136) and the collage (D-141) keep their own
        // keys; a book's page is view-only (DESIGN 26); a spread's pair is two pictures (D-241); a
        // book in a folder's list is a file to cull, not a picture (D-237); a mode's command
        // outside its mode.
        if let Some(line) = self.refusal(cmd) {
            if self.verbose {
                println!("blik: {line}");
            }
            self.alert(line);
            return;
        }
        if !matches!(cmd, Command::ZoomIn | Command::ZoomOut) {
            self.zoom_settle();
        }
        let last = self.playlist.len().saturating_sub(1);
        match cmd {
            // by a spread while spreads apply (T-180, D-241)
            Command::Next | Command::Prev => self.step_list(cmd, ctx),
            Command::First => self.go(0),
            Command::Last => self.go(last),
            Command::ScrollPageDown
            | Command::ScrollPageUp
            | Command::ScrollTop
            | Command::ScrollBottom => {
                if !self.strip_key(cmd) {
                    match cmd {
                        Command::ScrollPageDown => self.go(self.step_target(1)),
                        Command::ScrollPageUp => self.go(self.step_target(-1)),
                        Command::ScrollTop => self.go(0),
                        _ => self.go(last),
                    }
                }
            }
            Command::ZoomIn => self.zoom_key(true),
            Command::ZoomOut => self.zoom_key(false),
            Command::Fit => self.view.reset(),
            Command::ScaleFit => self.view.set_mode(ScaleMode::Fit),
            Command::ScaleFill => self.view.set_mode(ScaleMode::Fill),
            Command::ScaleActual => self.view.set_mode(ScaleMode::Actual),
            Command::ScaleWidth => self.view.set_mode(ScaleMode::Width),
            Command::ScaleHeight => self.view.set_mode(ScaleMode::Height),
            Command::RotateCW => self.view.rotate_cw(),
            Command::RotateCCW => self.view.rotate_ccw(),
            Command::WriteRotateCW => self.write_edit(EditOp::RotateCW, ctx),
            Command::WriteRotateCCW => self.write_edit(EditOp::RotateCCW, ctx),
            Command::WriteFlipHorizontal => self.write_edit(EditOp::FlipHorizontal, ctx),
            Command::WriteFlipVertical => self.write_edit(EditOp::FlipVertical, ctx),
            Command::Crop => self.enter_crop(),
            Command::CompareToggle
            | Command::CompareSwap
            | Command::ComparePromote
            | Command::CompareBlink
            | Command::CompareFlip
            | Command::CompareLink
            | Command::CompareLinkMode
            | Command::ComparePin
            | Command::CompareUnpin
            | Command::CompareNextPane => self.compare_command(cmd),
            Command::CollageToggle
            | Command::CollageLayout
            | Command::CollageMore
            | Command::CollageFewer
            | Command::CollageLeft
            | Command::CollageRight
            | Command::CollageUp
            | Command::CollageDown
            | Command::CollagePageNext
            | Command::CollagePagePrev
            | Command::CollageSlideshowMode
            | Command::CollageOpen
            | Command::CollageLayoutTo(_) => self.collage_command(cmd),
            Command::TilesToggle
            | Command::TileNext
            | Command::TilePrev
            | Command::TileLeft
            | Command::TileRight
            | Command::TileUp
            | Command::TileDown
            | Command::TileFill
            | Command::TileClose
            | Command::TilesLayout
            | Command::TileBig
            | Command::TileMoveLeft
            | Command::TileMoveRight
            | Command::TileMoveUp
            | Command::TileMoveDown
            | Command::TileGrow
            | Command::TileShrink
            | Command::TilesPauseAll
            | Command::TilesSound
            | Command::TilesReorder
            | Command::TilesCloseAll
            | Command::ClipScreenNext
            | Command::ClipScreenPrev
            | Command::ClipPick
            | Command::ClipPickSame
            | Command::TilesLayoutTo(_) => {
                #[cfg(feature = "video")]
                self.tiles_command(cmd, ctx);
                #[cfg(not(feature = "video"))]
                self.alert(format!("{}: this build plays no videos", cmd.name()));
            }
            Command::SlideshowSlower | Command::SlideshowFaster => {
                let faster = cmd == Command::SlideshowFaster;
                self.slideshow_secs = blik_core::slideshow::stepped(
                    self.slideshow_secs,
                    self.slideshow_cfg.step,
                    faster,
                );
                self.status = Some(format!("slideshow {:.1} s", self.slideshow_secs));
                if self.verbose {
                    println!("blik: slideshow_secs={:.1}", self.slideshow_secs);
                }
            }
            Command::SlideshowShuffle => {
                let on = !self.slide_order.shuffle;
                self.slide_order.set_shuffle(on);
                self.status = Some(if on {
                    "slideshow shuffled (each picture once a round)".to_string()
                } else {
                    "slideshow in order".to_string()
                });
            }
            Command::Shrink => {
                let n = self.batch_cfg.shrink_size;
                let op = batch::Op::Shrink {
                    size: (n, n),
                    fill: None,
                    max_bytes: None,
                };
                self.start_export(op, None, false, ctx);
            }
            Command::CopyImage | Command::CopyPath => {
                self.copy_to_clipboard(cmd == Command::CopyImage)
            }
            Command::Reload => self.reload_shown(),
            Command::OpenWithMenu => {
                if self.playlist.current().is_some() {
                    self.open_menu = Some(blik_core::open_with::menu(&self.open_with));
                }
            }
            Command::OpenWith(n) => match self.open_with.get(usize::from(n) - 1).cloned() {
                Some(entry) => self.open_with_entry(&entry, ctx),
                None => self.alert(format!(
                    "open_with_{n}: no [open_with] entry {n} in the config (o lists the apps)"
                )),
            },
            Command::ToggleFullscreen => {
                let on = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!on));
                if on {
                    if let Some(m) = self.pre_fullscreen_mode.take() {
                        self.view.set_mode(m);
                    }
                } else {
                    self.pre_fullscreen_mode = Some(self.view.mode);
                    self.view.set_mode(self.fullscreen_fit);
                }
            }
            // mpv's Esc (D-154): leave fullscreen; windowed, nothing. Over the tiles a filled tile
            // goes back to its cell first (T-207, D-259).
            Command::FullscreenOff => {
                // T-365 (D-359): the reorder mode first, its order unchanged
                #[cfg(feature = "video")]
                let unfilled = self.tiles_reorder_cancel() || self.tiles_unfill();
                #[cfg(not(feature = "video"))]
                let unfilled = false;
                if !unfilled && ctx.input(|i| i.viewport().fullscreen).unwrap_or(false) {
                    self.execute(Command::ToggleFullscreen, ctx);
                }
            }
            Command::ToggleFilter => {
                self.filter = match self.filter {
                    Filter::Auto => Filter::Nearest,
                    Filter::Nearest => Filter::Linear,
                    Filter::Linear => Filter::Auto,
                };
                self.status = Some(
                    match self.filter {
                        Filter::Auto => "filter: auto (smooth up to 200%, sharp pixels above)",
                        Filter::Nearest => "filter: nearest (sharp pixels)",
                        Filter::Linear => "filter: linear (smooth)",
                    }
                    .to_string(),
                );
            }
            Command::OpenFile | Command::OpenFolder | Command::SaveCopy => self.open_dialog(cmd),
            Command::SetChrome(c) => self.set_chrome(c),
            Command::MenuBar => self.toggle_menu_bar(ctx),
            Command::Help => {
                #[cfg(feature = "video")]
                {
                    // D-245: mpv's keys in the help wherever the list holds a video
                    self.help_video = self.videos_on
                        && self
                            .playlist
                            .items()
                            .iter()
                            .any(|it| video_path(&it.source).is_some());
                }
                let mode = if self.tiles_on() {
                    Mode::Tiles
                } else if self.tree.focused() {
                    Mode::Tree
                } else if self.video_shown().is_some() {
                    Mode::Video
                } else if self.compare.is_some() {
                    Mode::Compare
                } else if self.collage.is_some() && self.mode == Mode::Viewer {
                    Mode::Collage
                } else {
                    self.mode
                };
                if self.verbose {
                    #[cfg(feature = "video")]
                    let extra = if self.help_video {
                        ", video section"
                    } else {
                        ""
                    };
                    #[cfg(not(feature = "video"))]
                    let extra = "";
                    println!("blik: help {}{extra}", mode.name());
                }
                self.help = Some(mode);
            }
            Command::OptimizeMarked
            | Command::StripMarked
            | Command::OrientMarked
            | Command::RecompressMarked => self.confirm_fix(cmd),
            Command::ShrinkPrompt => {
                if self.export.is_some() {
                    self.alert("an export is still running".to_string());
                } else {
                    let n = self.batch_cfg.shrink_size;
                    self.shrink_prompt = Some(ShrinkPrompt {
                        text: n.to_string(),
                        first_frame: true,
                        error: None,
                    });
                }
            }
            Command::Convert => {
                if self.export.is_some() {
                    self.alert("an export is still running".to_string());
                } else {
                    self.convert_chooser = true;
                    self.alert(blik_core::encode::CHOOSER_HINT.to_string());
                }
            }
            Command::VideoTools => self.open_video_tools(),
            Command::TogglePlay => self.set_paused(!self.paused),
            Command::FramePrev => self.frame_step(-1),
            Command::FrameNext => self.frame_step(1),
            Command::ToggleInfo => self.toggle_info(),
            Command::VideoStats => {
                // on the tiles: the focused tile's mpv (T-231, D-278)
                #[cfg(feature = "video")]
                if self.video_tiles.is_some() {
                    if let Some(v) = self.tiles_focused_video() {
                        v.command_soon(&["script-binding", "stats/display-stats-toggle"]);
                        return;
                    }
                }
                #[cfg(feature = "video")]
                if let Some(v) = self.video.as_ref().filter(|_| self.video_shown().is_some()) {
                    v.command_soon(&["script-binding", "stats/display-stats-toggle"]);
                    return;
                }
                self.alert("video_stats: on a video only".to_string());
            }
            Command::LutNext => self.lut_next(),
            Command::PeakingToggle => self.peaking_toggle(),
            Command::Loupe => self.loupe_step(),
            Command::ToggleSlideshow => {
                self.slideshow_quiet = false;
                self.slideshow = !self.slideshow;
                self.slide_timer.restart(Instant::now());
                self.status = Some(if self.slideshow {
                    format!("slideshow on ({:.1}s)", self.slideshow_secs)
                } else {
                    "slideshow off".to_string()
                });
            }
            Command::PanLeft => self.view.pan_by(-PAN_STEP, 0.0),
            Command::PanRight => self.view.pan_by(PAN_STEP, 0.0),
            Command::PanUp => self.view.pan_by(0.0, -PAN_STEP),
            Command::PanDown => self.view.pan_by(0.0, PAN_STEP),
            Command::ScaleCycleNext => self.view.cycle_mode(),
            Command::ScaleCyclePrev => self.view.cycle_mode_rev(),
            Command::GridUp => self.grid_move(-(self.grid_cols.max(1) as isize)),
            Command::GridDown => self.grid_move(self.grid_cols.max(1) as isize),
            Command::GridPageUp => {
                let page = (self.grid_cols.max(1) * self.grid_vis_rows.max(1)) as isize;
                self.grid_move(-page);
            }
            Command::GridPageDown => {
                let page = (self.grid_cols.max(1) * self.grid_vis_rows.max(1)) as isize;
                self.grid_move(page);
            }
            Command::GridLarger | Command::GridSmaller => {
                let larger = cmd == Command::GridLarger;
                if self.mode != Mode::Grid {
                    self.alert(format!("{}: in the grid only", cmd.name()));
                    return;
                }
                // the cursor's cell keeps its top where it is; the next frame scrolls it into view
                // if the larger cells pushed it out
                let anchor = grid::anchor_at(
                    self.playlist.cursor(),
                    0.0,
                    self.grid_cols,
                    self.grid_zoom.cell(),
                    self.grid_scroll_y,
                );
                if self.grid_zoom.step(larger, anchor, "key") {
                    self.grid_scroll_to_cursor = true;
                    self.status = Some(format!("cells {} px", self.grid_zoom.cell()));
                } else {
                    let end = if larger { "largest" } else { "smallest" };
                    self.status = Some(format!(
                        "cells at their {end}, {} px",
                        self.grid_zoom.cell()
                    ));
                }
                ctx.request_repaint();
            }
            Command::Trash | Command::DeletePermanent => {
                if !self.disk_busy() && !self.batch_busy() {
                    let ids = self.cull_ids();
                    let permanent = cmd == Command::DeletePermanent;
                    let job = cull::plan_trash(&self.playlist, &ids, permanent, &self.companions);
                    self.run_cull(job, CullAfter::Act, ctx);
                }
            }
            Command::Undo | Command::Redo if self.bulk.is_some() => {
                self.alert("a bulk rotate / flip is still running".to_string())
            }
            Command::Undo | Command::Redo if self.disk_busy() => {}
            Command::Undo => self.undo(ctx),
            Command::Redo => self.redo(ctx),
            Command::MoveToTarget(n) | Command::CopyToTarget(n) => {
                if self.cull_gate() && !self.disk_busy() && !self.batch_busy() {
                    let copy = matches!(cmd, Command::CopyToTarget(_));
                    let job = cull::plan_targets(
                        &self.playlist,
                        &self.cull_ids(),
                        &self.targets,
                        n,
                        copy,
                        &self.companions,
                    );
                    self.run_cull(job, CullAfter::Act, ctx);
                }
            }
            Command::ToggleCullArm => {
                self.cull_armed = !self.cull_armed;
                self.status = Some(if self.cull_armed {
                    "CULL ARMED - 1-9 move, c locks".to_string()
                } else {
                    "cull locked".to_string()
                });
            }
            Command::MarkToggle => {
                if let Some(id) = self.playlist.current_id() {
                    self.playlist.mark_toggle(id);
                    self.status = Some(format!("{} marked", self.playlist.marked_count()));
                    if self.verbose {
                        println!("blik: marked {}", self.playlist.marked_count());
                    }
                }
            }
            Command::MarkClear => {
                self.playlist.clear_marks();
                self.status = Some("marks cleared".to_string());
                if self.verbose {
                    println!("blik: marked 0");
                }
            }
            // T-329 (D-341 R1): marks are one bit in memory, no file work, so neither goes into
            // the undo history
            Command::MarkRange => match self.playlist.mark_range() {
                Some(added) => {
                    let n = self.playlist.marked_count();
                    self.status = Some(format!("{n} marked ({added} added by the range)"));
                    if self.verbose {
                        println!("blik: marked {n} (range +{added})");
                    }
                }
                None => {
                    self.alert("mark a range: mark a picture first (m), then go to the other end")
                }
            },
            Command::MarkInvert => {
                self.playlist.invert_marks();
                let n = self.playlist.marked_count();
                let hidden = self.list_filter.hidden();
                self.status = Some(if hidden > 0 {
                    format!("{n} marked (inverted; the {hidden} the filter hides keep theirs)")
                } else {
                    format!("{n} marked (inverted)")
                });
                if self.verbose {
                    println!("blik: marked {n} (inverted)");
                }
            }
            Command::SortNext => self.sort_next(ctx),
            Command::MarkBelow => self.mark_below(),
            Command::MarkDupesKeepSharpest => self.mark_dupes_keep_sharpest(ctx),
            Command::FilterNext => self.filter_next(ctx),
            Command::FilterStars => self.filter_stars(ctx),
            Command::GroupNext => self.group_jump(true),
            Command::GroupPrev => self.group_jump(false),
            Command::RenameMarked => self.rename_marked(ctx),
            Command::DateFoldersMarked => self.datefolders_marked(ctx),
            // Enter on a comic book in a folder's list opens it, on a picture it toggles the grid
            // (T-182, D-237: the owner's choice of two meanings for one key).
            Command::ToggleGrid => match self.book_under_cursor() {
                Some(book) => self.open_book(book),
                None => self.toggle_grid(),
            },
            Command::LeaveBook => self.leave_book(),
            Command::SpreadToggle => self.spread_toggle(),
            Command::SpreadShift => self.spread_shift(),
            Command::ReadingOrder => self.reading_order(),
            // --- folder tree (v0.5) ---
            Command::ToggleTree => {
                let dir = self.cur_dir.clone();
                self.tree.toggle(&dir);
            }
            Command::TreeHop => self.tree.hop(),
            Command::TreeUp => self.tree.nav(Nav::Up),
            Command::TreeDown => self.tree.nav(Nav::Down),
            Command::TreePageUp => self.tree.nav(Nav::PageUp(self.tree.page_rows())),
            Command::TreePageDown => self.tree.nav(Nav::PageDown(self.tree.page_rows())),
            Command::TreeHome => self.tree.nav(Nav::Home),
            Command::TreeEnd => self.tree.nav(Nav::End),
            Command::TreeExpand => self.tree.nav(Nav::ExpandOrChild),
            Command::TreeCollapse => self.tree.nav(Nav::CollapseOrParent),
            Command::TreeToggleExpand => self.tree.nav(Nav::Toggle),
            Command::TreeOpen | Command::TreeOpenRecursive => {
                if let Some(dir) = self.tree.cursor_dir() {
                    self.open_folder(dir, matches!(cmd, Command::TreeOpenRecursive));
                    self.tree.focus = Focus::Content;
                }
            }
            Command::SetTarget(n) => {
                if let Some(dir) = self.tree.cursor_dir() {
                    self.set_target(n, dir);
                }
            }
            Command::TreeNewFolder => {
                if let Some(dir) = self.tree.cursor_dir() {
                    self.tree.open_prompt(dir);
                }
            }
            Command::TreeToggleHidden => self.tree.toggle_hidden(),
            Command::TreeToggleCounts => {
                self.tree.counts_on = !self.tree.counts_on;
                self.status = Some(if self.tree.counts_on {
                    "folder counts on".to_string()
                } else {
                    "folder counts off".to_string()
                });
            }
            Command::Recent => {
                if let Err(e) = self.tree.open_recent() {
                    self.alert(e);
                }
            }
            Command::Palette => self.open_palette(ctx),
            Command::OrderTo(pick) => self.order_to(pick, ctx),
            Command::FilterTo(f) => self.filter_set(f, ctx),
            Command::Theme(pick) => self.theme_to(pick.theme(), ctx),
            Command::ColourManagementToggle => self.colour_management_toggle(ctx),
            Command::StatsReport => self.open_stats(ctx),
            #[cfg(feature = "video")]
            Command::TileSoundTo(sound) => self.tile_sound_to(sound, ctx),
            #[cfg(not(feature = "video"))]
            Command::TileSoundTo(_) => {}
            Command::Quit => self.request_quit(ctx),
        }
    }

    /// Elapsed milliseconds into the current image's animation clock.
    fn elapsed_ms(&self) -> u32 {
        let running = if self.playing {
            self.anim_base.elapsed().as_millis() as u32
        } else {
            0
        };
        self.anim_offset_ms.saturating_add(running)
    }

    /// Pause/resume animation, banking elapsed time on pause.
    fn toggle_play(&mut self) {
        if self.playing {
            self.anim_offset_ms = self
                .anim_offset_ms
                .saturating_add(self.anim_base.elapsed().as_millis() as u32);
            self.playing = false;
        } else {
            self.anim_base = Instant::now();
            self.playing = true;
        }
    }

    /// Step the current animation `delta` frames (mpv-style `,` / `.`), pausing and pinning the clock to that
    /// frame's start so the paint shows exactly it. A no-op on a still image.
    fn frame_step(&mut self, delta: isize) {
        let Some(id) = self.playlist.current_id() else {
            return;
        };
        let Some(ready) = self.prefetch.get(id) else {
            return;
        };
        let frames = &ready.frames;
        let n = frames.frames.len();
        if n <= 1 {
            return;
        }
        let cur = frames.frame_at(self.elapsed_ms());
        let next = (cur as isize + delta).rem_euclid(n as isize) as usize;
        self.playing = false;
        self.anim_offset_ms = frames.start_ms_of_frame(next);
        self.anim_base = Instant::now();
        self.status = Some(format!("frame {}/{} (paused)", next + 1, n));
    }
}

impl App {
    /// alt+s / alt+x: export the marked images (else the shown one) into `[batch] export_dir`.
    fn start_export(
        &mut self,
        op: batch::Op,
        to: Option<blik_core::encode::Format>,
        webp_lossless: bool,
        ctx: &egui::Context,
    ) {
        if self.disk_busy() {
            return;
        }
        if self.export.is_some() {
            self.alert("an export is still running".to_string());
            return;
        }
        let paths: Vec<PathBuf> = self
            .playlist
            .action_targets()
            .into_iter()
            .filter_map(|id| {
                self.playlist
                    .items()
                    .iter()
                    .find(|it| it.id == id)
                    .and_then(|it| it.source.path().map(Path::to_path_buf))
            })
            .collect();
        if paths.is_empty() {
            self.alert("nothing to export".to_string());
            return;
        }
        let job = batch::gui_job(op, to, webp_lossless, &self.batch_cfg);
        let items = batch::gui_items(&paths, &self.batch_cfg.export_dir);
        self.run_export(job, items, false, ctx);
    }

    /// T-337: a fix verb's confirm line for the marked (else the shown) pictures: what it makes, how
    /// many files, where the copies go and that u deletes them; a fresh Enter runs it.
    fn confirm_fix(&mut self, cmd: Command) {
        let name = match cmd {
            Command::OptimizeMarked => "optimize",
            Command::StripMarked => "strip",
            Command::OrientMarked => "orient",
            _ => "recompress",
        };
        let Some(op) = batch::gui_fix_op(name) else {
            return;
        };
        if self.disk_busy() {
            return;
        }
        if self.export.is_some() {
            self.alert("an export is still running".to_string());
            return;
        }
        if let batch::Op::Recompress { restore } = op {
            if let Err(e) = blik_core::recompress::ready(restore) {
                self.alert(format!("{}: {e}", cmd.name()));
                return;
            }
        }
        let paths: Vec<PathBuf> = self
            .playlist
            .action_targets()
            .into_iter()
            .filter_map(|id| self.playlist.get(id))
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        if paths.is_empty() {
            self.alert(format!(
                "{}: nothing to do (it reads files on disk)",
                cmd.name()
            ));
            return;
        }
        let items = batch::gui_items(&paths, &self.batch_cfg.export_dir);
        let first = items[0].dest_dir.clone();
        let dest = if items.iter().all(|i| i.dest_dir == first) {
            first.display().to_string()
        } else {
            "each picture's export folder".to_string()
        };
        let line = batch::confirm_line(&op, paths.len(), &dest);
        if self.verbose {
            println!("blik: {name} confirm {line}");
        }
        self.status = Some(line.clone());
        self.fix_confirm = Some((op, line));
    }

    /// A key while a fix verb's confirm line waits: Enter runs it, anything else drops it.
    fn fix_key(&mut self, enter: bool, ctx: &egui::Context) {
        let Some((op, _)) = self.fix_confirm.take() else {
            return;
        };
        if enter {
            self.start_export(op, None, false, ctx);
        } else {
            self.status = Some(format!("{} cancelled", op.name()));
            if self.verbose {
                println!("blik: {} cancelled", op.name());
            }
        }
    }

    /// Start `job` over `items` on a worker thread; progress and the result come back through a
    /// channel that [`Self::poll_export`] drains each frame.
    fn run_export(
        &mut self,
        job: batch::Job,
        items: Vec<batch::Item>,
        redo: bool,
        ctx: &egui::Context,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        let op = job.op.name();
        let total = items.len();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let made = std::sync::Mutex::new(Vec::new());
            let summary = batch::run(&job, &items, &|_, outcome| {
                let dest = match outcome {
                    batch::Outcome::Written { dest, .. } | batch::Outcome::Copied { dest, .. } => {
                        Some(dest)
                    }
                    _ => None,
                };
                if let Some(dest) = dest {
                    if let Ok(stamp) = blik_core::edit_undo::Stamp::of(dest) {
                        made.lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .push((dest.clone(), stamp));
                    }
                }
                blik_core::besteffort::send(&tx, ExportMsg::Progress);
                ctx.request_repaint();
            });
            let made = made.into_inner().unwrap_or_else(|p| p.into_inner());
            blik_core::besteffort::send(
                &tx,
                ExportMsg::Finished(Box::new((summary, batch::Export { made, job, items }))),
            );
            ctx.request_repaint();
        });
        let rotated = self.mode == Mode::Viewer && self.view.rotation_quarters != 0;
        self.status = Some(format!(
            "{op} 0/{total} ...{}",
            if rotated {
                "  (the view rotation is not applied - alt+r fixes the file)"
            } else {
                ""
            }
        ));
        self.export = Some(ExportRun {
            rx,
            op,
            total,
            done: 0,
            redo,
        });
    }

    /// Drain the export worker's messages: progress into the status line; at the end, the summary
    /// and one history entry for the files it made.
    fn poll_export(&mut self) {
        let Some(mut run) = self.export.take() else {
            return;
        };
        loop {
            match run.rx.try_recv() {
                Ok(ExportMsg::Progress) => {
                    run.done += 1;
                    self.status = Some(format!("{} {}/{} ...", run.op, run.done, run.total));
                }
                Ok(ExportMsg::Finished(done)) => {
                    let (summary, export) = *done;
                    let mut status = summary.line(run.op);
                    if let Some((first, _)) = export.made.first() {
                        if let Some(dir) = first.parent() {
                            status = format!("{status}  -> {}  (u to undo)", dir.display());
                        }
                    }
                    if self.verbose {
                        println!("blik: export done {}", summary.line(run.op));
                    }
                    if !export.made.is_empty() {
                        let note = if run.redo {
                            self.history.push_keep_redo(Action::Export(export))
                        } else {
                            self.history.push(Action::Export(export))
                        };
                        if let Some(n) = note {
                            status = format!("{status}  ({n})");
                        }
                    }
                    self.status = Some(status);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert(format!("{}: the export worker stopped", run.op));
                    return;
                }
            }
        }
        self.export = Some(run);
    }

    /// alt+x on a video: the video tools chooser (D-197); one tool runs at a time.
    fn open_video_tools(&mut self) {
        #[cfg(feature = "video")]
        {
            let shown = self.video_shown();
            if shown.is_none() {
                self.alert("video tools: no video shown".to_string());
            } else if shown.is_some_and(|p| blik_core::edl::is_edl(&p)) {
                // the tools read one file with ffmpeg; an EDL is ranges of others (T-157)
                if self.verbose {
                    println!("blik: video tools refused: {}", blik_core::edl::NOT_A_FILE);
                }
                self.alert(format!("video tools: {}", blik_core::edl::NOT_A_FILE));
            } else if self.video_tool.is_some() {
                self.alert("a video tool is still running".to_string());
            } else {
                if self.verbose {
                    println!("blik: video tools chooser up");
                }
                self.video_chooser = true;
                self.alert(blik_core::videotools::CHOOSER_HINT.to_string());
            }
        }
        #[cfg(not(feature = "video"))]
        self.alert("video tools: this blik is built without videos".to_string());
    }

    /// Whether the video tools chooser owns the keyboard.
    fn video_chooser_up(&self) -> bool {
        #[cfg(feature = "video")]
        return self.video_chooser;
        #[cfg(not(feature = "video"))]
        false
    }

    /// A key while the video tools chooser is up: a tool's key starts it, Esc cancels, the rest
    /// is ignored.
    #[cfg(feature = "video")]
    fn video_chooser_key(&mut self, chord: &KeyChord, ctx: &egui::Context) {
        match chord.key {
            Key::Esc => self.cancel_video_chooser(),
            Key::Char(c) if !chord.mods.ctrl && !chord.mods.alt && !chord.mods.super_ => {
                if let Some(tool) = blik_core::videotools::chooser_pick(c, chord.mods.shift) {
                    self.video_chooser = false;
                    self.start_video_tool(tool, ctx);
                }
            }
            _ => {}
        }
    }

    /// A number property of the playing video (mpv's `ab-loop-a` reads "no" while unset).
    #[cfg(feature = "video")]
    fn video_number(&self, name: &str) -> Option<f64> {
        self.video
            .as_ref()
            .and_then(|v| v.get(name))
            .and_then(|s| s.trim().parse::<f64>().ok())
    }

    /// Start `tool` on the shown video, on a worker thread: the A-B points and the rotation come
    /// from libmpv, the name beside the video is checked first (D-019, D-197).
    #[cfg(feature = "video")]
    fn start_video_tool(&mut self, tool: blik_core::videotools::Tool, ctx: &egui::Context) {
        use blik_core::videotools::{self, Range, Tool};
        let name = tool.name();
        let Some(src) = self.video_shown() else {
            self.alert(format!("{name}: no video shown"));
            return;
        };
        let range = if tool.needs_ab() {
            match Range::from_points(
                self.video_number("ab-loop-a"),
                self.video_number("ab-loop-b"),
            ) {
                Ok(r) => Some(r),
                Err(e) => {
                    if self.verbose {
                        println!("blik: video tool {name} refused: {e}");
                    }
                    self.alert(format!("{name}: {e}"));
                    return;
                }
            }
        } else {
            None
        };
        // the file's own flag (mpv's `video-params/rotate` adds a `video-rotate` from mpv.conf)
        let now = self
            .video_number("current-tracks/video/demux-rotation")
            .map_or(0, |r| r.rem_euclid(360.0) as u32);
        let rotation = videotools::turned(now, tool);
        let dest = match videotools::output(&src, tool, range) {
            Ok(d) => d,
            Err(e) => {
                if self.verbose {
                    println!("blik: video tool {name} refused: {e}");
                }
                self.alert(format!("{name}: {e}"));
                return;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let (theme, quality, verbose) =
            (self.sheet_theme, self.batch_cfg.jpeg_quality, self.verbose);
        let webp_quality = self.batch_cfg.webp_quality;
        let duration = self.video_number("duration");
        let out = dest.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // once a frame from the sheet; ffmpeg's share is thinned below
            let progress = |f: f64| {
                blik_core::besteffort::send(&tx, VideoToolMsg::Progress(f.clamp(0.0, 1.0) as f32));
                ctx.request_repaint();
            };
            let r = if tool == Tool::Sheet {
                let mut frame = |done: usize, of: usize| progress(done as f64 / of.max(1) as f64);
                video::write_sheet(&src, &out, None, theme, quality, verbose, &mut frame).map(
                    |(_, empty)| match empty {
                        0 => String::new(),
                        n => format!("  ({n} frames did not come: empty cells)"),
                    },
                )
            } else {
                (|| -> Result<String, String> {
                    videotools::tool_available()?;
                    // ffprobe finds the keyframe the copy starts on (it reads the packets)
                    let from = match (tool, range) {
                        (Tool::CutFast, Some(r)) => Some(videotools::fast_cut_start(&src, r.a)?),
                        _ => None,
                    };
                    let args =
                        videotools::argv(&src, &out, tool, range, rotation, webp_quality, from)?;
                    let whole = videotools::expected_secs(tool, range, from, duration);
                    let mut share = videotools::Progress::new(tool, whole);
                    // WebP and GIF report every frame: a new whole percent, at most every 150 ms
                    let mut last: Option<(u32, Instant)> = None;
                    videotools::run(&args, &out, &mut |line| {
                        let Some(f) = share.line(line) else {
                            return;
                        };
                        let pct = (f * 100.0).floor() as u32;
                        let due = last.is_none_or(|(p, at)| {
                            pct != p && (pct == 100 || at.elapsed() >= Duration::from_millis(150))
                        });
                        if due {
                            last = Some((pct, Instant::now()));
                            progress(f);
                        }
                    })?;
                    Ok(match tool {
                        Tool::Remux => "  (video and audio only: subtitles not copied)".to_string(),
                        _ => String::new(),
                    })
                })()
            };
            blik_core::besteffort::send(&tx, VideoToolMsg::Done(r));
            ctx.request_repaint();
        });
        if self.verbose {
            println!("blik: video tool {name} -> {}", dest.display());
        }
        self.status = Some(format!("{name} -> {} ...", file_name_of(&dest)));
        self.video_tool = Some(VideoToolRun {
            rx,
            tool,
            dest,
            progress: None,
        });
    }

    /// The video tool's result: the made file goes into the history, so `u` trashes it (as Save
    /// a copy, D-145).
    #[cfg(feature = "video")]
    fn poll_video_tool(&mut self) {
        let Some(mut run) = self.video_tool.take() else {
            return;
        };
        let name = run.tool.name();
        let r = loop {
            match run.rx.try_recv() {
                Ok(VideoToolMsg::Progress(f)) => {
                    let pct = (f * 100.0).floor() as u32;
                    if self.verbose {
                        println!("blik: video tool {name} at {pct} %");
                    }
                    // the percent padded, so the plate and its bar keep their width
                    let line = format!("{name} -> {}  {pct:>3} % ...", file_name_of(&run.dest));
                    self.status = Some(line.clone());
                    run.progress = Some((f, line));
                }
                Ok(VideoToolMsg::Done(r)) => break r,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.video_tool = Some(run);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    break Err("the worker stopped".to_string());
                }
            }
        };
        let made = r
            .and_then(|note| blik_core::edit_undo::Stamp::of(&run.dest).map(|stamp| (note, stamp)));
        match made {
            Ok((note, stamp)) => {
                if self.verbose {
                    println!("blik: video tool {name} made {}", run.dest.display());
                }
                let msg = format!("{name} -> {}{note}  (u to undo)", file_name_of(&run.dest));
                let pushed = self.history.push(Action::Saved(blik_core::save::Saved {
                    path: run.dest,
                    stamp,
                    trash_id: None,
                }));
                self.status = Some(match pushed {
                    Some(n) => format!("{msg}  ({n})"),
                    None => msg,
                });
            }
            Err(e) => {
                if self.verbose {
                    println!("blik: video tool {name} failed: {e}");
                }
                self.alert(format!("{name}: {e}"));
            }
        }
    }

    /// The alt+x chooser on a video: the file, its A-B points and the keys.
    #[cfg(feature = "video")]
    fn show_video_chooser(&mut self, ctx: &egui::Context) {
        if !self.video_chooser {
            return;
        }
        let file = self
            .video_shown()
            .map(|p| file_name_of(&p))
            .unwrap_or_default();
        let ab = match (
            self.video_number("ab-loop-a"),
            self.video_number("ab-loop-b"),
        ) {
            (Some(a), Some(b)) => format!("A-B: {a:.1} s - {b:.1} s (c C w g use it)"),
            _ => format!("A-B not set: {}", blik_core::videotools::NEED_AB),
        };
        let modal = style::modal(ctx, self.ui_id("video_chooser"), |ui| {
            ui.heading(format!("Video tools: {file}"));
            ui.label(ab);
            ui.label(blik_core::videotools::CHOOSER_HINT);
        });
        if modal.should_close() {
            self.cancel_video_chooser();
        }
    }

    #[cfg(feature = "video")]
    fn cancel_video_chooser(&mut self) {
        if self.verbose {
            println!("blik: video tools cancelled");
        }
        self.video_chooser = false;
        self.status = Some("video tools cancelled".to_string());
    }

    /// The alt+x format chooser (keys handled with the other modals in `ui`).
    /// The shift+alt+s prompt: one text field prefilled with `[batch] shrink_size`; Enter shrinks to
    /// the typed size (N = long edge, WxH = fit inside), a bad value keeps the prompt open with the
    /// reason under it, Esc (or a click outside) cancels.
    fn show_shrink_prompt(&mut self, ctx: &egui::Context) {
        let Some(mut prompt) = self.shrink_prompt.take() else {
            return;
        };
        let n = self.playlist.action_targets().len();
        let mut done = false;
        let mut submit = false;
        let modal = style::modal(ctx, self.ui_id("shrink_prompt"), |ui| {
            ui.heading(format!(
                "Shrink {n} image{} into the export folder",
                if n == 1 { "" } else { "s" }
            ));
            ui.label("Long edge in pixels (2048), or fit inside W x H (1920x1080):");
            let out = egui::TextEdit::singleline(&mut prompt.text)
                .desired_width(240.0)
                .show(ui);
            if prompt.first_frame {
                out.response.request_focus();
                prompt.first_frame = false;
            }
            if out.response.lost_focus() {
                submit = ui.input(|i| i.key_pressed(egui::Key::Enter));
                done = !submit;
            }
            if let Some(e) = &prompt.error {
                ui.colored_label(style::PROMPT_ERROR, e);
            }
            ui.label("Enter = shrink   Esc = cancel");
        });
        if modal.should_close() {
            done = true;
        }
        if submit {
            match cli::dims(prompt.text.trim(), "size") {
                Ok(size) => {
                    let op = batch::Op::Shrink {
                        size,
                        fill: None,
                        max_bytes: None,
                    };
                    self.start_export(op, None, false, ctx);
                    done = true;
                }
                Err(e) => {
                    prompt.error = Some(e);
                    prompt.first_frame = true;
                }
            }
        } else if done {
            self.status = Some("shrink cancelled".to_string());
        }
        if !done {
            self.shrink_prompt = Some(prompt);
        }
        ctx.request_repaint();
    }

    /// The key help (T-028): every live binding of the mode it was opened in, one row per command
    /// (its config name, then its keys), in sections; scrolls when taller than the window.
    fn show_help(&mut self, ctx: &egui::Context) {
        let Some(mode) = self.help else {
            self.help_said = false;
            self.help_frames = 0;
            return;
        };
        // the help's lines, built before any is laid out: a group's name, or a key row (its keys, a
        // phrase, the config id dimmed after it); the key column's width is then known in the first
        // pass, as egui's Grid knows it only from the frame before (T-321)
        enum Line {
            Group(&'static str),
            Key(String, String, &'static str),
        }
        let mut lines: Vec<Line> = Vec::new();
        let rows = self.keymap.bindings(mode);
        for group in Command::GROUPS {
            let mut cmds: Vec<(Command, Vec<&str>)> = Vec::new();
            for (chord, cmd) in rows.iter().filter(|(_, c)| c.group() == group) {
                match cmds.last_mut() {
                    Some((c, keys)) if c == cmd => keys.push(chord),
                    _ => cmds.push((*cmd, vec![chord.as_str()])),
                }
            }
            if cmds.is_empty() {
                continue;
            }
            lines.push(Line::Group(group));
            for (cmd, keys) in cmds {
                lines.push(Line::Key(keys.join("  "), cmd.phrase(), cmd.name()));
            }
        }
        #[cfg(feature = "video")]
        if self.help_video {
            // D-245: the keys a video hands to mpv, after blik's own
            lines.push(Line::Group(
                "on a video, mpv's keys (its defaults and input.conf)",
            ));
            for (keys, what) in self.keymap.mpv_video_keys(self.cull_armed) {
                lines.push(Line::Key(keys.join("  "), what.to_string(), ""));
            }
            for (what_in, what) in blik_core::input::MPV_VIDEO_POINTER {
                lines.push(Line::Key(what_in.to_string(), what.to_string(), ""));
            }
        }
        let max_h = ctx.content_rect().height() * 0.75;
        // each key cell's left edge, to say that the help keeps one key column (T-305)
        let mut key_x: Vec<f32> = Vec::new();
        let mut shown = 0usize;
        let mut scrolls = false;
        // the modal's first frame only measures (egui's sizing pass); its places are not the shown ones
        let mut sizing = false;
        // one box per mode (and with or without mpv's keys), so a reopen starts at its own size
        let id = self.ui_id("key_help").with(mode.name());
        #[cfg(feature = "video")]
        let id = id.with(self.help_video);
        let modal = style::modal(ctx, id, |ui| {
            sizing = ui.is_sizing_pass();
            ui.heading(format!(
                "Keys - {} (config: [keys.{}])",
                mode.name(),
                mode.name()
            ));
            // a scroll bar that shows before the pointer moves (egui's default floats, unseen)
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle::thin();
            let weak = ui.visuals().weak_text_color();
            let mono = egui::TextStyle::Monospace.resolve(ui.style());
            let key_w = lines
                .iter()
                .filter_map(|l| match l {
                    Line::Key(keys, _, _) => Some(
                        ui.painter()
                            .layout_no_wrap(keys.clone(), mono.clone(), weak)
                            .size()
                            .x,
                    ),
                    Line::Group(_) => None,
                })
                .fold(0.0_f32, f32::max);
            // the bar's room decided from the lines' count, not from last frame's overflow: the
            // first pass otherwise left the bar's width out and the box opened a few pixels off
            // its centre for a frame (T-321)
            let row_h = ui
                .text_style_height(&egui::TextStyle::Body)
                .max(ui.text_style_height(&egui::TextStyle::Monospace))
                + ui.spacing().item_spacing.y;
            let bar = if lines.len() as f32 * row_h > max_h {
                egui::scroll_area::ScrollBarVisibility::AlwaysVisible
            } else {
                egui::scroll_area::ScrollBarVisibility::AlwaysHidden
            };
            let out = egui::ScrollArea::vertical()
                .max_height(max_h)
                .scroll_bar_visibility(bar)
                // the cap from the first pass: an auto-sized box sizes its content inside last
                // frame's size, so a scroll area that took the height left grew a line a frame
                // (the line under it) until it met the cap (T-321); a short list still shrinks
                .min_scrolled_height(max_h)
                .show(ui, |ui| {
                    for line in &lines {
                        match line {
                            Line::Group(name) => {
                                // a row's height, as the key rows (egui's Grid gave each the same)
                                ui.horizontal(|ui| ui.strong(*name));
                            }
                            Line::Key(keys, what, id) => {
                                ui.horizontal(|ui| {
                                    // the key, then space up to the column's width, so every
                                    // phrase starts at one x (egui's Grid kept the column so)
                                    let r = ui.monospace(keys.as_str()).rect;
                                    key_x.push(r.min.x);
                                    ui.add_space((key_w - r.width()).max(0.0));
                                    ui.label(what.as_str());
                                    if !id.is_empty() {
                                        ui.label(egui::RichText::new(*id).monospace().color(weak));
                                    }
                                });
                                shown += 1;
                            }
                        }
                    }
                });
            scrolls = out.content_size.y > out.inner_rect.height() + 0.5;
            ui.add_space(6.0);
            ui.label(
                "Esc or ? closes. Rebind any of these in the config file (blik init writes it).",
            );
        });
        if self.verbose && !self.help_said && !sizing && !ctx.will_discard() && !key_x.is_empty() {
            let ppp = ctx.pixels_per_point();
            let (lo, hi) = key_x
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
            let at = if (hi - lo).abs() < 0.5 {
                format!("x={}", (lo * ppp).round())
            } else {
                format!("x={}..{}", (lo * ppp).round(), (hi * ppp).round())
            };
            println!(
                "blik: help {shown} rows, key column at {at}, scroll bar {}",
                if scrolls { "shown" } else { "none" }
            );
            self.help_said = true;
        }
        // the box's place and size in each frame it is shown, so a box that moves or grows after
        // it opened is seen in the log (T-321); the first 12 frames of an opening
        if self.verbose && !sizing && !ctx.will_discard() && self.help_frames < 12 {
            let ppp = ctx.pixels_per_point();
            let r = modal.response.rect;
            self.help_frames += 1;
            println!(
                "blik: help frame {} {}x{} at {},{}",
                self.help_frames,
                (r.width() * ppp).round(),
                (r.height() * ppp).round(),
                (r.min.x * ppp).round(),
                (r.min.y * ppp).round()
            );
        }
        if modal.should_close() {
            self.help = None;
        }
    }

    /// Hand the shown image to `entry` (T-021, D-089): the file itself, or with `copy = true` a
    /// `<stem> (edit).<ext>` beside it that joins the list and is shown; `copy = "png"` makes
    /// `<stem> (edit).png` on a worker first (T-356, D-354). Then watch it for a save.
    fn open_with_entry(&mut self, entry: &blik_core::open_with::Entry, ctx: &egui::Context) {
        use blik_core::open_with::EditCopy;
        if self.disk_busy() {
            return;
        }
        if self.png_copy.is_some() {
            self.alert("still making the PNG copy ... - wait for it".to_string());
            return;
        }
        let Some(item) = self.playlist.current() else {
            return;
        };
        let cur_id = item.id;
        let Some(path) = item.source.path().map(Path::to_path_buf) else {
            self.alert("open with needs a file on disk".to_string());
            return;
        };
        let (id, target): (ItemId, PathBuf) = match entry.copy {
            EditCopy::Same => match blik_core::fileops::copy_for_edit(&path) {
                Ok(copy) => {
                    let at = self.playlist.cursor() + 1;
                    let id = self.playlist.insert_new(at, Source::File(copy.clone()));
                    self.on_current_changed();
                    (id, copy)
                }
                Err(e) => {
                    self.alert(format!("{}: no edit copy: {e}", entry.name));
                    return;
                }
            },
            EditCopy::Png => {
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx = ctx.clone();
                let original_path = path.clone();
                std::thread::spawn(move || {
                    let made = blik_core::open_with::png_copy_for_edit(&path);
                    blik_core::besteffort::send(&tx, made);
                    ctx.request_repaint();
                });
                self.status = Some(format!("{}: making a PNG copy ...", entry.name));
                if self.verbose {
                    println!("blik: open_with png copy started for {}", entry.name);
                }
                self.png_copy = Some(PngCopyRun {
                    rx,
                    entry: entry.clone(),
                    original: cur_id,
                    original_path,
                });
                return;
            }
            EditCopy::Off => (cur_id, path),
        };
        self.hand_to(entry, id, target, None);
    }

    /// The PNG copy's worker is done (T-356): the copy joins the list right after its original and
    /// is shown, then the program starts on it.
    fn poll_png_copy(&mut self) {
        let Some(run) = &self.png_copy else {
            return;
        };
        let made = match run.rx.try_recv() {
            Ok(made) => made,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("the worker stopped without an answer".to_string())
            }
        };
        let Some(run) = self.png_copy.take() else {
            return;
        };
        match made {
            Ok(copy) => {
                let at = self
                    .playlist
                    .index_of(run.original)
                    .map_or(self.playlist.cursor() + 1, |i| i + 1);
                let id = self.playlist.insert_new(at, Source::File(copy.clone()));
                self.on_current_changed();
                if self.verbose {
                    let name = copy.file_name().unwrap_or_default().to_string_lossy();
                    println!("blik: open_with png copy {name}");
                }
                self.hand_to(&run.entry, id, copy, Some(run.original_path));
            }
            Err(e) => self.alert(format!("{}: no PNG copy: {e}", run.entry.name)),
        }
    }

    /// Start `entry` on `target` (list item `id`) and watch the file for a save. `back`: the
    /// original of a `copy = "png"` edit, which the edit goes back to at the program's exit (T-362).
    fn hand_to(
        &mut self,
        entry: &blik_core::open_with::Entry,
        id: ItemId,
        target: PathBuf,
        back: Option<PathBuf>,
    ) {
        match blik_core::open_with::spawn(&entry.argv_for(&target)) {
            Ok(exit) => {
                let name = target.file_name().unwrap_or_default().to_string_lossy();
                self.status = Some(format!(
                    "opened {name} in {} - blik reloads it when it is saved",
                    entry.name
                ));
                if let Some(original) = back {
                    self.png_backs.push(PngBack {
                        exit,
                        name: entry.name.clone(),
                        png: target.clone(),
                        png_id: id,
                        original,
                        written: mtime_of(&target),
                        job: None,
                    });
                }
                self.watch = Some(Watch {
                    id,
                    mtime: mtime_of(&target),
                    path: target,
                    next_check: Instant::now() + Duration::from_millis(500),
                });
            }
            Err(e) => self.alert(format!("{}: {e}", entry.name)),
        }
    }

    /// The PNG edits' programs (T-362, D-356): at a program's exit a saved PNG goes back to the
    /// original's format on a worker, then takes the PNG's place in the list; an unsaved PNG is
    /// deleted and leaves the list. A PNG already gone (moved or deleted by hand) is left alone.
    /// Keeps a 500 ms repaint tick while a program is open.
    fn poll_png_backs(&mut self, ctx: &egui::Context) {
        if self.png_backs.is_empty() {
            return;
        }
        let mut i = 0;
        while i < self.png_backs.len() {
            let b = &mut self.png_backs[i];
            if let Some(job) = &b.job {
                let res = match job.try_recv() {
                    Ok(res) => res,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        i += 1;
                        continue;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        Err("the worker stopped without an answer".to_string())
                    }
                };
                let b = self.png_backs.remove(i);
                self.png_back_done(&b, res);
                continue;
            }
            match b.exit.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    i += 1;
                    continue;
                }
                Ok(()) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
            if !b.png.exists() {
                self.png_backs.remove(i);
                continue;
            }
            if mtime_of(&b.png) != b.written {
                let (tx, rx) = std::sync::mpsc::channel();
                let (png, original) = (b.png.clone(), b.original.clone());
                let q = blik_core::open_with::BackQuality {
                    jpeg: self.jpeg_fallback_quality,
                    webp: self.batch_cfg.webp_quality,
                    avif: self.batch_cfg.avif_quality,
                    avif_speed: self.batch_cfg.avif_speed,
                };
                let wake = ctx.clone();
                std::thread::spawn(move || {
                    let res = blik_core::open_with::back_from_png(&png, &original, q);
                    blik_core::besteffort::send(&tx, res);
                    wake.request_repaint();
                });
                b.job = Some(rx);
                i += 1;
                continue;
            }
            // closed without a save: the copy goes, blik can make it again from the original
            let b = self.png_backs.remove(i);
            let name = b.png.file_name().unwrap_or_default().to_string_lossy();
            match std::fs::remove_file(&b.png) {
                Ok(()) => {
                    self.list_swap_file(b.png_id, None);
                    if self.verbose {
                        println!("blik: open_with png removed {name}");
                    }
                    self.status =
                        Some(format!("{}: closed without a save, {name} deleted", b.name));
                }
                Err(e) => self.alert(format!("{}: {name} not deleted: {e}", b.name)),
            }
        }
        if self.png_backs.iter().any(|b| b.job.is_none()) {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    /// A way back's worker answered (T-362).
    fn png_back_done(&mut self, b: &PngBack, res: Result<blik_core::open_with::Back, String>) {
        use blik_core::open_with::Back;
        match res {
            Ok(Back::Written(new)) => {
                let name = new
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                self.list_swap_file(b.png_id, Some(new));
                if self.verbose {
                    println!("blik: open_with back {name}");
                }
                let png = b.png.file_name().unwrap_or_default().to_string_lossy();
                self.status = Some(format!("{}: {name} written, {png} deleted", b.name));
            }
            Ok(Back::Kept) => {}
            Err(e) => self.alert(format!("{}: {e}", b.name)),
        }
    }

    /// List item `id` (a file blik made) goes; `new` takes its place when given, and is shown when
    /// `id` was (T-362).
    fn list_swap_file(&mut self, id: ItemId, new: Option<PathBuf>) {
        let Some(at) = self.playlist.index_of(id) else {
            return;
        };
        let shown = self.playlist.current_id() == Some(id);
        self.playlist.remove(at);
        self.prefetch.forget(id);
        self.thumbs.forget(id);
        self.grid_tex.remove(&id);
        if let Some(new) = new {
            if shown {
                self.playlist.insert_new(at, Source::File(new));
            } else {
                self.playlist.insert_fresh(at, Source::File(new));
            }
        }
        if shown {
            self.on_current_changed();
        } else {
            self.refocus();
        }
    }

    /// The watched file (T-021): reload it when its mtime changed; stop watching once another image
    /// is shown. Keeps a 500 ms repaint tick only while something is watched.
    fn poll_watch(&mut self, ctx: &egui::Context) {
        let Some(w) = &mut self.watch else {
            return;
        };
        if self.playlist.current_id() != Some(w.id) {
            self.watch = None;
            return;
        }
        let now = Instant::now();
        if now >= w.next_check {
            w.next_check = now + Duration::from_millis(500);
            let m = mtime_of(&w.path);
            if m.is_some() && m != w.mtime {
                w.mtime = m;
                let (id, name) = (w.id, w.path.file_name().unwrap_or_default().to_owned());
                self.after_disk_edit(id);
                if self.verbose {
                    println!("blik: open_with reloaded {}", name.to_string_lossy());
                }
                self.status = Some(format!(
                    "{} changed on disk - reloaded",
                    name.to_string_lossy()
                ));
            }
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    /// The "Open with..." chooser: the entries with their keys; a click works too.
    fn show_open_menu(&mut self, ctx: &egui::Context) {
        let Some(entries) = &self.open_menu else {
            return;
        };
        let mut picked: Option<usize> = None;
        let modal = style::modal(ctx, self.ui_id("open_with_menu"), |ui| {
            ui.heading("Open with...");
            for (i, e) in entries.iter().enumerate() {
                let Some(key) = blik_core::open_with::pick_key(i) else {
                    break;
                };
                let copy = match e.copy {
                    blik_core::open_with::EditCopy::Off => "",
                    blik_core::open_with::EditCopy::Same => "  (on a copy)",
                    blik_core::open_with::EditCopy::Png => "  (on a PNG copy)",
                };
                if ui.button(format!("{key}  {}{copy}", e.name)).clicked() {
                    picked = Some(i);
                }
            }
            ui.label("1-9 / a-z pick, Esc closes");
        });
        if let Some(i) = picked {
            self.pick_open_with(i, ctx);
        } else if modal.should_close() {
            self.open_menu = None;
        }
    }

    fn pick_open_with(&mut self, i: usize, ctx: &egui::Context) {
        if let Some(entry) = self.open_menu.take().and_then(|m| m.get(i).cloned()) {
            self.open_with_entry(&entry, ctx);
        }
    }

    fn show_convert_chooser(&mut self, ctx: &egui::Context) {
        if !self.convert_chooser {
            return;
        }
        let n = self.playlist.action_targets().len();
        let modal = style::modal(ctx, self.ui_id("convert_chooser"), |ui| {
            ui.heading(format!(
                "Convert {n} image{} into the export folder",
                if n == 1 { "" } else { "s" }
            ));
            ui.label(blik_core::encode::CHOOSER_HINT);
        });
        if modal.should_close() {
            self.convert_chooser = false;
            self.status = Some("convert cancelled".to_string());
        }
    }
}

impl eframe::App for App {
    /// Before egui reads the frame's events: a key keeps the name it went down with (T-492).
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.held_keys.rename(&mut raw_input.events);
    }

    /// The window is closing (q, Escape, the compositor's close): remember where the viewer was.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let quit_at = *self.quit_at.get_or_insert_with(Instant::now);
        self.note_session();
        // D-328: every core's close begun before the first one waits, so stuck cores cost the exit
        // one CLOSE_WAIT in all
        #[cfg(feature = "video")]
        self.begin_video_closes();
        // the mpv core: its renderer goes while eframe's OpenGL context is still current; T-415 (the
        // owner's quits of 2002 .. 2007 ms, events.log 2026-12-04): its close's ms go to the event
        let closing = Instant::now();
        #[cfg(feature = "video")]
        if let Some(v) = self.video.as_mut() {
            v.close("viewer");
        }
        let close_ms = closing.elapsed().as_millis() as i64;
        // T-283: the collage's cores too, on the same context; left playing, a core's decode thread
        // still copied a frame back from VA-API while the process exited (SIGSEGV in `vaGetImage` on
        // hwdec=vaapi-copy)
        #[cfg(feature = "video")]
        self.cell_cores.close_all(self.verbose);
        #[cfg(feature = "video")]
        self.tiles_exit();
        // IPC (T-063): `shutdown` to every controller, then the socket file goes.
        let ipc_at = Instant::now();
        #[cfg(feature = "ipc")]
        if let Some(st) = &self.ipc {
            st.server.shutdown(Duration::from_millis(500));
        }
        let ipc_ms = ipc_at.elapsed().as_millis() as i64;
        // T-399 (DESIGN 43.2): ms from q (or the window's close) to here, the cores closed; T-415:
        // the viewer core's close and the socket's shutdown, the two waits of their own
        {
            use blik_core::events::{emit, Event, Val};
            let ms = quit_at.elapsed().as_millis() as i64;
            emit(
                Event::Quit,
                &[
                    ("ms", Val::Int(ms)),
                    ("close_ms", Val::Int(close_ms)),
                    ("ipc_ms", Val::Int(ipc_ms)),
                ],
            );
            if self.verbose {
                println!("blik: quit {ms} ms, the viewer core's close {close_ms} ms, the socket {ipc_ms} ms");
            }
        }
    }

    /// Runs before `ui` each frame, and alone while the window is hidden (another workspace): the IPC
    /// socket's commands run here so a controller never waits on a hidden window (T-063).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.host == Host::Window {
            if let Some(sig) = signals::take() {
                self.signal_quit(sig, ctx);
            }
        }
        #[cfg(feature = "ipc")]
        self.ipc_logic(ctx);
        // each view tile's own socket (T-208)
        #[cfg(all(feature = "ipc", feature = "video"))]
        self.tiles_views_logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let t0 = Instant::now();
        self.frame_ui(ui, Some(frame));
        self.note_pass(t0);
    }
}

impl App {
    /// One frame of a blik view, drawn into `ui`: the whole window, or a view tile's rectangle inside
    /// the tiles window (T-208, D-260), which reads no keyboard of its own (the window feeds it) and
    /// leaves the window's title, close button, dropped files, tree and bars to the window.
    /// `frame` is None for a view tile: the tiles window renders its video frame earlier, in
    /// `tiles_frame`, where eframe's frame is at hand.
    pub(crate) fn frame_ui(&mut self, ui: &mut egui::Ui, frame: Option<&mut eframe::Frame>) {
        let window = self.host == Host::Window;
        self.frame_start = Instant::now();
        self.waits.begin(self.frame_start);
        let ctx = ui.ctx().clone();
        self.note_ask();
        // A video's frame, drawn into its texture before anything else paints (T-116); then the tiles'
        // cores, each drawing into its own texture (T-161), and the view tiles' videos (T-208).
        #[cfg(feature = "video")]
        if let Some(frame) = frame {
            self.video_frame(&ctx, frame);
            self.note_shown_video();
            self.tiles_frame(&ctx, frame);
            self.tiles_shown();
        }
        #[cfg(not(feature = "video"))]
        let _ = frame;
        // The first frame knows the window: bound the first decodes by it before asking for any, so a
        // big JPEG paints first from its scaled decode (T-081). The draw region set below is at most
        // this size, so it never asks for a second decode.
        if self.want_pending {
            self.want_pending = false;
            let ppp = ctx.pixels_per_point();
            let r = if window {
                ctx.content_rect()
            } else {
                ui.max_rect()
            };
            self.limits = Limits {
                fit: (
                    (r.width() * ppp).round().max(1.0) as u32,
                    (r.height() * ppp).round().max(1.0) as u32,
                ),
                max_dim: self.max_tex,
                scaled_jpeg: self.jpeg_scaled_first_paint,
                strips: self.strip_detect,
            };
            self.prefetch.set_limits(self.limits);
            self.refocus();
        }
        // T-056: what asked for this frame, per second (`blik: why: main.rs:3100=30 ...`); an idle window
        // draws no frame, so it prints nothing.
        if self.verbose && window {
            for c in ctx.repaint_causes() {
                let file = c.file.rsplit('/').next().unwrap_or(c.file);
                self.repaint_tally.add(format!("{file}:{}", c.line));
            }
            let nr = (ctx.cumulative_frame_nr(), ctx.cumulative_pass_nr());
            if let Some(line) = self.repaint_tally.flush(Instant::now(), nr) {
                println!("blik: why: {line}");
            }
        }
        // A clipboard copy finished: say how it went (T-008).
        if let Some(rx) = &self.clipboard_rx {
            match rx.try_recv() {
                Ok(Ok(done)) => {
                    self.status = Some(done);
                    self.clipboard_rx = None;
                }
                Ok(Err(e)) => {
                    self.alert(format!("copy: {e}"));
                    self.clipboard_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint(),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.clipboard_rx = None,
            }
        }
        // Files dropped onto the window from outside (T-011); a drag from the grid onto the tree is a
        // different path (egui's own drag and drop, `drop_onto`).
        let dropped: Vec<PathBuf> = if !window {
            Vec::new()
        } else {
            ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            })
        };
        if !dropped.is_empty() && !self.exit_dialog {
            if self.verbose {
                println!("blik: dropped {} path(s)", dropped.len());
            }
            self.open_dropped(dropped);
        }
        if self.checker && self.checker_tex.is_none() {
            self.checker_tex = Some(ctx.load_texture(
                "checker",
                checker_image(),
                egui::TextureOptions::NEAREST_REPEAT,
            ));
        }
        if !self.first_frame_done {
            self.first_frame_done = true;
            if self.verbose && window {
                println!("blik: t_first_frame={}", self.started.elapsed().as_millis());
            }
            // T-399 (DESIGN 43.2): the window's first frame, ms from main()
            if window {
                use blik_core::events::{emit, Event, Val};
                emit(
                    Event::Start,
                    &[
                        ("ms", Val::Int(self.started.elapsed().as_millis() as i64)),
                        ("v", Val::Word(env!("CARGO_PKG_VERSION"))),
                    ],
                );
            }
        }

        // --- grid geometry BEFORE the key loop, so a row/page move on the first grid frame (or right after a
        // resize) already knows the column count; the grid paints later this frame at the same size.
        if self.mode == Mode::Grid {
            if let Some((cols, vis_rows)) = grid::geometry(
                ui.available_width() - self.tree.last_width,
                ui.available_height(),
                self.grid_zoom.cell(),
            ) {
                self.grid_cols = cols;
                self.grid_vis_rows = vis_rows;
            }
        }

        // The window-close button: a ONE-FRAME flag. With changed targets, cancel it now and open the
        // prompt; the prompt's own quit sets `quit_confirmed` so it is never cancelled in turn.
        if window && ctx.input(|i| i.viewport().close_requested()) && !self.quit_confirmed {
            if self.cull.is_some() || self.edit_run.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.wait_before_quit();
            } else if self.targets != self.targets_loaded {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.exit_dialog = true;
            } else {
                self.quit_confirmed = true;
            }
        }

        // Nothing may hold egui's own widget focus (a menu button from last frame, a scrollbar): its focus
        // traversal would swallow Tab / arrows / Escape before the app saw them (spike S6 gotcha 3). The
        // one exception is the "new folder" text field while its prompt is up.
        let prompt_open = self.prompt_open();
        // another view's text field may hold it: a view tile without the focus, or the window over a
        // focused view tile with a prompt up (T-208)
        let held_elsewhere = if window {
            self.tiles_view_prompt_open()
        } else {
            !self.tile_focused
        };
        if !prompt_open && !held_elsewhere {
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
        // A context menu owns the keyboard while it is open (Escape closes it, arrows walk it); so does
        // the prompt's text field.
        let menu_open = egui::Popup::is_any_open(&ctx) || prompt_open;

        // --- input: turn this frame's key presses into chords, look each up, run its command. A held key's
        // auto-repeat only drives movement-like commands (`Command::repeats`): riffle / zoom / pan repeat,
        // cull never does. RAW events, not the filtered `i.events`: egui's focus traversal claims Tab.
        let chords: Vec<(KeyChord, bool)> = if !window {
            std::mem::take(&mut self.fed_chords)
        } else {
            ctx.input(|i| {
                // `<` and `>` have no egui key (an ISO layout's `<>` key sends none at all): they come
                // from the typed text, on any layout (D-154), and the Comma / Period + shift key event
                // the same press sends on a US layout is dropped.
                let typed = |c: &str| {
                    i.raw
                        .events
                        .iter()
                        .any(|e| matches!(e, egui::Event::Text(t) if t == c))
                };
                let (lt, gt) = (typed("<"), typed(">"));
                i.raw
                    .events
                    .iter()
                    .filter_map(|ev| match ev {
                        egui::Event::Key {
                            key,
                            pressed: true,
                            modifiers,
                            ..
                        } if modifiers.shift
                            && ((*key == egui::Key::Comma && lt)
                                || (*key == egui::Key::Period && gt)) =>
                        {
                            None
                        }
                        egui::Event::Text(t) if t == "<" || t == ">" => Some((
                            KeyChord::plain(Key::Char(if t == "<" { '<' } else { '>' })),
                            false,
                        )),
                        egui::Event::Key {
                            key,
                            pressed: true,
                            repeat,
                            modifiers,
                            ..
                        } => to_core_key(*key).map(|k| {
                            let mut mods = to_core_mods(*modifiers);
                            // `?`, `{` and `}` arrive with shift held on most layouts; the binding
                            // and mpv's name are the plain character.
                            if matches!(k, Key::Char('?' | '{' | '}' | ':')) {
                                mods.shift = false;
                            }
                            (KeyChord::new(k, mods), *repeat)
                        }),
                        // egui-winit turns ctrl+c (with or without shift) into a Copy event and sends
                        // no key event for it; give the keymap its chord back (T-008).
                        egui::Event::Copy => Some((
                            KeyChord::new(
                                Key::Char('c'),
                                Mods {
                                    ctrl: true,
                                    shift: i.modifiers.shift,
                                    ..Mods::NONE
                                },
                            ),
                            false,
                        )),
                        _ => None,
                    })
                    .collect()
            })
        };
        // T-187: one line per frame under --verbose: when it started, the gap since the last one and
        // the key events it took (presses, repeats), so a riffle on a real screen shows where its
        // steps go (counts and times only). The window's frames only: a view tile is part of one.
        if self.verbose && window {
            let presses = chords.iter().filter(|(_, r)| !r).count();
            let since_ms = self.frame_prev_start.map_or(0.0, |p| {
                self.frame_start.duration_since(p).as_secs_f32() * 1000.0
            });
            println!(
                "blik: frame unix_ms={} since_ms={since_ms:.1} keys={presses} repeats={}",
                unix_ms_now(),
                chords.len() - presses
            );
        }
        self.frame_prev_start = Some(self.frame_start);
        // The recent-folders picker owns the keyboard while it is up.
        if !self.exit_dialog && self.tree.recent_open() {
            let mut chosen = None;
            for (chord, _) in &chords {
                if let Some(dir) = self.tree.recent_key(chord.key) {
                    chosen = Some(dir);
                }
            }
            if let Some(dir) = chosen {
                self.open_folder(dir, false);
            }
        }
        // The exit prompt owns the keyboard while it is up: s / f / Escape, nothing else.
        if self.exit_dialog {
            for (chord, _) in &chords {
                match chord.key {
                    Key::Char('s') if chord.mods == Mods::NONE => self.save_targets_and_quit(&ctx),
                    Key::Char('f') if chord.mods == Mods::NONE => self.quit_now(&ctx),
                    Key::Esc => self.exit_dialog = false,
                    _ => {}
                }
            }
        }
        // The key help owns the keyboard while it is up: Esc or a help key closes it, nothing else runs.
        let help_owned_keys = self.help.is_some();
        if let Some(mode) = self.help.filter(|_| !self.exit_dialog) {
            for (chord, repeat) in &chords {
                if !repeat
                    && (chord.key == Key::Esc
                        || self.keymap.lookup(mode, chord) == Some(Command::Help))
                {
                    self.help = None;
                }
            }
        }
        // The stats report's box owns the keyboard while it is up: Esc closes it (T-339).
        let stats_owned_keys = self.stats_shown();
        if stats_owned_keys
            && !self.exit_dialog
            && chords
                .iter()
                .any(|(chord, repeat)| !repeat && chord.key == Key::Esc)
        {
            self.close_stats();
        }
        // T-459: so does the box on a picture that cannot open.
        let fail_owned_keys = self.failure_up();
        if fail_owned_keys && !self.exit_dialog {
            self.failure_keys(&chords, &ctx);
        }
        // The convert chooser owns the keyboard while it is up (sampled first, like crop below, so
        // the picking key cannot fall through to the command loop in the same frame).
        // The bulk rotate prompt too (T-046): Enter all, s lossless only, Esc cancel.
        let bulk_owned_keys = self.bulk_prompt.is_some();
        if bulk_owned_keys && !self.exit_dialog {
            for (chord, repeat) in &chords {
                if *repeat || self.bulk_prompt.is_none() {
                    continue;
                }
                match chord.key {
                    Key::Esc => {
                        self.bulk_prompt = None;
                        self.status = Some("bulk rotate / flip cancelled".to_string());
                    }
                    Key::Enter if self.jpeg_lossy_fallback => self.confirm_bulk(true, &ctx),
                    Key::Char('s') if !chord.mods.ctrl && !chord.mods.alt => {
                        self.confirm_bulk(false, &ctx)
                    }
                    _ => {}
                }
            }
        }
        // The open-with chooser too (T-021): 1-9 / a-z pick an entry, Esc closes.
        let menu_owned_keys = self.open_menu.is_some();
        if menu_owned_keys && !self.exit_dialog {
            for (chord, repeat) in &chords {
                if *repeat || self.open_menu.is_none() {
                    continue;
                }
                match chord.key {
                    Key::Esc => self.open_menu = None,
                    Key::Char(c) if !chord.mods.ctrl && !chord.mods.alt && !chord.mods.super_ => {
                        let len = self.open_menu.as_ref().map_or(0, Vec::len);
                        if let Some(i) = blik_core::open_with::pick_index(c).filter(|i| *i < len) {
                            self.pick_open_with(i, &ctx);
                        }
                    }
                    _ => {}
                }
            }
        }
        let chooser_owned_keys = self.convert_chooser || self.video_chooser_up();
        if chooser_owned_keys && !self.exit_dialog {
            for (chord, repeat) in &chords {
                if *repeat || !(self.convert_chooser || self.video_chooser_up()) {
                    continue;
                }
                #[cfg(feature = "video")]
                if self.video_chooser {
                    self.video_chooser_key(chord, &ctx);
                    continue;
                }
                match chord.key {
                    Key::Esc => {
                        self.convert_chooser = false;
                        self.status = Some("convert cancelled".to_string());
                    }
                    Key::Char(c) if !chord.mods.ctrl && !chord.mods.alt && !chord.mods.super_ => {
                        if let Some((f, lossless)) =
                            blik_core::encode::chooser_pick(c, chord.mods.shift)
                        {
                            self.convert_chooser = false;
                            if f == blik_core::encode::Format::Avif && !blik_core::encode::AVIF_OUT
                            {
                                self.alert(blik_core::encode::NOTE_NO_AVIF.to_string());
                            } else {
                                self.start_export(batch::Op::Convert, Some(f), lossless, &ctx);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        // Crop mode owns the keyboard too: Enter writes, Escape cancels, everything else is ignored
        // (no quit-on-Esc surprise, no navigation under the overlay). Sampled BEFORE the handling
        // runs: the Enter that applies (or the Esc that cancels) clears `self.crop`, and without the
        // pre-sampled flag that same chord would fall through to the command loop below in the same
        // frame - the GUI proof caught Enter toggling the grid right after a crop wrote.
        let crop_owned_keys = self.crop.is_some();
        if crop_owned_keys && !self.exit_dialog && !menu_open {
            for (chord, repeat) in &chords {
                if *repeat {
                    continue;
                }
                match chord.key {
                    Key::Enter => self.apply_crop(&ctx),
                    Key::Esc => {
                        self.crop = None;
                        self.status = Some("crop cancelled".to_string());
                    }
                    _ => {}
                }
            }
        }
        // F2's plan owns the keyboard while it waits (T-227): Enter renames, any other key drops it;
        // sampled before, so the Enter that renames never reaches the command loop
        let rename_owned_keys = self.rename_waits();
        if rename_owned_keys && !self.exit_dialog && !menu_open {
            if let Some((chord, _)) = chords.iter().find(|(_, repeat)| !repeat) {
                self.rename_key(chord.key == Key::Enter && chord.mods == Mods::NONE, &ctx);
            }
        }
        // A fix verb's confirm line owns the keyboard the same way (T-337): a fresh Enter runs it
        let fix_owned_keys = self.fix_confirm.is_some();
        if fix_owned_keys && !self.exit_dialog && !menu_open {
            if let Some((chord, _)) = chords.iter().find(|(_, repeat)| !repeat) {
                self.fix_key(chord.key == Key::Enter && chord.mods == Mods::NONE, &ctx);
            }
        }
        // The first-run question owns the keyboard (D-125): 1-4 show a mode behind it, Enter writes
        // the shown one, Esc writes minimal (H-59).
        let first_run_owned_keys = self.first_run;
        if first_run_owned_keys && !self.exit_dialog {
            for (chord, repeat) in &chords {
                if *repeat || !self.first_run || chord.mods != Mods::NONE {
                    continue;
                }
                match chord.key {
                    Key::Char(c @ '1'..='4') => {
                        let i = c as usize - '1' as usize;
                        self.preview_first_run(blik_core::chrome::Chrome::ALL[i]);
                    }
                    Key::Enter => self.answer_first_run(self.first_run_pick),
                    Key::Esc => self.answer_first_run(blik_core::chrome::Chrome::Minimal),
                    _ => {}
                }
            }
        }
        // The file picker (T-079) takes every key but Esc, which closes it in one press (egui's text
        // field would take the first Esc to leave the name field).
        if self.dialog.is_some()
            && chords
                .iter()
                .any(|(c, repeat)| !repeat && c.key == Key::Esc && c.mods == Mods::NONE)
        {
            self.dialog = None;
            if self.verbose {
                println!("blik: dialog cancelled");
            }
        }
        // The tree's own table while the panel has the focus; the content's table otherwise.
        let key_mode = self.key_mode();
        for (chord, repeat) in chords {
            if menu_open
                || self.exit_dialog
                || self.quit_confirmed
                || crop_owned_keys
                || self.crop.is_some()
                || chooser_owned_keys
                || self.convert_chooser
                || self.video_chooser_up()
                || menu_owned_keys
                || self.open_menu.is_some()
                || bulk_owned_keys
                || self.bulk_prompt.is_some()
                || help_owned_keys
                || self.help.is_some()
                || stats_owned_keys
                || self.stats_shown()
                || fail_owned_keys
                || self.failure_up()
                || first_run_owned_keys
                || self.first_run
                || self.dialog.is_some()
                || rename_owned_keys
                || fix_owned_keys
                || self.strip_types()
            {
                break;
            }
            // an open list of the video's strip moves, picks and closes by its own keys (T-496)
            #[cfg(feature = "video")]
            if self.strip_list_takes(&chord) {
                continue;
            }
            self.key_now = Some(chord);
            if !repeat {
                self.presses += 1;
                // Esc takes the card of the list's end away (T-458) and does nothing else
                if chord.key == Key::Esc && chord.mods == Mods::NONE && self.list_end.is_some() {
                    ctx.request_repaint();
                    continue;
                }
            }
            // Esc hides the F10 menu bar before it reaches the keymap (where it may quit).
            if self.menu_bar_shown && chord.key == Key::Esc && chord.mods == Mods::NONE {
                self.toggle_menu_bar(&ctx);
                continue;
            }
            // A controller's `keybind` (T-063) owns its key while bound, over blik's own binding.
            #[cfg(feature = "ipc")]
            if self.ipc_key(&chord, repeat, &ctx) {
                if self.quit_confirmed {
                    return;
                }
                continue;
            }
            // T-388 (D-375): any key but close-all's own keeps the tiles the question asked about,
            // and does nothing else
            #[cfg(feature = "video")]
            if key_mode == Mode::Tiles
                && self.keymap.lookup(Mode::Tiles, &chord) != Some(Command::TilesCloseAll)
                && self.tiles_close_all_keep()
            {
                continue;
            }
            // T-390 (D-374): Esc closes an open more list first, and does nothing else
            #[cfg(feature = "video")]
            if key_mode == Mode::Tiles
                && chord.key == Key::Esc
                && chord.mods == Mods::NONE
                && self.tiles_more_close()
            {
                continue;
            }
            // Video tiles (T-161, D-226): the focused tile's mpv takes every key blik does not keep.
            #[cfg(feature = "video")]
            if key_mode == Mode::Tiles && self.tiles_key(&chord, repeat) {
                continue;
            }
            // A collage cell's video full size (T-209, D-262): Enter back to the page, w / Esc out of
            // the collage, as on a picture; [keys.video] would open the grid or quit.
            #[cfg(feature = "video")]
            if key_mode == Mode::Video && self.collage.is_some() {
                if let Some(cmd) = self.keymap.collage_video_takes(&chord) {
                    if !repeat {
                        self.collage_command(cmd);
                    }
                    continue;
                }
            }
            // A video (T-116, D-180): mpv takes every key blik does not keep.
            #[cfg(feature = "video")]
            if key_mode == Mode::Video && self.video_key(&chord, repeat, &ctx) {
                if self.quit_confirmed {
                    return;
                }
                continue;
            }
            if let Some(cmd) = self.keymap.lookup(key_mode, &chord) {
                if repeat && !cmd.repeats() {
                    continue;
                }
                // D-242 (T-181): right to left, the arrow keys trade next and previous; Page Down,
                // the socket and a click keep their direction
                let cmd = match cmd {
                    Command::Next | Command::Prev
                        if self.rtl
                            && key_mode == Mode::Viewer
                            && matches!(chord.key, Key::Left | Key::Right) =>
                    {
                        if cmd == Command::Next {
                            Command::Prev
                        } else {
                            Command::Next
                        }
                    }
                    c => c,
                };
                // D-240 (T-185): a held next / prev waits for the picture under the cursor, so a
                // riffle never runs past what it showed; the first press always moves.
                if repeat
                    && key_mode == Mode::Viewer
                    && matches!(cmd, Command::Next | Command::Prev)
                    && self.picture_pending()
                {
                    if self.verbose {
                        println!("blik: held {} waits for the picture", cmd.name());
                    }
                    continue;
                }
                if cmd == Command::CompareBlink {
                    self.compare_blink = self.compare.as_ref().map(|_| chord.key);
                }
                let before = self.playlist.cursor();
                self.key_held = repeat;
                self.execute(cmd, &ctx);
                self.key_held = false;
                if self.quit_confirmed {
                    return;
                }
                // A keyboard move of the grid cursor should scroll it into view (a wheel scroll must not).
                if self.mode == Mode::Grid && self.playlist.cursor() != before {
                    self.grid_scroll_to_cursor = true;
                }
            } else if !repeat && !self.tree.recent_open() {
                // Satty-style discoverability (RESEARCH_satty sec 4): an unbound chord shows its own
                // config spelling, so the user learns the `[keys.*]` string without docs.
                self.status = Some(format!("unbound: {}", chord.config_name()));
            }
        }

        self.key_now = None;

        // Slideshow: while on, advance on each interval and schedule the next wake. Off => no repaint queued,
        // so idle CPU stays ~0 (the reactive model). Works in either mode.
        // IPC `pause` and `loop-file inf` hold it without switching it off.
        let now = Instant::now();
        // `[view] slideshow_hover_pause`: the pointer over the window holds the time like a pause.
        if self.slideshow && self.slideshow_cfg.hover_pause {
            let over = if window {
                ctx.input(|i| i.pointer.has_pointer())
            } else {
                ui.rect_contains_pointer(ui.max_rect())
            };
            if over && !self.hover_held {
                self.hover_held = true;
                self.slide_timer.pause(now);
            } else if !over && self.hover_held {
                self.hover_held = false;
                if !self.paused {
                    self.slide_timer.resume(now);
                }
            }
        }
        // mpv's image-display-duration counts on pictures only: a video plays to its end, where D-184's
        // end rule moves on, and the next picture gets its full interval (a media library organizer's handoff 2026-10-17).
        if self.slideshow && !self.loop_hold && self.video_shown().is_none() {
            let interval = self.slide_interval();
            if self.slide_timer.due(now, interval) {
                if self.current_decoding() {
                    // D-191: a picture's interval runs while it shows; a strip's height comes only
                    // with its decode
                    self.slide_timer.restart(now);
                } else if self.collage_videos_wait() {
                    // D-262: a video cell is replaced only after one full play; its frames wake us
                } else if !self.strip_slide() {
                    self.slideshow_advance();
                }
            }
            if self.slideshow && !self.slide_timer.paused() {
                let mut wake = self.slide_timer.left(Instant::now(), interval);
                if self.collage_videos_wait() {
                    wake = wake.max(Duration::from_millis(100));
                }
                // The progress bar moves: at most 30 repaints a second while it shows (D-138).
                if self.progress_shows(&ctx) {
                    wake = wake.min(Duration::from_millis(33));
                }
                ctx.request_repaint_after(wake);
            }
        }

        // ----- layout: the tree panel (when shown) inside the fork's root Ui, then the content -----
        // Focus follows a primary press by LOCATION (never "last egui focus"): a press in the panel
        // focuses the tree, a press in the content focuses the content.
        let pressed_at = ctx.input(|i| {
            if i.pointer.primary_pressed() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });
        // The menu bar and the toolbar (T-062) above the tree and the content: the window's, never a
        // view tile's (T-208).
        if window {
            self.draw_chrome(ui, &ctx);
        }
        // the tiles take the whole window (T-161): the tree stays hidden under them
        let tree_shown = self.tree.open && !self.tiles_on() && window;
        if tree_shown {
            let inner = egui::Panel::left("tree_panel")
                .resizable(true)
                .default_size(self.tree.width)
                .min_size(160.0)
                .frame(
                    egui::Frame::NONE
                        .fill(color(self.palette.panel_background))
                        .inner_margin(egui::Margin::same(4)),
                )
                .show(ui, |ui| tree::draw(self, ui, &ctx));
            self.tree.last_width = inner.response.rect.width();
            if pressed_at.is_some_and(|p| inner.response.rect.contains(p)) {
                self.tree.focus = Focus::Tree;
            }
        }
        let inner = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.content(ui, &ctx));
        if tree_shown && pressed_at.is_some_and(|p| inner.response.rect.contains(p)) {
            self.tree.focus = Focus::Content;
        }
        tree::draw_drag_ghost(&ctx);
        tree::show_prompt(self, &ctx);
        tree::show_recent(self, &ctx);
        self.show_exit_dialog(&ctx);
        self.show_convert_chooser(&ctx);
        #[cfg(feature = "video")]
        self.show_video_chooser(&ctx);
        self.show_bulk_prompt(&ctx);
        self.show_open_menu(&ctx);
        self.poll_watch(&ctx);
        self.show_shrink_prompt(&ctx);
        self.show_help(&ctx);
        self.show_stats(&ctx);
        self.show_failure(&ctx);
        self.show_palette(&ctx);
        self.show_first_run(&ctx);
        self.show_dialog(&ctx);
        self.poll_save();
        self.poll_export();
        self.poll_png_copy();
        self.poll_png_backs(&ctx);
        #[cfg(feature = "video")]
        self.poll_video_tool();
        self.poll_bulk();
        self.poll_cull(&ctx);
        self.poll_sharpness();
        self.poll_filter();
        self.poll_folder_watch();
        self.poll_rename();
        if let Some((_, line)) = &self.fix_confirm {
            // the confirm line stays on the plate while it waits
            self.status = Some(line.clone());
        }
        self.poll_info_facts();
        self.poll_edit(&ctx);
        // Keys and the slideshow may have moved what a controller observes (T-063).
        #[cfg(feature = "ipc")]
        self.ipc_sync_all(&ctx);
        self.settle_status(&ctx);
        if let Some(left) = self.waits.wake() {
            ctx.request_repaint_after(left);
        }
    }
}

impl App {
    /// The content side of the window: the grid overview or the single-image viewer, painted into the
    /// area the tree panel leaves (the whole window when the panel is hidden).
    fn content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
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
                self.tiles_content(ui, &ctx, if shown.is_some() { area } else { rect }, &resp);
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
            self.tiles_content(ui, &ctx, area, &resp);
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
                top = draw_info_panel(ui.painter(), rect, &lines, &self.palette)
                    .max
                    .y
                    .max(top);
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
        // T-452: with `[mouse] click_navigates = false` a double click zooms to 2.5x at the pointer, and
        // back to fit from any other zoom (with it on, two clicks are two pictures)
        if resp.double_clicked()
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
        let ready = cur_id
            .and_then(|id| self.prefetch.get(id))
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
                        || tile_rows.is_some() != self.tiles.is_some()
                        || lut_changed
                        || refit
                }
                None => true,
            };
            // T-285, D-317: while the collage's page covers the window nobody sees this picture; it
            // goes up when the collage closes or a cell goes full size. Its upload in a page turn's
            // frames blacked the next new VA-API video core on radeonsi (T-286, journal 0336; why is
            // T-287's)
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
                    let (tex, tex_px) =
                        texture_of(&ctx, "current", shown, self.max_tex, self.want_nearest);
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
            // Crop overlay: dim everything outside the framed region, accent border + 8 handles +
            // a live size label. Same geometry as crop_pointer (view_transform).
            if let Some(cs) = &self.crop {
                if let Some(r) = cs.rect {
                    let (c, s) = self.view_transform(rect, cs.dims);
                    let (dw2, dh2) = (cs.dims.0 as f32 / 2.0, cs.dims.1 as f32 / 2.0);
                    let ts = |x: f32, y: f32| egui::pos2((x - dw2) * s + c.x, (y - dh2) * s + c.y);
                    let sel = egui::Rect::from_min_max(
                        ts(r.x as f32, r.y as f32),
                        ts((r.x + r.w) as f32, (r.y + r.h) as f32),
                    );
                    let v = rect;
                    let sc = sel.intersect(v);
                    let dim = style::CROP_DIM;
                    for part in [
                        egui::Rect::from_min_max(v.min, egui::pos2(v.max.x, sc.min.y)),
                        egui::Rect::from_min_max(egui::pos2(v.min.x, sc.max.y), v.max),
                        egui::Rect::from_min_max(
                            egui::pos2(v.min.x, sc.min.y),
                            egui::pos2(sc.min.x, sc.max.y),
                        ),
                        egui::Rect::from_min_max(
                            egui::pos2(sc.max.x, sc.min.y),
                            egui::pos2(v.max.x, sc.max.y),
                        ),
                    ] {
                        if part.width() > 0.0 && part.height() > 0.0 {
                            painter.rect_filled(part, 0.0, dim);
                        }
                    }
                    let accent = color(self.palette.accent);
                    painter.rect_stroke(
                        sel,
                        0.0,
                        egui::Stroke::new(2.0, accent),
                        egui::StrokeKind::Outside,
                    );
                    for hx in [-1i8, 0, 1] {
                        for hy in [-1i8, 0, 1] {
                            if hx == 0 && hy == 0 {
                                continue;
                            }
                            let px = match hx {
                                -1 => sel.min.x,
                                0 => sel.center().x,
                                _ => sel.max.x,
                            };
                            let py = match hy {
                                -1 => sel.min.y,
                                0 => sel.center().y,
                                _ => sel.max.y,
                            };
                            painter.rect_filled(
                                egui::Rect::from_center_size(
                                    egui::pos2(px, py),
                                    egui::vec2(8.0, 8.0),
                                ),
                                0.0,
                                accent,
                            );
                        }
                    }
                    style::plated(
                        painter,
                        sel.left_top() - egui::vec2(0.0, 8.0),
                        egui::Align2::LEFT_BOTTOM,
                        format!("{}x{}", r.w, r.h),
                        style::prop(style::BODY),
                        accent,
                        &self.palette,
                    );
                }
            }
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
        let mut info_bottom = rect.min.y;
        if self.show_info {
            if let Some(src) = &cur_source {
                use blik_core::InfoField as F;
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
                let mut lines: Vec<String> = Vec::new();
                for field in &fields {
                    let line = match field {
                        F::Plugins => {
                            lines.extend(self.plugin_lines(cur_id, &fields));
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
                                format!(
                                    "{:?}  {:.0}% of actual size",
                                    self.view.mode,
                                    scale * 100.0
                                )
                            }
                            None => format!("{:?}", self.view.mode),
                        }),
                        F::Rotation => (self.view.rotation_quarters != 0).then(|| {
                            format!("rotated {}deg", self.view.rotation_quarters as u32 * 90)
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
                        lines.push(l);
                    }
                }
                if self.verbose && self.info_said.as_ref() != Some(&lines) {
                    println!("blik: picture info: {}", lines.join(" | "));
                    self.info_said = Some(lines.clone());
                }
                let text_panel = (!lines.is_empty())
                    .then(|| draw_info_panel(painter, rect, &lines, &self.palette));
                if let Some(panel) = text_panel {
                    info_bottom = panel.max.y;
                }
                // the panels under the text take its width (T-304)
                #[cfg(feature = "wasm")]
                let info_w = text_panel.map_or(INFO_MIN_W, |panel| panel.width());
                #[cfg(feature = "wasm")]
                let plugins_here = fields.contains(&F::Plugins);
                #[cfg(feature = "wasm")]
                if self.show_histogram && plugins_here {
                    if let Some((id, res)) = &self.histogram {
                        if Some(*id) == cur_id {
                            info_bottom = draw_histogram(
                                painter,
                                rect,
                                (info_bottom, info_w),
                                res,
                                self.palette.panel_background,
                            );
                        }
                    }
                }
                #[cfg(feature = "wasm")]
                if self.show_colours && plugins_here {
                    if let Some((id, res, told)) = &mut self.colours {
                        if Some(*id) == cur_id {
                            let row = draw_swatches(
                                painter,
                                rect,
                                (info_bottom, info_w),
                                res,
                                self.palette.panel_background,
                            );
                            info_bottom = row.max.y;
                            if self.verbose && *told != Some(row.min) && res.is_ok() {
                                *told = Some(row.min);
                                println!(
                                    "blik: swatches drawn at {:.0} {:.0}, boxes {:.0} x {:.0} every {:.0}",
                                    row.min.x + SWATCH_PAD,
                                    row.min.y + SWATCH_PAD,
                                    swatch_w(info_w),
                                    SWATCH_H,
                                    swatch_w(info_w) + SWATCH_GAP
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
            };
            info_bottom = self.draw_loupe(painter, rect, p, info_bottom, &seen);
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
        self.draw_status_line(painter, overlay);
        self.draw_list_end(painter, overlay);
        if fail_here {
            self.fail_buttons(&ctx, overlay);
        }

        // --- colour management (T-052): `--verbose` names what it did for each shown picture ---
        if let (Some(id), Some(c)) = (cur_id, frames.as_ref().and_then(|f| f.colour.as_ref())) {
            if self.verbose && self.colour_said.as_ref().map(|(i, _)| *i) != Some(id) {
                println!("blik: {}", c.line());
                self.colour_said = Some((id, c.line()));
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
                style::mono(style::BODY),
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
                style::mono(style::BODY),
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
                style::mono(style::BODY),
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
                style::mono(style::BODY),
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

/// Repaint causes counted per second (T-056): `add` each cause of a frame, `flush` once a second has
/// passed gives `file:line=count ... (frames F, passes P)` (most frequent first; the frames and egui
/// passes drawn since the last line, T-126) or nothing when no cause came in. A frame egui adds by
/// itself (the second "settle" frame of a `request_repaint()`) has no cause of its own: only the
/// frame count shows it.
struct RepaintTally {
    since: Instant,
    counts: BTreeMap<String, u32>,
    /// egui's cumulative frame and pass numbers at the last line.
    nr: (u64, u64),
}

impl RepaintTally {
    fn new(now: Instant) -> Self {
        RepaintTally {
            since: now,
            counts: BTreeMap::new(),
            nr: (0, 0),
        }
    }

    fn add(&mut self, cause: String) {
        *self.counts.entry(cause).or_insert(0) += 1;
    }

    /// `nr`: egui's `cumulative_frame_nr()` and `cumulative_pass_nr()` now.
    fn flush(&mut self, now: Instant, nr: (u64, u64)) -> Option<String> {
        if now.saturating_duration_since(self.since) < Duration::from_secs(1) {
            return None;
        }
        self.since = now;
        let (frames, passes) = (
            nr.0.saturating_sub(self.nr.0),
            nr.1.saturating_sub(self.nr.1),
        );
        self.nr = nr;
        if self.counts.is_empty() {
            return None;
        }
        let mut v: Vec<(String, u32)> = std::mem::take(&mut self.counts).into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let causes = v
            .iter()
            .map(|(k, n)| format!("{k}={n}"))
            .collect::<Vec<_>>()
            .join(" ");
        Some(format!("{causes} (frames {frames}, passes {passes})"))
    }
}

/// Map an egui key to blik-core's toolkit-agnostic `Key`. Unmapped keys return `None` (ignored). This is
/// the egui-specific half of the input seam; a TUI front-end writes its own version.
fn to_core_key(k: egui::Key) -> Option<Key> {
    use egui::Key as E;
    Some(match k {
        E::ArrowLeft => Key::Left,
        E::ArrowRight => Key::Right,
        E::ArrowUp => Key::Up,
        E::ArrowDown => Key::Down,
        E::Space => Key::Space,
        E::Enter => Key::Enter,
        E::Escape => Key::Esc,
        E::Backspace => Key::Backspace,
        E::Delete => Key::Delete,
        E::Tab => Key::Tab,
        E::Home => Key::Home,
        E::End => Key::End,
        E::PageUp => Key::PageUp,
        E::PageDown => Key::PageDown,
        E::Plus => Key::Plus,
        E::Minus => Key::Minus,
        E::Equals => Key::Equals,
        E::Comma => Key::Char(','),
        E::Questionmark => Key::Char('?'),
        // `:` (T-332's palette) arrives as shift+; on a US layout, as its own key on others
        E::Colon => Key::Char(':'),
        E::Semicolon => Key::Char(';'),
        E::Slash => Key::Char('/'),
        E::Period => Key::Char('.'),
        E::OpenBracket => Key::Char('['),
        E::CloseBracket => Key::Char(']'),
        // mpv's x0.5 / x2 speed keys (T-217): shift+[ / shift+] arrive as their typed text
        E::OpenCurlyBracket => Key::Char('{'),
        E::CloseCurlyBracket => Key::Char('}'),
        E::Num0 => Key::Char('0'),
        E::Num1 => Key::Char('1'),
        E::Num2 => Key::Char('2'),
        E::Num3 => Key::Char('3'),
        E::Num4 => Key::Char('4'),
        E::Num5 => Key::Char('5'),
        E::Num6 => Key::Char('6'),
        E::Num7 => Key::Char('7'),
        E::Num8 => Key::Char('8'),
        E::Num9 => Key::Char('9'),
        E::A => Key::Char('a'),
        E::B => Key::Char('b'),
        E::C => Key::Char('c'),
        E::D => Key::Char('d'),
        E::E => Key::Char('e'),
        E::F => Key::Char('f'),
        E::G => Key::Char('g'),
        E::H => Key::Char('h'),
        E::I => Key::Char('i'),
        E::J => Key::Char('j'),
        E::K => Key::Char('k'),
        E::L => Key::Char('l'),
        E::M => Key::Char('m'),
        E::N => Key::Char('n'),
        E::O => Key::Char('o'),
        E::P => Key::Char('p'),
        E::Q => Key::Char('q'),
        E::R => Key::Char('r'),
        E::S => Key::Char('s'),
        E::T => Key::Char('t'),
        E::U => Key::Char('u'),
        E::V => Key::Char('v'),
        E::W => Key::Char('w'),
        E::X => Key::Char('x'),
        E::Y => Key::Char('y'),
        E::Z => Key::Char('z'),
        E::F1 => Key::F(1),
        E::F2 => Key::F(2),
        E::F3 => Key::F(3),
        E::F4 => Key::F(4),
        E::F5 => Key::F(5),
        E::F6 => Key::F(6),
        E::F7 => Key::F(7),
        E::F8 => Key::F(8),
        E::F9 => Key::F(9),
        E::F10 => Key::F(10),
        E::F11 => Key::F(11),
        E::F12 => Key::F(12),
        _ => return None,
    })
}

/// Map egui modifiers to blik-core's. egui does not report the Linux Super/Logo key, so `super_` stays false.
fn to_core_mods(m: egui::Modifiers) -> Mods {
    Mods {
        ctrl: m.ctrl,
        alt: m.alt,
        shift: m.shift,
        super_: false,
    }
}

/// The histogram panel of the `i` overlay (T-098) under the text panel: red, green and blue as three
/// curves over 256 bins, scaled to the tallest bin; or the plugin's error line. Returns its bottom.
#[cfg(feature = "wasm")]
fn draw_histogram(
    painter: &egui::Painter,
    rect: egui::Rect,
    (top, w): (f32, f32),
    res: &Result<blik_core::plugin::Histogram, String>,
    plate: [u8; 3],
) -> f32 {
    let pad = 8.0;
    let y = if top > rect.min.y {
        top + 6.0
    } else {
        rect.min.y + 10.0
    };
    let h = if res.is_ok() { 96.0 } else { 34.0 };
    let panel = egui::Rect::from_min_size(egui::pos2(rect.min.x + 10.0, y), egui::vec2(w, h));
    painter.rect_filled(panel, 4.0, style::plate_on(plate));
    match res {
        Ok(hist) => {
            let peak = hist.peak().max(1) as f32;
            let (x0, y0) = (panel.min.x + pad, panel.max.y - pad);
            let (bw, bh) = ((w - 2.0 * pad) / 255.0, h - 2.0 * pad);
            for (bins, colour) in [
                (&hist.r, style::HIST_RED),
                (&hist.g, style::HIST_GREEN),
                (&hist.b, style::HIST_BLUE),
            ] {
                let points = bins
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| egui::pos2(x0 + i as f32 * bw, y0 - c as f32 / peak * bh))
                    .collect();
                painter.add(egui::Shape::line(points, egui::Stroke::new(1.2, colour)));
            }
        }
        Err(e) => {
            painter.text(
                panel.min + egui::vec2(pad, pad),
                egui::Align2::LEFT_TOP,
                format!("histogram: {e}"),
                style::mono(style::BODY),
                style::PANEL_ERROR,
            );
        }
    }
    panel.max.y
}

/// The swatch row's layout (T-103): its padding, each box's height and the gap between boxes; five
/// boxes fill the width the text panel and the histogram above them take (T-304).
#[cfg(feature = "wasm")]
const SWATCH_PAD: f32 = style::PAD;
#[cfg(feature = "wasm")]
const SWATCH_GAP: f32 = 6.0;
#[cfg(feature = "wasm")]
const SWATCH_H: f32 = 30.0;

/// Each swatch box's width in a row `w` wide.
#[cfg(feature = "wasm")]
fn swatch_w(w: f32) -> f32 {
    (w - 2.0 * SWATCH_PAD - 4.0 * SWATCH_GAP) / 5.0
}

/// The swatch row of the `i` overlay (T-103) under the panels above it: one box per dominant
/// colour, the largest share first, its share in the box's corner; or the plugin's error line.
/// Returns the row's rectangle.
#[cfg(feature = "wasm")]
fn draw_swatches(
    painter: &egui::Painter,
    rect: egui::Rect,
    (top, w): (f32, f32),
    res: &Result<Vec<blik_core::plugin::Swatch>, String>,
    plate: [u8; 3],
) -> egui::Rect {
    let sw = swatch_w(w);
    let y = if top > rect.min.y {
        top + 6.0
    } else {
        rect.min.y + 10.0
    };
    let h = if res.is_ok() {
        SWATCH_H + 2.0 * SWATCH_PAD
    } else {
        34.0
    };
    let panel = egui::Rect::from_min_size(egui::pos2(rect.min.x + 10.0, y), egui::vec2(w, h));
    painter.rect_filled(panel, 4.0, style::plate_on(plate));
    match res {
        Ok(swatches) => {
            for (k, s) in swatches.iter().enumerate() {
                let min =
                    panel.min + egui::vec2(SWATCH_PAD + k as f32 * (sw + SWATCH_GAP), SWATCH_PAD);
                let bx = egui::Rect::from_min_size(min, egui::vec2(sw, SWATCH_H));
                let [r, g, b] = s.rgb;
                painter.rect_filled(bx, 2.0, style::swatch(s.rgb));
                // dark text on a light swatch, light on a dark one
                let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
                let ink = if luma > 140.0 {
                    style::SWATCH_INK_DARK
                } else {
                    style::SWATCH_INK_LIGHT
                };
                painter.text(
                    bx.right_bottom() - egui::vec2(4.0, 3.0),
                    egui::Align2::RIGHT_BOTTOM,
                    format!("{:.0}%", s.share * 100.0),
                    style::mono(style::SMALL),
                    ink,
                );
            }
        }
        Err(e) => {
            painter.text(
                panel.min + egui::vec2(SWATCH_PAD, SWATCH_PAD),
                egui::Align2::LEFT_TOP,
                format!("colours: {e}"),
                style::mono(style::BODY),
                style::PANEL_ERROR,
            );
        }
    }
    panel
}

/// The `i` panel's narrowest width: the histogram's 255 bins and the five swatches under it fit.
const INFO_MIN_W: f32 = 280.0;

/// The `i` overlay's panel at the area's top left (a picture's, a video's, the grid's, a tile's): as
/// wide as its longest line up to half the area, a longer line cut in its middle with `...` (T-304);
/// returns its rectangle, an empty one at the area's top left when there are no lines.
fn draw_info_panel(
    painter: &egui::Painter,
    rect: egui::Rect,
    lines: &[String],
    palette: &blik_core::config::Palette,
) -> egui::Rect {
    if lines.is_empty() {
        return egui::Rect::from_min_size(rect.min, egui::Vec2::ZERO);
    }
    let pad = style::PAD;
    let lh = 18.0;
    let font = style::mono(style::BODY);
    let ink = style::text(palette);
    let width_of = |s: &str| {
        painter
            .layout_no_wrap(s.to_owned(), font.clone(), ink)
            .size()
            .x
    };
    let max_text = (rect.width() / 2.0).max(INFO_MIN_W) - 2.0 * pad;
    let shown: Vec<String> = lines
        .iter()
        .map(|l| fit::fit_middle(l, max_text, &width_of))
        .collect();
    let text_w = shown.iter().map(|l| width_of(l)).fold(0.0, f32::max);
    let origin = rect.min + egui::vec2(10.0, 10.0);
    let panel = egui::Rect::from_min_size(
        origin,
        egui::vec2(
            (text_w + 2.0 * pad).max(INFO_MIN_W),
            lines.len() as f32 * lh + pad * 2.0,
        ),
    );
    painter.rect_filled(panel, 4.0, style::plate(palette));
    for (k, line) in shown.into_iter().enumerate() {
        painter.text(
            origin + egui::vec2(pad, pad + k as f32 * lh),
            egui::Align2::LEFT_TOP,
            line,
            font.clone(),
            ink,
        );
    }
    panel
}

/// The container's name from libmpv's `file-format` (T-229): the demuxer's name list
/// (`mov,mp4,m4a,3gp,3g2,mj2` for an MP4) gives the entry that matches the file's extension `ext`
/// (lower case), else its first; a single name stays as it is.
#[cfg_attr(not(feature = "video"), allow(dead_code))]
fn container_name(list: &str, ext: Option<&str>) -> String {
    let mut names = list.split(',').map(str::trim).filter(|n| !n.is_empty());
    let first = names.clone().next().unwrap_or(list);
    ext.and_then(|e| names.find(|n| n.eq_ignore_ascii_case(e)))
        .unwrap_or(first)
        .to_string()
}

/// A video's `i` lines (T-211, D-274) from libmpv's properties (`video::INFO_PROPS`, as OSD strings)
/// and blik's own name, index, size and mtime; `fields` picks and orders them, `ext` (the file's
/// extension, lower case) picks the container's name from libmpv's list (T-229). A field whose
/// values are unavailable shows no line.
#[cfg(feature = "video")]
fn video_info_text(
    fields: &[blik_core::VideoInfoField],
    get: &dyn Fn(&str) -> Option<String>,
    own: &dyn Fn(blik_core::VideoInfoField) -> Option<String>,
    time: (Option<f64>, Option<f64>),
    ext: Option<&str>,
) -> Vec<String> {
    use blik_core::VideoInfoField as F;
    let mut lines = Vec::new();
    for f in fields {
        let line = match f {
            F::Name | F::Index | F::Size | F::MTime => own(*f),
            F::Dims => get("video-params/w")
                .zip(get("video-params/h"))
                .map(|(w, h)| format!("{w} x {h} px")),
            F::Format => {
                let parts: Vec<String> = [
                    get("file-format").map(|c| container_name(&c, ext)),
                    get("video-format"),
                ]
                .into_iter()
                .flatten()
                .map(|p| p.to_uppercase())
                .collect();
                (!parts.is_empty()).then(|| parts.join(", "))
            }
            F::Time => time.0.map(|t| match time.1 {
                Some(d) => format!("{} / {}", units::clock(t), units::clock(d)),
                None => units::clock(t),
            }),
            F::Fps => get("container-fps").map(|f| format!("{f} fps")),
            F::Bitrate => get("video-bitrate").map(|b| format!("video {b}")),
            F::Audio => get("audio-codec-name").map(|c| match get("audio-params/hr-channels") {
                Some(ch) => format!("audio {c} {ch}"),
                None => format!("audio {c}"),
            }),
            F::Hwdec => get("hwdec-current").map(|h| format!("hwdec {h}")),
            F::Colour => {
                let gamma = get("video-params/gamma");
                let prim = get("video-params/primaries");
                let hdr = matches!(gamma.as_deref(), Some("pq" | "hlg"));
                match (gamma, prim) {
                    (None, None) => None,
                    (g, p) => {
                        let rest: Vec<String> = if hdr { [g, p] } else { [p, g] }
                            .into_iter()
                            .flatten()
                            .collect();
                        Some(format!(
                            "{} {}",
                            if hdr { "HDR" } else { "SDR" },
                            rest.join(" ")
                        ))
                    }
                }
            }
        };
        if let Some(l) = line {
            lines.push(l);
        }
    }
    lines
}

/// Format a modification time as `YYYY-MM-DD HH:MM:SS UTC` (no timezone/locale dependency, no extra crate).
fn fmt_mtime_utc(t: std::time::SystemTime) -> String {
    let secs = t
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let (days, tod) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let (h, mi, s) = (tod / 3600, (tod % 3600) / 60, tod % 60);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02} UTC")
}

/// Civil (Gregorian) date from a count of days since 1970-01-01 (Howard Hinnant's algorithm). Returns
/// (year, month 1..12, day 1..31).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

/// Draw a textured quad centered at `center` with half-extents `half`, rotated by `angle` radians. A mesh
/// (not `Painter::image`) so 90-degree view rotation is a transform on the once-uploaded texture (D-010),
/// never a re-decode.
/// A strip over the texture limit (T-115, D-178): the decoded frame stays shared with the prefetch cache,
/// cut into tile rows; only the tiles near the view hold a texture.
struct StripTiles {
    frames: std::sync::Arc<blik_core::Frames>,
    frame: usize,
    rows: Vec<blik_core::view::TileRows>,
    tex: Vec<Option<egui::TextureHandle>>,
    nearest: bool,
    /// The neighbour tile whose pixels a worker is preparing.
    pending: Option<(usize, std::sync::mpsc::Receiver<egui::ColorImage>)>,
}

/// One tile's pixels as an egui image (`None` when its rows are outside the frame).
fn tile_image(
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

/// bench-knobs `BLIK_BENCH_TILE_ROWS` (D-176): whole rows, 16-8192; anything else (and every other build)
/// is none.
fn tile_rows_knob() -> Option<u32> {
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

/// A decoded frame as a GPU texture, downscaled first when it is over the GPU's `max_tex` limit (the
/// real dims stay with the caller for the fit); returns the handle and the texture's pixels.
fn texture_of(
    ctx: &egui::Context,
    name: &str,
    img: &blik_core::DecodedImage,
    max_tex: u32,
    nearest: bool,
) -> (egui::TextureHandle, (u32, u32)) {
    let downscaled;
    let src = if img.width > max_tex || img.height > max_tex {
        downscaled = blik_core::downscale_to_fit(img, max_tex);
        &downscaled
    } else {
        img
    };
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

fn draw_image_quad(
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
fn draw_image_quad_tinted(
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

/// Headless validation of the scan + prefetch loop (no window). Focuses each of the first `n` indices in
/// turn and measures how long until it is ready. `dwell_ms` models the user pausing to look at each image
/// (browse), which lets the worker run ahead; 0 means scrubbing as fast as decode allows (worst case).
fn run_selftest(mut playlist: Playlist, n: usize, dwell_ms: u64, cache_bytes: usize) {
    use std::time::{Duration, Instant};
    let mode = if dwell_ms > 0 { "browse" } else { "scrub" };
    let pf = Prefetcher::new(|| {}, cache_bytes);
    // No window here: size the cache entries as the bench rig's fullscreen draw region would, so the RSS
    // this prints is comparable to `bench.py` (a 3440x1440 output; 1416 = minus the sway bar).
    let limits = Limits {
        fit: (3440, 1416),
        max_dim: 8192,
        scaled_jpeg: false,
        strips: false,
    };
    pf.set_limits(limits);
    println!(
        "  limits: fit {}x{} max_dim {}",
        limits.fit.0, limits.fit.1, limits.max_dim
    );
    let n = n.min(playlist.len());
    let mut worst = 0.0_f64;
    let mut radius_seen = 0;
    for i in 0..n {
        playlist.go(i);
        let Some(id) = playlist.current_id() else {
            break;
        };
        let label = playlist
            .current()
            .map(|it| it.source.label())
            .unwrap_or_default();
        let t = Instant::now();
        // The app's rule: the radius follows the budget and the current entry's size (`radius_for`).
        let radius = radius_for(&pf, Some(id), cache_bytes);
        if radius != radius_seen {
            radius_seen = radius;
            println!(
                "  prefetch radius {radius} (cache_mb {})",
                cache_bytes / (1024 * 1024)
            );
        }
        pf.set_want(window_items(&playlist, radius));
        let mut decode_ms = 0.0_f32;
        let mut scale_ms = 0.0_f32;
        let mut cached = (0, 0);
        loop {
            if let Some(r) = pf.get(id) {
                decode_ms = r.decode_ms;
                scale_ms = r.scale_ms;
                cached = r.cached_dims();
                break;
            }
            if let Some(e) = pf.error(id) {
                println!("  [{}/{}] {label} FAILED: {e}", i + 1, n);
                break;
            }
            if t.elapsed() > Duration::from_secs(30) {
                println!("  [{}/{}] {label} TIMEOUT", i + 1, n);
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        worst = worst.max(ms);
        println!(
            "  [{}/{}] {label} ready in {:.1} ms (decode_ms={decode_ms:.1} scale_ms={scale_ms:.1} cached {}x{})",
            i + 1,
            n,
            ms,
            cached.0,
            cached.1
        );
        if dwell_ms > 0 {
            std::thread::sleep(Duration::from_millis(dwell_ms));
        }
    }
    println!(
        "selftest ({mode}): {n} images, worst {worst:.1} ms, rss {} MB",
        rss_kb() / 1024
    );
}

/// `--selftest-collage DIR [count]` (T-065, DESIGN 16): two collage pages of `count` pictures through the
/// read-ahead worker at the justified layout's largest cell on the bench's 3440x1416 region, as the app
/// asks for them. Prints each page's time and the decoded bytes against `[perf] cache_mb`; fails when a
/// page does not fit the budget.
fn run_selftest_collage(dir: &Path, count: usize, config_path: Option<&Path>) -> i32 {
    use blik_core::collage::{self, Layout};
    use blik_core::compare::Pane;
    let loaded = blik_core::config::load(config_path);
    if let Some(code) = config_stop::refused(&loaded) {
        return code;
    }
    let cache_bytes = loaded.cache_mb * 1024 * 1024;
    let files = scan_dir(dir);
    if files.len() < count {
        eprintln!(
            "blik: --selftest-collage: {} needs at least {count} images",
            dir.display()
        );
        return 2;
    }
    let pl = Playlist::new(files.into_iter().map(Source::File), 0);
    let pf = Prefetcher::new(|| {}, cache_bytes);
    let area = Pane::new(0.0, 0.0, 3440.0, 1416.0);
    let mut worst_bytes = 0usize;
    let mut fit = (0u32, 0u32);
    for page in 0..2usize.min(pl.len() / count) {
        let ids: Vec<ItemId> = pl.items()[page * count..(page + 1) * count]
            .iter()
            .map(|it| it.id)
            .collect();
        // The cell size comes from the pictures' shapes: 3:2 first, then the decoded sizes (as the app
        // lays out a page while it decodes).
        let aspects = vec![collage::UNKNOWN_ASPECT; count];
        let rects = collage::layout(Layout::Justified, area, &aspects, collage::GAP);
        let big = rects
            .iter()
            .fold((1.0f32, 1.0f32), |(w, h), r| (w.max(r.w), h.max(r.h)));
        fit = (big.0.round() as u32, big.1.round() as u32);
        pf.set_limits(Limits {
            fit,
            max_dim: 8192,
            scaled_jpeg: true,
            strips: false,
        });
        let t = Instant::now();
        pf.set_want(
            ids.iter()
                .filter_map(|id| pl.get(*id).map(|it| (*id, it.source.clone())))
                .collect(),
        );
        while !ids
            .iter()
            .all(|id| pf.get(*id).is_some() || pf.error(*id).is_some())
        {
            if t.elapsed() > Duration::from_secs(60) {
                println!("  page {}: TIMEOUT", page + 1);
                return 1;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let bytes: usize = ids
            .iter()
            .filter_map(|id| pf.get(*id))
            .map(|r| r.frames.bytes())
            .sum();
        worst_bytes = worst_bytes.max(bytes);
        let failed = ids.iter().filter(|id| pf.error(**id).is_some()).count();
        println!(
            "  page {}: {count} cells ready in {ms:.1} ms, cell fit {}x{}, decoded {} MB, {failed} failed",
            page + 1,
            fit.0,
            fit.1,
            bytes / (1024 * 1024)
        );
    }
    let ok = worst_bytes <= cache_bytes;
    println!(
        "selftest-collage: {count} a page, cell fit {}x{}, decoded {} MB of cache_mb {} ({}), rss {} MB",
        fit.0,
        fit.1,
        worst_bytes / (1024 * 1024),
        cache_bytes / (1024 * 1024),
        if ok { "inside" } else { "OVER" },
        rss_kb() / 1024
    );
    if ok {
        0
    } else {
        1
    }
}

/// Validate the in-flight handoff: fire several focus jumps WITHOUT waiting, then time until the newest is
/// ready. The worker must abandon the stale window and prioritize the latest focus (newest wins).
fn run_race(mut playlist: Playlist, cache_bytes: usize) {
    use std::time::{Duration, Instant};
    let len = playlist.len();
    if len < 3 {
        return;
    }
    let pf = Prefetcher::new(|| {}, cache_bytes);
    let radius = prefetch_radius(cache_bytes, FRAME_BYTES_ESTIMATE);
    let targets = [0usize, len / 2, len - 2];
    let final_idx = targets[targets.len() - 1];
    let t = Instant::now();
    // Fire the focus jumps back-to-back without waiting; the gen-gate makes the newest window win.
    for &i in &targets {
        playlist.go(i);
        pf.set_want(window_items(&playlist, radius));
    }
    let final_id = playlist.current_id().unwrap();
    loop {
        if pf.get(final_id).is_some() || pf.error(final_id).is_some() {
            break;
        }
        if t.elapsed() > Duration::from_secs(30) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    println!(
        "race: focus {:?} rapid -> newest ({}) ready in {:.1} ms",
        targets,
        final_idx,
        t.elapsed().as_secs_f64() * 1000.0
    );
}

/// Read-only headless thumbnail bench (NO window): scan the folder, then slide a fixed grid window across
/// the whole list decoding thumbnails through the `Thumbnailer` pool. Reports scan time, decode throughput,
/// and peak/final RSS - the flat RSS across a big folder is the proof the byte-budget thumb cache stays
/// bounded (does not track folder size). This is the "just CLI, no screen" grid bench.
fn run_selftest_thumbs(dir: &Path, max: Option<usize>, config_path: Option<&Path>) -> i32 {
    use blik_core::Thumbnailer;
    // A representative on-screen grid plus read-ahead; step one row per tick (matches grid.rs bookkeeping).
    const COLS: usize = 8;
    const ROWS: usize = 6;
    const READAHEAD_ROWS: usize = 3;
    // Scroll at a fixed cadence (a fast flick) rather than waiting per window - so the bench measures real
    // streaming throughput + RSS, always terminates, and never stalls on slow (e.g. NAS) I/O.
    const DWELL_MS: u64 = 25;
    const BUDGET_SECS: u64 = 40;
    let window = COLS * (ROWS + READAHEAD_ROWS);
    let step = COLS;

    let t0 = Instant::now();
    let files = scan_dir(dir);
    let scan_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let n = files.len();
    if n == 0 {
        eprintln!("blik: --selftest-thumbs: no images in {}", dir.display());
        return 2;
    }
    let limit = max.map_or(n, |m| m.min(n));
    let pl = Playlist::new(files.into_iter().map(Source::File), 0);
    // Use the configured pool width so tuning `[perf] thumb_workers` and re-benching reflects the real app.
    let loaded = blik_core::config::load(config_path);
    if let Some(code) = config_stop::refused(&loaded) {
        return code;
    }
    let workers = loaded.thumb_workers;
    let thumbs = Thumbnailer::new(|| {}, workers, loaded.perf_thumb_cache);

    println!(
        "selftest-thumbs: {n} images in {} (scrolling up to {limit}, budget {BUDGET_SECS}s)",
        dir.display()
    );
    println!(
        "  scan: {scan_ms:.0} ms  ({workers} workers, grid window {window} cells, step {step}, dwell {DWELL_MS}ms)"
    );

    selftest_jpeg_sources(pl.items());

    let mut peak_rss = rss_kb();
    let mut center = 0usize;
    let mut last_print = Instant::now();
    let t1 = Instant::now();
    while center < limit && t1.elapsed() < Duration::from_secs(BUDGET_SECS) {
        let end = (center + window).min(n);
        let want: Vec<(ItemId, Source)> = (center..end)
            .filter_map(|i| pl.items().get(i).map(|it| (it.id, it.source.clone())))
            .collect();
        thumbs.set_want(want, blik_core::thumbs::TIERS[0]);
        std::thread::sleep(Duration::from_millis(DWELL_MS));
        peak_rss = peak_rss.max(rss_kb());
        center += step;
        if last_print.elapsed() >= Duration::from_secs(5) {
            println!(
                "  ... scrolled {center}/{limit}, decoded {}, RSS {} MB",
                thumbs.decoded_count(),
                rss_kb() / 1024
            );
            last_print = Instant::now();
        }
    }
    // Let the final windows' in-flight decodes settle so the count is not truncated, sampling RSS meanwhile.
    let settle = Instant::now();
    while settle.elapsed() < Duration::from_secs(2) {
        peak_rss = peak_rss.max(rss_kb());
        std::thread::sleep(Duration::from_millis(20));
    }

    let run_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let decoded = thumbs.decoded_count();
    let per_s = decoded as f64 / (run_ms / 1000.0).max(0.001);
    println!(
        "  scrolled {center} images, decoded {decoded} thumbs in {run_ms:.0} ms ({per_s:.0}/s)"
    );
    // Where the workers' time went: if read + decode fill every worker, the per-thumb time explains the
    // rate; if the workers sat idle, the pool itself is the limit (T-050, H-32).
    let st = thumbs.stats();
    let tries = (st.preview + st.scaled + st.full + st.failed).max(1) as f64;
    let cache_ms = st.cache_hit_ms + st.cache_miss_ms + st.cache_store_ms;
    let busy =
        (st.read_ms + st.decode_ms + cache_ms) / (workers.max(1) as f64 * run_ms.max(1.0)) * 100.0;
    println!(
        "  pool: {} camera preview, {} scaled, {} full decode, {} failed, {} skipped as in flight; per thumb \
         read {:.1} ms + decode {:.1} ms; workers busy {busy:.0} %",
        st.preview,
        st.scaled,
        st.full,
        st.failed,
        st.in_flight,
        st.read_ms / tries,
        st.decode_ms / tries
    );
    if loaded.perf_thumb_cache {
        let each = |ms: f64, n: usize| ms / n.max(1) as f64;
        println!(
            "  disk cache: {} hits ({:.1} ms each), {} misses ({:.1} ms to look), {} stored ({:.1} ms \
             each), {} failed stores",
            st.cache_hits,
            each(st.cache_hit_ms, st.cache_hits),
            st.cache_misses,
            each(st.cache_miss_ms, st.cache_misses),
            st.cache_stored,
            each(st.cache_store_ms, st.cache_stored + st.cache_errors),
            st.cache_errors
        );
    }
    println!(
        "  thumb cache: {} MB retained (byte-budget bound)",
        thumbs.cache_bytes() / 1024 / 1024
    );
    println!(
        "  RSS: peak {} MB, final {} MB  (RSS above the cache = in-flight full-size decode buffers)",
        peak_rss / 1024,
        rss_kb() / 1024
    );
    0
}

/// `--selftest-decode` (T-022): every image in `dir` through the viewer's own decoder, no window - the
/// display-free check that would have caught T-001 (every HEIF / AVIF refused for three releases). Per
/// extension: files, decoded, damaged (decoded with a damage note), failed, frames, median / max ms and
/// the largest picture. Counts only, no file names (it may run on the owner's folders). Exit 1 when a
/// file failed.
fn run_selftest_decode(dir: &Path, config_path: Option<&Path>) -> i32 {
    #[derive(Default)]
    struct Row {
        files: usize,
        ok: usize,
        damaged: usize,
        failed: usize,
        frames: usize,
        ms: Vec<f64>,
        max_mp: f64,
        errors: BTreeMap<String, usize>,
    }
    // The viewer's ceiling too (D-202): loading the config sets `[perf] decode_max_mb` before any decode.
    let loaded = blik_core::config::load(config_path);
    for w in &loaded.warnings {
        eprintln!("blik: {w}");
    }
    if let Some(code) = config_stop::refused(&loaded) {
        return code;
    }
    let files = scan_dir(dir);
    if files.is_empty() {
        eprintln!("blik: --selftest-decode: no images in {}", dir.display());
        return 2;
    }
    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    let t0 = Instant::now();
    for path in &files {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let row = rows.entry(ext.clone()).or_default();
        row.files += 1;
        let t = Instant::now();
        let result = std::fs::read(path)
            .map_err(|e| e.kind().to_string())
            .and_then(|b| {
                blik_core::decode::decode_bytes(Some(&ext), &b).map_err(|e| e.to_string())
            });
        match result {
            Ok(f) => {
                row.ms.push(t.elapsed().as_secs_f64() * 1000.0);
                row.ok += 1;
                row.damaged += usize::from(f.damage.is_some());
                row.frames += f.frames.len();
                if let Some(first) = f.frames.first() {
                    let mp = first.image.width as f64 * first.image.height as f64 / 1e6;
                    row.max_mp = row.max_mp.max(mp);
                }
            }
            Err(e) => {
                row.failed += 1;
                let kind: String = e.chars().take(70).collect();
                *row.errors.entry(kind).or_default() += 1;
            }
        }
    }
    println!(
        "selftest-decode: {} images in {} ({:.1} s), decode ceiling {} MB",
        files.len(),
        dir.display(),
        t0.elapsed().as_secs_f64(),
        blik_core::decode::max_mb()
    );
    let mut failed = 0;
    for (ext, mut r) in rows {
        r.ms.sort_by(f64::total_cmp);
        let median = r.ms.get(r.ms.len() / 2).copied().unwrap_or(0.0);
        let max = r.ms.last().copied().unwrap_or(0.0);
        println!(
            "  {:<5} {:>5} files: {} ok, {} damaged, {} failed; {} frames; median {median:.0} ms, max \
             {max:.0} ms; largest {:.1} MP",
            if ext.is_empty() { "-" } else { &ext },
            r.files,
            r.ok,
            r.damaged,
            r.failed,
            r.frames,
            r.max_mp
        );
        for (e, n) in &r.errors {
            println!("        {n} x {e}");
        }
        failed += r.failed;
    }
    i32::from(failed > 0)
}

/// `--selftest-thumbs`' JPEG pass (T-050): up to 100 JPEGs spread over the folder, one thread, each
/// read and then thumbnailed three ways - the full decode, the camera's preview, the scaled decode - with
/// the median, mean and 90th percentile time of each, the files' size, how many files each source can
/// serve and why the rest were not scaled, and whether the preview shows the same picture as the photo's
/// own pixels. Counts and times only: no file names (it runs on the owner's photos).
fn selftest_jpeg_sources(items: &[blik_core::playlist::Item]) {
    use blik_core::jpeg_thumb::{difference, header_walk, preview_thumb, scaled_thumb, NoHeader};
    const SAMPLE: usize = 100;
    const PX: u32 = 256;
    let jpegs: Vec<&Path> = items
        .iter()
        .filter_map(|it| it.source.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
        })
        .collect();
    if jpegs.is_empty() {
        return;
    }
    let stride = jpegs.len().div_ceil(SAMPLE).max(1);
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let (mut read, mut full, mut preview, mut scaled) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut megabytes, mut megapixels) = (Vec::new(), Vec::new());
    let (mut unreadable, mut same, mut differ, mut other_shape) = (0, 0, 0, 0);
    let (mut too_small, mut refused) = (0, 0);
    let (mut resynced, mut not_jpeg, mut truncated, mut scan_first) = (0, 0, 0, 0);
    let mut sampled = 0;
    for path in jpegs.iter().step_by(stride) {
        sampled += 1;
        let t = Instant::now();
        let Ok(bytes) = std::fs::read(path) else {
            unreadable += 1;
            continue;
        };
        read.push(ms(t));
        megabytes.push(bytes.len() as f64 / 1e6);
        let size = match header_walk(&bytes) {
            Ok((size, skipped)) => {
                resynced += usize::from(skipped);
                megapixels.push(size.0 as f64 * size.1 as f64 / 1e6);
                Some(size)
            }
            Err(NoHeader::NotJpeg) => {
                not_jpeg += 1;
                None
            }
            Err(NoHeader::Truncated) => {
                truncated += 1;
                None
            }
            Err(NoHeader::ScanFirst) => {
                scan_first += 1;
                None
            }
        };
        let t = Instant::now();
        let whole = blik_core::decode::decode_bytes(Some("jpg"), &bytes)
            .ok()
            .and_then(|f| f.frames.into_iter().next())
            .map(|f| blik_core::downscale_to_fit(&f.image, PX));
        if whole.is_some() {
            full.push(ms(t));
        }
        let t = Instant::now();
        let from_preview = preview_thumb(&bytes, PX);
        if from_preview.is_some() {
            preview.push(ms(t));
        }
        let t = Instant::now();
        if scaled_thumb(&bytes, PX).is_some() {
            scaled.push(ms(t));
        } else {
            match size {
                // 1/2 of the long side under PX: nothing to save, the full decode is right
                Some((w, h)) if w.max(h) < PX * 2 => too_small += 1,
                _ => refused += 1,
            }
        }
        if let (Some(p), Some(w)) = (&from_preview, &whole) {
            match difference(p, w) {
                Some(d) if d <= 25.0 => same += 1,
                Some(_) => differ += 1,
                None => other_shape += 1,
            }
        }
    }
    // median, mean, 90th percentile
    let spread = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
        (!v.is_empty()).then(|| (at(0.5), v.iter().sum::<f64>() / v.len() as f64, at(0.9)))
    };
    let show = |name: &str, unit: &str, v: &mut Vec<f64>| match spread(v) {
        Some((m, mean, p90)) => println!(
            "  jpeg {name}: {} files, median {m:.1}, mean {mean:.1}, p90 {p90:.1} {unit}",
            v.len()
        ),
        None => println!("  jpeg {name}: 0 files"),
    };
    println!(
        "  jpeg sources (one thread, {sampled} of {} JPEGs, every {stride}th):",
        jpegs.len()
    );
    show("file size", "MB", &mut megabytes);
    show("pixels", "MP", &mut megapixels);
    show("file read", "ms", &mut read);
    show("full decode", "ms per thumb", &mut full);
    show("camera preview", "ms per thumb", &mut preview);
    show("scaled decode", "ms per thumb", &mut scaled);
    println!(
        "  jpeg not scaled: {too_small} under {} px, {refused} refused by libjpeg-turbo",
        PX * 2
    );
    println!(
        "  jpeg frame header: {resynced} found after stray bytes, {not_jpeg} not a JPEG by its bytes, \
         {truncated} cut short, {scan_first} scan before the header"
    );
    println!(
        "  jpeg preview vs the photo's pixels: {same} same, {differ} differ, {other_shape} another shape, \
         {unreadable} unreadable"
    );
}

/// Current resident set size in kB from /proc/self/status (0 if unavailable, e.g. non-Linux).
fn rss_kb() -> usize {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

/// Headless, DESTRUCTIVE cull smoke: drive the real `cull::` functions (move/copy/trash + undo) over a
/// throwaway sandbox and assert the filesystem + list effects. Refuses to run unless the dir holds a
/// `.blik-cull-sandbox` sentinel (so it can never touch real photos). Returns a process exit code.
fn run_selftest_cull(dir: &Path) -> i32 {
    use std::path::PathBuf;
    // The trash records absolute originals; a relative sandbox path (the one gen_cull_sandbox.sh
    // prints) made every undo-from-trash miss ("not found in trash"). The GUI already does this.
    let dir = &absolute_dir(dir);
    if !dir.join(".blik-cull-sandbox").exists() {
        eprintln!(
            "blik: refusing --selftest-cull: {} has no .blik-cull-sandbox sentinel.\n      \
             This test TRASHES and MOVES files - point it only at a throwaway sandbox \
             (see scripts/gen_cull_sandbox.sh).",
            dir.display()
        );
        return 2;
    }
    let files = scan_dir(dir);
    if files.len() < 2 {
        eprintln!(
            "blik: --selftest-cull needs at least 2 images in {}",
            dir.display()
        );
        return 2;
    }
    // Keep the trash round-trip out of the user's real trash: the `trash` crate puts a file that lives on
    // the home filesystem into `$XDG_DATA_HOME/Trash`, so point that at the sandbox. (A sandbox on another
    // mount uses that mount's `.Trash-<uid>` regardless.) Single-threaded here, so setting the env is safe.
    std::env::set_var("XDG_DATA_HOME", dir.join("xdg-data"));
    let mut pl = Playlist::new(files.into_iter().map(Source::File), 0);
    let start_len = pl.len();
    let mut targets: [Option<PathBuf>; 9] = std::array::from_fn(|_| None);
    targets[0] = Some(dir.join("bin1"));
    targets[1] = Some(dir.join("bin2"));
    let mut undo: Option<cull::CullOp> = None;
    let mut ok = true;
    let mut check = |cond: bool, what: &str| {
        println!("  [{}] {what}", if cond { "OK " } else { "FAIL" });
        ok &= cond;
    };

    // move current -> slot 1, then undo
    let name = pl.current().unwrap().source.label();
    let o = cull::send_targets(
        &mut pl,
        &targets,
        &mut undo,
        1,
        false,
        &blik_core::fileops::CompanionRule::builtin(),
    );
    println!("CULL {}", o.status);
    check(
        pl.len() == start_len - 1,
        "move removed the item from the list",
    );
    check(
        dir.join("bin1").join(&name).exists(),
        "moved file landed in bin1",
    );
    check(!dir.join(&name).exists(), "moved file left the inbox");
    let o = cull::undo_last(&mut pl, &mut undo);
    println!("UNDO {}", o.status);
    check(pl.len() == start_len, "undo restored the list length");
    check(
        dir.join(&name).exists(),
        "undo moved the file back to the inbox",
    );
    check(!dir.join("bin1").join(&name).exists(), "undo emptied bin1");

    // move again, seed an occupant at the original path, undo must REFUSE (never clobber), keep the entry
    // for a retry, and add no phantom list entry; clearing the occupant lets the retry succeed
    let name = pl.current().unwrap().source.label();
    let len_before = pl.len();
    let o = cull::send_targets(
        &mut pl,
        &targets,
        &mut undo,
        1,
        false,
        &blik_core::fileops::CompanionRule::builtin(),
    );
    println!("CULL {}", o.status);
    std::fs::write(dir.join(&name), b"occupant").unwrap_or_else(|e| eprintln!("seed: {e}"));
    let o = cull::undo_last(&mut pl, &mut undo);
    println!("UNDO {}", o.status);
    check(
        o.status.contains("1 failed (u retries)"),
        "undo onto an occupied original is refused + retryable",
    );
    check(
        std::fs::read(dir.join(&name)).ok().as_deref() == Some(b"occupant"),
        "the occupant was not overwritten",
    );
    check(
        pl.len() == len_before - 1,
        "no phantom list entry for the unrestored file",
    );
    check(undo.is_some(), "the failed entry stays in the undo record");
    std::fs::remove_file(dir.join(&name)).unwrap_or_else(|e| eprintln!("unseed: {e}"));
    let o = cull::undo_last(&mut pl, &mut undo);
    println!("UNDO {}", o.status);
    check(
        pl.len() == len_before && dir.join(&name).exists(),
        "the retry restored the file + list entry",
    );

    // copy current -> slot 2, then undo
    let name = pl.current().unwrap().source.label();
    let o = cull::send_targets(
        &mut pl,
        &targets,
        &mut undo,
        2,
        true,
        &blik_core::fileops::CompanionRule::builtin(),
    );
    println!("CULL {}", o.status);
    check(pl.len() == start_len, "copy did not change the list");
    check(
        dir.join(&name).exists(),
        "copy left the original in the inbox",
    );
    check(dir.join("bin2").join(&name).exists(), "copy landed in bin2");
    let o = cull::undo_last(&mut pl, &mut undo);
    println!("UNDO {}", o.status);
    check(
        !dir.join("bin2").join(&name).exists(),
        "undo removed the copy",
    );
    check(
        dir.join(&name).exists(),
        "original still present after copy-undo",
    );

    // trash current, then undo (round-trips the XDG trash)
    let name = pl.current().unwrap().source.label();
    let o = cull::trash_targets(
        &mut pl,
        &mut undo,
        false,
        &blik_core::fileops::CompanionRule::builtin(),
    );
    println!("CULL {}", o.status);
    check(
        pl.len() == start_len - 1,
        "trash removed the item from the list",
    );
    check(!dir.join(&name).exists(), "trashed file left the inbox");
    let o = cull::undo_last(&mut pl, &mut undo);
    println!("UNDO {}", o.status);
    check(pl.len() == start_len, "undo restored the list length");
    check(
        dir.join(&name).exists(),
        "undo restored the file from the trash",
    );

    // batch: mark several, cull them in one keystroke, undo restores all + auto-unmark
    if pl.len() >= 3 {
        let before = pl.len();
        let ids: Vec<u64> = pl.items().iter().take(3).map(|it| it.id).collect();
        let names: Vec<String> = ids
            .iter()
            .filter_map(|id| pl.get(*id).map(|it| it.source.label()))
            .collect();
        for id in &ids {
            pl.mark_toggle(*id);
        }
        check(pl.marked_count() == 3, "marked 3 images");
        let o = cull::trash_targets(
            &mut pl,
            &mut undo,
            false,
            &blik_core::fileops::CompanionRule::builtin(),
        );
        println!("CULL {}", o.status);
        check(
            pl.len() == before - 3,
            "batch trash removed 3 from the list",
        );
        check(pl.marked_count() == 0, "batch trash auto-unmarked the 3");
        check(
            names.iter().all(|n| !dir.join(n).exists()),
            "all 3 left the inbox",
        );
        let o = cull::undo_last(&mut pl, &mut undo);
        println!("UNDO {}", o.status);
        check(pl.len() == before, "undo restored all 3");
        check(
            names.iter().all(|n| dir.join(n).exists()),
            "all 3 back in the inbox",
        );
    }

    // T-049: 50 files moved to another filesystem (the temp dir, when it is one) on a worker
    // thread while this thread keeps polling like the window does, then the undo the same way
    let xdev = dir.join("xdev");
    let bin = std::env::temp_dir().join(format!("blik-selftest-xdev-{}", std::process::id()));
    let made = std::fs::create_dir_all(&xdev).and_then(|()| std::fs::create_dir_all(&bin));
    check(made.is_ok(), "made the cross-device sandbox and bin");
    let bytes_of = |i: usize| -> Vec<u8> { (0..2 << 20).map(|k| (k * 31 + i * 7) as u8).collect() };
    let names: Vec<PathBuf> = (0..50)
        .map(|i| xdev.join(format!("x_{i:02}.bin")))
        .collect();
    for (i, f) in names.iter().enumerate() {
        std::fs::write(f, bytes_of(i)).unwrap_or_else(|e| eprintln!("seed {}: {e}", f.display()));
    }
    {
        use std::os::unix::fs::MetadataExt;
        let dev = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
        if dev(&xdev) == dev(&bin) {
            println!(
                "  note: {} is on the sandbox's filesystem - the copy path is not exercised",
                bin.display()
            );
        } else {
            println!("  cross-device: {} -> {}", xdev.display(), bin.display());
        }
    }
    let mut xpl = Playlist::new(names.iter().cloned().map(Source::File), 0);
    let ids: Vec<ItemId> = xpl.items().iter().map(|it| it.id).collect();
    let mut xundo: Option<cull::CullOp> = None;
    let rule = blik_core::fileops::CompanionRule::builtin();
    match cull::plan_send(&xpl, &ids, &bin, false, "xdev", &rule) {
        Ok(job) => {
            let (done, ticks, gap, ms) = selftest_run_async(job);
            let (o, _) = cull::apply(&mut xpl, &mut xundo, done);
            println!("CULL {}", o.status);
            println!("  moved 50 x 2 MB in {ms:.0} ms, polling thread longest gap {gap:.1} ms");
            check(ticks == 50, "one progress tick per file");
            check(gap < 50.0, "the polling thread never waited 50 ms");
            check(
                xpl.is_empty(),
                "the list lost all 50 when the result landed",
            );
            check(
                names.iter().enumerate().all(|(i, f)| {
                    !f.exists()
                        && std::fs::read(bin.join(f.file_name().unwrap())).ok() == Some(bytes_of(i))
                }),
                "all 50 in the bin, byte for byte, none left behind",
            );
        }
        Err(o) => check(false, &format!("plan the move: {}", o.status)),
    }
    match cull::plan_undo(&mut xundo, true) {
        Ok(job) => {
            let (done, _, gap, ms) = selftest_run_async(job);
            let (o, _) = cull::apply(&mut xpl, &mut xundo, done);
            println!("UNDO {} ({ms:.0} ms, longest gap {gap:.1} ms)", o.status);
            check(
                xpl.items().iter().map(|it| it.id).collect::<Vec<_>>() == ids,
                "undo put all 50 back in their order",
            );
            check(
                names
                    .iter()
                    .enumerate()
                    .all(|(i, f)| std::fs::read(f).ok() == Some(bytes_of(i))),
                "undo brought every file back byte for byte",
            );
            check(
                std::fs::read_dir(&bin).map(|d| d.count()).ok() == Some(0),
                "undo emptied the bin",
            );
        }
        Err(o) => check(false, &format!("plan the undo: {}", o.status)),
    }
    for d in [&xdev, &bin] {
        std::fs::remove_dir_all(d).unwrap_or_else(|e| eprintln!("clean {}: {e}", d.display()));
    }

    println!("selftest-cull: {}", if ok { "PASS" } else { "FAIL" });
    i32::from(!ok)
}

/// `--selftest-cull`'s worker: run `job` on its own thread while this one polls every 5 ms, as the
/// window does. Returns the result, the progress ticks, this thread's longest gap between polls and
/// the run time (ms).
fn selftest_run_async(job: cull::CullJob) -> (cull::CullDone, usize, f64, f64) {
    let (tx, rx) = std::sync::mpsc::channel();
    let t = Instant::now();
    let worker = std::thread::spawn(move || {
        job.run(&|| {
            let _ = tx.send(());
        })
    });
    let (mut ticks, mut longest, mut last) = (0, Duration::ZERO, Instant::now());
    loop {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(()) => ticks += 1,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        longest = longest.max(last.elapsed());
        last = Instant::now();
    }
    let done = worker.join().expect("the cull worker panicked");
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    (done, ticks, ms(longest), ms(t.elapsed()))
}

/// Resolve CLI paths into (image list, start index):
/// - many paths -> exactly those, images only, in arg order (mpv-style playlist);
/// - one dir -> its images (immediate folder, non-recursive);
/// - one file -> its folder's images, positioned at the file (the riffle design);
/// - one file + `single` -> just that file, skipping the folder scan (fast on huge/slow dirs).
fn resolve_sources(
    paths: &[PathBuf],
    single: bool,
    recursive: bool,
) -> Result<(Vec<PathBuf>, usize), String> {
    // An image set file (`SET.toml`, T-065): its listed pictures, in its order.
    if paths.len() == 1 {
        if let Some(set) = blik_core::scan::image_set(&paths[0]) {
            return set.map(|files| (files, 0));
        }
    }
    if paths.len() > 1 {
        // An explicit playlist in the given order; a DIRECTORY among the arguments (`blik *`) expands to
        // its images in place (with `recursive`, its subfolders too) - v0.5.1: they used to be dropped.
        let mut imgs: Vec<PathBuf> = Vec::new();
        for p in paths {
            if let Some(set) = blik_core::scan::image_set(p) {
                imgs.extend(set?);
            } else if p.is_dir() {
                imgs.extend(scan_dir_with(p, recursive));
            } else if blik_core::scan::is_listed(p) {
                imgs.push(p.clone());
            }
        }
        if imgs.is_empty() {
            return Err("no image files among the given arguments".into());
        }
        return Ok((imgs, 0));
    }
    let p = &paths[0];
    if single {
        return if p.is_file() {
            Ok((vec![p.clone()], 0))
        } else if p.is_dir() {
            Err(format!(
                "--single needs a file, not a directory: {}",
                p.display()
            ))
        } else {
            Err(format!("not found: {}", p.display()))
        };
    }
    if p.is_dir() {
        Ok((scan_dir_with(p, recursive), 0))
    } else if p.is_file() {
        let parent = p
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut files = scan_dir_with(parent, false);
        let found = files
            .iter()
            .position(|f| f.as_path() == p.as_path())
            .or_else(|| {
                let cp = p.canonicalize().ok()?;
                files
                    .iter()
                    .position(|f| f.canonicalize().ok().as_deref() == Some(cp.as_path()))
            });
        let start = match found {
            Some(i) => i,
            None => {
                // The named file is ALWAYS in the list: the folder scan admits only known extensions (the
                // decoder sniffs magic bytes, so `shot.jpeg.bak` still decodes) and may come back empty
                // (an unreadable folder) - either way the user asked for THIS file, never for "the first
                // image of the folder" instead.
                let name = p
                    .file_name()
                    .ok_or_else(|| format!("no file name: {}", p.display()))?;
                files.push(parent.join(name));
                files.len() - 1
            }
        };
        Ok((files, start))
    } else {
        Err(format!("not found: {}", p.display()))
    }
}

/// `dir` made absolute (a relative CLI path resolved against the current directory), for the tree to
/// reveal and the title to name. `std::path::absolute` does not touch the disk; a path that cannot be
/// made absolute is used as given.
/// A comic book's line in the viewer (T-182, D-237): its name, its page count once the cover was read.
fn book_line(book: &Path) -> String {
    let name = file_name_of(book);
    match blik_core::archive::page_count(book) {
        Some(1) => format!("{name}: a comic book, 1 page - Enter opens it"),
        Some(n) => format!("{name}: a comic book, {n} pages - Enter opens it"),
        None => format!("{name}: a comic book - Enter opens it"),
    }
}

/// An opened book's line (T-189, D-239): "NAME: N pages - KEY goes back", KEY the viewer's key for
/// `leave_book` (a rebind included); no clause when nothing is bound to it.
fn opened_book_line(name: &str, n: usize, rtl: bool, back: Option<&str>) -> String {
    let pages = if n == 1 {
        "1 page".to_string()
    } else {
        format!("{n} pages")
    };
    // T-181 (D-242): a manga book says so
    let pages = if rtl {
        format!("{pages}, right to left")
    } else {
        pages
    };
    match back {
        Some(key) => format!("{name}: {pages} - {key} goes back"),
        None => format!("{name}: {pages}"),
    }
}

/// A comic book's pages as sources, in natural order (T-086, T-182), and its reading order from its
/// ComicInfo.xml (T-181, D-242: Ok(right to left), or why the file was not read): blik's own words
/// for a book it cannot read, or one with no pictures.
fn book_sources(book: &Path) -> Result<(Vec<Source>, Result<bool, String>), String> {
    let b = blik_core::archive::book(book)?;
    if b.pages.is_empty() {
        return Err(format!("no pictures in {}", book.display()));
    }
    let order = b
        .comicinfo
        .as_deref()
        .map_or(Ok(false), blik_core::archive::comicinfo_right_to_left);
    let shared = std::sync::Arc::new(book.to_path_buf());
    let pages = b
        .pages
        .into_iter()
        .map(|p| Source::Archive {
            book: std::sync::Arc::clone(&shared),
            entry: p.entry,
            name: p.name.into(),
        })
        .collect();
    Ok((pages, order))
}

fn absolute_dir(dir: &Path) -> PathBuf {
    std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// The command-line usage (`--help`, and the tail of every usage error).
const USAGE: &str = "usage: blik [OPTIONS] <file...|dir|http://URL...>
       blik init            write the complete default config (never overwrites an existing one)
       blik shrink -o DIR [OPTIONS] INPUT...    smaller copies into DIR (`blik shrink --help`)
       blik convert -o DIR --to FMT INPUT...    other-format copies into DIR (sources never touched)
       blik strip | orient -o DIR INPUT...      metadata-free / upright copies (`blik strip --help`)
       blik optimize -o DIR INPUT...            the same pixels in fewer bytes (JPEG, PNG)
       blik recompress -o DIR [--restore] INPUT...  JPEG <-> JPEG XL, the JPEG kept byte-exact
       blik rename | datefolders INPUT...       organize by capture date (dry run unless --apply)
       blik fixext | rawsplit INPUT...          right extensions / RAW halves into RAW/ (dry run)
       blik undo [LOG]                          reverse the newest rename / datefolders run
       blik check | stats INPUT...              find damaged files / what is in a folder
       blik dupes INPUT...                      exact + near-duplicate images (report only)
       blik pack --cbz | --pdf -o DIR INPUT...  each folder's images as one comic archive / PDF
       blik sheet -o DIR INPUT...               contact sheets: thumbnails + names, one JPEG per page
       blik theme NAME                          print a shipped theme's file, to start your own from
       blik --help | --version

  one file  opens its folder positioned at it (riffle); several files = a playlist; a dir = its images
  no argument  reopens the last folder at the last image; a dir returns to its last image ([session])
  BOOK.cbz     a comic archive (.cbz / .cbr / .cbt / .cb7, the format from its content): its pages, view-only
  --recursive, -r  a directory loads its subfolders too (own images first, then each subfolder)
  --single         open just the one file, no folder scan (fast on a huge or slow folder)
  --grid           start in the thumbnail grid instead of the viewer
  --compare-pairs A1 B1 A2 B2 ...  open the files as compare pairs: A1 the reference, B1 the
                   active pane, next / prev move both to the next pair (an even count of files)
  --tiles[=grid|centre|best]  play the videos among the files side by side in this window, each
                   tile its own mpv with its own list ([video] tiles = 6 at most, more files dealt
                   over them); Tab / alt+arrows move the focus, double click fills, q closes a tile,
                   alt+l the next layout; with
                   --input-ipc-server=SOCK and no file the window waits for tiles (--tile-into)
  --clip-screens FILE  screens of labelled clips side by side, one screen at a time: FILE holds
                   PATH<TAB>LABEL lines, a blank line between screens, 2 to 6 clips a screen, the
                   first the reference (REF); PageDown / PageUp the next / previous screen, y picks
                   the focused tile, = marks no visible difference
  --clip-picks FILE  append each pick on clip screens to FILE (made new; an existing file is
                   refused), a line SCREEN<TAB>TILE<TAB>LABEL<TAB>PATH or SCREEN<TAB>same
  --tile-sound=all|focused  whose sound the tiles in this window play, over [video] tile_sound
                   (all: every tile; focused: the outlined one); a --tile-into helper passes it on
  --tiles-bar-hidden  the tiles window starts with its bar away until the pointer reaches its
                   edge (needs [video] tiles_bar_hide_secs above 0); a --tile-into helper passes it on
  --tile-into=SOCK [--input-ipc-server=OWN] [FILE ...]  a new tile in the tiles window answering on
                   SOCK (started when nothing answers there), its own socket OWN; waits until the
                   tile closes (a controller starts this in place of a player)
  --tile-view      with --tile-into: the tile is a blik view (viewer, grid, collage, slideshow, its
                   videos in blik's core; OWN speaks as a blik window's socket), not a bare mpv
  --tile-starter=PID  with --tiles (a --tile-into helper sets it on the window it starts): the
                   window quits when PID ends before any tile came
  --keys=mpv       mpv's keys where they show on a picture (> < Enter, f, Esc leaves fullscreen,
                   Space pause, Alt+arrows pan, F8 / Shift+Enter grid); blik's own keys stay
                   on the rest; a right click pauses, a middle click is the previous picture
  --config PATH    use this config file for the run
  --no-gpu         draw on the CPU (Mesa lavapipe, package vulkan-swrast): no graphics-card memory,
                   zooming costs CPU ([perf] gpu = false does it always)
  --verbose, -v    print the resolved list, a first-paint timestamp, then each shown image, to stdout
  http(s)://URL    a picture over http or https, held in memory, view-only (several URLs and files =
                   one list; [plugins] http = false turns URLs off, [http] max_mb caps them)
  --input-ipc-server=PATH  a control socket speaking mpv's JSON protocol (loadlist, playlist-next,
                   observe_property, keybind, ...); with nothing named, blik starts empty and waits
  --image-display-duration=SECS|inf  mpv's slideshow: next picture every SECS (inf = hold)
  --http-header-fields='Name: value,...'  headers sent with every URL (a login token)
  --mpv-config=DIR --mpv-profile=NAME  the mpv folder and profile videos use (default
                   ~/.config/blik/mpv): a video plays through libmpv with mpv's keys, mouse and
                   on-screen controls; blik keeps its file keys ([keys.video])
  --log-file=PATH  libmpv's own log of the video core (mpv's log-file, at least -v -v): the tiles
                   this window opens log to PATH-tileN, a --tile-into helper's tile to the
                   helper's PATH; the grid's previews never log; blik's own lines stay on stderr
  --selftest <dir|file>          headless scan + prefetch benchmark (read-only)
  --selftest-thumbs <dir> [max]  headless thumbnail-pool benchmark (read-only)
  --selftest-collage <dir> [count]  two collage pages decoded at cell size: time, memory (read-only)
  --selftest-decode <dir>        decode every image headless: ok / failed counts per format (read-only)
  --selftest-cull <sandbox>      headless cull round-trip (DESTRUCTIVE; needs a .blik-cull-sandbox file)";

/// mpv's flags blik takes (T-063, T-074): what a controller that drives mpv for pictures passes.
#[derive(Default)]
struct MpvFlags {
    /// `--input-ipc-server=PATH`.
    ipc: Option<PathBuf>,
    /// `--image-display-duration=SECS|inf`: `Some(None)` = inf.
    duration: Option<Option<f32>>,
    /// `--http-header-fields="Name: value,..."`, every URL's request headers.
    headers: Vec<(String, String)>,
    /// `--mpv-config=DIR`: the mpv folder videos read (mpv.conf, input.conf, scripts/; D-180).
    mpv_config: Option<PathBuf>,
    /// `--mpv-profile=NAME`: a profile of that config applied to videos (a media library organizer's uosc + thumbfast).
    mpv_profile: Option<String>,
    /// `--log-file=PATH` (T-203, D-255): libmpv's own log of the video core.
    log_file: Option<PathBuf>,
}

impl MpvFlags {
    fn set(&mut self, name: &str, value: String) {
        match name {
            "--input-ipc-server" => {
                if !cfg!(feature = "ipc") {
                    usage_error("--input-ipc-server: IPC not compiled in (cargo feature `ipc`)");
                }
                if value.is_empty() {
                    usage_error("--input-ipc-server needs a PATH");
                }
                self.ipc = Some(PathBuf::from(value));
            }
            "--image-display-duration" => match blik_core::source::parse_display_duration(&value) {
                Ok(d) => self.duration = Some(d),
                Err(e) => usage_error(&e),
            },
            "--http-header-fields" => match blik_core::source::parse_header_fields(&value) {
                Ok(h) => self.headers.extend(h),
                Err(e) => usage_error(&e),
            },
            "--mpv-config" | "--mpv-profile" => {
                if !cfg!(feature = "video") {
                    usage_error(&format!(
                        "{name}: videos not compiled in (cargo feature `video`)"
                    ));
                }
                if value.is_empty() {
                    usage_error(&format!("{name} needs a value"));
                }
                if name == "--mpv-config" {
                    self.mpv_config = Some(PathBuf::from(value));
                } else {
                    self.mpv_profile = Some(value);
                }
            }
            "--log-file" => {
                if !cfg!(feature = "video") {
                    usage_error("--log-file: videos not compiled in (cargo feature `video`)");
                }
                if value.is_empty() {
                    usage_error("--log-file needs a PATH");
                }
                // absolute: a --tile-into helper hands it to a window started in another folder
                let p = PathBuf::from(value);
                self.log_file = Some(std::path::absolute(&p).unwrap_or(p));
            }
            other => usage_error(&format!("unknown flag '{other}'")),
        }
    }
}

/// The optional features this build has (D-128, T-066), for `--version`: a bug report names its build.
/// T-347 (D-338): JPEG XL's module or its libjxl cannot be opened (`--version`'s `jxl-paused`).
fn jxl_paused() -> bool {
    #[cfg(feature = "jxl")]
    {
        blik_core::jxl::status().is_err()
    }
    #[cfg(not(feature = "jxl"))]
    {
        false
    }
}

/// `tiles-most-99` names the cap's number (T-416): a changed `tiles::MOST` stops the build here
/// until the word follows it.
const TILES_MOST_WORD: bool = {
    assert!(blik_core::tiles::MOST == 99);
    true
};

fn features_line() -> String {
    let all = [
        ("turbo", cfg!(feature = "turbo")),
        ("avif-out", cfg!(feature = "avif-out")),
        ("heif", cfg!(feature = "heif")),
        ("libwebp", cfg!(feature = "libwebp")),
        ("png-squeeze", cfg!(feature = "png-squeeze")),
        ("jxl", cfg!(feature = "jxl")),
        // T-347 (D-338): JPEG XL's module or its libjxl is missing (the module opened here, ~0.9 ms,
        // spike S35); a controller reads that JPEG XL pictures will show the paused line
        ("jxl-paused", jxl_paused()),
        ("ipc", cfg!(feature = "ipc")),
        ("http", cfg!(feature = "http")),
        ("chrome-icons", cfg!(feature = "chrome-icons")),
        ("wasm", cfg!(feature = "wasm")),
        ("video", cfg!(feature = "video")),
        ("comics", cfg!(feature = "comics")),
        // a capability, not a cargo feature: `--log-file` (D-255), so a controller passes it only here
        ("log-file", cfg!(feature = "video")),
        // capabilities a controller gates on (T-207, D-259): Esc never quits the tiles window, and
        // F8 / Shift+Enter open the grid on a video under `--keys=mpv`
        ("tiles-esc", cfg!(feature = "video")),
        ("video-grid-keys", cfg!(feature = "video")),
        // T-208 (D-260): `--tile-into=SOCK --tile-view` opens a tile that is a whole blik view
        // (the tiles window needs `video`, a tile's socket `ipc`)
        ("view-tile", cfg!(all(feature = "video", feature = "ipc"))),
        // T-209 (D-262): the collage's video cells play
        ("video-collage", cfg!(feature = "video")),
        // T-252 (D-302): `set_property http-header-fields` on a plain window's and a view tile's
        // socket, so a controller can keep a credential off the command line
        ("socket-header-fields", cfg!(feature = "ipc")),
        // T-254: a key bound on a view tile's socket wins over `[keys.tiles]` (D-277)
        (
            "view-tile-binds",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-255 (D-304): a view tile on a video-only list is measured against plain tiles
        // (`PARTS=viewvideo`), so a controller may start one there to get blik's grid on a video
        (
            "view-tile-videos",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-402 (D-382): `["blik", "button_state", ID, "off" | "on"]` on a tile's socket
        (
            "button-state",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-403 (D-383): `--tiles-bar-hidden`, the tiles window's bar away at the start
        ("tiles-bar-hidden", cfg!(feature = "video")),
        // T-416 (D-389): a tiles window takes up to `tiles::MOST` (99) tiles, so a controller's 10th
        // and later `--tile-into` helpers join it instead of opening a second window
        ("tiles-most-99", cfg!(feature = "video") && TILES_MOST_WORD),
        // T-419 (D-390): a refused `button_add` replies `invalid parameter: <reason>`
        (
            "button-add-reason",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-481 (D-404): `button_add`'s `slow` / `slow=N`, `button_done ID TEXT [fail]`,
        // `button_state ID lit | unlit`; the ring and the answer's plate
        (
            "button-answer",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-486 (D-405): a helper's tile sends `blik-shown` at each item's first frame, the helper
        // prints `blik: shown ...` under `--verbose`; a window's own tile `blik: tile N shown ...`
        ("tile-shown", cfg!(all(feature = "video", feature = "ipc"))),
    ];
    let on: Vec<&str> = all.iter().filter(|(_, on)| *on).map(|(n, _)| *n).collect();
    if on.is_empty() {
        "no optional features".to_string()
    } else {
        format!("features: {}", on.join(" "))
    }
}

/// `[ipc] server = "auto"` (T-066, D-132): `$XDG_RUNTIME_DIR/blik/blik-<pid>.sock`, its folder made
/// owner-only at creation (a creation mode, never a chmod of an existing folder).
#[cfg(feature = "ipc")]
fn auto_socket_path() -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let run = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .ok_or("[ipc] server = \"auto\": no $XDG_RUNTIME_DIR, no socket")?;
    let dir = PathBuf::from(run).join("blik");
    if !dir.is_dir() {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|e| format!("[ipc] server = \"auto\": {}: {e}", dir.display()))?;
    }
    Ok(dir.join(format!("blik-{}.sock", std::process::id())))
}

/// Print a usage error + the usage text to stderr and exit 2.
fn usage_error(msg: &str) -> ! {
    eprintln!("blik: {msg}\n{USAGE}");
    std::process::exit(2);
}

/// `--tiles=LAYOUT` (T-161, D-226; centre and best D-229): a tile layout, or a usage error naming them.
fn tiles_layout(name: &str) -> blik_core::collage::Layout {
    use blik_core::collage::Layout;
    Layout::from_name(name)
        .filter(|l| Layout::TILES.contains(l))
        .unwrap_or_else(|| {
            let names: Vec<&str> = Layout::TILES.iter().map(|l| l.name()).collect();
            usage_error(&format!(
                "--tiles: layout '{name}' is not one of {}",
                names.join(" | ")
            ))
        })
}

/// `--tile-sound=all|focused` (T-176, D-230): this window's tile sound, or a usage error naming them.
fn parse_tile_sound(name: &str) -> blik_core::config::TileSound {
    use blik_core::config::TileSound;
    TileSound::from_name(name).unwrap_or_else(|| {
        usage_error(&format!(
            "--tile-sound: '{name}' is not one of {}",
            TileSound::NAMES.join(" | ")
        ))
    })
}

/// `--keys NAME`: a known key profile, or a usage error naming the profiles.
fn key_profile(name: &str) -> KeyProfile {
    name.parse()
        .unwrap_or_else(|e: String| usage_error(&format!("--keys: {e}")))
}

/// T-407, D-385: `PWD` names the real cwd, or it goes. libmpv turns a relative file name into a full one
/// with `$PWD` before the real cwd (mpv misc/path_utils.c `mp_getcwd`), so a start with a cwd and an
/// old `PWD` (a launcher, a test harness) played nothing from a relative name. A shell keeps `PWD`
/// only while it names the cwd (POSIX `cd`); blik does the same: a `PWD` that is the cwd by another
/// name (a symlink) stays, any other becomes the real cwd. Runs first in `main`, before any thread.
fn pwd_follows_cwd() {
    use std::os::unix::fs::MetadataExt;
    let Ok(cwd) = std::env::current_dir() else {
        return;
    };
    let Some(pwd) = std::env::var_os("PWD") else {
        return;
    };
    let same =
        |a: &std::fs::Metadata, b: &std::fs::Metadata| a.dev() == b.dev() && a.ino() == b.ino();
    match (std::fs::metadata(&pwd), std::fs::metadata(&cwd)) {
        (Ok(p), Ok(c)) if Path::new(&pwd).is_absolute() && same(&p, &c) => {}
        _ => std::env::set_var("PWD", &cwd),
    }
}

/// Pin glibc's mmap threshold at 1 MiB so every decoded frame, fit copy and texture staging copy is its
/// own mapping that `free` returns to the kernel at once. Left dynamic, glibc raises the threshold to the
/// size of the last freed mapping (up to 32 MiB), after which the ~11 MB fit copies come from the thread
/// arenas and stay resident after free: measured 2026-09-01 (journal 0024) as 50-60 MB of slack on a
/// 16 MP folder (RSS 302 MB against a 256 MB budget, and +20 MB per next-image even at `cache_mb = 32`);
/// pinned, RSS = toolkit floor + cache budget (251 MB / 188 MB) and stops moving. Costs a page-fault pass
/// on each fresh >= 1 MiB buffer (well under a millisecond per fit copy). glibc only; other libcs ignore.
fn pin_malloc_mmap_threshold() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: mallopt only sets an allocator parameter; called first thing in main, before any thread.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 1 << 20);
    }
}

/// T-417 (D-393): how far the soft limit on open files is raised, the hard limit permitting. A
/// video tile holds about 16 files (`blik_core::tiles::FILES_PER_TILE`), so the 1024 a systemd
/// unit or a desktop launcher hands down allows about 60 tiles; 8192 holds 99 five times over,
/// and keeps cheap a library that closes every descriptor up to the limit before a spawn.
const OPEN_FILES_WANT: libc::rlim_t = 8192;

/// T-417 (D-393): the soft RLIMIT_NOFILE raised to `OPEN_FILES_WANT`, at most the hard limit. At
/// 1024 the 59th tile took the whole tiles window down on testpc (`XIO: fatal IO error 24 (Too
/// many open files)`). A refusal stays loud: the line names the limit kept.
fn raise_open_files() {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes only the struct we own; called first thing in main, before any thread
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } != 0 {
        return;
    }
    let want = OPEN_FILES_WANT.min(lim.rlim_max);
    if lim.rlim_cur >= want {
        return;
    }
    let new = libc::rlimit {
        rlim_cur: want,
        rlim_max: lim.rlim_max,
    };
    // SAFETY: setrlimit reads only the struct we own; a soft limit at most the hard one
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &new) } != 0 {
        eprintln!(
            "blik: the open files limit stays at {} ({})",
            lim.rlim_cur,
            std::io::Error::last_os_error()
        );
    }
}

/// (this process's open files, its soft limit on them), for `blik-tile-open`'s room (T-417, D-393).
/// `blik-tile-open` is behind `ipc` as well (video_tiles.rs), so `video` alone has no caller.
#[cfg(all(feature = "video", feature = "ipc"))]
pub(crate) fn open_files() -> Option<(u64, u64)> {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes only the struct we own
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } != 0 {
        return None;
    }
    let n = std::fs::read_dir("/proc/self/fd").ok()?.count() as u64;
    Some((n, lim.rlim_cur))
}

fn main() -> eframe::Result<()> {
    pwd_follows_cwd();
    pin_malloc_mmap_threshold();
    raise_open_files();
    let started = Instant::now();
    let mut init = false;
    let mut selftest = false;
    let mut selftest_cull = false;
    let mut selftest_thumbs = false;
    let mut selftest_collage = false;
    let mut selftest_decode = false;
    let mut single = false;
    let mut recursive_flag = false;
    let mut start_grid = false;
    let mut compare_pairs = false;
    // `--tiles[=LAYOUT]` (T-161, D-226): Some(None) = the config's `[video] tiles_layout`
    let mut tiles: Option<Option<blik_core::collage::Layout>> = None;
    // `--tile-into=SOCK` (T-169, D-227): a helper asking the tiles window on SOCK for a tile
    let mut tile_into: Option<PathBuf> = None;
    // `--clip-screens FILE` (T-216, D-291): ffmpegger's screens of labelled clips, as tiles
    let mut clip_screens_file: Option<PathBuf> = None;
    // `--clip-picks FILE` (T-219): each pick on clip screens appended to FILE, made new
    let mut clip_picks_file: Option<PathBuf> = None;
    // `--tile-view` (T-208, D-260): the helper's tile is a blik view, not a bare mpv
    let mut tile_view = false;
    // `--tile-sound=all|focused` (T-176, D-230): over `[video] tile_sound` for this window
    let mut tile_sound: Option<blik_core::config::TileSound> = None;
    // `--tiles-bar-hidden` (T-403, D-383): the tiles window starts with its bar away
    let mut tiles_bar_hidden = false;
    // `--tile-starter=PID` (T-251): the `--tile-into` helper that started this tiles window
    let mut tile_starter: Option<u32> = None;
    let mut verbose = false;
    let mut no_gpu = false;
    let mut keys: Option<KeyProfile> = None;
    let mut config_path: Option<PathBuf> = None;
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut mpv = MpvFlags::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        // `--keys=NAME`: a key profile over the config's keys (T-080, D-154).
        if let Some(name) = a.strip_prefix("--keys=") {
            keys = Some(key_profile(name));
            continue;
        }
        // `--tiles=LAYOUT`: before mpv's `--name=value` below, which would take it as an mpv option.
        if let Some(name) = a.strip_prefix("--tiles=") {
            tiles = Some(Some(tiles_layout(name)));
            continue;
        }
        if let Some(path) = a.strip_prefix("--tile-into=") {
            tile_into = Some(PathBuf::from(path));
            continue;
        }
        if let Some(path) = a.strip_prefix("--clip-screens=") {
            clip_screens_file = Some(PathBuf::from(path));
            continue;
        }
        if let Some(path) = a.strip_prefix("--clip-picks=") {
            clip_picks_file = Some(PathBuf::from(path));
            continue;
        }
        if let Some(name) = a.strip_prefix("--tile-sound=") {
            tile_sound = Some(parse_tile_sound(name));
            continue;
        }
        if let Some(pid) = a.strip_prefix("--tile-starter=") {
            match pid.parse::<u32>() {
                Ok(p) if p > 0 => tile_starter = Some(p),
                _ => usage_error(&format!("--tile-starter: '{pid}' is not a pid")),
            }
            continue;
        }
        // mpv's `--name=value` spelling (T-063): what a controller that drives mpv passes.
        if let Some((name, value)) = a.split_once('=').filter(|(n, _)| n.starts_with("--")) {
            mpv.set(name, value.to_string());
            continue;
        }
        match a.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--version" | "-V" => {
                println!("blik {} ({})", env!("CARGO_PKG_VERSION"), features_line());
                return Ok(());
            }
            "--selftest" => selftest = true,
            "--selftest-cull" => selftest_cull = true,
            "--selftest-thumbs" => selftest_thumbs = true,
            "--selftest-collage" => selftest_collage = true,
            "--selftest-decode" => selftest_decode = true,
            "--single" => single = true,
            "--recursive" | "-r" => recursive_flag = true,
            "--grid" => start_grid = true,
            "--compare-pairs" => compare_pairs = true,
            "--tiles" => tiles = Some(None),
            "--tiles-bar-hidden" => tiles_bar_hidden = true,
            "--tile-view" => tile_view = true,
            "--clip-screens" => match args.next() {
                Some(p) => clip_screens_file = Some(PathBuf::from(p)),
                None => usage_error("--clip-screens needs the screens' list file"),
            },
            "--clip-picks" => match args.next() {
                Some(p) => clip_picks_file = Some(PathBuf::from(p)),
                None => usage_error("--clip-picks needs the file the picks go to"),
            },
            "--tile-into" => match args.next() {
                Some(p) => tile_into = Some(PathBuf::from(p)),
                None => usage_error("--tile-into needs the tiles window's socket"),
            },
            "--tile-sound" => match args.next() {
                Some(name) => tile_sound = Some(parse_tile_sound(&name)),
                None => usage_error("--tile-sound needs all or focused"),
            },
            "--verbose" | "-v" => verbose = true,
            "--no-gpu" => no_gpu = true,
            "--keys" => match args.next() {
                Some(name) => keys = Some(key_profile(&name)),
                None => usage_error(&format!(
                    "--keys needs a profile name ({})",
                    KeyProfile::NAMES.join(", ")
                )),
            },
            "--config" => match args.next() {
                Some(p) => config_path = Some(PathBuf::from(p)),
                None => usage_error("--config needs a PATH"),
            },
            "--input-ipc-server"
            | "--image-display-duration"
            | "--http-header-fields"
            | "--mpv-config"
            | "--mpv-profile"
            | "--log-file" => match args.next() {
                Some(v) => mpv.set(&a, v),
                None => usage_error(&format!("{a} needs a value")),
            },
            // `init` as the first non-flag argument is the subcommand (flags may precede it); a file
            // literally named init opens as `./init`.
            "init" if paths.is_empty() && !init => init = true,
            // `blik shrink` / `blik convert` (v0.7): headless batch commands; everything after the
            // word is theirs. Like `init`, only as the first non-flag argument.
            sub @ ("shrink" | "convert" | "strip" | "orient" | "optimize" | "recompress")
                if paths.is_empty() && !init =>
            {
                let rest: Vec<String> = args.collect();
                std::process::exit(cli::run(sub, &rest, config_path.as_deref()));
            }
            // `blik rename` / `blik datefolders` / `blik undo` (v0.7, D-074): organize in place.
            sub @ ("rename" | "datefolders" | "fixext" | "rawsplit")
                if paths.is_empty() && !init =>
            {
                let rest: Vec<String> = args.collect();
                std::process::exit(cli::run_organize(sub, &rest, config_path.as_deref()));
            }
            // `blik check` / `blik stats` (v0.7, D-076): read-only folder inspection.
            sub @ ("check" | "stats" | "dupes") if paths.is_empty() && !init => {
                let rest: Vec<String> = args.collect();
                std::process::exit(cli::run_inspect(sub, &rest));
            }
            "pack" if paths.is_empty() && !init => {
                let rest: Vec<String> = args.collect();
                std::process::exit(cli::run_pack(&rest));
            }
            "sheet" if paths.is_empty() && !init => {
                let rest: Vec<String> = args.collect();
                std::process::exit(cli::run_sheet(&rest, config_path.as_deref()));
            }
            "theme" if paths.is_empty() && !init => {
                let rest: Vec<String> = args.collect();
                std::process::exit(cli::run_theme(&rest));
            }
            "undo" if paths.is_empty() && !init => {
                let rest: Vec<String> = args.collect();
                std::process::exit(cli::run_undo(&rest));
            }
            s if !s.starts_with('-') => paths.push(PathBuf::from(s)),
            other => usage_error(&format!("unknown flag '{other}'")),
        }
    }

    // T-386 (D-370, DESIGN 42): the shown picture's bytes read on a thread from here, so a network
    // mount's read overlaps the config, the folder scan and the window; the first decode takes them.
    // Only a plain viewer start on one picture file (a usage error below exits with the thread).
    if paths.len() == 1
        && !(init
            || selftest
            || selftest_cull
            || selftest_thumbs
            || selftest_collage
            || selftest_decode)
        && !(start_grid || compare_pairs || tiles.is_some() || tile_into.is_some())
        && clip_screens_file.is_none()
        && !paths[0].to_str().is_some_and(blik_core::source::is_url)
        && blik_core::scan::is_image(&paths[0])
    {
        blik_core::source::preread(&paths[0]);
    }
    if tile_sound.is_some() && !cfg!(feature = "video") {
        usage_error("--tile-sound: videos not compiled in (cargo feature `video`)");
    }
    if tiles_bar_hidden && !cfg!(feature = "video") {
        usage_error("--tiles-bar-hidden: videos not compiled in (cargo feature `video`)");
    }
    if tiles_bar_hidden && tiles.is_none() && tile_into.is_none() {
        usage_error("--tiles-bar-hidden goes with --tiles or --tile-into=SOCK");
    }
    // D-383: the flag needs the bar's hide mode; checked by the helper too, whose window's errors
    // go nowhere
    if tiles_bar_hidden
        && blik_core::config::load(config_path.as_deref()).video_tiles_bar_hide_secs <= 0.0
    {
        usage_error(
            "--tiles-bar-hidden needs the bar's hide mode: [video] tiles_bar_hide_secs is 0",
        );
    }
    if tile_view && tile_into.is_none() {
        usage_error("--tile-view goes with --tile-into=SOCK");
    }
    if tile_starter.is_some() && (tiles.is_none() || tile_into.is_some()) {
        usage_error("--tile-starter goes with --tiles (a --tile-into helper sets it)");
    }
    // `--tile-into` (T-169, D-227): the helper; no window, no player of its own.
    if let Some(window) = tile_into {
        if window.as_os_str().is_empty() {
            usage_error("--tile-into needs the tiles window's socket");
        }
        if tiles.is_some()
            || clip_screens_file.is_some()
            || clip_picks_file.is_some()
            || start_grid
            || compare_pairs
            || single
            || init
            || selftest
            || selftest_cull
            || selftest_thumbs
            || selftest_collage
            || selftest_decode
        {
            usage_error(
                "--tile-into takes no --tiles, --clip-screens, --clip-picks, --grid, --compare-pairs, --single or selftest",
            );
        }
        #[cfg(all(feature = "ipc", feature = "video"))]
        {
            let all: Vec<String> = std::env::args().skip(1).collect();
            // the tile's own header fields and duration go with its open (D-232)
            let flags = blik_core::ipc::TileFlags {
                headers: mpv.headers.clone(),
                duration: mpv.duration,
                log_file: mpv
                    .log_file
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                view: tile_view,
            };
            std::process::exit(tile_into::run(
                &window,
                mpv.ipc.as_deref(),
                &paths,
                &flags,
                &all,
                verbose,
            ));
        }
        #[cfg(not(all(feature = "ipc", feature = "video")))]
        usage_error("--tile-into: needs the cargo features `ipc` and `video`");
    }
    // `blik init` seeds the user config with the complete defaults (explicit, opt-in - never automatic).
    if init {
        use blik_core::config::InitResult;
        match blik_core::config::init() {
            InitResult::Written(p) => println!("blik: wrote {}", p.display()),
            InitResult::Exists(p) => {
                println!(
                    "blik: config already exists at {} (not overwritten)",
                    p.display()
                )
            }
            InitResult::Failed(e) => {
                eprintln!("blik: init failed: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // `--compare-pairs` (T-159, D-217): every argument one picture, in pairs, nothing scanned.
    if compare_pairs {
        if paths.len() < 2 || !paths.len().is_multiple_of(2) {
            usage_error(&format!(
                "--compare-pairs needs an even count of pictures, got {}",
                paths.len()
            ));
        }
        if start_grid || single || recursive_flag {
            usage_error("--compare-pairs takes no --grid, --single or --recursive");
        }
        if let Some(dir) = paths.iter().find(|p| p.is_dir()) {
            usage_error(&format!(
                "--compare-pairs: {} is a folder - name its pictures",
                dir.display()
            ));
        }
    }
    if tiles.is_some() {
        if !cfg!(feature = "video") {
            usage_error("--tiles: videos not compiled in (cargo feature `video`)");
        }
        if compare_pairs || start_grid {
            usage_error("--tiles takes no --compare-pairs or --grid");
        }
        // with a socket and no file the window waits for `blik --tile-into` (T-169)
        if paths.is_empty() && mpv.ipc.is_none() {
            usage_error(
                "--tiles needs the videos to play (or --input-ipc-server=SOCK to wait for tiles)",
            );
        }
    }
    if clip_screens_file.is_some() {
        if !cfg!(feature = "video") {
            usage_error("--clip-screens: videos not compiled in (cargo feature `video`)");
        }
        if tiles.is_some() || compare_pairs || start_grid || !paths.is_empty() {
            usage_error("--clip-screens takes no other file, --tiles, --compare-pairs or --grid");
        }
    }
    if clip_picks_file.is_some() {
        if !cfg!(feature = "video") {
            usage_error("--clip-picks: videos not compiled in (cargo feature `video`)");
        }
        // the screens come from the command line or a controller's `loadlist FILE clip-screens`
        if clip_screens_file.is_none() && mpv.ipc.is_none() {
            usage_error("--clip-picks needs --clip-screens FILE or --input-ipc-server=SOCK");
        }
    }
    // An IPC socket with nothing named waits for its controller's `loadlist`, like mpv's --idle (T-063);
    // clip screens show their own files over an empty list (T-216), no session resumed.
    let idle = (mpv.ipc.is_some() || clip_screens_file.is_some()) && paths.is_empty();
    // URLs on the command line (T-074): one list in the given order, files among them as named.
    let url_list = paths
        .iter()
        .any(|p| p.to_str().is_some_and(blik_core::source::is_url));
    // Bare `blik` resumes the last session (T-012, D-088); decided once the config is read.
    let resume_bare = paths.is_empty() && !idle;
    if resume_bare && (selftest || selftest_cull || selftest_thumbs || selftest_decode) {
        usage_error("no file or directory given");
    }

    // Pacnew-style notice: if the shipped defaults changed and a user config exists, write config.toml.new.
    // After argument parsing on purpose: `--help` and a usage error must write nothing under $HOME.
    if let Some(new_path) = blik_core::config::maybe_write_template_update() {
        eprintln!(
            "blik: config defaults changed - wrote {}; diff + merge, then delete it",
            new_path.display()
        );
    }

    // Destructive cull smoke on a throwaway sandbox (guarded by a sentinel inside run_selftest_cull).
    if selftest_cull {
        let dir = &paths[0];
        if !dir.is_dir() {
            usage_error("--selftest-cull needs a directory (a .blik-cull-sandbox)");
        }
        std::process::exit(run_selftest_cull(dir));
    }

    // Headless decode check (READ ONLY, no window): every image in a folder through the viewer's decoder.
    if selftest_decode {
        let dir = &paths[0];
        if !dir.is_dir() {
            usage_error("--selftest-decode needs a directory");
        }
        std::process::exit(run_selftest_decode(dir, config_path.as_deref()));
    }

    // Headless collage check (READ ONLY, no window, T-065): two pages decode at cell size inside cache_mb.
    if selftest_collage {
        let dir = &paths[0];
        if !dir.is_dir() {
            usage_error("--selftest-collage needs a directory [count]");
        }
        let count = match paths.get(1) {
            None => 6,
            Some(p) => match p.to_str().and_then(|s| s.parse::<usize>().ok()) {
                Some(n) if (1..=24).contains(&n) => n,
                _ => usage_error("--selftest-collage [count] must be 1 to 24"),
            },
        };
        std::process::exit(run_selftest_collage(dir, count, config_path.as_deref()));
    }

    // Headless thumbnail bench (READ ONLY, no window): scan + decode throughput + flat RSS on a big folder.
    // Optional second arg caps the images traversed (a bounded run still shows the RSS plateau).
    if selftest_thumbs {
        let dir = &paths[0];
        if !dir.is_dir() {
            usage_error("--selftest-thumbs needs a directory [max_images]");
        }
        let max = match paths.get(1) {
            None => None,
            Some(p) => match p.to_str().and_then(|s| s.parse::<usize>().ok()) {
                Some(n) => Some(n),
                None => usage_error("--selftest-thumbs [max] must be a number"),
            },
        };
        std::process::exit(run_selftest_thumbs(dir, max, config_path.as_deref()));
    }

    // The first-run question (T-062, D-125, D-126): an interactive GUI start with no config file. Never
    // with `--config` (a script names its file), never when a controller drives blik over the socket
    // (a media library organizer binds 1-5), never from a selftest or a CLI subcommand (they exit above).
    let ask_chrome = config_path.is_none()
        && mpv.ipc.is_none()
        && blik_core::config::config_file().is_some_and(|f| !f.exists());

    // Config first: keymap, targets, tunables, and the folder sort order (needed before building the list).
    let mut loaded = blik_core::config::load(config_path.as_deref());
    // rule 32 (T-355, D-340): a refused config stops here, in a window of its own as well, its
    // warnings printed first (a start that goes on prints them below)
    if !loaded.errors.is_empty() {
        for w in &loaded.warnings {
            eprintln!("blik: {w}");
        }
    }
    config_stop::stop_in_window(&loaded, verbose);
    if no_gpu {
        loaded.perf_gpu = false;
    }
    // The key profile goes over the config's tables, which the first start writes in full (D-154).
    if let Some(profile) = keys {
        let w = loaded.keymap.apply_profile(profile);
        loaded.warnings.extend(w);
    }
    // Videos (T-116, D-180): lists hold them beside the pictures when this build plays them.
    blik_core::scan::set_list_videos(cfg!(feature = "video") && loaded.plugins_video);
    // Comic books (T-182, D-237): a folder's list holds them, shown by their first page.
    blik_core::scan::set_list_books(cfg!(feature = "comics"));
    // Camera RAWs (T-053, D-286): a RAW without a same-named picture is listed, shown by its preview.
    blik_core::scan::set_list_raws(true);
    // URL pictures (T-064, D-134, D-128): `[plugins] http` and `[http] max_mb`, before any list is read.
    blik_core::source::configure_http(loaded.plugins_http, loaded.http_max_mb as u64);
    // Runtime targets saved from the tree (v0.5) sit OVER the config [targets], slot by slot.
    blik_core::config::overlay_targets_state(&mut loaded.targets, &mut loaded.warnings);
    for w in &loaded.warnings {
        eprintln!("blik: {w}");
    }
    // T-399 (D-380, DESIGN 43): the event log, `[log] events`
    blik_core::events::open(loaded.log_events, blik_core::config::state_dir());

    let session = if loaded.session_resume {
        blik_core::session::load()
    } else {
        Default::default()
    };
    let mut resume_file: Option<PathBuf> = None;
    if resume_bare {
        if !loaded.session_resume {
            usage_error("no file or directory given ([session] resume = false)");
        }
        match &session.last {
            Some(spot) if spot.dir.is_dir() => {
                paths.push(spot.dir.clone());
                recursive_flag |= spot.recursive;
                resume_file = Some(spot.path());
            }
            Some(spot) => usage_error(&format!(
                "no file or directory given (the last folder {} is gone)",
                spot.dir.display()
            )),
            None => usage_error("no file or directory given (no earlier session to resume)"),
        }
    }

    let recursive = recursive_flag || loaded.view_recursive;
    let headers: std::sync::Arc<[(String, String)]> = std::mem::take(&mut mpv.headers).into();
    // A comic archive (T-086, DESIGN 26): one argument named .cbz / .cbr / .cbt / .cb7, its pages
    // in natural order, read from the book (the format from its content).
    let book = paths
        .iter()
        .any(|p| blik_core::archive::is_book_name(p) && p.is_file());
    if book && paths.len() > 1 {
        usage_error("a comic archive opens alone (one book, no other files)");
    }
    let mut start_book = None;
    // the list is a folder's own (a folder, or a file's folder): it follows the folder (T-326)
    let mut start_folder_list = false;
    let (sources, start, cur_dir, started_on_dir) = if book {
        if !cfg!(feature = "comics") {
            usage_error(blik_core::archive::NOTE_NO_COMICS);
        }
        let path = std::path::absolute(&paths[0]).unwrap_or_else(|_| paths[0].clone());
        let (sources, order) = book_sources(&path).unwrap_or_else(|e| {
            eprintln!("blik: {e}");
            std::process::exit(1);
        });
        if verbose {
            println!("blik: book {} pages {}:", path.display(), sources.len());
            for (i, p) in sources.iter().enumerate() {
                if let Source::Archive { name, .. } = p {
                    println!("  {i}: {name}");
                }
            }
        }
        start_book = Some((path.clone(), order));
        let dir = path
            .parent()
            .map(absolute_dir)
            .unwrap_or_else(|| absolute_dir(Path::new(".")));
        (sources, 0, dir, false)
    } else if idle || url_list {
        if url_list && !cfg!(feature = "http") {
            usage_error(blik_core::source::NOTE_NO_HTTP);
        }
        let mut sources = Vec::new();
        for p in &paths {
            match p.to_str() {
                Some(u) if blik_core::source::is_url(u) => {
                    sources.push(Source::from_arg(u, &headers))
                }
                _ if p.is_dir() => usage_error(&format!(
                    "{}: a folder cannot be listed with URLs - name its files",
                    p.display()
                )),
                _ => sources.push(Source::File(p.clone())),
            }
        }
        if verbose {
            println!(
                "blik: {} items (a URL list or an idle IPC start)",
                sources.len()
            );
        }
        (sources, 0, absolute_dir(Path::new(".")), false)
    } else {
        let (mut files, start) =
            resolve_sources(&paths, single, recursive).unwrap_or_else(|e| usage_error(&e));
        start_folder_list =
            paths.len() == 1 && !single && blik_core::scan::image_set(&paths[0]).is_none();
        // A pair is two arguments: one that blik does not list (not a picture, missing) would shift
        // every pair after it, so it refuses instead.
        if compare_pairs && files != paths {
            usage_error(&format!(
                "--compare-pairs: {} of {} arguments are pictures blik lists",
                files.len(),
                paths.len()
            ));
        }
        // A DIRECTORY with no images is a legal start (v0.5: the tree is how the user leaves it); anything
        // else that resolved to nothing is an error as before.
        let started_on_dir = paths.len() == 1 && !single && paths[0].is_dir();
        if files.is_empty() && !started_on_dir {
            eprintln!("blik: no images in {}", paths[0].display());
            std::process::exit(1);
        }
        let cur_dir = if started_on_dir {
            absolute_dir(&paths[0])
        } else {
            files
                .first()
                .and_then(|f| f.parent())
                .map(absolute_dir)
                .unwrap_or_else(|| absolute_dir(Path::new(".")))
        };
        // Sort a SCANNED folder (a single dir, or a single file's folder) by the configured order. An explicit
        // multi-file playlist keeps its given order; --single is a one-item list. Keep `start` on the opened file.
        let start = if paths.len() == 1 && !single {
            let anchor = files.get(start).cloned();
            blik_core::sort_paths(&mut files, loaded.sort, loaded.sort_reverse);
            anchor
                .and_then(|a| files.iter().position(|f| *f == a))
                .unwrap_or(0)
        } else {
            start
        };
        // A folder opened by itself returns to its remembered file (T-012): the bare resume's last
        // file, else this folder's entry. A file named on the command line always wins (not a dir).
        let start = if started_on_dir && loaded.session_resume {
            let want =
                resume_file.or_else(|| session.cursor_for(&cur_dir).map(|rel| paths[0].join(rel)));
            want.and_then(|w| files.iter().position(|f| *f == w))
                .unwrap_or(start)
        } else {
            start
        };
        if verbose {
            println!("blik: {} images (start {}):", files.len(), start);
            for (i, f) in files.iter().enumerate() {
                let mark = if i == start { '>' } else { ' ' };
                println!("{mark} {i}: {}", f.display());
            }
        }
        let sources: Vec<Source> = files.into_iter().map(Source::File).collect();
        (sources, start, cur_dir, started_on_dir)
    };

    if selftest {
        if sources.is_empty() {
            eprintln!("blik: --selftest needs a folder with images");
            std::process::exit(1);
        }
        println!("=== browse (dwell 150ms: prefetch runs ahead -> should be near-zero) ===");
        let cache_bytes = loaded.cache_mb * 1024 * 1024;
        run_selftest(Playlist::new(sources.clone(), start), 20, 150, cache_bytes);
        println!("=== scrub (no dwell: worst case ~ one decode each) ===");
        run_selftest(Playlist::new(sources.clone(), start), 20, 0, cache_bytes);
        println!("=== race (rapid focus jumps: in-flight handoff, newest wins) ===");
        run_race(Playlist::new(sources, start), cache_bytes);
        return Ok(());
    }

    // `[plugins] ipc = false` (T-066, D-128) refuses the flag loudly, as a build without it does.
    if mpv.ipc.is_some() && !loaded.plugins_ipc {
        eprintln!(
            "blik: --input-ipc-server: the socket is off in the config ([plugins] ipc = false)"
        );
        std::process::exit(2);
    }
    // D-244: a controller's socket (the flag, never `[ipc] server = "auto"`) keeps the last video's
    // last frame
    let controlled = mpv.ipc.is_some();
    // The IPC socket (T-063) before the window: a controller polls for the file right after it
    // starts blik. After every usage error above, so a bad command line leaves no socket behind.
    #[cfg(feature = "ipc")]
    let ipc_listener = mpv.ipc.as_ref().map(|path| match ipc::bind(path) {
        Ok(l) => (l, path.clone()),
        Err(e) => {
            eprintln!("blik: {e}");
            std::process::exit(1);
        }
    });
    // `[ipc] server = "auto"` (T-066): a socket on every start, no flag needed; a failure warns and
    // blik starts without one (a convenience, not a controller waiting on it).
    #[cfg(feature = "ipc")]
    let ipc_listener = ipc_listener.or_else(|| {
        if !loaded.ipc_server_auto || !loaded.plugins_ipc {
            return None;
        }
        match auto_socket_path().and_then(|p| ipc::bind(&p).map(|l| (l, p))) {
            Ok((l, p)) => {
                if verbose {
                    println!("blik: ipc socket {}", p.display());
                }
                Some((l, p))
            }
            Err(e) => {
                eprintln!("blik: {e}");
                None
            }
        }
    });

    // Config was already loaded above (needed for the sort); App::new pulls its settings from it.
    let gpu = loaded.perf_gpu;
    // D-179, T-117 (journal 0170): glow is the default only in builds that play videos.
    let renderer = loaded.perf_renderer.unwrap_or(if cfg!(feature = "video") {
        blik_core::config::Renderer::Glow
    } else {
        blik_core::config::Renderer::Vulkan
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_app_id("blik")
            .with_title("blik"),
        renderer: if gpu && renderer == blik_core::config::Renderer::Glow {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        wgpu_options: if gpu {
            gpu_renderer(renderer)
        } else {
            cpu_renderer()
        },
        // D-318 (T-245): no dither noise by screen position; an in-between value of a scaled picture or
        // a video tile rounds to nearest, the same at every place on screen
        dithering: false,
        ..Default::default()
    };
    let playlist = Playlist::new(sources, start);
    // `--tiles` (T-161, D-226): the videos among the files, refused before a window opens
    #[cfg(feature = "video")]
    let tile_files: Vec<String> = playlist
        .items()
        .iter()
        .filter_map(|it| video_path(&it.source))
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    #[cfg(feature = "video")]
    if tiles.is_some() {
        let why = if !loaded.plugins_video {
            Some("videos are off ([plugins] video = false)")
        } else if !(gpu && renderer == blik_core::config::Renderer::Glow) {
            Some(video_tiles::NEED_GLOW)
        } else if tile_files.is_empty() && !idle {
            Some("none of the files is a video")
        } else {
            None
        };
        if let Some(why) = why {
            eprintln!("blik: --tiles: {why}");
            std::process::exit(2);
        }
    }
    // `--clip-screens FILE` (T-216): the list checked whole before a window opens, a fault with its line
    #[cfg(feature = "video")]
    let clip_screens = clip_screens_file.as_ref().map(|f| {
        let refuse = |why: &str| -> ! {
            eprintln!("blik: --clip-screens {}: {why}", f.display());
            std::process::exit(2)
        };
        if !loaded.plugins_video {
            refuse("videos are off ([plugins] video = false)");
        }
        if !(gpu && renderer == blik_core::config::Renderer::Glow) {
            refuse(video_tiles::NEED_GLOW);
        }
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| refuse(&e.to_string()));
        let most = loaded.video_tiles.clamp(
            blik_core::clip_screens::LEAST,
            blik_core::clip_screens::MOST,
        );
        blik_core::clip_screens::parse(&text, f.parent(), most, |p| Path::new(p).is_file())
            .unwrap_or_else(|e| refuse(&e))
    });
    // `--clip-picks FILE` (T-219): made new before a window opens; an existing file is refused (D-019)
    #[cfg(feature = "video")]
    let clip_picks_out = clip_picks_file.map(|f| {
        match std::fs::OpenOptions::new()
            .append(true)
            .create_new(true)
            .open(&f)
        {
            Ok(file) => (f, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                eprintln!(
                    "blik: --clip-picks {}: already there; blik never overwrites a file (D-019)",
                    f.display()
                );
                std::process::exit(2)
            }
            Err(e) => {
                eprintln!("blik: --clip-picks {}: {e}", f.display());
                std::process::exit(2)
            }
        }
    });
    // O-13 stamps: blik's own start ends here; the toolkit's start runs until App::new prints t_app_new
    // (the vendored eframe's inner stamps left with it, T-017, D-212).
    if verbose {
        println!("blik: t_run_native={}", started.elapsed().as_millis());
    }
    let run = eframe::run_native(
        "blik",
        options,
        Box::new(move |cc| {
            let mut app = App::new(cc, playlist, loaded, cur_dir, verbose, start_grid, started);
            // T-204: a signal quits as q does; the window's next frame takes it
            let wake = cc.egui_ctx.clone();
            if let Err(e) = signals::install(move || wake.request_repaint()) {
                eprintln!(
                    "blik: SIGTERM / SIGINT / SIGHUP not caught ({e}): they end blik at once"
                );
            }
            app.cur_recursive = started_on_dir && recursive;
            if start_folder_list {
                if let Some(why) = app.start_watch() {
                    let line = format!("{}: {why}", app.cur_dir.display());
                    app.status = Some(match app.status.take() {
                        Some(s) => format!("{s} ({why})"),
                        None => line,
                    });
                }
            }
            // alt+Up from a book on the command line loads its folder (T-182, D-237), and the
            // line says so (T-189, D-239).
            if let Some((book, order)) = start_book {
                let n = app.playlist.items().len();
                app.book_opened(&book, n, order);
                app.book_return = Some(BookReturn {
                    dir: app.cur_dir.clone(),
                    recursive: false,
                    book,
                });
            }
            app.first_run = ask_chrome;
            if ask_chrome && verbose {
                println!("blik: first-run: asking the chrome mode");
            }
            if idle || url_list {
                // A controller's list or URLs: no folder to remember or show in the tree.
                app.session_resume = false;
                app.tree.open = false;
            }
            if let Some(secs) = mpv.duration {
                app.set_display_duration(secs);
            }
            if compare_pairs {
                // the count was checked above; a refusal here still shows its line
                if let Err(e) = app.compare_pairs_start() {
                    app.alert(e);
                }
            }
            #[cfg(feature = "video")]
            {
                app.mpv_cfg = video::MpvConfig {
                    dir: mpv.mpv_config.clone(),
                    profile: mpv.mpv_profile.clone(),
                    log_file: mpv.log_file.clone(),
                };
                if let Some(sound) = tile_sound {
                    app.tiles_cfg.sound = sound;
                }
                app.tile_starter = tile_starter;
                app.tiles_cfg.bar_start_hidden = tiles_bar_hidden;
                app.tiles_flags = video_tiles::OwnFlags {
                    headers: std::sync::Arc::clone(&headers),
                    duration: mpv.duration,
                    // the window's own tiles log at PATH-tileN (D-255)
                    log_file: None,
                };
                app.clip_picks_out = clip_picks_out;
                // the cores start in the first frame (T-161)
                if let Some(layout) = tiles {
                    if let Some(l) = layout {
                        app.tiles_cfg.layout = l;
                    }
                    app.tiles_open(tile_files, false);
                }
                if let Some(screens) = clip_screens {
                    if let Err(e) = app.clip_screens_open(screens, false) {
                        app.alert(e);
                    }
                }
            }
            app.controlled = controlled;
            #[cfg(feature = "ipc")]
            if let Some((listener, path)) = ipc_listener {
                let ctx = cc.egui_ctx.clone();
                let server = ipc::Server::start(listener, path, move || ctx.request_repaint());
                app.ipc = Some(ipc::IpcState::new(server, headers));
            }
            // without the socket nothing serves the HTTP header fields (T-178)
            #[cfg(not(feature = "ipc"))]
            drop(headers);
            Ok(Box::new(app))
        }),
    );
    // D-328 (T-323): the video cores' closes still running; one stuck in libmpv is named and left behind
    #[cfg(feature = "video")]
    video::wait_closes();
    if let (false, Err(e)) = (gpu, &run) {
        eprintln!("blik: --no-gpu / [perf] gpu = false: {e}");
        std::process::exit(1);
    }
    run
}

/// The message when no CPU renderer is installed.
const NO_CPU_RENDERER: &str =
    "no CPU renderer found - install Mesa's lavapipe (pacman -S vulkan-swrast)";

/// Which adapter `--no-gpu` takes: the first CPU device (Mesa lavapipe), never a GPU.
fn pick_cpu(types: &[eframe::wgpu::DeviceType]) -> Result<usize, String> {
    types
        .iter()
        .position(|t| *t == eframe::wgpu::DeviceType::Cpu)
        .ok_or_else(|| NO_CPU_RENDERER.to_string())
}

/// The GPU renderer for `[perf] renderer` (T-048, D-110). `vulkan` keeps egui-wgpu's adapter choice
/// (Vulkan, GL where there is none) but asks wgpu for small memory blocks: its Vulkan backend otherwise
/// reserves VRAM in 128-256 MB blocks (`MemoryHints::Performance`, 285 MB on the RX 9070), and
/// `MemoryUsage` uses 8-64 MB (121 MB). `vulkan-performance` is egui-wgpu's default untouched; `gl`
/// takes OpenGL only (the fastest start).
fn gpu_renderer(renderer: blik_core::config::Renderer) -> eframe::egui_wgpu::WgpuConfiguration {
    use blik_core::config::Renderer;
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    match renderer {
        // glow does not use wgpu at all; the default is never read
        Renderer::VulkanPerformance | Renderer::Glow => return WgpuConfiguration::default(),
        Renderer::Gl => setup.instance_descriptor.backends = wgpu::Backends::GL,
        Renderer::Vulkan => {
            let base = setup.device_descriptor.clone();
            setup.device_descriptor = std::sync::Arc::new(move |adapter| wgpu::DeviceDescriptor {
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..base(adapter)
            });
        }
    }
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

/// `--no-gpu` (T-019, D-106, spike S10): wgpu on Vulkan only, with the adapter chosen by device type.
/// Left to its defaults, egui-wgpu also enables GL and asks for a high-performance adapter, so it
/// quietly takes GL on the graphics card when the only Vulkan device is the CPU (S10 run 1: 179 MB
/// of VRAM).
fn cpu_renderer() -> eframe::egui_wgpu::WgpuConfiguration {
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = wgpu::Backends::VULKAN;
    setup.native_adapter_selector = Some(std::sync::Arc::new(
        |adapters: &[wgpu::Adapter], _surface: Option<&wgpu::Surface<'_>>| {
            let types: Vec<_> = adapters.iter().map(|a| a.get_info().device_type).collect();
            pick_cpu(&types).map(|i| adapters[i].clone())
        },
    ));
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

/// T-418 (the media library organizer's timing ask): an item of the window's list asked for, until
/// its first frame is drawn; `--verbose` then prints its `shown` line.
#[derive(Clone, Copy, Debug)]
struct ShownAsk {
    id: ItemId,
    index: usize,
    /// Unix ms of the start of the frame the cursor moved in (a socket command or a key).
    asked_ms: u128,
    video: bool,
    /// A video: the viewer core's `loads()` read right before its load.
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    loads: Option<u64>,
    done: bool,
}

/// T-418: the `--verbose` line of an item's first drawn frame: its index in the list, its kind
/// (`picture`, `animated`, `video`), when it was asked for and when its frame was drawn, both unix
/// ms; that frame is presented one refresh later, as with `first-paint`.
fn shown_line(index: usize, kind: &str, asked_ms: u128, shown_ms: u128) -> String {
    format!(
        "blik: shown {}",
        shown_fields(index, kind, asked_ms, shown_ms)
    )
}

/// The `shown` line's fields, the window's line and a tile's (T-486, `blik: tile N shown ...`).
fn shown_fields(index: usize, kind: &str, asked_ms: u128, shown_ms: u128) -> String {
    format!(
        "index={index} kind={kind} asked_unix_ms={asked_ms} shown_unix_ms={shown_ms} ms={}",
        shown_ms.saturating_sub(asked_ms)
    )
}

/// T-486 (D-405): a view tile's `shown` line, queued by its view for the window to send to the
/// tile's helper (a view has no stdout of its own to print it on).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown {
    index: usize,
    kind: &'static str,
    asked_ms: u128,
    shown_ms: u128,
}

/// Milliseconds since the Unix epoch, for the `--verbose` lines a bench lines up across processes.
fn unix_ms_now() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// `BLIK_BENCH_PRESENT_DELAY_MS` (D-176): whole milliseconds, 1-5000; anything else is no delay.
#[cfg(any(feature = "bench-knobs", test))]
fn bench_present_delay(v: Option<&str>) -> Option<std::time::Duration> {
    let ms: u64 = v?.trim().parse().ok()?;
    (1..=5000)
        .contains(&ms)
        .then(|| std::time::Duration::from_millis(ms))
}

#[cfg(test)]
mod tests {

    /// T-501: a flag `--help` lists and a command it names are in MANUAL.md.
    #[test]
    fn the_manual_names_every_flag_and_command_of_the_help() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../MANUAL.md");
        let manual = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut names: Vec<String> = Vec::new();
        for line in super::USAGE.lines().map(str::trim_start) {
            if line.starts_with("--") {
                let flags = line.split_whitespace().filter(|w| w.starts_with("--"));
                let name = |w: &str| {
                    w.split(['=', '[', ',', ':'])
                        .next()
                        .unwrap_or_default()
                        .to_string()
                };
                names.extend(flags.map(name));
            } else if let Some(rest) = line.strip_prefix("blik ") {
                // the command, before the gap its words stand behind
                let rest = rest.split("  ").next().unwrap_or(rest);
                let subs = rest.split_whitespace().take_while(|w| !w.starts_with('-'));
                let lower = |w: &&str| w.chars().all(|c| c.is_ascii_lowercase());
                names.extend(subs.take(3).filter(lower).map(|w| format!("blik {w}")));
            }
        }
        assert!(names.len() > 40, "{names:?}");
        let missing: Vec<&String> = names
            .iter()
            .filter(|n| !manual.contains(&format!("`{n}")))
            .collect();
        assert!(missing.is_empty(), "MANUAL.md names no {missing:?}");
    }

    /// T-418: the `shown` line names the index, the kind and both unix ms, and its `ms` never wraps.
    #[test]
    fn shown_line_names_index_kind_and_both_clocks() {
        assert_eq!(
            super::shown_line(3, "video", 1_000, 1_042),
            "blik: shown index=3 kind=video asked_unix_ms=1000 shown_unix_ms=1042 ms=42"
        );
        // a frame stamped before its ask (the wall clock stepped back) reads 0
        assert!(super::shown_line(0, "picture", 50, 40).ends_with(" ms=0"));
    }

    /// T-392 (D-379): blik's text font draws a media library organizer's rating stars, U+2605 / U+2606, and the marks
    /// egui's emoji fonts carry (U+2714); egui 0.37 left them out of `default_fonts`.
    #[test]
    fn text_font_has_the_stars() {
        let ctx = egui::Context::default();
        // one pass loads the fonts; its texture upload has no renderer here (epaint asserts it is
        // handled before the drop)
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let font = style::prop(style::LARGE);
        for c in ['\u{2605}', '\u{2606}', '\u{2714}'] {
            assert!(
                ctx.fonts_mut(|f| f.has_glyph(&font, c)),
                "U+{:04X} has no glyph in blik's text font",
                u32::from(c)
            );
        }
    }
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn curly_brackets_reach_mpv_as_its_speed_keys() {
        // egui sends shift+[ / shift+] as their typed text (T-217); dropped before, they never reached mpv
        for (e, c, name) in [
            (egui::Key::OpenCurlyBracket, '{', "{"),
            (egui::Key::CloseCurlyBracket, '}', "}"),
        ] {
            assert_eq!(to_core_key(e), Some(Key::Char(c)));
            let chord = KeyChord::plain(Key::Char(c));
            assert_eq!(chord.mpv_name().as_deref(), Some(name));
            assert!(blik_core::clip_screens::op_for_key(name).is_some());
        }
    }

    #[test]
    fn no_gpu_takes_the_cpu_adapter_and_never_a_gpu() {
        use eframe::wgpu::DeviceType as T;
        assert_eq!(pick_cpu(&[T::DiscreteGpu, T::IntegratedGpu, T::Cpu]), Ok(2));
        assert_eq!(pick_cpu(&[T::Cpu, T::DiscreteGpu]), Ok(0));
        let e = pick_cpu(&[T::DiscreteGpu, T::IntegratedGpu, T::VirtualGpu]).unwrap_err();
        assert!(e.contains("vulkan-swrast"), "{e}");
        assert!(pick_cpu(&[]).is_err());
        let cfg = cpu_renderer();
        let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = cfg.wgpu_setup else {
            panic!("a new setup")
        };
        assert_eq!(
            setup.instance_descriptor.backends,
            eframe::wgpu::Backends::VULKAN,
            "no GL: it would pick the graphics card"
        );
        assert!(setup.native_adapter_selector.is_some());
    }

    #[test]
    fn each_renderer_setting_builds_its_setup() {
        use blik_core::config::Renderer;
        use eframe::egui_wgpu::WgpuSetup;
        for r in [Renderer::Vulkan, Renderer::VulkanPerformance, Renderer::Gl] {
            let WgpuSetup::CreateNew(setup) = gpu_renderer(r).wgpu_setup else {
                panic!("{r:?}: a new setup")
            };
            assert!(
                setup.native_adapter_selector.is_none(),
                "{r:?}: egui picks the GPU"
            );
            if r == Renderer::Gl {
                assert_eq!(
                    setup.instance_descriptor.backends,
                    eframe::wgpu::Backends::GL
                );
            } else {
                assert!(setup
                    .instance_descriptor
                    .backends
                    .contains(eframe::wgpu::Backends::VULKAN));
            }
        }
    }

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

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A unique scratch dir under the system temp dir. Removed by the test.
    fn scratch() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("blik-main-{}-{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(p: &Path) {
        std::fs::write(p, b"x").unwrap();
    }

    #[test]
    fn resolve_one_file_opens_its_folder_positioned_at_it() {
        let d = scratch();
        touch(&d.join("a.png"));
        touch(&d.join("b.png"));
        let (files, start) = resolve_sources(&[d.join("b.png")], false, false).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[start], d.join("b.png"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_named_file_with_unknown_extension_is_still_the_one_opened() {
        let d = scratch();
        touch(&d.join("a.png"));
        touch(&d.join("shot.jpeg.bak"));
        let (files, start) = resolve_sources(&[d.join("shot.jpeg.bak")], false, false).unwrap();
        assert_eq!(
            files[start],
            d.join("shot.jpeg.bak"),
            "not the folder's first image"
        );
        assert!(
            files.contains(&d.join("a.png")),
            "the siblings still riffle"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_lone_file_with_no_image_siblings_opens_alone() {
        let d = scratch();
        touch(&d.join("only.bak"));
        let (files, start) = resolve_sources(&[d.join("only.bak")], false, false).unwrap();
        assert_eq!(files, vec![d.join("only.bak")]);
        assert_eq!(start, 0);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_single_rejects_a_directory_and_a_missing_path() {
        let d = scratch();
        touch(&d.join("a.png"));
        assert!(resolve_sources(std::slice::from_ref(&d), true, false)
            .unwrap_err()
            .contains("--single needs a file"));
        assert!(resolve_sources(&[d.join("nope.png")], true, false)
            .unwrap_err()
            .contains("not found"));
        assert_eq!(
            resolve_sources(&[d.join("a.png")], true, false).unwrap(),
            (vec![d.join("a.png")], 0)
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_dir_and_playlist() {
        let d = scratch();
        touch(&d.join("a.png"));
        touch(&d.join("b.png"));
        touch(&d.join("notes.txt"));
        let (files, start) = resolve_sources(std::slice::from_ref(&d), false, false).unwrap();
        assert_eq!(files, vec![d.join("a.png"), d.join("b.png")]);
        assert_eq!(start, 0);
        // several paths = an explicit playlist in the given order
        let (files, _) =
            resolve_sources(&[d.join("b.png"), d.join("a.png")], false, false).unwrap();
        assert_eq!(files, vec![d.join("b.png"), d.join("a.png")]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_expands_directory_arguments_in_place_and_recurses_on_request() {
        let d = scratch();
        std::fs::create_dir_all(d.join("sub/deep")).unwrap();
        touch(&d.join("top.png"));
        touch(&d.join("sub/s1.png"));
        touch(&d.join("sub/deep/d1.png"));
        // `blik *` in `d`: a file, then a directory - the directory expands in place (flat)
        let (files, start) =
            resolve_sources(&[d.join("top.png"), d.join("sub")], false, false).unwrap();
        assert_eq!(files, vec![d.join("top.png"), d.join("sub/s1.png")]);
        assert_eq!(start, 0);
        // with -r the directory expands recursively; a lone directory too
        let (files, _) = resolve_sources(&[d.join("top.png"), d.join("sub")], false, true).unwrap();
        assert_eq!(
            files,
            vec![
                d.join("top.png"),
                d.join("sub/s1.png"),
                d.join("sub/deep/d1.png")
            ]
        );
        let (files, _) = resolve_sources(std::slice::from_ref(&d), false, true).unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!(files[0], d.join("top.png"), "the folder's own image first");
        // a FILE argument keeps its folder immediate even with -r
        let (files, _) = resolve_sources(&[d.join("top.png")], false, true).unwrap();
        assert_eq!(files, vec![d.join("top.png")]);
        std::fs::remove_dir_all(&d).unwrap();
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

    #[test]
    fn an_opened_book_names_its_pages_and_the_key_back() {
        let keys = key_texts(&Keymap::defaults(), Mode::Viewer);
        let back = keys.get("leave_book").map(String::as_str);
        assert_eq!(back, Some("alt+up"));
        assert_eq!(
            opened_book_line("a2.cbz", 3, false, back),
            "a2.cbz: 3 pages - alt+up goes back"
        );
        assert_eq!(
            opened_book_line("one.cbz", 1, false, back),
            "one.cbz: 1 page - alt+up goes back"
        );
        // nothing bound to leave_book: no key named
        assert_eq!(
            opened_book_line("a2.cbz", 3, false, None),
            "a2.cbz: 3 pages"
        );
        // a manga book (T-181, D-242)
        assert_eq!(
            opened_book_line("m.cbz", 24, true, back),
            "m.cbz: 24 pages, right to left - alt+up goes back"
        );
    }

    #[test]
    fn menu_rows_show_a_named_live_key_and_a_rebind() {
        let mut km = Keymap::defaults();
        let keys = key_texts(&km, Mode::Viewer);
        assert_eq!(keys.get("menu_bar").map(String::as_str), Some("f10"));
        assert_eq!(
            keys.get("toggle_fullscreen").map(String::as_str),
            Some("f11")
        );
        assert_eq!(keys.get("next").map(String::as_str), Some("right"));
        assert_eq!(keys.get("trash").map(String::as_str), Some("delete"));
        assert_eq!(keys.get("copy_image").map(String::as_str), Some("ctrl+c"));
        assert!(!keys.contains_key("chrome_full"));
        // a binding from the config shows beside its row
        let warnings = km.apply_table(
            Mode::Viewer,
            &[("f9".to_string(), "chrome_full".to_string())],
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            key_texts(&km, Mode::Viewer)
                .get("chrome_full")
                .map(String::as_str),
            Some("f9")
        );
    }

    #[test]
    fn repaint_causes_are_counted_per_second_and_quiet_when_none_came() {
        let t0 = Instant::now();
        let mut t = RepaintTally::new(t0);
        t.add("main.rs:10".into());
        t.add("main.rs:10".into());
        t.add("ipc.rs:5".into());
        assert_eq!(
            t.flush(t0 + Duration::from_millis(500), (1, 1)),
            None,
            "not a second yet"
        );
        // 4 frames since the start, one of them drawn twice (egui's second pass)
        assert_eq!(
            t.flush(t0 + Duration::from_secs(1), (4, 5)).as_deref(),
            Some("main.rs:10=2 ipc.rs:5=1 (frames 4, passes 5)")
        );
        assert_eq!(
            t.flush(t0 + Duration::from_secs(3), (5, 6)),
            None,
            "an idle second prints nothing"
        );
        // the counts run from the last line, also over a second that printed nothing
        t.add("video.rs:476".into());
        assert_eq!(
            t.flush(t0 + Duration::from_secs(4), (8, 9)).as_deref(),
            Some("video.rs:476=1 (frames 3, passes 3)")
        );
    }

    #[test]
    #[cfg(feature = "video")]
    fn video_info_lines_follow_the_fields_and_mpvs_strings() {
        use blik_core::VideoInfoField as F;
        let props = |hdr: bool| {
            move |name: &str| {
                let v = match name {
                    "file-format" => "mkv",
                    "video-format" => "av1",
                    "video-params/w" => "3840",
                    "video-params/h" => "2160",
                    "container-fps" => "23.976",
                    "video-bitrate" => "8120 kbps",
                    "audio-codec-name" => "opus",
                    "audio-params/hr-channels" => "stereo",
                    "hwdec-current" => "vaapi",
                    "video-params/gamma" => {
                        if hdr {
                            "pq"
                        } else {
                            "bt.1886"
                        }
                    }
                    "video-params/primaries" => {
                        if hdr {
                            "bt.2020"
                        } else {
                            "bt.709"
                        }
                    }
                    _ => return None,
                };
                Some(v.to_string())
            }
        };
        let own = |f: F| match f {
            F::Name => Some("clip.mkv".to_string()),
            F::Index => Some("2 / 5".to_string()),
            _ => None,
        };
        let all = blik_core::default_video_info_fields();
        let lines = video_info_text(
            &all,
            &props(true),
            &own,
            (Some(65.4), Some(3725.0)),
            Some("mkv"),
        );
        assert_eq!(
            lines,
            [
                "clip.mkv",
                "2 / 5",
                "3840 x 2160 px",
                "MKV, AV1",
                "01:05 / 1:02:05",
                "23.976 fps",
                "video 8120 kbps",
                "audio opus stereo",
                "hwdec vaapi",
                "HDR pq bt.2020",
            ]
        );
        // the order is the fields'; an unavailable value shows no line (no audio, no size here)
        let some = [F::Colour, F::Audio, F::Size, F::Name];
        let none = |_: &str| None;
        assert_eq!(
            video_info_text(&some, &props(false), &own, (None, None), None),
            ["SDR bt.709 bt.1886", "audio opus stereo", "clip.mkv"]
        );
        assert_eq!(
            video_info_text(&some, &none, &own, (None, None), None),
            ["clip.mkv"]
        );
    }

    #[test]
    fn container_name_takes_the_entry_of_the_extension() {
        let mp4 = "mov,mp4,m4a,3gp,3g2,mj2";
        assert_eq!(container_name(mp4, Some("mp4")), "mp4");
        assert_eq!(container_name(mp4, Some("m4a")), "m4a");
        assert_eq!(container_name(mp4, Some("MOV")), "mov");
        // no extension, or one the list lacks: the first entry
        assert_eq!(container_name(mp4, None), "mov");
        assert_eq!(container_name(mp4, Some("mkv")), "mov");
        // a single name stays (an MKV's is "mkv"; matroska's list names it so)
        assert_eq!(container_name("mkv", Some("webm")), "mkv");
        assert_eq!(container_name("", Some("mp4")), "");
    }

    #[test]
    fn mtime_formats_as_utc_civil_time() {
        let t = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(fmt_mtime_utc(t), "2023-11-14 22:13:20 UTC");
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }

    #[test]
    fn bench_present_delay_parses_whole_milliseconds_only() {
        use std::time::Duration;
        assert_eq!(
            super::bench_present_delay(Some("200")),
            Some(Duration::from_millis(200))
        );
        assert_eq!(
            super::bench_present_delay(Some(" 50 ")),
            Some(Duration::from_millis(50))
        );
        for bad in ["0", "-5", "1.5", "x", "", "5001"] {
            assert_eq!(super::bench_present_delay(Some(bad)), None, "{bad}");
        }
        assert_eq!(super::bench_present_delay(None), None);
    }
}
