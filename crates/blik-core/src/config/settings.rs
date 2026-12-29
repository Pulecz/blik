//! What can be set: [`LoadedConfig`] with every setting and its default, and the choices a setting can take.

use super::theme::{Palette, DEFAULT_THEME};
use crate::details::FolderView;
use crate::input::Keymap;
use crate::scan::SortKey;
use std::path::PathBuf;
use std::str::FromStr;

/// A line the `i` info overlay can show, selected + ordered by `[info] fields`. A field with nothing to show
/// (e.g. Rotation at 0, Frame on a still) renders nothing. The front-end maps each to its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoField {
    Name,
    Index,
    Path,
    Dims,
    Format,
    Size,
    MTime,
    Zoom,
    Rotation,
    Frame,
    /// T-106 (D-282): the EXIF camera (Make + Model), lens, exposure time, f-number, ISO, focal
    /// length and capture date; the XMP sidecar's rating and label; the plugins' lines, the histogram
    /// and the swatches, at this place.
    Camera,
    Lens,
    Exposure,
    Aperture,
    Iso,
    Focal,
    Taken,
    Rating,
    Label,
    Plugins,
    /// T-052 (D-285): what colour management did, `colour: Display P3 -> sRGB` (viewer only).
    Colour,
}

impl InfoField {
    /// A field read from the file's EXIF (once per picture, off the window thread).
    pub fn reads_exif(self) -> bool {
        use InfoField::*;
        matches!(
            self,
            Camera | Lens | Exposure | Aperture | Iso | Focal | Taken
        )
    }
}

impl FromStr for InfoField {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "name" => Ok(InfoField::Name),
            "index" => Ok(InfoField::Index),
            "path" => Ok(InfoField::Path),
            "dims" | "size_px" | "dimensions" => Ok(InfoField::Dims),
            "format" | "fmt" => Ok(InfoField::Format),
            "size" | "bytes" => Ok(InfoField::Size),
            "mtime" | "modified" => Ok(InfoField::MTime),
            "zoom" | "scale" => Ok(InfoField::Zoom),
            "rotation" | "rotate" => Ok(InfoField::Rotation),
            "frame" | "frames" => Ok(InfoField::Frame),
            "camera" => Ok(InfoField::Camera),
            "lens" => Ok(InfoField::Lens),
            "exposure" | "shutter" => Ok(InfoField::Exposure),
            "aperture" | "fnumber" => Ok(InfoField::Aperture),
            "iso" => Ok(InfoField::Iso),
            "focal" => Ok(InfoField::Focal),
            "taken" => Ok(InfoField::Taken),
            "rating" => Ok(InfoField::Rating),
            "label" => Ok(InfoField::Label),
            "plugins" => Ok(InfoField::Plugins),
            "colour" | "color" => Ok(InfoField::Colour),
            other => Err(format!("unknown info field '{other}'")),
        }
    }
}

/// The default `i` overlay fields (a superset of the pre-v0.4 overlay, adding file size): the short
/// view (T-106).
pub fn default_info_fields() -> Vec<InfoField> {
    use InfoField::*;
    vec![Name, Index, Dims, Format, Size, Zoom, Rotation, Frame]
}

/// The full view's default (`[info] full_fields`, T-106, D-282): every short field, the path, the
/// colour profile (T-052) and mtime, the EXIF and XMP fields, then the plugins.
pub fn default_full_info_fields() -> Vec<InfoField> {
    use InfoField::*;
    vec![
        Name, Index, Path, Dims, Format, Colour, Size, MTime, Zoom, Rotation, Frame, Camera, Lens,
        Exposure, Aperture, Iso, Focal, Taken, Rating, Label, Plugins,
    ]
}

/// A line of a video's `i` overlay (T-211, D-274), `[info] video_fields`; the values come from
/// libmpv's own properties, as mpv's stats page reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoInfoField {
    Name,
    Index,
    Dims,
    /// The container and the video codec (`file-format`, `video-format`).
    Format,
    Size,
    MTime,
    /// `time-pos` / `duration`.
    Time,
    /// `container-fps`.
    Fps,
    /// `video-bitrate`.
    Bitrate,
    /// `audio-codec-name` and `audio-params/hr-channels`.
    Audio,
    /// `hwdec-current`.
    Hwdec,
    /// SDR / HDR from `video-params/gamma`, with `video-params/primaries`.
    Colour,
}

impl FromStr for VideoInfoField {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        use VideoInfoField::*;
        match s.trim().to_ascii_lowercase().as_str() {
            "name" => Ok(Name),
            "index" => Ok(Index),
            "dims" | "dimensions" => Ok(Dims),
            "format" => Ok(Format),
            "size" => Ok(Size),
            "mtime" => Ok(MTime),
            "time" => Ok(Time),
            "fps" => Ok(Fps),
            "bitrate" => Ok(Bitrate),
            "audio" => Ok(Audio),
            "hwdec" => Ok(Hwdec),
            "colour" | "color" => Ok(Colour),
            other => Err(format!("unknown video info field '{other}'")),
        }
    }
}

/// The default video overlay: all twelve lines, in D-274's order.
pub fn default_video_info_fields() -> Vec<VideoInfoField> {
    use VideoInfoField::*;
    vec![
        Name, Index, Dims, Format, Size, MTime, Time, Fps, Bitrate, Audio, Hwdec, Colour,
    ]
}

// --- loading -----------------------------------------------------------------------------------------

/// Default thumbnail-decode pool width. Bounds peak RSS: the pool decodes this many full-size images to RGBA
/// at once, and a huge source image is tens of MB decoded, so a wide pool on a folder of 4K images can hold
/// gigabytes of transient decode buffers. 6 keeps peak RSS modest while filling the grid fast; tune it with
/// `[perf] thumb_workers` (raise it on a big-RAM machine, lower it on a small one).
pub const DEFAULT_THUMB_WORKERS: usize = 6;

/// Default viewer decoded-pixel budget in MiB (`[perf] cache_mb`): what the prefetch cache may hold, and
/// what the prefetch radius is derived from (DESIGN O-14). 256 MiB = 4 full 16 MP frames, or a dozen
/// fit-size ones on a 3440x1440 output once neighbours are cached at fit size (O-8).
pub const DEFAULT_CACHE_MB: usize = 256;

/// Default ceiling on one picture's decoded pixels in MiB (`[perf] decode_max_mb`, D-202): 2048 = a
/// 536 MP picture as RGBA. blik's own, in place of the image crate's 512 MiB, which refused a 216 MP PNG.
pub const DEFAULT_DECODE_MAX_MB: usize = 2048;

/// `[video] clip_back_frames_mib`'s default (D-308): 16 frames at a 4K window, 64 at 1080p.
pub const DEFAULT_CLIP_BACK_FRAMES_MIB: usize = 512;

/// Default slideshow auto-advance interval, seconds (`[view] slideshow_secs`).
pub(crate) const DEFAULT_SLIDESHOW_SECS: f32 = 4.0;

/// The grid's starting cell side in points (`[grid] cell`, T-307, D-324) and its accepted range; the
/// grid's keys and ctrl+wheel move it inside the same range for the session.
pub const DEFAULT_GRID_CELL: usize = 160;

pub const GRID_CELL_RANGE: std::ops::RangeInclusive<i64> = 96..=512;

/// Default tree panel width in points (`[tree] width`) and its accepted range.
pub const DEFAULT_TREE_WIDTH: usize = 300;

/// `[view] strip_height`'s default (T-505).
pub(crate) const DEFAULT_STRIP_HEIGHT: usize = 32;

/// Default number of remembered recent folders (`[tree] recent`; 0 = off) and its accepted range.
pub const DEFAULT_TREE_RECENT: usize = 20;

/// `[advanced] open_folder_limit` default (H-63, D-148): more pictures than this and File > Open folder...
/// refuses; 0 = no limit. The owner's home held about 95,700 (2026-10-12).
pub const DEFAULT_OPEN_FOLDER_LIMIT: usize = 20_000;

/// `[session] remember` default (T-012, D-088): folders whose last file is kept.
pub const DEFAULT_SESSION_REMEMBER: usize = 50;

/// `[cull] group_gap_s` default (T-328, D-341 R5): 3 s; a slow burst at one frame in 3 s stays one group.
pub const DEFAULT_GROUP_GAP_S: u32 = 3;

/// `[log] events`' default (D-380, D-449): on in the versions before the first public one, off from 0.7.0 on, where
/// only an explicit `events = true` turns it on. default-config.toml's commented line says the same;
/// `template_reproduces_defaults` fails at 0.7.0 until the template's `# events = true` becomes `# events = false`.
pub const LOG_EVENTS_DEFAULT: bool = log_events_in(
    env!("CARGO_PKG_VERSION_MAJOR"),
    env!("CARGO_PKG_VERSION_MINOR"),
);

/// Whether version `major`.`minor` comes before the first public one, 0.7.
pub(crate) const fn log_events_in(major: &str, minor: &str) -> bool {
    matches!(
        (major.as_bytes(), minor.as_bytes()),
        ([b'0'], [b'0'..=b'6'])
    )
}

/// The outcome of loading config: the (overlaid) keymap, cull target folders (slots 1..=9, index 0 -> slot
/// 1), performance tunables, non-fatal warnings, and the file actually read. Clone: the tiles window
/// builds each view tile from the window's own (T-208, D-260).
#[derive(Clone, Debug)]
pub struct LoadedConfig {
    pub keymap: Keymap,
    pub targets: [Option<PathBuf>; 9],
    /// Thumbnail-decode pool width (`[perf] thumb_workers`), defaulted + clamped. See [`DEFAULT_THUMB_WORKERS`].
    pub thumb_workers: usize,
    /// Viewer decoded-pixel budget in MiB (`[perf] cache_mb`), defaulted + clamped. See [`DEFAULT_CACHE_MB`].
    pub cache_mb: usize,
    /// Ceiling on one picture's decoded pixels in MiB (`[perf] decode_max_mb`); out of range warns and
    /// falls back to [`DEFAULT_DECODE_MAX_MB`]. [`load`] hands it to [`crate::decode::set_max_mb`].
    pub decode_max_mb: usize,
    /// `[perf] gpu` (default true; T-019, D-106): false = render on the CPU (Mesa lavapipe), no VRAM.
    /// The `--no-gpu` flag sets it for one run.
    pub perf_gpu: bool,
    /// `[perf] renderer` (T-048, D-110): how blik draws on the graphics card. Ignored when `gpu` is
    /// false. None = the build's default: glow with the `video` feature, vulkan without (D-179,
    /// T-117: pictures on glow failed the 5 % bar, so glow is the default only where videos need it).
    pub perf_renderer: Option<Renderer>,
    /// `[perf] thumb_cache` (default false; T-015, D-112): the grid reads and writes the freedesktop
    /// thumbnail cache (`thumb_cache`).
    pub perf_thumb_cache: bool,
    /// Whether the cull digit keys (1-9 move/copy) start ARMED (`[cull] arm_on_start`, default false =
    /// locked). A safety against accidental moves: locked, the digits are a no-op until `c` arms them.
    pub cull_arm_on_start: bool,
    /// Which companion files (.xmp / .json / .txt sidecars, the RAW of a RAW+JPEG pair) travel with an
    /// image on move / copy / trash / undo: `[cull] companions` (default true; false = none) and
    /// `[cull] companion_exts` (default the built-in list, D-056).
    pub cull_companions: crate::fileops::CompanionRule,
    /// `[cull] group_gap_s` (default 3; T-328, D-341 R5): in shift+o's time order, a gap of more than
    /// this many seconds between two pictures starts a new group for ctrl+right / ctrl+left.
    pub cull_group_gap_s: u32,
    /// Folder image sort order (`[view] sort`) + whether reversed (`sort_reverse`); default Name, ascending.
    pub sort: SortKey,
    pub sort_reverse: bool,
    /// `[view] recursive`: a DIRECTORY argument on the command line loads its subfolders too (the `-r`
    /// flag sets it for one run). The tree's Enter stays immediate; shift+Enter loads a subtree.
    pub view_recursive: bool,
    /// `[view] open_folder_recursive` (D-146, default true): File > Open folder... (ctrl+shift+o)
    /// loads the picked folder with its subfolders; false loads only that folder.
    pub open_folder_recursive: bool,
    /// `[advanced] open_folder_limit` (H-63, D-148, default 20000): File > Open folder... refuses a folder
    /// holding more pictures than this, with a line saying why; 0 = no limit.
    pub open_folder_limit: usize,
    /// `[advanced] jpeg_scaled_first_paint` (D-165, default true): a JPEG at least twice the window
    /// paints first from libjpeg-turbo's scaled decode and a zoom brings the full one (D-162); false
    /// decodes every JPEG in full at once. The collage always decodes scaled.
    pub jpeg_scaled_first_paint: bool,
    /// `[view] transparency` (D-083): "checker" (default) paints a checkerboard behind images, so
    /// transparent parts show as transparent; "background" keeps the plain `[colors]` background.
    pub view_checker: bool,
    /// `[clipboard] image_command` / `text_command` (D-081): the argv ctrl+c / ctrl+shift+c pipe
    /// into; `{mime}` becomes the file's MIME type. Empty (Windows' default): blik does it itself.
    pub clipboard_image: Vec<String>,
    pub clipboard_text: Vec<String>,
    /// `[links]` (T-620, D-520): where a `blik://show` link may lead, and what shows the file.
    pub links: crate::link::Links,
    /// `[open_with]` (T-021, D-089): the user's programs, in file order; `e` runs the first.
    pub open_with: Vec<crate::open_with::Entry>,
    /// `[view] fullscreen_fit` (D-082): the scale mode F11 switches to (fit | actual | width |
    /// height | fill, default fit); leaving fullscreen restores the previous one.
    pub view_fullscreen_fit: crate::view::ScaleMode,
    /// `[view] strip_detect` (T-085, D-156, D-177, default true): a tall strip (`view::is_strip`) opens
    /// fitted to the width at its top and scrolls; false = every picture opens as today.
    pub view_strip_detect: bool,
    /// `[view] key_answers` (T-601, D-499, default true): a key says in a word what it did, or that nothing changed.
    pub view_key_answers: bool,
    /// `[view] remember` (default "off"; T-333, D-341 R3): "session" keeps each picture's zoom, pan,
    /// scale mode and view rotation for the session and gives them back on return.
    pub view_remember: bool,
    /// `[view] colour_management` (T-052, D-285, default true): a picture whose embedded profile is not
    /// sRGB is shown converted to sRGB, in the viewer and the grid; false shows every picture as decoded.
    pub view_colour_management: bool,
    /// `[view] wide_colour` (T-460, D-436, default "auto"): a photo's colours past sRGB on a wide screen.
    pub view_wide_colour: WideColour,
    /// `[view] hdr` (T-526, D-439, default "auto" = true): an HDR video or photo as HDR while the screen is in it.
    pub view_hdr: bool,
    /// `[view] picture_strip` (T-483, D-412, default true): a picture's strip, as the pointer moves near
    /// the bottom of the view or over a view tile.
    pub view_picture_strip: bool,
    /// `[view] strip_height` (default 32; T-505, D-429): the strip along the window's bottom, in points.
    pub view_strip_height: usize,
    /// `[view] strip_neighbour_preview` (D-412, default false): the previous and the next picture on a plate
    /// while the pointer is on the strip's `<` or `>`.
    pub view_strip_neighbour_preview: bool,
    /// `[view] loupe` (T-461, D-414, default "both"): which forms the loupe's key steps through.
    pub view_loupe: Loupe,
    /// `[view] list_end` (T-458, D-413, default "folder"): next on the last file, pressed twice.
    pub view_list_end: ListEnd,
    /// Slideshow auto-advance interval in seconds (`[view] slideshow_secs`, default 4).
    pub slideshow_secs: f32,
    /// Whether the slideshow wraps from the last image to the first (`[view] slideshow_loop`, default true)
    /// or stops there.
    pub slideshow_loop: bool,
    /// Which fields the `i` info overlay shows, in order (`[info] fields`); default [`default_info_fields`].
    pub info_fields: Vec<InfoField>,
    /// The second `i`, the full view (`[info] full_fields`, T-106); default
    /// [`default_full_info_fields`].
    pub info_full_fields: Vec<InfoField>,
    /// `[info] shows` (default full; T-506, D-425): the panels `i` steps through on a picture.
    pub info_shows: InfoShows,
    /// The same on a video (`[info] video_fields`, T-211); default [`default_video_info_fields`].
    pub video_info_fields: Vec<VideoInfoField>,
    /// Whether a plain left / right click in the viewer goes next / prev (`[mouse] click_navigates`, default
    /// true). Drag-to-pan, wheel-zoom and middle-click fit are always on.
    pub mouse_click_navigates: bool,
    /// `[tree]` (v0.5): per-folder image counts on, dot-folders shown, panel width in points, panel shown
    /// at start, recent-folder memory size (0 = off).
    pub tree_counts: bool,
    pub tree_show_hidden: bool,
    pub tree_width: usize,
    pub tree_open_on_start: bool,
    pub tree_recent: usize,
    /// `[tree] start` and `count_below` (T-515, D-420): what the first rows are, and whether a closed folder
    /// without pictures says how many lie below it.
    pub tree_start: crate::tree::Start,
    pub tree_count_below: bool,
    /// `[session]` (T-012, D-088): resume where the viewer was (bare `blik` = the last folder + file,
    /// `blik DIR` = DIR's last file) and how many folders to remember; `resume = false` reads and
    /// writes no session file.
    pub session_resume: bool,
    pub session_remember: usize,
    /// `[files] watch` (T-326, D-349; default true): the list follows its folder (pictures that
    /// appear join, files that go away leave); a folder on an event-less mount is not watched.
    pub files_watch: bool,
    /// `[log] events` (T-399, D-380, DESIGN 43): blik's event log of numbers and fixed words in
    /// `state_dir()/events.log`; the default is [`LOG_EVENTS_DEFAULT`] (on in a development version).
    pub log_events: bool,
    /// `[edit] rotate_keeps_mtime` (v0.6, default true): a rotate/flip write-back restores the file's
    /// original mtime (the photo did not really change; date-sorted folders keep their order). Applies
    /// to the lossy JPEG fallback too (owner ruling 2026-09-22: one mental model per operation). Later
    /// structural edits that alter content (crop/resize) always update the mtime - no key.
    pub edit_rotate_keeps_mtime: bool,
    /// `[edit] jpeg_lossy_fallback` (default true): when a JPEG cannot be rotated losslessly (edges not
    /// MCU-aligned), warn and - on a second press - decode + rotate + re-encode. `false` = refuse
    /// outright (the pre-2026-09-22 policy).
    pub edit_jpeg_lossy_fallback: bool,
    /// `[edit] jpeg_fallback_quality` (1-100, default 95): re-encode quality of that lossy fallback.
    pub edit_jpeg_fallback_quality: u8,
    /// `[edit] crop_aspect_ratios` (T-004): the W:H ratios Shift snaps a crop to (each also as H:W);
    /// default [`DEFAULT_CROP_ASPECTS`]; empty = Shift does not snap.
    pub edit_crop_aspects: Vec<(u32, u32)>,
    /// `[edit] crop_thirds` (D-427, default true): lines at the thirds of the crop's frame.
    pub edit_crop_thirds: bool,
    /// `[edit] undo` (trash | memory | off, default trash): where a crop or lossy re-encode keeps the
    /// original so `u` can bring it back (D-048, D-053).
    pub edit_undo: crate::edit_undo::UndoMode,
    /// `[edit] undo_memory_mb` (1-65536, default 512): the largest file memory mode will hold; a
    /// bigger one refuses the edit.
    pub edit_undo_memory_mb: usize,
    /// `[undo] depth` (1-1000, default 100): how many actions `u` can walk back (D-061).
    pub undo_depth: usize,
    /// `[ui] chrome` (T-062, D-124; default minimal): the menu bar and the toolbar.
    pub ui_chrome: crate::chrome::Chrome,
    /// `[ui] picker_path_line` (D-149, default true): File > Open... and Open folder... open the picker
    /// with its path line ready to type; false = the picker's own look (a small edit button, `/`).
    pub ui_picker_path_line: bool,
    /// `[plugins] http` (default true when compiled in; D-128, T-064): false = URL pictures refuse.
    pub plugins_http: bool,
    /// `[plugins] ipc` (default true when compiled in; D-128, T-066): false = `--input-ipc-server` and
    /// `[ipc] server` refuse.
    pub plugins_ipc: bool,
    /// `[plugins] wasm` (default true when compiled in; T-090, D-167): false = no WASM plugin runs.
    pub plugins_wasm: bool,
    /// `[plugins] histogram` (default true; T-098): the RGB histogram in the `i` info overlay.
    pub plugins_histogram: bool,
    /// `[plugins] shake` (default true; T-100): the "shake risk" line in the `i` info overlay.
    pub plugins_shake: bool,
    /// `[plugins] tilt` (default true; T-099): the "tilted 2.3 degrees" hint in the `i` info overlay.
    pub plugins_tilt: bool,
    /// `[plugins] phone` (default true; T-095): the "phone processing: Google (HDR+ ...)" line in
    /// the `i` info overlay.
    pub plugins_phone: bool,
    /// `[plugins] genre` (default true; T-094, D-272): `blik rename`'s `{genre}` token; off refuses it.
    pub plugins_genre: bool,
    /// `[plugins] colours` (default true; T-103): five dominant-colour swatches in the `i` overlay.
    pub plugins_colours: bool,
    /// `[plugins] screenshot` (default true; T-102): "looks like a screenshot" in the `i` overlay.
    pub plugins_screenshot: bool,
    /// `[plugins] xmp` (default true; T-096): the rating and label of an `<image>.xmp` sidecar in
    /// the `i` overlay (built in, no WASM).
    pub plugins_xmp: bool,
    /// `[plugins] lut` (default true; T-093): `lut_next` (shift+l) previews the `luts/*.cube` LUTs.
    pub plugins_lut: bool,
    /// `[plugins] peaking` (default true; T-092): `peaking_toggle` (shift+f) marks in-focus edges and
    /// clipped highlights / shadows over the shown picture.
    pub plugins_peaking: bool,
    /// `[plugins] assess` (default true; T-091): sharpness, exposure and noise numbers in the `i`
    /// overlay (Luminary's, D-161, D-252).
    pub plugins_assess: bool,
    /// `[plugins] brisque` (default true; T-199, D-287): OpenCV's BRISQUE score in the `i` overlay.
    pub plugins_brisque: bool,
    /// `[plugins] video` (default true when compiled in; T-116, D-180): false = lists hold no videos.
    pub plugins_video: bool,
    /// `[video] at_end` (default next; T-124, D-184): what a video's end does.
    pub video_at_end: VideoEnd,
    /// `[video] single_ui` (default blik; T-495, D-419): whose controls a single video has, and whether the
    /// config names it: without it, mpv scripts that no longer run are said (T-504).
    pub video_single_ui: SingleUi,
    pub video_single_ui_named: bool,
    /// `[video] progress` (default windowed; T-607, D-504): when a video shows its thin line.
    pub video_progress: crate::slideshow::Progress,
    /// `[video] hint` (default once; T-128, D-245): true = the first video of each list shows mpv's
    /// keys on one line; false ("help") = only `?` lists them.
    pub video_hint_once: bool,
    /// `[video] tiles` (1 ..= 9, default 6; T-161, D-226): the most tiles that open.
    pub video_tiles: usize,
    /// `[video] tiles_layout` (default grid; T-161, D-226): how the tiles are laid out.
    pub video_tiles_layout: crate::collage::Layout,
    /// `[video] tile_sound` (default focused; D-210): which tiles play their sound.
    pub video_tile_sound: TileSound,
    /// `[video] tile_focus` (default pointer; T-271, D-313): whether the pointer moving into a tile
    /// focuses it, or only a click (and the keys) does.
    pub video_tile_focus: TileFocus,
    /// `[video] tile_fill` (default "pause"; T-226, D-276): a filled tile pauses and mutes the others.
    pub video_tile_fill_pause: bool,
    /// `[video] clip_framedrop` (default "no"; T-217, D-296): mpv's `framedrop` on clip screens' cores;
    /// "no" shows a late frame late instead of skipping it, "vo" is mpv's own default.
    pub video_clip_framedrop: &'static str,
    /// `[video] clip_back_frames_mib` (default 512, 0 = off; T-266, D-308): the video memory clip
    /// screens' tiles share for the frames they keep, so a step back to one shows it at once.
    pub video_clip_back_frames_mib: usize,
    /// `[video] tile_outline_secs` (default 0 = always shown; T-344, D-336): the tiles' focus outline
    /// hides after this many seconds without a focus change, a key or a pointer move.
    pub video_tile_outline_secs: f32,
    /// `[video] tiles_bar` (default bottom; T-364, D-358): the tiles window's bar, a strip of its own at
    /// that edge, or off.
    pub video_tiles_bar: TilesBar,
    /// `[video] tiles_close_all_confirm` (default true; T-388, D-375): close every tile asks on the
    /// status plate first; false closes at once.
    pub video_tiles_close_all_confirm: bool,
    /// `[video] tiles_bar_hide_secs` (default 3; T-391, D-371): above 0 the tiles take the whole window
    /// and the bar is drawn over their edge, hidden that many seconds after the pointer leaves it;
    /// 0 keeps it a strip of its own, always shown.
    pub video_tiles_bar_hide_secs: f32,
    /// `[grid] video_slideshow` (default selected; T-139, D-224): which video cell flips through
    /// its keyframes.
    pub grid_video_slideshow: GridSlideshow,
    /// `[grid] cell` (default 160; T-307, D-324): the grid's cell side in points at start, inside
    /// [`GRID_CELL_RANGE`]; out of range warns and keeps the default.
    pub grid_cell: usize,
    /// `[grid] stars` (default true; T-330, D-341 R2): a cell with a sidecar rating of 1 .. 5
    /// shows a star and the number.
    pub grid_stars: bool,
    /// `[grid] shape` (T-512, T-513, D-421; T-612, D-509): the view a folder starts in. Without the line it is the
    /// one picked last.
    pub grid_view: Option<FolderView>,
    /// `[grid] names` (default false; T-514, D-422): the names under the pictures from the start; shift+n
    /// switches them.
    pub grid_names: bool,
    /// `[grid] name_format` (default `{name}`): what stands there.
    pub grid_name_format: crate::cell_name::Format,
    /// `[grid] line` (default true): the line below the grid.
    pub grid_line: bool,
    /// `[grid] bursts` (default line; T-463, D-424): how pictures taken right after each other show.
    pub grid_bursts: crate::burst::Show,
    /// `[grid] burst_gap_s` (default 1): the most seconds between two of them.
    pub grid_burst_gap_s: u32,
    /// `[ipc] server = "auto"` (T-066, D-132; default "off"): every start opens a socket at
    /// `$XDG_RUNTIME_DIR/blik/blik-<pid>.sock` without the flag.
    pub ipc_server_auto: bool,
    /// `[http] max_mb` (1-4096, default 200; D-134): the largest picture a URL may send.
    pub http_max_mb: usize,
    /// `[batch]` (v0.7, D-069): defaults of `blik shrink` / `blik convert`.
    pub batch: BatchConfig,
    /// `[sheet]` (T-047, D-099): `blik sheet`'s theme and colours.
    pub sheet: SheetConfig,
    /// `[collage]` (T-065, D-133, D-141): pictures per page, the layout cycle, the slideshow mode.
    pub collage: CollageConfig,
    /// `[view] slideshow_*` beyond the interval and the loop (T-065, D-138, D-141).
    pub slideshow: SlideshowConfig,
    /// `[organize] rename_pattern` (D-074): `blik rename`'s name pattern.
    pub organize_rename_pattern: String,
    /// `[organize] folder_pattern` (D-074): `blik datefolders`' folder pattern.
    pub organize_folder_pattern: String,
    /// The theme's palette with `[colors]` over it (v0.5.1, T-310).
    pub palette: Palette,
    /// `[ui] theme` (T-310): the theme's name and where it came from (`shipped` or its file).
    pub theme: String,
    pub theme_source: String,
    /// The folder of the owner's own themes (T-494): `themes/` beside the config file, there or not.
    pub themes_dir: Option<PathBuf>,
    /// The roles `[colors]` set over the theme, in the palette's order.
    pub colors_over: Vec<String>,
    /// Rule 32's errors (T-355, D-340): each names the file, the line and the key; any one stops the
    /// start ([`LoadedConfig::stop_report`]).
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub path: Option<PathBuf>,
    /// The same where there is no such file yet: here the settings window writes one.
    pub file: Option<PathBuf>,
}

/// An empty target table (no slots bound).
pub(crate) fn no_targets() -> [Option<PathBuf>; 9] {
    std::array::from_fn(|_| None)
}

impl LoadedConfig {
    /// What stops the start (rule 32, T-355, D-340): the errors, one a line, and what to do; None
    /// when the config holds none.
    pub fn stop_report(&self) -> Option<String> {
        if self.errors.is_empty() {
            return None;
        }
        let file = self
            .path
            .as_ref()
            .map_or("the config file".to_string(), |p| p.display().to_string());
        Some(format!(
            "{}\nblik: {} error(s) in {file} - blik does not start until they are fixed \
             (`blik --config /dev/null` starts with the built-in defaults)",
            self.errors.join("\n"),
            self.errors.len()
        ))
    }

    /// The built-in defaults - exactly what blik runs on with no config file.
    pub(crate) fn builtin() -> Self {
        LoadedConfig {
            keymap: Keymap::defaults(),
            targets: no_targets(),
            thumb_workers: DEFAULT_THUMB_WORKERS,
            cache_mb: DEFAULT_CACHE_MB,
            decode_max_mb: DEFAULT_DECODE_MAX_MB,
            perf_gpu: true,
            perf_renderer: None,
            perf_thumb_cache: false,
            cull_arm_on_start: false,
            cull_companions: crate::fileops::CompanionRule::builtin(),
            cull_group_gap_s: DEFAULT_GROUP_GAP_S,
            sort: SortKey::Natural,
            sort_reverse: false,
            view_recursive: false,
            open_folder_recursive: true,
            open_folder_limit: DEFAULT_OPEN_FOLDER_LIMIT,
            jpeg_scaled_first_paint: true,
            view_checker: true,
            clipboard_image: crate::clipboard::DEFAULT_IMAGE_COMMAND
                .iter()
                .map(|s| s.to_string())
                .collect(),
            clipboard_text: crate::clipboard::DEFAULT_TEXT_COMMAND
                .iter()
                .map(|s| s.to_string())
                .collect(),
            links: crate::link::Links::default(),
            open_with: Vec::new(),
            view_fullscreen_fit: crate::view::ScaleMode::Fit,
            view_strip_detect: true,
            view_key_answers: true,
            view_remember: false,
            view_colour_management: true,
            view_wide_colour: WideColour::Auto,
            view_hdr: true,
            view_picture_strip: true,
            view_strip_height: DEFAULT_STRIP_HEIGHT,
            view_strip_neighbour_preview: false,
            view_loupe: Loupe::Both,
            view_list_end: ListEnd::Folder,
            slideshow_secs: DEFAULT_SLIDESHOW_SECS,
            slideshow_loop: true,
            info_fields: default_info_fields(),
            info_full_fields: default_full_info_fields(),
            info_shows: InfoShows::Full,
            video_info_fields: default_video_info_fields(),
            mouse_click_navigates: true,
            tree_counts: true,
            tree_show_hidden: false,
            tree_width: DEFAULT_TREE_WIDTH,
            tree_open_on_start: false,
            tree_recent: DEFAULT_TREE_RECENT,
            tree_start: crate::tree::Start::default(),
            tree_count_below: false,
            session_resume: true,
            session_remember: DEFAULT_SESSION_REMEMBER,
            files_watch: true,
            log_events: LOG_EVENTS_DEFAULT,
            edit_rotate_keeps_mtime: true,
            edit_jpeg_lossy_fallback: true,
            edit_jpeg_fallback_quality: crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY,
            edit_crop_aspects: DEFAULT_CROP_ASPECTS.to_vec(),
            edit_crop_thirds: true,
            edit_undo: crate::edit_undo::UndoMode::Trash,
            edit_undo_memory_mb: crate::edit_undo::DEFAULT_UNDO_MEMORY_MB,
            undo_depth: crate::history::DEFAULT_UNDO_DEPTH,
            plugins_http: true,
            plugins_wasm: true,
            plugins_histogram: true,
            plugins_shake: true,
            plugins_tilt: true,
            plugins_phone: true,
            plugins_genre: true,
            plugins_colours: true,
            plugins_screenshot: true,
            plugins_xmp: true,
            plugins_lut: true,
            plugins_peaking: true,
            plugins_assess: true,
            plugins_brisque: true,
            plugins_video: true,
            video_at_end: VideoEnd::Next,
            video_single_ui: SingleUi::Blik,
            video_single_ui_named: false,
            video_progress: crate::slideshow::Progress::Windowed,
            video_hint_once: true,
            video_tiles: crate::tiles::DEFAULT_TILES,
            video_tiles_layout: crate::collage::Layout::Grid,
            video_tile_sound: TileSound::Focused,
            video_tile_focus: TileFocus::Pointer,
            video_tile_fill_pause: true,
            video_clip_framedrop: "no",
            video_clip_back_frames_mib: DEFAULT_CLIP_BACK_FRAMES_MIB,
            video_tile_outline_secs: 0.0,
            video_tiles_bar: TilesBar::Bottom,
            video_tiles_close_all_confirm: true,
            video_tiles_bar_hide_secs: 3.0,
            grid_video_slideshow: GridSlideshow::Selected,
            grid_cell: DEFAULT_GRID_CELL,
            grid_stars: true,
            grid_view: None,
            grid_names: false,
            grid_name_format: crate::cell_name::Format::default(),
            grid_line: true,
            grid_bursts: crate::burst::Show::Line,
            grid_burst_gap_s: 1,
            plugins_ipc: true,
            ipc_server_auto: false,
            ui_chrome: crate::chrome::Chrome::Minimal,
            ui_picker_path_line: true,
            http_max_mb: crate::source::HTTP_MAX_MB_DEFAULT as usize,
            batch: BatchConfig::default(),
            sheet: SheetConfig::default(),
            collage: CollageConfig::default(),
            slideshow: SlideshowConfig::default(),
            organize_rename_pattern: crate::organize::DEFAULT_RENAME_PATTERN.to_string(),
            organize_folder_pattern: crate::organize::DEFAULT_FOLDER_PATTERN.to_string(),
            palette: Palette::default(),
            theme: DEFAULT_THEME.to_string(),
            theme_source: "shipped".to_string(),
            themes_dir: None,
            colors_over: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            path: None,
            file: None,
        }
    }
}

/// The `[batch]` table: defaults of the produce commands (flags override each one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchConfig {
    /// `shrink_size` (16-65535, default 2048): the long edge `blik shrink` fits into.
    pub shrink_size: u32,
    /// `jpeg_quality` (1-100, default 85).
    pub jpeg_quality: u8,
    /// `avif_quality` (1-100, default 70).
    pub avif_quality: u8,
    /// `webp_quality` (1-100, default 80): lossy WebP (D-072).
    pub webp_quality: u8,
    /// `avif_speed` (1 slowest / smallest - 10 fastest, default 6).
    pub avif_speed: u8,
    /// `jobs` (0-64, default 0 = min(cores, 4)): images processed at once.
    pub jobs: usize,
    /// `metadata` ("all" | "none", default "all", D-067): carry the source's metadata.
    pub metadata: bool,
    /// `export_dir` (default "" = an `export/` subfolder of each image's folder): where the GUI's
    /// alt+s / alt+x write (D-070); see `batch::export_dir`.
    pub export_dir: String,
}

impl Default for BatchConfig {
    fn default() -> Self {
        use crate::batch::*;
        BatchConfig {
            shrink_size: DEFAULT_SHRINK_SIZE,
            jpeg_quality: DEFAULT_JPEG_QUALITY,
            avif_quality: DEFAULT_AVIF_QUALITY,
            webp_quality: DEFAULT_WEBP_QUALITY,
            avif_speed: DEFAULT_AVIF_SPEED,
            jobs: 0,
            metadata: true,
            export_dir: String::new(),
        }
    }
}

/// The `[sheet]` table: a theme preset (`crate::sheet::THEMES`) and colour overrides; the
/// `--theme` / `--background` / `--ink` flags override each one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SheetConfig {
    /// `theme` (default "dark", D-102).
    pub theme: Option<String>,
    /// `background` / `ink`: "R,G,B" or "#rrggbb"; unset = the theme's own.
    pub background: Option<[u8; 3]>,
    pub ink: Option<[u8; 3]>,
}

impl SheetConfig {
    /// The sheet's colours: `theme` (a flag) over the table's, then each colour override, a flag's
    /// over the table's.
    pub fn resolve(
        &self,
        theme: Option<&str>,
        background: Option<[u8; 3]>,
        ink: Option<[u8; 3]>,
    ) -> crate::sheet::Theme {
        let name = theme
            .or(self.theme.as_deref())
            .unwrap_or(crate::sheet::THEMES[0]);
        let mut t = crate::sheet::Theme::preset(name).unwrap_or_default();
        if let Some(rgb) = background.or(self.background) {
            t.background = rgb;
        }
        if let Some(rgb) = ink.or(self.ink) {
            t.ink = rgb;
        }
        t
    }
}

/// `[collage]` (T-065, D-133, D-141).
#[derive(Debug, Clone, PartialEq)]
pub struct CollageConfig {
    /// `count` (1-24, default 6): pictures on a page.
    pub count: usize,
    /// `layouts`: the order `v` cycles them in (default all four).
    pub layouts: Vec<crate::collage::Layout>,
    /// `slideshow = "rolling"` (one cell changes at a time) instead of `"pages"` (the default).
    pub rolling: bool,
}

impl Default for CollageConfig {
    fn default() -> Self {
        CollageConfig {
            count: 6,
            layouts: crate::collage::Layout::ALL.to_vec(),
            rolling: false,
        }
    }
}

/// The slideshow's order, transition, speed step and progress bar (`[view]`, T-065, D-138, D-141).
#[derive(Debug, Clone, PartialEq)]
pub struct SlideshowConfig {
    /// `slideshow_order = "shuffle"` (default "in-order").
    pub shuffle: bool,
    /// `slideshow_transition = "fade"` with `slideshow_fade_ms` (50-10000, default 500); `None` =
    /// "none", the default.
    pub fade_ms: Option<u32>,
    /// `slideshow_step` (0.1-60 seconds, default 0.5): what `[` / `]` add or take away.
    pub step: f32,
    /// `slideshow_scroll = "smooth"` (default "steps"), D-500: how a page longer than the window is read down.
    pub smooth: bool,
    /// `slideshow_scroll_secs` (0.1-86400, default 2.5): the time for 75 % of the window.
    pub scroll_secs: f32,
    /// `slideshow_progress` (default windowed), `slideshow_progress_px` (1-20, default 2),
    /// `slideshow_progress_color` ("R,G,B" or "#rrggbb"; unset = white over a dark track, D-369).
    pub progress: crate::slideshow::Progress,
    pub progress_px: f32,
    pub progress_color: Option<[u8; 3]>,
    /// `slideshow_hover_pause` (default false): the slideshow waits while the pointer is over the window.
    pub hover_pause: bool,
}

impl Default for SlideshowConfig {
    fn default() -> Self {
        SlideshowConfig {
            shuffle: false,
            fade_ms: None,
            step: 0.5,
            smooth: false,
            scroll_secs: 2.5,
            progress: crate::slideshow::Progress::Windowed,
            progress_px: 2.0,
            progress_color: None,
            hover_pause: false,
        }
    }
}

/// Built-in `[edit] crop_aspect_ratios`.
pub const DEFAULT_CROP_ASPECTS: [(u32, u32); 4] = [(1, 1), (4, 3), (3, 2), (16, 9)];

/// `[perf] renderer` (T-048, D-110). The bench on an RX 9070 (journal 0093): `Vulkan` 121 MB of VRAM,
/// `VulkanPerformance` 285 MB, `Gl` 179 MB; GL opens about 85 ms sooner; next image and zoom the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    /// Vulkan (OpenGL where there is none), the graphics memory reserved in small blocks (8-64 MB).
    Vulkan,
    /// Vulkan with wgpu's own default: big blocks (128-256 MB), the 0.6.23 behaviour.
    VulkanPerformance,
    /// OpenGL only: the fastest start.
    Gl,
    /// eframe's own OpenGL renderer (glow), not wgpu: what videos play through (D-179, T-117).
    Glow,
    /// DirectX 12, Windows only: the default on a PC without OpenGL 3 (D-456), where no video plays.
    Dx12,
}

impl FromStr for Renderer {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "vulkan" => Ok(Renderer::Vulkan),
            "vulkan-performance" => Ok(Renderer::VulkanPerformance),
            // macOS' OpenGL is glow's alone, wgpu has no way to it
            "gl" if !cfg!(target_os = "macos") => Ok(Renderer::Gl),
            "glow" => Ok(Renderer::Glow),
            "dx12" if cfg!(windows) => Ok(Renderer::Dx12),
            other => Err(format!(
                "renderer '{other}' is not one of {}vulkan | vulkan-performance | {}glow",
                if cfg!(windows) { "dx12 | " } else { "" },
                if cfg!(target_os = "macos") {
                    ""
                } else {
                    "gl | "
                }
            )),
        }
    }
}

/// `[info] shows` (T-506, D-425): what `i` shows on a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoShows {
    /// The full panel, then off (the default).
    Full,
    /// The short one, then off.
    Short,
    /// Short, full, off: T-106's way.
    Both,
}

/// `[video] single_ui` (T-495, D-415, D-419): whose controls a video alone in the view has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingleUi {
    /// mpv's: its osc, or the scripts of the mpv folder and profile (uosc).
    Uosc,
    /// blik's strip, the default since 0.6.148; the core runs no osc and no scripts.
    Blik,
}

/// `[video] at_end` (T-124, D-184): what a video's end does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoEnd {
    /// Go on to the next file by itself (the default); after the list's last file blik quits, as mpv
    /// does, unless a controller started it (D-244).
    Next,
    /// Hold the last frame; Right moves on (0.6.43's way).
    Stay,
}

impl FromStr for VideoEnd {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "next" => Ok(VideoEnd::Next),
            "stay" => Ok(VideoEnd::Stay),
            other => Err(format!("at_end '{other}' is not one of next | stay")),
        }
    }
}

/// `[video] tile_sound` (D-210, D-226): which video tiles play their sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileSound {
    /// Only the tile with the keyboard focus (the default).
    Focused,
    /// Every tile, mixed (the controller's setting).
    All,
}

impl TileSound {
    /// The names `[video] tile_sound` and `--tile-sound` (T-176, D-230) take.
    pub const NAMES: [&'static str; 2] = ["focused", "all"];

    /// The setting a name stands for; None for any other word.
    pub fn from_name(name: &str) -> Option<TileSound> {
        match name {
            "focused" => Some(TileSound::Focused),
            "all" => Some(TileSound::All),
            _ => None,
        }
    }
}

/// `[video] tile_focus` (T-271, D-313): what focuses a tile besides the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileFocus {
    /// The pointer moving into a tile focuses it (the default); a click does too.
    Pointer,
    /// Only a click focuses a tile (before 0.6.96).
    Click,
}

impl TileFocus {
    /// The names `[video] tile_focus` takes.
    pub const NAMES: [&'static str; 2] = ["pointer", "click"];

    /// The setting a name stands for; None for any other word.
    pub fn from_name(name: &str) -> Option<TileFocus> {
        match name {
            "pointer" => Some(TileFocus::Pointer),
            "click" => Some(TileFocus::Click),
            _ => None,
        }
    }
}

/// `[view] wide_colour` (T-460, D-436): when a photo's colours past sRGB go to the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WideColour {
    /// While the screen is in HDR, which the compositor tells (the default).
    Auto,
    /// Always: a wide screen that is not in HDR, which it does not tell.
    On,
    Off,
}

/// `[view] list_end` (T-458, D-413): where a second next leads at the end of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListEnd {
    /// The next folder beside this one that holds files (the default).
    Folder,
    /// The list's other end.
    First,
    Stop,
}

/// `[view] loupe` (T-461, D-414): the forms its key steps through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loupe {
    /// Off, the panel, the lens, off (the default).
    Both,
    Panel,
    Lens,
}

/// The loupe as shown: a panel at the top left, or a lens beside the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoupeForm {
    Panel,
    Lens,
}

/// `[video] tiles_bar` (T-364, D-358): where the tiles window's bar sits, a strip of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilesBar {
    /// Along the bottom edge (the default).
    Bottom,
    Top,
    Left,
    Right,
    /// No bar: the tiles fill the window, as before 0.6.124.
    Off,
}

impl TilesBar {
    /// The names `[video] tiles_bar` takes.
    pub const NAMES: [&'static str; 5] = ["bottom", "top", "left", "right", "off"];

    /// The setting a name stands for; None for any other word.
    pub fn from_name(name: &str) -> Option<TilesBar> {
        match name {
            "bottom" => Some(TilesBar::Bottom),
            "top" => Some(TilesBar::Top),
            "left" => Some(TilesBar::Left),
            "right" => Some(TilesBar::Right),
            "off" => Some(TilesBar::Off),
            _ => None,
        }
    }

    /// Its name in the config.
    pub fn name(self) -> &'static str {
        match self {
            TilesBar::Bottom => "bottom",
            TilesBar::Top => "top",
            TilesBar::Left => "left",
            TilesBar::Right => "right",
            TilesBar::Off => "off",
        }
    }

    /// Where it is, in words.
    pub fn words(self) -> &'static str {
        match self {
            TilesBar::Bottom => "at the bottom",
            TilesBar::Top => "at the top",
            TilesBar::Left => "at the left",
            TilesBar::Right => "at the right",
            TilesBar::Off => "off",
        }
    }
}

/// `[grid] video_slideshow` (T-139, D-224): which grid cell of a video flips through its keyframes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSlideshow {
    /// The cell under the keyboard cursor (the default).
    Selected,
    /// The cell under the mouse pointer.
    Hover,
    /// Both of those (two at most).
    Both,
    /// No cell: every video keeps its one grid frame.
    Off,
}

impl GridSlideshow {
    /// Whether the cursor's cell flips.
    pub fn selected(self) -> bool {
        matches!(self, GridSlideshow::Selected | GridSlideshow::Both)
    }
    /// Whether the pointer's cell flips.
    pub fn hover(self) -> bool {
        matches!(self, GridSlideshow::Hover | GridSlideshow::Both)
    }
}

impl FromStr for GridSlideshow {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "selected" => Ok(GridSlideshow::Selected),
            "hover" => Ok(GridSlideshow::Hover),
            "both" => Ok(GridSlideshow::Both),
            "off" => Ok(GridSlideshow::Off),
            other => Err(format!(
                "video_slideshow '{other}' is not one of selected | hover | both | off"
            )),
        }
    }
}
