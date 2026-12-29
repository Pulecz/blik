//! From the arguments to a running window: [`App`] built from the config, and which graphics path eframe gets.

use super::frame::{Keys, RepaintTally};
use super::picture_view::Filter;
use super::strip_view::tile_rows_knob;
use super::video_view::Host;
use crate::{
    bursts, filter_bar, grid, grid_line, grid_names, grid_shape, held_keys, list_filter, notice,
    picture_strip, style, tree, waits, wide_colour, App,
};
#[cfg(feature = "video")]
use crate::{collage_video, single_strip, video, video_tiles};
use blik_core::colour::Space;
use blik_core::details::FolderView;
use blik_core::edit_undo::UndoPolicy;
use blik_core::history::{Action, History};
use blik_core::input::OrderPick;
use blik_core::{edit_undo, Limits, Mode, Playlist, Prefetcher, Thumbnailer, ViewState};
use eframe::egui;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What a blik view takes from eframe's start: the context (repaint wakes), the texture limit and,
/// for videos, the OpenGL setup. The window keeps one to build view tiles later.
#[derive(Clone)]
pub(crate) struct ViewSeed {
    ctx: egui::Context,
    max_tex: u32,
    #[cfg(feature = "video")]
    video_setup: Option<video::GlSetup>,
}

#[cfg(test)]
impl ViewSeed {
    /// No window behind it.
    pub(crate) fn for_tests() -> ViewSeed {
        ViewSeed {
            ctx: egui::Context::default(),
            max_tex: 8192,
            #[cfg(feature = "video")]
            video_setup: None,
        }
    }
}

/// What the mpv core needs from eframe at start: its OpenGL context, the GL loader and the window's
/// Wayland display (T-116). X11 and Windows have none to give, and mpv decodes on the processor there (T-559); macOS needs
/// none.
/// None on wgpu: videos then show why they cannot play.
#[cfg(feature = "video")]
pub(crate) fn video_setup(cc: &eframe::CreationContext<'_>) -> Option<video::GlSetup> {
    use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    let wl_display = match cc.display_handle().map(|d| d.as_raw()) {
        Ok(RawDisplayHandle::Wayland(h)) => Some(h.display.as_ptr() as usize),
        Ok(
            RawDisplayHandle::Xlib(_)
            | RawDisplayHandle::Xcb(_)
            | RawDisplayHandle::Windows(_)
            | RawDisplayHandle::AppKit(_),
        ) => None,
        _ => return None,
    };
    let gl = cc.gl.clone()?;
    // SAFETY: a plain string query on eframe's current context
    let name =
        unsafe { eframe::glow::HasContext::get_parameter_string(&*gl, eframe::glow::RENDERER) };
    Some(video::GlSetup {
        gl,
        get_proc_address: cc.get_proc_address.clone()?,
        wl_display,
        by_processor: video::by_processor(&name),
    })
}

/// The new window stays out of sight until its first frames are drawn (T-556).
#[cfg(windows)]
fn curtain(cc: &eframe::CreationContext<'_>) -> Option<blik_core::os::Curtain> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(w) => Some(blik_core::os::Curtain::over(w.hwnd.get())),
        _ => None,
    }
}

impl App {
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        playlist: Playlist,
        loaded: blik_core::LoadedConfig,
        cur_dir: PathBuf,
        verbose: bool,
        start_grid: bool,
        started: Instant,
    ) -> Self {
        #[cfg(windows)]
        let curtain = curtain(cc);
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
        let (wide_setting, hdr_setting) = (loaded.view_wide_colour, loaded.view_hdr);
        // the tiles window builds each view tile from the window's config (T-208, D-260)
        #[cfg(feature = "video")]
        let view_cfg = Box::new(loaded.clone());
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
        app.wide = wide_colour::WideColour::new(cc, wide_setting, hdr_setting, verbose);
        #[cfg(windows)]
        {
            app.curtain = curtain;
        }
        app
    }

    /// A blik view from the config: the window's own (`new`), or a view tile of the tiles window (T-208,
    /// D-260), which shows no tree and remembers no folder.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build(
        seed: ViewSeed,
        host: Host,
        playlist: Playlist,
        loaded: blik_core::LoadedConfig,
        cur_dir: PathBuf,
        verbose: bool,
        start_grid: bool,
        started: Instant,
    ) -> Self {
        let keys = Keys::new(&loaded.keymap);
        #[cfg(feature = "video")]
        let tiles_cfg = tiles_cfg(&loaded);
        let tree_panel = tree_panel(&seed, host, &playlist, &loaded, &cur_dir, verbose);
        let cache_bytes = loaded.cache_mb * 1024 * 1024;
        let prefetch = prefetcher(&seed.ctx, cache_bytes, verbose);
        let thumbs = thumbnailer(&seed.ctx, &loaded, verbose);
        let undo_policy = UndoPolicy::new(loaded.edit_undo, loaded.edit_undo_memory_mb);
        let session = if loaded.session_resume {
            blik_core::session::load()
        } else {
            Default::default()
        };
        let slide_order = blik_core::slideshow::Order::new(
            loaded.slideshow.shuffle,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |d| d.as_nanos() as u64),
        );
        let crop_aspects = crop_aspects(&loaded);
        let targets = loaded.targets;
        // One line a field, long as it is: a literal is a list, and the compiler refuses one that forgets a
        // field. The first refocus is the first frame's, once the window's size is known (`want_pending`).
        App {
            playlist,
            prefetch,
            targets: targets.clone(),
            last_undo: None,
            cull_armed: loaded.cull_arm_on_start,
            mouse_click_navigates: loaded.mouse_click_navigates,
            status: None,
            view: ViewState::default(),
            keymap: loaded.keymap,
            mode: if start_grid { Mode::Grid } else { Mode::Viewer },
            tex: None,
            tone: Default::default(),
            tex_tone: Default::default(),
            #[cfg(feature = "video")]
            video_tone: Default::default(),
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
            checker: loaded.view_checker,
            checker_tex: None,
            filter: Filter::Auto,
            want_nearest: false,
            tex_nearest: false,
            tex_space: Space::Srgb,
            wide: wide_colour::WideColour::off(),
            fullscreen_fit: loaded.view_fullscreen_fit,
            pre_fullscreen_mode: None,
            view_recursive: loaded.view_recursive,
            open_folder_recursive: loaded.open_folder_recursive,
            open_folder_limit: loaded.open_folder_limit,
            jpeg_scaled_first_paint: loaded.jpeg_scaled_first_paint,
            show_histogram: loaded.plugins_wasm && loaded.plugins_histogram,
            strip_detect: loaded.view_strip_detect,
            strip_pending: true,
            strip_shown: false,
            strip_glide: None,
            book_scale: None,
            view_memory: loaded
                .view_remember
                .then(blik_core::view::ViewMemory::default),
            view_of: None,
            drawn_said: None,
            view_area: (0.0, 0.0),
            #[cfg(feature = "wasm")]
            plugin_rt: None,
            #[cfg(feature = "wasm")]
            plugin_jobs: None,
            #[cfg(feature = "wasm")]
            histogram: None,
            show_shake: loaded.plugins_wasm && loaded.plugins_shake,
            #[cfg(feature = "wasm")]
            shake: None,
            show_tilt: loaded.plugins_wasm && loaded.plugins_tilt,
            show_assess: loaded.plugins_wasm && loaded.plugins_assess,
            show_brisque: loaded.plugins_wasm && loaded.plugins_brisque,
            show_phone: loaded.plugins_wasm && loaded.plugins_phone,
            show_colours: loaded.plugins_wasm && loaded.plugins_colours,
            show_screenshot: loaded.plugins_wasm && loaded.plugins_screenshot,
            show_xmp: loaded.plugins_xmp,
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
            filter_bar: filter_bar::Bar::default(),
            filter_bar_room: false,
            grid_stars: loaded.grid_stars,
            grid_stars_said: Vec::new(),
            grid_press_mods: egui::Modifiers::NONE,
            context_menu: None,
            right_ctrl: false,
            sort_by: OrderPick::Sharpest,
            turned: false,
            file_facts: Default::default(),
            facts_run: None,
            facts_asked: None,
            details_said: Default::default(),
            folder_view: loaded.grid_view.unwrap_or_default(),
            folder_view_set: loaded.grid_view.is_some(),
            list_known: Default::default(),
            view_picked: false,
            bar_last: Default::default(),
            compare_held: false,
            cap_times: HashMap::new(),
            cap_changes: 0,
            bursts: bursts::Bursts::new(loaded.grid_bursts, loaded.grid_burst_gap_s),
            group_gap_s: loaded.cull_group_gap_s,
            group_starts: Vec::new(),
            grid_breaks_said: Vec::new(),
            cap_pass: None,
            cap_note: None,
            rename: None,
            rename_pattern: loaded.organize_rename_pattern.clone(),
            folder_pattern: loaded.organize_folder_pattern.clone(),
            genre_on: cfg!(feature = "wasm") && loaded.plugins_wasm && loaded.plugins_genre,
            sharp_len: 0,
            passes_seen: 0,
            sharp_workers: loaded.thumb_workers,
            #[cfg(feature = "wasm")]
            phone: None,
            #[cfg(feature = "wasm")]
            colours: None,
            #[cfg(feature = "wasm")]
            screenshot: None,
            show_lut: loaded.plugins_wasm && loaded.plugins_lut,
            #[cfg(feature = "wasm")]
            luts: None,
            #[cfg(feature = "wasm")]
            lut_on: None,
            #[cfg(feature = "wasm")]
            tex_lut: None,
            show_peaking: loaded.plugins_wasm && loaded.plugins_peaking,
            #[cfg(feature = "wasm")]
            peaking_on: false,
            #[cfg(feature = "wasm")]
            tex_peaking: false,
            picker_path_line: loaded.ui_picker_path_line,
            session,
            session_resume: loaded.session_resume,
            session_remember: loaded.session_remember,
            cur_recursive: false,
            folder_watch: None,
            #[cfg(windows)]
            curtain: None,
            files_watch: loaded.files_watch,
            folder_read: None,
            wake_ctx: seed.ctx,
            book_return: None,
            open_with: loaded.open_with.clone(),
            open_menu: None,
            watch: None,
            png_copy: None,
            png_backs: Vec::new(),
            clipboard_image: loaded.clipboard_image.clone(),
            clipboard_text: loaded.clipboard_text.clone(),
            clipboard_rx: None,
            anim_base: Instant::now(),
            anim_offset_ms: 0,
            playing: true,
            slideshow: false,
            slideshow_secs: loaded.slideshow_secs,
            slideshow_loop: loaded.slideshow_loop,
            slideshow_cfg: loaded.slideshow,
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
            videos_on: cfg!(feature = "video") && loaded.plugins_video,
            #[cfg(feature = "video")]
            video_at_end: loaded.video_at_end,
            #[cfg(feature = "video")]
            single_ui: loaded.video_single_ui,
            #[cfg(feature = "video")]
            video_progress: loaded.video_progress,
            #[cfg(feature = "video")]
            single_ui_named: loaded.video_single_ui_named,
            #[cfg(feature = "video")]
            vid_strip: single_strip::VideoStrip::default(),
            controlled: false,
            #[cfg(feature = "video")]
            grid_slideshow: loaded.grid_video_slideshow,
            #[cfg(feature = "video")]
            grid_shows: video::GridShows::default(),
            #[cfg(feature = "video")]
            video_tiles: None,
            #[cfg(feature = "video")]
            tiles_cfg,
            #[cfg(feature = "video")]
            video_setup: seed.video_setup,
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
            cannot_play: None,
            #[cfg(feature = "video")]
            video_from_end: None,
            #[cfg(feature = "video")]
            video_tex: None,
            #[cfg(feature = "video")]
            video_text_said: false,
            #[cfg(feature = "video")]
            video_area: None,
            #[cfg(feature = "video")]
            video_hint_shown: false,
            #[cfg(feature = "video")]
            video_hint_once: loaded.video_hint_once,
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
            collage_cfg: loaded.collage.clone(),
            cell_tex: HashMap::new(),
            collage_printed: String::new(),
            repaint_tally: RepaintTally::new(Instant::now()),
            show_info: false,
            info_fields: loaded.info_fields,
            info_full: false,
            info_shows: loaded.info_shows,
            info_full_fields: loaded.info_full_fields.clone(),
            info_facts: None,
            info_facts_rx: None,
            xmp_rx: None,
            book_opening: None,
            info_said: None,
            info_drawn: None,
            colour_said: None,
            video_info_fields: loaded.video_info_fields.clone(),
            #[cfg(feature = "video")]
            video_info: None,
            verbose,
            verbose_id: None,
            alerted_fail: None,
            fail: notice::FailUi::default(),
            zoom_limits: blik_core::view::ZoomLimits::default(),
            zoom_band: None,
            wheel_touch: false,
            click_taken: false,
            strip_back: None,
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
            max_tex: seed.max_tex,
            cache_bytes,
            prefetch_radius: 0,
            limits: Limits::default(),
            cur_bytes: 0,
            thumbs,
            grid_scroll_y: 0.0,
            grid_tex: HashMap::new(),
            book_pages: HashMap::new(),
            grid_layout: blik_core::grid_layout::Layout::default(),
            grid_view_h: 0.0,
            grid_shape: grid_shape::FolderShape::new(loaded.grid_view == Some(FolderView::Rows)),
            grid_names: grid_names::Names::new(loaded.grid_names, loaded.grid_name_format),
            grid_line: loaded.grid_line,
            grid_line_on: false,
            grid_line_said: None,
            marked_size: grid_line::MarkedSize::default(),
            grid_frame_h: 0.0,
            grid_bars_h: 0.0,
            grid_laid: None,
            grid_painted: false,
            grid_kept: 0..0,
            // `--grid` on one picture of a long list: that picture is on screen
            grid_scroll_to_cursor: start_grid,
            grid_zoom: grid::Zoom::new(
                loaded.grid_cell,
                loaded.grid_view == Some(FolderView::Details),
            ),
            cur_dir,
            sort: loaded.sort,
            sort_reverse: loaded.sort_reverse,
            sorting: None,
            companions: loaded.cull_companions,
            rotate_keeps_mtime: loaded.edit_rotate_keeps_mtime,
            jpeg_lossy_fallback: loaded.edit_jpeg_lossy_fallback,
            jpeg_fallback_quality: loaded.edit_jpeg_fallback_quality,
            crop_aspects,
            crop_thirds: loaded.edit_crop_thirds,
            crop_waits: None,
            undo_policy,
            turns: blik_core::turns::Turns::default(),
            history: {
                let mut h = History::new(loaded.undo_depth, undo_policy.memory_cap_bytes);
                if let Some(rec) = edit_undo::load() {
                    h.push(Action::Edit(rec));
                }
                h
            },
            pending_lossy: None,
            crop: None,
            palette: loaded.palette,
            tree: tree_panel,
            targets_loaded: targets,
            exit_dialog: false,
            batch_cfg: loaded.batch.clone(),
            export: None,
            bulk: None,
            bulk_prompt: None,
            fix_confirm: None,
            cull: None,
            edit_run: None,
            undo_run: None,
            quit_after_work: false,
            signalled: false,
            frame_start: Instant::now(),
            frame_prev_start: None,
            convert_chooser: None,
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
            settings: None,
            settings_page: 0,
            config_file: loaded.file.clone(),
            colors_over: loaded.colors_over.clone(),
            themes_dir: loaded.themes_dir.clone(),
            help_said: false,
            help_frames: 0,
            quit_confirmed: false,
            chrome: loaded.ui_chrome,
            menu_bar_shown: false,
            icons_pass: None,
            chrome_logged: None,
            keys,
            #[cfg(feature = "video")]
            ctl_buttons: Vec::new(),
            #[cfg(feature = "video")]
            ctl_off: Default::default(),
            #[cfg(feature = "video")]
            ctl_answers: video_tiles::Answers::default(),
            #[cfg(all(feature = "video", feature = "ipc"))]
            ctl_outer: Vec::new(),
            #[cfg(all(feature = "video", feature = "ipc"))]
            menus_asked: Vec::new(),
            first_run: false,
            first_run_pick: blik_core::chrome::Chrome::Minimal,
            first_run_said: false,
            cats: Default::default(),
            icon: Default::default(),
            status_alert: false,
            status_again: false,
            key_answers: loaded.view_key_answers,
            status_alert_shown: false,
            status_sticky: false,
            status_shown: None,
            status_since: Instant::now(),
            dialog: None,
            preview_pool: None,
            window_w: 0.0,
            thumb_cache: loaded.perf_thumb_cache,
            saves: Vec::new(),
            last_open_dir: None,
            last_save_dir: None,
            last_send_dir: None,
            host,
            fed_chords: Vec::new(),
            tile_focused: false,
            #[cfg(any(feature = "video", feature = "ipc"))]
            tile_hidden: false,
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
        }
    }
}

/// `[video] tiles` and its neighbours, for the tiles window.
#[cfg(feature = "video")]
pub(super) fn tiles_cfg(loaded: &blik_core::LoadedConfig) -> video_tiles::TilesCfg {
    video_tiles::TilesCfg {
        count: loaded.video_tiles,
        layout: loaded.video_tiles_layout,
        sound: loaded.video_tile_sound,
        fill_pauses: loaded.video_tile_fill_pause,
        clip_framedrop: loaded.video_clip_framedrop,
        clip_back_frames_mib: loaded.video_clip_back_frames_mib,
        pointer_focus: loaded.video_tile_focus == blik_core::config::TileFocus::Pointer,
        outline_hides: (loaded.video_tile_outline_secs > 0.0)
            .then(|| blik_core::units::wait(loaded.video_tile_outline_secs.into())),
        bar: loaded.video_tiles_bar,
        close_all_confirm: loaded.video_tiles_close_all_confirm,
        bar_hides: (loaded.video_tiles_bar_hide_secs > 0.0)
            .then(|| blik_core::units::wait(loaded.video_tiles_bar_hide_secs.into())),
        bar_start_hidden: false,
    }
}

/// `[edit] crop_aspect_ratios` as the crop counts with them.
pub(super) fn crop_aspects(loaded: &blik_core::LoadedConfig) -> Vec<(f32, f32)> {
    let all = loaded.edit_crop_aspects.iter();
    all.map(|&(a, b)| (a as f32, b as f32)).collect()
}

/// The folder tree, on the start folder: shown when the config says so. A view tile has none and is no
/// folder of the recent list (T-208, D-260).
fn tree_panel(
    seed: &ViewSeed,
    host: Host,
    playlist: &Playlist,
    loaded: &blik_core::LoadedConfig,
    cur_dir: &Path,
    verbose: bool,
) -> tree::Panel {
    let mut tree_panel = tree::Panel::new(
        {
            let ctx = seed.ctx.clone();
            move || ctx.request_repaint()
        },
        tree::Settings {
            start: loaded.tree_start,
            counts: loaded.tree_counts,
            count_below: loaded.tree_count_below,
            show_hidden: loaded.tree_show_hidden,
            width: loaded.tree_width,
            recent: loaded.tree_recent,
        },
        verbose,
    );
    if host == Host::Window {
        // A folder with no images shows the panel regardless: the tree is how the user leaves it.
        if loaded.tree_open_on_start || playlist.is_empty() {
            tree_panel.show(cur_dir);
        }
        // The start folder is the most recent one (unless `[tree] recent = 0`).
        if let Some(e) = tree_panel.remember(cur_dir) {
            eprintln!("blik: recent: {e}");
        }
    }
    tree_panel
}

/// The picture decodes. A repaint wakes the window whenever one lands, so an idle window costs no CPU.
fn prefetcher(ctx: &egui::Context, cache_bytes: usize, verbose: bool) -> Prefetcher {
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
    prefetch
}

/// The grid pool, woken the same way (a repaint per landed thumbnail). Its width bounds peak RSS (each
/// worker holds a full-size decode); it comes from `[perf] thumb_workers` (default 6).
fn thumbnailer(
    ctx: &egui::Context,
    loaded: &blik_core::LoadedConfig,
    verbose: bool,
) -> Thumbnailer {
    let ctx = ctx.clone();
    let thumbs = Thumbnailer::new(
        move || ctx.request_repaint(),
        loaded.thumb_workers,
        loaded.perf_thumb_cache,
    );
    // T-124, D-186: a video's grid frame through libmpv in software, never its bytes
    #[cfg(feature = "video")]
    if loaded.plugins_video {
        thumbs.set_video(std::sync::Arc::new(move |p: &std::path::Path, px: u32| {
            video::grid_frame(p, px, verbose)
        }));
    }
    #[cfg(not(feature = "video"))]
    let _ = verbose;
    thumbs
}

/// The message when no CPU renderer is installed.
const NO_CPU_RENDERER: &str = if cfg!(windows) {
    "no CPU renderer found - DirectX 12 names none on this PC"
} else if cfg!(target_os = "macos") {
    "no CPU renderer found - macOS has none"
} else {
    "no CPU renderer found - install Mesa's lavapipe (pacman -S vulkan-swrast)"
};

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
pub(crate) fn gpu_renderer(
    renderer: blik_core::config::Renderer,
) -> eframe::egui_wgpu::WgpuConfiguration {
    use blik_core::config::Renderer;
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    match renderer {
        // glow does not use wgpu at all; the default is never read
        Renderer::VulkanPerformance | Renderer::Glow => return WgpuConfiguration::default(),
        Renderer::Gl => setup.instance_descriptor.backends = wgpu::Backends::GL,
        Renderer::Vulkan | Renderer::Dx12 => {
            if renderer == Renderer::Dx12 {
                setup.instance_descriptor.backends = wgpu::Backends::DX12;
            }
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
pub(crate) fn cpu_renderer() -> eframe::egui_wgpu::WgpuConfiguration {
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = if cfg!(windows) {
        wgpu::Backends::DX12
    } else if cfg!(target_os = "macos") {
        wgpu::Backends::METAL
    } else {
        wgpu::Backends::VULKAN
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    /// T-540: a picture that cannot be read would leave the window without an icon, and nobody told.
    #[test]
    fn the_window_and_the_menu_entry_have_their_icon() {
        for icon in blik_core::icon::Icon::ALL {
            let picture = crate::cats::picture(icon);
            assert_eq!((picture.width, picture.height), (128, 128));
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pkg");
        let entry = std::fs::read_to_string(root.join("blik.desktop")).unwrap();
        let name = entry.lines().find_map(|l| l.strip_prefix("Icon=")).unwrap();
        assert_eq!(name, blik_core::icon::Icon::default().name());
        for name in blik_core::icon::Icon::ALL.map(|i| i.name()) {
            for ext in ["svg", "ico"] {
                assert!(
                    root.join(format!("icons/{name}.{ext}")).is_file(),
                    "{name}.{ext}"
                );
            }
        }
    }

    #[test]
    fn no_gpu_takes_the_cpu_adapter_and_never_a_gpu() {
        use eframe::wgpu::DeviceType as T;
        assert_eq!(pick_cpu(&[T::DiscreteGpu, T::IntegratedGpu, T::Cpu]), Ok(2));
        assert_eq!(pick_cpu(&[T::Cpu, T::DiscreteGpu]), Ok(0));
        let e = pick_cpu(&[T::DiscreteGpu, T::IntegratedGpu, T::VirtualGpu]).unwrap_err();
        assert!(e.contains("no CPU renderer found"), "{e}");
        assert!(pick_cpu(&[]).is_err());
        let cfg = cpu_renderer();
        let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = cfg.wgpu_setup else {
            panic!("a new setup")
        };
        assert!(
            !setup
                .instance_descriptor
                .backends
                .contains(eframe::wgpu::Backends::GL),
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
}
