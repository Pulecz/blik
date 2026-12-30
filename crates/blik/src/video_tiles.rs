//! Video tiles (T-161, D-226, DESIGN 25): several videos in one window, each tile its own mpv (a
//! libmpv core with its own render context and its own list), laid out by the collage's functions.
//! The focus, fill and close keys are blik's (`[keys.tiles]`); every other key goes to the focused
//! tile's mpv, and the mouse over a tile to that tile's. A tile may answer its own socket, served by
//! blik (T-169, D-227): `blik-tile-open` on the window's socket adds one, `--tile-into` asks for it.

mod bar;
pub(crate) mod buttons;
mod clip_transport;
mod clip_view;
mod ctl;
mod menu;
mod more;
mod pointer;
mod screens;
#[cfg(feature = "ipc")]
mod socket;
mod tiles_draw;
mod tiles_frame;
mod tiles_mouse;
mod timeline;

use crate::{video, video_path, App};
pub(crate) use bar::split as bar_split;
use blik_core::collage::{Dir, Layout};
use blik_core::compare::Pane;
use blik_core::config::TileSound;
use blik_core::{clip_screens, collage, tiles, Command, KeyChord, Mode};
pub(crate) use ctl::{draw_answer, Answers, Ctl, To};
use eframe::egui;
use pointer::OutlineTimer;
use screens::ClipScreens;
#[cfg(feature = "ipc")]
pub(crate) use screens::NoScreen;
use std::ffi::{OsStr, OsString};

/// A tile's shape until mpv reports its video's (most videos are 16:9).
const UNKNOWN_ASPECT: f32 = 16.0 / 9.0;

/// Points between two tiles.
const GAP: f32 = collage::GAP;

/// The focus outline's width (T-342, D-335): drawn outside the focused cell, in the gap between cells
/// (GAP is twice it) and in a margin of this width the tiles' area keeps at the window's edges, so it
/// never covers a tile's picture, its progress line, title or volume.
const OUTLINE: f32 = 2.0;

/// The tiles' area in the window's content `rect`: inset by the outline's width (T-342, D-335).
fn tiles_area(rect: egui::Rect) -> egui::Rect {
    rect.shrink(OUTLINE)
}

/// A clip screen's label plate (T-216): its inset from the tile's corner and its padding; its text
/// size and ink are style.rs's `BODY` and `TILE_INK`, the plate itself the palette's panel
/// background, opaque.
const PLATE_INSET: f32 = 6.0;

const PLATE_PAD: egui::Vec2 = egui::vec2(crate::style::PAD, crate::style::STEP);

/// `blik-tile-open` in a window without tiles (T-169).
#[cfg(feature = "ipc")]
pub(crate) const NO_TILES: &str =
    "blik-tile-open: this window shows no tiles (start it with --tiles)";

/// The refusal on wgpu (videos play on the OpenGL renderer, D-179).
pub(crate) fn need_glow() -> &'static str {
    if crate::app::launch::plays_videos() {
        "tiles play on the OpenGL renderer: set [perf] renderer = \"glow\" (and no --no-gpu)"
    } else {
        crate::video::NO_OPENGL
    }
}

/// `[video] tiles`, `tiles_layout` and `tile_sound`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TilesCfg {
    pub(crate) count: usize,
    pub(crate) layout: Layout,
    pub(crate) sound: TileSound,
    /// `[video] tile_fill = "pause"` (D-276): a fill pauses and mutes the other tiles.
    pub(crate) fill_pauses: bool,
    /// `[video] clip_framedrop` (T-217, D-296): mpv's `framedrop` on clip screens' cores.
    pub(crate) clip_framedrop: &'static str,
    /// `[video] clip_back_frames_mib` (T-266, D-308): the clip tiles' kept frames, shared.
    pub(crate) clip_back_frames_mib: usize,
    /// `[video] tile_focus = "pointer"` (T-271, D-313): the pointer moving into a tile focuses it.
    pub(crate) pointer_focus: bool,
    /// `[video] tile_outline_secs` (T-344, D-336): the focus outline hides after this long without a
    /// focus change, a key or a pointer move; None keeps it.
    pub(crate) outline_hides: Option<std::time::Duration>,
    /// `[video] tiles_bar` (T-364, D-358): the bar's edge, or off.
    pub(crate) bar: blik_core::config::TilesBar,
    /// `[video] tiles_close_all_confirm` (T-388, D-375): close every tile asks first.
    pub(crate) close_all_confirm: bool,
    /// `[video] tiles_bar_hide_secs` (T-391, D-371): the bar over the tiles, hidden this long after the
    /// pointer leaves it; None = a strip of its own, always shown.
    pub(crate) bar_hides: Option<std::time::Duration>,
    /// `--tiles-bar-hidden` (T-403, D-383): the hide mode starts with the bar away, not shown for
    /// `bar_hides` first.
    pub(crate) bar_start_hidden: bool,
}

/// How many frames the pointer stands in the strip of a hidden bar at the top or a side before the bar
/// opens (D-505): the first tells the tile, the second draws its row, and the third knows where it is.
const BAR_WAITS: u8 = 2;

/// A tile's own mpv flags (T-178, D-232): the window's command line for its first tiles, a helper's
/// `blik-tile-open` options for the tile it asked for; never another tile's.
#[derive(Debug, Clone, Default)]
pub(crate) struct OwnFlags {
    /// `--http-header-fields`: for the server of the tile's first URL (the controller's credential).
    pub(crate) headers: blik_core::source::ServerFields,
    /// `--image-display-duration`: `Some(None)` = inf, `None` = mpv's default.
    pub(crate) duration: Option<Option<f32>>,
    /// `--log-file=PATH` of the helper that asked for the tile (D-255); `None`: the window's own
    /// `--log-file` with `-tileN`, or no log.
    pub(crate) log_file: Option<std::path::PathBuf>,
}

impl OwnFlags {
    /// Set on a core before its list loads; the header fields were set before it started (`Video::new`).
    fn apply(&self, v: &video::Video) -> Result<(), String> {
        if let Some(d) = self.duration {
            let secs = d.map_or_else(|| "inf".to_string(), |s| s.to_string());
            let r = v.set("image-display-duration", &secs);
            if r < 0 {
                return Err(format!(
                    "tile image-display-duration {secs}: {}",
                    video::error_text(r)
                ));
            }
        }
        Ok(())
    }
}

/// One tile: its core (made in the first frame, where eframe's OpenGL context is current), its list,
/// the texture its core draws into and where it sat last frame.
struct Tile {
    /// Its number in the open order (1, 2, ...), kept when others close: the verbose lines' name.
    n: usize,
    video: Option<video::Video>,
    files: Vec<OsString>,
    tex: Option<egui::TextureId>,
    rect: egui::Rect,
    /// Its core starts in the next frame (`--tiles`, shift+w, `blik-tile-open`).
    pending: bool,
    /// `quit` on its socket, or its helper gone: it closes in the next frame, after the reply went.
    closing: bool,
    /// Its own socket (T-169, D-227), served by blik: None without one.
    #[cfg(feature = "ipc")]
    ipc: Option<crate::ipc::IpcState>,
    /// The window socket's client that asked for it (a `--tile-into` helper): told when it closes.
    owner: Option<u64>,
    /// T-486 (D-405): when the window took its `blik-tile-open` (unix ms), its first item's `shown`
    /// `asked`; and its core's `loads()` at the last `shown` line sent.
    opened_ms: Option<u128>,
    shown_loads: u64,
    /// Its own header fields and duration (T-178), set on its core before the list.
    flags: OwnFlags,
    /// A view tile (T-208, D-260): a whole blik view (viewer, grid, collage, slideshow, its videos in
    /// blik's core) with its own list and socket; None = a bare mpv tile.
    view: Option<Box<App>>,
    /// The shape a view tile last showed, for `mosaic` (T-604).
    shape: f32,
    /// Its own mute under `tile_sound = "focused"` (T-223, D-269): the user's m holds across focus moves.
    own_mute: video::OwnMute,
    /// When a seek by key last started on its core (T-524).
    sought: Option<std::time::Instant>,
    /// Paused (and muted) for another tile's fill (T-226, D-276): what to give back on return.
    held: Option<Held>,
    /// Its clip's label on a plate at its top left (clip screens, T-216): the reference's `REF ...`.
    label: Option<String>,
    /// The controller's buttons its own socket added (T-367, D-361); a view tile's are its view's.
    ctl: Vec<Ctl>,
    /// The IDs its socket greyed (`button_state ID off`, T-402, D-382), its own or the window's
    /// tile buttons; a view tile's are its view's.
    ctl_off: std::collections::BTreeSet<String>,
    /// The controller's answers on its buttons (T-481, D-404): rings, plates, lit IDs; a view
    /// tile's are its view's.
    pub(crate) answers: ctl::Answers,
    /// Its clip's place on the screen shown, 0 the reference (T-219): a pick names the clip, not the
    /// tile's place, which alt+b and the moves change (T-225).
    clip: Option<usize>,
    /// Its part in a clip screen's one transport (T-217).
    sync: clip_transport::CoreSync,
    /// The clip screen's view this core was last given (T-218).
    view_applied: clip_view::Applied,
    /// Its core drew a video frame into its texture, said once under `--verbose` (T-311): until then
    /// its cell is black, and a shot or a check waits for this.
    drawn_said: bool,
    /// Its core's `fullscreen` as last heard (T-341, D-334): a tile is windowed for its core, its f
    /// toggles the tiles window.
    fs_heard: Option<bool>,
    /// The file its core gave up on last: how many it had loaded by then, and what is said of it.
    broken: Option<(u64, String)>,
}

/// A tile held for another tile's fill: whether it was paused already, and its mute when blik muted it
/// (`tile_sound = "all"`; under "focused" the focus already mutes it).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    paused: bool,
    muted: Option<bool>,
}

impl Tile {
    fn new(n: usize, files: Vec<OsString>) -> Tile {
        Tile {
            n,
            video: None,
            files,
            tex: None,
            rect: egui::Rect::NOTHING,
            shape: UNKNOWN_ASPECT,
            pending: true,
            closing: false,
            #[cfg(feature = "ipc")]
            ipc: None,
            owner: None,
            opened_ms: None,
            shown_loads: 0,
            flags: OwnFlags::default(),
            view: None,
            own_mute: video::OwnMute::default(),
            sought: None,
            held: None,
            label: None,
            ctl: Vec::new(),
            ctl_off: Default::default(),
            answers: ctl::Answers::default(),
            clip: None,
            sync: clip_transport::CoreSync::default(),
            view_applied: None,
            drawn_said: false,
            fs_heard: None,
            broken: None,
        }
    }

    /// Another list on its core.
    fn new_list(&mut self, files: Vec<OsString>) {
        self.files = files;
        self.broken = None;
    }

    /// Why it shows nothing: its core could not play its file, and has loaded none since.
    fn broken(&self) -> Option<&str> {
        let (loads, why) = self.broken.as_ref()?;
        let since = self.video.as_ref().is_some_and(|v| v.loads() > *loads);
        (!since).then_some(why)
    }

    /// Its clip on a clip screen, while it plays there: 0 the reference.
    fn plays_clip(&self) -> Option<usize> {
        self.clip.filter(|_| self.broken().is_none())
    }

    /// When a key or a wheel turn last asked its core for something its strip shows (T-524).
    fn woken(&self) -> Option<std::time::Instant> {
        let volume = self.video.as_ref().and_then(video::Video::volume_key);
        self.sought.max(volume)
    }

    /// Its core quit (a binding, a script, `quit` on its own), would not start, or blik closes it; a
    /// view tile: its quit key or `quit` on its socket.
    fn ended(&self) -> bool {
        if let Some(v) = self.view.as_ref() {
            return self.closing || v.tile_quit;
        }
        !self.pending && (self.closing || self.video.as_ref().is_none_or(video::Video::shut_down))
    }
}

/// A file blik lets into a tile: anything but an EDL its check refuses (D-211).
fn edl_ok(f: &OsStr) -> bool {
    let p = std::path::Path::new(f);
    !blik_core::edl::is_edl(p) || blik_core::edl::check(p).is_ok()
}

/// The tiles on screen.
pub(crate) struct Tiles {
    tiles: Vec<Tile>,
    focus: usize,
    /// The focused tile fills the window.
    filled: bool,
    /// The layout now (`[video] tiles_layout` or `--tiles=LAYOUT` at the open; alt+l and the socket's
    /// `blik-tiles-layout` change it, D-229).
    pub(crate) layout: Layout,
    /// Opened by shift+w over blik's list: the last close goes back there; `--tiles` quits instead.
    from_viewer: bool,
    /// A tile was open (a window started with none waits for its first, T-169).
    had_tiles: bool,
    /// The next tile's number (`blik-tile-open`).
    #[cfg(feature = "ipc")]
    next_n: usize,
    /// The helpers of tiles that closed, told on the window's socket (T-169).
    gone_owners: Vec<u64>,
    /// The last tile closed and blik is quitting (`--tiles`): nothing starts any more, not even the
    /// viewer's core on blik's list, which the tiles still cover until the window goes.
    quitting: bool,
    /// The tile the sound was last set for (`tile_sound = "focused"`); None = set it again.
    sound_for: Option<usize>,
    /// The tile a mouse button went down on: its release goes there too.
    pressed: Option<usize>,
    /// The clicks of a double click (T-600), with what a view tile showed at the first one.
    pairs: pointer::Pairs<Option<crate::app::picture_view::Clicked>>,
    /// The pointer's last place inside the window (T-271); None = it left or never came.
    last_pointer: Option<egui::Pos2>,
    /// alt+] / alt+[ (T-226, D-276): the big tile's share of the width, an index into
    /// `collage::BIG_SHARES`; None = the layout.
    share: Option<usize>,
    /// The zoom (T-604, D-497): only the first so many tiles are laid out, the rest hold still; None = all.
    zoom: Option<usize>,
    /// How far alt and the wheel have turned towards the zoom's next step.
    zoom_turned: f32,
    /// What `mosaic` was packed for last, and the places.
    packed: Option<Packed>,
    /// `[video] tile_fill = "pause"`: a fill holds the other tiles (D-276).
    fill_pauses: bool,
    /// `tile_sound = "all"`: a held tile is muted too (under "focused" the focus mutes it).
    sound_all: bool,
    area: Option<egui::Rect>,
    /// The area the tiles have while the bar shows (T-525): their arrangement is chosen for it, so a
    /// bar that hides never moves a tile to another place.
    room: Option<egui::Rect>,
    printed: String,
    /// The focused tile's info lines (T-231, D-278): when made, for which tile (its number).
    info: Option<(std::time::Instant, usize, crate::info_panel::Lines)>,
    /// Clip screens (T-216, D-291): the screens and the one shown; None = plain tiles.
    screens: Option<ClipScreens>,
    /// The `--tile-into` helper that started this window with no tile (`--tile-starter`, T-251).
    starter: Option<Starter>,
    /// The focus outline's timeout (`[video] tile_outline_secs`, T-344, D-336).
    outline: OutlineTimer,
    /// The bar's strip this frame (T-364): the pointer over it holds the outline.
    pub(crate) bar_rect: Option<egui::Rect>,
    /// The bar's buttons as last printed under `--verbose`, in pixels.
    bar_logged: Vec<(String, [i32; 4])>,
    /// The bar's hidden buttons and its open list as last printed (T-390).
    bar_more_logged: String,
    /// Close every tile asked on the plate and waiting for its yes (T-388, D-375).
    pub(crate) close_all_asked: bool,
    /// Where a press is the close-all question's yes, as last drawn: its button, or with it in the more
    /// list the more button and the list; any other press keeps the tiles.
    pub(crate) close_all_ok: Vec<egui::Rect>,
    /// T-391 (D-371): the bar over the tiles is shown; when a reason to show it last held (the open,
    /// the pointer at its edge, its list, the close-all question).
    bar_shown: bool,
    /// None: no reason held yet (`--tiles-bar-hidden`, T-403), so the bar starts away.
    bar_held_at: Option<std::time::Instant>,
    /// For how many frames the pointer has been in the strip of a hidden bar (D-505).
    bar_near: u8,
    /// The reorder mode (T-365, D-359): the numbers of the tiles picked so far, in the order clicked; None = off.
    /// Their numbers, not their places: a tile that closes moves the ones after it (audit entry 26).
    pub(crate) reorder: Option<Vec<usize>>,
    /// The tile the pointer last moved over and when (T-366): its button row shows for 2 s after.
    hover_moved: Option<(usize, std::time::Instant)>,
    /// Where the last move that counted ended (T-447, D-397): a move under `WAKE_MOVE` from it does
    /// not count.
    woke_at: Option<egui::Pos2>,
    /// The timeline strip's rect as last drawn (T-447, D-397): the row holds while the pointer rests
    /// on it, as on the row.
    line_prev: Option<egui::Rect>,
    /// The tile button row's line as last printed under `--verbose`.
    row_logged: Option<String>,
    /// The open more list (T-390, D-374): a tile row's or the bar's; None = closed.
    pub(crate) more: Option<more::MoreOpen>,
    /// The menu a controller opened on a tile (T-552, D-454); None = none open.
    pub(crate) menu: Option<menu::OpenMenu>,
    /// The row's rect (its list's included) as last drawn: a view tile, drawn before the row, sees no
    /// press there (its video would pass it to its mpv).
    row_prev: Option<egui::Rect>,
    /// T-369 (D-394), T-479: what the pointed tile's strip and the one a key woke said last (`Which`).
    said: [timeline::Said; 2],
    /// T-369: the tile (its `n`) and the pointer's x a held press on its band last seeked to;
    /// None when no press is held there.
    line_sent: Option<(usize, f32)>,
    /// T-480: as `line_sent`, for its slider (the pointer's y).
    volume_sent: Option<(usize, f32)>,
    /// T-480: the tile (its `n`) whose strip raised its volume slider; the slider's rect as last
    /// drawn (the row holds while the pointer rests on it).
    slider_for: Option<usize>,
    column_prev: Option<egui::Rect>,
}

/// The free part, the area and the shapes `mosaic` packed, and the places they got.
type Packed = ((Pane, Pane, Vec<f32>), Vec<Pane>);

/// T-251: the helper that started a tiles window, watched until it ends. A window it started
/// outlives it (a session of its own), so a helper killed before its tile opened (the controller's
/// 5 s kill) left a window waiting, empty, for good. Its end is an event (a pidfd), never a timer.
struct Starter {
    pid: u32,
    gone: std::sync::Arc<std::sync::atomic::AtomicBool>,
    watching: bool,
}

impl Starter {
    fn new(pid: u32) -> Starter {
        Starter {
            pid,
            gone: std::sync::Arc::default(),
            watching: false,
        }
    }

    /// Whether the helper has ended; the first call starts the watch, which wakes `ctx` at the end.
    fn gone(&mut self, ctx: &egui::Context) -> bool {
        if !self.watching {
            self.watching = true;
            let (pid, gone, ctx) = (self.pid, std::sync::Arc::clone(&self.gone), ctx.clone());
            let spawned = std::thread::Builder::new()
                .name("blik-tile-starter".into())
                .spawn(move || {
                    if watch_until_gone(pid) {
                        gone.store(true, std::sync::atomic::Ordering::Release);
                        ctx.request_repaint();
                    }
                });
            if let Err(e) = spawned {
                eprintln!("blik: cannot watch the helper that started this window: {e}");
            }
        }
        self.gone.load(std::sync::atomic::Ordering::Acquire)
    }
}

/// Windows has no control socket, and with it no helper that starts a window (D-451).
#[cfg(windows)]
fn watch_until_gone(_pid: u32) -> bool {
    false
}

/// Blocks until process `pid`, this window's parent, ends: true then; false (with its line) when it
/// cannot be watched, and the window waits for tiles as one started by hand does.
#[cfg(target_os = "macos")]
fn watch_until_gone(pid: u32) -> bool {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let Ok(raw) = libc::pid_t::try_from(pid) else {
        return false;
    };
    let said = |e: std::io::Error| {
        eprintln!("blik: cannot watch the helper that started this window (pid {pid}): {e}");
        false
    };
    // SAFETY: kqueue has no arguments and returns a new fd or -1
    let fd = unsafe { libc::kqueue() };
    if fd < 0 {
        return said(std::io::Error::last_os_error());
    }
    // SAFETY: the fd is new and nobody else's
    let queue = unsafe { OwnedFd::from_raw_fd(fd) };
    let ask = libc::kevent {
        ident: pid as usize,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let mut told = ask;
    let none = std::ptr::null();
    // SAFETY: one live event to add, none to take, no timeout given
    let added = unsafe { libc::kevent(queue.as_raw_fd(), &ask, 1, std::ptr::null_mut(), 0, none) };
    if added < 0 {
        let e = std::io::Error::last_os_error();
        return e.raw_os_error() == Some(libc::ESRCH) || said(e);
    }
    // the helper is this window's parent while it runs: another parent means it ended already
    // SAFETY: getppid has no arguments and cannot fail
    if unsafe { libc::getppid() } != raw {
        return true;
    }
    loop {
        // SAFETY: none to add, room for one event, no timeout: the helper's end is the event
        let n = unsafe { libc::kevent(queue.as_raw_fd(), std::ptr::null(), 0, &mut told, 1, none) };
        if n > 0 {
            return true;
        }
        let e = std::io::Error::last_os_error();
        // a signal (SIGTERM's handler, T-204) interrupts the wait, not the watch
        if e.kind() != std::io::ErrorKind::Interrupted {
            return said(e);
        }
    }
}

/// Blocks until process `pid`, this window's parent, ends: true then; false (with its line) when it
/// cannot be watched, and the window waits for tiles as one started by hand does.
#[cfg(all(unix, not(target_os = "macos")))]
fn watch_until_gone(pid: u32) -> bool {
    let Ok(raw) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: pidfd_open takes a pid and flags and returns a new close-on-exec fd or -1
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, raw, 0) };
    if fd < 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() == Some(libc::ESRCH) {
            return true;
        }
        eprintln!("blik: cannot watch the helper that started this window (pid {pid}): {e}");
        return false;
    }
    let Ok(fd) = libc::c_int::try_from(fd) else {
        return false;
    };
    // the helper is this window's parent while it runs: another parent means it ended already, and
    // the pid the fd opened may be another process's
    // SAFETY: getppid has no arguments and cannot fail
    let ended = unsafe { libc::getppid() } != raw;
    let mut p = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let mut ok = true;
    if !ended {
        loop {
            // SAFETY: one valid pollfd for the call; no timeout, the helper's end makes it readable
            let r = unsafe { libc::poll(&mut p, 1, -1) };
            if r > 0 {
                break;
            }
            let e = std::io::Error::last_os_error();
            // a signal (SIGTERM's handler, T-204) interrupts the wait, not the watch; r == 0 cannot
            // come without a timeout
            if r < 0 && e.kind() != std::io::ErrorKind::Interrupted {
                eprintln!("blik: watching the helper that started this window (pid {pid}): {e}");
                ok = false;
                break;
            }
        }
    }
    // SAFETY: our own fd, closed once
    unsafe { libc::close(fd) };
    ok
}

fn to_pane(r: egui::Rect) -> Pane {
    Pane::new(r.min.x, r.min.y, r.width(), r.height())
}

/// `r` on whole physical pixels (T-217): a tile's texture is made at its rect's pixel size and drawn
/// 1:1. A fractional rect had egui resample it by a sub-pixel shift that differed between columns (one
/// HDR source's two tiles 23 levels apart at every vertical edge, any tile slightly soft).
fn snap_px(r: egui::Rect, ppp: f32) -> egui::Rect {
    let px = |v: f32| (v * ppp).round() / ppp;
    egui::Rect::from_min_max(
        egui::pos2(px(r.min.x), px(r.min.y)),
        egui::pos2(px(r.max.x), px(r.max.y)),
    )
}

fn to_rect(p: Pane) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(p.x, p.y), egui::vec2(p.w, p.h))
}

impl Tiles {
    /// The tiles of a new window or list: the layout given, nothing filled, the focus on the first.
    fn new(tiles: Vec<Tile>, layout: Layout, from_viewer: bool, cfg: &TilesCfg) -> Tiles {
        #[cfg(feature = "ipc")]
        let next_n = tiles.len() + 1;
        let had_tiles = !tiles.is_empty();
        Tiles {
            tiles,
            focus: 0,
            filled: false,
            layout,
            from_viewer,
            had_tiles,
            #[cfg(feature = "ipc")]
            next_n,
            gone_owners: Vec::new(),
            quitting: false,
            sound_for: None,
            pressed: None,
            pairs: pointer::Pairs::default(),
            last_pointer: None,
            share: None,
            zoom: None,
            zoom_turned: 0.0,
            packed: None,
            fill_pauses: cfg.fill_pauses,
            sound_all: cfg.sound == TileSound::All,
            area: None,
            room: None,
            printed: String::new(),
            info: None,
            screens: None,
            starter: None,
            outline: OutlineTimer::new(cfg.outline_hides, std::time::Instant::now()),
            bar_rect: None,
            bar_logged: Vec::new(),
            reorder: None,
            hover_moved: None,
            woke_at: None,
            line_prev: None,
            row_logged: None,
            more: None,
            menu: None,
            row_prev: None,
            said: Default::default(),
            line_sent: None,
            volume_sent: None,
            slider_for: None,
            column_prev: None,
            bar_more_logged: String::new(),
            close_all_asked: false,
            close_all_ok: Vec::new(),
            // T-403 (D-383): `--tiles-bar-hidden` starts with no reason held, so the bar is away
            bar_shown: !cfg.bar_start_hidden,
            bar_held_at: (!cfg.bar_start_hidden).then(std::time::Instant::now),
            bar_near: 0,
        }
    }

    /// A number for a tile that opens now: past every tile's (and every socket's, T-169) so far.
    fn take_number(&mut self) -> usize {
        let n = self.tiles.iter().map(|x| x.n).max().unwrap_or(0) + 1;
        #[cfg(feature = "ipc")]
        let n = {
            let n = n.max(self.next_n);
            self.next_n = n + 1;
            n
        };
        n
    }

    fn focused(&self) -> Option<&Tile> {
        self.tiles.get(self.focus)
    }

    /// Lay the tiles out by `layout` from the next frame. Returns the status plate's line when the
    /// layout changed (T-177): the plate (D-150), not the focused tile's mpv `show-text`, which on
    /// the owner's screen was a 14 px corner text for 1.5 s over a bright clip and went unseen (H-97).
    /// A set to the layout already shown says nothing (the controller sets it once per tile).
    pub(crate) fn set_layout(&mut self, layout: Layout, verbose: bool) -> Option<String> {
        let had_share = self.share.take().is_some();
        if layout == self.layout && !had_share {
            return None;
        }
        self.layout = layout;
        if verbose {
            println!("blik: tiles layout {}", layout.name());
        }
        Some(format!("tiles: layout {}", layout.name()))
    }

    /// The bar has another place: it shows there from now, as at the window's open.
    pub(crate) fn bar_moved(&mut self) {
        self.bar_held_at = Some(std::time::Instant::now());
        self.bar_rect = None;
    }

    /// Where tile `i` shows now: the whole area when it fills the window, else its layout cell.
    fn shown(&self, i: usize, area: egui::Rect) -> Option<egui::Rect> {
        let tile = self.tiles.get(i).filter(|_| !self.out_of_sight(i))?;
        Some(if self.filled { area } else { tile.rect })
    }

    /// Whether the fill of another tile or the zoom keeps tile `i` out of sight (D-506), paused or not.
    pub(crate) fn out_of_sight(&self, i: usize) -> bool {
        if self.filled {
            i != self.focus
        } else {
            i >= self.on_screen()
        }
    }

    /// Whether the zoom keeps some tiles out of sight.
    pub(crate) fn zoomed(&self) -> bool {
        self.zoom_shows() < self.tiles.len()
    }

    /// How many tiles the zoom shows.
    fn zoom_shows(&self) -> usize {
        // clip screens have their own way through their clips (D-291)
        let zoom = self.zoom.filter(|_| self.screens.is_none());
        zoom.map_or(self.tiles.len(), |k| k.min(self.tiles.len()))
    }

    /// How many tiles are laid out: the zoom's, and all of them in the reorder mode, which says who the first
    /// ones are.
    fn on_screen(&self) -> usize {
        if self.reorder.is_some() {
            self.tiles.len()
        } else {
            self.zoom_shows()
        }
    }

    /// The focus on a tile the zoom shows, and every tile held or playing as the fill and the zoom ask: at each
    /// frame, since a tile that opens out of sight can be held only once its core is up.
    fn settle(&mut self) {
        let shown = self.zoom_shows();
        if self.focus >= shown && self.reorder.is_none() {
            self.focus = shown.saturating_sub(1);
        }
        for i in 0..self.tiles.len() {
            let alone = self.filled && i == self.focus;
            let covered = self.filled && self.fill_pauses;
            if (i >= shown || covered) && !alone {
                self.hold(i);
            } else {
                self.release(i);
            }
        }
    }

    /// One step of the zoom (D-497), or out of a fill: the plate's words.
    fn zoom_step(&mut self, more: bool, verbose: bool) -> String {
        let open = self.tiles.len();
        if self.screens.is_some() {
            return "tiles: a clip screen shows all its clips".to_string();
        }
        if self.reorder.is_some() {
            return "tiles: finish rearranging them first, or Esc".to_string();
        }
        if self.filled {
            if !more {
                return "tiles: one tile fills the window".to_string();
            }
            self.set_fill(false, verbose);
        } else {
            let to = tiles::zoomed(self.zoom, open, more);
            if to == self.zoom.filter(|k| *k < open) {
                return match to {
                    Some(k) => format!("{k} of {open} tiles, no fewer"),
                    None if more => format!("all {open} tiles"),
                    None => format!("{open} tiles, no fewer"),
                };
            }
            self.zoom = to;
            self.pressed = None;
            self.settle();
        }
        let shown = self.zoom_shows();
        if verbose {
            let held = self.tiles.iter().filter(|t| t.held.is_some()).count();
            println!("blik: tiles zoom {shown} of {open}, {held} held");
        }
        if shown < open {
            format!("{shown} of {open} tiles")
        } else {
            format!("all {open} tiles")
        }
    }

    /// T-524: the shown tile a key or a wheel turn last woke, its rect and when, for as long as its strip
    /// answers.
    fn woken(&mut self, area: egui::Rect) -> Option<(usize, egui::Rect, std::time::Instant)> {
        for x in &mut self.tiles {
            if x.video.as_ref().is_some_and(video::Video::key_sought) {
                x.sought = Some(std::time::Instant::now());
            }
        }
        let tiles = self.tiles.iter().enumerate();
        let last = tiles
            .filter_map(|(i, x)| Some((i, self.shown(i, area)?, x.woken()?)))
            .max_by_key(|(_, _, at)| *at);
        last.filter(|(_, _, at)| at.elapsed() < crate::glyph::SHOWN_FOR)
    }

    /// The tile under `at` among those shown.
    fn hit(&self, at: egui::Pos2, area: egui::Rect) -> Option<usize> {
        (0..self.tiles.len()).find(|i| self.shown(*i, area).is_some_and(|r| r.contains(at)))
    }

    /// Close tile `i`'s core (inside a frame or `on_exit`: its renderer needs the OpenGL context), its
    /// socket (`shutdown` to its clients, the file removed) and tell its helper.
    fn close(&mut self, i: usize, verbose: bool) {
        let mut t = self.tiles.remove(i);
        if let Some(m) = self.menu.take_if(|m| m.n == t.n) {
            m.answer(&t, None, "its tile closed", verbose);
        }
        if let Some(v) = t.video.as_mut() {
            v.close(&format!("tile {}", t.n));
        }
        if let Some(mut v) = t.view.take() {
            v.view_close();
        }
        #[cfg(feature = "ipc")]
        if let Some(st) = t.ipc.take() {
            st.server.shutdown(std::time::Duration::from_millis(100));
        }
        if let Some(o) = t.owner {
            self.gone_owners.push(o);
        }
        if verbose {
            println!("blik: tile {} closed", t.n);
        }
        if i < self.focus || self.focus >= self.tiles.len() {
            self.focus = self.focus.saturating_sub(1);
        }
        self.sound_for = None;
        self.pressed = None;
        if self.tiles.len() < 2 {
            self.set_fill(false, verbose);
            self.reorder = None;
        }
        if let Some(picks) = self.reorder.as_mut() {
            picks.retain(|n| *n != t.n);
            self.reorder_done(verbose);
        }
        // the filled tile closed: the tile that now has the focus fills, and plays
        self.settle();
    }

    /// A fill on or off (alt+enter, a double click, Esc, the last but one close). Under
    /// `tile_fill = "pause"` the other tiles are held while it lasts and given back after (D-276).
    fn set_fill(&mut self, on: bool, verbose: bool) {
        let on = on && self.tiles.len() > 1;
        if on == self.filled {
            return;
        }
        self.filled = on;
        if verbose {
            println!("blik: tile fill {}", if on { "on" } else { "off" });
        }
        self.settle();
        if verbose && self.fill_pauses {
            let held = self.tiles.iter().filter(|t| t.held.is_some()).count();
            println!("blik: tiles held {held}");
        }
    }

    /// `[video] tile_sound` changed for the session (T-340). Under "all" each tile gets its own mute
    /// back (a tile held for a fill stays muted, its own kept for the release); under "focused" each
    /// core's mute as heard becomes its own, and the next frame mutes all but the focused tile. A view
    /// tile's own collage follows too.
    pub(crate) fn sound_to(&mut self, sound: TileSound) {
        let all = sound == TileSound::All;
        if self.sound_all == all {
            return;
        }
        self.sound_all = all;
        self.sound_for = None;
        for tile in &mut self.tiles {
            if let Some(view) = tile.view.as_mut() {
                view.tiles_cfg.sound = sound;
                view.cells_sound_to(sound);
                if all {
                    view.tile_mute(false);
                }
                continue;
            }
            let Some(v) = tile.video.as_ref() else {
                continue;
            };
            if all {
                let own = tile.own_mute.own();
                match tile.held.as_mut() {
                    Some(h) => h.muted = Some(own),
                    None => v.set_soon("mute", if own { "yes" } else { "no" }),
                }
            } else {
                let heard = match tile.held.as_mut() {
                    Some(h) => h.muted.take(),
                    None => v.muted(),
                };
                tile.own_mute.take(heard);
            }
        }
    }

    /// T-364 (D-358): whether any tile plays: a video not paused, a view tile's video or slideshow; a
    /// tile a fill holds counts by what the fill gives it back.
    pub(crate) fn any_playing(&self) -> bool {
        self.tiles.iter().any(|tile| {
            if let Some(view) = tile.view.as_ref() {
                return view.view_playing();
            }
            match (tile.held.as_ref(), tile.video.as_ref()) {
                (Some(h), _) => !h.paused,
                (None, Some(v)) => v.paused() == Some(false),
                (None, None) => false,
            }
        })
    }

    /// T-364 (D-358): every tile paused (`pause`) or played; a tile a fill holds gets that at the
    /// fill's end. The tiles it reached.
    fn pause_all(&mut self, pause: bool) -> usize {
        let mut n = 0;
        for tile in &mut self.tiles {
            if let Some(view) = tile.view.as_mut() {
                view.view_pause(pause);
                n += 1;
            } else if let Some(h) = tile.held.as_mut() {
                h.paused = pause;
                n += 1;
            } else if let Some(v) = tile.video.as_ref() {
                v.set_soon("pause", if pause { "yes" } else { "no" });
                n += 1;
            }
        }
        n
    }

    /// The tiles that are a blik view.
    pub(crate) fn views_mut(&mut self) -> impl Iterator<Item = &mut App> {
        self.tiles.iter_mut().filter_map(|t| t.view.as_deref_mut())
    }

    /// The view tiles drop their decoded pictures (a colour switch, T-340).
    pub(crate) fn views_forget_decoded(&mut self) {
        self.views_mut().for_each(App::forget_decoded);
    }

    /// `[video] tile_fill` changed: the next frame holds or frees the others of a fill.
    pub(crate) fn fill_pauses_to(&mut self, on: bool) {
        self.fill_pauses = on;
    }

    /// `[video] tile_outline_secs` changed: the outline shows from now.
    pub(crate) fn outline_hides_after(&mut self, hides: Option<std::time::Duration>) {
        self.outline = OutlineTimer::new(hides, std::time::Instant::now());
    }

    /// Pause (and under `tile_sound = "all"` mute) tile `i` for another tile's fill or while the zoom keeps
    /// it out of sight, keeping what it had. A view tile holds its own video, slideshow and collage
    /// cells (T-363: since the controller starts every list as a view tile, a fill held nothing).
    fn hold(&mut self, i: usize) {
        let all = self.sound_all;
        let Some(tile) = self.tiles.get_mut(i) else {
            return;
        };
        if let Some(view) = tile.view.as_mut() {
            view.fill_hold(all);
            // the marker only: the view keeps what it had
            tile.held = Some(Held {
                paused: false,
                muted: None,
            });
            return;
        }
        if tile.held.is_some() {
            return;
        }
        // a core that has just started is held by a later frame, once it says how it is
        let Some((v, paused)) = tile.video.as_ref().and_then(|v| Some((v, v.paused()?))) else {
            return;
        };
        let held = Held {
            paused,
            muted: all.then(|| v.muted() == Some(true)),
        };
        v.set_soon("pause", "yes");
        if all {
            v.set_soon("mute", "yes");
        }
        tile.held = Some(held);
    }

    /// Give tile `i` back its own pause and mute after a fill.
    fn release(&mut self, i: usize) {
        let Some(tile) = self.tiles.get_mut(i) else {
            return;
        };
        let Some(held) = tile.held.take() else {
            return;
        };
        if let Some(view) = tile.view.as_mut() {
            view.fill_release();
            return;
        }
        if let Some(v) = tile.video.as_ref() {
            if !held.paused {
                v.set_soon("pause", "no");
            }
            if let Some(m) = held.muted {
                v.set_soon("mute", if m { "yes" } else { "no" });
            }
        }
    }

    /// The layout's name in the verbose line, `share60` while alt+] holds a share.
    fn layout_label(&self) -> String {
        match self.share {
            Some(i) => format!("share{}", (collage::BIG_SHARES[i] * 100.0).round() as u32),
            None => self.layout.name().to_string(),
        }
    }

    /// The focused tile and the tile at `to` swap places in the layout (T-225, D-275); the focus goes
    /// with the moved tile, each tile keeps its core, socket, sound and mute.
    fn swap_focused(&mut self, to: usize, verbose: bool) {
        let from = self.focus;
        if to == from || to >= self.tiles.len() {
            return;
        }
        self.tiles.swap(from, to);
        self.focus = to;
        self.sound_for = None;
        self.pressed = None;
        if verbose {
            println!(
                "blik: tile {} to place {} (tile {} to place {})",
                self.tiles[to].n,
                to + 1,
                self.tiles[from].n,
                from + 1
            );
        }
    }

    /// T-365 (D-359): the reorder mode on (a fill ends first, and the zoom waits: every tile shows its place)
    /// or off.
    fn reorder_toggle(&mut self, verbose: bool) -> bool {
        let on = self.reorder.is_none() && self.tiles.len() > 1;
        if on {
            self.set_fill(false, verbose);
            // T-384: no core sees the pointer in the mode, so each hears it leave now, a view
            // tile's video too (its bar hides)
            for tile in &self.tiles {
                let view_video = tile.view.as_ref().and_then(|v| v.video.as_ref());
                for v in tile.video.iter().chain(view_video) {
                    v.mouse_leave();
                }
            }
        }
        self.reorder = on.then(Vec::new);
        if verbose {
            println!("blik: tiles reorder {}", if on { "on" } else { "off" });
        }
        on
    }

    /// T-365 (D-359): a click on the tile at place `i` gives it the next place; with one tile left
    /// unpicked the order applies, that tile last. A place picked already does nothing. True when
    /// the order applied.
    fn reorder_pick(&mut self, i: usize, verbose: bool) -> bool {
        let (Some(picks), Some(tile)) = (self.reorder.as_mut(), self.tiles.get(i)) else {
            return false;
        };
        if picks.contains(&tile.n) {
            return false;
        }
        picks.push(tile.n);
        if verbose {
            println!("blik: tiles reorder pick {} as {}", i + 1, picks.len());
        }
        self.reorder_done(verbose)
    }

    /// The order applies once at most one tile is left unpicked: after a pick, or when an unpicked one closed.
    fn reorder_done(&mut self, verbose: bool) -> bool {
        let Some(picks) = self
            .reorder
            .take_if(|p| !p.is_empty() && p.len() + 1 >= self.tiles.len())
        else {
            return false;
        };
        let place = |n: &usize| self.tiles.iter().position(|x| x.n == *n);
        let places: Vec<usize> = picks.iter().filter_map(place).collect();
        self.apply_order(&places, verbose);
        true
    }

    /// The tile at place `i` was picked as this place, counted from 1.
    fn picked_as(&self, i: usize) -> Option<usize> {
        let n = self.tiles.get(i)?.n;
        Some(self.reorder.as_ref()?.iter().position(|p| *p == n)? + 1)
    }

    /// T-365: the last pick undone (a right click); nothing to undo leaves the mode as it is. The
    /// place it held, counted from 1 (T-384), or None.
    fn reorder_undo(&mut self, verbose: bool) -> Option<usize> {
        let picks = self.reorder.as_mut()?;
        let Some(n) = picks.pop() else {
            if verbose {
                println!("blik: tiles reorder undo none");
            }
            return None;
        };
        let left = picks.len();
        if verbose {
            let place = self.tiles.iter().position(|x| x.n == n).unwrap_or(0);
            println!("blik: tiles reorder undo {}", place + 1);
        }
        Some(left + 1)
    }

    /// The tiles in the order picked (T-365, D-359; `tiles::reordered`): each tile keeps its core,
    /// socket, sound and mute, the focus stays on its tile. `--verbose`: `blik: tiles order 3,1,2`,
    /// the old places in their new order.
    fn apply_order(&mut self, picks: &[usize], verbose: bool) {
        let len = self.tiles.len();
        let Some(order) = tiles::reordered(picks, len, self.big_place()) else {
            return;
        };
        self.put_in_order(&order, verbose);
    }

    /// The tiles in `order` (for each new place, the old place whose tile goes there): each tile keeps
    /// its core, socket, sound and mute, the focus follows its tile (T-365, T-367).
    pub(crate) fn put_in_order(&mut self, order: &[usize], verbose: bool) {
        let focused = self.tiles.get(self.focus).map(|x| x.n);
        let mut old: Vec<Option<Tile>> = std::mem::take(&mut self.tiles)
            .into_iter()
            .map(Some)
            .collect();
        self.tiles = order.iter().filter_map(|&o| old[o].take()).collect();
        self.focus = self
            .tiles
            .iter()
            .position(|x| Some(x.n) == focused)
            .unwrap_or(0);
        self.sound_for = None;
        self.pressed = None;
        if verbose {
            let names: Vec<String> = order.iter().map(|o| (o + 1).to_string()).collect();
            println!("blik: tiles order {}", names.join(","));
        }
    }

    /// The tile on screen beside the focused one.
    fn beside(&self, dir: Dir) -> Option<usize> {
        let shown = self.tiles.iter().take(self.on_screen());
        let panes: Vec<Pane> = shown.map(|tile| to_pane(tile.rect)).collect();
        collage::neighbour(&panes, self.focus, dir)
    }

    /// The layout's big place (D-275): centre's middle cell, else the first (best's big one, grid's
    /// top left).
    fn big_place(&self) -> usize {
        if self.layout == Layout::Centre && self.tiles.len() > 1 {
            1
        } else {
            0
        }
    }

    /// D-328: every tile's core (a view tile's too) begun at once, so stuck cores cost one
    /// `CLOSE_WAIT` in all.
    fn begin_closes(&mut self) {
        for t in &mut self.tiles {
            if let Some(v) = t.video.as_mut() {
                v.begin_close();
            }
            if let Some(v) = t.view.as_mut() {
                v.begin_video_closes();
            }
        }
    }

    fn close_all(&mut self, verbose: bool) {
        self.begin_closes();
        while !self.tiles.is_empty() {
            let last = self.tiles.len() - 1;
            self.close(last, verbose);
        }
    }
}

impl App {
    /// T-486 (D-405): each tile's `shown` line at its item's first drawn frame. `asked` is the
    /// window's receipt of the tile's `blik-tile-open` for its first item, the core's `start-file`
    /// for each next one; a view tile's lines its view queued (T-418's). A helper's tile sends it to
    /// that helper as a `blik-shown` event whatever `--verbose`; a tile the window opened prints
    /// `blik: tile N shown ...` under `--verbose`. Run once a frame, after the tiles' frames.
    pub(crate) fn tiles_shown(&mut self) {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        let mut out: Vec<(Option<u64>, usize, crate::Shown)> = Vec::new();
        for tile in &mut t.tiles {
            if let Some(view) = tile.view.as_mut() {
                out.extend(view.shown_queue.drain(..).map(|s| (tile.owner, tile.n, s)));
                continue;
            }
            let Some(v) = tile.video.as_ref() else {
                continue;
            };
            let Some((loads, shown_ms)) = v.first_frame().filter(|(l, _)| *l > tile.shown_loads)
            else {
                continue;
            };
            let first = tile.shown_loads == 0;
            tile.shown_loads = loads;
            let started = v.first_frame_asked();
            let asked_ms = if first {
                tile.opened_ms.or(started)
            } else {
                started
            };
            let index = v.playlist_index().unwrap_or(0);
            let video = tile
                .files
                .get(index)
                .is_none_or(|f| blik_core::scan::is_video(std::path::Path::new(f)));
            out.push((
                tile.owner,
                tile.n,
                crate::Shown {
                    index,
                    kind: if video { "video" } else { "picture" },
                    // a frame with no start said (none since the frame before) reads 0 ms
                    asked_ms: asked_ms.unwrap_or(shown_ms),
                    shown_ms,
                },
            ));
        }
        for (owner, n, s) in out {
            match owner {
                #[cfg(feature = "ipc")]
                Some(client) => self.send_shown(client, &s),
                _ if verbose => println!(
                    "blik: tile {n} shown {}",
                    crate::shown_fields(s.index, s.kind, s.asked_ms, s.shown_ms)
                ),
                _ => {}
            }
        }
    }

    /// The focused tile's core, once it started: the window socket answers for it (D-226).
    pub(crate) fn tiles_focused_video(&self) -> Option<&video::Video> {
        self.video_tiles.as_ref()?.focused()?.video.as_ref()
    }

    /// The focused tile's number, once its core started.
    #[cfg(feature = "ipc")]
    pub(crate) fn tiles_focused_number(&self) -> Option<usize> {
        let f = self.video_tiles.as_ref()?.focused()?;
        f.video.as_ref().map(|_| f.n)
    }

    /// The focused bare tile's info lines (T-231, D-278): `[info] video_fields` from its core's
    /// mirrored values and its own list, rebuilt at most once a second (or at a focus move);
    /// `--verbose` prints them when they change. None for a view tile (its view has its own `i`)
    /// and before the core starts.
    fn tile_info_lines(&mut self) -> Option<crate::info_panel::Lines> {
        let (n, lines, changed) = {
            let t = self.video_tiles.as_ref()?;
            let f = t.focused()?;
            if f.view.is_some() {
                return None;
            }
            if let Some((at, of, lines)) = &t.info {
                if *of == f.n && at.elapsed() < std::time::Duration::from_secs(1) {
                    return Some(lines.clone());
                }
            }
            let v = f.video.as_ref()?;
            let values = v.info();
            let get = |name: &str| {
                video::INFO_PROPS
                    .iter()
                    .position(|p| *p == name)
                    .and_then(|i| values[i].clone())
            };
            let pos = v.playlist_index();
            let item = pos.and_then(|i| f.files.get(i));
            // a URL tile (T-178) has no file to read a size or a date from
            let meta = item
                .filter(|s| !s.to_string_lossy().contains("://"))
                .and_then(|s| std::fs::metadata(s).ok());
            let position = format!(
                "{}/{}",
                pos.map_or_else(|| "?".to_string(), |i| (i + 1).to_string()),
                f.files.len()
            );
            let own = |field: blik_core::VideoInfoField| {
                use blik_core::VideoInfoField as F;
                match field {
                    F::Name => item.map(|s| {
                        let name = std::path::Path::new(s).file_name().unwrap_or(s);
                        name.to_string_lossy().into_owned()
                    }),
                    F::Index => Some(position.clone()),
                    F::Size => meta.as_ref().map(|m| blik_core::units::bytes(m.len())),
                    F::MTime => meta
                        .as_ref()
                        .and_then(|m| m.modified().ok())
                        .map(crate::fmt_mtime_utc),
                    _ => None,
                }
            };
            let ext = item
                .and_then(|s| std::path::Path::new(s).extension())
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            let lines = crate::video_info_text(
                &self.video_info_fields,
                &get,
                &own,
                (v.time_pos(), v.duration()),
                ext.as_deref(),
            );
            let changed = t
                .info
                .as_ref()
                .is_none_or(|(_, of, l)| *of != f.n || *l != lines);
            (f.n, lines, changed)
        };
        if self.verbose && changed {
            println!("blik: tile info {n}: {}", crate::info_panel::said(&lines));
        }
        if let Some(t) = self.video_tiles.as_mut() {
            t.info = Some((std::time::Instant::now(), n, lines.clone()));
        }
        Some(lines)
    }

    /// Tile `n`'s core, once it started.
    #[cfg(feature = "ipc")]
    pub(crate) fn tile_video(&self, n: usize) -> Option<&video::Video> {
        let t = self.video_tiles.as_ref()?;
        t.tiles.iter().find(|x| x.n == n)?.video.as_ref()
    }

    /// Whether tile `n` is out of sight now (`blik-tile-held` on its socket, D-506).
    #[cfg(feature = "ipc")]
    pub(crate) fn tile_held(&self, n: usize) -> bool {
        self.video_tiles.as_ref().is_some_and(|t| {
            let at = t.tiles.iter().position(|x| x.n == n);
            at.is_some_and(|i| t.out_of_sight(i))
        })
    }

    /// shift+w (`tiles`): the marked videos, else the list's videos from the cursor on, as tiles;
    /// again closes them and the viewer shows blik's list.
    fn tiles_toggle(&mut self) {
        if self.video_tiles.is_some() {
            return self.tiles_end("tiles closed");
        }
        if !self.videos_on {
            return self.alert("tiles: videos are off ([plugins] video = false)");
        }
        if self.video_setup.is_none() {
            return self.alert(need_glow());
        }
        if self.compare.is_some() || self.collage.is_some() {
            return self.alert("tiles: close the compare view (d) or the collage (w) first");
        }
        let marked = self.playlist.marked_count() > 0;
        let items = self.playlist.items();
        let from = if marked { 0 } else { self.playlist.cursor() };
        let files: Vec<OsString> = items
            .iter()
            .skip(from)
            .filter(|it| !marked || self.playlist.is_marked(it.id))
            .filter_map(|it| video_path(&it.source))
            .map(|p| p.as_os_str().to_owned())
            .collect();
        if files.is_empty() {
            return self.alert(if marked {
                "tiles: none of the selected files is a video"
            } else {
                "tiles: no video from here on (shift+w takes the selected videos, else the videos from the current one on)"
            });
        }
        self.tiles_open(files, true);
    }

    /// Open `files` (videos) as tiles: N = least of the files, `[video] tiles` and 9, the files dealt
    /// over them as the controller deals (tile k plays k, k + N, ...). The cores start in the next
    /// frame. An EDL blik's check refuses never reaches libmpv (D-211).
    pub(crate) fn tiles_open(&mut self, files: Vec<OsString>, from_viewer: bool) {
        let total = files.len();
        let files: Vec<OsString> = files.into_iter().filter(|f| edl_ok(f)).collect();
        let refused = total - files.len();
        let n = tiles::count(files.len(), self.tiles_cfg.count);
        // none named (`--tiles --input-ipc-server=SOCK`): the window waits for `blik-tile-open`
        if n == 0 && total > 0 {
            return self.alert(format!("tiles: cannot open: {refused} EDL file(s) refused"));
        }
        let tiles: Vec<Tile> = tiles::deal(files.len(), n)
            .into_iter()
            .enumerate()
            .map(|(i, idx)| {
                let mut tile = Tile::new(i + 1, idx.iter().map(|j| files[*j].clone()).collect());
                // the window's own tiles take the window's flags (D-232)
                tile.flags = self.tiles_flags.clone();
                tile
            })
            .collect();
        if self.verbose {
            println!(
                "blik: tiles open {} for {} files ({})",
                tiles.len(),
                files.len(),
                self.tiles_cfg.layout.name()
            );
        }
        self.mode = Mode::Viewer;
        self.crop = None;
        let had_tiles = !tiles.is_empty();
        // T-271 (D-313): the pointer first where it focuses
        let how = if self.tiles_cfg.pointer_focus {
            "the pointer, Tab and alt+arrows"
        } else {
            "Tab / alt+arrows"
        };
        let mut t = Tiles::new(tiles, self.tiles_cfg.layout, from_viewer, &self.tiles_cfg);
        if !had_tiles {
            t.starter = self.tile_starter.take().map(Starter::new);
        }
        self.video_tiles = Some(t);
        self.status = Some(if !had_tiles {
            "tiles: waiting for a tile (blik --tile-into=THIS_SOCKET)".to_string()
        } else if refused > 0 {
            format!("tiles: {refused} EDL file(s) refused; {how} move the focus, double click fills, q closes a tile")
        } else {
            format!("tiles: {how} move the focus, double click fills, q closes a tile, shift+w goes back")
        });
    }

    /// Close every tile; the viewer shows blik's list again.
    fn tiles_end(&mut self, why: &str) {
        if let Some(mut t) = self.video_tiles.take() {
            t.close_all(self.verbose);
            #[cfg(feature = "ipc")]
            self.release_owners(std::mem::take(&mut t.gone_owners));
        }
        if self.verbose {
            println!("blik: tiles off");
        }
        self.status = Some(why.to_string());
        self.refocus();
    }

    /// The last tile closed: blik quits (`--tiles`), or goes back to the viewer (shift+w).
    fn tiles_after_close(&mut self, ctx: &egui::Context) {
        let Some(t) = self.video_tiles.as_ref() else {
            return;
        };
        if !t.tiles.is_empty() {
            return;
        }
        if t.from_viewer {
            self.tiles_end("tiles closed");
        } else if !t.quitting {
            if let Some(t) = self.video_tiles.as_mut() {
                t.quitting = true;
            }
            self.request_quit(ctx);
        }
    }

    /// D-328: every tile's close begun (`begin_video_closes`).
    pub(crate) fn tiles_begin_closes(&mut self) {
        if let Some(t) = self.video_tiles.as_mut() {
            t.begin_closes();
        }
    }

    /// On exit: every core's renderer goes while eframe's OpenGL context is still current.
    pub(crate) fn tiles_exit(&mut self) {
        if let Some(t) = self.video_tiles.as_mut() {
            t.close_all(self.verbose);
        }
    }

    /// The tiles' commands (`[keys.tiles]`). Without tiles only shift+w acts; the rest says so.
    pub(crate) fn tiles_command(&mut self, cmd: Command, ctx: &egui::Context) {
        if cmd == Command::TilesToggle {
            return self.tiles_toggle();
        }
        if matches!(cmd, Command::ClipScreenNext | Command::ClipScreenPrev) {
            self.clip_screen_step(cmd == Command::ClipScreenNext);
            ctx.request_repaint();
            return;
        }
        if matches!(cmd, Command::ClipPick | Command::ClipPickSame) {
            self.clip_pick(cmd == Command::ClipPickSame);
            ctx.request_repaint();
            return;
        }
        if cmd == Command::TilesCloseAll && self.video_tiles.is_some() {
            return self.tiles_close_all(ctx);
        }
        // T-364 (D-363): the sound on every tile / the focused one, for the session
        if cmd == Command::TilesSound && self.video_tiles.is_some() {
            let to = match self.tiles_cfg.sound {
                TileSound::All => TileSound::Focused,
                TileSound::Focused => TileSound::All,
            };
            return self.tile_sound_to(to, ctx);
        }
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return self.alert(format!(
                "{}: the video tiles are closed (shift+w opens them)",
                cmd.name()
            ));
        };
        if t.tiles.is_empty() {
            return;
        }
        // the keys go through what the zoom shows
        let len = t.on_screen();
        let before = t.focus;
        match cmd {
            Command::TileNext | Command::TilePrev => {
                t.focus = tiles::step(t.focus, len, cmd == Command::TileNext);
            }
            Command::TileLeft | Command::TileRight | Command::TileUp | Command::TileDown => {
                let dir = match cmd {
                    Command::TileLeft => Dir::Left,
                    Command::TileRight => Dir::Right,
                    Command::TileUp => Dir::Up,
                    _ => Dir::Down,
                };
                if let Some(j) = t.beside(dir) {
                    t.focus = j;
                }
            }
            Command::TileBig => {
                let to = t.big_place();
                t.swap_focused(to, verbose);
            }
            Command::TileMoveLeft
            | Command::TileMoveRight
            | Command::TileMoveUp
            | Command::TileMoveDown => {
                let dir = match cmd {
                    Command::TileMoveLeft => Dir::Left,
                    Command::TileMoveRight => Dir::Right,
                    Command::TileMoveUp => Dir::Up,
                    _ => Dir::Down,
                };
                if let Some(j) = t.beside(dir) {
                    t.swap_focused(j, verbose);
                }
            }
            Command::TileFill => {
                let on = !t.filled;
                t.set_fill(on, verbose);
            }
            Command::TileGrow | Command::TileShrink => {
                if cmd == Command::TileGrow {
                    t.swap_focused(0, verbose);
                    t.share = Some(
                        t.share
                            .map_or(0, |i| (i + 1).min(collage::BIG_SHARES.len() - 1)),
                    );
                } else {
                    t.share = t.share.and_then(|i| i.checked_sub(1));
                }
                let line = match t.share {
                    Some(i) => format!(
                        "tiles: the large tile {:.0} % of the width",
                        collage::BIG_SHARES[i] * 100.0
                    ),
                    None => format!("tiles: layout {}", t.layout.name()),
                };
                if verbose {
                    println!("blik: tiles size {}", t.layout_label());
                }
                self.status = Some(line);
                ctx.request_repaint();
                return;
            }
            Command::TilesLayout if t.share.is_some() => {
                // alt+l from a share goes back to the layout it left (D-276)
                t.share = None;
                if verbose {
                    println!("blik: tiles layout {}", t.layout.name());
                }
                self.status = Some(format!("tiles: layout {}", t.layout.name()));
                ctx.request_repaint();
                return;
            }
            Command::TilesLayout => {
                let next = t.layout.next_tile_layout();
                if let Some(line) = t.set_layout(next, verbose) {
                    self.status = Some(line);
                }
                ctx.request_repaint();
                return;
            }
            Command::TilesLayoutTo(l) => {
                self.status = Some(
                    t.set_layout(l, verbose)
                        .unwrap_or_else(|| format!("tiles: layout {} already", l.name())),
                );
                ctx.request_repaint();
                return;
            }
            Command::TilesFewer | Command::TilesMore => {
                self.status = Some(t.zoom_step(cmd == Command::TilesMore, verbose));
                ctx.request_repaint();
                return;
            }
            Command::TilesReorder => {
                let on = t.reorder_toggle(verbose);
                self.status = Some(if on {
                    "rearrange tiles: click them in their new order; right click undoes, Esc cancels"
                        .to_string()
                } else {
                    "rearrange tiles: off, the order unchanged".to_string()
                });
                ctx.request_repaint();
                return;
            }
            Command::TilesPauseAll => {
                let pause = t.any_playing();
                let n = t.pause_all(pause);
                let line = format!(
                    "tiles: every tile {} ({n})",
                    if pause { "paused" } else { "playing" }
                );
                if verbose {
                    println!("blik: {line}");
                }
                self.status = Some(line);
                ctx.request_repaint();
                return;
            }
            Command::TileClose => {
                let i = t.focus;
                t.close(i, verbose);
                ctx.request_repaint();
                return self.tiles_after_close(ctx);
            }
            _ => {}
        }
        if verbose && t.focus != before {
            if let Some(f) = t.focused() {
                println!("blik: tile focus {}", f.n);
            }
        }
        // a filled window shows the focused tile: the one it leaves is held, the one it shows plays
        t.settle();
        ctx.request_repaint();
    }

    /// A view tile with the focus has a text field up (T-208): the window leaves egui's focus alone.
    pub(crate) fn tiles_view_prompt_open(&self) -> bool {
        self.video_tiles
            .as_ref()
            .and_then(|t| t.tiles.get(t.focus))
            .and_then(|x| x.view.as_ref())
            .is_some_and(|v| v.prompt_open())
    }

    /// Close every tile (T-388, D-375): under `[video] tiles_close_all_confirm` the first press asks on
    /// the plate and the second closes; each tile closes as q closes it, the last as q on the last.
    fn tiles_close_all(&mut self, ctx: &egui::Context) {
        let verbose = self.verbose;
        let confirm = self.tiles_cfg.close_all_confirm;
        let key = self.tile_key_of(Command::TilesCloseAll);
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        let n = t.tiles.len();
        if n == 0 {
            return;
        }
        if confirm && !t.close_all_asked {
            t.close_all_asked = true;
            if verbose {
                println!("blik: tiles close all asked ({n})");
            }
            let again = if key.is_empty() {
                "a click again closes them".to_string()
            } else {
                format!("{key} or a click again closes them")
            };
            self.status = Some(format!(
                "close all {n} tiles? {again}; any other key keeps them"
            ));
            ctx.request_repaint();
            return;
        }
        t.close_all_asked = false;
        if verbose {
            println!("blik: tiles close all ({n})");
        }
        while !t.tiles.is_empty() {
            let last = t.tiles.len() - 1;
            t.close(last, verbose);
        }
        self.status = Some(format!("tiles: all {n} closed"));
        ctx.request_repaint();
        self.tiles_after_close(ctx);
    }

    /// What a command of the tiles changes on screen (T-601).
    pub(crate) fn tiles_seen(&self) -> String {
        self.video_tiles.as_ref().map_or_else(String::new, |t| {
            let order: Vec<usize> = t.tiles.iter().map(|x| x.n).collect();
            let screen = t.screens.as_ref().map(|s| s.at);
            format!(
                "{}{}{:?}{:?}{order:?}{:?}{screen:?}{}",
                t.focus,
                t.filled,
                t.layout,
                t.share,
                t.reorder,
                t.zoom_shows()
            )
        })
    }

    /// The close-all question is asked and waits for its answer (T-388): its line stays on the plate
    /// (`settle_status`), since a press after a faded question would close every tile unasked.
    pub(crate) fn tiles_question_open(&self) -> bool {
        self.video_tiles.as_ref().is_some_and(|t| t.close_all_asked)
    }

    /// The close-all question kept (T-388): any key but its own, or a press off its button; false when
    /// nothing was asked.
    pub(crate) fn tiles_close_all_keep(&mut self) -> bool {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut().filter(|t| t.close_all_asked) else {
            return false;
        };
        t.close_all_asked = false;
        let n = t.tiles.len();
        if verbose {
            println!("blik: tiles close all kept ({n})");
        }
        self.status = Some(format!("close all: kept, {n} tiles"));
        true
    }

    /// Whether the bar over the tiles shows this frame (T-391, D-371): always for a strip of its own;
    /// over the tiles while the pointer is in `strip` (its 36 px at the window's edge), its more list or
    /// the close-all question is open, and `tiles_bar_hide_secs` after the last of those (the window's
    /// open counts as one). What works a tile only keeps a bar that shows, it opens none (D-503): the
    /// pointer on a tile's row, strip or slider, a list or a menu of a tile, a button held down. A hide
    /// is a scheduled repaint, never a frame loop.
    pub(crate) fn tiles_bar_shows(&mut self, ctx: &egui::Context, strip: egui::Rect) -> bool {
        let Some(hide) = self.tiles_cfg.bar_hides else {
            return true;
        };
        let verbose = self.verbose;
        let bottom = self.tiles_cfg.bar == blik_core::config::TilesBar::Bottom;
        let Some(t) = self.video_tiles.as_mut() else {
            return false;
        };
        let now = std::time::Instant::now();
        let (pointer, down) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.any_down()));
        // as the frame before drew them
        let controls = [t.row_prev, t.line_prev, t.column_prev];
        let on_controls = pointer.is_some_and(|p| controls.iter().flatten().any(|r| r.contains(p)));
        // D-505: at the top and the sides a tile's own controls stand inside the bar's strip. They are
        // drawn some frames after the pointer comes, so the strip waits for those before it opens the bar
        let in_strip =
            pointer.is_some_and(|p| strip.contains(p)) && (bottom || t.bar_shown || !on_controls);
        t.bar_near = if in_strip {
            t.bar_near.saturating_add(1)
        } else {
            0
        };
        let at_edge = in_strip && (bottom || t.bar_shown || t.bar_near > BAR_WAITS);
        if in_strip && !at_edge {
            ctx.request_repaint();
        }
        let opens =
            at_edge || t.more.is_some_and(|m| m.at == more::MoreAt::Bar) || t.close_all_asked;
        // T-471 (D-398): its hide reshapes the tiles, and a button aimed at would move from under the press
        let works = on_controls || down || t.more.is_some() || t.menu.is_some();
        let held = opens || (t.bar_shown && works);
        if held {
            t.bar_held_at = Some(now);
        }
        let left = t.bar_held_at.map_or(std::time::Duration::ZERO, |at| {
            hide.saturating_sub(now.duration_since(at))
        });
        let shown = !left.is_zero();
        if shown && !held {
            ctx.request_repaint_after(left);
        }
        if shown != t.bar_shown {
            t.bar_shown = shown;
            if verbose {
                println!("blik: tiles bar {}", if shown { "shown" } else { "away" });
            }
        }
        if !shown {
            t.bar_rect = None;
            t.close_all_ok.clear();
        }
        shown
    }

    /// Esc with a more list open (T-390, D-374): the list closes and the key does nothing else; false
    /// when no list is open.
    pub(crate) fn tiles_more_close(&mut self) -> bool {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return false;
        };
        let Some(m) = t.more.take() else {
            return false;
        };
        if verbose {
            match m.at {
                more::MoreAt::Tile(n) => println!("blik: tile {n} more closed"),
                more::MoreAt::Bar => println!("blik: tiles bar more closed"),
            }
        }
        true
    }

    /// Esc in the reorder mode (T-365, D-359): it ends with the order unchanged; false when it is off.
    pub(crate) fn tiles_reorder_cancel(&mut self) -> bool {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut().filter(|t| t.reorder.is_some()) else {
            return false;
        };
        t.reorder = None;
        if verbose {
            println!("blik: tiles reorder cancelled");
        }
        self.status = Some("rearrange tiles: cancelled, the order unchanged".to_string());
        true
    }

    /// Esc over a filled tile (T-207, D-259): back to the cells; false when no tile fills the window.
    pub(crate) fn tiles_unfill(&mut self) -> bool {
        let verbose = self.verbose;
        match self.video_tiles.as_mut() {
            Some(t) if t.filled => {
                t.set_fill(false, verbose);
                true
            }
            _ => false,
        }
    }

    /// A key over the tiles: blik's `[keys.tiles]` keys run as commands (false); every other key goes
    /// to the focused tile's mpv by its input.conf name (true = taken).
    pub(crate) fn tiles_key(&mut self, chord: &KeyChord, repeat: bool) -> bool {
        // the screens' keys are blik's only while clip screens are open; else the tile's mpv as before
        let screens = self
            .video_tiles
            .as_ref()
            .is_some_and(|t| t.screens.is_some());
        let table = self
            .keymap
            .lookup(Mode::Tiles, chord)
            .filter(|c| screens || !c.clip_screens_only());
        // a view tile with the focus (T-208): its open prompt, picker or help takes every key, `?`
        // shows its own keys; the tiles' own keys stay the window's, every other key is the view's
        let focused_view = self.video_tiles.as_mut().and_then(|t| {
            let f = t.focus;
            t.tiles.get_mut(f).and_then(|x| x.view.as_mut())
        });
        if let Some(view) = focused_view {
            // T-254: a key the view's controller bound on its socket is the view's, over the tiles'
            // table (D-277: a controller's bind wins over blik's tables); the view runs the bind
            #[cfg(feature = "ipc")]
            let bound = view.ipc.as_ref().is_some_and(|st| st.bound(chord));
            #[cfg(not(feature = "ipc"))]
            let bound = false;
            // a view tile's i and shift+i are its own view's (D-278)
            if bound
                || view.owns_keys()
                || table.is_none()
                || matches!(
                    table,
                    Some(Command::Help | Command::ToggleInfo | Command::VideoStats)
                )
            {
                view.fed_chords.push((*chord, repeat));
                return true;
            }
            return false;
        }
        if table.is_some() {
            return false;
        }
        // clip screens (T-218): mpv's zoom keys and the flash's `b` act on every tile at once
        if self.clip_view_key(chord) {
            return true;
        }
        // clip screens (T-217): mpv's transport keys act on every tile at once
        if let Some(op) = chord.mpv_name().and_then(|n| clip_screens::op_for_key(&n)) {
            if self.clip_transport(op) {
                return true;
            }
        }
        if let (Some(v), Some(name)) = (self.tiles_focused_video(), chord.mpv_name()) {
            v.key(&name);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_focus_outline_stays_in_the_window_and_off_every_other_cell() {
        // T-342, D-335: each cell grown by the outline's width (its stroke drawn outside) stays inside
        // the window's content and overlaps no other cell, in every tiles layout and count
        let window = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0));
        let area = tiles_area(window);
        // T-416: at 99 tiles the grid's last row sums 40-odd f32 steps and ends about 1e-4 px past
        // the area (43 tiles: 1080.0001); the same 0.01 px the overlap check below allows
        let inside = window.expand(0.01);
        for layout in Layout::TILES {
            for n in 1..=tiles::MOST {
                let aspects: Vec<f32> = (0..n)
                    .map(|i| if i % 3 == 2 { 9.0 / 16.0 } else { 16.0 / 9.0 })
                    .collect();
                let cells: Vec<egui::Rect> = collage::layout(layout, to_pane(area), &aspects, GAP)
                    .into_iter()
                    .map(to_rect)
                    .collect();
                for (i, c) in cells.iter().enumerate() {
                    let stroke = c.expand(OUTLINE);
                    assert!(
                        inside.contains_rect(stroke),
                        "{layout:?} {n}: cell {i} {c:?} outline leaves {window:?}"
                    );
                    for (j, d) in cells.iter().enumerate() {
                        if i != j {
                            let over = stroke.intersect(d.shrink(0.01));
                            assert!(
                                over.width() <= 0.0 || over.height() <= 0.0,
                                "{layout:?} {n}: cell {i}'s outline covers cell {j}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_tile_rect_lands_on_whole_pixels_at_any_scale() {
        // a 2x2 layout's second column starts at a fraction of a pixel (T-217)
        let r = egui::Rect::from_min_size(egui::pos2(1722.4, 710.6), egui::vec2(1255.3, 705.8));
        for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
            let s = snap_px(r, ppp);
            let whole = |v: f32| ((v * ppp) - (v * ppp).round()).abs() < 1e-3;
            for v in [s.min.x, s.min.y, s.max.x, s.max.y] {
                assert!(whole(v), "{v} at {ppp}");
            }
            assert!(
                (s.min.x - r.min.x).abs() <= 0.5 / ppp && (s.max.y - r.max.y).abs() <= 0.5 / ppp
            );
            // the texture's size (rounded pixels) is the drawn size: no resampling
            assert!(whole(s.width()) && whole(s.height()));
        }
    }

    fn tiles_of(rects: &[egui::Rect]) -> Tiles {
        Tiles {
            tiles: rects
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let mut t = Tile::new(i + 1, vec![format!("{i}.mkv").into()]);
                    t.rect = *r;
                    t
                })
                .collect(),
            focus: 0,
            filled: false,
            layout: Layout::Grid,
            from_viewer: true,
            had_tiles: true,
            #[cfg(feature = "ipc")]
            next_n: rects.len() + 1,
            gone_owners: Vec::new(),
            quitting: false,
            sound_for: None,
            pressed: None,
            pairs: pointer::Pairs::default(),
            last_pointer: None,
            share: None,
            zoom: None,
            zoom_turned: 0.0,
            packed: None,
            fill_pauses: true,
            sound_all: false,
            area: None,
            room: None,
            printed: String::new(),
            info: None,
            screens: None,
            starter: None,
            outline: OutlineTimer::new(None, std::time::Instant::now()),
            bar_rect: None,
            bar_logged: Vec::new(),
            reorder: None,
            hover_moved: None,
            woke_at: None,
            line_prev: None,
            row_logged: None,
            more: None,
            menu: None,
            row_prev: None,
            said: Default::default(),
            line_sent: None,
            volume_sent: None,
            slider_for: None,
            column_prev: None,
            bar_more_logged: String::new(),
            close_all_asked: false,
            close_all_ok: Vec::new(),
            bar_shown: true,
            bar_held_at: Some(std::time::Instant::now()),
            bar_near: 0,
        }
    }

    #[test]
    fn the_outline_hides_after_its_seconds_and_returns_on_a_focus_change_a_key_or_the_pointer() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let s = Duration::from_secs;
        // None (the default, 0 in the config): always shown, never a wake
        let mut keep = OutlineTimer::new(None, t0);
        assert_eq!(keep.update(t0 + s(3600), 0, false), (true, false, None));
        // 2 s: shown with the time left, hidden at 2 s, said once
        let mut o = OutlineTimer::new(Some(s(2)), t0);
        assert_eq!(o.update(t0 + s(1), 0, false), (true, false, Some(s(1))));
        assert_eq!(o.update(t0 + s(2), 0, false), (false, true, None));
        assert_eq!(o.update(t0 + s(5), 0, false), (false, false, None));
        // a key or the pointer brings it back for another 2 s
        assert_eq!(o.update(t0 + s(6), 0, true), (true, true, Some(s(2))));
        assert_eq!(o.update(t0 + s(8), 0, false), (false, true, None));
        // a focus change brings it back too
        assert_eq!(o.update(t0 + s(9), 1, false), (true, true, Some(s(2))));
    }

    fn r(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    #[test]
    fn a_hit_finds_the_tile_shown_under_the_pointer() {
        let area = r(0.0, 0.0, 200.0, 100.0);
        let mut t = tiles_of(&[r(0.0, 0.0, 100.0, 100.0), r(100.0, 0.0, 100.0, 100.0)]);
        assert_eq!(t.hit(egui::pos2(50.0, 50.0), area), Some(0));
        assert_eq!(t.hit(egui::pos2(150.0, 50.0), area), Some(1));
        // filled: only the focused tile shows, over the whole area
        t.focus = 1;
        t.filled = true;
        assert_eq!(t.hit(egui::pos2(50.0, 50.0), area), Some(1));
        assert_eq!(t.shown(0, area), None);
    }

    #[test]
    fn the_big_place_and_a_swap_move_the_tile_and_the_focus_with_it() {
        let cells = [
            r(0.0, 0.0, 10.0, 10.0),
            r(10.0, 0.0, 10.0, 10.0),
            r(20.0, 0.0, 10.0, 10.0),
        ];
        let mut t = tiles_of(&cells);
        // best and grid: the first place; centre: the middle (D-275)
        t.layout = Layout::Best;
        assert_eq!(t.big_place(), 0);
        t.layout = Layout::Centre;
        assert_eq!(t.big_place(), 1);
        t.layout = Layout::Best;
        t.focus = 2;
        t.sound_for = Some(2);
        let to = t.big_place();
        t.swap_focused(to, false);
        let order: Vec<usize> = t.tiles.iter().map(|x| x.n).collect();
        assert_eq!((order, t.focus, t.sound_for), (vec![3, 2, 1], 0, None));
        // a swap with itself or past the end changes nothing
        t.swap_focused(0, false);
        t.swap_focused(9, false);
        assert_eq!(t.tiles.iter().map(|x| x.n).collect::<Vec<_>>(), [3, 2, 1]);
        // the tile in the big place moves on with the next swap, the focus with it
        t.swap_focused(1, false);
        assert_eq!(
            (t.tiles.iter().map(|x| x.n).collect::<Vec<_>>(), t.focus),
            (vec![2, 3, 1], 1)
        );
    }

    #[test]
    fn a_share_names_itself_and_a_layout_set_leaves_it() {
        let cells = [r(0.0, 0.0, 10.0, 10.0), r(10.0, 0.0, 10.0, 10.0)];
        let mut t = tiles_of(&cells);
        assert_eq!(t.layout_label(), "grid");
        t.share = Some(1);
        assert_eq!(t.layout_label(), "share60");
        // the same layout set again still leaves the share (the socket's blik-tiles-layout)
        assert!(t.set_layout(Layout::Grid, false).is_some());
        assert_eq!((t.share, t.layout_label()), (None, "grid".to_string()));
        assert!(t.set_layout(Layout::Grid, false).is_none());
        // a fill with no started cores holds none and leaves no trace
        t.set_fill(true, false);
        assert!(t.filled && t.tiles.iter().all(|x| x.held.is_none()));
        t.set_fill(false, false);
        assert!(!t.filled);
    }

    #[test]
    fn the_zoom_shows_the_first_tiles_and_takes_the_focus_along() {
        let area = r(0.0, 0.0, 120.0, 10.0);
        let mut t = tiles_of(&[0.0; 7].map(|_| r(0.0, 0.0, 10.0, 10.0)));
        for (i, x) in t.tiles.iter_mut().enumerate() {
            x.rect = r(10.0 * i as f32, 0.0, 10.0, 10.0);
        }
        t.focus = 6;
        let hidden = |t: &Tiles| (0..7).filter(|i| t.out_of_sight(*i)).collect::<Vec<_>>();
        assert_eq!(t.zoom_step(true, false), "all 7 tiles");
        assert!(hidden(&t).is_empty());
        assert_eq!(t.zoom_step(false, false), "6 of 7 tiles");
        assert_eq!((t.focus, t.zoomed()), (5, true));
        // the hidden one is under no pointer and beside nobody
        assert_eq!(
            (t.shown(6, area), t.hit(egui::pos2(65.0, 5.0), area)),
            (None, None)
        );
        assert_eq!((t.beside(Dir::Left), t.beside(Dir::Right)), (Some(4), None));
        for words in [
            "4 of 7 tiles",
            "3 of 7 tiles",
            "2 of 7 tiles",
            "2 of 7 tiles, no fewer",
        ] {
            assert_eq!(t.zoom_step(false, false), words);
        }
        assert_eq!(hidden(&t), [2, 3, 4, 5, 6]);
        // a fill is one step further in: out of it the zoom is as before. The others are out of sight whether
        // it holds them or not (`tile_fill`)
        t.set_fill(true, false);
        for holds in [true, false] {
            t.fill_pauses = holds;
            assert_eq!(hidden(&t), [0, 2, 3, 4, 5, 6]);
        }
        assert_eq!(
            t.zoom_step(false, false),
            "tiles: one tile fills the window"
        );
        assert_eq!(
            (t.zoom_step(true, false).as_str(), t.filled),
            ("2 of 7 tiles", false)
        );
        // the reorder mode shows them all
        t.reorder_toggle(false);
        assert_eq!((t.on_screen(), t.zoom_shows()), (7, 2));
        assert!(hidden(&t).is_empty());
        t.reorder_toggle(false);
        // the stop stays while tiles close, until there are no more than it shows
        while t.tiles.len() > 3 {
            t.close(0, false);
        }
        assert_eq!((t.on_screen(), t.zoomed()), (2, true));
        t.close(0, false);
        assert_eq!((t.on_screen(), t.zoomed()), (2, false));
        assert_eq!(t.zoom_step(false, false), "2 tiles, no fewer");
    }

    /// Audit entry 26: a tile that closes in the reorder mode moves the ones after it, their picks stay theirs.
    #[test]
    fn a_pick_stays_with_its_tile_when_another_closes() {
        let cells: Vec<_> = (0..5u8)
            .map(|i| r(f32::from(i) * 10.0, 0.0, 10.0, 10.0))
            .collect();
        let numbers = |t: &Tiles| t.tiles.iter().map(|x| x.n).collect::<Vec<_>>();
        let mut t = tiles_of(&cells);
        t.layout = Layout::Grid;
        assert!(t.reorder_toggle(false));
        // the tiles 4 and 3 are picked, then 1 closes, and 2 is picked at its new place: 5 is the last
        assert!(!t.reorder_pick(3, false) && !t.reorder_pick(2, false));
        t.close(0, false);
        assert_eq!(numbers(&t), [2, 3, 4, 5]);
        let shown: Vec<_> = (0..4).map(|i| t.picked_as(i)).collect();
        assert_eq!(shown, [None, Some(2), Some(1), None]);
        assert!(t.reorder_pick(0, false));
        assert_eq!(numbers(&t), [4, 3, 2, 5]);
        // the picked one closes: its place is free again
        let mut t = tiles_of(&cells);
        t.layout = Layout::Grid;
        t.reorder_toggle(false);
        t.reorder_pick(4, false);
        t.close(4, false);
        assert_eq!(
            (t.picked_as(0), t.reorder.as_deref()),
            (None, Some(&[][..]))
        );
        // the last unpicked but one closes: the order is complete
        t.reorder_pick(3, false);
        t.reorder_pick(2, false);
        t.close(1, false);
        assert_eq!((numbers(&t), t.reorder.is_none()), (vec![4, 3, 1], true));
        // one tile left has no order
        t.reorder_toggle(false);
        t.close(0, false);
        t.reorder = Some(Vec::new());
        t.close(0, false);
        assert!(t.reorder.is_none());
    }

    #[test]
    fn closing_keeps_the_focus_on_a_live_tile() {
        let cells = [
            r(0.0, 0.0, 10.0, 10.0),
            r(10.0, 0.0, 10.0, 10.0),
            r(20.0, 0.0, 10.0, 10.0),
        ];
        // a tile before the focus closes: the focus stays on the same tile
        let mut t = tiles_of(&cells);
        t.focus = 2;
        t.close(0, false);
        assert_eq!((t.focus, t.tiles[t.focus].n), (1, 3));
        // the focused last tile closes: the one before it takes the focus
        let mut t = tiles_of(&cells);
        t.focus = 2;
        t.close(2, false);
        assert_eq!((t.focus, t.tiles[t.focus].n), (1, 2));
        // the focused first tile closes: the next one (now first) has it
        let mut t = tiles_of(&cells);
        t.close(0, false);
        assert_eq!((t.focus, t.tiles[t.focus].n), (0, 2));
        // one left: no fill
        t.filled = true;
        t.close(0, false);
        assert!(!t.filled);
        t.close(0, false);
        assert!(t.tiles.is_empty());
    }

    #[test]
    fn a_tile_ends_once_started_and_its_helper_is_told() {
        // T-169: a tile whose core has not started is not ended (it waits for the next frame); a
        // started tile without a core, or one blik closes, is
        let mut tile = Tile::new(1, Vec::new());
        assert!(!tile.ended());
        tile.pending = false;
        assert!(tile.ended());
        let mut t = tiles_of(&[r(0.0, 0.0, 10.0, 10.0), r(10.0, 0.0, 10.0, 10.0)]);
        t.tiles[1].owner = Some(7);
        t.tiles[1].pending = false;
        t.tiles[1].closing = true;
        assert!(t.tiles[1].ended());
        assert!(!t.tiles[0].ended());
        t.close(1, false);
        t.close(0, false);
        // only the helper that asked for a tile is told, once
        assert_eq!(t.gone_owners, vec![7]);
    }
}
