//! A video in the viewer: its frame, its keys, play and pause, what its information lines say.

#[cfg(feature = "video")]
use super::frame::mouse_button;
#[cfg(feature = "video")]
use super::picture_view::ViewHeld;
use crate::App;
#[cfg(feature = "video")]
use crate::{color, fmt_mtime_utc, video};
#[cfg(feature = "video")]
use crate::{info_panel, style};
#[cfg(feature = "video")]
use blik_core::colour::Space;
#[cfg(feature = "video")]
use blik_core::{units, Command, Key, KeyChord, Mods};
use blik_core::{Mode, Source};
#[cfg(feature = "video")]
use eframe::egui;
use std::path::{Path, PathBuf};
#[cfg(any(feature = "ipc", feature = "video"))]
use std::time::Duration;
use std::time::Instant;

/// The file of `src` when it is a video blik plays (a local file with a video extension, T-116).
pub(crate) fn video_path(src: &Source) -> Option<&Path> {
    src.path()
        .filter(|p| cfg!(feature = "video") && blik_core::scan::is_video(p))
}

/// The video shown, when it cannot play.
#[cfg(feature = "video")]
pub(crate) struct CannotPlay {
    path: PathBuf,
    /// What its plate says.
    why: String,
    since: Instant,
}

/// Where a blik view draws (T-208, D-260): the whole window, or one tile of the tiles window (its
/// number in the open order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// a view tile is made only through the socket (video_tiles' `socket` module)
#[cfg_attr(not(all(feature = "video", feature = "ipc")), allow(dead_code))]
pub(crate) enum Host {
    Window,
    Tile(usize),
}

impl App {
    /// The shown video's `i` lines, made again at most once a second (D-274); `--verbose` prints them
    /// when they change, for the headless check.
    #[cfg(feature = "video")]
    pub(crate) fn video_info_lines(&mut self) -> info_panel::Lines {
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
                // T-526: an HDR video whose window is not in HDR is tone-mapped
                F::Colour => (!v.in_hdr()).then(|| " -> SDR".to_string()),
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
            println!("blik: video info: {}", info_panel::said(&lines));
        }
        self.video_info = Some((Instant::now(), lines.clone()));
        lines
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

    /// The slideshow waits for a video cell's one full play (T-209, D-262); never without videos.
    pub(crate) fn collage_videos_wait(&self) -> bool {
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
        if self
            .fill_held
            .as_ref()
            .is_some_and(|h| h.video_paused.is_some())
        {
            return;
        }
        // a core that is not up yet, or a video a controller loads meanwhile, is held once it says how it is
        let (video_paused, video_muted) =
            match self.video.as_ref().and_then(|v| Some((v, v.paused()?))) {
                Some((v, paused)) => {
                    let muted = mute.then(|| v.muted() == Some(true));
                    v.set_soon("pause", "yes");
                    if mute {
                        v.set_soon("mute", "yes");
                    }
                    (Some(paused), muted)
                }
                None => (None, None),
            };
        if let Some(h) = self.fill_held.as_mut() {
            (h.video_paused, h.video_muted) = (video_paused, video_muted);
            return;
        }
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

    /// The current file when it is a video the viewer shows whole (not the grid, the compare view, the
    /// collage or a crop): it plays through libmpv (T-116).
    pub(crate) fn video_shown(&self) -> Option<PathBuf> {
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
    pub(crate) fn tiles_view_prompt_open(&self) -> bool {
        false
    }

    pub(crate) fn tiles_on(&self) -> bool {
        #[cfg(feature = "video")]
        return self.video_tiles.is_some();
        #[cfg(not(feature = "video"))]
        return false;
    }

    /// Before the frame draws: start the mpv core on the first video, load the current one, draw its
    /// frame into the texture `video_content` shows; leaving a video stops it (T-116, D-180).
    #[cfg(feature = "video")]
    pub(crate) fn video_frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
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
        if self.plays_not(&path, ctx) {
            if let Some(v) = self.video.as_mut() {
                v.stop();
            }
            self.video_tex = None;
            return;
        }
        if self.video.is_none() && self.video_err.is_none() {
            self.start_core(ctx);
        }
        if self.video.as_ref().is_some_and(|v| v.shut_down()) {
            // mpv's own quit (a binding or a script): blik follows, as the mpv window would close.
            // The last frame stays up until the window goes (T-415: clearing it drew "starting the
            // video" over black for as long as the exit took; the texture is blik's own framebuffer,
            // alive until `close`)
            self.request_quit(ctx);
            return;
        }
        if self.video.is_none() {
            self.video_tex = None;
            return;
        }
        if self.core_went_elsewhere(ctx) {
            return;
        }
        self.load_shown_video(&path);
        if self.cannot_play.is_some() {
            ctx.request_repaint();
            return;
        }
        self.follow_core_fullscreen(ctx);
        self.say_core_screenshot();
        if !self.draw_video(ctx, frame) {
            return;
        }
        // D-184: the end goes on to the next file by itself (once per load); "stay" leaves it to Right
        let goes_on = self.video_at_end == blik_core::config::VideoEnd::Next
            || self.vid_strip.loop_list
            || self.vid_strip.order.shuffle;
        if goes_on && self.video.as_mut().is_some_and(video::Video::take_end) {
            if self.verbose {
                println!("blik: video end, next");
            }
            self.video_end(ctx);
            return;
        }
        self.say_video_hints();
    }

    /// Whether `path` is known not to play: an EDL blik refused (T-157, D-211), or a file libmpv gave up on. Another
    /// file forgets it, so it is read again next time.
    #[cfg(feature = "video")]
    fn plays_not(&mut self, path: &Path, ctx: &egui::Context) -> bool {
        self.cannot_play.take_if(|c| c.path != path);
        let id = self.playlist.current().map(|it| it.id);
        self.video_from_end.take_if(|from| Some(*from) != id);
        let Some(c) = self.cannot_play.as_ref() else {
            return false;
        };
        // the end of the video before it led here, so nobody is there to press a key: the list goes on after a
        // slide's time, as past a picture that cannot be shown. A slideshow has its own clock (`slideshow_tick`)
        if self.video_from_end.is_some() && !self.slideshow {
            match self.slide_interval().checked_sub(c.since.elapsed()) {
                Some(left) if !left.is_zero() => ctx.request_repaint_after(left),
                _ => {
                    self.video_from_end = None;
                    self.after_video();
                    ctx.request_repaint();
                }
            }
        }
        true
    }

    /// Whether a video is shown that cannot play: the file cannot, or there is no player. It counts as a picture that
    /// cannot be shown: a slideshow goes on after its time, and the keys are the viewer's, not mpv's.
    pub(crate) fn video_fails(&self) -> bool {
        #[cfg(feature = "video")]
        return self.video_shown().is_some_and(|p| {
            self.video_err.is_some() || self.cannot_play.as_ref().is_some_and(|c| c.path == p)
        });
        #[cfg(not(feature = "video"))]
        false
    }

    /// The viewer's own core, or why there is none.
    #[cfg(feature = "video")]
    fn start_core(&mut self, ctx: &egui::Context) {
        let made = match &self.video_setup {
            None => Err(video::need_glow().to_string()),
            Some(setup) => video::Video::new(
                setup,
                ctx,
                &self.mpv_cfg,
                match self.single_ui {
                    blik_core::config::SingleUi::Uosc => video::Role::Viewer,
                    blik_core::config::SingleUi::Blik => video::Role::Strip,
                },
                self.mpv_cfg.log_file.as_deref(),
                &Default::default(),
                self.verbose,
            ),
        };
        match made {
            Ok(v) => {
                // D-244: under keep-open, mpv's keyframe seek past the end (Right, Up) lands on
                // the last keyframe paused, with eof-reached false, so no end ever comes; with
                // keep-open-pause=no the tail plays to the real end and the end rule acts. A
                // controller keeps mpv's default, as it runs mpv itself (keep-open=yes).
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

    /// The core went to another file by itself: blik's list follows it, or blik's file plays again. True
    /// when it did, and this frame has nothing more to do.
    ///
    /// T-353: uosc's prev / next pressed before blik's neighbours were in loaded the folder's file in the
    /// core itself.
    #[cfg(feature = "video")]
    fn core_went_elsewhere(&mut self, ctx: &egui::Context) -> bool {
        let Some(v) = self.video.as_mut() else {
            return false;
        };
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
            return true;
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
            return true;
        }
        false
    }

    /// The shown file into the core when it is not there yet, with its neighbours for uosc's prev / next.
    ///
    /// A slideshow has one pause, mpv's way (the media library organizer's handoff 2026-10-17): a
    /// video it reaches plays unless the slideshow is paused (libmpv's `pause` outlives a
    /// loadfile), and a pause made on the video (space, a click, IPC) is the slideshow's. Not at
    /// the end: keep-open pauses there.
    #[cfg(feature = "video")]
    fn load_shown_video(&mut self, path: &Path) {
        let at = self.playlist.cursor();
        // files only: libmpv would fetch an address by itself, past `[plugins] http` and its limits (T-565)
        let near = |i: Option<usize>| {
            let p = self.playlist.items().get(i?)?.source.path()?;
            Some(p.as_os_str().to_owned())
        };
        // only for a new load (`load` ignores them otherwise)
        let fresh = self.video.as_ref().is_some_and(|v| !v.is_current(path));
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
        let loaded = v.load(path, prev.as_deref(), next.as_deref());
        let refused = v.refusal();
        let broken = v.take_broken();
        let why = match (&refused, broken) {
            (Some(why), _) => Some(format!("cannot open: {why}")),
            (None, Some(why)) => {
                let name = path.file_name().unwrap_or(path.as_os_str());
                Some(format!("cannot play {}: {why}", name.to_string_lossy()))
            }
            (None, None) => None,
        };
        if let Some(why) = why {
            v.stop();
            if self.verbose {
                if let Some(why) = refused {
                    println!("blik: edl refused: {why}");
                }
                println!("blik: video {why}");
            }
            self.alert(why.clone());
            self.cannot_play = Some(CannotPlay {
                path: path.to_path_buf(),
                why,
                since: Instant::now(),
            });
            // the frame of the file before leaves the window
            self.video_tex = None;
            self.slide_timer.restart(Instant::now());
        } else if loaded {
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
    }

    /// T-196: mpv's f and double click set libmpv's `fullscreen` (D-180 hands them over); the
    /// window follows it, and libmpv hears the window's own changes (F11, Esc's fullscreen_off,
    /// sway), so its f cycles from the window's state. A new core's first value only sets the
    /// baseline: the window's state is told to it at once.
    /// In a view tile (T-341, D-334) the core is windowed whatever the window is: a cell is not the
    /// screen, so uosc's `progress=windowed` bar shows; its f toggles the tiles window and the core
    /// is told back.
    #[cfg(feature = "video")]
    fn follow_core_fullscreen(&mut self, ctx: &egui::Context) {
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
    }

    /// T-409 (D-387): the core's screenshot of an HDR video is not tone-mapped (mpv's software
    /// path under libmpv), brighter than the window; blik's own tone-mapped one is T-410
    #[cfg(feature = "video")]
    fn say_core_screenshot(&mut self) {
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
    }

    /// The core's newest frame into its texture, at the size it shows. False when it has no place yet.
    #[cfg(feature = "video")]
    fn draw_video(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) -> bool {
        let may_hdr = self.video_hdr();
        let Some(v) = self.video.as_mut() else {
            return false;
        };
        if v.hdr() == Some(true) {
            self.wide.met(ctx);
        }
        v.allow_hdr(may_hdr);
        let ppp = ctx.pixels_per_point();
        // A view tile's area is its cell, known once its content has run (T-208): it never renders
        // at the window's size first. libmpv drew broken frames for good after a first render at the
        // window's size and the next at the cell's (H-112, POSTMORTEM 2026-11-08); the content asks
        // for the next frame while the video has no texture. The black was egui's blending, on while
        // libmpv drew (T-529, `standard_state`); a first size that is right still spares a frame.
        let Some(area) = self
            .video_area
            .or_else(|| (self.host == Host::Window).then(|| ctx.content_rect()))
        else {
            return false;
        };
        let size = (
            (area.width() * ppp).round() as i32,
            (area.height() * ppp).round() as i32,
        );
        #[cfg(target_os = "macos")]
        v.place(area * ppp);
        self.video_tex = Some(v.frame(frame, size));
        true
    }

    /// What is said once at a start's first video: scripts that do not run, mpv's keys.
    #[cfg(feature = "video")]
    fn say_video_hints(&mut self) {
        let Some(v) = self.video.as_mut() else {
            return;
        };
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
        if !self.after_video() && !self.slideshow && !self.controlled {
            if self.verbose {
                println!("blik: video end, last file, quit");
            }
            self.request_quit(ctx);
        }
    }

    /// The list goes on by itself past the video shown, or the video starts again; false on the list's last.
    #[cfg(feature = "video")]
    fn after_video(&mut self) -> bool {
        let at = self.playlist.cursor();
        // T-497: more's "loop the list" and "shuffle"
        let s = &mut self.vid_strip;
        if s.loop_list || s.order.shuffle {
            let to = s.order.after(at, self.playlist.len(), s.loop_list);
            if to == Some(at) {
                if let Some(v) = self.video.as_mut() {
                    v.again();
                }
                return true;
            }
            self.go(to.unwrap_or(at));
        } else {
            // no press: it never goes on past the list's end (T-458)
            self.go(self.step_target(1));
        }
        let went = self.playlist.cursor() != at;
        if went {
            self.video_from_end = self.playlist.current().map(|it| it.id);
        }
        went
    }

    /// A key on a video (D-180): blik's `[keys.video]` keys run as usual (false); the digits only
    /// while the cull is armed; Right on the last frame goes to the next file; every other key goes
    /// to mpv by its input.conf name (true = taken).
    #[cfg(feature = "video")]
    pub(crate) fn video_key(
        &mut self,
        chord: &KeyChord,
        repeat: bool,
        ctx: &egui::Context,
    ) -> bool {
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
        v.key(&name);
        true
    }

    /// The thin line of a video whose strip is hidden (T-607, D-504): how far it is, along the bottom edge of
    /// `rect`. None under mpv's own controls, before the first picture, and without a length.
    #[cfg(feature = "video")]
    fn video_line(&self, painter: &egui::Painter, ctx: &egui::Context, rect: egui::Rect) {
        // a view tile is windowed whatever the tiles window is (D-334)
        let fullscreen =
            self.host == Host::Window && ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
        let blik = self.single_ui == blik_core::config::SingleUi::Blik;
        if !blik || self.video_tex.is_none() || !self.video_progress.shows(fullscreen) {
            return;
        }
        if let Some(f) = self.video.as_ref().and_then(video::Video::share_done) {
            self.thin_line(painter, rect, f);
        }
    }

    /// The viewer on a video: its frame over black, the mouse handed to mpv (its OSC, right click
    /// pause, the wheel's volume, D-180).
    #[cfg(feature = "video")]
    pub(crate) fn video_content(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: egui::Rect,
    ) {
        self.video_area = Some(rect);
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
        match self.video_tex {
            Some(_) if self.video.as_ref().is_some_and(video::Video::beneath) => {
                self.video_text_said = false;
                painter.add(egui::Shape::Clear(rect));
            }
            Some(id) => {
                self.video_text_said = false;
                // never on macOS: only the layer is in HDR there, not the window
                if cfg!(not(target_os = "macos"))
                    && self.video.as_ref().is_some_and(video::Video::in_hdr)
                {
                    self.wide.drew(Space::Hdr);
                }
                // libmpv draws the framebuffer top row first and letterboxes inside it
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(id, rect, uv, egui::Color32::WHITE);
            }
            None => {
                let refused = self
                    .cannot_play
                    .as_ref()
                    .filter(|c| self.video_shown().as_ref() == Some(&c.path))
                    .map(|c| c.why.clone());
                // A move onto the video after this frame's `video_frame` (the slideshow's tick, a
                // command) loads it in the next frame: ask for it now, never wait for input
                // (the media library organizer's handoff 2026-10-17: the text stayed until a mouse
                // move).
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
        // no player to hand the pointer to: it is the picture page's (`picture_page`)
        if self.video_fails() {
            return;
        }
        let strip = self.video_strip_layout(ctx, rect);
        if strip.is_none() {
            self.video_line(ui.painter(), ctx, rect);
        }
        let wheel_is_strips = strip
            .as_ref()
            .zip(ctx.pointer_hover_pos())
            .is_some_and(|(at, p)| self.video_strip_wheel(at, p));
        // T-507: under blik's strip the right click is blik's menu, on the video itself only (a dialog
        // over it has its own clicks); while the menu is up mpv gets no mouse
        let menu_up = self.context_menu.is_some();
        let has_menu = self.vid_strip.has;
        let ground = ui.layer_id();
        let mut menu_at = None;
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
                egui::Event::PointerMoved(p) if rect.contains(p) && !menu_up => {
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
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers,
                } if has_menu
                    && (modifiers.ctrl
                        || modifiers.mac_cmd
                        || !blik_core::input::video_click_pauses(
                            pauses_profile,
                            blik_core::input::MouseButton::Right,
                        )) =>
                {
                    if pressed && rect.contains(pos) && ctx.layer_id_at(pos) == Some(ground) {
                        menu_at = Some(pos);
                    }
                }
                egui::Event::PointerButton { pressed: true, .. } if menu_up => {}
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
                egui::Event::MouseWheel { unit, delta, .. }
                    if hovered && delta.y != 0.0 && !wheel_is_strips && !menu_up =>
                {
                    for up in crate::strip_parts::wheel_step(ctx, "video", unit, delta.y) {
                        v.key(if up { "WHEEL_UP" } else { "WHEEL_DOWN" });
                    }
                }
                _ => {}
            }
        }
        if let Some(at) = &strip {
            self.video_strip(ui, ctx, rect, at);
        }
        if let Some(at) = menu_at {
            self.open_context_menu(at, ctx);
        }
    }

    /// `p` and IPC `pause` (mpv's): hold or release the slideshow and the animation together. The
    /// picture's time stands still and resume continues from it (D-138).
    pub(crate) fn set_paused(&mut self, paused: bool) {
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
    pub(crate) fn set_display_duration(&mut self, secs: Option<f32>) {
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

    /// Elapsed milliseconds into the current image's animation clock.
    pub(crate) fn elapsed_ms(&self) -> u32 {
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
    /// frame's start so the paint shows exactly it. A still image has nothing to step.
    pub(crate) fn frame_step(&mut self, delta: isize) {
        let Some(id) = self.playlist.current_id() else {
            return;
        };
        #[cfg(feature = "video")]
        {
            let tile = self.tiles_focused_video();
            let alone = self.video.as_ref().filter(|_| self.video_shown().is_some());
            if let Some(v) = tile.or(alone) {
                let (word, says) = if delta < 0 {
                    ("frame-back-step", "a frame back")
                } else {
                    ("frame-step", "a frame forward")
                };
                v.command_soon(&[word]);
                self.status = Some(says.to_string());
                return;
            }
        }
        let Some(ready) = self.prefetch.get(id) else {
            self.status = Some("no frames to step here".to_string());
            return;
        };
        let frames = &ready.frames;
        let n = frames.frames.len();
        if n <= 1 {
            self.status = Some("a still picture: no frames to step".to_string());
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
pub(crate) fn video_info_text(
    fields: &[blik_core::VideoInfoField],
    get: &dyn Fn(&str) -> Option<String>,
    own: &dyn Fn(blik_core::VideoInfoField) -> Option<String>,
    time: (Option<f64>, Option<f64>),
    ext: Option<&str>,
) -> info_panel::Lines {
    use blik_core::VideoInfoField as F;
    let mut lines = info_panel::Lines::new();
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
                        let (is, to) = if hdr {
                            ("HDR", own(F::Colour).unwrap_or_default())
                        } else {
                            ("SDR", String::new())
                        };
                        Some(format!("{is} {}{to}", rest.join(" ")))
                    }
                }
            }
        };
        if let Some(l) = line {
            lines.push((info_panel::Of::Video(*f), l));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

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
            F::Colour => Some(" -> SDR".to_string()),
            _ => None,
        };
        let all = blik_core::default_video_info_fields();
        let words =
            |l: info_panel::Lines| -> Vec<String> { l.into_iter().map(|(_, w)| w).collect() };
        let lines = words(video_info_text(
            &all,
            &props(true),
            &own,
            (Some(65.4), Some(3725.0)),
            Some("mkv"),
        ));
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
                "HDR pq bt.2020 -> SDR",
            ]
        );
        // the order is the fields'; an unavailable value shows no line (no audio, no size here)
        let some = [F::Colour, F::Audio, F::Size, F::Name];
        let none = |_: &str| None;
        assert_eq!(
            words(video_info_text(
                &some,
                &props(false),
                &own,
                (None, None),
                None
            )),
            ["SDR bt.709 bt.1886", "audio opus stereo", "clip.mkv"]
        );
        assert_eq!(
            words(video_info_text(&some, &none, &own, (None, None), None)),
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
}
