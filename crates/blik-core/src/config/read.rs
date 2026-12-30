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
use crate::collage::Layout;
use crate::details::FolderView;
use crate::input::{Keymap, Mode};
use crate::scan::SortKey;
use crate::ScaleMode;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// Accepted range for `[perf] thumb_workers` (a sanity bound, not a hardware limit).
const THUMB_WORKERS_RANGE: RangeInclusive<i64> = 1..=64;

/// Accepted range for `[perf] cache_mb`: below 32 MiB one 4K frame no longer fits; 4096 is a sanity cap.
const CACHE_MB_RANGE: RangeInclusive<i64> = 32..=4096;

/// Accepted range for `[video] clip_back_frames_mib`: 0 keeps none; 1 TiB is a sanity cap.
const CLIP_BACK_FRAMES_MIB_RANGE: RangeInclusive<i64> = 0..=1_048_576;

/// Accepted range for `[perf] decode_max_mb`: 256 MiB holds a 67 MP picture; 65536 is a sanity cap.
pub(crate) const DECODE_MAX_MB_RANGE: RangeInclusive<i64> = 256..=65536;

const TREE_WIDTH_RANGE: RangeInclusive<i64> = 160..=2000;

const SESSION_REMEMBER_RANGE: RangeInclusive<i64> = 1..=1000;

const TREE_RECENT_RANGE: RangeInclusive<i64> = 0..=100;

/// Accepted `slideshow_secs` (0.1s .. one day). Anything else - including the `inf` an absurd literal like
/// `1e300` becomes as f32 - would panic `Duration::from_secs_f32` in the front-end.
const SLIDESHOW_SECS_RANGE: RangeInclusive<f64> = 0.1..=86_400.0;

/// Load config from `explicit` if given, else the default path. Missing default file = silent + defaults;
/// missing explicit file = a warning; a file that is there and cannot be read, or is broken, holds errors that
/// stop the start ([`LoadedConfig::stop_report`]). Also sets the process's decode ceiling (`[perf] decode_max_mb`, D-202) and colour management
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
            cfg.file = Some(path.clone());
            let said = format!("config: cannot read {}: {e}", path.display());
            use std::io::ErrorKind::{NotADirectory, NotFound};
            // a file where its folder should be: there is no config either
            if !matches!(e.kind(), NotFound | NotADirectory) {
                // it is there: the defaults would hide every setting in it (T-575)
                cfg.errors.push(said);
                cfg.path = Some(path);
            } else if explicit.is_some() {
                cfg.warnings.push(said);
            }
            return cfg;
        }
    };
    let themes = path.parent().map(|d| d.join("themes"));
    let mut cfg = parse_in(&text, &path.display().to_string(), themes.as_deref());
    cfg.themes_dir = themes;
    cfg.file = Some(path.clone());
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
            let line = e
                .span()
                .and_then(|s| text.get(..s.start))
                .map(|before| before.matches('\n').count() + 1);
            let at = line.map_or(String::new(), |n| format!(":{n}"));
            let message = e.message().trim();
            // a duplicate key is a parse error too: the parser says where it stands, not which one it is
            let key = e
                .span()
                .filter(|_| message == "duplicate key")
                .and_then(|s| text.get(s)?.lines().next())
                .map_or(String::new(), |k| format!(" {k}"));
            cfg.errors
                .push(format!("config: {label}{at}: {message}{key}"));
            return cfg;
        }
    };
    let (errors, retired) = strict_check(text, &table, label, RETIRED);
    cfg.errors = errors;
    cfg.warnings = retired;
    let keys = apply_keys(&mut cfg.keymap, &table, label);
    cfg.warnings.extend(keys);
    let file = File {
        table: &table,
        label,
    };
    read_files(&mut cfg, &file);
    read_view(&mut cfg, &file);
    read_programs(&mut cfg, &file);
    read_panels(&mut cfg, &file);
    read_edits(&mut cfg, &file);
    read_plugins(&mut cfg, &file);
    read_video(&mut cfg, &file);
    read_tiles(&mut cfg, &file);
    read_grid(&mut cfg, &file);
    read_copies(&mut cfg, &file);
    let w = &mut cfg.warnings;
    let (theme, name, source) = theme_from_toml(&table, label, themes, w);
    (cfg.palette, cfg.colors_over) = colors_from_toml(&table, theme, label, w);
    cfg.theme = name;
    cfg.theme_source = source;
    cfg
}

/// The config file while it is read: its tables and the name its warnings begin with.
struct File<'a> {
    table: &'a toml::Table,
    label: &'a str,
}

impl File<'_> {
    /// One of its tables, to ask for the values of its keys. A key that is not set gives the default; a value blik cannot use
    /// adds a warning to `w` and gives the default.
    fn section<'s>(&'s self, name: &'s str, w: &'s mut Vec<String>) -> Section<'s> {
        Section {
            file: self,
            name,
            w,
        }
    }
}

struct Section<'s> {
    file: &'s File<'s>,
    name: &'s str,
    w: &'s mut Vec<String>,
}

impl Section<'_> {
    fn on(&mut self, key: &str, default: bool) -> bool {
        section_bool(
            self.file.table,
            self.name,
            key,
            default,
            self.file.label,
            self.w,
        )
    }

    fn whole(&mut self, key: &str, range: &RangeInclusive<i64>, default: usize) -> usize {
        section_integer(
            self.file.table,
            self.name,
            key,
            range,
            default,
            self.file.label,
            self.w,
        )
    }

    fn seconds(&mut self, key: &str, range: RangeInclusive<f32>, default: f32) -> f32 {
        section_float(
            self.file.table,
            self.name,
            key,
            range,
            default,
            self.file.label,
            self.w,
        )
    }

    fn has(&self, key: &str) -> bool {
        let table = self.file.table.get(self.name).and_then(|s| s.as_table());
        table.is_some_and(|t| t.contains_key(key))
    }

    /// One word of `choices`.
    fn word(&mut self, key: &str, choices: &[&'static str], default: &'static str) -> &'static str {
        section_choice(
            self.file.table,
            self.name,
            key,
            choices,
            default,
            self.file.label,
            self.w,
        )
    }
}

/// `[keys]` is read before; here `[targets]`, `[perf]` and `[cull]`: where files go and what blik may use of the machine.
fn read_files(cfg: &mut LoadedConfig, file: &File) {
    let (table, label, w) = (file.table, file.label, &mut cfg.warnings);
    cfg.targets = targets_from_toml(table, label, w);
    cfg.perf_renderer = perf_renderer_from_toml(table, label, w);
    let mut perf = file.section("perf", w);
    cfg.thumb_workers = perf.whole("thumb_workers", &THUMB_WORKERS_RANGE, DEFAULT_THUMB_WORKERS);
    cfg.cache_mb = perf.whole("cache_mb", &CACHE_MB_RANGE, DEFAULT_CACHE_MB);
    cfg.decode_max_mb = perf.whole("decode_max_mb", &DECODE_MAX_MB_RANGE, DEFAULT_DECODE_MAX_MB);
    cfg.perf_gpu = perf.on("gpu", true);
    cfg.perf_thumb_cache = perf.on("thumb_cache", false);
    let mut cull = file.section("cull", w);
    cfg.cull_arm_on_start = cull.on("arm_on_start", false);
    // a day at most: a longer pause is another day's shooting, which a folder already splits
    cfg.cull_group_gap_s =
        cull.whole("group_gap_s", &(0..=86_400), DEFAULT_GROUP_GAP_S as usize) as u32;
    cfg.cull_companions = if cull.on("companions", true) {
        companion_rule_from_toml(table, label, w)
    } else {
        crate::fileops::CompanionRule::none()
    };
}

/// `[view]`, with `[advanced]`, `[collage]` and `[slideshow]`: the list of pictures and how one is shown.
fn read_view(cfg: &mut LoadedConfig, file: &File) {
    let (table, label, w) = (file.table, file.label, &mut cfg.warnings);
    (cfg.sort, cfg.sort_reverse) = view_sort_from_toml(table, label, w);
    cfg.slideshow_secs = view_slideshow_secs(table, label, w);
    cfg.collage = collage_from_toml(table, label, w);
    cfg.slideshow = slideshow_from_toml(table, label, w);
    let mut advanced = file.section("advanced", w);
    let most = &(0..=100_000_000);
    cfg.open_folder_limit = advanced.whole("open_folder_limit", most, DEFAULT_OPEN_FOLDER_LIMIT);
    cfg.jpeg_scaled_first_paint = advanced.on("jpeg_scaled_first_paint", true);
    let mut view = file.section("view", w);
    cfg.view_recursive = view.on("recursive", false);
    cfg.open_folder_recursive = view.on("open_folder_recursive", true);
    cfg.view_checker =
        view.word("transparency", &["checker", "background"], "checker") == "checker";
    cfg.view_strip_detect = view.on("strip_detect", true);
    cfg.view_key_answers = view.on("key_answers", true);
    cfg.view_remember = view.word("remember", &["off", "session"], "off") == "session";
    cfg.view_colour_management = view.on("colour_management", true);
    cfg.view_wide_colour = match view.word("wide_colour", &["auto", "on", "off"], "auto") {
        "on" => WideColour::On,
        "off" => WideColour::Off,
        _ => WideColour::Auto,
    };
    cfg.view_hdr = view.word("hdr", &["auto", "off"], "auto") == "auto";
    cfg.view_picture_strip = view.on("picture_strip", true);
    cfg.view_strip_height = view.whole("strip_height", &(24..=64), DEFAULT_STRIP_HEIGHT);
    cfg.view_strip_neighbour_preview = view.on("strip_neighbour_preview", false);
    cfg.view_list_end = match view.word("list_end", &["folder", "first", "stop"], "folder") {
        "first" => ListEnd::First,
        "stop" => ListEnd::Stop,
        _ => ListEnd::Folder,
    };
    cfg.view_loupe = match view.word("loupe", &["both", "panel", "lens"], "both") {
        "panel" => Loupe::Panel,
        "lens" => Loupe::Lens,
        _ => Loupe::Both,
    };
    let fits = &["fit", "actual", "width", "height", "fill"];
    cfg.view_fullscreen_fit = match view.word("fullscreen_fit", fits, "fit") {
        "actual" => ScaleMode::Actual,
        "width" => ScaleMode::Width,
        "height" => ScaleMode::Height,
        "fill" => ScaleMode::Fill,
        _ => ScaleMode::Fit,
    };
    cfg.slideshow_loop = view.on("slideshow_loop", true);
}

/// `[links]`. What blik cannot use warns and is left out: a folder that is no whole path would never hold a file.
fn read_links(table: &toml::Table, label: &str, warnings: &mut Vec<String>) -> crate::link::Links {
    let list = |key: &str| -> Vec<String> {
        let words = table.get("links").and_then(|t| t.get(key)?.as_array());
        let words = words.into_iter().flatten().filter_map(|v| v.as_str());
        words.map(str::to_string).collect()
    };
    let mut links = crate::link::Links::default();
    for text in list("folders") {
        let folder = expand_tilde(&text);
        if crate::link::can_be_named(&folder) {
            links.folders.push(folder);
        } else {
            warnings.push(format!(
                "config: {label} [links] folders: '{text}' is not a whole path, left out"
            ));
        }
    }
    let program = list("program");
    match crate::link::program_fault(&program) {
        None => links.program = program,
        Some(fault) => warnings.push(format!(
            "config: {label} [links] program {fault}, like [\"ds\", \"--reveal\", \"{{path}}\"] - using the desktop's own"
        )),
    }
    links
}

/// `[clipboard]`, `[links]`, `[open_with]`, `[ipc]` and `[http]`: other programs and addresses.
fn read_programs(cfg: &mut LoadedConfig, file: &File) {
    let (table, label, w) = (file.table, file.label, &mut cfg.warnings);
    let (image, text) = (
        crate::clipboard::DEFAULT_IMAGE_COMMAND,
        crate::clipboard::DEFAULT_TEXT_COMMAND,
    );
    cfg.clipboard_image = argv_from_toml(table, "clipboard", "image_command", image, label, w);
    cfg.clipboard_text = argv_from_toml(table, "clipboard", "text_command", text, label, w);
    cfg.links = read_links(table, label, w);
    if let Some(v) = table.get("open_with") {
        cfg.open_with = crate::open_with::parse_config(v, label, w);
    }
    let mut ipc = file.section("ipc", w);
    cfg.ipc_server_auto = ipc.word("server", &["off", "auto"], "off") == "auto";
    let mut http = file.section("http", w);
    let most = crate::source::HTTP_MAX_MB_DEFAULT as usize;
    cfg.http_max_mb = http.whole("max_mb", &(1..=4096), most);
}

/// `[info]`, `[mouse]`, `[tree]`, `[session]`, `[files]`, `[log]` and `[ui]`: what stands around the picture, and what blik
/// remembers.
fn read_panels(cfg: &mut LoadedConfig, file: &File) {
    let (table, label, w) = (file.table, file.label, &mut cfg.warnings);
    cfg.info_fields = info_fields_from_toml(table, label, w);
    cfg.info_full_fields =
        field_list_from_toml(table, "full_fields", default_full_info_fields, label, w);
    cfg.video_info_fields =
        field_list_from_toml(table, "video_fields", default_video_info_fields, label, w);
    let mut info = file.section("info", w);
    cfg.info_shows = match info.word("shows", &["full", "short", "both"], "full") {
        "short" => InfoShows::Short,
        "both" => InfoShows::Both,
        _ => InfoShows::Full,
    };
    cfg.mouse_click_navigates = file.section("mouse", w).on("click_navigates", true);
    let mut tree = file.section("tree", w);
    cfg.tree_counts = tree.on("counts", true);
    cfg.tree_show_hidden = tree.on("show_hidden", false);
    cfg.tree_width = tree.whole("width", &TREE_WIDTH_RANGE, DEFAULT_TREE_WIDTH);
    cfg.tree_open_on_start = tree.on("open_on_start", false);
    cfg.tree_start = match tree.word("start", &["places", "root", "folder"], "places") {
        "root" => crate::tree::Start::Root,
        "folder" => crate::tree::Start::Folder,
        _ => crate::tree::Start::Places,
    };
    cfg.tree_count_below = tree.on("count_below", false);
    cfg.tree_recent = tree.whole("recent", &TREE_RECENT_RANGE, DEFAULT_TREE_RECENT);
    let mut session = file.section("session", w);
    cfg.session_resume = session.on("resume", true);
    cfg.session_remember = session.whole(
        "remember",
        &SESSION_REMEMBER_RANGE,
        DEFAULT_SESSION_REMEMBER,
    );
    cfg.files_watch = file.section("files", w).on("watch", true);
    cfg.log_events = file.section("log", w).on("events", LOG_EVENTS_DEFAULT);
    let mut ui = file.section("ui", w);
    let chromes = &["minimal", "menus", "toolbar", "full"];
    cfg.ui_chrome =
        crate::chrome::Chrome::from_name(ui.word("chrome", chromes, "minimal")).unwrap_or_default();
    cfg.ui_picker_path_line = ui.on("picker_path_line", true);
}

/// `[edit]` and `[undo]`: writing to a file and taking it back.
fn read_edits(cfg: &mut LoadedConfig, file: &File) {
    let (table, label, w) = (file.table, file.label, &mut cfg.warnings);
    cfg.edit_crop_aspects = crop_aspects_from_toml(table, label, w);
    cfg.edit_undo = edit_undo_from_toml(table, label, w);
    let mut edit = file.section("edit", w);
    cfg.edit_rotate_keeps_mtime = edit.on("rotate_keeps_mtime", true);
    cfg.edit_jpeg_lossy_fallback = edit.on("jpeg_lossy_fallback", true);
    let quality = crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY as usize;
    cfg.edit_jpeg_fallback_quality = edit.whole("jpeg_fallback_quality", &(1..=100), quality) as u8;
    cfg.edit_crop_thirds = edit.on("crop_thirds", true);
    let memory = crate::edit_undo::DEFAULT_UNDO_MEMORY_MB;
    cfg.edit_undo_memory_mb = edit.whole("undo_memory_mb", &(1..=65536), memory);
    let depth = crate::history::DEFAULT_UNDO_DEPTH;
    cfg.undo_depth = file.section("undo", w).whole("depth", &(1..=1000), depth);
}

/// `[plugins]`: which of them run.
fn read_plugins(cfg: &mut LoadedConfig, file: &File) {
    let mut plugins = file.section("plugins", &mut cfg.warnings);
    cfg.plugins_http = plugins.on("http", true);
    cfg.plugins_ipc = plugins.on("ipc", true);
    cfg.plugins_wasm = plugins.on("wasm", true);
    cfg.plugins_histogram = plugins.on("histogram", true);
    cfg.plugins_shake = plugins.on("shake", true);
    cfg.plugins_tilt = plugins.on("tilt", true);
    cfg.plugins_phone = plugins.on("phone", true);
    cfg.plugins_genre = plugins.on("genre", true);
    cfg.plugins_colours = plugins.on("colours", true);
    cfg.plugins_screenshot = plugins.on("screenshot", true);
    cfg.plugins_xmp = plugins.on("xmp", true);
    cfg.plugins_lut = plugins.on("lut", true);
    cfg.plugins_peaking = plugins.on("peaking", true);
    cfg.plugins_assess = plugins.on("assess", true);
    cfg.plugins_brisque = plugins.on("brisque", true);
    cfg.plugins_video = plugins.on("video", true);
}

/// `[video]`: one video in the window, and what the clips of a comparison share.
fn read_video(cfg: &mut LoadedConfig, file: &File) {
    let (table, label, w) = (file.table, file.label, &mut cfg.warnings);
    cfg.video_at_end = video_at_end_from_toml(table, label, w);
    let mut video = file.section("video", w);
    cfg.video_single_ui = match video.word("single_ui", &["blik", "uosc"], "blik") {
        "uosc" => SingleUi::Uosc,
        _ => SingleUi::Blik,
    };
    cfg.video_single_ui_named = table
        .get("video")
        .and_then(|v| v.get("single_ui"))
        .is_some();
    use crate::slideshow::Progress;
    cfg.video_progress = Progress::from_name(video.word("progress", &Progress::NAMES, "windowed"))
        .unwrap_or(Progress::Windowed);
    cfg.video_hint_once = video.word("hint", &["once", "help"], "once") == "once";
    cfg.video_clip_framedrop = video.word("clip_framedrop", &["no", "vo"], "no");
    let (range, frames) = (&CLIP_BACK_FRAMES_MIB_RANGE, DEFAULT_CLIP_BACK_FRAMES_MIB);
    cfg.video_clip_back_frames_mib = video.whole("clip_back_frames_mib", range, frames);
}

/// `[video]` again: several videos in one window.
fn read_tiles(cfg: &mut LoadedConfig, file: &File) {
    let mut video = file.section("video", &mut cfg.warnings);
    let most = &(1..=crate::tiles::MOST as i64);
    cfg.video_tiles = video.whole("tiles", most, crate::tiles::DEFAULT_TILES);
    // grid, centre, best (T-170, D-229)
    let layouts = &Layout::TILES.map(Layout::name);
    cfg.video_tiles_layout =
        Layout::from_name(video.word("tiles_layout", layouts, "grid")).unwrap_or(Layout::Grid);
    cfg.video_tile_sound =
        TileSound::from_name(video.word("tile_sound", &TileSound::NAMES, "focused"))
            .unwrap_or(TileSound::Focused);
    cfg.video_tile_focus =
        TileFocus::from_name(video.word("tile_focus", &TileFocus::NAMES, "pointer"))
            .unwrap_or(TileFocus::Pointer);
    cfg.video_tile_fill_pause = video.word("tile_fill", &["pause", "play"], "pause") == "pause";
    // T-344 (D-336): 0 keeps the outline; a day is a sanity cap
    cfg.video_tile_outline_secs = video.seconds("tile_outline_secs", 0.0..=86_400.0, 0.0);
    cfg.video_tiles_bar = TilesBar::from_name(video.word("tiles_bar", &TilesBar::NAMES, "bottom"))
        .unwrap_or(TilesBar::Bottom);
    cfg.video_tiles_close_all_confirm = video.on("tiles_close_all_confirm", true);
    // T-391 (D-371): 0 keeps the strip of its own; a day is a sanity cap
    cfg.video_tiles_bar_hide_secs = video.seconds("tiles_bar_hide_secs", 0.0..=86_400.0, 3.0);
}

/// `[grid]`: the overview's cells.
fn read_grid(cfg: &mut LoadedConfig, file: &File) {
    let (table, label, w) = (file.table, file.label, &mut cfg.warnings);
    cfg.grid_video_slideshow = grid_slideshow_from_toml(table, label, w);
    let mut grid = file.section("grid", w);
    cfg.grid_cell = grid.whole("cell", &GRID_CELL_RANGE, DEFAULT_GRID_CELL);
    cfg.grid_stars = grid.on("stars", true);
    // without a line the view picked last stays (D-509)
    cfg.grid_view = grid
        .has("shape")
        .then(|| grid.word("shape", &["folder", "rows", "details"], "folder"))
        .and_then(FolderView::from_name);
    cfg.grid_names = grid.on("names", false);
    cfg.grid_line = grid.on("line", true);
    cfg.grid_bursts = match grid.word("bursts", &["line", "folded", "off"], "line") {
        "folded" => crate::burst::Show::Folded,
        "off" => crate::burst::Show::Off,
        _ => crate::burst::Show::Line,
    };
    cfg.grid_burst_gap_s = grid.whole("burst_gap_s", &(0..=10), 1) as u32;
    let format = table.get("grid").and_then(|g| g.get("name_format"));
    // a value of another kind is said by the check of the known keys
    match format
        .and_then(|v| v.as_str())
        .map(crate::cell_name::Format::parse)
    {
        Some(Ok(f)) => cfg.grid_name_format = f,
        Some(Err(why)) => w.push(format!(
            "config: {label} [grid] name_format: {why}, using \"{{name}}\""
        )),
        None => {}
    }
}

/// `[batch]`, `[sheet]` and `[organize]`: copies, contact sheets, new names.
fn read_copies(cfg: &mut LoadedConfig, file: &File) {
    let (table, label, w) = (file.table, file.label, &mut cfg.warnings);
    cfg.batch = batch_from_toml(table, label, w);
    cfg.sheet = sheet_from_toml(table, label, w);
    let (rename, folder) = (
        crate::organize::DEFAULT_RENAME_PATTERN,
        crate::organize::DEFAULT_FOLDER_PATTERN,
    );
    cfg.organize_rename_pattern = pattern_from_toml(table, "rename_pattern", rename, label, w);
    cfg.organize_folder_pattern = pattern_from_toml(table, "folder_pattern", folder, label, w);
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
    let int = |key: &str, range: RangeInclusive<i64>, default: usize, w: &mut Vec<String>| {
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
        smooth: section_choice(
            table,
            "view",
            "slideshow_scroll",
            &["steps", "smooth"],
            "steps",
            label,
            w,
        ) == "smooth",
        scroll_secs: section_float(
            table,
            "view",
            "slideshow_scroll_secs",
            crate::slideshow::SECS_RANGE,
            d.scroll_secs,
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
    range: RangeInclusive<f32>,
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

/// Parse one integer key of `[section]` within `range`. An unset section / key yields `default`; an
/// out-of-range or non-integer value warns and yields `default`.
fn section_integer(
    table: &toml::Table,
    section: &str,
    key: &str,
    range: &RangeInclusive<i64>,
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

/// A leading `~/` or a bare `~` is the home folder; otherwise the path verbatim.
pub(super) fn expand_tilde(s: &str) -> PathBuf {
    crate::os::below_home(s, crate::os::home()).unwrap_or_else(|| PathBuf::from(s))
}

/// Overlay the `[keys.<mode>]` tables onto `keymap`. Entries apply in FILE order (the `toml` crate's
/// `preserve_order`), so when two spellings name the same key the later line wins - and warns. `label`
/// names the source in warnings. Returns non-fatal warnings.
pub(super) fn apply_keys(keymap: &mut Keymap, table: &toml::Table, label: &str) -> Vec<String> {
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
        // T-399 (D-380), T-555: on before 0.7, off from there; either way a setting wins
        assert_eq!(cfg.log_events, LOG_EVENTS_DEFAULT);
        let logs = |major, minor| super::super::settings::log_events_in(major, minor);
        assert!(logs("0", "6") && !logs("0", "7") && !logs("0", "10") && !logs("1", "0"));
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
        assert_eq!(cfg.clipboard_image, crate::clipboard::DEFAULT_IMAGE_COMMAND);
        assert_eq!(cfg.clipboard_text, crate::clipboard::DEFAULT_TEXT_COMMAND);
        let cfg = parse(
            "[clipboard]\nimage_command = [\"xclip\", \"-selection\", \"clipboard\", \"-t\", \"{mime}\"]\ntext_command = []\n",
            "t",
        );
        assert_eq!(cfg.clipboard_image[0], "xclip");
        assert_eq!(cfg.clipboard_text, crate::clipboard::DEFAULT_TEXT_COMMAND);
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
        assert!(parse("", "t").view_key_answers);
        assert!(!parse("[view]\nkey_answers = false\n", "t").view_key_answers);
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
    #[cfg(unix)]
    fn links_lead_only_into_whole_paths_that_are_named() {
        let cfg = parse(
            "[links]\nfolders = [\"/srv/pics\", \"pics\", \"~/a\", \"/srv/../etc\"]\nprogram = [\"ds\", \"{path}\"]\n",
            "t",
        );
        let home = crate::os::home().expect("a home folder");
        let want = [PathBuf::from("/srv/pics"), home.join("a")];
        assert_eq!(cfg.links.folders, want);
        assert_eq!(cfg.links.program, ["ds", "{path}"]);
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
        assert!(cfg.errors.is_empty());

        let shell = parse(
            "[links]\nprogram = [\"sh\", \"-c\", \"ls '{path}'\"]\n",
            "t",
        );
        assert!(shell.links.program.is_empty());
        assert_eq!(shell.warnings.len(), 1, "{:?}", shell.warnings);
        assert!(!parse("[links]\nfolders = \"/srv\"\n", "t")
            .errors
            .is_empty());
        assert_eq!(parse("", "t").links, crate::link::Links::default());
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
             slideshow_hover_pause = true\nslideshow_scroll = \"smooth\"\nslideshow_scroll_secs = 3\n",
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
        assert!(s.smooth && s.scroll_secs == 3.0);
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
             slideshow_step = 0\nslideshow_progress_color = \"red\"\nslideshow_scroll = \"up\"\n\
             slideshow_scroll_secs = 0\n",
            "t",
        );
        assert_eq!(cfg.collage, CollageConfig::default());
        assert_eq!(cfg.slideshow, SlideshowConfig::default());
        assert_eq!(cfg.warnings.len(), 8, "{:?}", cfg.warnings);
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
            section_integer(
                &table(text),
                "perf",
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
        let get = |text: &str, w: &mut Vec<String>| {
            let (range, default) = (&THUMB_WORKERS_RANGE, DEFAULT_THUMB_WORKERS);
            section_integer(
                &table(text),
                "perf",
                "thumb_workers",
                range,
                default,
                "t",
                w,
            )
        };
        // a valid value is taken verbatim
        assert_eq!(get("[perf]\nthumb_workers = 14\n", &mut w), 14);
        assert!(w.is_empty());
        // unset -> default, no warning
        assert_eq!(
            get("[keys.viewer]\nq = \"quit\"\n", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert!(w.is_empty());
        // out of range / non-integer -> default, with a warning each
        assert_eq!(
            get("[perf]\nthumb_workers = 0\n", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert_eq!(
            get("[perf]\nthumb_workers = 999\n", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert_eq!(
            get("[perf]\nthumb_workers = \"lots\"\n", &mut w),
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
    fn grid_shape_is_one_of_the_three_views_or_not_said() {
        assert_eq!(parse("", "t").grid_view, None);
        for v in FolderView::ALL {
            let c = parse(&format!("[grid]\nshape = \"{}\"\n", v.name()), "t");
            assert_eq!((c.grid_view, c.warnings.len()), (Some(v), 0), "{v:?}");
        }
        let c = parse("[grid]\nshape = \"square\"\n", "t");
        assert_eq!((c.grid_view, c.warnings.len()), (Some(FolderView::Grid), 1));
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
    fn a_video_s_line_has_the_words_of_a_picture_s() {
        use crate::slideshow::Progress;
        assert_eq!(parse("", "t").video_progress, Progress::Windowed);
        for name in Progress::NAMES {
            let c = parse(&format!("[video]\nprogress = \"{name}\"\n"), "t");
            assert_eq!(Some(c.video_progress), Progress::from_name(name));
            assert!(c.warnings.is_empty());
        }
        let odd = parse("[video]\nprogress = \"often\"\n", "t");
        assert!(odd.video_progress == Progress::Windowed && odd.warnings.len() == 1);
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
            get("[perf]\nrenderer = \"gl\"\n", &mut Vec::new()),
            (!cfg!(target_os = "macos")).then_some(Renderer::Gl)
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
            w[0].contains("vulkan | vulkan-performance | ") && w[0].contains("glow"),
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
                        | Command::TilesBarTo(_)
                        | Command::Theme(_)
                        | Command::IconTo(_)
                )
            })
            .collect();
        assert_eq!(picks.len(), 9 + 7 + 4 + 4 + 5 + 4 + 3);
        let keys = "abcdefghijklmnopqrstuvwxyz0123456789";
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
        assert!(missing.file.is_some(), "the settings window can write it");
        assert_eq!(missing.thumb_workers, DEFAULT_THUMB_WORKERS);
        crate::testutil::remove_tree(&dir);
    }

    /// T-575: a config that is there and cannot be read is an error; its settings never quietly become the defaults.
    #[test]
    fn a_config_that_cannot_be_read_stops_the_start() {
        let dir = scratch("unreadable");
        let odd = dir.join("latin1.toml");
        std::fs::write(&odd, b"# caf\xe9\n").unwrap();
        let both: [&Path; 2] = [&dir, &odd];
        for file in both {
            let cfg = load(Some(file));
            assert!(cfg.errors[0].contains("cannot read"), "{:?}", cfg.errors);
            assert!(cfg
                .stop_report()
                .unwrap()
                .contains(&*file.to_string_lossy()));
        }
        // a file where its folder should be: no config, as when nothing is there
        let none = load(Some(&odd.join("config.toml")));
        assert!(
            none.errors.is_empty() && none.warnings.len() == 1,
            "{:?}",
            none.errors
        );
        crate::testutil::remove_tree(&dir);
    }
}
