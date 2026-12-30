//! A changed setting in the running window (T-627, D-518): the settings window shows what a value does before it is saved, and
//! `Cancel` brings back what ran before it. What only a start can do says so in its row (`Row::next_start`).

use super::frame::Keys;
use crate::loupe::next_form;
use crate::{grid, grid_names, style, App};
use blik_core::burst::Show;
use blik_core::config::pages::Row;
use blik_core::config::{InfoShows, Loupe, LoupeForm, SlideshowConfig};
use blik_core::edit_undo::UndoPolicy;
use blik_core::LoadedConfig;
use eframe::egui;

impl App {
    /// `c`, with what keys and menus changed since the start in place of what the file says.
    pub(crate) fn as_running(&self, mut c: LoadedConfig) -> LoadedConfig {
        c.palette = self.palette;
        c.colors_over.clone_from(&self.colors_over);
        c.keymap.clone_from(&self.keymap);
        c.targets.clone_from(&self.targets);
        c.open_with.clone_from(&self.open_with);
        c.ui_chrome = self.chrome;
        c.view_colour_management = blik_core::colour::enabled();
        c.slideshow_secs = self.slideshow_secs;
        c.slideshow_loop = self.slideshow_loop;
        c.slideshow.scroll_secs = self.slideshow_cfg.scroll_secs;
        c.slideshow.shuffle = self.slide_order.shuffle;
        c.collage.clone_from(&self.collage_cfg);
        c.grid_names = self.grid_names.on;
        c.grid_cell = self.grid_zoom.picture_cell() as usize;
        c.grid_bursts = match c.grid_bursts {
            Show::Off => Show::Off,
            _ if self.bursts.folded => Show::Folded,
            _ => Show::Line,
        };
        c.tree_show_hidden = self.tree.model.show_hidden;
        c.tree_counts = self.tree.counts_on;
        #[cfg(feature = "video")]
        {
            c.video_tile_sound = self.tiles_cfg.sound;
            c.video_tiles_bar = self.tiles_cfg.bar;
            let open = self.video_tiles.as_ref().map(|t| t.layout);
            c.video_tiles_layout = open.unwrap_or(self.tiles_cfg.layout);
        }
        c
    }

    /// The window and its view tiles with `rows` as they are in `c`.
    pub(crate) fn settings_to(
        &mut self,
        rows: &[&'static Row],
        c: &LoadedConfig,
        ctx: &egui::Context,
    ) {
        for row in rows {
            let known = self.setting_to(row.key, c, ctx) || row.next_start;
            debug_assert!(known, "nothing takes {}", row.key);
            if self.verbose {
                println!("blik: setting {}", row.in_file());
            }
        }
        #[cfg(feature = "video")]
        {
            // the tiles still to come, with the command line's keys over the config's as here
            if let Some((_, seed)) = self.view_seed.as_mut() {
                **seed = LoadedConfig {
                    keymap: self.keymap.clone(),
                    targets: self.targets.clone(),
                    perf_gpu: seed.perf_gpu,
                    ..c.clone()
                };
            }
            if let Some(t) = self.video_tiles.as_mut() {
                for view in t.views_mut() {
                    view.settings_to(rows, c, ctx);
                }
            }
        }
        ctx.request_repaint();
    }

    /// One setting. False where nothing here takes it.
    fn setting_to(&mut self, key: &str, c: &LoadedConfig, ctx: &egui::Context) -> bool {
        match key {
            "ui.theme" | "colors" => {
                self.palette = c.palette;
                self.colors_over.clone_from(&c.colors_over);
                ctx.all_styles_mut(|s| style::apply_visuals(s, &c.palette));
            }
            "keys" => {
                let mut keymap = c.keymap.clone();
                if let Some(profile) = self.keymap.profile() {
                    // a profile of blik's own says nothing new here
                    drop(keymap.apply_profile(profile));
                }
                (self.keys, self.keymap) = (Keys::new(&keymap), keymap);
            }
            // `targets_loaded` follows when they are saved: until then the quit has nothing to ask about them
            "targets" => self.targets.clone_from(&c.targets),
            "open_with" => self.open_with.clone_from(&c.open_with),
            "ui.chrome" => (self.chrome, self.menu_bar_shown) = (c.ui_chrome, false),
            "ui.picker_path_line" => self.picker_path_line = c.ui_picker_path_line,
            "mouse.click_navigates" => self.mouse_click_navigates = c.mouse_click_navigates,

            "view.sort" | "view.sort_reverse" => {
                (self.sort, self.sort_reverse) = (c.sort, c.sort_reverse);
                self.sort_again();
            }
            "view.recursive" => self.view_recursive = c.view_recursive,
            "view.open_folder_recursive" => self.open_folder_recursive = c.open_folder_recursive,
            "view.list_end" => self.list_end_goes = c.view_list_end,
            "view.transparency" => self.checker = c.view_checker,
            "view.picture_strip" => self.picture_strip_on = c.view_picture_strip,
            "view.strip_height" => self.strip_height = c.view_strip_height as f32,
            "view.strip_neighbour_preview" => {
                self.strip_neighbour_preview = c.view_strip_neighbour_preview;
            }
            "view.fullscreen_fit" => {
                self.fullscreen_fit = c.view_fullscreen_fit;
                if ctx.input(|i| i.viewport().fullscreen).unwrap_or(false) {
                    self.view.set_mode(self.fullscreen_fit);
                }
            }
            "view.strip_detect" => {
                self.strip_detect = c.view_strip_detect;
                if std::mem::take(&mut self.strip_shown) {
                    self.view.reset();
                }
                self.strip_pending = true;
            }
            "view.remember" => self.view_memory = c.view_remember.then(Default::default),
            "view.loupe" => {
                self.loupe_allowed = c.view_loupe;
                let refused = matches!(
                    (self.loupe, c.view_loupe),
                    (Some(LoupeForm::Panel), Loupe::Lens) | (Some(LoupeForm::Lens), Loupe::Panel)
                );
                if refused {
                    self.loupe = next_form(None, c.view_loupe);
                }
            }
            "view.colour_management" => {
                blik_core::colour::set_enabled(c.view_colour_management);
                self.forget_decoded();
            }
            "view.key_answers" => self.key_answers = c.view_key_answers,

            "view.slideshow_secs" => self.slideshow_secs = c.slideshow_secs,
            "view.slideshow_loop" => self.slideshow_loop = c.slideshow_loop,
            "view.slideshow_order" => {
                self.slideshow_cfg.shuffle = c.slideshow.shuffle;
                self.slide_order.set_shuffle(c.slideshow.shuffle);
            }
            "view.slideshow_scroll_secs" => {
                self.slideshow_cfg.scroll_secs = c.slideshow.scroll_secs;
            }
            k if k.starts_with("view.slideshow_") => {
                self.slideshow_cfg = SlideshowConfig {
                    // `[` and `]` change it
                    scroll_secs: self.slideshow_cfg.scroll_secs,
                    ..c.slideshow.clone()
                };
            }
            "collage.count" => {
                self.collage_cfg.count = c.collage.count;
                self.collage_set_page();
            }
            "collage.layouts" => {
                self.collage_layouts_to(&c.collage.layouts);
            }
            "collage.slideshow" => self.collage_cfg.rolling = c.collage.rolling,

            "info.shows" => {
                self.info_shows = c.info_shows;
                self.info_full = self.show_info && c.info_shows == InfoShows::Full;
            }
            "info.fields" => self.info_fields.clone_from(&c.info_fields),
            "info.full_fields" => self.info_full_fields.clone_from(&c.info_full_fields),
            "info.video_fields" => self.video_info_fields.clone_from(&c.video_info_fields),

            "plugins.http" | "http.max_mb" => {
                blik_core::source::configure_http(c.plugins_http, c.http_max_mb as u64);
            }
            "plugins.video" | "plugins.ipc" => return false,
            k if k.starts_with("plugins.") => self.plugins_to(c),

            "grid.shape" => self.folder_view_set = c.grid_view.is_some(),
            "grid.cell" => {
                self.grid_keep_place();
                self.grid_zoom.start_at(c.grid_cell);
            }
            "grid.names" => {
                self.grid_keep_place();
                self.grid_names.on = c.grid_names;
            }
            "grid.name_format" => {
                let format = c.grid_name_format.clone();
                self.grid_names = grid_names::Names::new(self.grid_names.on, format);
            }
            "grid.stars" => self.grid_stars = c.grid_stars,
            "grid.line" => self.grid_line = c.grid_line,
            "grid.bursts" => self.bursts.show_to(c.grid_bursts),
            "grid.burst_gap_s" => self.bursts.gap_to(c.grid_burst_gap_s),

            "cull.group_gap_s" => {
                self.group_gap_s = c.cull_group_gap_s;
                self.refresh_groups();
            }
            "cull.companions" | "cull.companion_exts" => {
                self.companions.clone_from(&c.cull_companions);
            }

            "tree.start" => self.tree.begin_with(c.tree_start, &self.cur_dir),
            "tree.width" => self.tree.width = c.tree_width as f32,
            "tree.show_hidden" => {
                if self.tree.model.show_hidden != c.tree_show_hidden {
                    self.tree.toggle_hidden();
                }
            }
            "tree.counts" => self.tree.counts_on = c.tree_counts,
            "tree.count_below" => self.tree.count_below = c.tree_count_below,
            "tree.recent" => self.tree.recent_max = c.tree_recent,
            "session.remember" => self.session_remember = c.session_remember,
            "advanced.open_folder_limit" => self.open_folder_limit = c.open_folder_limit,
            "files.watch" => self.watch_to(c.files_watch),

            "undo.depth" | "edit.undo" | "edit.undo_memory_mb" => {
                self.undo_policy = UndoPolicy::new(c.edit_undo, c.edit_undo_memory_mb);
                let memory = self.undo_policy.memory_cap_bytes;
                self.history.set_limits(c.undo_depth, memory);
            }
            "edit.rotate_keeps_mtime" => self.rotate_keeps_mtime = c.edit_rotate_keeps_mtime,
            "edit.jpeg_lossy_fallback" => self.jpeg_lossy_fallback = c.edit_jpeg_lossy_fallback,
            "edit.jpeg_fallback_quality" => {
                self.jpeg_fallback_quality = c.edit_jpeg_fallback_quality;
            }
            "edit.crop_aspect_ratios" => self.crop_aspects = super::start::crop_aspects(c),
            "edit.crop_thirds" => self.crop_thirds = c.edit_crop_thirds,
            k if k.starts_with("batch.") => self.batch_cfg.clone_from(&c.batch),
            "organize.rename_pattern" => {
                self.rename_pattern.clone_from(&c.organize_rename_pattern);
            }
            "organize.folder_pattern" => {
                self.folder_pattern.clone_from(&c.organize_folder_pattern);
            }
            k if k.starts_with("sheet.") => {
                #[cfg(feature = "video")]
                {
                    self.sheet_theme = c.sheet.resolve(None, None, None);
                }
            }

            "clipboard.image_command" => self.clipboard_image.clone_from(&c.clipboard_image),
            "clipboard.text_command" => self.clipboard_text.clone_from(&c.clipboard_text),

            "advanced.jpeg_scaled_first_paint" => {
                self.jpeg_scaled_first_paint = c.jpeg_scaled_first_paint;
            }
            "perf.cache_mb" => {
                self.cache_bytes = c.cache_mb * 1024 * 1024;
                self.prefetch.set_cache_bytes(self.cache_bytes);
                self.refocus();
            }
            "perf.decode_max_mb" => {
                blik_core::decode::set_max_mb(c.decode_max_mb);
                // the picture that was refused is tried again
                let shown = self.playlist.current_id();
                if shown.is_some_and(|id| self.prefetch.error(id).is_some()) {
                    self.forget_decoded();
                }
            }
            "perf.thumb_cache" => {
                self.thumb_cache = c.perf_thumb_cache;
                self.thumbs.set_disk_cache(c.perf_thumb_cache);
            }

            // about a start, or read by another run of blik: nothing in this window follows them
            "cull.arm_on_start" | "tree.open_on_start" | "links.folders" | "links.program" => {}
            #[cfg(feature = "video")]
            _ => return self.video_setting_to(key, c),
            #[cfg(not(feature = "video"))]
            _ => return false,
        }
        true
    }

    /// `[plugins]` but for videos, the web and the socket.
    fn plugins_to(&mut self, c: &LoadedConfig) {
        let on = c.plugins_wasm;
        self.show_histogram = on && c.plugins_histogram;
        self.show_shake = on && c.plugins_shake;
        self.show_tilt = on && c.plugins_tilt;
        self.show_assess = on && c.plugins_assess;
        self.show_brisque = on && c.plugins_brisque;
        self.show_phone = on && c.plugins_phone;
        self.show_colours = on && c.plugins_colours;
        self.show_screenshot = on && c.plugins_screenshot;
        self.show_lut = on && c.plugins_lut;
        self.show_peaking = on && c.plugins_peaking;
        self.genre_on = cfg!(feature = "wasm") && on && c.plugins_genre;
        self.show_xmp = c.plugins_xmp;
    }

    /// The cell of the cursor stays where it is while the cells change their size.
    pub(crate) fn grid_keep_place(&mut self) {
        let at = self.playlist.cursor();
        let anchor = grid::anchor_at(&self.grid_layout, at, 0.0, self.grid_scroll_y);
        self.grid_zoom.anchor.get_or_insert(anchor);
        self.grid_scroll_to_cursor = true;
    }

    #[cfg(feature = "video")]
    fn video_setting_to(&mut self, key: &str, c: &LoadedConfig) -> bool {
        let new = super::start::tiles_cfg(c);
        let (cfg, tiles) = (&mut self.tiles_cfg, self.video_tiles.as_mut());
        match key {
            "video.at_end" => self.video_at_end = c.video_at_end,
            "video.progress" => self.video_progress = c.video_progress,
            "video.hint" => self.video_hint_once = c.video_hint_once,
            "grid.video_slideshow" => self.grid_slideshow = c.grid_video_slideshow,
            "video.tiles" => cfg.count = new.count,
            "video.tile_focus" => cfg.pointer_focus = new.pointer_focus,
            "video.clip_framedrop" => cfg.clip_framedrop = new.clip_framedrop,
            "video.clip_back_frames_mib" => cfg.clip_back_frames_mib = new.clip_back_frames_mib,
            "video.tiles_close_all_confirm" => cfg.close_all_confirm = new.close_all_confirm,
            "video.tiles_bar_hide_secs" => cfg.bar_hides = new.bar_hides,
            "video.tiles_layout" => {
                cfg.layout = new.layout;
                if let Some(t) = tiles {
                    t.set_layout(new.layout, self.verbose);
                }
            }
            "video.tile_fill" => {
                cfg.fill_pauses = new.fill_pauses;
                if let Some(t) = tiles {
                    t.fill_pauses_to(new.fill_pauses);
                }
            }
            "video.tile_outline_secs" => {
                cfg.outline_hides = new.outline_hides;
                if let Some(t) = tiles {
                    t.outline_hides_after(new.outline_hides);
                }
            }
            "video.tiles_bar" => {
                cfg.bar = new.bar;
                if let Some(t) = tiles {
                    t.bar_moved();
                }
            }
            "video.tile_sound" => {
                cfg.sound = new.sound;
                self.cells_sound_to(new.sound);
                if let Some(t) = self.video_tiles.as_mut() {
                    t.sound_to(new.sound);
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::start::ViewSeed;
    use super::super::video_view::Host;
    use super::*;
    use blik_core::config::pages::{self, Control, Value};
    use blik_core::config::{draft::Draft, parse};
    use blik_core::Playlist;
    use std::path::PathBuf;

    /// These belong to the whole program, whose other tests run beside this one.
    const SHARED: &[&str] = &[
        "view.colour_management",
        "perf.decode_max_mb",
        "plugins.http",
        "http.max_mb",
    ];

    fn app(c: &LoadedConfig) -> App {
        App::build(
            ViewSeed::for_tests(),
            Host::Tile(1),
            Playlist::new(Vec::new(), 0),
            c.clone(),
            PathBuf::from("/nowhere"),
            false,
            false,
            std::time::Instant::now(),
        )
    }

    /// What the settings fill in, one line each.
    fn filled(a: &App) -> Vec<String> {
        let mut all = Vec::new();
        macro_rules! say {
            ($($what:expr),* $(,)?) => {
                $(all.push(format!("{} {:?}", stringify!($what), $what));)*
            };
        }
        say!(
            a.palette,
            a.colors_over,
            a.chrome,
            a.picker_path_line,
            a.mouse_click_navigates,
            a.sort,
            a.sort_reverse,
            a.view_recursive,
            a.open_folder_recursive,
            a.list_end_goes,
            a.checker,
            a.picture_strip_on,
            a.strip_height,
            a.strip_neighbour_preview,
            a.fullscreen_fit,
            a.strip_detect,
            a.view_memory.is_some(),
            a.loupe_allowed,
            a.key_answers,
            a.slideshow_secs,
            a.slideshow_loop,
            a.slide_order.shuffle,
            a.slideshow_cfg,
            a.collage_cfg,
            a.info_shows,
            a.info_fields,
            a.info_full_fields,
            a.video_info_fields,
            a.show_histogram,
            a.show_shake,
            a.show_tilt,
            a.show_assess,
            a.show_brisque,
            a.show_phone,
            a.show_colours,
            a.show_screenshot,
            a.show_lut,
            a.show_peaking,
            a.show_xmp,
            a.genre_on,
            a.folder_view_set,
            a.grid_zoom.picture_cell(),
            a.grid_names.on,
            a.grid_names.format,
            a.grid_stars,
            a.grid_line,
            a.bursts.show_and_gap(),
            a.bursts.folded,
            a.group_gap_s,
            a.companions,
            a.tree.model.start(),
            a.tree.model.show_hidden,
            a.tree.width,
            a.tree.counts_on,
            a.tree.count_below,
            a.tree.recent_max,
            a.session_remember,
            a.open_folder_limit,
            a.files_watch,
            a.undo_policy,
            a.history.limits(),
            a.rotate_keeps_mtime,
            a.jpeg_lossy_fallback,
            a.jpeg_fallback_quality,
            a.crop_aspects,
            a.crop_thirds,
            a.batch_cfg,
            a.rename_pattern,
            a.folder_pattern,
            a.clipboard_image,
            a.clipboard_text,
            a.jpeg_scaled_first_paint,
            a.cache_bytes,
            a.prefetch.cache_bytes(),
            a.thumb_cache,
            a.thumbs.disk_cache(),
            blik_core::Mode::ALL.map(|m| a.keymap.bindings(m)),
            a.keys.of(blik_core::Mode::Viewer, blik_core::Command::Help),
            a.targets,
            a.open_with,
        );
        #[cfg(feature = "video")]
        say!(
            a.sheet_theme,
            a.video_at_end,
            a.video_progress,
            a.video_hint_once,
            a.grid_slideshow,
            a.tiles_cfg,
        );
        all
    }

    /// The lines that differ.
    fn differ(a: &[String], b: &[String]) -> Vec<String> {
        let pairs = a.iter().zip(b).filter(|(a, b)| a != b);
        pairs.map(|(a, b)| format!("{a} / {b}")).collect()
    }

    /// Another value than `now`, one that a start takes.
    fn other(row: &Row, now: Option<&Value>) -> Option<Value> {
        let c = &row.control;
        match c {
            Control::Switch(on, off) => c.picked(if c.is_on(now) { off } else { on }),
            Control::Number(s) => {
                let n = now.and_then(pages::number)?;
                let up = s.next(n, true);
                Some(s.value(if up == n { s.next(n, false) } else { up }))
            }
            Control::Text(_) | Control::Names(_) | Control::Command(_) => {
                let typed = match row.key {
                    "collage.layouts" => "grid",
                    "edit.crop_aspect_ratios" => "5:4",
                    "cull.companion_exts" => "xmp",
                    "links.folders" if cfg!(windows) => "C:\\a",
                    "links.folders" => "/a",
                    "links.program" => "ds --reveal {path}",
                    k if k.starts_with("info.") => "name",
                    k if k.starts_with("clipboard.") => "xclip -i",
                    k if k.ends_with("color") || k.starts_with("sheet.") => "#123456",
                    _ => "{name}_x",
                };
                c.typed(typed).ok()
            }
            _ => {
                let was = c.text(now);
                let word = c.choices().iter().find(|(w, _)| *w != was && !w.is_empty());
                c.picked(word?.0)
            }
        }
    }

    /// Every setting of the window: changed while blik runs, it is what it is after a start with it; and taken back, what it was.
    #[test]
    fn a_setting_changed_live_is_what_a_start_makes_of_it() {
        let ctx = egui::Context::default();
        let mut d = Draft::open(None).unwrap();
        // the plugins do something, and the fade has a time of its own
        let mut start = |key: &str, v: Value| {
            let row = pages::all().find(|p| p.row.key == key).unwrap().row;
            d.set(row, Some(v)).unwrap();
        };
        start("view.slideshow_transition", "fade".into());
        let was = d.config();
        let mut live = app(&was);
        let before = filled(&live);
        for row in pages::all().map(|p| p.row).filter(|r| r.place().is_some()) {
            if !row.is_here(cfg!(feature = "video")) || SHARED.contains(&row.key) {
                continue;
            }
            let (old, new) = (d.value(row), other(row, d.value(row).as_ref()));
            let step = d.set(row, new).unwrap();
            assert_eq!(step.rows, [row], "{}", row.key);
            let taken = live.setting_to(row.key, &step.config, &ctx);
            assert_eq!(taken, !row.next_start, "{}", row.key);
            if taken {
                let fresh = app(&step.config);
                let off = differ(&filled(&live), &filled(&fresh));
                assert!(off.is_empty(), "{}: {off:#?}", row.key);
                let silent = matches!(
                    row.key,
                    "cull.arm_on_start" | "tree.open_on_start" | "links.folders" | "links.program"
                );
                // without videos only `blik sheet` in a terminal makes one
                let sheet = !cfg!(feature = "video") && row.key.starts_with("sheet.");
                assert_eq!(filled(&live) == before, silent || sheet, "{}", row.key);
            }
            let step = d.set(row, old).unwrap();
            live.settings_to(&step.rows, &was, &ctx);
            let off = differ(&filled(&live), &before);
            assert!(off.is_empty(), "{} taken back: {off:#?}", row.key);
        }
    }

    /// T-632: what is behind the doors too, and a key profile of the command line stays over the keys.
    #[test]
    fn what_a_person_made_works_at_once_and_goes_again() {
        use blik_core::config::draft::KeyTo;
        use blik_core::config::programs::Program;
        use blik_core::{Command, KeyProfile, Mode};
        let ctx = egui::Context::default();
        let mut d = Draft::open(None).unwrap();
        let key = |k: &str, to| [(Mode::Viewer, k.parse().unwrap(), to)];
        for profile in [None, Some(KeyProfile::Mpv)] {
            let laid = |mut c: LoadedConfig| {
                if let Some(p) = profile {
                    assert_eq!(c.keymap.apply_profile(p), [""; 0]);
                }
                c
            };
            let was = laid(d.config());
            let mut live = app(&was);
            let before = filled(&live);
            let program = Program {
                was: None,
                name: "GIMP".into(),
                argv: vec!["gimp".into(), "{path}".into()],
                copy: blik_core::open_with::EditCopy::Same,
            };
            for n in 0..5 {
                let step = match n {
                    0 => d.set_color("accent", Some([1, 2, 3])),
                    1 => d.set_folder(4, "/four"),
                    2 => d.set_programs(vec![program.clone()]),
                    // `space` is one of the profile's, `f12` nobody's
                    3 => d.set_keys(&key("f12", KeyTo::Does(Command::Help))),
                    _ => d.set_keys(&key("space", KeyTo::Does(Command::Help))),
                };
                let step = step.unwrap();
                assert_eq!(step.rows.len(), 1, "{n}");
                live.settings_to(&step.rows, &step.config, &ctx);
                let fresh = app(&laid(step.config));
                let off = differ(&filled(&live), &filled(&fresh));
                assert!(off.is_empty(), "{n}: {off:#?}");
                let hidden = n == 4 && profile.is_some();
                assert_eq!(filled(&live) == before, hidden, "{n}");
                let step = d.take_back();
                live.settings_to(&step.rows, &was, &ctx);
                let off = differ(&filled(&live), &before);
                assert!(off.is_empty(), "{n} taken back: {off:#?}");
            }
        }
    }

    /// Files of 5, 1 and 3 bytes, open as their folder is, by name.
    fn app_on_a_folder(name: &str) -> (App, PathBuf) {
        let dir = std::env::temp_dir().join(format!("blik-live-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (file, bytes) in [("x1.jpg", 5), ("x2.jpg", 1), ("y3.jpg", 3)] {
            std::fs::write(dir.join(file), vec![0u8; bytes]).unwrap();
        }
        let mut a = app(&parse("[files]\nwatch = false\n", "t"));
        a.load_dir(dir.clone(), false);
        assert_eq!(names(&a), ["x1.jpg", "x2.jpg", "y3.jpg"]);
        (a, dir)
    }

    fn names(a: &App) -> Vec<String> {
        a.playlist
            .items()
            .iter()
            .map(|it| it.source.label())
            .collect()
    }

    /// Frames until `done`, two minutes at most.
    fn frames(a: &mut App, ctx: &egui::Context, done: impl Fn(&App) -> bool) {
        let t = std::time::Instant::now();
        while !done(a) {
            assert!(t.elapsed().as_secs() < 120, "never done: {:?}", names(a));
            a.poll_sharpness(ctx);
            a.poll_folder_watch();
            a.poll_filter(ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    #[test]
    fn a_new_order_moves_the_files_and_not_the_cursor() {
        let ctx = egui::Context::default();
        let (mut a, dir) = app_on_a_folder("order");
        a.playlist.go(0);
        let by = |a: &mut App, line: &str| {
            let c = parse(&format!("[view]\n{line}\n"), "t");
            assert!(a.setting_to("view.sort", &c, &ctx));
            frames(a, &ctx, |a| a.sorting.is_none());
        };
        by(&mut a, "sort = \"size\"");
        assert_eq!(names(&a), ["x2.jpg", "y3.jpg", "x1.jpg"]);
        assert_eq!(a.playlist.cursor(), 2);
        // what a filter hides comes back in the new order too
        a.filter_type("x".into(), false, &ctx);
        frames(&mut a, &ctx, |a| a.playlist.len() == 2);
        by(&mut a, "sort = \"size\"\nsort_reverse = true");
        assert_eq!(names(&a), ["x1.jpg", "x2.jpg"]);
        a.filter_type(String::new(), false, &ctx);
        assert_eq!(names(&a), ["x1.jpg", "y3.jpg", "x2.jpg"]);
        // an order picked for the session stays above it
        a.order_facing(blik_core::input::OrderPick::Name, true, &ctx);
        assert_eq!(names(&a), ["y3.jpg", "x2.jpg", "x1.jpg"]);
        by(&mut a, "sort = \"size\"");
        assert_eq!(names(&a), ["y3.jpg", "x2.jpg", "x1.jpg"]);
        a.order_list_own();
        assert_eq!(names(&a), ["x2.jpg", "y3.jpg", "x1.jpg"]);
        // a list somebody gave has its own order
        a.folder_list = None;
        by(&mut a, "sort = \"natural\"");
        assert_eq!(names(&a), ["x2.jpg", "y3.jpg", "x1.jpg"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_watch_that_is_on_again_finds_what_came_meanwhile() {
        let ctx = egui::Context::default();
        let (mut a, dir) = app_on_a_folder("watch");
        let watch = |a: &mut App, on: bool| {
            let c = parse(&format!("[files]\nwatch = {on}\n"), "t");
            assert!(a.setting_to("files.watch", &c, &ctx));
        };
        std::fs::write(dir.join("x2b.jpg"), b"new").unwrap();
        std::fs::remove_file(dir.join("y3.jpg")).unwrap();
        watch(&mut a, true);
        if a.folder_watch.is_some() {
            frames(&mut a, &ctx, |a| {
                names(a) == ["x1.jpg", "x2.jpg", "x2b.jpg"]
            });
        }
        watch(&mut a, false);
        assert!(a.folder_watch.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_a_key_changed_comes_back_and_not_what_the_file_says() {
        let ctx = egui::Context::default();
        let c = parse("", "t");
        let mut a = app(&c);
        a.slideshow_secs = 9.0;
        a.grid_names.on = true;
        a.tree.model.show_hidden = true;
        a.grid_zoom.start_at(200);
        let before = a.as_running(c.clone());
        let was = filled(&a);
        let rows: Vec<&'static Row> = pages::all()
            .map(|p| p.row)
            .filter(|r| r.is_here(cfg!(feature = "video")) && !r.next_start)
            .filter(|r| r.place().is_some() && !SHARED.contains(&r.key))
            .collect();
        a.settings_to(&rows, &c, &ctx);
        assert_eq!((a.slideshow_secs, a.grid_names.on), (4.0, false));
        a.settings_to(&rows, &before, &ctx);
        assert_eq!(differ(&filled(&a), &was), [""; 0]);
    }
}
