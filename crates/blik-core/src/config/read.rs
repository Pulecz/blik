//! From the config's text to a [`LoadedConfig`]: one reader a table, a value out of its range warns and keeps the default.

use super::config_file;
use super::settings::{
    default_full_info_fields, default_info_fields, default_video_info_fields, no_targets,
    BatchConfig, CollageConfig, GridSlideshow, InfoField, InfoShows, ListEnd, LoadedConfig, Loupe,
    Renderer, SheetConfig, SingleUi, SlideshowConfig, TileFocus, TileSound, TilesBar, VideoEnd,
    WideColour, DEFAULT_CACHE_MB, DEFAULT_CLIP_BACK_FRAMES_MIB, DEFAULT_CROP_ASPECTS,
    DEFAULT_DECODE_MAX_MB, DEFAULT_GRID_CELL, DEFAULT_GROUP_GAP_S, DEFAULT_OPEN_FOLDER_LIMIT,
    DEFAULT_SESSION_REMEMBER, DEFAULT_SLIDESHOW_SECS, DEFAULT_STRIP_HEIGHT, DEFAULT_THUMB_WORKERS,
    DEFAULT_TREE_RECENT, DEFAULT_TREE_WIDTH, GRID_CELL_RANGE, LOG_EVENTS_DEFAULT,
};
use super::strict::{strict_check, RETIRED};
use super::theme::{colors_from_toml, theme_from_toml};
use crate::input::{Keymap, Mode};
use crate::scan::SortKey;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// Accepted range for `[perf] thumb_workers` (a sanity bound, not a hardware limit).
const THUMB_WORKERS_RANGE: std::ops::RangeInclusive<i64> = 1..=64;

/// Accepted range for `[perf] cache_mb`: below 32 MiB one 4K frame no longer fits; 4096 is a sanity cap.
const CACHE_MB_RANGE: std::ops::RangeInclusive<i64> = 32..=4096;

/// Accepted range for `[video] clip_back_frames_mib`: 0 keeps none; 1 TiB is a sanity cap.
const CLIP_BACK_FRAMES_MIB_RANGE: std::ops::RangeInclusive<i64> = 0..=1_048_576;

/// Accepted range for `[perf] decode_max_mb`: 256 MiB holds a 67 MP picture; 65536 is a sanity cap.
pub(crate) const DECODE_MAX_MB_RANGE: std::ops::RangeInclusive<i64> = 256..=65536;

const TREE_WIDTH_RANGE: std::ops::RangeInclusive<i64> = 160..=2000;

const SESSION_REMEMBER_RANGE: std::ops::RangeInclusive<i64> = 1..=1000;

const TREE_RECENT_RANGE: std::ops::RangeInclusive<i64> = 0..=100;

/// Accepted `slideshow_secs` (0.1s .. one day). Anything else - including the `inf` an absurd literal like
/// `1e300` becomes as f32 - would panic `Duration::from_secs_f32` in the front-end.
const SLIDESHOW_SECS_RANGE: std::ops::RangeInclusive<f64> = 0.1..=86_400.0;

/// Load config from `explicit` if given, else the default path. Missing default file = silent + defaults;
/// missing explicit file = a warning; a broken file = warnings + defaults. NEVER an error (a viewer must
/// open). Also sets the process's decode ceiling (`[perf] decode_max_mb`, D-202) and colour management
/// (`[view] colour_management`, D-285), so no caller forgets them.
pub fn load(explicit: Option<&Path>) -> LoadedConfig {
    let cfg = read_config(explicit);
    crate::decode::set_max_mb(cfg.decode_max_mb);
    crate::colour::set_enabled(cfg.view_colour_management);
    cfg
}

fn read_config(explicit: Option<&Path>) -> LoadedConfig {
    let path = match explicit {
        Some(p) => Some(p.to_path_buf()),
        None => config_file(),
    };
    let Some(path) = path else {
        return LoadedConfig::builtin();
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            let mut cfg = LoadedConfig::builtin();
            cfg.themes_dir = path.parent().map(|d| d.join("themes"));
            if explicit.is_some() {
                cfg.warnings
                    .push(format!("config: cannot read {}: {e}", path.display()));
            }
            return cfg;
        }
    };
    let themes = path.parent().map(|d| d.join("themes"));
    let mut cfg = parse_in(&text, &path.display().to_string(), themes.as_deref());
    cfg.themes_dir = themes;
    cfg.path = Some(path);
    cfg
}

/// Parse a config TOML text (overlaid on the built-in defaults) into a `LoadedConfig`. The text is parsed
/// ONCE and every section reads the same table. Rule 32 (T-355, D-340): a syntax error, a duplicate key,
/// a key or table blik never read, or a value of the wrong kind is an ERROR naming the file, the line and
/// the key, and the caller stops the start ([`LoadedConfig::stop_report`]); a key an older blik read
/// ([`RETIRED`]) warns; a value of the right kind blik cannot use warns and keeps the default.
pub fn parse(text: &str, label: &str) -> LoadedConfig {
    parse_in(text, label, None)
}

/// [`parse`] with the folder a user's themes live in (`<config dir>/themes`, T-310); `None` finds
/// the shipped themes only.
pub fn parse_in(text: &str, label: &str, themes: Option<&Path>) -> LoadedConfig {
    let mut cfg = LoadedConfig::builtin();
    let table: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            // a duplicate key is a parse error too: its message names the key, the span its line
            let line = e
                .span()
                .and_then(|s| text.get(..s.start))
                .map(|before| before.matches('\n').count() + 1);
            let at = line.map_or(String::new(), |n| format!(":{n}"));
            cfg.errors
                .push(format!("config: {label}{at}: {}", e.message().trim()));
            return cfg;
        }
    };
    let (errors, retired) = strict_check(text, &table, label, RETIRED);
    cfg.errors = errors;
    let w = &mut cfg.warnings;
    w.extend(retired);
    w.extend(apply_keys(&mut cfg.keymap, &table, label));
    cfg.targets = targets_from_toml(&table, label, w);
    cfg.thumb_workers = perf_thumb_workers(&table, label, w);
    cfg.cache_mb = perf_integer(
        &table,
        "cache_mb",
        &CACHE_MB_RANGE,
        DEFAULT_CACHE_MB,
        label,
        w,
    );
    cfg.decode_max_mb = perf_integer(
        &table,
        "decode_max_mb",
        &DECODE_MAX_MB_RANGE,
        DEFAULT_DECODE_MAX_MB,
        label,
        w,
    );
    cfg.perf_gpu = section_bool(&table, "perf", "gpu", true, label, w);
    cfg.perf_renderer = perf_renderer_from_toml(&table, label, w);
    cfg.perf_thumb_cache = section_bool(&table, "perf", "thumb_cache", false, label, w);
    cfg.cull_arm_on_start = section_bool(&table, "cull", "arm_on_start", false, label, w);
    cfg.cull_companions = if section_bool(&table, "cull", "companions", true, label, w) {
        companion_rule_from_toml(&table, label, w)
    } else {
        crate::fileops::CompanionRule::none()
    };
    // a day at most: a longer pause is another day's shooting, which a folder already splits
    cfg.cull_group_gap_s = section_integer(
        &table,
        "cull",
        "group_gap_s",
        &(0..=86_400),
        DEFAULT_GROUP_GAP_S as usize,
        label,
        w,
    ) as u32;
    let (sort, sort_reverse) = view_sort_from_toml(&table, label, w);
    cfg.sort = sort;
    cfg.sort_reverse = sort_reverse;
    cfg.view_recursive = section_bool(&table, "view", "recursive", false, label, w);
    cfg.open_folder_recursive =
        section_bool(&table, "view", "open_folder_recursive", true, label, w);
    cfg.open_folder_limit = section_integer(
        &table,
        "advanced",
        "open_folder_limit",
        &(0..=100_000_000),
        DEFAULT_OPEN_FOLDER_LIMIT,
        label,
        w,
    );
    cfg.jpeg_scaled_first_paint = section_bool(
        &table,
        "advanced",
        "jpeg_scaled_first_paint",
        true,
        label,
        w,
    );
    cfg.slideshow_secs = view_slideshow_secs(&table, label, w);
    cfg.collage = collage_from_toml(&table, label, w);
    cfg.slideshow = slideshow_from_toml(&table, label, w);
    cfg.view_checker = section_choice(
        &table,
        "view",
        "transparency",
        &["checker", "background"],
        "checker",
        label,
        w,
    ) == "checker";
    cfg.clipboard_image = argv_from_toml(
        &table,
        "clipboard",
        "image_command",
        &crate::clipboard::DEFAULT_IMAGE_COMMAND,
        label,
        w,
    );
    cfg.clipboard_text = argv_from_toml(
        &table,
        "clipboard",
        "text_command",
        &crate::clipboard::DEFAULT_TEXT_COMMAND,
        label,
        w,
    );
    if let Some(v) = table.get("open_with") {
        cfg.open_with = crate::open_with::parse_config(v, label, w);
    }
    cfg.view_strip_detect = section_bool(&table, "view", "strip_detect", true, label, w);
    cfg.view_remember = section_choice(
        &table,
        "view",
        "remember",
        &["off", "session"],
        "off",
        label,
        w,
    ) == "session";
    cfg.view_colour_management = section_bool(&table, "view", "colour_management", true, label, w);
    let wides = &["auto", "on", "off"];
    cfg.view_wide_colour =
        match section_choice(&table, "view", "wide_colour", wides, "auto", label, w) {
            "on" => WideColour::On,
            "off" => WideColour::Off,
            _ => WideColour::Auto,
        };
    let hdrs = &["auto", "off"];
    cfg.view_hdr = section_choice(&table, "view", "hdr", hdrs, "auto", label, w) == "auto";
    cfg.view_picture_strip = section_bool(&table, "view", "picture_strip", true, label, w);
    cfg.view_strip_height = section_integer(
        &table,
        "view",
        "strip_height",
        &(24..=64),
        DEFAULT_STRIP_HEIGHT,
        label,
        w,
    );
    cfg.view_strip_neighbour_preview =
        section_bool(&table, "view", "strip_neighbour_preview", false, label, w);
    let ends = &["folder", "first", "stop"];
    cfg.view_list_end = match section_choice(&table, "view", "list_end", ends, "folder", label, w) {
        "first" => ListEnd::First,
        "stop" => ListEnd::Stop,
        _ => ListEnd::Folder,
    };
    let loupes = &["both", "panel", "lens"];
    cfg.view_loupe = match section_choice(&table, "view", "loupe", loupes, "both", label, w) {
        "panel" => Loupe::Panel,
        "lens" => Loupe::Lens,
        _ => Loupe::Both,
    };
    cfg.view_fullscreen_fit = {
        use crate::view::ScaleMode as S;
        match section_choice(
            &table,
            "view",
            "fullscreen_fit",
            &["fit", "actual", "width", "height", "fill"],
            "fit",
            label,
            w,
        ) {
            "actual" => S::Actual,
            "width" => S::Width,
            "height" => S::Height,
            "fill" => S::Fill,
            _ => S::Fit,
        }
    };
    cfg.slideshow_loop = section_bool(&table, "view", "slideshow_loop", true, label, w);
    cfg.info_fields = info_fields_from_toml(&table, label, w);
    cfg.info_full_fields =
        field_list_from_toml(&table, "full_fields", default_full_info_fields, label, w);
    let shows = &["full", "short", "both"];
    cfg.info_shows = match section_choice(&table, "info", "shows", shows, "full", label, w) {
        "short" => InfoShows::Short,
        "both" => InfoShows::Both,
        _ => InfoShows::Full,
    };
    cfg.video_info_fields =
        field_list_from_toml(&table, "video_fields", default_video_info_fields, label, w);
    cfg.mouse_click_navigates = section_bool(&table, "mouse", "click_navigates", true, label, w);
    cfg.tree_counts = section_bool(&table, "tree", "counts", true, label, w);
    cfg.tree_show_hidden = section_bool(&table, "tree", "show_hidden", false, label, w);
    cfg.tree_width = section_integer(
        &table,
        "tree",
        "width",
        &TREE_WIDTH_RANGE,
        DEFAULT_TREE_WIDTH,
        label,
        w,
    );
    cfg.tree_open_on_start = section_bool(&table, "tree", "open_on_start", false, label, w);
    let starts = &["places", "root", "folder"];
    cfg.tree_start = match section_choice(&table, "tree", "start", starts, "places", label, w) {
        "root" => crate::tree::Start::Root,
        "folder" => crate::tree::Start::Folder,
        _ => crate::tree::Start::Places,
    };
    cfg.tree_count_below = section_bool(&table, "tree", "count_below", false, label, w);
    cfg.tree_recent = section_integer(
        &table,
        "tree",
        "recent",
        &TREE_RECENT_RANGE,
        DEFAULT_TREE_RECENT,
        label,
        w,
    );
    cfg.session_resume = section_bool(&table, "session", "resume", true, label, w);
    cfg.files_watch = section_bool(&table, "files", "watch", true, label, w);
    cfg.log_events = section_bool(&table, "log", "events", LOG_EVENTS_DEFAULT, label, w);
    cfg.session_remember = section_integer(
        &table,
        "session",
        "remember",
        &SESSION_REMEMBER_RANGE,
        DEFAULT_SESSION_REMEMBER,
        label,
        w,
    );
    cfg.edit_rotate_keeps_mtime =
        section_bool(&table, "edit", "rotate_keeps_mtime", true, label, w);
    cfg.edit_jpeg_lossy_fallback =
        section_bool(&table, "edit", "jpeg_lossy_fallback", true, label, w);
    cfg.edit_jpeg_fallback_quality = section_integer(
        &table,
        "edit",
        "jpeg_fallback_quality",
        &(1..=100),
        crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY as usize,
        label,
        w,
    ) as u8;
    cfg.edit_crop_aspects = crop_aspects_from_toml(&table, label, w);
    cfg.edit_crop_thirds = section_bool(&table, "edit", "crop_thirds", true, label, w);
    cfg.edit_undo = edit_undo_from_toml(&table, label, w);
    cfg.edit_undo_memory_mb = section_integer(
        &table,
        "edit",
        "undo_memory_mb",
        &(1..=65536),
        crate::edit_undo::DEFAULT_UNDO_MEMORY_MB,
        label,
        w,
    );
    cfg.undo_depth = section_integer(
        &table,
        "undo",
        "depth",
        &(1..=1000),
        crate::history::DEFAULT_UNDO_DEPTH,
        label,
        w,
    );
    cfg.ui_chrome = crate::chrome::Chrome::from_name(section_choice(
        &table,
        "ui",
        "chrome",
        &["minimal", "menus", "toolbar", "full"],
        "minimal",
        label,
        w,
    ))
    .unwrap_or_default();
    cfg.ui_picker_path_line = section_bool(&table, "ui", "picker_path_line", true, label, w);
    cfg.plugins_http = section_bool(&table, "plugins", "http", true, label, w);
    cfg.plugins_ipc = section_bool(&table, "plugins", "ipc", true, label, w);
    cfg.plugins_wasm = section_bool(&table, "plugins", "wasm", true, label, w);
    cfg.plugins_histogram = section_bool(&table, "plugins", "histogram", true, label, w);
    cfg.plugins_shake = section_bool(&table, "plugins", "shake", true, label, w);
    cfg.plugins_tilt = section_bool(&table, "plugins", "tilt", true, label, w);
    cfg.plugins_phone = section_bool(&table, "plugins", "phone", true, label, w);
    cfg.plugins_genre = section_bool(&table, "plugins", "genre", true, label, w);
    cfg.plugins_colours = section_bool(&table, "plugins", "colours", true, label, w);
    cfg.plugins_screenshot = section_bool(&table, "plugins", "screenshot", true, label, w);
    cfg.plugins_xmp = section_bool(&table, "plugins", "xmp", true, label, w);
    cfg.plugins_lut = section_bool(&table, "plugins", "lut", true, label, w);
    cfg.plugins_peaking = section_bool(&table, "plugins", "peaking", true, label, w);
    cfg.plugins_assess = section_bool(&table, "plugins", "assess", true, label, w);
    cfg.plugins_brisque = section_bool(&table, "plugins", "brisque", true, label, w);
    cfg.plugins_video = section_bool(&table, "plugins", "video", true, label, w);
    cfg.video_at_end = video_at_end_from_toml(&table, label, w);
    let uis = &["blik", "uosc"];
    cfg.video_single_ui = match section_choice(&table, "video", "single_ui", uis, "blik", label, w)
    {
        "uosc" => SingleUi::Uosc,
        _ => SingleUi::Blik,
    };
    cfg.video_single_ui_named = table
        .get("video")
        .and_then(|v| v.get("single_ui"))
        .is_some();
    cfg.video_hint_once =
        section_choice(&table, "video", "hint", &["once", "help"], "once", label, w) == "once";
    cfg.video_tiles = section_integer(
        &table,
        "video",
        "tiles",
        &(1..=crate::tiles::MOST as i64),
        crate::tiles::DEFAULT_TILES,
        label,
        w,
    );
    // grid, centre, best (T-170, D-229)
    cfg.video_tiles_layout = crate::collage::Layout::from_name(section_choice(
        &table,
        "video",
        "tiles_layout",
        &crate::collage::Layout::TILES.map(crate::collage::Layout::name),
        "grid",
        label,
        w,
    ))
    .unwrap_or(crate::collage::Layout::Grid);
    cfg.video_tile_sound = TileSound::from_name(section_choice(
        &table,
        "video",
        "tile_sound",
        &TileSound::NAMES,
        "focused",
        label,
        w,
    ))
    .unwrap_or(TileSound::Focused);
    cfg.video_tile_focus = TileFocus::from_name(section_choice(
        &table,
        "video",
        "tile_focus",
        &TileFocus::NAMES,
        "pointer",
        label,
        w,
    ))
    .unwrap_or(TileFocus::Pointer);
    cfg.video_tile_fill_pause = section_choice(
        &table,
        "video",
        "tile_fill",
        &["pause", "play"],
        "pause",
        label,
        w,
    ) == "pause";
    cfg.video_clip_framedrop = if section_choice(
        &table,
        "video",
        "clip_framedrop",
        &["no", "vo"],
        "no",
        label,
        w,
    ) == "vo"
    {
        "vo"
    } else {
        "no"
    };
    cfg.video_clip_back_frames_mib = section_integer(
        &table,
        "video",
        "clip_back_frames_mib",
        &CLIP_BACK_FRAMES_MIB_RANGE,
        DEFAULT_CLIP_BACK_FRAMES_MIB,
        label,
        w,
    );
    // T-344 (D-336): 0 keeps the outline; a day is a sanity cap
    cfg.video_tile_outline_secs = section_float(
        &table,
        "video",
        "tile_outline_secs",
        0.0..=86_400.0,
        0.0,
        label,
        w,
    );
    cfg.video_tiles_bar = TilesBar::from_name(section_choice(
        &table,
        "video",
        "tiles_bar",
        &TilesBar::NAMES,
        "bottom",
        label,
        w,
    ))
    .unwrap_or(TilesBar::Bottom);
    cfg.video_tiles_close_all_confirm =
        section_bool(&table, "video", "tiles_close_all_confirm", true, label, w);
    // T-391 (D-371): 0 keeps the strip of its own; a day is a sanity cap
    cfg.video_tiles_bar_hide_secs = section_float(
        &table,
        "video",
        "tiles_bar_hide_secs",
        0.0..=86_400.0,
        3.0,
        label,
        w,
    );
    cfg.grid_video_slideshow = grid_slideshow_from_toml(&table, label, w);
    cfg.grid_cell = section_integer(
        &table,
        "grid",
        "cell",
        &GRID_CELL_RANGE,
        DEFAULT_GRID_CELL,
        label,
        w,
    );
    cfg.grid_stars = section_bool(&table, "grid", "stars", true, label, w);
    cfg.grid_rows = section_choice(
        &table,
        "grid",
        "shape",
        &["folder", "rows"],
        "folder",
        label,
        w,
    ) == "rows";
    cfg.grid_names = section_bool(&table, "grid", "names", false, label, w);
    cfg.grid_line = section_bool(&table, "grid", "line", true, label, w);
    let bursts = ["line", "folded", "off"];
    cfg.grid_bursts = match section_choice(&table, "grid", "bursts", &bursts, "line", label, w) {
        "folded" => crate::burst::Show::Folded,
        "off" => crate::burst::Show::Off,
        _ => crate::burst::Show::Line,
    };
    cfg.grid_burst_gap_s =
        section_integer(&table, "grid", "burst_gap_s", &(0..=10), 1, label, w) as u32;
    let format = table.get("grid").and_then(|g| g.as_table());
    if let Some(v) = format.and_then(|g| g.get("name_format")) {
        // a value of another kind is said by the check of the known keys
        match v.as_str().map(crate::cell_name::Format::parse) {
            Some(Ok(f)) => cfg.grid_name_format = f,
            Some(Err(why)) => w.push(format!(
                "config: {label} [grid] name_format: {why}, using \"{{name}}\""
            )),
            None => {}
        }
    }
    cfg.ipc_server_auto =
        section_choice(&table, "ipc", "server", &["off", "auto"], "off", label, w) == "auto";
    cfg.http_max_mb = section_integer(
        &table,
        "http",
        "max_mb",
        &(1..=4096),
        crate::source::HTTP_MAX_MB_DEFAULT as usize,
        label,
        w,
    );
    cfg.batch = batch_from_toml(&table, label, w);
    cfg.sheet = sheet_from_toml(&table, label, w);
    cfg.organize_rename_pattern = pattern_from_toml(
        &table,
        "rename_pattern",
        crate::organize::DEFAULT_RENAME_PATTERN,
        label,
        w,
    );
    cfg.organize_folder_pattern = pattern_from_toml(
        &table,
        "folder_pattern",
        crate::organize::DEFAULT_FOLDER_PATTERN,
        label,
        w,
    );
    let (theme, name, source) = theme_from_toml(&table, label, themes, w);
    (cfg.palette, cfg.colors_over) = colors_from_toml(&table, theme, label, w);
    cfg.theme = name;
    cfg.theme_source = source;
    cfg
}

/// An `[organize]` pattern: a non-empty string with no `..` component and, for the rename pattern,
/// no `/` (a rename stays in its folder). Anything else warns and falls back to the built-in.
fn pattern_from_toml(
    table: &toml::Table,
    key: &str,
    default: &str,
    label: &str,
    w: &mut Vec<String>,
) -> String {
    let Some(v) = table
        .get("organize")
        .and_then(|o| o.as_table())
        .and_then(|o| o.get(key))
    else {
        return default.to_string();
    };
    let ok = |s: &str| {
        !s.trim().is_empty()
            && !s.split('/').any(|c| c == "..")
            && !s.starts_with('/')
            && (key != "rename_pattern" || !s.contains('/'))
    };
    match v.as_str() {
        Some(s) if ok(s) => s.to_string(),
        _ => {
            w.push(format!(
                "config: {label} [organize] {key} must be a relative pattern (no '..', rename: no '/'), using \"{default}\""
            ));
            default.to_string()
        }
    }
}

fn batch_from_toml(table: &toml::Table, label: &str, w: &mut Vec<String>) -> BatchConfig {
    let d = BatchConfig::default();
    let int =
        |key: &str, range: std::ops::RangeInclusive<i64>, default: usize, w: &mut Vec<String>| {
            section_integer(table, "batch", key, &range, default, label, w)
        };
    let metadata = match table
        .get("batch")
        .and_then(|b| b.as_table())
        .and_then(|b| b.get("metadata"))
    {
        None => d.metadata,
        Some(v) => match v.as_str() {
            Some("all") => true,
            Some("none") => false,
            _ => {
                w.push(format!(
                    "config: {label} [batch] metadata must be \"all\" or \"none\", using all"
                ));
                d.metadata
            }
        },
    };
    let export_dir = match table
        .get("batch")
        .and_then(|b| b.as_table())
        .and_then(|b| b.get("export_dir"))
    {
        None => d.export_dir.clone(),
        Some(v) => match v.as_str() {
            Some(s) => s.to_string(),
            None => {
                w.push(format!(
                    "config: {label} [batch] export_dir must be a string (a folder), using export/"
                ));
                d.export_dir.clone()
            }
        },
    };
    BatchConfig {
        shrink_size: int("shrink_size", 16..=65535, d.shrink_size as usize, w) as u32,
        jpeg_quality: int("jpeg_quality", 1..=100, d.jpeg_quality as usize, w) as u8,
        avif_quality: int("avif_quality", 1..=100, d.avif_quality as usize, w) as u8,
        webp_quality: int("webp_quality", 1..=100, d.webp_quality as usize, w) as u8,
        avif_speed: int("avif_speed", 1..=10, d.avif_speed as usize, w) as u8,
        jobs: int("jobs", 0..=64, d.jobs, w),
        metadata,
        export_dir,
    }
}

fn collage_from_toml(table: &toml::Table, label: &str, w: &mut Vec<String>) -> CollageConfig {
    use crate::collage::Layout;
    let mut c = CollageConfig {
        count: section_integer(table, "collage", "count", &(1..=24), 6, label, w),
        rolling: section_choice(
            table,
            "collage",
            "slideshow",
            &["pages", "rolling"],
            "pages",
            label,
            w,
        ) == "rolling",
        ..CollageConfig::default()
    };
    let Some(v) = table
        .get("collage")
        .and_then(|t| t.as_table())
        .and_then(|t| t.get("layouts"))
    else {
        return c;
    };
    let names: Vec<&str> = Layout::ALL.iter().map(|l| l.name()).collect();
    let mut layouts = Vec::new();
    for item in v.as_array().map(Vec::as_slice).unwrap_or_default() {
        // the picture collage's four only: centre and best are the video tiles' (D-229)
        match item
            .as_str()
            .and_then(Layout::from_name)
            .filter(|l| Layout::ALL.contains(l))
        {
            Some(l) if !layouts.contains(&l) => layouts.push(l),
            Some(_) => {}
            None => w.push(format!(
                "config: {label} [collage] layouts: {item} is not one of {}",
                names.join(" | ")
            )),
        }
    }
    if layouts.is_empty() {
        w.push(format!(
            "config: {label} [collage] layouts must list at least one of {}, using all",
            names.join(" | ")
        ));
    } else {
        c.layouts = layouts;
    }
    c
}

fn slideshow_from_toml(table: &toml::Table, label: &str, w: &mut Vec<String>) -> SlideshowConfig {
    use crate::slideshow::Progress;
    let d = SlideshowConfig::default();
    let fade = section_choice(
        table,
        "view",
        "slideshow_transition",
        &["none", "fade"],
        "none",
        label,
        w,
    ) == "fade";
    let fade_ms = section_integer(
        table,
        "view",
        "slideshow_fade_ms",
        &(50..=10000),
        500,
        label,
        w,
    );
    let progress = section_choice(
        table,
        "view",
        "slideshow_progress",
        &Progress::NAMES,
        "windowed",
        label,
        w,
    );
    let view = table.get("view").and_then(|v| v.as_table());
    let progress_color = view.and_then(|v| v.get("slideshow_progress_color")).and_then(|v| {
        let rgb = v.as_str().and_then(crate::sheet::parse_rgb);
        if rgb.is_none() {
            w.push(format!(
                "config: {label} [view] slideshow_progress_color must be a \"R,G,B\" or \"#rrggbb\" string, using white"
            ));
        }
        rgb
    });
    SlideshowConfig {
        shuffle: section_choice(
            table,
            "view",
            "slideshow_order",
            &["in-order", "shuffle"],
            "in-order",
            label,
            w,
        ) == "shuffle",
        fade_ms: fade.then_some(fade_ms as u32),
        step: section_float(
            table,
            "view",
            "slideshow_step",
            0.1..=60.0,
            d.step,
            label,
            w,
        ),
        progress: Progress::from_name(progress).unwrap_or(d.progress),
        progress_px: section_integer(
            table,
            "view",
            "slideshow_progress_px",
            &(1..=20),
            2,
            label,
            w,
        ) as f32,
        progress_color,
        hover_pause: section_bool(table, "view", "slideshow_hover_pause", false, label, w),
    }
}

/// A number `[section] key` inside `range`; a missing key yields `default`, a wrong one warns.
fn section_float(
    table: &toml::Table,
    section: &str,
    key: &str,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    label: &str,
    warnings: &mut Vec<String>,
) -> f32 {
    let Some(val) = table
        .get(section)
        .and_then(|v| v.as_table())
        .and_then(|s| s.get(key))
    else {
        return default;
    };
    let n = val
        .as_float()
        .or_else(|| val.as_integer().map(|i| i as f64))
        .map(|f| f as f32);
    match n {
        Some(f) if f.is_finite() && range.contains(&f) => f,
        _ => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be a number from {} to {}, using {default}",
                range.start(),
                range.end()
            ));
            default
        }
    }
}

fn sheet_from_toml(table: &toml::Table, label: &str, w: &mut Vec<String>) -> SheetConfig {
    let mut c = SheetConfig::default();
    let Some(sheet) = table.get("sheet").and_then(|v| v.as_table()) else {
        return c;
    };
    if let Some(v) = sheet.get("theme") {
        match v.as_str() {
            Some(name) if crate::sheet::Theme::preset(name).is_some() => {
                c.theme = Some(name.to_string())
            }
            _ => w.push(format!(
                "config: {label} [sheet] theme must be one of {}, using dark",
                crate::sheet::THEMES.join(" | ")
            )),
        }
    }
    let mut colour = |key: &str| {
        let v = sheet.get(key)?;
        let rgb = v.as_str().and_then(crate::sheet::parse_rgb);
        if rgb.is_none() {
            w.push(format!(
                "config: {label} [sheet] {key} must be a \"R,G,B\" or \"#rrggbb\" string, using the theme's"
            ));
        }
        rgb
    };
    c.background = colour("background");
    c.ink = colour("ink");
    c
}

/// Parse `[edit] crop_aspect_ratios`: an array of "W:H" strings (both whole numbers above 0). A bad
/// entry warns and is skipped; an unset key gives the built-in four; an empty array turns the snap off.
fn crop_aspects_from_toml(
    table: &toml::Table,
    label: &str,
    w: &mut Vec<String>,
) -> Vec<(u32, u32)> {
    let Some(val) = table
        .get("edit")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("crop_aspect_ratios"))
    else {
        return DEFAULT_CROP_ASPECTS.to_vec();
    };
    let Some(arr) = val.as_array() else {
        w.push(format!(
            "config: {label} [edit] crop_aspect_ratios must be an array like [\"1:1\", \"3:2\"], using the built-in list"
        ));
        return DEFAULT_CROP_ASPECTS.to_vec();
    };
    let mut out = Vec::new();
    for v in arr {
        let parsed = v.as_str().and_then(|s| {
            let (a, b) = s.trim().split_once(':')?;
            let (a, b) = (a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?);
            (a > 0 && b > 0).then_some((a, b))
        });
        match parsed {
            Some(r) => out.push(r),
            None => w.push(format!(
                "config: {label} [edit] crop_aspect_ratios entry {v} is not \"W:H\" (like \"3:2\"), ignored"
            )),
        }
    }
    out
}

/// Parse `[cull] companion_exts` (an array of extensions; default the built-in list). Non-strings and
/// image extensions warn and are dropped: a companion must never be a playlist item, or moving one
/// image would pull another off the disk behind the list.
fn companion_rule_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> crate::fileops::CompanionRule {
    let Some(val) = table
        .get("cull")
        .and_then(|c| c.as_table())
        .and_then(|c| c.get("companion_exts"))
    else {
        return crate::fileops::CompanionRule::builtin();
    };
    let Some(arr) = val.as_array() else {
        warnings.push(format!(
            "config: {label} [cull] companion_exts must be an array of strings, using the built-in list"
        ));
        return crate::fileops::CompanionRule::builtin();
    };
    let mut exts = Vec::new();
    for v in arr {
        match v.as_str() {
            Some(e)
                if crate::scan::is_image(Path::new(&format!(
                    "x.{}",
                    e.trim_start_matches('.')
                ))) =>
            {
                warnings.push(format!(
                    "config: {label} [cull] companion_exts '{e}' is an image type, ignored"
                ))
            }
            Some(e) => exts.push(e.to_string()),
            None => warnings.push(format!(
                "config: {label} [cull] companion_exts entries must be strings, one ignored"
            )),
        }
    }
    crate::fileops::CompanionRule::new(exts)
}

/// Parse `[info] fields` (an array of field-name strings) into the overlay's field list. An unset key / bad
/// table yields [`default_info_fields`]; unknown names or non-strings warn and are skipped; an explicit empty
/// array yields an empty overlay (the user asked for nothing).
fn info_fields_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> Vec<InfoField> {
    field_list_from_toml(table, "fields", default_info_fields, label, warnings)
}

/// One `[info]` list of field names (`fields`, `video_fields`), as [`info_fields_from_toml`] says.
fn field_list_from_toml<T: FromStr<Err = String>>(
    table: &toml::Table,
    key: &str,
    default: fn() -> Vec<T>,
    label: &str,
    warnings: &mut Vec<String>,
) -> Vec<T> {
    let Some(info) = table.get("info").and_then(|v| v.as_table()) else {
        return default();
    };
    let Some(val) = info.get(key) else {
        return default();
    };
    let Some(arr) = val.as_array() else {
        warnings.push(format!(
            "config: {label} [info] {key} must be an array of strings, using defaults"
        ));
        return default();
    };
    let mut fields = Vec::new();
    for item in arr {
        match item.as_str() {
            Some(s) => match s.parse::<T>() {
                Ok(f) => fields.push(f),
                Err(e) => warnings.push(format!("config: {label} [info] {e}")),
            },
            None => warnings.push(format!(
                "config: {label} [info] {key} entries must be strings"
            )),
        }
    }
    fields
}

/// Parse `[view] slideshow_secs` (a number, seconds; default 4). Values outside [`SLIDESHOW_SECS_RANGE`],
/// non-finite, or wrong-typed warn and fall back to the default (a runaway-fast slideshow is almost certainly
/// a mistake; an infinite one would panic the timer).
fn view_slideshow_secs(table: &toml::Table, label: &str, warnings: &mut Vec<String>) -> f32 {
    let Some(view) = table.get("view").and_then(|v| v.as_table()) else {
        return DEFAULT_SLIDESHOW_SECS;
    };
    let Some(val) = view.get("slideshow_secs") else {
        return DEFAULT_SLIDESHOW_SECS;
    };
    let secs = val
        .as_float()
        .or_else(|| val.as_integer().map(|i| i as f64));
    match secs {
        Some(s) if s.is_finite() && SLIDESHOW_SECS_RANGE.contains(&s) => s as f32,
        Some(_) => {
            warnings.push(format!(
                "config: {label} [view] slideshow_secs must be between 0.1 and 86400, using {DEFAULT_SLIDESHOW_SECS}"
            ));
            DEFAULT_SLIDESHOW_SECS
        }
        None => {
            warnings.push(format!(
                "config: {label} [view] slideshow_secs must be a number, using {DEFAULT_SLIDESHOW_SECS}"
            ));
            DEFAULT_SLIDESHOW_SECS
        }
    }
}

/// Parse `[perf] renderer` (unset = None, the build's default). A wrong value warns and keeps the
/// build's default.
fn perf_renderer_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> Option<Renderer> {
    let v = table
        .get("perf")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("renderer"))?;
    match v.as_str() {
        Some(s) => s
            .parse()
            .map_err(|e: String| {
                warnings.push(format!(
                    "config: {label} [perf] {e}, using the build's default"
                ));
            })
            .ok(),
        None => {
            warnings.push(format!(
                "config: {label} [perf] renderer must be a string (vulkan | vulkan-performance | gl | \
                 glow), using the build's default"
            ));
            None
        }
    }
}

/// Parse `[edit] undo` (trash | memory | off, default trash). A wrong value warns and keeps trash.
fn edit_undo_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> crate::edit_undo::UndoMode {
    let default = crate::edit_undo::UndoMode::Trash;
    let Some(v) = table
        .get("edit")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("undo"))
    else {
        return default;
    };
    match v.as_str() {
        Some(s) => s.parse().unwrap_or_else(|e: String| {
            warnings.push(format!("config: {label} [edit] {e}, using trash"));
            default
        }),
        None => {
            warnings.push(format!(
                "config: {label} [edit] undo must be a string (trash | memory | off), using trash"
            ));
            default
        }
    }
}

/// Parse `[video] at_end` (next | stay, default next). A wrong value warns and keeps next.
fn video_at_end_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> VideoEnd {
    let Some(v) = table
        .get("video")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("at_end"))
    else {
        return VideoEnd::Next;
    };
    match v.as_str() {
        Some(s) => s.parse().unwrap_or_else(|e: String| {
            warnings.push(format!("config: {label} [video] {e}, using next"));
            VideoEnd::Next
        }),
        None => {
            warnings.push(format!(
                "config: {label} [video] at_end must be a string (next | stay), using next"
            ));
            VideoEnd::Next
        }
    }
}

/// Parse `[grid] video_slideshow` (default selected). A wrong value warns and keeps selected.
fn grid_slideshow_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> GridSlideshow {
    let Some(v) = table
        .get("grid")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("video_slideshow"))
    else {
        return GridSlideshow::Selected;
    };
    match v.as_str() {
        Some(s) => s.parse().unwrap_or_else(|e: String| {
            warnings.push(format!("config: {label} [grid] {e}, using selected"));
            GridSlideshow::Selected
        }),
        None => {
            warnings.push(format!(
                "config: {label} [grid] video_slideshow must be a string (selected | hover | both | \
                 off), using selected"
            ));
            GridSlideshow::Selected
        }
    }
}

/// Parse `[view] sort` (name | mtime | size, default name) and `[view] sort_reverse` (bool, default false).
/// Unknown / wrong-typed values warn and fall back to the default.
fn view_sort_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> (SortKey, bool) {
    let Some(view) = table.get("view").and_then(|v| v.as_table()) else {
        return (SortKey::Natural, false);
    };
    let sort = match view.get("sort") {
        None => SortKey::Natural,
        Some(v) => match v.as_str() {
            Some(s) => s.parse().unwrap_or_else(|e: String| {
                warnings.push(format!("config: {label} [view] {e}"));
                SortKey::Natural
            }),
            None => {
                warnings.push(format!(
                    "config: {label} [view] sort must be a string (natural | name | mtime | size)"
                ));
                SortKey::Natural
            }
        },
    };
    let reverse = match view.get("sort_reverse") {
        None => false,
        Some(v) => v.as_bool().unwrap_or_else(|| {
            warnings.push(format!(
                "config: {label} [view] sort_reverse must be true or false"
            ));
            false
        }),
    };
    (sort, reverse)
}

/// Parse a command line given as an array of strings (`["wl-copy", "--type", "{mime}"]`): run
/// directly, never through a shell. Missing = `default`; empty, or anything but strings, warns and
/// yields `default`.
fn argv_from_toml(
    table: &toml::Table,
    section: &str,
    key: &str,
    default: &[&str],
    label: &str,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    let fallback = || default.iter().map(|s| s.to_string()).collect();
    let Some(v) = table
        .get(section)
        .and_then(|s| s.as_table())
        .and_then(|s| s.get(key))
    else {
        return fallback();
    };
    let parsed: Option<Vec<String>> = v
        .as_array()
        .and_then(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect());
    match parsed {
        Some(argv) if !argv.is_empty() && !argv[0].is_empty() => argv,
        _ => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be a non-empty array of strings like [\"{}\"] - using the built-in",
                default.join("\", \"")
            ));
            fallback()
        }
    }
}

/// Parse a `[section] key` that must be one of `choices`; missing = `default`, anything else warns
/// and yields `default`.
fn section_choice(
    table: &toml::Table,
    section: &str,
    key: &str,
    choices: &[&'static str],
    default: &'static str,
    label: &str,
    warnings: &mut Vec<String>,
) -> &'static str {
    let Some(v) = table
        .get(section)
        .and_then(|s| s.as_table())
        .and_then(|s| s.get(key))
    else {
        return default;
    };
    match v.as_str().and_then(|s| choices.iter().find(|c| **c == s)) {
        Some(c) => c,
        None => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be one of {} - using \"{default}\"",
                choices.join(" | ")
            ));
            default
        }
    }
}

/// Parse a boolean `[section] key` (`[cull] arm_on_start`, `[view] slideshow_loop`, `[mouse]
/// click_navigates`). A missing section / key yields `default`; a non-boolean value warns and yields
/// `default`.
fn section_bool(
    table: &toml::Table,
    section: &str,
    key: &str,
    default: bool,
    label: &str,
    warnings: &mut Vec<String>,
) -> bool {
    let Some(sect) = table.get(section).and_then(|v| v.as_table()) else {
        return default;
    };
    let Some(val) = sect.get(key) else {
        return default;
    };
    match val.as_bool() {
        Some(b) => b,
        None => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be true or false, using {default}"
            ));
            default
        }
    }
}

/// Parse `[perf] thumb_workers` (an integer in [`THUMB_WORKERS_RANGE`]) into a pool width. An unset key
/// yields [`DEFAULT_THUMB_WORKERS`]; an out-of-range or non-integer value warns and defaults.
fn perf_thumb_workers(table: &toml::Table, label: &str, warnings: &mut Vec<String>) -> usize {
    perf_integer(
        table,
        "thumb_workers",
        &THUMB_WORKERS_RANGE,
        DEFAULT_THUMB_WORKERS,
        label,
        warnings,
    )
}

/// Parse one integer key of `[perf]` within `range`. An unset key yields `default`; an out-of-range or
/// non-integer value warns and yields `default`.
fn perf_integer(
    table: &toml::Table,
    key: &str,
    range: &std::ops::RangeInclusive<i64>,
    default: usize,
    label: &str,
    warnings: &mut Vec<String>,
) -> usize {
    section_integer(table, "perf", key, range, default, label, warnings)
}

/// Parse one integer key of `[section]` within `range`. An unset section / key yields `default`; an
/// out-of-range or non-integer value warns and yields `default`.
fn section_integer(
    table: &toml::Table,
    section: &str,
    key: &str,
    range: &std::ops::RangeInclusive<i64>,
    default: usize,
    label: &str,
    warnings: &mut Vec<String>,
) -> usize {
    let Some(sect) = table.get(section).and_then(|v| v.as_table()) else {
        return default;
    };
    let Some(val) = sect.get(key) else {
        return default;
    };
    match val.as_integer() {
        Some(n) if range.contains(&n) => n as usize,
        Some(n) => {
            warnings.push(format!(
                "config: {label} [{section}] {key} {n} is out of {}..{}, using {default}",
                range.start(),
                range.end()
            ));
            default
        }
        None => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be an integer, using {default}"
            ));
            default
        }
    }
}

/// Parse the `[targets]` table (slots "1".."9" -> directory path; leading `~` expands to $HOME) into a
/// 9-slot array. Invalid slot names / non-string values warn and are skipped.
pub(crate) fn targets_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> [Option<PathBuf>; 9] {
    let mut targets = no_targets();
    let Some(tt) = table.get("targets").and_then(|v| v.as_table()) else {
        return targets;
    };
    for (slot, val) in tt {
        let n = match slot.parse::<u8>() {
            Ok(n) if (1..=9).contains(&n) => n as usize,
            _ => {
                warnings.push(format!(
                    "config: {label} [targets] slot '{slot}' is not 1..9, ignored"
                ));
                continue;
            }
        };
        match val.as_str() {
            Some(s) => targets[n - 1] = Some(expand_tilde(s)),
            None => warnings.push(format!(
                "config: {label} [targets] slot '{slot}' must be a string path"
            )),
        }
    }
    targets
}

/// Expand a leading `~/` or a bare `~` to `$HOME`; otherwise the path verbatim.
fn expand_tilde(s: &str) -> PathBuf {
    if let Some(rest) = s.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    } else if s == "~" {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    }
    PathBuf::from(s)
}

/// Overlay the `[keys.<mode>]` tables onto `keymap`. Entries apply in FILE order (the `toml` crate's
/// `preserve_order`), so when two spellings name the same key the later line wins - and warns. `label`
/// names the source in warnings. Returns non-fatal warnings.
fn apply_keys(keymap: &mut Keymap, table: &toml::Table, label: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Some(keys) = table.get("keys").and_then(|v| v.as_table()) {
        for (mode_name, mode_val) in keys {
            let mode = match mode_name.as_str() {
                "viewer" => Mode::Viewer,
                "grid" => Mode::Grid,
                "tree" => Mode::Tree,
                "compare" => Mode::Compare,
                "collage" => Mode::Collage,
                "video" => Mode::Video,
                "tiles" => Mode::Tiles,
                other => {
                    warnings.push(format!(
                        "config: {label} unknown mode '[keys.{other}]' ignored"
                    ));
                    continue;
                }
            };
            let Some(tbl) = mode_val.as_table() else {
                warnings.push(format!(
                    "config: {label} [keys.{mode_name}] must be a table"
                ));
                continue;
            };
            let mut entries = Vec::new();
            for (k, v) in tbl {
                match v.as_str() {
                    Some(cmd) => entries.push((k.clone(), cmd.to_string())),
                    None => warnings.push(format!(
                        "config: {label} [keys.{mode_name}] '{k}' must map to a string command"
                    )),
                }
            }
            warnings.extend(
                keymap
                    .apply_table(mode, &entries)
                    .into_iter()
                    .map(|w| format!("config: {label} {w}")),
            );
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::settings::VideoInfoField;
    use crate::config::tests::{all_on, scratch, table};
    use crate::config::theme::Palette;
    use crate::DEFAULT_CONFIG;

    #[test]
    fn template_reproduces_defaults() {
        // The shipped template with every setting on, applied to an empty keymap, must equal the
        // built-in defaults (no drift).
        let mut km = Keymap::default();
        let warnings = apply_keys(&mut km, &table(&all_on(DEFAULT_CONFIG)), "DEFAULT_CONFIG");
        assert!(
            warnings.is_empty(),
            "template has bad entries: {warnings:?}"
        );
        assert_eq!(km, Keymap::defaults());
    }

    #[test]
    fn template_parses_clean_to_the_builtin_defaults() {
        // The whole shipped template through the real parser: no warnings (no unknown keys, no typos), and
        // every setting equals the built-in default - the template's commented examples MATCH the code.
        let cfg = parse(DEFAULT_CONFIG, "DEFAULT_CONFIG");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.keymap, Keymap::defaults());
        assert!(cfg.targets.iter().all(|s| s.is_none()));
        assert_eq!(cfg.thumb_workers, DEFAULT_THUMB_WORKERS);
        assert!(!cfg.cull_arm_on_start);
        assert_eq!(
            cfg.cull_companions,
            crate::fileops::CompanionRule::builtin()
        );
        assert_eq!(cfg.cull_group_gap_s, DEFAULT_GROUP_GAP_S);
        assert!(cfg.files_watch);
        assert!(!parse("[files]\nwatch = false\n", "t").files_watch);
        // T-399 (D-380): on in a 0.x build, off from 1.0; either way a setting wins
        assert_eq!(cfg.log_events, env!("CARGO_PKG_VERSION_MAJOR") == "0");
        assert!(!parse("[log]\nevents = false\n", "t").log_events);
        assert!(parse("[log]\nevents = true\n", "t").log_events);
        // T-328: 0 .. a day; past that it warns and keeps 3
        assert_eq!(
            parse("[cull]\ngroup_gap_s = 10\n", "t").cull_group_gap_s,
            10
        );
        let long = parse("[cull]\ngroup_gap_s = 86401\n", "t");
        assert_eq!(long.cull_group_gap_s, DEFAULT_GROUP_GAP_S);
        assert_eq!(long.warnings.len(), 1, "{:?}", long.warnings);
        assert_eq!((cfg.sort, cfg.sort_reverse), (SortKey::Natural, false));
        assert!(!cfg.view_recursive);
        assert!(parse("[view]\nrecursive = true\n", "t").view_recursive);
        // D-146: Open folder walks subfolders unless the config says no; the command line's key
        // stays apart.
        assert!(cfg.open_folder_recursive);
        assert_eq!(cfg.video_at_end, VideoEnd::Next);
        assert!(cfg.video_hint_once);
        assert_eq!(cfg.video_tiles, crate::tiles::DEFAULT_TILES);
        assert_eq!(cfg.video_tiles_layout, crate::collage::Layout::Grid);
        assert_eq!(cfg.video_tile_sound, TileSound::Focused);
        let off = parse("[view]\nopen_folder_recursive = false\n", "t");
        assert!(!off.open_folder_recursive && !off.view_recursive);
        // D-148: the Open folder guard, 0 = off; a negative limit warns and keeps the default.
        assert_eq!(cfg.open_folder_limit, DEFAULT_OPEN_FOLDER_LIMIT);
        assert_eq!(
            parse("[advanced]\nopen_folder_limit = 0\n", "t").open_folder_limit,
            0
        );
        assert!(cfg.jpeg_scaled_first_paint);
        assert!(
            !parse("[advanced]\njpeg_scaled_first_paint = false\n", "t").jpeg_scaled_first_paint
        );
        let neg = parse("[advanced]\nopen_folder_limit = -1\n", "t");
        assert_eq!(neg.open_folder_limit, DEFAULT_OPEN_FOLDER_LIMIT);
        assert!(
            neg.warnings.iter().any(|w| w.contains("open_folder_limit")),
            "{:?}",
            neg.warnings
        );
        assert!((cfg.slideshow_secs - DEFAULT_SLIDESHOW_SECS).abs() < 1e-6);
        assert!(cfg.slideshow_loop);
        assert_eq!(cfg.info_fields, default_info_fields());
        assert!(cfg.mouse_click_navigates);
        assert!(cfg.tree_counts && !cfg.tree_show_hidden && !cfg.tree_open_on_start);
        assert_eq!(cfg.tree_width, DEFAULT_TREE_WIDTH);
        assert_eq!(cfg.tree_recent, DEFAULT_TREE_RECENT);
        assert!(cfg.edit_rotate_keeps_mtime && cfg.edit_jpeg_lossy_fallback);
        assert_eq!(
            cfg.edit_jpeg_fallback_quality,
            crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY
        );
        assert_eq!(cfg.palette, Palette::default());
    }

    #[test]
    fn companion_exts_parse_drop_images_and_off_wins() {
        use crate::fileops::CompanionRule;
        let cfg = parse(
            "[cull]\ncompanion_exts = [\"json\", \".XMP\", \"png\", 3]\n",
            "t",
        );
        assert_eq!(
            cfg.cull_companions,
            CompanionRule::new(["json".to_string(), "xmp".to_string()])
        );
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
        assert!(
            cfg.warnings[0].contains("'png' is an image type"),
            "{:?}",
            cfg.warnings
        );
        let cfg = parse(
            "[cull]\ncompanions = false\ncompanion_exts = [\"json\"]\n",
            "t",
        );
        assert!(cfg.cull_companions.is_off());
    }

    #[test]
    fn clipboard_commands_parse_and_fall_back() {
        let cfg = parse("", "t");
        assert_eq!(cfg.clipboard_image, ["wl-copy", "--type", "{mime}"]);
        assert_eq!(cfg.clipboard_text, ["wl-copy"]);
        let cfg = parse(
            "[clipboard]\nimage_command = [\"xclip\", \"-selection\", \"clipboard\", \"-t\", \"{mime}\"]\ntext_command = []\n",
            "t",
        );
        assert_eq!(cfg.clipboard_image[0], "xclip");
        assert_eq!(cfg.clipboard_text, ["wl-copy"]);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn i_shows_the_full_panel_unless_told() {
        let shows = |t: &str| parse(t, "t").info_shows;
        assert_eq!(shows(""), InfoShows::Full);
        assert_eq!(shows("[info]\nshows = \"short\"\n"), InfoShows::Short);
        assert_eq!(shows("[info]\nshows = \"both\"\n"), InfoShows::Both);
    }

    #[test]
    fn the_strip_has_a_height_and_a_single_video_blik_s_controls() {
        let cfg = parse("", "t");
        assert_eq!(
            (cfg.view_strip_height, cfg.video_single_ui),
            (32, SingleUi::Blik)
        );
        assert!(!cfg.video_single_ui_named);
        let cfg = parse(
            "[view]\nstrip_height = 64\n[video]\nsingle_ui = \"uosc\"\n",
            "t",
        );
        assert_eq!(
            (cfg.view_strip_height, cfg.video_single_ui),
            (64, SingleUi::Uosc)
        );
        assert!(cfg.video_single_ui_named && cfg.warnings.is_empty());
        let cfg = parse("[view]\nstrip_height = 20\n", "t");
        assert_eq!((cfg.view_strip_height, cfg.warnings.len()), (32, 1));
    }

    #[test]
    fn fullscreen_fit_parses_the_five_modes() {
        use crate::view::ScaleMode;
        assert_eq!(parse("", "t").view_fullscreen_fit, ScaleMode::Fit);
        assert!(parse("", "t").view_strip_detect);
        let cfg = parse("[view]\nstrip_detect = false\n", "t");
        assert!(!cfg.view_strip_detect && cfg.warnings.is_empty());
        let cfg = parse("[view]\nfullscreen_fit = \"actual\"\n", "t");
        assert_eq!(cfg.view_fullscreen_fit, ScaleMode::Actual);
        let cfg = parse("[view]\nfullscreen_fit = \"huge\"\n", "t");
        assert_eq!(
            (cfg.view_fullscreen_fit, cfg.warnings.len()),
            (ScaleMode::Fit, 1)
        );
    }

    #[test]
    fn view_transparency_is_checker_unless_background() {
        assert!(parse("", "t").view_checker);
        let cfg = parse("[view]\ntransparency = \"background\"\n", "t");
        assert!(!cfg.view_checker && cfg.warnings.is_empty());
        let cfg = parse("[view]\ntransparency = \"plaid\"\n", "t");
        assert!(cfg.view_checker);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn crop_aspect_ratios_parse_skip_bad_and_allow_empty() {
        let cfg = parse("", "t");
        assert_eq!(cfg.edit_crop_aspects, DEFAULT_CROP_ASPECTS.to_vec());
        let cfg = parse(
            "[edit]\ncrop_aspect_ratios = [\"5:4\", \" 2 : 1 \", \"0:3\", \"wide\", 7]\n",
            "t",
        );
        assert_eq!(cfg.edit_crop_aspects, vec![(5, 4), (2, 1)]);
        assert!(cfg.edit_crop_thirds);
        assert!(!parse("[edit]\ncrop_thirds = false\n", "t").edit_crop_thirds);
        assert_eq!(cfg.warnings.len(), 3, "{:?}", cfg.warnings);
        let cfg = parse("[edit]\ncrop_aspect_ratios = []\n", "t");
        assert!(cfg.edit_crop_aspects.is_empty());
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[edit]\ncrop_aspect_ratios = \"3:2\"\n", "t");
        assert_eq!(cfg.edit_crop_aspects, DEFAULT_CROP_ASPECTS.to_vec());
        assert_eq!(cfg.warnings.len(), 1);
    }

    #[test]
    fn organize_patterns_parse_and_refuse_escapes() {
        let cfg = parse("", "t");
        assert_eq!(cfg.organize_rename_pattern, "%Y%m%d_%H%M%S_{name}");
        assert_eq!(cfg.organize_folder_pattern, "%Y/%Y-%m-%d");
        let cfg = parse(
            "[organize]\nrename_pattern = \"%Y-%m-%d {name}\"\nfolder_pattern = \"%Y/%m\"\n",
            "t",
        );
        assert_eq!(cfg.organize_rename_pattern, "%Y-%m-%d {name}");
        assert_eq!(cfg.organize_folder_pattern, "%Y/%m");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse(
            "[organize]\nrename_pattern = \"%Y/{name}\"\nfolder_pattern = \"../%Y\"\n",
            "t",
        );
        assert_eq!(cfg.organize_rename_pattern, "%Y%m%d_%H%M%S_{name}");
        assert_eq!(cfg.organize_folder_pattern, "%Y/%Y-%m-%d");
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
    }

    #[test]
    fn batch_table_parses_and_warns() {
        let cfg = parse("", "t");
        assert_eq!(cfg.batch, BatchConfig::default());
        assert_eq!(cfg.batch.shrink_size, 2048);
        assert_eq!(cfg.batch.jpeg_quality, 85);
        assert_eq!(cfg.batch.webp_quality, 80);
        let cfg = parse(
            "[batch]\nshrink_size = 1920\njpeg_quality = 90\nmetadata = \"none\"\njobs = 2\nexport_dir = \"web\"\nwebp_quality = 70\n",
            "t",
        );
        assert_eq!(cfg.batch.shrink_size, 1920);
        assert_eq!(cfg.batch.jpeg_quality, 90);
        assert!(!cfg.batch.metadata);
        assert_eq!(cfg.batch.jobs, 2);
        assert_eq!(cfg.batch.export_dir, "web");
        assert_eq!(cfg.batch.webp_quality, 70);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse(
            "[batch]\navif_speed = 11\nmetadata = \"gps\"\nquality = 3\n",
            "t",
        );
        assert_eq!(cfg.batch.avif_speed, 6);
        assert!(cfg.batch.metadata);
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
        assert_eq!(
            cfg.errors,
            vec!["config: t:4: [batch] quality is not a blik setting"]
        );
    }

    #[test]
    fn undo_depth_parses_and_warns() {
        assert_eq!(parse("", "t").undo_depth, 100);
        let cfg = parse("[undo]\ndepth = 7\n", "t");
        assert_eq!(cfg.undo_depth, 7);
        let cfg = parse("[undo]\ndepth = 0\n", "t");
        assert_eq!(cfg.undo_depth, 100);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn collage_and_slideshow_settings_parse_and_warn() {
        use crate::collage::Layout;
        use crate::slideshow::Progress;
        let cfg = parse("", "t");
        assert_eq!(cfg.collage, CollageConfig::default());
        assert_eq!(cfg.slideshow, SlideshowConfig::default());
        let cfg = parse(
            "[collage]\ncount = 9\nlayouts = [\"masonry\", \"grid\"]\nslideshow = \"rolling\"\n\
             [view]\nslideshow_order = \"shuffle\"\nslideshow_transition = \"fade\"\n\
             slideshow_fade_ms = 1000\nslideshow_step = 1\nslideshow_progress = \"always\"\n\
             slideshow_progress_px = 4\nslideshow_progress_color = \"255,0,0\"\n\
             slideshow_hover_pause = true\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.collage.count, 9);
        assert_eq!(cfg.collage.layouts, vec![Layout::Masonry, Layout::Grid]);
        assert!(cfg.collage.rolling);
        let s = &cfg.slideshow;
        assert!(s.shuffle && s.hover_pause);
        assert_eq!(s.fade_ms, Some(1000));
        assert_eq!(s.step, 1.0);
        assert_eq!(s.progress, Progress::Always);
        assert_eq!(s.progress_px, 4.0);
        assert_eq!(s.progress_color, Some([255, 0, 0]));
        // fade_ms alone does not turn the fade on
        assert_eq!(
            parse("[view]\nslideshow_fade_ms = 900\n", "t")
                .slideshow
                .fade_ms,
            None
        );
        let cfg = parse(
            "[collage]\ncount = 0\nlayouts = [\"mosaic\"]\n[view]\nslideshow_progress = \"often\"\n\
             slideshow_step = 0\nslideshow_progress_color = \"red\"\n",
            "t",
        );
        assert_eq!(cfg.collage, CollageConfig::default());
        assert_eq!(cfg.slideshow, SlideshowConfig::default());
        assert_eq!(cfg.warnings.len(), 6, "{:?}", cfg.warnings);
    }

    #[test]
    fn ui_chrome_parses_strictly() {
        // D-149: keyboard first - the picker's path line is ready unless the config says no.
        assert!(parse("", "t").ui_picker_path_line);
        assert!(!parse("[ui]\npicker_path_line = false\n", "t").ui_picker_path_line);
        // D-150: alerts are amber unless `[colors] alert` says otherwise.
        assert_eq!(parse("", "t").palette.alert, [0xff, 0xb0, 0x00]);
        assert_eq!(
            parse("[colors]\nalert = \"#ff5c5c\"\n", "t").palette.alert,
            [0xff, 0x5c, 0x5c]
        );
        assert_eq!(parse("", "t").ui_chrome, crate::chrome::Chrome::Minimal);
        let cfg = parse("[ui]\nchrome = \"toolbar\"\n", "t");
        assert_eq!(cfg.ui_chrome, crate::chrome::Chrome::Toolbar);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        // an unknown value warns and runs minimal; an unknown key warns
        let cfg = parse("[ui]\nchrome = \"bars\"\ntheme = \"x\"\n", "t");
        assert_eq!(cfg.ui_chrome, crate::chrome::Chrome::Minimal);
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
    }

    #[test]
    fn plugins_ipc_and_the_auto_socket_parse_and_warn() {
        let cfg = parse("", "t");
        assert!(cfg.plugins_ipc && !cfg.ipc_server_auto);
        let cfg = parse("[plugins]\nipc = false\n[ipc]\nserver = \"auto\"\n", "t");
        assert!(!cfg.plugins_ipc && cfg.ipc_server_auto);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[ipc]\nserver = \"on\"\nsocket = \"x\"\n", "t");
        assert!(!cfg.ipc_server_auto);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
        assert_eq!(
            cfg.errors,
            vec!["config: t:3: [ipc] socket is not a blik setting"]
        );
    }

    #[test]
    fn plugins_wasm_and_histogram_parse() {
        let cfg = parse("", "t");
        assert!(cfg.plugins_wasm && cfg.plugins_histogram && cfg.plugins_shake && cfg.plugins_tilt);
        assert!(
            cfg.plugins_phone
                && cfg.plugins_genre
                && cfg.plugins_colours
                && cfg.plugins_screenshot
                && cfg.plugins_xmp
        );
        assert!(
            cfg.plugins_lut && cfg.plugins_peaking && cfg.plugins_assess && cfg.plugins_brisque
        );
        let cfg = parse(
            "[plugins]\nwasm = false\nhistogram = false\nshake = false\ntilt = false\nphone = false\n\
             genre = false\n\
             colours = false\nscreenshot = false\nxmp = false\nlut = false\npeaking = false\n\
             assess = false\nbrisque = false\nvideo = false\n",
            "t",
        );
        assert!(!cfg.plugins_wasm && !cfg.plugins_histogram && !cfg.plugins_video);
        assert!(
            !cfg.plugins_shake
                && !cfg.plugins_tilt
                && !cfg.plugins_phone
                && !cfg.plugins_colours
                && !cfg.plugins_genre
        );
        assert!(!cfg.plugins_screenshot && !cfg.plugins_xmp && !cfg.plugins_lut);
        assert!(!cfg.plugins_peaking && !cfg.plugins_assess && !cfg.plugins_brisque);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[plugins]\nhistogram = 3\n", "t");
        assert!(cfg.plugins_histogram);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn plugins_http_and_the_url_cap_parse_and_warn() {
        let cfg = parse("", "t");
        assert!(cfg.plugins_http);
        assert_eq!(cfg.http_max_mb, 200);
        let cfg = parse("[plugins]\nhttp = false\n[http]\nmax_mb = 50\n", "t");
        assert!(!cfg.plugins_http);
        assert_eq!(cfg.http_max_mb, 50);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[plugins]\nhttps = false\n[http]\nmax_mb = 0\n", "t");
        assert!(cfg.plugins_http);
        assert_eq!(cfg.http_max_mb, 200);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
        assert_eq!(
            cfg.errors,
            vec!["config: t:2: [plugins] https is not a blik setting"]
        );
    }

    #[test]
    fn edit_undo_keys_parse_and_warn() {
        use crate::edit_undo::UndoMode;
        let cfg = parse("", "t");
        assert_eq!(cfg.edit_undo, UndoMode::Trash);
        assert_eq!(cfg.edit_undo_memory_mb, 512);
        let cfg = parse("[edit]\nundo = \"memory\"\nundo_memory_mb = 64\n", "t");
        assert_eq!(cfg.edit_undo, UndoMode::Memory);
        assert_eq!(cfg.edit_undo_memory_mb, 64);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[edit]\nundo = \"bin\"\nundo_memory_mb = 0\n", "t");
        assert_eq!(cfg.edit_undo, UndoMode::Trash);
        assert_eq!(cfg.edit_undo_memory_mb, 512);
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
        assert!(
            cfg.warnings[0].contains("trash | memory | off"),
            "{:?}",
            cfg.warnings
        );
    }

    #[test]
    fn edit_section_parses_and_clamps() {
        let cfg = parse(
            "[edit]\njpeg_lossy_fallback = false\njpeg_fallback_quality = 80\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert!(!cfg.edit_jpeg_lossy_fallback);
        assert_eq!(cfg.edit_jpeg_fallback_quality, 80);
        // Out-of-range quality warns and falls back to the default.
        let cfg = parse("[edit]\njpeg_fallback_quality = 0\n", "t");
        assert_eq!(
            cfg.edit_jpeg_fallback_quality,
            crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY
        );
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn sheet_table_parses_and_warns_on_bad_values() {
        let cfg = parse(
            "[sheet]\ntheme = \"dark\"\nbackground = \"230,230,230\"\nink = \"#ffffff\"\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(
            cfg.sheet,
            SheetConfig {
                theme: Some("dark".into()),
                background: Some([230; 3]),
                ink: Some([255; 3]),
            }
        );
        let bad = parse(
            "[sheet]\ntheme = \"explorer\"\nbackground = \"300,0,0\"\nborder = 1\n",
            "t",
        );
        assert_eq!(bad.sheet, SheetConfig::default());
        assert_eq!(bad.warnings.len(), 2, "{:?}", bad.warnings);
        assert_eq!(
            bad.errors,
            vec!["config: t:4: [sheet] border is not a blik setting"]
        );
        // the colours: a flag over the table, the table over the theme's own
        let t = cfg.sheet.resolve(Some("print"), None, Some([1, 2, 3]));
        let print = crate::sheet::Theme::preset("print").unwrap();
        assert_eq!(t.background, [230; 3]);
        assert_eq!(t.ink, [1, 2, 3]);
        assert_eq!(t.frame, print.frame);
        assert_eq!(
            SheetConfig::default().resolve(None, None, None),
            crate::sheet::Theme::preset(crate::sheet::THEMES[0]).unwrap()
        );
    }

    #[test]
    fn session_section_defaults_parses_and_warns() {
        let cfg = parse("", "t");
        assert!(cfg.session_resume);
        assert_eq!(cfg.session_remember, DEFAULT_SESSION_REMEMBER);
        let cfg = parse("[session]\nresume = false\nremember = 7\n", "t");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!((cfg.session_resume, cfg.session_remember), (false, 7));
        let cfg = parse("[session]\nremember = 0\nresum = true\n", "t");
        assert_eq!(cfg.warnings.len(), 1, "out of range: {:?}", cfg.warnings);
        assert_eq!(
            cfg.errors,
            vec!["config: t:3: [session] resum is not a blik setting"]
        );
        assert_eq!(cfg.session_remember, DEFAULT_SESSION_REMEMBER);
    }

    #[test]
    fn tree_section_parses_and_clamps() {
        let cfg = parse(
            "[tree]\ncounts = false\nwidth = 420\nrecent = 0\nopen_on_start = true\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert!(!cfg.tree_counts && cfg.tree_open_on_start);
        assert_eq!((cfg.tree_width, cfg.tree_recent), (420, 0));
        let cfg = parse(
            "[tree]\nwidth = 10\nrecent = \"many\"\nshow_hidden = 1\n",
            "t",
        );
        assert_eq!(cfg.warnings.len(), 3, "{:?}", cfg.warnings);
        assert_eq!(
            (cfg.tree_width, cfg.tree_recent),
            (DEFAULT_TREE_WIDTH, DEFAULT_TREE_RECENT)
        );
        assert!(!cfg.tree_show_hidden);
        let cfg = parse(
            "[keys.tree]\nj = \"tree_down\"\nx = \"set_target_4\"\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(
            cfg.keymap
                .lookup(Mode::Tree, &crate::KeyChord::plain(crate::Key::Char('x'))),
            Some(crate::Command::SetTarget(4))
        );
    }

    #[test]
    fn targets_parse_slots_and_expand_tilde() {
        let mut warnings = Vec::new();
        let text = "[targets]\n1 = \"/abs/keep\"\n3 = \"~/pics/print\"\n0 = \"/bad/slot\"\n";
        let t = targets_from_toml(&table(text), "test", &mut warnings);
        assert_eq!(t[0], Some(PathBuf::from("/abs/keep")));
        let expected3 = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("pics/print"))
            .unwrap_or_else(|| PathBuf::from("~/pics/print"));
        assert_eq!(t[2], Some(expected3), "slot 3 -> index 2, tilde expanded");
        assert!(t[1].is_none(), "slot 2 unset");
        assert!(
            warnings.iter().any(|w| w.contains("slot '0'")),
            "slot 0 is out of range and warns"
        );
    }

    #[test]
    fn perf_cache_mb_parses_defaults_and_clamps() {
        let mut w = Vec::new();
        let get = |text: &str, w: &mut Vec<String>| {
            perf_integer(
                &table(text),
                "cache_mb",
                &CACHE_MB_RANGE,
                DEFAULT_CACHE_MB,
                "t",
                w,
            )
        };
        assert_eq!(get("[perf]\ncache_mb = 1024\n", &mut w), 1024);
        assert_eq!(get("[perf]\nthumb_workers = 2\n", &mut w), DEFAULT_CACHE_MB);
        assert!(w.is_empty());
        assert_eq!(get("[perf]\ncache_mb = 8\n", &mut w), DEFAULT_CACHE_MB);
        assert_eq!(get("[perf]\ncache_mb = 1e9\n", &mut w), DEFAULT_CACHE_MB);
        assert_eq!(w.len(), 2, "out of range + non-integer each warn once");
        assert!(w[0].contains("cache_mb 8 is out of 32..4096"), "{}", w[0]);
        // parse() wires it up + the key is known (no typo warning)
        let cfg = parse("[perf]\ncache_mb = 512\n", "t");
        assert_eq!(cfg.cache_mb, 512);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
    }

    #[test]
    fn perf_decode_max_mb_parses_defaults_and_falls_back() {
        assert_eq!(parse("", "t").decode_max_mb, DEFAULT_DECODE_MAX_MB);
        let cfg = parse("[perf]\ndecode_max_mb = 8192\n", "t");
        assert_eq!(cfg.decode_max_mb, 8192);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let low = parse("[perf]\ndecode_max_mb = 100\n", "t");
        assert_eq!(low.decode_max_mb, DEFAULT_DECODE_MAX_MB);
        assert!(
            low.warnings[0].contains("decode_max_mb 100 is out of 256..65536"),
            "{:?}",
            low.warnings
        );
    }

    #[test]
    fn perf_thumb_workers_parses_defaults_and_clamps() {
        let mut w = Vec::new();
        // a valid value is taken verbatim
        assert_eq!(
            perf_thumb_workers(&table("[perf]\nthumb_workers = 14\n"), "t", &mut w),
            14
        );
        assert!(w.is_empty());
        // unset -> default, no warning
        assert_eq!(
            perf_thumb_workers(&table("[keys.viewer]\nq = \"quit\"\n"), "t", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert!(w.is_empty());
        // out of range / non-integer -> default, with a warning each
        assert_eq!(
            perf_thumb_workers(&table("[perf]\nthumb_workers = 0\n"), "t", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert_eq!(
            perf_thumb_workers(&table("[perf]\nthumb_workers = 999\n"), "t", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert_eq!(
            perf_thumb_workers(&table("[perf]\nthumb_workers = \"lots\"\n"), "t", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert_eq!(w.len(), 3, "each invalid value warns once");
    }

    #[test]
    fn perf_thumb_cache_defaults_off_and_turns_on() {
        assert!(!parse("", "t").perf_thumb_cache);
        assert!(parse("[perf]\nthumb_cache = true\n", "t").perf_thumb_cache);
        let bad = parse("[perf]\nthumb_cache = \"yes\"\n", "t");
        assert!(!bad.perf_thumb_cache, "a bad value keeps the default");
        assert_eq!(bad.warnings.len(), 1, "{:?}", bad.warnings);
    }

    #[test]
    fn perf_gpu_defaults_on_and_turns_off() {
        assert!(parse("", "t").perf_gpu);
        assert!(!parse("[perf]\ngpu = false\n", "t").perf_gpu);
        let bad = parse("[perf]\ngpu = \"no\"\n", "t");
        assert!(bad.perf_gpu, "a bad value keeps the default");
        assert_eq!(bad.warnings.len(), 1, "{:?}", bad.warnings);
    }

    #[test]
    fn grid_names_their_format_and_the_line() {
        let c = parse("", "t");
        assert_eq!((c.grid_names, c.grid_line), (false, true));
        assert_eq!(c.grid_name_format, crate::cell_name::Format::default());
        let c = parse(
            "[grid]\nnames = true\nline = false\nname_format = \"{name} {dims}\"\n",
            "t",
        );
        assert!(c.grid_names && !c.grid_line && c.warnings.is_empty());
        assert!(c.grid_name_format.reads_files());
        let c = parse("[grid]\nname_format = \"$name\"\n", "t");
        assert_eq!(c.grid_name_format, crate::cell_name::Format::default());
        assert!(
            c.warnings.len() == 1 && c.warnings[0].contains("[grid] name_format"),
            "{:?}",
            c.warnings
        );
    }

    #[test]
    fn bursts_have_a_line_unless_the_config_says_otherwise() {
        use crate::burst::Show;
        let c = parse("", "t");
        assert_eq!((c.grid_bursts, c.grid_burst_gap_s), (Show::Line, 1));
        let c = parse("[grid]\nbursts = \"folded\"\nburst_gap_s = 0\n", "t");
        assert_eq!((c.grid_bursts, c.grid_burst_gap_s), (Show::Folded, 0));
        assert_eq!(
            parse("[grid]\nbursts = \"off\"\n", "t").grid_bursts,
            Show::Off
        );
        let bad = parse("[grid]\nbursts = \"on\"\nburst_gap_s = 11\n", "t");
        assert_eq!((bad.grid_bursts, bad.grid_burst_gap_s), (Show::Line, 1));
        assert_eq!(bad.warnings.len(), 2, "{:?}", bad.warnings);
    }

    #[test]
    fn the_tree_starts_at_the_places_the_root_or_the_folder() {
        use crate::tree::Start;
        let c = parse("", "t");
        assert_eq!((c.tree_start, c.tree_count_below), (Start::Places, false));
        for (v, start) in [
            ("places", Start::Places),
            ("root", Start::Root),
            ("folder", Start::Folder),
        ] {
            let c = parse(
                &format!("[tree]\nstart = \"{v}\"\ncount_below = true\n"),
                "t",
            );
            assert_eq!((c.tree_start, c.warnings.len()), (start, 0), "{v}");
            assert!(c.tree_count_below);
        }
        let c = parse("[tree]\nstart = \"home\"\n", "t");
        assert_eq!((c.tree_start, c.warnings.len()), (Start::Places, 1));
    }

    #[test]
    fn grid_shape_is_the_folders_or_rows() {
        assert!(!parse("", "t").grid_rows);
        for (v, rows) in [("folder", false), ("rows", true)] {
            let c = parse(&format!("[grid]\nshape = \"{v}\"\n"), "t");
            assert_eq!((c.grid_rows, c.warnings.len()), (rows, 0), "{v}");
        }
        let c = parse("[grid]\nshape = \"square\"\n", "t");
        assert!(!c.grid_rows && c.warnings.len() == 1, "{:?}", c.warnings);
    }

    #[test]
    fn grid_cell_holds_its_range_and_names_the_line() {
        assert_eq!(parse("", "t").grid_cell, DEFAULT_GRID_CELL);
        for n in [96, 200, 512] {
            let c = parse(&format!("[grid]\ncell = {n}\n"), "t");
            assert_eq!((c.grid_cell, c.warnings.len()), (n, 0), "{n}");
        }
        for bad in ["95", "513", "\"big\""] {
            let c = parse(&format!("[grid]\ncell = {bad}\n"), "t");
            assert_eq!(c.grid_cell, DEFAULT_GRID_CELL, "{bad}");
            assert_eq!(c.warnings.len(), 1, "{bad}: {:?}", c.warnings);
            assert!(c.warnings[0].contains("[grid] cell"), "{:?}", c.warnings);
        }
    }

    #[test]
    fn grid_video_slideshow_parses_defaults_and_warns() {
        let mut w = Vec::new();
        let get = |text: &str, w: &mut Vec<String>| grid_slideshow_from_toml(&table(text), "t", w);
        assert_eq!(get("", &mut w), GridSlideshow::Selected);
        for (v, want) in [
            ("selected", GridSlideshow::Selected),
            ("Hover", GridSlideshow::Hover),
            ("both", GridSlideshow::Both),
            ("off", GridSlideshow::Off),
        ] {
            let text = format!("[grid]\nvideo_slideshow = \"{v}\"\n");
            assert_eq!(get(&text, &mut w), want, "{v}");
        }
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(
            get("[grid]\nvideo_slideshow = \"always\"\n", &mut w),
            GridSlideshow::Selected
        );
        assert_eq!(
            get("[grid]\nvideo_slideshow = true\n", &mut w),
            GridSlideshow::Selected
        );
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(
            w[0].contains("'always'") && w[0].contains("using selected"),
            "{w:?}"
        );
        // which cells flip per value
        assert!(GridSlideshow::Selected.selected() && !GridSlideshow::Selected.hover());
        assert!(!GridSlideshow::Hover.selected() && GridSlideshow::Hover.hover());
        assert!(GridSlideshow::Both.selected() && GridSlideshow::Both.hover());
        assert!(!GridSlideshow::Off.selected() && !GridSlideshow::Off.hover());
        // the whole parse: a known table and key, no unknown-key warning
        let cfg = parse("[grid]\nvideo_slideshow = \"off\"\n", "t");
        assert_eq!(cfg.grid_video_slideshow, GridSlideshow::Off);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
    }

    #[test]
    fn video_tiles_keys_parse_and_warn() {
        let cfg = parse(
            "[video]\ntiles = 4\ntiles_layout = \"grid\"\ntile_sound = \"all\"\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.video_tiles, 4);
        assert_eq!(cfg.video_tile_sound, TileSound::All);
        // T-271 (D-313): the pointer focuses a tile by default; "click" keeps the click only
        assert_eq!(cfg.video_tile_focus, TileFocus::Pointer);
        let click = parse("[video]\ntile_focus = \"click\"\n", "t");
        assert!(click.video_tile_focus == TileFocus::Click && click.warnings.is_empty());
        let odd = parse("[video]\ntile_focus = \"hover\"\n", "t");
        assert!(odd.video_tile_focus == TileFocus::Pointer && odd.warnings.len() == 1);
        // T-344 (D-336): the outline stays by default; seconds hide it; a negative or a word warns
        assert_eq!(cfg.video_tile_outline_secs, 0.0);
        let secs = parse("[video]\ntile_outline_secs = 3\n", "t");
        assert!(secs.video_tile_outline_secs == 3.0 && secs.warnings.is_empty());
        let half = parse("[video]\ntile_outline_secs = 0.5\n", "t");
        assert!(half.video_tile_outline_secs == 0.5 && half.warnings.is_empty());
        // T-364 (D-358): the bar at the bottom by default; each edge and off by name; a stray word warns
        assert_eq!(cfg.video_tiles_bar, TilesBar::Bottom);
        for (name, want) in TilesBar::NAMES.iter().zip([
            TilesBar::Bottom,
            TilesBar::Top,
            TilesBar::Left,
            TilesBar::Right,
            TilesBar::Off,
        ]) {
            let c = parse(&format!("[video]\ntiles_bar = \"{name}\"\n"), "t");
            assert!(c.video_tiles_bar == want && c.warnings.is_empty(), "{name}");
        }
        let odd = parse("[video]\ntiles_bar = \"middle\"\n", "t");
        assert!(odd.video_tiles_bar == TilesBar::Bottom && odd.warnings.len() == 1);
        // T-477: tile_ui left; a config that still has it starts, and hears what a tile has instead
        for name in ["uosc", "blik"] {
            let c = parse(&format!("[video]\ntile_ui = \"{name}\"\n"), "t");
            assert!(c.errors.is_empty() && c.warnings.len() == 1, "{name}");
            assert!(
                c.warnings[0].contains("blik's own strip"),
                "{:?}",
                c.warnings
            );
        }
        for odd in ["-1", "\"soon\""] {
            let bad = parse(&format!("[video]\ntile_outline_secs = {odd}\n"), "t");
            assert!(
                bad.video_tile_outline_secs == 0.0 && bad.warnings.len() == 1,
                "{odd}: {:?}",
                bad.warnings
            );
        }
        assert!(cfg.video_tile_fill_pause);
        let play = parse("[video]\ntile_fill = \"play\"\n", "t");
        assert!(!play.video_tile_fill_pause && play.warnings.is_empty());
        // T-217 (D-296): clip screens' framedrop, "no" by default, mpv's "vo" when asked
        assert_eq!(cfg.video_clip_framedrop, "no");
        let vo = parse("[video]\nclip_framedrop = \"vo\"\n", "t");
        assert!(vo.video_clip_framedrop == "vo" && vo.warnings.is_empty());
        let bad = parse("[video]\nclip_framedrop = \"decoder\"\n", "t");
        assert!(bad.video_clip_framedrop == "no" && !bad.warnings.is_empty());
        // T-266 (D-308): the frame ring's budget, 512 MiB by default, 0 off, larger allowed
        assert_eq!(cfg.video_clip_back_frames_mib, 512);
        for (text, want, warns) in [
            ("0", 0, false),
            ("4096", 4096, false),
            ("-1", 512, true),
            ("\"lots\"", 512, true),
            ("2000000", 512, true),
        ] {
            let c = parse(&format!("[video]\nclip_back_frames_mib = {text}\n"), "t");
            assert_eq!(c.video_clip_back_frames_mib, want, "{text}");
            assert_eq!(!c.warnings.is_empty(), warns, "{text}: {:?}", c.warnings);
        }
        // T-170's two (D-229)
        for (name, kind) in [
            ("centre", crate::collage::Layout::Centre),
            ("best", crate::collage::Layout::Best),
        ] {
            let cfg = parse(&format!("[video]\ntiles_layout = \"{name}\"\n"), "t");
            assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
            assert_eq!(cfg.video_tiles_layout, kind);
        }
        // out of 1 ..= 99 (T-416), a picture collage layout, a wrong sound: each warns, defaults kept
        let bad = parse(
            "[video]\ntiles = 100\ntiles_layout = \"masonry\"\ntile_sound = \"one\"\n",
            "t",
        );
        assert_eq!(bad.warnings.len(), 3, "{:?}", bad.warnings);
        assert_eq!(bad.video_tiles, crate::tiles::DEFAULT_TILES);
        assert_eq!(bad.video_tiles_layout, crate::collage::Layout::Grid);
        assert_eq!(bad.video_tile_sound, TileSound::Focused);
        assert_eq!(parse("[video]\ntiles = 0\n", "t").warnings.len(), 1);
        // the picture collage keeps its four: a tile layout there warns and is left out
        let pics = parse("[collage]\nlayouts = [\"centre\", \"grid\"]\n", "t");
        assert_eq!(pics.collage.layouts, vec![crate::collage::Layout::Grid]);
        assert_eq!(pics.warnings.len(), 1, "{:?}", pics.warnings);
    }

    #[test]
    fn tile_sound_names_round_trip_and_refuse_others() {
        // `--tile-sound` (T-176, D-230) and `[video] tile_sound` take the same two words
        assert_eq!(TileSound::from_name("all"), Some(TileSound::All));
        assert_eq!(TileSound::from_name("focused"), Some(TileSound::Focused));
        for bad in ["All", "one", "", "mute"] {
            assert_eq!(TileSound::from_name(bad), None, "{bad}");
        }
        assert!(TileSound::NAMES
            .iter()
            .all(|n| TileSound::from_name(n).is_some()));
    }

    #[test]
    fn video_at_end_parses_defaults_and_warns() {
        let mut w = Vec::new();
        let get = |text: &str, w: &mut Vec<String>| video_at_end_from_toml(&table(text), "t", w);
        assert_eq!(get("", &mut w), VideoEnd::Next);
        assert_eq!(get("[video]\nat_end = \"stay\"\n", &mut w), VideoEnd::Stay);
        assert_eq!(get("[video]\nat_end = \"Next\"\n", &mut w), VideoEnd::Next);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(get("[video]\nat_end = \"loop\"\n", &mut w), VideoEnd::Next);
        assert_eq!(get("[video]\nat_end = 1\n", &mut w), VideoEnd::Next);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w[0].contains("next | stay"), "{w:?}");
        assert_eq!(
            parse("[video]\nfoo = 1\n", "t").errors,
            vec!["config: t:2: [video] foo is not a blik setting"]
        );
    }

    #[test]
    fn video_hint_parses_defaults_and_warns() {
        assert!(parse("", "t").video_hint_once);
        let help = parse("[video]\nhint = \"help\"\n", "t");
        assert!(!help.video_hint_once);
        assert!(help.warnings.is_empty(), "{:?}", help.warnings);
        for bad in ["[video]\nhint = \"off\"\n", "[video]\nhint = true\n"] {
            let c = parse(bad, "t");
            assert!(c.video_hint_once, "{bad}");
            assert!(
                c.warnings
                    .iter()
                    .any(|x| x.contains("hint must be one of once | help")),
                "{bad}: {:?}",
                c.warnings
            );
        }
    }

    #[test]
    fn perf_renderer_parses_defaults_and_warns() {
        let mut w = Vec::new();
        let get = |text: &str, w: &mut Vec<String>| perf_renderer_from_toml(&table(text), "t", w);
        assert_eq!(get("", &mut w), None);
        assert_eq!(
            get("[perf]\nrenderer = \"gl\"\n", &mut w),
            Some(Renderer::Gl)
        );
        assert_eq!(
            get("[perf]\nrenderer = \"Vulkan-Performance\"\n", &mut w),
            Some(Renderer::VulkanPerformance)
        );
        assert_eq!(
            get("[perf]\nrenderer = \"glow\"\n", &mut w),
            Some(Renderer::Glow)
        );
        assert_eq!(
            get("[perf]\nrenderer = \"vulkan\"\n", &mut w),
            Some(Renderer::Vulkan)
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(get("[perf]\nrenderer = \"metal\"\n", &mut w), None);
        assert_eq!(get("[perf]\nrenderer = 1\n", &mut w), None);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(
            w[0].contains("vulkan | vulkan-performance | gl | glow"),
            "{}",
            w[0]
        );
    }

    #[test]
    fn section_bools_parse_and_default() {
        let mut w = Vec::new();
        let arm = |text: &str, w: &mut Vec<String>| {
            section_bool(&table(text), "cull", "arm_on_start", false, "t", w)
        };
        let click = |text: &str, w: &mut Vec<String>| {
            section_bool(&table(text), "mouse", "click_navigates", true, "t", w)
        };
        assert!(arm("[cull]\narm_on_start = true\n", &mut w));
        assert!(!arm("[cull]\narm_on_start = false\n", &mut w));
        assert!(!click("[mouse]\nclick_navigates = false\n", &mut w));
        // unset -> the default (locked / clicks on), no warning
        assert!(!arm("[perf]\nthumb_workers = 6\n", &mut w));
        assert!(click("[cull]\narm_on_start = true\n", &mut w));
        assert!(w.is_empty());
        // non-boolean -> the default, with a warning each
        assert!(!arm("[cull]\narm_on_start = \"yes\"\n", &mut w));
        assert!(click("[mouse]\nclick_navigates = 1\n", &mut w));
        assert_eq!(w.len(), 2);
    }

    #[test]
    fn view_sort_parses_and_defaults() {
        let mut w = Vec::new();
        assert_eq!(
            view_sort_from_toml(
                &table("[view]\nsort = \"mtime\"\nsort_reverse = true\n"),
                "t",
                &mut w
            ),
            (SortKey::MTime, true)
        );
        assert!(w.is_empty());
        // unset -> (Natural, false), no warning
        assert_eq!(
            view_sort_from_toml(&table("[perf]\nthumb_workers = 6\n"), "t", &mut w),
            (SortKey::Natural, false)
        );
        assert!(w.is_empty());
        // bad sort + bad reverse -> defaults, two warnings
        assert_eq!(
            view_sort_from_toml(
                &table("[view]\nsort = \"bogus\"\nsort_reverse = 3\n"),
                "t",
                &mut w
            ),
            (SortKey::Natural, false)
        );
        assert_eq!(w.len(), 2);
    }

    #[test]
    fn view_slideshow_secs_parses_defaults_and_rejects_the_absurd() {
        let mut w = Vec::new();
        let secs = |text: &str, w: &mut Vec<String>| view_slideshow_secs(&table(text), "t", w);
        assert!((secs("[view]\nslideshow_secs = 2.5\n", &mut w) - 2.5).abs() < 1e-6);
        assert!((secs("[view]\nslideshow_secs = 10\n", &mut w) - 10.0).abs() < 1e-6);
        assert!(w.is_empty());
        // unset -> default, no warning
        assert!((secs("[cull]\narm_on_start = true\n", &mut w) - 4.0).abs() < 1e-6);
        assert!(w.is_empty());
        // too small / too big / non-finite / wrong type -> default, with a warning each. `1e300` as f32 is
        // infinity and `inf` is legal TOML: either would panic the front-end's Duration.
        for bad in [
            "[view]\nslideshow_secs = 0.01\n",
            "[view]\nslideshow_secs = 1e300\n",
            "[view]\nslideshow_secs = inf\n",
            "[view]\nslideshow_secs = nan\n",
            "[view]\nslideshow_secs = \"fast\"\n",
        ] {
            let v = secs(bad, &mut w);
            assert!((v - 4.0).abs() < 1e-6 && v.is_finite(), "{bad}");
        }
        assert_eq!(w.len(), 5);
    }

    #[test]
    fn video_info_fields_parse_warn_and_default() {
        let mut w = Vec::new();
        assert_eq!(
            field_list_from_toml(
                &table("[info]\nvideo_fields = [\"name\", \"colour\", \"nope\", \"FPS\"]\n"),
                "video_fields",
                default_video_info_fields,
                "t",
                &mut w,
            ),
            vec![
                VideoInfoField::Name,
                VideoInfoField::Colour,
                VideoInfoField::Fps
            ]
        );
        assert_eq!(
            w,
            vec!["config: t [info] unknown video info field 'nope'".to_string()]
        );
        let cfg = parse("[info]\nfields = [\"name\"]\n", "t");
        assert_eq!(cfg.video_info_fields, default_video_info_fields());
        assert_eq!(cfg.video_info_fields.len(), 12);
    }

    #[test]
    fn full_info_fields_parse_warn_and_default() {
        let mut w = Vec::new();
        assert_eq!(
            field_list_from_toml(
                &table("[info]\nfull_fields = [\"camera\", \"ISO\", \"nope\", \"plugins\", \"shutter\"]\n"),
                "full_fields",
                default_full_info_fields,
                "t",
                &mut w,
            ),
            vec![
                InfoField::Camera,
                InfoField::Iso,
                InfoField::Plugins,
                InfoField::Exposure
            ]
        );
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("unknown info field 'nope'"), "{w:?}");
        let full = default_full_info_fields();
        assert_eq!(full.len(), 21);
        assert!(full.contains(&InfoField::Colour), "the colour line (T-052)");
        assert!(
            default_info_fields().iter().all(|f| full.contains(f)),
            "full holds short"
        );
        assert_eq!(full.last(), Some(&InfoField::Plugins));
        assert!(InfoField::Taken.reads_exif() && !InfoField::Rating.reads_exif());
    }

    #[test]
    fn info_fields_parse_select_warn_and_default() {
        let mut w = Vec::new();
        // a chosen list is taken in order
        assert_eq!(
            info_fields_from_toml(
                &table("[info]\nfields = [\"path\", \"size\", \"mtime\"]\n"),
                "t",
                &mut w
            ),
            vec![InfoField::Path, InfoField::Size, InfoField::MTime]
        );
        assert!(w.is_empty());
        // unset -> defaults, no warning
        assert_eq!(
            info_fields_from_toml(&table("[view]\nsort = \"name\"\n"), "t", &mut w),
            default_info_fields()
        );
        assert!(w.is_empty());
        // unknown names warn and are skipped; the rest survive
        assert_eq!(
            info_fields_from_toml(
                &table("[info]\nfields = [\"name\", \"bogus\"]\n"),
                "t",
                &mut w
            ),
            vec![InfoField::Name]
        );
        assert_eq!(w.len(), 1);
        // an explicit empty array = an empty overlay
        assert!(
            info_fields_from_toml(&table("[info]\nfields = []\n"), "t", &mut Vec::new()).is_empty()
        );
    }

    #[test]
    fn every_direct_pick_binds_in_keys_and_shows_in_the_help() {
        // T-332: the palette holds no action a key cannot have; `?` lists a bound pick
        use crate::input::Command;
        let picks: Vec<Command> = Command::all()
            .into_iter()
            .filter(|c| {
                matches!(
                    c,
                    Command::OrderTo(_)
                        | Command::FilterTo(_)
                        | Command::CollageLayoutTo(_)
                        | Command::TilesLayoutTo(_)
                        | Command::Theme(_)
                )
            })
            .collect();
        assert_eq!(picks.len(), 4 + 4 + 4 + 3 + 4);
        let keys = "abcdefghijklmnopqrstuvwxyz";
        let mut text = String::from("[keys.viewer]\n");
        for (c, k) in picks.iter().zip(keys.chars()) {
            text.push_str(&format!("\"alt+ctrl+{k}\" = \"{}\"\n", c.name()));
        }
        let cfg = parse(&text, "t");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let help = cfg.keymap.bindings(Mode::Viewer);
        for c in &picks {
            assert!(help.iter().any(|(_, b)| b == c), "{} not in ?", c.name());
        }
    }

    #[test]
    fn keys_apply_in_file_order_with_a_same_key_warning() {
        use crate::input::{Key, KeyChord};
        let cfg = parse("[keys.viewer]\nescape = \"next\"\nesc = \"none\"\n", "t");
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
        assert!(cfg.warnings[0].contains("same key"));
        assert_eq!(
            cfg.keymap.lookup(Mode::Viewer, &KeyChord::plain(Key::Esc)),
            None,
            "the later line (esc = none) won"
        );
    }

    #[test]
    fn load_reads_a_file_and_warns_only_for_a_missing_explicit_one() {
        let dir = scratch("load");
        let file = dir.join("config.toml");
        std::fs::write(
            &file,
            "[view]\nsort = \"size\"\n[perf]\nthumb_workers = 3\n",
        )
        .unwrap();
        let cfg = load(Some(&file));
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.sort, SortKey::Size);
        assert_eq!(cfg.thumb_workers, 3);
        assert_eq!(cfg.path.as_deref(), Some(file.as_path()));
        let missing = load(Some(&dir.join("nope.toml")));
        assert_eq!(missing.warnings.len(), 1, "an explicit missing file warns");
        assert!(missing.path.is_none());
        assert_eq!(missing.thumb_workers, DEFAULT_THUMB_WORKERS);
        crate::testutil::remove_tree(&dir);
    }
}
