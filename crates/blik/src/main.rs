//! blik, an image viewer and light organizer: [`App`], the state of its window, and `main`, the order of a start.
//!
//! What is done with the state is in `app`, one file a topic (DESIGN section 4 has the map, `just code-map` prints
//! it). The command line is read in `app/flags.rs`, its help is `usage.rs`; the keys are the table of
//! blik-core's `input/keymap.rs`.
#![cfg_attr(windows, windows_subsystem = "windows")]

// `println!` and its like, which make plain what they print
#[macro_use]
extern crate blik_core;

mod app;
mod bursts;
mod cats;
mod chrome;
mod cli;
mod collage;
#[cfg(feature = "video")]
mod collage_video;
mod compare;
mod config_stop;
mod context_menu;
mod crop;
mod details;
mod dialog;
mod dialog_preview;
mod file_facts;
mod filter_bar;
mod fit;
mod folder_watch;
mod glyph;
mod grid;
mod grid_line;
mod grid_names;
mod grid_shape;
mod held_keys;
mod info_panel;
mod info_view;
#[cfg(feature = "ipc")]
mod ipc;
mod list_box;
mod list_end;
mod list_filter;
mod loupe;
#[cfg(target_os = "macos")]
mod mac;
mod notice;
#[cfg(not(windows))]
mod own_colours;
mod palette_ui;
mod picture_strip;
mod rename;
mod settings;
#[cfg_attr(windows, path = "signals_none.rs")]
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
mod tree_rows;
mod usage;
#[cfg(feature = "video")]
mod video;
#[cfg(feature = "video")]
mod video_tiles;
mod views;
mod waits;
#[cfg_attr(windows, path = "wide_colour_none.rs")]
#[cfg_attr(target_os = "macos", path = "wide_colour_mac.rs")]
mod wide_colour;
mod words;

#[cfg(all(feature = "video", feature = "ipc"))]
pub(crate) use app::args::open_files;
use app::args::{name_x_authority, pin_malloc_mmap_threshold, pwd_follows_cwd, raise_open_files};
use app::books::BookReturn;
use app::culling::CullRun;
pub(crate) use app::edits::{Asked, EditDone};
use app::edits::{BulkPrompt, BulkRun, EditRun, UndoRun};
pub(crate) use app::exports::Copied;
#[cfg(feature = "video")]
use app::exports::VideoToolRun;
use app::exports::{ExportRun, PngBack, PngCopyRun, ShrinkPrompt};
use app::flags::{init_config, Flags};
use app::folder::Watch;
#[cfg(feature = "video")]
pub(crate) use app::frame::mouse_button;
pub(crate) use app::frame::to_core_key;
use app::frame::RepaintTally;
use app::launch;
#[cfg(feature = "wasm")]
use app::order::SharpRun;
pub(crate) use app::order::TimeRun;
use app::picture_view::Filter;
#[cfg(feature = "video")]
use app::picture_view::ViewHeld;
pub(crate) use app::picture_view::{draw_image_quad, draw_image_quad_tinted, texture_of};
#[cfg(all(feature = "ipc", feature = "video"))]
pub(crate) use app::shown::shown_line;
pub(crate) use app::shown::Shown;
use app::shown::ShownAsk;
#[cfg(feature = "video")]
pub(crate) use app::shown::{shown_fields, unix_ms_now};
#[cfg(feature = "video")]
use app::start::ViewSeed;
use app::strip_view::StripTiles;
#[cfg(feature = "video")]
pub(crate) use app::video_view::video_info_text;
pub(crate) use app::video_view::{video_path, Host};
use blik_core::colour::Space;
use blik_core::edit_undo::UndoPolicy;
use blik_core::history::History;
use blik_core::input::OrderPick;
use blik_core::tone::Tone;
use blik_core::{
    batch, cull, prefetch_radius, Command, ItemId, Key, KeyChord, Keymap, Limits, Mode, Palette,
    Playlist, Prefetcher, ScaleMode, SortKey, Source, Thumbnailer, ViewState, FRAME_BYTES_ESTIMATE,
};
use eframe::egui;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
/// A palette entry (RGB bytes from blik-core's `[colors]`) as an egui color (style.rs, T-309).
pub use style::color;

/// The colours plugin's swatches for a picture, or its error (T-103).
#[cfg(feature = "wasm")]
type SwatchResult = Result<Vec<blik_core::plugin::Swatch>, String>;

/// T-399 (DESIGN 43.2): a window pass this long or longer is a `stall` line in the event log.
const STALL: Duration = Duration::from_millis(100);

/// The prefetch window the UI wants, nearest-first: each id paired with a fresh clone of its source (so a
/// moved item's new path is what a later re-decode uses). Shared by the App and the headless benchmarks.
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
    /// Brightness and contrast on screen (T-554), and those of the uploaded texture; what blik added to the
    /// video core's own.
    tone: Tone,
    tex_tone: Tone,
    #[cfg(feature = "video")]
    video_tone: Tone,
    /// (image id, frame index, is_full) the current texture holds - keyed by stable id so a cull mutation
    /// re-uploads; `is_full` = the texture has every pixel (a fit-size upload is replaced when the full
    /// entry lands, a full texture is kept when the cache entry shrinks to its fit copy).
    tex_key: Option<(ItemId, usize, bool)>,
    /// Two-page spreads while `b` has them on (T-180, D-241), and the second page's texture.
    spreads: Option<spreads::Spreads>,
    spread_tex: Option<egui::TextureHandle>,
    spread_tex_key: Option<compare::PaneKey>,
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
    /// T-460, T-526: the space of the uploaded texture's pixels, and of the window that draws it.
    tex_space: Space,
    wide: wide_colour::WideColour,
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
    /// T-602: the last frame of a slideshow that scrolls smoothly, while it moves.
    strip_glide: Option<Instant>,
    /// D-501: the comic whose reader chose a scale, and the scale.
    book_scale: Option<(PathBuf, ScaleMode)>,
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
    /// The list's change count when its new pictures were last looked for (T-624).
    passes_seen: u64,
    /// T-200 (D-279): ctrl+f's filter, the pictures it hides and the order they left in.
    list_filter: list_filter::FilterRun,
    filter_bar: filter_bar::Bar,
    /// Where the window is now, a filter's bar would be on screen.
    filter_bar_room: bool,
    /// `[grid] stars` (T-330): a rated cell shows its stars.
    grid_stars: bool,
    /// The grid's star plates last said under `--verbose` (cell, rounded rect), for the suite.
    grid_stars_said: Vec<(usize, [i32; 4])>,
    /// The modifiers held at the grid's last primary press (T-360, D-355): a click is reported at
    /// the release, when shift may already be up.
    grid_press_mods: egui::Modifiers,
    /// The open right-click menu (T-507), and whether ctrl was held at the last right press.
    context_menu: Option<context_menu::ContextMenu>,
    right_ctrl: bool,
    /// The order while `sharp_base` is set: sharpest first, by colour (T-232, D-280), by capture time (T-327), or by
    /// what a heading of the details list names (T-613); and whether it is turned round.
    sort_by: OrderPick,
    turned: bool,
    /// T-613: what the files of the list tell, the read of all of them for an order, and the list's change count it
    /// was asked for.
    file_facts: file_facts::FileFacts,
    facts_run: Option<app::order::FactsRun>,
    facts_asked: Option<u64>,
    details_said: details::Said,
    /// How a folder is shown (T-612, D-509), and whether the config says so.
    folder_view: blik_core::details::FolderView,
    folder_view_set: bool,
    list_known: views::ListKnown,
    /// The view was picked since the session was last written.
    view_picked: bool,
    /// The toolbar's measures in the last frame, one for each set of buttons it has.
    bar_last: [chrome::Measures; 4],
    /// The pointer holds compare's "the other one" button down (T-614).
    compare_held: bool,
    /// T-327: this list's capture times by path (`None`: neither EXIF nor a file time could be read).
    cap_times: HashMap<PathBuf, Option<blik_core::capture::Captured>>,
    /// One more whenever a time came in.
    cap_changes: u64,
    /// T-463: the grid's bursts, by the same times.
    bursts: bursts::Bursts,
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
    /// IPC `loop-file inf` (mpv's): the slideshow does not leave the current item (a controller's GIFs: it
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
    /// `[video] progress` (T-607, D-504): when a video shows its thin line.
    #[cfg(feature = "video")]
    video_progress: blik_core::slideshow::Progress,
    /// The config names it: nothing to say about scripts that do not run (T-504).
    #[cfg(feature = "video")]
    single_ui_named: bool,
    #[cfg(feature = "video")]
    vid_strip: single_strip::VideoStrip,
    /// Started with `--input-ipc-server` (D-244): a controller drives blik, so the last item's video
    /// holds its last frame (as the controller runs mpv with `--idle=yes --keep-open=yes`); without
    /// one blik quits there, as `mpv --no-config` does. The `[ipc] server = "auto"` socket is no
    /// controller.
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
    /// The video shown when it cannot play, its reason on the plate: an EDL `edl::check` refused, never handed to libmpv
    /// (T-157, D-211), or a file libmpv gave up on. Asked once per file shown.
    #[cfg(feature = "video")]
    cannot_play: Option<app::video_view::CannotPlay>,
    /// The item the list reached by itself, at a video's end.
    #[cfg(feature = "video")]
    video_from_end: Option<blik_core::ItemId>,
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
    /// The reference pane's texture and what it holds.
    ref_tex: Option<egui::TextureHandle>,
    ref_tex_key: Option<compare::PaneKey>,
    /// The pinned panes' textures (T-331), by what each holds.
    pin_tex: Vec<(compare::PaneKey, egui::TextureHandle)>,
    /// While the blink key is held: that key (released = the active picture again).
    compare_blink: Option<Key>,
    /// File size and date taken of the compared pictures, read once each (the strips).
    compare_facts: Vec<compare::Facts>,
    /// The collage (T-065, D-141): its cells and layout; None = not open.
    collage: Option<collage::State>,
    /// `[collage]`: the count (+ / - change it), the layout cycle, pages or rolling (`r`).
    collage_cfg: blik_core::config::CollageConfig,
    /// The cells' textures and what each holds; None for a video's still.
    cell_tex: HashMap<ItemId, (egui::TextureHandle, Option<compare::PaneKey>)>,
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
    /// `[info] shows` (D-425): the levels `i` steps through on a picture.
    info_shows: blik_core::config::InfoShows,
    info_full_fields: Vec<blik_core::InfoField>,
    /// The EXIF facts of the picture they were read for (T-106), and the read on its thread.
    info_facts: Option<(ItemId, Option<blik_core::stats::Facts>)>,
    info_facts_rx: Option<(
        ItemId,
        std::sync::mpsc::Receiver<Option<blik_core::stats::Facts>>,
    )>,
    /// The sidecar's read on its thread (T-566).
    xmp_rx: Option<(
        ItemId,
        std::sync::mpsc::Receiver<Option<blik_core::xmp::Sidecar>>,
    )>,
    /// A comic book whose pages are still being listed (T-566).
    book_opening: Option<app::books::BookOpening>,
    /// The picture panel's lines `--verbose` said last (`blik: picture info:` / `blik: grid info:`).
    info_said: Option<String>,
    /// `--verbose`: the panel as last drawn, its plate and its rows.
    info_drawn: Option<String>,
    /// The shown picture's colour line `--verbose` said last (T-052), with its id.
    colour_said: Option<(ItemId, String)>,
    /// The same on a video (`[info] video_fields`, T-211, D-274).
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    video_info_fields: Vec<blik_core::VideoInfoField>,
    /// A video's overlay lines and when they were made: at most once a second (D-274).
    #[cfg(feature = "video")]
    video_info: Option<(Instant, info_panel::Lines)>,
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
    /// This frame's click is the second one of a double click on the tile this view is in (T-600).
    click_taken: bool,
    /// Where the long picture that opens next was left (T-600): `strip_place`.
    strip_back: Option<f32>,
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
    /// Where the grid's cells are (D-421) and the height they are seen through, from the last grid frame:
    /// `execute()` resolves the row and page keys against them.
    grid_layout: blik_core::grid_layout::Layout,
    grid_view_h: f32,
    /// The folder's shape for its cells, and what the layout was worked out from.
    grid_shape: grid_shape::FolderShape,
    /// The names under the pictures (T-514).
    grid_names: grid_names::Names,
    /// `[grid] line`, whether it stands below the grid in this frame, and what it last said.
    grid_line: bool,
    grid_line_on: bool,
    grid_line_said: Option<String>,
    marked_size: grid_line::MarkedSize,
    /// The window's height above the content's, and what the bars took of it when the grid was last drawn:
    /// the layout is worked out before the bars are, for the keys.
    grid_frame_h: f32,
    grid_bars_h: f32,
    grid_laid: Option<grid::Laid>,
    /// Whether the last grid frame painted its cells (not while the first sizes are read).
    grid_painted: bool,
    /// The pictures on screen when the layout was last worked out.
    grid_kept: std::ops::Range<usize>,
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
    /// The folder's order worked out again, for the list of this generation.
    sorting: Option<(u64, std::sync::mpsc::Receiver<Vec<ItemId>>)>,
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
    /// `[edit] crop_thirds` (D-427): the frame's thirds are drawn.
    crop_thirds: bool,
    /// The picture whose crop starts once it is decoded (T-508).
    crop_waits: Option<ItemId>,
    /// `[edit] undo` + `undo_memory_mb` (D-048, D-053): where a crop / lossy re-encode keeps the original.
    undo_policy: UndoPolicy,
    /// The undo / redo history of cull ops and on-disk edits (D-061). The newest edit record is
    /// also persisted, and loaded at start, so it survives a restart (D-053).
    history: History,
    /// The turns of the list that writes took over (T-553).
    turns: blik_core::turns::Turns,
    /// An edit waiting for its confirming second key press. Cleared by any other
    /// command and by navigation, so a stale confirm can never fire.
    asked: Option<Asked>,
    /// Crop mode (alt+c): Some while the rubber-band overlay is up. It owns the keyboard (Enter
    /// writes, Esc cancels) and the pointer (drag frames instead of panning). Cleared on navigation.
    crop: Option<crop::CropState>,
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
    /// An undo or a redo on its worker (T-623).
    undo_run: Option<UndoRun>,
    /// q or the close button while one of those runs: blik closes when it lands.
    quit_after_work: bool,
    /// SIGTERM, SIGINT or SIGHUP came (T-204): the quit skips the targets prompt.
    signalled: bool,
    /// When this frame's `ui` began (the longest-frame stamp of a cull run).
    frame_start: Instant,
    /// The previous frame's start, for the `--verbose` frame line (T-187).
    frame_prev_start: Option<Instant>,
    /// The alt+x format chooser is up: it owns the keyboard (j / p / w / a / Esc).
    convert_chooser: Option<usize>,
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
    /// Ctrl+,: the settings window while it is up (T-627, DESIGN 63), and the page it was closed on.
    settings: Option<settings::Settings>,
    settings_page: usize,
    /// The config file, or where it would be: the settings window writes it.
    config_file: Option<PathBuf>,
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
    /// The folder a worker reads to open it.
    folder_read: Option<app::folder::FolderRead>,
    /// The context, for a repaint wake from a thread started after `App::new` (the folder watch).
    wake_ctx: egui::Context,
    /// Over the window until its first frames are drawn (T-556).
    #[cfg(windows)]
    curtain: Option<blik_core::os::Curtain>,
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
    /// `[ui] chrome` for this session (T-062, D-124); View > Bars switches it.
    chrome: blik_core::chrome::Chrome,
    /// F10: the menu bar floating over the picture where it is not shown already.
    menu_bar_shown: bool,
    /// The pass in which the toolbar's icon font joined egui's fonts (D-144: the first time the
    /// toolbar shows); egui binds it from the next pass (T-419).
    icons_pass: Option<u64>,
    /// What the bars showed, logged once per change under `--verbose`.
    chrome_logged: Option<chrome::Shown>,
    /// Each command's shortest key, beside its menu row and in its tooltip.
    keys: app::frame::Keys,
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
    /// A view tile's view: the menus its socket asked for (T-552); the window takes and draws them.
    #[cfg(all(feature = "video", feature = "ipc"))]
    menus_asked: Vec<blik_core::tile_menu::Menu>,
    /// The first-run question (D-125, D-126) is up: it owns the keyboard (1-4, Enter, Esc).
    first_run: bool,
    /// The mode the first-run question shows behind it (1-4), written on OK / Enter.
    first_run_pick: blik_core::chrome::Chrome,
    /// Where its rows stand was said under `--verbose`.
    first_run_said: bool,
    /// Its second half, the icon; and the icon that is on now (T-589).
    cats: cats::Cats,
    icon: blik_core::icon::Icon,
    /// The status line's fade (H-59): `alert` marks a line that stays until the next command; a
    /// progress line (" ...") stays until replaced; every other line fades after `stays_for` it.
    status_alert: bool,
    /// The same words again: their time on the plate starts anew (T-601).
    status_again: bool,
    /// `[view] key_answers` (T-601, D-499): the plain words of a command show.
    key_answers: bool,
    /// The line on screen is an alert (D-150: drawn amber); set when the line settles.
    status_alert_shown: bool,
    status_sticky: bool,
    status_shown: Option<String>,
    status_since: Instant,
    /// File > Open / Open folder / Save a copy as (T-079): the picker while it is up (it owns the
    /// keyboard), a save on its way, and the folders used last this session.
    dialog: Option<dialog::Dialog>,
    /// The Open dialog's preview workers (T-510), once a dialog had one.
    preview_pool: Option<dialog_preview::Pool>,
    /// The window's width in points as last drawn: a dialog put up asks it.
    window_w: f32,
    /// `[perf] thumb_cache`.
    thumb_cache: bool,
    /// The copies on their way to the disk: a slow address can take longer than the next one.
    saves: Vec<dialog::SaveRx>,
    last_open_dir: Option<PathBuf>,
    last_save_dir: Option<PathBuf>,
    last_send_dir: Option<PathBuf>,
    /// The whole window, or one view tile of the tiles window (T-208, D-260).
    host: Host,
    /// A view tile's keys this frame: what the tiles window's own table left (the window reads the
    /// keyboard once and feeds the focused view).
    fed_chords: Vec<(KeyChord, bool)>,
    /// A view tile: the window has the keyboard and this tile the focus (`focused` on its socket).
    tile_focused: bool,
    /// A view tile: the zoom or another tile's fill keeps it out of sight (`blik-tile-held` on its socket,
    /// D-506).
    #[cfg(any(feature = "video", feature = "ipc"))]
    tile_hidden: bool,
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

/// How long an information line stays on the status line (T-451; H-59: "it stayed on for too long"):
/// a quarter of a second a word and half a second more, never under 1.5 s. A path's parts are words.
fn stays_for(line: &str) -> Duration {
    let words = line
        .split(|c: char| c.is_whitespace() || c == '/')
        .filter(|w| w.contains(char::is_alphanumeric))
        .count() as u64;
    Duration::from_millis((250 * words + 500).max(1500))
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
    /// A modal's or picker's egui id: the window's plain name, a view tile's salted with its number, so
    /// two tiles' prompts never share egui's memory (T-208).
    fn ui_id(&self, name: &'static str) -> egui::Id {
        match self.host {
            Host::Window => egui::Id::unique(name),
            Host::Tile(n) => egui::Id::unique(name).with(n),
        }
    }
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

fn main() -> eframe::Result<()> {
    // before anything else: this process may be the helper that draws SVGs (D-465)
    if blik_core::svg_helper::asked() {
        blik_core::svg_helper::serve();
        return Ok(());
    }
    blik_core::svg_helper::use_helper();
    #[cfg(windows)]
    blik_core::os::join_terminal();
    pwd_follows_cwd();
    name_x_authority();
    pin_malloc_mmap_threshold();
    raise_open_files();
    let started = Instant::now();
    let Some(mut flags) = Flags::read() else {
        return Ok(());
    };
    // the starts that open no window, and the flags that do not go together
    flags.preread();
    flags.check_tile_flags();
    flags.run_tile_into();
    if flags.init {
        init_config();
        return Ok(());
    }
    flags.check_views();
    // Pacnew-style notice: if the shipped defaults changed and a user config exists, write config.toml.new.
    // After argument parsing on purpose: `--help` and a usage error must write nothing under $HOME.
    if let Some(new_path) = blik_core::config::maybe_write_template_update() {
        eprintln!(
            "blik: config defaults changed - wrote {}; diff + merge, then delete it",
            new_path.display()
        );
    }
    flags.run_selftests();

    // The first-run question (T-062, D-125, D-126): an interactive GUI start with no config file. Never
    // with `--config` (a script names its file), never when a controller drives blik over the socket
    // (the controller binds 1-5), never from a selftest or a CLI subcommand (they exit above).
    let ask_chrome = flags.config.is_none()
        && flags.mpv.ipc.is_none()
        && blik_core::config::config_file().is_some_and(|f| !f.exists());
    // the config before the list: its sort order and what a folder lists
    let loaded = launch::load_config(&flags);
    let headers = launch::Headers::new(std::mem::take(&mut flags.mpv.headers));
    let named_only = flags.idle() || flags.names_urls();
    let opened = launch::open_list(&mut flags, &loaded, named_only, &headers);
    if flags.selftest {
        launch::browse_selftest(&opened.sources, opened.start, loaded.cache_mb);
        return Ok(());
    }
    launch::check_ipc(&flags, &loaded);
    #[cfg(feature = "ipc")]
    let socket = launch::ipc_socket(&flags, &loaded);
    let gpu = loaded.perf_gpu;
    let options = launch::native_options(&loaded);
    let playlist = Playlist::new(opened.sources, opened.start);
    #[cfg(feature = "video")]
    let tiles = launch::TilesStart::of(&flags, &loaded, &playlist);

    // O-13 stamps: blik's own start ends here; the toolkit's start runs until App::new prints t_app_new
    // (the vendored eframe's inner stamps left with it, T-017, D-212).
    let verbose = flags.verbose;
    if verbose {
        println!("blik: t_run_native={}", started.elapsed().as_millis());
    }
    let run = eframe::run_native(
        "blik",
        options,
        Box::new(move |cc| {
            let (dir, grid) = (opened.cur_dir, flags.grid);
            let mut app = App::new(cc, playlist, loaded, dir, verbose, grid, started);
            #[cfg(target_os = "macos")]
            mac::install();
            // T-204: a signal quits as q does; the window's next frame takes it
            let wake = cc.egui_ctx.clone();
            if let Err(e) = signals::install(move || wake.request_repaint()) {
                eprintln!(
                    "blik: SIGTERM / SIGINT / SIGHUP not caught ({e}): they end blik at once"
                );
            }
            let recursive = opened.on_dir && flags.recursive;
            app.told_list(named_only, recursive, opened.folder_list, opened.book);
            app.told_flags(&flags, ask_chrome);
            #[cfg(feature = "video")]
            app.told_tiles(&flags, tiles, &headers);
            #[cfg(feature = "ipc")]
            if let Some((listener, path)) = socket {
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
    #[cfg(windows)]
    if let Err(e) = &run {
        blik_core::os::say_in_window(&format!("blik has no window to draw in: {e}"));
    }
    run
}

#[cfg(test)]
#[path = "../../blik-core/src/temp_root.rs"]
mod temp_root;
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// T-392 (D-379): blik's text font draws the controller's rating stars, U+2605 / U+2606, and
    /// the marks egui's emoji fonts carry (U+2714); egui 0.37 left them out of `default_fonts`.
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

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A unique scratch dir under the system temp dir. Removed by the test.
    pub(crate) fn scratch() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = crate::temp_root::temp_root().join(format!("main-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn touch(p: &Path) {
        std::fs::write(p, b"x").unwrap();
    }

    #[test]
    fn mtime_formats_as_utc_civil_time() {
        let t = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(fmt_mtime_utc(t), "2023-11-14 22:13:20 UTC");
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }
}
