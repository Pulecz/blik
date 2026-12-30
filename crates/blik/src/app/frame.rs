//! One pass of the window: the keys and the wheel, then the bars, the content and the dialogs (`frame_ui`); what woke it is
//! counted here too.

use super::picture_view::checker_image;
use super::shown::unix_ms_now;
use super::video_view::Host;
#[cfg(feature = "ipc")]
use crate::style;
use crate::tree::Focus;
use crate::{color, grid, signals, tree, tree_rows, App};
use blik_core::colour::{Reach, Space};
use blik_core::{Command, ItemId, Key, KeyChord, Keymap, Limits, Mode, Mods};
use eframe::egui;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// egui's pointer button as blik-core names it (D-337); the video forwards are its users.
#[cfg(feature = "video")]
pub(crate) fn mouse_button(b: egui::PointerButton) -> blik_core::input::MouseButton {
    use blik_core::input::MouseButton as M;
    match b {
        egui::PointerButton::Primary => M::Left,
        egui::PointerButton::Secondary => M::Right,
        egui::PointerButton::Middle => M::Middle,
        egui::PointerButton::Extra1 => M::Back,
        egui::PointerButton::Extra2 => M::Forward,
    }
}

/// Each command's key in the viewer table for the menu rows and the toolbar's tooltips (T-062): a
/// plain named key first (right, delete, f11 - what a mouse user finds on the keyboard), then a plain
/// letter, then a chord with modifiers; the shorter wins within each.
pub(crate) fn key_texts(keymap: &Keymap, mode: Mode) -> HashMap<&'static str, String> {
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

/// The key tables in the order a command without a key in the open one is looked up in.
const TABLES: [Mode; 7] = [
    Mode::Viewer,
    Mode::Grid,
    Mode::Compare,
    Mode::Collage,
    Mode::Tiles,
    Mode::Video,
    Mode::Tree,
];

/// Each command's shortest key in every key table (rebinds included): the menus', the tooltips' and the notes'.
pub(crate) struct Keys(Vec<(Mode, HashMap<&'static str, String>)>);

impl Keys {
    pub(crate) fn new(keymap: &Keymap) -> Keys {
        Keys(TABLES.map(|m| (m, key_texts(keymap, m))).into())
    }

    /// The key of `cmd` in the table of `mode` alone, or "".
    pub(crate) fn of(&self, mode: Mode, cmd: Command) -> &str {
        let table = self.0.iter().find(|(m, _)| *m == mode);
        table
            .and_then(|(_, keys)| keys.get(cmd.name()))
            .map_or("", String::as_str)
    }

    /// The key a menu shows for `cmd` while `mode` is open: the one that works there, else the one that works where the
    /// command does (T-611). Over a video and the tiles a key that is not in their table is mpv's, so a row that can
    /// act there (`acts`) shows none.
    pub(crate) fn shown(&self, mode: Mode, cmd: Command, acts: bool) -> &str {
        let here = self.of(mode, cmd);
        if !here.is_empty() || (acts && matches!(mode, Mode::Video | Mode::Tiles)) {
            return here;
        }
        let elsewhere = TABLES.iter().map(|m| self.of(*m, cmd));
        elsewhere.into_iter().find(|k| !k.is_empty()).unwrap_or("")
    }
}

impl App {
    /// A prompt with a text field is up (egui's widget focus is its).
    pub(crate) fn prompt_open(&self) -> bool {
        // a controller's menu has a search line (T-552)
        #[cfg(feature = "video")]
        if self.tile_menu_open() {
            return true;
        }
        self.tree.prompt_open()
            || self.shrink_prompt.is_some()
            || self.dialog.is_some()
            || self.palette_box.is_some()
            || self.settings.is_some()
            || self.filter_bar.typing
            || self.strip_types()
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
            || self.convert_chooser.is_some()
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

    /// `--verbose`: how many of an IPC text's characters blik's text font cannot draw (a box on
    /// screen), and the first of them as a code point, never the text itself (T-392: the
    /// controller's U+2605 / U+2606 drew as boxes from eframe 0.37 until its emoji fonts came back,
    /// D-379).
    #[cfg(feature = "ipc")]
    pub(crate) fn log_missing_glyphs(&self, ctx: &egui::Context, what: &str, text: &str) {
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
}

impl eframe::App for App {
    /// eframe's own colour, not see-through: the window is one where an HDR video lies beneath it.
    #[cfg(target_os = "macos")]
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [12.0 / 255.0, 12.0 / 255.0, 12.0 / 255.0, 1.0]
    }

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
            // the Dock quits a window that is out of sight too, where `ui` does not run
            if cfg!(target_os = "macos") {
                if self.close_is_new(ctx) {
                    self.close_asked(ctx);
                }
                if self.quit_after_work {
                    self.polls(ctx);
                }
            }
        }
        #[cfg(all(target_os = "macos", feature = "video"))]
        if ctx.input(|i| i.viewport().visible()) == Some(false) {
            if let Some(v) = self.video.as_mut() {
                v.hide();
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
        self.wide.begin(ui.ctx());
        self.frame_ui(ui, Some(frame));
        self.wide.end();
        #[cfg(windows)]
        if let Some(c) = self.curtain.as_mut() {
            if c.drawn() {
                self.curtain = None;
            }
            ui.ctx().request_repaint();
        }
        self.note_pass(t0);
    }
}

impl App {
    /// The views that show colours past sRGB: one picture (T-460) and the comparison (T-527, D-438). The
    /// others put several pictures into the window's one colour space for little (the grid, the collage, a
    /// spread, a fade), and a LUT or the peaking marks are made for sRGB.
    fn may_be_wide(&self) -> bool {
        #[cfg(feature = "wasm")]
        let preview = self.lut_on.is_some() || self.peaking_on;
        #[cfg(not(feature = "wasm"))]
        let preview = false;
        self.host == Host::Window
            && self.collage.is_none()
            && self.spreads.is_none()
            && !preview
            && !self.tiles_on()
            && !(self.slideshow && self.slideshow_cfg.fade_ms.is_some())
    }

    /// What this view may show past sRGB: its kind, the settings and the screen. HDR only for one picture or
    /// video alone in the window (T-526, D-439).
    pub(crate) fn reach(&self) -> Reach {
        if !self.may_be_wide() {
            return Reach::default();
        }
        let r = self.wide.reach();
        Reach {
            // brightness and contrast are counted in numbers that HDR has another scale for (T-554)
            hdr: r.hdr && self.may_be_hdr(),
            ..r
        }
    }

    fn may_be_hdr(&self) -> bool {
        self.compare.is_none() && self.mode == Mode::Viewer && self.tone.is_plain()
    }

    /// Whether a video may be in HDR: on macOS it can be where a photo cannot.
    #[cfg(feature = "video")]
    pub(crate) fn video_hdr(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.may_be_wide() && self.may_be_hdr() && self.wide.video_hdr();
        #[cfg(not(target_os = "macos"))]
        self.reach().hdr
    }

    /// The space of this frame's window: of the pictures it shows, the one decoded past sRGB.
    pub(crate) fn frame_space(&mut self, ctx: &egui::Context) -> Space {
        use blik_core::colour::Colour;
        // not the screen: a wide picture still on it when HDR goes off is right until its new decode is there
        if !self.may_be_wide() {
            return Space::Srgb;
        }
        let mut ids: Vec<ItemId> = self.playlist.current_id().into_iter().collect();
        ids.extend(self.compare.iter().flat_map(|c| c.held()));
        let mut space = Space::Srgb;
        for r in ids.into_iter().filter_map(|id| self.prefetch.get(id)) {
            if r.space() != Space::Srgb && self.may_draw(r.space()) {
                space = r.space();
            }
            let colour = r.frames.colour.as_ref();
            if colour.is_some_and(|c| {
                c.space() != Space::Srgb
                    || matches!(c, Colour::Clipped(_) | Colour::HdrAsDecoded(_))
            }) {
                // the first picture past sRGB: say, and look for, what the compositor told of the screen
                self.wide.met(ctx);
            }
        }
        space
    }

    /// Whether this view can draw pixels of `space`, whatever the screen is now.
    pub(crate) fn may_draw(&self, space: Space) -> bool {
        match space {
            Space::Srgb => true,
            Space::Wide => self.may_be_wide(),
            Space::Hdr => self.may_be_wide() && self.compare.is_none() && self.tone.is_plain(),
        }
    }

    /// The decoded picture `id` when its pixels are sRGB; None as long as only its copy past sRGB is there.
    pub(crate) fn ready_srgb(&self, id: ItemId) -> Option<blik_core::prefetch::Ready> {
        self.prefetch.get(id).filter(|r| r.space() == Space::Srgb)
    }

    /// One frame of a blik view, drawn into `ui`: the whole window, or a view tile's rectangle inside
    /// the tiles window (T-208, D-260), which reads no keyboard of its own (the window feeds it) and
    /// leaves the window's title, close button, dropped files, tree and bars to the window.
    /// `frame` is None for a view tile: the tiles window renders its video frame earlier, in
    /// `tiles_frame`, where eframe's frame is at hand.
    ///
    /// Its order: what came in since the last one, the keys, the slideshow, then the picture with the bars
    /// around it and the dialogs over it.
    pub(crate) fn frame_ui(&mut self, ui: &mut egui::Ui, frame: Option<&mut eframe::Frame>) {
        let window = self.host == Host::Window;
        self.frame_start = Instant::now();
        self.waits.begin(self.frame_start);
        let ctx = &ui.ctx().clone();
        self.note_ask();
        // A video's frame, drawn into its texture before anything else paints (T-116); then the tiles'
        // cores, each drawing into its own texture (T-161), and the view tiles' videos (T-208).
        #[cfg(feature = "video")]
        if let Some(frame) = frame {
            self.video_frame(ctx, frame);
            self.note_shown_video();
            self.tiles_frame(ctx, frame);
            self.tiles_shown();
        }
        #[cfg(not(feature = "video"))]
        let _ = frame;
        if std::mem::take(&mut self.want_pending) {
            let r = if window {
                ctx.content_rect()
            } else {
                ui.max_rect()
            };
            self.first_limits(ctx, r);
        }
        if self.verbose && window {
            self.tally_repaints(ctx);
        }
        self.poll_clipboard();
        if window {
            self.take_dropped(ctx);
        }
        if self.checker && self.checker_tex.is_none() {
            self.checker_tex = Some(ctx.load_texture(
                "checker",
                checker_image(),
                egui::TextureOptions::NEAREST_REPEAT,
            ));
        }
        if !self.first_frame_done {
            self.note_first_frame(window);
        }
        // The grid's geometry BEFORE the keys, so a row/page move on the first grid frame (or right after a
        // resize) already knows the rows; the grid paints later this frame at the same size.
        if self.mode == Mode::Grid {
            let (w, h) = (
                ui.available_width() - self.tree.last_width,
                ui.available_height(),
            );
            self.grid_frame_h = h;
            grid::lay(self, w, h - self.grid_bars_h, ctx);
        }

        // macOS: `logic` did
        if window && !cfg!(target_os = "macos") && self.close_is_new(ctx) {
            self.close_asked(ctx);
        }

        let prompt_open = self.prompt_open();
        self.free_focus(ctx, window, prompt_open);
        // A context menu owns the keyboard while it is open (Escape closes it, arrows walk it); so does
        // the prompt's text field.
        let menu_open = egui::Popup::is_any_open(ctx) || prompt_open;
        let chords = if window {
            window_chords(ctx)
        } else {
            std::mem::take(&mut self.fed_chords)
        };
        if self.verbose && window {
            self.say_frame(&chords);
        }
        self.frame_prev_start = Some(self.frame_start);
        let owned = self.owners_take(&chords, ctx, menu_open);
        if self.run_keys(chords, ctx, owned) {
            return;
        }
        self.slideshow_tick(ui, ctx, window);

        self.layout(ui, ctx, window);
        self.dialogs(ctx);
        self.polls(ctx);
        // Keys and the slideshow may have moved what a controller observes (T-063).
        #[cfg(feature = "ipc")]
        self.ipc_sync_all(ctx);
        self.settle_status(ctx);
        if let Some(left) = self.waits.wake() {
            ctx.request_repaint_after(left);
        }
    }

    /// The first frame knows the window: bound the first decodes by it before asking for any, so a big
    /// JPEG paints first from its scaled decode (T-081). The draw region set later is at most this size,
    /// so it never asks for a second decode.
    fn first_limits(&mut self, ctx: &egui::Context, r: egui::Rect) {
        let ppp = ctx.pixels_per_point();
        self.limits = Limits {
            fit: (
                (r.width() * ppp).round().max(1.0) as u32,
                (r.height() * ppp).round().max(1.0) as u32,
            ),
            max_dim: self.max_tex,
            scaled_jpeg: self.jpeg_scaled_first_paint,
            strips: self.strip_detect,
            reach: self.reach(),
        };
        self.prefetch.set_limits(self.limits);
        self.refocus();
    }

    /// T-056: what asked for this frame, per second (`blik: why: main.rs:3100=30 ...`); an idle window
    /// draws no frame, so it prints nothing.
    fn tally_repaints(&mut self, ctx: &egui::Context) {
        for c in ctx.repaint_causes() {
            let file = c.file.rsplit('/').next().unwrap_or(c.file);
            self.repaint_tally.add(format!("{file}:{}", c.line));
        }
        let nr = (ctx.cumulative_frame_nr(), ctx.cumulative_pass_nr());
        if let Some(line) = self.repaint_tally.flush(Instant::now(), nr) {
            println!("blik: why: {line}");
        }
    }

    /// A clipboard copy finished: say how it went (T-008). Its thread wakes the window: some programs stay as long as
    /// the clipboard is theirs (T-623).
    fn poll_clipboard(&mut self) {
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
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.clipboard_rx = None,
            }
        }
    }

    /// Files dropped onto the window from outside (T-011); a drag from the grid onto the tree is a
    /// different path (egui's own drag and drop, `drop_onto`).
    fn take_dropped(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !dropped.is_empty() && !self.exit_dialog {
            if self.verbose {
                println!("blik: dropped {} path(s)", dropped.len());
            }
            self.open_dropped(dropped);
        }
    }

    /// The first frame is there: its line under `--verbose`, its event.
    fn note_first_frame(&mut self, window: bool) {
        self.first_frame_done = true;
        if !window {
            return;
        }
        if self.verbose {
            println!("blik: t_first_frame={}", self.started.elapsed().as_millis());
        }
        // T-399 (DESIGN 43.2): the window's first frame, ms from main()
        use blik_core::events::{emit, Event, Val};
        emit(
            Event::Start,
            &[
                ("ms", Val::Int(self.started.elapsed().as_millis() as i64)),
                ("v", Val::Word(env!("CARGO_PKG_VERSION"))),
            ],
        );
    }

    /// The window-close button: a ONE-FRAME flag. With changed targets, cancel it now and open the
    /// prompt; the prompt's own quit sets `quit_confirmed` so it is never cancelled in turn.
    fn close_asked(&mut self, ctx: &egui::Context) {
        if self.settings_hold() || self.wait_before_quit() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        } else if self.targets != self.targets_loaded {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.exit_dialog = true;
        } else {
            self.quit_confirmed = true;
        }
    }

    /// Nothing may hold egui's own widget focus (a menu button from last frame, a scrollbar): its focus
    /// traversal would swallow Tab / arrows / Escape before the app saw them (spike S6 gotcha 3). The one
    /// exception is the "new folder" text field while its prompt is up.
    fn free_focus(&self, ctx: &egui::Context, window: bool, prompt_open: bool) {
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
    }

    /// `--verbose` (T-187): when this frame started, the gap since the last one and the key events it took
    /// (presses, repeats), so a riffle on a real screen shows where its steps go (counts and times only).
    /// The window's frames only: a view tile is part of one.
    fn say_frame(&self, chords: &[(KeyChord, bool)]) {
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

    /// What is up over the picture takes the keys first; true when something did. Each says so from before
    /// its keys ran: the Enter that applies a crop closes it, and must not reach the commands in the same
    /// frame (it toggled the grid right after a crop wrote).
    fn owners_take(
        &mut self,
        chords: &[(KeyChord, bool)],
        ctx: &egui::Context,
        menu_open: bool,
    ) -> bool {
        self.recent_keys(chords);
        self.exit_keys(chords, ctx);
        let mut owned = menu_open;
        owned |= self.help_keys(chords);
        owned |= self.stats_keys(chords);
        owned |= self.fail_keys(chords, ctx);
        owned |= self.bulk_keys(chords, ctx);
        owned |= self.open_with_keys(chords, ctx);
        owned |= self.chooser_keys(chords, ctx);
        owned |= self.crop_keys(chords, ctx, menu_open);
        owned |= self.rename_keys(chords, ctx, menu_open);
        owned |= self.fix_keys(chords, ctx, menu_open);
        owned |= self.first_run_keys(chords, ctx);
        self.dialog_keys(chords);
        owned
    }

    /// The recent-folders picker owns the keyboard while it is up.
    fn recent_keys(&mut self, chords: &[(KeyChord, bool)]) {
        if !self.exit_dialog && self.tree.recent_open() {
            let mut chosen = None;
            for (chord, _) in chords {
                if let Some(dir) = self.tree.recent_key(chord.key) {
                    chosen = Some(dir);
                }
            }
            if let Some(dir) = chosen {
                self.open_folder(dir, false);
            }
        }
    }

    /// So does the exit prompt: s / f / Escape, nothing else.
    fn exit_keys(&mut self, chords: &[(KeyChord, bool)], ctx: &egui::Context) {
        if self.exit_dialog {
            for (chord, _) in chords {
                match chord.key {
                    Key::Char('s') if chord.mods == Mods::NONE => self.save_targets_and_quit(ctx),
                    Key::Char('f') if chord.mods == Mods::NONE => self.quit_now(ctx),
                    Key::Esc => self.exit_dialog = false,
                    _ => {}
                }
            }
        }
    }

    /// The key help: Esc or a help key closes it, nothing else runs.
    fn help_keys(&mut self, chords: &[(KeyChord, bool)]) -> bool {
        let help_owned_keys = self.help.is_some();
        if let Some(mode) = self.help.filter(|_| !self.exit_dialog) {
            for (chord, repeat) in chords {
                if !repeat
                    && (chord.key == Key::Esc
                        || self.keymap.lookup(mode, chord) == Some(Command::Help))
                {
                    self.help = None;
                }
            }
        }
        help_owned_keys
    }

    /// The stats report's box: Esc closes it (T-339).
    fn stats_keys(&mut self, chords: &[(KeyChord, bool)]) -> bool {
        let stats_owned_keys = self.stats_shown();
        if stats_owned_keys
            && !self.exit_dialog
            && chords
                .iter()
                .any(|(chord, repeat)| !repeat && chord.key == Key::Esc)
        {
            self.close_stats();
        }
        stats_owned_keys
    }

    /// The box on a picture that cannot open (T-459).
    fn fail_keys(&mut self, chords: &[(KeyChord, bool)], ctx: &egui::Context) -> bool {
        let fail_owned_keys = self.failure_up();
        if fail_owned_keys && !self.exit_dialog {
            self.failure_keys(chords, ctx);
        }
        fail_owned_keys
    }

    /// The bulk rotate prompt (T-046): Enter all, s lossless only, Esc cancel.
    fn bulk_keys(&mut self, chords: &[(KeyChord, bool)], ctx: &egui::Context) -> bool {
        let bulk_owned_keys = self.bulk_prompt.is_some();
        if bulk_owned_keys && !self.exit_dialog {
            for (chord, repeat) in chords {
                if *repeat || self.bulk_prompt.is_none() {
                    continue;
                }
                match chord.key {
                    Key::Esc => {
                        self.bulk_prompt = None;
                        self.status = Some("bulk rotate / flip cancelled".to_string());
                    }
                    Key::Enter if self.jpeg_lossy_fallback => self.confirm_bulk(true, ctx),
                    Key::Char('s') if !chord.mods.ctrl && !chord.mods.alt => {
                        self.confirm_bulk(false, ctx)
                    }
                    _ => {}
                }
            }
        }
        bulk_owned_keys
    }

    /// The open-with chooser (T-021): 1-9 / a-z pick an entry, Esc closes.
    fn open_with_keys(&mut self, chords: &[(KeyChord, bool)], ctx: &egui::Context) -> bool {
        let menu_owned_keys = self.open_menu.is_some();
        if menu_owned_keys && !self.exit_dialog {
            for (chord, repeat) in chords {
                if *repeat || self.open_menu.is_none() {
                    continue;
                }
                match chord.key {
                    Key::Esc => self.open_menu = None,
                    Key::Char(c) if !chord.mods.ctrl && !chord.mods.alt && !chord.mods.super_ => {
                        let len = self.open_menu.as_ref().map_or(0, Vec::len);
                        if let Some(i) = blik_core::open_with::pick_index(c).filter(|i| *i < len) {
                            self.pick_open_with(i, ctx);
                        }
                    }
                    _ => {}
                }
            }
        }
        menu_owned_keys
    }

    /// The convert chooser and the video's.
    fn chooser_keys(&mut self, chords: &[(KeyChord, bool)], ctx: &egui::Context) -> bool {
        let chooser_owned_keys = self.convert_chooser.is_some() || self.video_chooser_up();
        if chooser_owned_keys && !self.exit_dialog {
            for (chord, repeat) in chords {
                if *repeat || !(self.convert_chooser.is_some() || self.video_chooser_up()) {
                    continue;
                }
                #[cfg(feature = "video")]
                if self.video_chooser {
                    self.video_chooser_key(chord, ctx);
                    continue;
                }
                match chord.key {
                    Key::Up | Key::Down => {
                        let last = blik_core::encode::CHOICES.len() - 1;
                        let step = |i: usize| match chord.key {
                            Key::Up => i.saturating_sub(1),
                            _ => (i + 1).min(last),
                        };
                        self.convert_chooser = self.convert_chooser.map(step);
                    }
                    Key::Enter => {
                        if let Some(i) = self.convert_chooser {
                            self.pick_format(i, ctx);
                        }
                    }
                    Key::Esc => {
                        self.convert_chooser = None;
                        self.status = Some("convert cancelled".to_string());
                    }
                    Key::Char(c) if !chord.mods.ctrl && !chord.mods.alt && !chord.mods.super_ => {
                        if let Some(i) = blik_core::encode::chooser_pick(c, chord.mods.shift) {
                            self.pick_format(i, ctx);
                        }
                    }
                    _ => {}
                }
            }
        }
        chooser_owned_keys
    }

    /// Crop mode: Enter writes, Escape cancels, everything else is ignored (no quit-on-Esc surprise, no
    /// navigation under the overlay).
    fn crop_keys(
        &mut self,
        chords: &[(KeyChord, bool)],
        ctx: &egui::Context,
        menu_open: bool,
    ) -> bool {
        let crop_owned_keys = self.crop.is_some();
        if crop_owned_keys && !self.exit_dialog && !menu_open {
            for (chord, repeat) in chords {
                if *repeat {
                    continue;
                }
                match chord.key {
                    Key::Enter => self.apply_crop(ctx),
                    Key::Esc => {
                        self.crop = None;
                        self.status = Some("crop cancelled".to_string());
                    }
                    _ => {}
                }
            }
        }
        crop_owned_keys
    }

    /// F2's plan while it waits (T-227): Enter renames, any other key drops it.
    fn rename_keys(
        &mut self,
        chords: &[(KeyChord, bool)],
        ctx: &egui::Context,
        menu_open: bool,
    ) -> bool {
        let rename_owned_keys = self.rename_waits();
        if rename_owned_keys && !self.exit_dialog && !menu_open {
            if let Some((chord, _)) = chords.iter().find(|(_, repeat)| !repeat) {
                self.rename_key(chord.key == Key::Enter && chord.mods == Mods::NONE, ctx);
            }
        }
        rename_owned_keys
    }

    /// A fix verb's confirm line, the same way (T-337): a fresh Enter runs it.
    fn fix_keys(
        &mut self,
        chords: &[(KeyChord, bool)],
        ctx: &egui::Context,
        menu_open: bool,
    ) -> bool {
        let fix_owned_keys = self.fix_confirm.is_some();
        if fix_owned_keys && !self.exit_dialog && !menu_open {
            if let Some((chord, _)) = chords.iter().find(|(_, repeat)| !repeat) {
                self.fix_key(chord.key == Key::Enter && chord.mods == Mods::NONE, ctx);
            }
        }
        fix_owned_keys
    }

    /// The first-run question (D-125): 1-4 show a mode behind it, 5-7 pick a cat, Enter writes both, Esc writes
    /// minimal (H-59) and leaves the icon.
    fn first_run_keys(&mut self, chords: &[(KeyChord, bool)], ctx: &egui::Context) -> bool {
        let first_run_owned_keys = self.first_run;
        if first_run_owned_keys && !self.exit_dialog {
            for (chord, repeat) in chords {
                if *repeat || !self.first_run || chord.mods != Mods::NONE {
                    continue;
                }
                match chord.key {
                    Key::Char(c @ '1'..='4') => {
                        let i = c as usize - '1' as usize;
                        self.preview_first_run(blik_core::chrome::Chrome::ALL[i]);
                    }
                    Key::Char(c @ '5'..='7') if self.cats.ask => {
                        self.preview_icon(blik_core::icon::Icon::ALL[c as usize - '5' as usize]);
                    }
                    Key::Enter => self.answer_first_run(true, ctx),
                    Key::Esc => self.answer_first_run(false, ctx),
                    _ => {}
                }
            }
        }
        first_run_owned_keys
    }

    /// The file picker (T-079) takes every key but Esc, which closes it in one press (egui's text field
    /// would take the first Esc to leave the name field).
    fn dialog_keys(&mut self, chords: &[(KeyChord, bool)]) {
        if self.dialog.is_some()
            && chords
                .iter()
                .any(|(c, repeat)| !repeat && c.key == Key::Esc && c.mods == Mods::NONE)
        {
            let _closed = self.close_dialog();
            if self.verbose {
                println!("blik: dialog cancelled");
            }
        }
    }

    /// Something is up that takes the keys: a chord before this one, in the same frame, may have opened it. `:` and Delete
    /// from one stalled moment put a picture into the trash (T-621).
    fn keys_taken(&self) -> bool {
        self.prompt_open()
            || self.exit_dialog
            || self.quit_confirmed
            || self.crop.is_some()
            || self.convert_chooser.is_some()
            || self.video_chooser_up()
            || self.open_menu.is_some()
            || self.bulk_prompt.is_some()
            || self.help.is_some()
            || self.stats_shown()
            || self.failure_up()
            || self.first_run
            || self.rename_waits()
            || self.fix_confirm.is_some()
    }

    /// Each chord looked up and its command run. A held key's auto-repeat only drives movement-like
    /// commands (`Command::repeats`): riffle / zoom / pan repeat, cull never does. True: blik quits.
    fn run_keys(
        &mut self,
        chords: Vec<(KeyChord, bool)>,
        ctx: &egui::Context,
        owned: bool,
    ) -> bool {
        // The tree's own table while the panel has the focus; the content's table otherwise.
        let key_mode = self.key_mode();
        for (chord, repeat) in chords {
            if owned || self.keys_taken() {
                break;
            }
            if self.run_key(chord, repeat, key_mode, ctx) {
                return true;
            }
        }
        self.key_now = None;
        false
    }

    /// One chord, true when it made blik quit.
    fn run_key(
        &mut self,
        chord: KeyChord,
        repeat: bool,
        key_mode: Mode,
        ctx: &egui::Context,
    ) -> bool {
        // an open list of the video's strip moves, picks and closes by its own keys (T-496)
        #[cfg(feature = "video")]
        if self.strip_list_takes(&chord) {
            return false;
        }
        self.key_now = Some(chord);
        if !repeat {
            self.presses += 1;
            // Esc ends a crop's wait for its picture (T-508) and does nothing else
            if chord.key == Key::Esc && chord.mods == Mods::NONE && self.end_crop_wait() {
                ctx.request_repaint();
                return false;
            }
            // it ends the read of a large folder (T-626) and does nothing else
            if chord.key == Key::Esc && chord.mods == Mods::NONE && self.end_folder_read() {
                ctx.request_repaint();
                return false;
            }
            // Esc takes the card of the list's end away (T-458) and does nothing else
            if chord.key == Key::Esc && chord.mods == Mods::NONE && self.list_end.is_some() {
                ctx.request_repaint();
                return false;
            }
        }
        // Esc hides the F10 menu bar before it reaches the keymap (where it may quit).
        if self.menu_bar_shown && chord.key == Key::Esc && chord.mods == Mods::NONE {
            self.toggle_menu_bar(ctx);
            return false;
        }
        // A controller's `keybind` (T-063) owns its key while bound, over blik's own binding.
        #[cfg(feature = "ipc")]
        if self.ipc_key(&chord, repeat, ctx) {
            return self.quit_confirmed;
        }
        // T-388 (D-375): any key but close-all's own keeps the tiles the question asked about,
        // and does nothing else
        #[cfg(feature = "video")]
        if key_mode == Mode::Tiles
            && self.keymap.lookup(Mode::Tiles, &chord) != Some(Command::TilesCloseAll)
            && self.tiles_close_all_keep()
        {
            return false;
        }
        // T-390 (D-374): Esc closes an open more list first, and does nothing else
        #[cfg(feature = "video")]
        if key_mode == Mode::Tiles
            && chord.key == Key::Esc
            && chord.mods == Mods::NONE
            && self.tiles_more_close()
        {
            return false;
        }
        // Video tiles (T-161, D-226): the focused tile's mpv takes every key blik does not keep.
        #[cfg(feature = "video")]
        if key_mode == Mode::Tiles && self.tiles_key(&chord, repeat) {
            return false;
        }
        // A collage cell's video full size (T-209, D-262): Enter back to the page, w / Esc out of
        // the collage, as on a picture; [keys.video] would open the grid or quit.
        #[cfg(feature = "video")]
        if key_mode == Mode::Video && self.collage.is_some() {
            if let Some(cmd) = self.keymap.collage_video_takes(&chord) {
                if !repeat {
                    self.collage_command(cmd);
                }
                return false;
            }
        }
        // A video (T-116, D-180): mpv takes every key blik does not keep.
        #[cfg(feature = "video")]
        if key_mode == Mode::Video && self.video_key(&chord, repeat, ctx) {
            return self.quit_confirmed;
        }
        if let Some(cmd) = self.keymap.lookup(key_mode, &chord) {
            if repeat && !cmd.repeats() {
                return false;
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
                return false;
            }
            if cmd == Command::CompareBlink {
                self.compare_blink = self.compare.as_ref().map(|_| chord.key);
            }
            let before = self.playlist.cursor();
            self.key_held = repeat;
            self.execute(cmd, ctx);
            self.key_held = false;
            if self.quit_confirmed {
                return true;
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
        false
    }

    /// Slideshow: while on, advance on each interval and schedule the next wake. Off => no repaint queued,
    /// so idle CPU stays ~0 (the reactive model). Works in either mode. A socket's `pause` and
    /// `loop-file inf` hold it without switching it off.
    fn slideshow_tick(&mut self, ui: &egui::Ui, ctx: &egui::Context, window: bool) {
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
        // end rule moves on, and the next picture gets its full interval (the media library organizer's
        // handoff 2026-10-17). One that cannot play has no end: it gets a picture's time (audit entry 11).
        let plays = self.video_shown().is_some() && !self.video_fails();
        if self.slideshow && !self.loop_hold && !plays {
            let interval = self.slide_interval();
            if self.slide_timer.due(now, interval) {
                if self.current_decoding() {
                    // D-191: a picture's interval runs while it shows; a strip's height comes only
                    // with its decode
                    self.slide_timer.restart(now);
                } else if self.collage_videos_wait() {
                    // D-262: a video cell is replaced only after one full play; its frames wake us
                } else if !self.strip_slide(now) {
                    self.slideshow_advance();
                }
            } else {
                self.strip_glide = None;
            }
            if self.slideshow && !self.slide_timer.paused() {
                // the last screen's time is another than the one that brought it up
                let mut wake = self.slide_timer.left(Instant::now(), self.slide_interval());
                if self.collage_videos_wait() {
                    wake = wake.max(Duration::from_millis(100));
                }
                // The progress bar moves: at most 30 repaints a second while it shows (D-138).
                if self.progress_shows(ctx) {
                    wake = wake.min(Duration::from_millis(33));
                }
                ctx.request_repaint_after(wake);
            }
        }
    }

    /// The bars, the tree panel (when shown), then the content. Focus follows a primary press by LOCATION
    /// (never "last egui focus"): a press in the panel focuses the tree, a press in the content the content.
    fn layout(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, window: bool) {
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
            self.draw_chrome(ui, ctx);
            self.draw_grid_line(ui, ctx);
        }
        // the tiles take the whole window (T-161): the tree stays hidden under them
        let tree_shown = self.tree.open && !self.tiles_on() && window;
        if tree_shown {
            // egui keeps the width an edge was dragged to by the name: another `[tree] width` is another panel
            let name = egui::Id::unique(("tree_panel", self.tree.width as u32));
            let inner = egui::Panel::left(name)
                .resizable(true)
                .default_size(self.tree.width)
                .min_size(160.0)
                .frame(
                    egui::Frame::NONE
                        .fill(color(self.palette.panel_background))
                        .inner_margin(egui::Margin::same(4)),
                )
                .show(ui, |ui| tree_rows::draw(self, ui, ctx));
            self.tree.last_width = inner.response.rect.width();
            if pressed_at.is_some_and(|p| inner.response.rect.contains(p)) {
                self.tree.focus = Focus::Tree;
            }
        }
        if window {
            self.draw_filter_bar(ui, ctx);
        }
        let inner = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.content(ui, ctx));
        if tree_shown && pressed_at.is_some_and(|p| inner.response.rect.contains(p)) {
            self.tree.focus = Focus::Content;
        }
    }

    /// Everything that opens over the picture, each drawn only while it is open.
    fn dialogs(&mut self, ctx: &egui::Context) {
        tree_rows::draw_drag_ghost(ctx);
        self.show_context_menu(ctx);
        tree::show_prompt(self, ctx);
        tree::show_recent(self, ctx);
        self.show_exit_dialog(ctx);
        self.show_convert_chooser(ctx);
        #[cfg(feature = "video")]
        self.show_video_chooser(ctx);
        self.show_bulk_prompt(ctx);
        self.show_open_menu(ctx);
        self.poll_watch(ctx);
        self.show_shrink_prompt(ctx);
        self.show_help(ctx);
        self.show_stats(ctx);
        self.show_failure(ctx);
        self.show_palette(ctx);
        self.show_settings(ctx);
        self.free_keys(ctx);
        self.show_first_run(ctx);
        self.show_dialog(ctx);
    }

    /// The window is asked to close, and not by blik itself.
    fn close_is_new(&self, ctx: &egui::Context) -> bool {
        ctx.input(|i| i.viewport().close_requested()) && !self.quit_confirmed
    }

    /// What ran beside the window since the last frame: its results.
    fn polls(&mut self, ctx: &egui::Context) {
        self.poll_saves();
        self.poll_folder_read();
        self.poll_export();
        self.poll_png_copy();
        self.poll_png_backs(ctx);
        #[cfg(feature = "video")]
        self.poll_video_tool();
        self.poll_bulk(ctx);
        self.poll_cull(ctx);
        self.poll_sharpness(ctx);
        self.poll_bursts(ctx);
        self.poll_filter(ctx);
        self.poll_folder_watch();
        self.poll_rename();
        self.quit_if_asked(ctx);
        if let Some((_, line)) = &self.fix_confirm {
            // the confirm line stays on the plate while it waits
            self.status = Some(line.clone());
        }
        self.poll_info_facts();
        self.poll_book();
        self.poll_edit(ctx);
        self.poll_undo(ctx);
    }
}

/// This frame's key presses as chords, and whether each is a held key's repeat.
fn window_chords(ctx: &egui::Context) -> Vec<(KeyChord, bool)> {
    event_chords(ctx).into_iter().flatten().collect()
}

/// For each event of this frame the key it is, if it is one. RAW events, not the filtered `i.events`: egui's focus
/// traversal claims Tab.
pub(crate) fn event_chords(ctx: &egui::Context) -> Vec<Option<(KeyChord, bool)>> {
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
            .map(|ev| match ev {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.shift
                    && ((*key == egui::Key::Comma && lt) || (*key == egui::Key::Period && gt)) =>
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
                    mods.shift &= !k.is_typed_sign();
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
                // on Windows it makes a Cut of shift+Delete (DESIGN 47)
                egui::Event::Cut if cfg!(windows) && i.modifiers.shift => Some((
                    KeyChord::new(
                        Key::Delete,
                        Mods {
                            shift: true,
                            ..Mods::NONE
                        },
                    ),
                    false,
                )),
                // the same with ctrl+x, everywhere
                egui::Event::Cut => Some((
                    KeyChord::new(
                        Key::Char('x'),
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
}

/// Repaint causes counted per second (T-056): `add` each cause of a frame, `flush` once a second has
/// passed gives `file:line=count ... (frames F, passes P)` (most frequent first; the frames and egui
/// passes drawn since the last line, T-126) or nothing when no cause came in. A frame egui adds by
/// itself (the second "settle" frame of a `request_repaint()`) has no cause of its own: only the
/// frame count shows it.
pub(crate) struct RepaintTally {
    since: Instant,
    counts: BTreeMap<String, u32>,
    /// egui's cumulative frame and pass numbers at the last line.
    nr: (u64, u64),
}

impl RepaintTally {
    pub(crate) fn new(now: Instant) -> Self {
        RepaintTally {
            since: now,
            counts: BTreeMap::new(),
            nr: (0, 0),
        }
    }

    pub(crate) fn add(&mut self, cause: String) {
        *self.counts.entry(cause).or_insert(0) += 1;
    }

    /// `nr`: egui's `cumulative_frame_nr()` and `cumulative_pass_nr()` now.
    pub(crate) fn flush(&mut self, now: Instant, nr: (u64, u64)) -> Option<String> {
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
pub(crate) fn to_core_key(k: egui::Key) -> Option<Key> {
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
        E::Quote => Key::Char('\''),
        E::Backslash => Key::Char('\\'),
        E::Backtick => Key::Char('`'),
        E::Pipe => Key::Char('|'),
        // a key of its own on a French keyboard; shift+1 comes as the digit (held_keys.rs)
        E::Exclamationmark => Key::Char('!'),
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
        E::F13 => Key::F(13),
        E::F14 => Key::F(14),
        E::F15 => Key::F(15),
        E::F16 => Key::F(16),
        E::F17 => Key::F(17),
        E::F18 => Key::F(18),
        E::F19 => Key::F(19),
        E::F20 => Key::F(20),
        E::F21 => Key::F(21),
        E::F22 => Key::F(22),
        E::F23 => Key::F(23),
        E::F24 => Key::F(24),
        _ => return None,
    })
}

/// Map egui modifiers to blik-core's. egui does not report the Linux Super/Logo key, so `super_` stays false.
pub(crate) fn to_core_mods(m: egui::Modifiers) -> Mods {
    Mods {
        // a Mac's Cmd, which no other system sets, does what ctrl does
        ctrl: m.ctrl || m.mac_cmd,
        alt: m.alt,
        shift: m.shift,
        super_: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-626 (the audit's 23): what a config can name, the window sends. `<` and `>` come from the typed text.
    #[test]
    fn every_key_a_config_can_name_is_sent() {
        let sent: Vec<Key> = egui::Key::ALL
            .iter()
            .filter_map(|k| to_core_key(*k))
            .collect();
        let named = (' '..='~')
            .map(|c| c.to_string())
            .chain((1..=24).map(|n| format!("f{n}")));
        for name in named {
            let Ok(chord) = name.parse::<KeyChord>() else {
                continue;
            };
            let comes = sent.contains(&chord.key) || matches!(name.as_str(), "<" | ">");
            assert_eq!(comes, chord.key.is_sent(), "{name}");
        }
    }

    #[test]
    fn a_macs_cmd_is_ctrl() {
        let cmd = egui::Modifiers::MAC_CMD;
        assert!(to_core_mods(cmd).ctrl && !to_core_mods(egui::Modifiers::ALT).ctrl);
    }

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
    fn a_menu_row_shows_the_key_of_the_mode_its_command_is_for() {
        let keys = Keys::new(&Keymap::defaults());
        let viewer = |c| keys.shown(Mode::Viewer, c, true);
        assert_eq!(viewer(Command::Trash), "delete");
        // over the picture the rows of the other modes are grey, with the key they have there
        for (mode, cmd) in [
            (Mode::Compare, Command::CompareSwap),
            (Mode::Collage, Command::CollageMore),
            (Mode::Tiles, Command::TileFill),
            (Mode::Grid, Command::BurstFold),
        ] {
            assert!(!keys.of(mode, cmd).is_empty(), "{}", cmd.name());
            assert_eq!(
                keys.shown(Mode::Viewer, cmd, false),
                keys.of(mode, cmd),
                "{}",
                cmd.name()
            );
        }
        // the picture's zoom key is mpv's over a video
        assert_eq!(keys.of(Mode::Video, Command::RotateCW), "");
        assert!(!viewer(Command::RotateCW).is_empty());
        assert_eq!(keys.shown(Mode::Video, Command::RotateCW, true), "");
        // no key anywhere
        assert_eq!(viewer(Command::StripMarked), "");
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
}
