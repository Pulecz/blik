//! Video tiles (T-161, D-226, DESIGN 25): several videos in one window, each tile its own mpv (a
//! libmpv core with its own render context and its own list), laid out by the collage's functions.
//! The focus, fill and close keys are blik's (`[keys.tiles]`); every other key goes to the focused
//! tile's mpv, and the mouse over a tile to that tile's. A tile may answer its own socket, served by
//! blik (T-169, D-227): `blik-tile-open` on the window's socket adds one, `--tile-into` asks for it.

use eframe::egui;

use blik_core::collage::{self, Dir, Layout};
use blik_core::compare::Pane;
use blik_core::config::TileSound;
use blik_core::{clip_screens, tiles, Command, KeyChord, Mode};

use crate::{color, video, video_path, App};

mod bar;
pub(crate) mod buttons;
mod clip_transport;
mod ctl;
pub(crate) use ctl::{draw_answer, Answers, Ctl, To};
mod clip_view;
mod more;
mod timeline;

pub(crate) use bar::split as bar_split;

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
pub(crate) const NEED_GLOW: &str =
    "tiles play on the OpenGL renderer: set [perf] renderer = \"glow\" (and no --no-gpu)";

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

/// T-271 (D-313): the tile the pointer focuses as it moves over tile `under`: that tile, when focus
/// follows the pointer, the pointer `moved` inside the window (it was in the window before and its
/// place changed: a window mapped under a still pointer gets an enter, which is no move), no button
/// is held (a drag, a press going to one tile) and it is not the focused one already. A layout
/// moving under a still pointer sends no move at all; a filled window shows one tile, the focused one.
fn pointer_focus(
    by_pointer: bool,
    focus: usize,
    under: Option<usize>,
    held: bool,
    moved: bool,
) -> Option<usize> {
    let i = under?;
    (by_pointer && moved && !held && i != focus).then_some(i)
}

/// T-447 (D-397): whether a move to `p` over tile `i` counts as one for the row: a move into another
/// tile always; inside the tile, `WAKE_MOVE` or more from `from`, where the last counted move ended.
fn row_wakes(last: Option<usize>, from: Option<egui::Pos2>, i: usize, p: egui::Pos2) -> bool {
    last != Some(i) || from.is_none_or(|q| q.distance(p) >= crate::glyph::WAKE_MOVE)
}

/// T-344, T-448 (loupe#1): whether this frame's events hold input that keeps the outline: a key
/// press, a button, the wheel, or a motion onto another device pixel than the one before it (the
/// first against `last`, the pointer's place before this frame). A sub-pixel step or a repeat at
/// the same pixel is no pointer at work.
fn input_active(events: &[egui::Event], last: Option<egui::Pos2>, ppp: f32) -> bool {
    let px = |p: egui::Pos2| ((p.x * ppp).round(), (p.y * ppp).round());
    let mut last = last;
    for e in events {
        match e {
            egui::Event::Key { pressed: true, .. }
            | egui::Event::PointerButton { .. }
            | egui::Event::MouseWheel { .. } => return true,
            egui::Event::PointerMoved(p) => {
                if last.is_none_or(|q| px(q) != px(*p)) {
                    return true;
                }
                last = Some(*p);
            }
            _ => {}
        }
    }
    false
}

/// T-447 (D-397): when the row's 2 s count from: the last move `at`, or `now` while the pointer `p`
/// rests on the row or the strip as last drawn, so a row under a resting pointer stays.
fn row_since(
    at: std::time::Instant,
    p: egui::Pos2,
    held_on: [Option<egui::Rect>; 3],
    now: std::time::Instant,
) -> std::time::Instant {
    if held_on.iter().flatten().any(|r| r.contains(p)) {
        now
    } else {
        at
    }
}

/// T-471: the rects a press is told against: this frame's row with its tile's number, the row's
/// rect in the frame before (egui hit-tests a press against the widgets of the frame before, so a
/// row new this frame takes no press), the timeline, the open more list and the bar.
#[derive(Clone, Copy)]
struct PressRects {
    row: Option<(usize, egui::Rect)>,
    row_last: Option<egui::Rect>,
    line: Option<egui::Rect>,
    /// T-480: the strip's raised volume slider.
    column: Option<egui::Rect>,
    list: Option<egui::Rect>,
    bar: Option<egui::Rect>,
}

/// T-471: what a press or release at `p` lands on, said under `--verbose` so a lost row click names
/// where it went: `under` the tile under it, `moved` the tile the pointer last moved over and how
/// many ms ago (the row shows `SHOWN_FOR` after a move).
fn press_target(
    p: egui::Pos2,
    at: PressRects,
    under: Option<usize>,
    moved: Option<(usize, u128)>,
) -> String {
    if at.list.is_some_and(|r| r.contains(p)) {
        return "list".to_string();
    }
    if let Some((n, _)) = at.row.filter(|(_, r)| r.contains(p)) {
        return if at.row_last.is_some_and(|q| q.contains(p)) {
            format!("row {n}")
        } else {
            format!("row {n}, not drawn there the frame before")
        };
    }
    if let Some((n, _)) = at.row.filter(|_| at.line.is_some_and(|r| r.contains(p))) {
        return format!("strip {n}");
    }
    if let Some((n, _)) = at.row.filter(|_| at.column.is_some_and(|r| r.contains(p))) {
        return format!("slider {n}");
    }
    if at.bar.is_some_and(|r| r.contains(p)) {
        return "bar".to_string();
    }
    let Some(n) = under else {
        return "no tile".to_string();
    };
    let row = match at.row {
        Some((m, _)) => format!("the row on tile {m}"),
        None => "no row".to_string(),
    };
    match moved {
        Some((m, ms)) => format!("tile {n} ({row}; moved {ms} ms ago over tile {m})"),
        None => format!("tile {n} ({row}; no move yet)"),
    }
}

/// A tile's own mpv flags (T-178, D-232): the window's command line for its first tiles, a helper's
/// `blik-tile-open` options for the tile it asked for; never another tile's.
#[derive(Debug, Clone, Default)]
pub(crate) struct OwnFlags {
    /// `--http-header-fields`: sent with every URL the tile's core loads (the controller's
    /// credential).
    pub(crate) headers: std::sync::Arc<[(String, String)]>,
    /// `--image-display-duration`: `Some(None)` = inf, `None` = mpv's default.
    pub(crate) duration: Option<Option<f32>>,
    /// `--log-file=PATH` of the helper that asked for the tile (D-255); `None`: the window's own
    /// `--log-file` with `-tileN`, or no log.
    pub(crate) log_file: Option<std::path::PathBuf>,
}

impl OwnFlags {
    /// Set on a core before its list loads: one `http-header-fields` entry per field (mpv's
    /// `change-list ... append` takes one entry whole, so a comma in a value stays in it).
    fn apply(&self, v: &video::Video) -> Result<(), String> {
        for (name, value) in self.headers.iter() {
            let field = format!("{name}: {value}");
            let r = v.command(&["change-list", "http-header-fields", "append", &field]);
            if r < 0 {
                return Err(format!(
                    "tile header field {name}: {}",
                    video::error_text(r)
                ));
            }
        }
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
    files: Vec<String>,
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
}

/// A tile held for another tile's fill: whether it was paused already, and its mute when blik muted it
/// (`tile_sound = "all"`; under "focused" the focus already mutes it).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    paused: bool,
    muted: Option<bool>,
}

impl Tile {
    fn new(n: usize, files: Vec<String>) -> Tile {
        Tile {
            n,
            video: None,
            files,
            tex: None,
            rect: egui::Rect::NOTHING,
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
        }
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
fn edl_ok(f: &str) -> bool {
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
    /// The pointer's last place inside the window (T-271); None = it left or never came.
    last_pointer: Option<egui::Pos2>,
    /// alt+] / alt+[ (T-226, D-276): the big tile's share of the width, an index into
    /// `collage::BIG_SHARES`; None = the layout.
    share: Option<usize>,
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
    /// The reorder mode (T-365, D-359): the places picked so far, in the order clicked; None = off.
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

/// The focus outline's timeout (T-344, D-336): with `hides` set it hides after that long without a
/// focus change, a key or a pointer move, and the next one shows it again; None keeps it shown.
#[derive(Debug, Clone)]
struct OutlineTimer {
    hides: Option<std::time::Duration>,
    since: std::time::Instant,
    focus: usize,
    shown: bool,
}

impl OutlineTimer {
    fn new(hides: Option<std::time::Duration>, now: std::time::Instant) -> OutlineTimer {
        OutlineTimer {
            hides,
            since: now,
            focus: 0,
            shown: true,
        }
    }

    /// At `now`, with tile `focus` focused and `active` (a key or the pointer this frame): whether the
    /// outline shows, whether that changed, and how long until it hides (None: it shows for good or
    /// is hidden).
    fn update(
        &mut self,
        now: std::time::Instant,
        focus: usize,
        active: bool,
    ) -> (bool, bool, Option<std::time::Duration>) {
        if active || focus != self.focus {
            self.since = now;
            self.focus = focus;
        }
        let (shown, wait) = match self.hides {
            None => (true, None),
            Some(h) => {
                let gone = now.saturating_duration_since(self.since);
                if gone >= h {
                    (false, None)
                } else {
                    (true, Some(h - gone))
                }
            }
        };
        let changed = shown != self.shown;
        self.shown = shown;
        (shown, changed, wait)
    }
}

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

/// Blocks until process `pid`, this window's parent, ends: true then; false (with its line) when it
/// cannot be watched, and the window waits for tiles as one started by hand does.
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

/// Why a screen was not shown (T-216): the socket answers mpv's "property unavailable" / "invalid
/// parameter".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoScreen {
    NoneOpen,
    OutOfRange,
}

/// `--clip-screens FILE` / `loadlist FILE clip-screens` (T-216): the screens and the one shown (0-based).
struct ClipScreens {
    list: Vec<clip_screens::Screen>,
    at: usize,
    /// By time (T-530): the second of the reference each screen begins at. None: by frame number.
    by_time: Option<f64>,
    /// The last pick of each screen with its number (T-219); a new list starts afresh.
    picks: Vec<Option<(u64, clip_screens::Pick)>>,
    /// Picks made on this list: `blik-clip-pick`'s `n`, so a pick repeated still changes the value.
    n: u64,
    /// The newest pick: its number, its screen (0-based), the pick.
    last: Option<(u64, usize, clip_screens::Pick)>,
    /// The screen's one transport (T-217, D-296), and what each screen left behind (h128).
    tr: clip_transport::Transport,
    left: Vec<Option<clip_transport::Leave>>,
    /// The screens' one zoom, pan and flash (T-218): kept across screens, the clips' shapes alike.
    view: clip_view::ClipView,
}

const NO_SCREENS: &str = "clip screens: none open (blik --clip-screens FILE)";

/// A pick as the socket gives it (T-219): `{"n", "screen", "tile", "label", "path"}` or `{"n",
/// "screen", "same": true}`, the screen and tile 1-based.
#[cfg(feature = "ipc")]
fn pick_json(n: u64, k: usize, pick: &clip_screens::Pick) -> serde_json::Value {
    match pick {
        clip_screens::Pick::Tile { tile, clip } => serde_json::json!({
            "n": n, "screen": k + 1, "tile": tile, "label": clip.label, "path": clip.path
        }),
        clip_screens::Pick::Same => serde_json::json!({"n": n, "screen": k + 1, "same": true}),
    }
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
            last_pointer: None,
            share: None,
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

    /// Where tile `i` shows now: the whole area when it fills the window, else its layout cell.
    fn shown(&self, i: usize, area: egui::Rect) -> Option<egui::Rect> {
        if self.filled {
            (i == self.focus).then_some(area)
        } else {
            self.tiles.get(i).map(|t| t.rect)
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
        } else if self.filled {
            // the filled tile closed: the tile that now has the focus fills, and plays
            self.release(self.focus);
        }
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
        for i in 0..self.tiles.len() {
            if on && i != self.focus {
                self.hold(i);
            } else if !on {
                self.release(i);
            }
        }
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

    /// Clip screens are open (T-216): they keep their own transport, so the window bar stays off
    /// there (T-364: its pause all and layouts would bypass the clip barrier, D-296).
    pub(crate) fn clip_screens_open(&self) -> bool {
        self.screens.is_some()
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

    /// The view tiles drop their decoded pictures (a colour switch, T-340).
    pub(crate) fn views_forget_decoded(&mut self) {
        for tile in &mut self.tiles {
            if let Some(view) = tile.view.as_mut() {
                view.forget_decoded();
            }
        }
    }

    /// Pause (and under `tile_sound = "all"` mute) tile `i` for another tile's fill, keeping what it
    /// had; nothing under `tile_fill = "play"`. A view tile holds its own video, slideshow and collage
    /// cells (T-363: since the controller starts every list as a view tile, a fill held nothing).
    fn hold(&mut self, i: usize) {
        let (pauses, all) = (self.fill_pauses, self.sound_all);
        let Some(tile) = self.tiles.get_mut(i) else {
            return;
        };
        if !pauses || tile.held.is_some() {
            return;
        }
        if let Some(view) = tile.view.as_mut() {
            view.fill_hold(all);
            // the marker only: the view keeps what it had
            tile.held = Some(Held {
                paused: false,
                muted: None,
            });
            return;
        }
        let Some(v) = tile.video.as_ref() else {
            return;
        };
        let held = Held {
            paused: v.paused() == Some(true),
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

    /// T-365 (D-359): the reorder mode on (a fill ends first: every tile shows its place) or off.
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
        let len = self.tiles.len();
        let Some(picks) = self.reorder.as_mut() else {
            return false;
        };
        if i >= len || picks.contains(&i) {
            return false;
        }
        picks.push(i);
        if verbose {
            println!("blik: tiles reorder pick {} as {}", i + 1, picks.len());
        }
        if picks.len() + 1 < len {
            return false;
        }
        let picks = self.reorder.take().unwrap_or_default();
        self.apply_order(&picks, verbose);
        true
    }

    /// T-365: the last pick undone (a right click); nothing to undo leaves the mode as it is. The
    /// place it held, counted from 1 (T-384), or None.
    fn reorder_undo(&mut self, verbose: bool) -> Option<usize> {
        let picks = self.reorder.as_mut()?;
        let Some(p) = picks.pop() else {
            if verbose {
                println!("blik: tiles reorder undo none");
            }
            return None;
        };
        if verbose {
            println!("blik: tiles reorder undo {}", p + 1);
        }
        Some(picks.len() + 1)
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
                .filter(|s| !s.contains("://"))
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
                        std::path::Path::new(s)
                            .file_name()
                            .map_or_else(|| s.clone(), |x| x.to_string_lossy().into_owned())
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
            return self.alert(NEED_GLOW);
        }
        if self.compare.is_some() || self.collage.is_some() {
            return self.alert("tiles: close the compare view (d) or the collage (w) first");
        }
        let marked = self.playlist.marked_count() > 0;
        let items = self.playlist.items();
        let from = if marked { 0 } else { self.playlist.cursor() };
        let files: Vec<String> = items
            .iter()
            .skip(from)
            .filter(|it| !marked || self.playlist.is_marked(it.id))
            .filter_map(|it| video_path(&it.source))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if files.is_empty() {
            return self.alert(if marked {
                "tiles: none of the marked files is a video"
            } else {
                "tiles: no video from here on (shift+w takes the marked videos, else the videos from the cursor on)"
            });
        }
        self.tiles_open(files, true);
    }

    /// Open `files` (videos) as tiles: N = least of the files, `[video] tiles` and 9, the files dealt
    /// over them as the controller deals (tile k plays k, k + N, ...). The cores start in the next
    /// frame. An EDL blik's check refuses never reaches libmpv (D-211).
    pub(crate) fn tiles_open(&mut self, files: Vec<String>, from_viewer: bool) {
        let total = files.len();
        let files: Vec<String> = files.into_iter().filter(|f| edl_ok(f)).collect();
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

    /// The clips a screen may hold: `[video] tiles`, at most `clip_screens::MOST` (T-216, D-389).
    #[cfg(feature = "ipc")]
    pub(crate) fn clip_screens_most(&self) -> usize {
        self.tiles_cfg
            .count
            .clamp(clip_screens::LEAST, clip_screens::MOST)
    }

    /// Open clip screens (T-216, D-291): screen 1's clips as tiles in `best`, each its label on a plate,
    /// the first the reference. Tiles already open close first; `from_viewer` as `tiles_open`'s.
    pub(crate) fn clip_screens_open(
        &mut self,
        screens: Vec<clip_screens::Screen>,
        how: clip_screens::Match,
        from_viewer: bool,
    ) -> Result<(), String> {
        let refuse = |why: &str| Err(format!("clip screens: {why}"));
        if !self.videos_on {
            return refuse("videos are off ([plugins] video = false)");
        }
        if self.video_setup.is_none() {
            return Err(NEED_GLOW.to_string());
        }
        if self.compare.is_some() || self.collage.is_some() {
            return refuse("close the compare view (d) or the collage (w) first");
        }
        let Some(first) = screens.first() else {
            return refuse("the list holds no screen");
        };
        let from_viewer = match self.video_tiles.take() {
            Some(mut t) => {
                t.close_all(self.verbose);
                #[cfg(feature = "ipc")]
                self.release_owners(std::mem::take(&mut t.gone_owners));
                t.from_viewer
            }
            None => from_viewer,
        };
        let by_time = match how {
            clip_screens::Match::Frame => None,
            clip_screens::Match::Time { start } => Some(start),
        };
        let tiles: Vec<Tile> = first
            .iter()
            .enumerate()
            .map(|(i, clip)| {
                let mut tile = Tile::new(i + 1, vec![clip.path.clone()]);
                tile.flags = self.tiles_flags.clone();
                tile.label = Some(clip_screens::plate_label(i, clip));
                tile.clip = Some(i);
                tile.sync.by_time = by_time.map(|_| clip.offset);
                tile
            })
            .collect();
        if self.verbose {
            println!(
                "blik: tiles open {} for {} files (best)",
                tiles.len(),
                tiles.len()
            );
        }
        self.mode = Mode::Viewer;
        self.crop = None;
        let mut t = Tiles::new(tiles, Layout::Best, from_viewer, &self.tiles_cfg);
        t.screens = Some(ClipScreens {
            picks: vec![None; screens.len()],
            left: vec![None; screens.len()],
            list: screens,
            at: 0,
            by_time,
            n: 0,
            last: None,
            tr: clip_transport::Transport::beginning(by_time),
            view: clip_view::ClipView::default(),
        });
        self.video_tiles = Some(t);
        // every tile from frame 0, then all play together (T-217)
        self.clip_op_start("show", Some(0), 0, true);
        self.clip_screen_announce();
        Ok(())
    }

    /// Screen `k` (0-based) of the open clip screens: the cores reused where the count allows, the
    /// extra ones closed or started, the focus on tile 1.
    pub(crate) fn clip_screen_show(&mut self, k: usize) -> Result<(), NoScreen> {
        let verbose = self.verbose;
        let flags = self.tiles_flags.clone();
        let Some(s) = self.video_tiles.as_mut().and_then(|t| t.screens.as_mut()) else {
            return Err(NoScreen::NoneOpen);
        };
        let Some(screen) = s.list.get(k).cloned() else {
            return Err(NoScreen::OutOfRange);
        };
        if k == s.at {
            return Ok(());
        }
        let old = s.at;
        let leave = self.clip_leave();
        let Some(s) = self.video_tiles.as_mut().and_then(|t| t.screens.as_mut()) else {
            return Err(NoScreen::NoneOpen);
        };
        if let Some(slot) = s.left.get_mut(old) {
            *slot = leave;
        }
        s.at = k;
        let back = s.left.get(k).copied().flatten();
        let by_time = s.by_time;
        s.tr.begin = by_time.filter(|_| back.is_none_or(|b| b.ended));
        s.tr.slow = false;
        s.tr.speed = back.map_or(1.0, |b| b.speed);
        s.tr.ab = back.map_or(clip_screens::AbLoop::Whole, |b| b.ab);
        let speed = format!("{:.6}", s.tr.speed);
        let Some(t) = self.video_tiles.as_mut() else {
            return Err(NoScreen::NoneOpen);
        };
        t.set_fill(false, verbose);
        // a view tile (added by a helper) is never reused: its place takes a new bare tile
        while let Some(i) = t.tiles.iter().position(|x| x.view.is_some()) {
            t.close(i, verbose);
        }
        while t.tiles.len() > screen.len() {
            let last = t.tiles.len() - 1;
            t.close(last, verbose);
        }
        let mut errors = Vec::new();
        for (i, clip) in screen.iter().enumerate() {
            let label = Some(clip_screens::plate_label(i, clip));
            let files = vec![clip.path.clone()];
            if let Some(tile) = t.tiles.get_mut(i) {
                tile.label = label;
                tile.clip = Some(i);
                tile.sync.by_time = by_time.map(|_| clip.offset);
                tile.files.clone_from(&files);
                tile.held = None;
                if let Some(v) = tile.video.as_mut() {
                    // the new file loads paused at the screen's speed; its old values stop counting,
                    // and its kept frames are the old file's (T-266)
                    tile.sync.loading(v.loads());
                    v.ring_clear();
                    v.set_soon("pause", "yes");
                    v.set_soon("speed", &speed);
                    if !v.load_list(&files) {
                        errors.push(format!("cannot open: {}", clip.path));
                    }
                }
            } else {
                let n = t.take_number();
                let mut tile = Tile::new(n, files);
                tile.flags = flags.clone();
                tile.label = label;
                tile.clip = Some(i);
                tile.sync.by_time = by_time.map(|_| clip.offset);
                t.tiles.push(tile);
            }
        }
        t.focus = 0;
        t.sound_for = None;
        t.info = None;
        // back where it was left, playing or paused as it was; one that had ended from its start (h128)
        let (want, resume) = match back {
            Some(b) if !b.ended => (b.frame, b.playing),
            Some(_) => (0, true),
            None => (0, true),
        };
        self.clip_op_start("show", Some(want), 0, resume);
        self.clip_screen_announce();
        if let Some(e) = errors.first() {
            self.alert(e.clone());
        }
        Ok(())
    }

    /// PageDown / PageUp over clip screens: the next / previous one; at either end the plate says so
    /// and nothing changes.
    fn clip_screen_step(&mut self, next: bool) {
        let Some((at, m)) = self
            .video_tiles
            .as_ref()
            .and_then(|t| t.screens.as_ref())
            .map(|s| (s.at, s.list.len()))
        else {
            return self.alert(NO_SCREENS);
        };
        let to = if next { at + 1 } else { at.wrapping_sub(1) };
        if to >= m {
            let end = if next { "last" } else { "first" };
            if self.verbose {
                println!("blik: clip screen {} of {m}: the {end} screen", at + 1);
            }
            self.status = Some(format!("screen {} of {m}: the {end} screen", at + 1));
            return;
        }
        // `to` is in range and screens are open: nothing to refuse
        let _ = self.clip_screen_show(to);
    }

    /// `y` / `=` on clip screens (T-219): the focused tile's clip preferred, or "no visible difference",
    /// for the screen shown, in place of that screen's earlier pick; the status plate, the verbose
    /// line, `--clip-picks FILE` and the socket's `blik-clip-pick` / `blik-clip-picks` carry it.
    fn clip_pick(&mut self, same: bool) {
        let (k, m, pick) = match self.clip_pick_make(same) {
            Ok(made) => made,
            Err(e) => return self.alert(e),
        };
        let (what, shown) = match &pick {
            clip_screens::Pick::Tile { tile, clip } => {
                (format!("tile {tile} {}", clip.label), clip.label.clone())
            }
            clip_screens::Pick::Same => ("same".to_string(), "same".to_string()),
        };
        if self.verbose {
            println!("blik: clip pick {}: {what}", k + 1);
        }
        self.status = Some(format!("screen {} of {m}, picked: {shown}", k + 1));
        if let Some((path, f)) = self.clip_picks_out.as_mut() {
            use std::io::Write;
            let line = clip_screens::pick_line(k + 1, &pick);
            if let Err(e) = writeln!(f, "{line}").and_then(|()| f.flush()) {
                let msg = format!("--clip-picks {}: {e}", path.display());
                eprintln!("blik: {msg}");
                self.alert(msg);
            }
        }
    }

    /// The pick itself, kept on the screens: (screen 0-based, screens, pick).
    fn clip_pick_make(&mut self, same: bool) -> Result<(usize, usize, clip_screens::Pick), String> {
        let t = self
            .video_tiles
            .as_mut()
            .ok_or_else(|| NO_SCREENS.to_string())?;
        let clip = t.tiles.get(t.focus).and_then(|x| x.clip);
        let s = t.screens.as_mut().ok_or_else(|| NO_SCREENS.to_string())?;
        let k = s.at;
        let pick = if same {
            clip_screens::Pick::Same
        } else {
            let c = clip
                .and_then(|i| s.list.get(k)?.get(i).cloned().map(|c| (i, c)))
                .ok_or_else(|| {
                    "clip pick: the focused tile is none of the screen's clips".to_string()
                })?;
            clip_screens::Pick::Tile {
                tile: c.0 + 1,
                clip: c.1,
            }
        };
        s.n += 1;
        if let Some(slot) = s.picks.get_mut(k) {
            *slot = Some((s.n, pick.clone()));
        }
        s.last = Some((s.n, k, pick.clone()));
        Ok((k, s.list.len(), pick))
    }

    /// `blik-clip-pick`: the newest pick; None before the first or without clip screens.
    #[cfg(feature = "ipc")]
    pub(crate) fn clip_pick_json(&self) -> Option<serde_json::Value> {
        let s = self.video_tiles.as_ref()?.screens.as_ref()?;
        let (n, k, pick) = s.last.as_ref()?;
        Some(pick_json(*n, *k, pick))
    }

    /// `blik-clip-picks`: each screen's last pick in screen order, null where none; None without screens.
    #[cfg(feature = "ipc")]
    pub(crate) fn clip_picks_json(&self) -> Option<serde_json::Value> {
        let s = self.video_tiles.as_ref()?.screens.as_ref()?;
        Some(serde_json::Value::Array(
            s.picks
                .iter()
                .enumerate()
                .map(|(k, p)| {
                    p.as_ref()
                        .map_or(serde_json::Value::Null, |(n, p)| pick_json(*n, k, p))
                })
                .collect(),
        ))
    }

    /// The screen shown, 1-based, for the socket's `blik-clip-screen` and the palette's state; None
    /// without clip screens. Not gated to `ipc` (T-383): the palette reads it in a `video` build
    /// without the socket too.
    pub(crate) fn clip_screen_number(&self) -> Option<usize> {
        let s = self.video_tiles.as_ref()?.screens.as_ref()?;
        Some(s.at + 1)
    }

    /// The verbose lines and the status plate of the screen shown.
    fn clip_screen_announce(&mut self) {
        let Some(t) = self.video_tiles.as_ref() else {
            return;
        };
        let Some(s) = t.screens.as_ref() else {
            return;
        };
        let (k, m) = (s.at + 1, s.list.len());
        if self.verbose {
            println!("blik: clip screen {k} of {m}: {} clips", t.tiles.len());
            for (i, tile) in t.tiles.iter().enumerate() {
                if let Some(l) = tile.label.as_ref() {
                    println!("blik: clip label {}: {l}", i + 1);
                }
            }
        }
        self.status = Some(format!(
            "screen {k} of {m}: PageDown / PageUp the next / previous screen, Tab the focus"
        ));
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

    /// Before the frame draws: start the cores, close the tiles whose core quit, set the sound, lay the
    /// tiles out and let each core draw into its texture at its tile's size.
    pub(crate) fn tiles_frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let verbose = self.verbose;
        let cfg = self.tiles_cfg;
        let mut errors: Vec<String> = Vec::new();
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        if t.quitting {
            return;
        }
        // the cores of new tiles (all at the first frame, one added by `blik-tile-open` in the next)
        if t.tiles.iter().any(|tile| tile.pending) {
            let Some(setup) = self.video_setup.as_ref() else {
                self.video_tiles = None;
                return self.alert(NEED_GLOW);
            };
            // a clip screen's speed (T-217): a core started for a screen plays at it
            let clip_speed = t.screens.as_ref().map(|s| format!("{:.6}", s.tr.speed));
            for (i, tile) in t.tiles.iter_mut().enumerate() {
                if !tile.pending {
                    continue;
                }
                tile.pending = false;
                // D-255: a helper's own log, else beside the window's
                let log = tile.flags.log_file.clone().or_else(|| {
                    self.mpv_cfg
                        .log_file
                        .as_deref()
                        .map(|p| video::tile_log(p, tile.n))
                });
                let role = video::Role::Tile;
                match video::Video::new(setup, ctx, &self.mpv_cfg, role, log.as_deref(), verbose) {
                    Ok(mut v) => {
                        tile.view_applied = None;
                        // a clip screen's core (T-217, D-296): loads paused for the transport's first
                        // barrier, holds its last frame, never skips a late one (`clip_framedrop`);
                        // one tone-map for every tile (D-292, as S29b measured it): the peak is the
                        // clip's tag, never measured per core from that core's own frames. The curve
                        // is the viewer's (D-384: hable, or the user's mpv.conf line), the same on
                        // every core
                        if tile.clip.is_some() {
                            v.set("pause", "yes");
                            v.set("keep-open", "yes");
                            // by time (T-530) a core that falls behind catches up, as mpv does alone
                            v.set(
                                "framedrop",
                                match tile.sync.by_time {
                                    Some(_) => "vo",
                                    None => cfg.clip_framedrop,
                                },
                            );
                            v.set("hdr-compute-peak", "no");
                            if let Some(sp) = clip_speed.as_deref() {
                                v.set("speed", sp);
                            }
                        } else {
                            // T-524 (D-435): a volume or a seek by key shows on the tile's strip; a clip
                            // screen has no strip and keeps mpv's bar
                            v.set("osd-bar", "no");
                        }
                        let mute =
                            cfg.sound == TileSound::Focused && tile.own_mute.set(i == t.focus);
                        // before the list: no tile plays a moment of sound it should not
                        v.set("mute", if mute { "yes" } else { "no" });
                        // before the list too: its first URL already carries its own header (D-232)
                        if let Err(e) = tile.flags.apply(&v) {
                            errors.push(e);
                        } else if let Some(first) = tile.files.first() {
                            if !v.load_list(&tile.files) {
                                errors.push(format!("cannot open: {first}"));
                            }
                        }
                        if verbose {
                            println!(
                                "blik: tile {} up, {} files, mute {}",
                                tile.n,
                                tile.files.len(),
                                if mute { "yes" } else { "no" }
                            );
                        }
                        tile.video = Some(v);
                    }
                    Err(e) => errors.push(e),
                }
            }
            t.sound_for = t.focused().map(|f| f.n);
        }
        // a core that quit by itself, would not start, or a tile blik closes (`quit`, its helper gone)
        while let Some(i) = t.tiles.iter().position(Tile::ended) {
            t.close(i, verbose);
        }
        if t.tiles.is_empty() && !t.had_tiles {
            // T-251: started by a helper that ended before its tile came: nothing will come
            if t.starter.as_mut().is_some_and(|s| s.gone(ctx)) {
                if verbose {
                    println!("blik: tiles window: its helper ended before a tile came, quitting");
                }
                return self.tiles_after_close(ctx);
            }
            // started with none (`--tiles --input-ipc-server`): waits for its first like mpv's --idle
            return;
        }
        if t.tiles.is_empty() {
            // none left (closed, or no core would start): the last close's rule, the reason shown
            if let Some(e) = errors.first() {
                eprintln!("blik: {e}");
                self.alert(e.clone());
            }
            return self.tiles_after_close(ctx);
        }
        // the view tiles (T-208): which one has the keyboard, its video's sound, its video's frame
        let window_focused = ctx.input(|i| i.focused);
        let focus = t.focus;
        for (i, tile) in t.tiles.iter_mut().enumerate() {
            if let Some(v) = tile.view.as_mut() {
                v.tile_focused = window_focused && i == focus;
                if cfg.sound == TileSound::Focused {
                    v.tile_mute(i != focus);
                }
                // T-486: the ask before its video loads (its `frame_ui` runs later), as the
                // window's own frame takes it, so the load's count is the ask's
                v.note_ask();
                v.video_frame(ctx, frame);
                // its video's first frame, for its `shown` line to the tile's helper
                v.note_shown_video();
            }
        }
        // the sound follows the focus (`tile_sound = "focused"`); "all" leaves each tile's own mute.
        // The focused tile's own mute (m, a script's button) is followed while it has the sound and
        // given back when the focus returns to it (T-223, D-269)
        let focus_n = t.focused().map(|f| f.n);
        if cfg.sound == TileSound::Focused && t.sound_for == focus_n {
            if let Some(tile) = t.tiles.get_mut(focus) {
                let heard = tile.video.as_ref().and_then(video::Video::muted);
                tile.own_mute.follow(heard);
            }
        }
        if cfg.sound == TileSound::Focused && t.sound_for != focus_n {
            for (i, tile) in t.tiles.iter_mut().enumerate() {
                if let Some(v) = tile.video.as_ref() {
                    let mute = tile.own_mute.set(i == focus);
                    v.set_soon("mute", if mute { "yes" } else { "no" });
                }
            }
            if verbose {
                if let Some(n) = focus_n {
                    println!("blik: tile {n} sound");
                }
            }
            t.sound_for = focus_n;
        }
        // the layout: each video at its own shape (16:9 until mpv reports it)
        let area = t.area.unwrap_or_else(|| ctx.content_rect());
        let aspects: Vec<f32> = t
            .tiles
            .iter()
            .map(|tile| {
                tile.video
                    .as_ref()
                    .and_then(video::Video::aspect)
                    .unwrap_or(UNKNOWN_ASPECT)
            })
            .collect();
        let panes = match t.share {
            Some(i) => collage::big_share(to_pane(area), &aspects, collage::BIG_SHARES[i], GAP),
            None => {
                let room = t.room.unwrap_or(area);
                collage::layout_chosen_in(t.layout, to_pane(room), to_pane(area), &aspects, GAP)
            }
        };
        let ppp = ctx.pixels_per_point();
        for (tile, p) in t.tiles.iter_mut().zip(&panes) {
            tile.rect = snap_px(to_rect(*p), ppp);
        }
        if verbose {
            let n = t.focused().map_or(0, |f| f.n);
            let line = format!(
                "blik: tiles {} {} focus {n}{}: {}",
                t.tiles.len(),
                t.layout_label(),
                if t.filled { " filled" } else { "" },
                // the drawn rects (snapped edges), not the layout's panes rounded field by field, which
                // could end a pixel short of the tile (T-370's bar checks read the bottom row)
                t.tiles
                    .iter()
                    .map(|tile| {
                        let r = tile.rect;
                        format!(
                            "{},{},{},{}",
                            r.min.x.round(),
                            r.min.y.round(),
                            r.width().round(),
                            r.height().round()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            if line != t.printed {
                println!("{line}");
                t.printed = line;
            }
        }
        // each core draws into its own texture at the size it shows (the others keep playing while one
        // fills the window)
        let (focus, filled) = (t.focus, t.filled);
        for (i, tile) in t.tiles.iter_mut().enumerate() {
            let r = if filled && i == focus {
                snap_px(area, ppp)
            } else {
                tile.rect
            };
            let size = (
                (r.width() * ppp).round() as i32,
                (r.height() * ppp).round() as i32,
            );
            // A plain tile makes its texture once mpv reports its video's shape (T-221): until then its
            // cell is the 16:9 guess, and a frame drawn at a guessed size would be drawn twice. The
            // shape comes only after mpv's first frame is taken, so a frame
            // libmpv has waiting before it is taken undrawn (`take_hidden_frame`): waiting for the
            // shape first cost 200 ms a start (journal 0316). The cell stays black until the
            // texture; the aspect's property event wakes the window. A core with no video reports
            // no shape and has nothing to draw.
            if let Some(v) = tile.video.as_mut() {
                if v.aspect().is_some() {
                    tile.tex = Some(v.frame(frame, size));
                    if !tile.drawn_said && v.video_drawn() {
                        tile.drawn_said = true;
                        if verbose {
                            println!("blik: tile {} first video frame", tile.n);
                        }
                    }
                } else {
                    v.take_hidden_frame();
                }
            }
        }
        if let Some(e) = errors.first() {
            eprintln!("blik: {e}");
            self.alert(e.clone());
        }
        if let Some(t) = self.video_tiles.as_mut() {
            t.clip_view_frame(ctx, verbose);
        }
        self.clip_transport_frame(ctx);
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
                "{}: the tiles are off (shift+w opens them)",
                cmd.name()
            ));
        };
        let len = t.tiles.len();
        if len == 0 {
            return;
        }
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
                let panes: Vec<Pane> = t.tiles.iter().map(|tile| to_pane(tile.rect)).collect();
                if let Some(j) = collage::neighbour(&panes, t.focus, dir) {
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
                let panes: Vec<Pane> = t.tiles.iter().map(|tile| to_pane(tile.rect)).collect();
                if let Some(j) = collage::neighbour(&panes, t.focus, dir) {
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
                        "tiles: the big tile {:.0} % of the width",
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
            Command::TilesReorder => {
                let on = t.reorder_toggle(verbose);
                self.status = Some(if on {
                    "reorder: click the tiles in their new order; right click undoes, Esc cancels"
                        .to_string()
                } else {
                    "reorder: off, the order unchanged".to_string()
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
        if t.filled && t.focus != before && before < t.tiles.len() {
            let now = t.focus;
            t.hold(before);
            t.release(now);
        }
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
        let key = self
            .tile_key_text
            .get(Command::TilesCloseAll.name())
            .cloned()
            .unwrap_or_default();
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
    /// open counts as one). A hide is a scheduled repaint, never a frame loop.
    pub(crate) fn tiles_bar_shows(&mut self, ctx: &egui::Context, strip: egui::Rect) -> bool {
        let Some(hide) = self.tiles_cfg.bar_hides else {
            return true;
        };
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return false;
        };
        let now = std::time::Instant::now();
        // T-471 (D-398): a tile's row showing (the pointer working a tile) holds it too: its hide
        // reshapes the tiles, and a row button aimed at moved from under the press
        let held = ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| strip.contains(p))
            || t.more.is_some_and(|m| m.at == more::MoreAt::Bar)
            || t.close_all_asked
            || t.row_prev.is_some();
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
        self.status = Some("reorder: cancelled, the order unchanged".to_string());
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

    /// The tiles on screen: each core's texture in its cell (or the focused one over the whole area),
    /// the focus outline; a click focuses a tile, a double click fills the window with it and back,
    /// and the pointer goes to the tile under it (the wheel, a view tile's controls). `room` is what the
    /// bar leaves while it shows, `rect` what the tiles have now.
    pub(crate) fn tiles_content(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: egui::Rect,
        room: egui::Rect,
        resp: &egui::Response,
    ) {
        // T-388 (D-375): a press off the close-all button keeps the tiles the question asked about
        let pressed_at = ctx.input(|i| {
            i.pointer
                .any_pressed()
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        if let (Some(p), Some(t)) = (pressed_at, self.video_tiles.as_ref()) {
            if t.close_all_asked && !t.close_all_ok.iter().any(|r| r.contains(p)) {
                self.tiles_close_all_keep();
            }
        }
        let accent = color(self.palette.accent);
        let plate_fill = color(self.palette.panel_background);
        let verbose = self.verbose;
        let info = if self.show_info {
            self.tile_info_lines()
        } else {
            None
        };
        let by_pointer = self.tiles_cfg.pointer_focus;
        let profile = self.keymap.profile();
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        let rect = snap_px(tiles_area(rect), ctx.pixels_per_point());
        t.area = Some(rect);
        t.room = Some(snap_px(tiles_area(room), ctx.pixels_per_point()));
        // a bare tile's core asking for fullscreen (mpv's f, T-341, D-334): the tiles window toggles,
        // the core is told it is windowed, so uosc's `progress=windowed` bar stays (a view tile does
        // the same in its own frame)
        let mut toggle_window = false;
        for tile in t.tiles.iter_mut() {
            let Some(v) = tile.video.as_ref() else {
                continue;
            };
            let heard = v.fullscreen();
            if heard != tile.fs_heard {
                let act = tiles::core_fullscreen(tile.fs_heard, heard);
                tile.fs_heard = heard;
                if act.tell_windowed {
                    v.set_soon("fullscreen", "no");
                }
                if act.toggle_window {
                    toggle_window = true;
                    if verbose {
                        println!(
                            "blik: tile {} asked for fullscreen: the window toggles",
                            tile.n
                        );
                    }
                }
            }
        }
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
        // libmpv draws the framebuffer top row first and letterboxes inside it
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        // a clip screen being shown: its tiles stay black (their plates drawn) until every tile has
        // drawn the screen's frame (h129 2c)
        let hold = t.screens.as_ref().is_some_and(|s| s.tr.showing());
        for i in 0..t.tiles.len() {
            if hold && t.tiles[i].clip.is_some() {
                continue;
            }
            let src = t.clip_flash_source(i);
            if let (Some(r), Some(id)) = (t.shown(i, rect), t.tiles[src].tex) {
                painter.image(id, r, uv, egui::Color32::WHITE);
            }
        }
        // the view tiles (T-208, D-260): each a whole blik view drawn in its cell (or over the whole
        // area when it fills the window), clipped to it, its egui ids its own. In the reorder mode no
        // view sees the pointer (T-384): its video passed every click to its mpv, and mpv 0.42's right
        // click opened its context menu over the tile; the pointer is back for the reorder's own sense
        let hidden = t.reorder.is_some().then(|| hide_pointer(ctx));
        // a press or the wheel on the row, its more list or the bar's is theirs, never a view's (T-390)
        let over: Vec<egui::Rect> = t
            .row_prev
            .into_iter()
            .chain(t.more.and_then(|m| m.rect))
            .chain(t.bar_rect)
            .collect();
        let kept = (hidden.is_none() && !over.is_empty()).then(|| take_presses_in(ctx, &over));
        let sound_all = self.tiles_cfg.sound == TileSound::All;
        let mut view_click = None;
        for i in 0..t.tiles.len() {
            let Some(r) = t.shown(i, rect) else {
                continue;
            };
            let n = t.tiles[i].n;
            let has_sound = t.focus == i;
            if let Some(v) = t.tiles[i].view.as_mut() {
                v.vid_strip.sound = Some(buttons::sound_click(sound_all, has_sound));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(r)
                        .id_salt(("blik-view-tile", n)),
                );
                child.set_clip_rect(r);
                v.frame_ui(&mut child, None);
                if std::mem::take(&mut v.vid_strip.sound_clicked) {
                    view_click = Some((i, buttons::TileButton::Sound));
                }
            }
        }
        if let Some(h) = hidden {
            show_pointer(ctx, h);
        }
        if let Some(events) = kept {
            ctx.input_mut(|i| i.events.extend(events));
        }
        // T-365: in the reorder mode one sense over the whole area, made after the view tiles: egui
        // gives a click to the last widget made under the pointer, so `resp` (made before them) never
        // saw a click on a view tile, the kind the controller starts for every list
        let reorder_id = egui::Id::unique("blik-tiles-reorder");
        let reorder_resp = t
            .reorder
            .is_some()
            .then(|| ui.interact(rect, reorder_id, egui::Sense::click_and_drag()));
        // clip screens (T-216): each tile's label on an opaque plate at its top left, the reference's
        // prefixed REF; drawn over the video, under the focus outline
        for i in 0..t.tiles.len() {
            let src = t.clip_flash_source(i);
            let (Some(r), Some(label)) = (t.shown(i, rect), t.tiles[src].label.as_ref()) else {
                continue;
            };
            let galley = painter.layout_no_wrap(
                label.clone(),
                crate::style::prop(crate::style::BODY),
                crate::style::TILE_INK,
            );
            let plate = egui::Rect::from_min_size(
                r.min + egui::vec2(PLATE_INSET, PLATE_INSET),
                galley.size() + 2.0 * PLATE_PAD,
            )
            .intersect(r);
            painter.rect_filled(plate, 3.0, plate_fill);
            painter.with_clip_rect(plate).galley(
                plate.min + PLATE_PAD,
                galley,
                crate::style::TILE_INK,
            );
        }
        // T-344 (D-336): a key or the pointer this frame keeps the outline; it hides after its seconds.
        // T-448: a motion that moved no pixel is no pointer at work
        let active = ctx.input(|i| input_active(&i.events, t.last_pointer, i.pixels_per_point));
        // T-364 (DESIGN 40.2): the pointer over the bar holds the outline, so grow / shrink show which
        let over_bar = t
            .bar_rect
            .zip(ctx.input(|i| i.pointer.hover_pos()))
            .is_some_and(|(b, p)| b.contains(p));
        let (outline, changed, wait) =
            t.outline
                .update(std::time::Instant::now(), t.focus, active || over_bar);
        if changed && verbose {
            println!(
                "blik: tile outline {}",
                if outline { "shown" } else { "hidden" }
            );
        }
        if let Some(wait) = wait {
            ctx.request_repaint_after(wait);
        }
        if outline && !t.filled && t.tiles.len() > 1 {
            if let Some(f) = t.focused() {
                painter.rect_stroke(
                    f.rect,
                    0.0,
                    egui::Stroke::new(OUTLINE, accent),
                    egui::StrokeKind::Outside,
                );
            }
        }
        // T-365 (D-359): the reorder mode dims every tile and shows its place large in its middle,
        // a picked tile its new place in the accent colour
        if let Some(picks) = t.reorder.as_ref() {
            for i in 0..t.tiles.len() {
                let Some(r) = t.shown(i, rect) else {
                    continue;
                };
                painter.rect_filled(r, 0.0, crate::style::REORDER_DIM);
                let (text, ink) = match picks.iter().position(|&p| p == i) {
                    Some(k) => ((k + 1).to_string(), accent),
                    None => ((i + 1).to_string(), crate::style::TILE_INK),
                };
                painter.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional((r.height() / 3.0).max(crate::style::BODY)),
                    ink,
                );
            }
        }
        // `i` (T-231, D-278): blik's panel in the focused tile's cell, as on a single video
        if let (Some(lines), Some(r)) = (info.as_ref(), t.shown(t.focus, rect)) {
            let panel = crate::info_panel::Panel::of(lines, None, false);
            crate::info_panel::draw(&painter.with_clip_rect(r), r, &panel, &self.palette);
        }
        let starting = t.tiles.iter().any(|tile| tile.pending);
        let waiting = if starting {
            Some("starting the tiles")
        } else if t.tiles.is_empty() {
            Some("no tiles yet: blik --tile-into=THIS_SOCKET adds one")
        } else {
            None
        };
        if let Some(text) = waiting {
            crate::style::plated(
                &painter,
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                crate::style::prop(crate::style::LARGE),
                accent,
                &self.palette,
            );
        }
        // a starting tile draws in the next frame; a window waiting for its first tile sleeps (the
        // socket's line wakes it)
        if starting {
            ctx.request_repaint();
        }
        // T-366 (D-360): the hovered tile's button row, top-right inside it; its clicks reach no mpv.
        // A tile whose more list is open keeps its row, wherever the pointer is (T-390)
        let hover_now = ctx.input(|i| i.pointer.hover_pos());
        let listed = t.more.and_then(|m| match m.at {
            more::MoreAt::Tile(n) => t.tiles.iter().position(|x| x.n == n),
            more::MoreAt::Bar => None,
        });
        if t.more
            .is_some_and(|m| matches!(m.at, more::MoreAt::Tile(_)))
            && listed.is_none()
        {
            t.more = None;
        }
        let row_for = match listed {
            Some(i) => t.shown(i, rect).map(|r| (i, r, std::time::Instant::now())),
            // T-447 (D-397): a row and its strip under a resting pointer stay
            None => t.hover_moved.and_then(|(i, at)| {
                let r = t.shown(i, rect)?;
                let p = hover_now.filter(|p| r.contains(*p))?;
                let held_on = [t.row_prev, t.line_prev, t.column_prev];
                Some((i, r, row_since(at, p, held_on, std::time::Instant::now())))
            }),
        };
        // T-481 (D-404): rings past their wait end in "no answer", plates past their time go
        self.tick_answers(ctx);
        let (row_rect, row_click) = match row_for {
            Some((i, r, at)) => {
                let (rr, click) = self.tile_row(ui, ctx, i, r, at);
                (rr, click.map(|b| (i, b)))
            }
            None => (None, None),
        };
        // T-369 (D-394), T-479 (D-403): blik's strip along the hovered tile's bottom, with its row
        // T-524: a key's strip on the focused tile, wherever the pointer is
        let woken = self.video_tiles.as_mut().and_then(|t| t.woken(rect));
        let strip = row_for.or(woken).and_then(|x| {
            let s = self.tile_strip(ui, ctx, x, timeline::Which::Pointed)?;
            Some((x.0, s))
        });
        let other = woken.filter(|w| row_for.is_some_and(|x| x.0 != w.0));
        let drew = other.and_then(|x| self.tile_strip(ui, ctx, x, timeline::Which::Woken));
        if let (None, true, Some(t)) = (drew, verbose, self.video_tiles.as_mut()) {
            t.said[timeline::Which::Woken as usize].say(None, None);
        }
        // a view tile's picture or video drew its own strip (T-483, T-495): the row stays with it, its
        // presses are its
        let of_view = row_for.and_then(|(i, _, _)| {
            let v = self.video_tiles.as_ref()?.tiles.get(i)?.view.as_ref()?;
            Some((v.pic_strip.rect.or(v.vid_strip.rect), v.vid_strip.column))
        });
        let (view_line, view_column) = of_view.unwrap_or_default();
        let line_rect = strip.as_ref().map(|(_, s)| s.rect).or(view_line);
        let column_rect = strip.as_ref().and_then(|(_, s)| s.column).or(view_column);
        let strip_click = strip.and_then(|(i, s)| s.click.map(|b| (i, b)));
        if let Some((i, b)) = row_click.or(strip_click).or(view_click) {
            self.tile_button(i, b, ctx);
            return;
        }
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        // T-471: the row as the frame before drew it, the one egui hit-tests this frame's presses on
        let row_last = t.row_prev;
        let row_n = row_for.and_then(|(i, _, _)| t.tiles.get(i)).map(|x| x.n);
        t.row_prev = row_rect;
        t.line_prev = line_rect;
        t.column_prev = column_rect;
        if row_rect.is_none()
            && t.more
                .is_some_and(|m| matches!(m.at, more::MoreAt::Tile(_)))
        {
            t.more = None;
        }
        if row_rect.is_none() && t.row_logged.take().is_some() && verbose {
            println!("blik: tile buttons hidden");
        }
        if line_rect.is_none() {
            t.slider_for = None;
            if verbose {
                t.said[timeline::Which::Pointed as usize].say(None, None);
            }
        }
        // T-365: in the reorder mode a click picks, a right click undoes; nothing reaches a tile's mpv
        let reordering = t.reorder.is_some();
        if reordering {
            let resp = reorder_resp.as_ref().unwrap_or(resp);
            let mut applied = false;
            if resp.clicked() {
                if let Some(i) = resp.interact_pointer_pos().and_then(|p| t.hit(p, rect)) {
                    applied = t.reorder_pick(i, verbose);
                }
            } else if resp.secondary_clicked() {
                // T-384: the undo said on the plate, a number dimmed alone went unseen (H-168)
                self.status = Some(match t.reorder_undo(verbose) {
                    Some(place) => format!("reorder: place {place} taken back"),
                    None => "reorder: nothing to take back; Esc cancels".to_string(),
                });
            }
            if applied {
                self.status = Some("reorder: the new order applied".to_string());
            }
            ctx.request_repaint();
            if toggle_window {
                self.execute(Command::ToggleFullscreen, ctx);
            }
            return;
        }
        // a click focuses, a double click fills (egui reports both on the release)
        if resp.clicked() || resp.double_clicked() {
            if let Some(i) = resp.interact_pointer_pos().and_then(|p| t.hit(p, rect)) {
                if i != t.focus && verbose {
                    println!("blik: tile focus {}", t.tiles[i].n);
                }
                t.focus = i;
                if resp.double_clicked() && t.tiles.len() > 1 {
                    let on = !t.filled;
                    t.set_fill(on, verbose);
                }
            }
        }
        let ppp = ctx.pixels_per_point();
        let events = ctx.input(|i| i.events.clone());
        let hover = ctx.input(|i| i.pointer.hover_pos());
        // the row's presses, its list's, the bar's list's and the bar's over the tiles (T-391) are
        // theirs, never a tile's mpv (T-390)
        let list = t.more.and_then(|m| m.rect);
        let bar = t.bar_rect;
        let blocked = |p: egui::Pos2| {
            row_rect.is_some_and(|r| r.contains(p))
                || line_rect.is_some_and(|r| r.contains(p))
                || column_rect.is_some_and(|r| r.contains(p))
                || list.is_some_and(|r| r.contains(p))
                || bar.is_some_and(|r| r.contains(p))
        };
        let press_rects = PressRects {
            row: row_n.zip(row_rect),
            row_last,
            line: line_rect,
            column: column_rect,
            list,
            bar,
        };
        for e in events {
            // T-471: every press and release says what it landed on (a frame whose row click fired
            // returned above: its button's line says it)
            if let (
                true,
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                },
            ) = (verbose, &e)
            {
                let under = t.hit(*pos, rect).and_then(|i| t.tiles.get(i)).map(|x| x.n);
                let moved = t
                    .hover_moved
                    .and_then(|(i, at)| Some((t.tiles.get(i)?.n, at.elapsed().as_millis())));
                println!(
                    "blik: tiles {} {} at {:.0},{:.0}: {}",
                    if *pressed { "press" } else { "release" },
                    video::button_name(*button),
                    pos.x,
                    pos.y,
                    press_target(*pos, press_rects, under, moved)
                );
            }
            if t.clip_pointer(&e, rect, hover, verbose) {
                continue;
            }
            match e {
                egui::Event::PointerGone => {
                    t.last_pointer = None;
                    // out of the window: no tile has the pointer (T-343), a held button's tile too
                    for tile in &t.tiles {
                        if let Some(v) = tile.video.as_ref() {
                            v.mouse_leave();
                        }
                    }
                }
                egui::Event::PointerMoved(p) => {
                    // T-366: the row shows for 2 s after a move over a tile; T-447 (D-397): a
                    // move under WAKE_MOVE from the last one that counted is a resting hand's
                    if let Some(i) = t.hit(p, rect) {
                        if row_wakes(t.hover_moved.map(|(k, _)| k), t.woke_at, i, p) {
                            t.hover_moved = Some((i, std::time::Instant::now()));
                            t.woke_at = Some(p);
                        }
                    }
                    // T-271 (D-313): the pointer moving into a tile focuses it
                    let held = t.pressed.is_some() || ctx.input(|i| i.pointer.any_down());
                    let moved = t.last_pointer.is_some_and(|q| q != p);
                    t.last_pointer = Some(p);
                    let under = t.hit(p, rect);
                    if let Some(i) = pointer_focus(by_pointer, t.focus, under, held, moved) {
                        t.focus = i;
                        if verbose {
                            println!("blik: tile focus {} (pointer)", t.tiles[i].n);
                        }
                        ctx.request_repaint();
                    }
                    let to = t.pressed.or_else(|| t.hit(p, rect));
                    // the tiles the pointer is not over hear that it left (T-343): uosc's bars hide
                    // there; a drag keeps its tile (the press's) until the release
                    for (k, tile) in t.tiles.iter().enumerate() {
                        if Some(k) != to {
                            if let Some(v) = tile.video.as_ref() {
                                v.mouse_leave();
                            }
                        }
                    }
                    if let Some(i) = to {
                        if let (Some(r), Some(v)) = (t.shown(i, rect), t.tiles[i].video.as_ref()) {
                            v.mouse_move(
                                ((p.x - r.min.x) * ppp).round() as i32,
                                ((p.y - r.min.y) * ppp).round() as i32,
                            );
                        }
                    }
                }
                // T-366: a press or release on the tile's button row is the row's, never the mpv's
                egui::Event::PointerButton { pos, .. } if blocked(pos) => {}
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => {
                    // a press on a view tile focuses it: its own widgets take the click (T-208)
                    if pressed {
                        if let Some(i) = t.hit(pos, rect) {
                            if t.tiles[i].view.is_some() && i != t.focus {
                                t.focus = i;
                                if verbose {
                                    println!("blik: tile focus {}", t.tiles[i].n);
                                }
                            }
                        }
                    }
                    // a release goes to the tile the press went to, so no button stays down in mpv
                    let to = if pressed { t.hit(pos, rect) } else { t.pressed };
                    t.pressed = if pressed { to } else { None };
                    if let Some(i) = to {
                        if let (Some(r), Some(v)) = (t.shown(i, rect), t.tiles[i].video.as_ref()) {
                            v.mouse_move(
                                ((pos.x - r.min.x) * ppp).round() as i32,
                                ((pos.y - r.min.y) * ppp).round() as i32,
                            );
                            // `--keys=mpv`: the right click is blik's pause (D-337)
                            if blik_core::input::video_click_pauses(
                                profile,
                                crate::mouse_button(button),
                            ) {
                                if pressed {
                                    v.cycle_pause();
                                }
                            } else {
                                v.button(video::button_name(button), pressed);
                            }
                        }
                    }
                }
                egui::Event::MouseWheel { delta, .. }
                    if delta.y != 0.0 && !hover.is_some_and(blocked) =>
                {
                    let over = ctx.pointer_hover_pos().and_then(|p| t.hit(p, rect));
                    if let Some(v) = over.and_then(|i| t.tiles[i].video.as_ref()) {
                        v.key(if delta.y > 0.0 {
                            "WHEEL_UP"
                        } else {
                            "WHEEL_DOWN"
                        });
                        ctx.request_repaint();
                    }
                }
                _ => {}
            }
        }
        if toggle_window {
            self.execute(Command::ToggleFullscreen, ctx);
        }
    }
}

/// A tile's own socket (T-169, D-227): what blik answers for one tile.
#[cfg(feature = "ipc")]
mod socket {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use blik_core::ipc::{self as proto, IpcCommand, LoadMode, Prop, SetProp, TileFlags};
    use eframe::egui;
    use serde_json::{json, Value};

    use super::{edl_ok, OwnFlags, Tile, NO_TILES};
    use crate::ipc::{IpcState, Server, Target};
    use crate::{video, App};

    /// A playlist line for a tile: a URL as it is, a path relative to the list's folder (mpv's rule).
    fn entry(line: &str, base: Option<&Path>) -> String {
        if blik_core::source::is_url(line) || Path::new(line).is_absolute() {
            return line.to_string();
        }
        base.map_or_else(
            || line.to_string(),
            |b| b.join(line).to_string_lossy().into_owned(),
        )
    }

    /// A blik property write as mpv's name and string value (a tile's binding, T-169).
    fn mpv_set(set: &SetProp) -> (&'static str, String) {
        match set {
            SetProp::PlaylistPos(i) => ("playlist-pos", i.to_string()),
            SetProp::Pause(p) => ("pause", if *p { "yes" } else { "no" }.to_string()),
            SetProp::ImageDisplayDuration(None) => ("image-display-duration", "inf".to_string()),
            SetProp::ImageDisplayDuration(Some(s)) => ("image-display-duration", s.to_string()),
            SetProp::ForceMediaTitle(t) => ("force-media-title", t.clone()),
            SetProp::LoopFile(hold) => ("loop-file", if *hold { "inf" } else { "no" }.to_string()),
            // blik's own (tile_run sets it), never a core's
            SetProp::TilesLayout(name) => ("blik-tiles-layout", name.clone()),
            SetProp::ClipScreen(k) => ("blik-clip-screen", k.to_string()),
            SetProp::TilesOrder(paths) => ("blik-tiles-order", paths.join(",")),
            // a bare tile's line goes to its core whole (`video_ipc`); this is the same value
            SetProp::HttpHeaderFields(fields) => (
                "http-header-fields",
                fields
                    .0
                    .iter()
                    .map(|(name, value)| format!("{name}: {value}"))
                    .collect::<Vec<_>>()
                    .join(","),
            ),
        }
    }

    fn code(r: i32) -> Result<Value, String> {
        if r < 0 {
            Err(video::error_text(r))
        } else {
            Ok(Value::Null)
        }
    }

    impl App {
        fn tile_mut(&mut self, n: usize) -> Option<&mut Tile> {
            self.video_tiles
                .as_mut()?
                .tiles
                .iter_mut()
                .find(|x| x.n == n)
        }

        pub(crate) fn tile_ipc(&self, n: usize) -> Option<&IpcState> {
            let t = self.video_tiles.as_ref()?;
            t.tiles.iter().find(|x| x.n == n)?.ipc.as_ref()
        }

        pub(crate) fn tile_ipc_mut(&mut self, n: usize) -> Option<&mut IpcState> {
            self.tile_mut(n)?.ipc.as_mut()
        }

        /// The tiles whose own socket answers now: its core is up and it is not closing.
        pub(crate) fn tiles_sockets_up(&self) -> Vec<usize> {
            self.video_tiles.as_ref().map_or_else(Vec::new, |t| {
                t.tiles
                    .iter()
                    .filter(|x| x.ipc.is_some() && x.video.is_some() && !x.closing)
                    .map(|x| x.n)
                    .collect()
            })
        }

        /// `blik-tile-open SOCK FILE...` on the window's socket: a new tile (its core starts in the next
        /// frame, its socket's lines wait until then); the reply's data is its number. `owner` is the
        /// client that asked (a `--tile-into` helper), told when the tile closes.
        pub(crate) fn tiles_add(
            &mut self,
            socket: &str,
            flags: TileFlags,
            files: Vec<String>,
            owner: Option<u64>,
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            // the tile's own header fields, never the window's (D-232: the controller revokes a
            // credential at its player's end); its socket's URLs carry the same
            let view_wanted = flags.view;
            let own = OwnFlags {
                headers: Arc::from(flags.headers),
                duration: flags.duration,
                log_file: flags.log_file.map(std::path::PathBuf::from),
            };
            let verbose = self.verbose;
            let Some(t) = self.video_tiles.as_ref() else {
                return Err(NO_TILES.to_string());
            };
            if t.quitting {
                return Err("blik-tile-open: the window is closing".to_string());
            }
            blik_core::tiles::room(t.tiles.len())?;
            // T-417 (D-393): the tile past the open files limit took the whole window down
            if let Some((in_use, limit)) = crate::open_files() {
                blik_core::tiles::files_room(in_use, limit)?;
            }
            let n = t.next_n;
            let total = files.len();
            let files: Vec<String> = files.into_iter().filter(|f| edl_ok(f)).collect();
            if files.len() < total {
                return Err(format!(
                    "blik-tile-open: {} EDL file(s) refused",
                    total - files.len()
                ));
            }
            let ipc = if socket.is_empty() {
                None
            } else {
                let path = PathBuf::from(socket);
                let listener = crate::ipc::bind(&path)
                    .map_err(|e| e.replacen("--input-ipc-server", "blik-tile-open", 1))?;
                let wake = ctx.clone();
                let server = Server::start(listener, path, move || wake.request_repaint());
                Some(IpcState::new(server, Arc::clone(&own.headers)))
            };
            // a view tile (T-208, D-260): a whole blik view, its socket the view's own
            let (ipc, view) = if view_wanted {
                (None, Some(Box::new(self.new_view(n, &files, ipc, &own))))
            } else {
                (ipc, None)
            };
            let Some(t) = self.video_tiles.as_mut() else {
                return Err(NO_TILES.to_string());
            };
            t.next_n += 1;
            t.had_tiles = true;
            if verbose {
                let sock = if socket.is_empty() {
                    String::new()
                } else {
                    format!(", socket {socket}")
                };
                println!(
                    "blik: tile {n} added, {} files{sock}, {} header field(s), duration {}{}",
                    files.len(),
                    own.headers.len(),
                    match own.duration {
                        Some(Some(s)) => format!("{s} s"),
                        Some(None) => "inf".to_string(),
                        None => "mpv's".to_string(),
                    },
                    if view.is_some() { ", view" } else { "" }
                );
            }
            let mut tile = Tile::new(n, files);
            if view.is_some() {
                // a view draws itself from the next frame; it has no core of its own to start
                tile.pending = false;
            }
            tile.view = view;
            tile.ipc = ipc;
            tile.owner = owner;
            tile.opened_ms = Some(crate::unix_ms_now());
            tile.flags = own;
            t.tiles.push(tile);
            ctx.request_repaint();
            Ok(json!(n))
        }

        /// A view tile's blik view (T-208, D-260): the window's config, keys and OpenGL, its own list,
        /// socket, header fields, duration and log; no tree, no recent folders, no session.
        fn new_view(
            &self,
            n: usize,
            files: &[String],
            ipc: Option<IpcState>,
            own: &OwnFlags,
        ) -> App {
            let (seed, cfg) = self
                .view_seed
                .as_ref()
                .expect("App::new keeps the view seed in every video build");
            let sources: Vec<blik_core::Source> = files
                .iter()
                .map(|f| blik_core::Source::from_arg(f, &own.headers))
                .collect();
            let cur_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
            let mut view = App::build(
                seed.clone(),
                crate::Host::Tile(n),
                blik_core::Playlist::new(sources, 0),
                (**cfg).clone(),
                cur_dir,
                self.verbose,
                false,
                std::time::Instant::now(),
            );
            view.session_resume = false;
            view.tree.open = false;
            view.mpv_cfg = video::MpvConfig {
                // D-255: a helper's own log, else beside the window's
                log_file: own.log_file.clone().or_else(|| {
                    self.mpv_cfg
                        .log_file
                        .as_deref()
                        .map(|p| video::tile_log(p, n))
                }),
                ..self.mpv_cfg.clone()
            };
            // D-244: a controller drives it, so the last video holds its last frame
            view.controlled = ipc.is_some();
            if let Some(d) = own.duration {
                view.set_display_duration(d);
            }
            view.ipc = ipc;
            if self.verbose {
                println!("blik: tile {n} view up, {} files", files.len());
            }
            view
        }

        /// The view tiles' sockets (T-208): each view answers its own, as a blik window does.
        pub(crate) fn tiles_views_logic(&mut self, ctx: &egui::Context) {
            let Some(t) = self.video_tiles.as_mut() else {
                return;
            };
            // T-402: a view's socket may grey the window's tile buttons too, so it knows their IDs
            let outer: Vec<String> = self
                .ctl_buttons
                .iter()
                .filter(|b| !b.bar())
                .map(|b| b.id.clone())
                .collect();
            for tile in &mut t.tiles {
                if let Some(v) = tile.view.as_mut() {
                    v.ctl_outer.clone_from(&outer);
                    v.ipc_logic(ctx);
                }
            }
        }

        /// The window socket's client `client` went: the tiles it asked for close (T-169).
        pub(crate) fn tiles_owner_gone(&mut self, client: u64) {
            let verbose = self.verbose;
            let Some(t) = self.video_tiles.as_mut() else {
                return;
            };
            for tile in t.tiles.iter_mut().filter(|x| x.owner == Some(client)) {
                tile.owner = None;
                tile.closing = true;
                if verbose {
                    println!("blik: tile {} owner gone", tile.n);
                }
            }
        }

        /// Tell the helpers of closed tiles (their connection gets `shutdown`).
        pub(crate) fn tiles_release_owners(&mut self) {
            let owners = self
                .video_tiles
                .as_mut()
                .map(|t| std::mem::take(&mut t.gone_owners))
                .unwrap_or_default();
            self.release_owners(owners);
        }

        pub(crate) fn release_owners(&self, owners: Vec<u64>) {
            if let Some(st) = &self.ipc {
                for c in owners {
                    st.server.close(c);
                }
            }
        }

        /// T-486 (D-405): a tile's `shown` line as a `blik-shown` event to its helper `client`.
        pub(crate) fn send_shown(&self, client: u64, s: &crate::Shown) {
            if let Some(st) = &self.ipc {
                let line = blik_core::ipc::event_shown(
                    s.index,
                    s.kind,
                    u64::try_from(s.asked_ms).unwrap_or(u64::MAX),
                    u64::try_from(s.shown_ms).unwrap_or(u64::MAX),
                );
                st.server.send(client, line);
            }
        }

        /// What blik answers on tile `n`'s socket (a socket line, or a binding's words): its list,
        /// `quit`, its properties; the rest of mpv's commands its core runs.
        pub(crate) fn tile_run(
            &mut self,
            n: usize,
            cmd: IpcCommand,
            client: Option<u64>,
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let target = Target::Tile(n);
            match cmd {
                IpcCommand::LoadList { path, mode } => {
                    let text = std::fs::read_to_string(&path)
                        .map_err(|e| format!("loadlist {path}: {e}"))?;
                    let base = Path::new(&path).parent().map(Path::to_path_buf);
                    let files = proto::playlist_lines(&text)
                        .iter()
                        .map(|l| entry(l, base.as_deref()))
                        .collect();
                    self.tile_load(n, files, mode)
                }
                IpcCommand::LoadFile { target: f, mode } => self.tile_load(n, vec![f], mode),
                // the window's own, never one tile's
                IpcCommand::ClipsByTime { .. } => Err(proto::ERR_COMMAND.to_string()),
                IpcCommand::Get(Prop::Other(name)) => self
                    .tile_video(n)
                    .and_then(|v| v.get_json(&name))
                    .ok_or_else(|| proto::ERR_UNAVAILABLE.to_string()),
                IpcCommand::Get(prop) => Ok(self.prop_value(target, &prop, ctx)),
                c @ (IpcCommand::Observe { .. }
                | IpcCommand::Unobserve { .. }
                | IpcCommand::KeyBind { .. }
                | IpcCommand::ScriptMessage(_)) => Ok(self.ipc_local(c, target, client)),
                IpcCommand::Quit => {
                    if let Some(tile) = self.tile_mut(n) {
                        tile.closing = true;
                    }
                    if self.verbose {
                        println!("blik: tile {n} quit");
                    }
                    ctx.request_repaint();
                    Ok(Value::Null)
                }
                // the tiles' order on a tile's own socket acts on that tile (T-225, D-275)
                IpcCommand::Blik(
                    c @ (blik_core::Command::TileBig
                    | blik_core::Command::TileMoveLeft
                    | blik_core::Command::TileMoveRight
                    | blik_core::Command::TileMoveUp
                    | blik_core::Command::TileMoveDown
                    | blik_core::Command::TileGrow
                    | blik_core::Command::TileShrink),
                ) => {
                    if let Some(t) = self.video_tiles.as_mut() {
                        if let Some(i) = t.tiles.iter().position(|x| x.n == n) {
                            t.focus = i;
                            t.sound_for = None;
                        }
                    }
                    self.tiles_command(c, ctx);
                    Ok(Value::Null)
                }
                IpcCommand::Blik(c) => {
                    self.execute(c, ctx);
                    Ok(Value::Null)
                }
                IpcCommand::TileOpen { .. } => {
                    Err("blik-tile-open: send it to the window's socket, not a tile's".to_string())
                }
                // a tile's binding in blik's words (a socket line went to the core whole)
                IpcCommand::PlaylistNext => self.tile_cmd(n, &["playlist-next"]),
                IpcCommand::PlaylistPrev => self.tile_cmd(n, &["playlist-prev"]),
                IpcCommand::CyclePause => self.tile_cmd(n, &["cycle", "pause"]),
                IpcCommand::Set(SetProp::TilesLayout(name)) => self.tiles_layout_set(&name, ctx),
                // the window's order on a tile's socket too, as its layout (T-367)
                IpcCommand::Set(SetProp::TilesOrder(paths)) => self.tiles_order_set(&paths, ctx),
                // a tile's socket adds that tile's buttons (T-367, D-361)
                IpcCommand::ButtonAdd(words) => self.button_add(target, &words, ctx),
                IpcCommand::ButtonRemove(id) => self.button_remove(target, &id, ctx),
                IpcCommand::ButtonState { id, state } => self.button_state(target, &id, state, ctx),
                // T-481 (D-404): the answer to a click of a button on this tile
                IpcCommand::ButtonDone { id, text, fail } => {
                    self.button_done(target, &id, &text, fail, ctx)
                }
                // the window's screens on a tile's socket too, as its layout (T-216)
                IpcCommand::Set(SetProp::ClipScreen(k)) => {
                    let r = self.clip_screen_set(k);
                    ctx.request_repaint();
                    r
                }
                IpcCommand::Set(set) => {
                    let (name, value) = mpv_set(&set);
                    let v = self.tile_video(n).ok_or(proto::ERR_UNAVAILABLE)?;
                    code(v.set(name, &value))
                }
                IpcCommand::ShowText { text, ms } => {
                    self.tile_cmd(n, &["show-text", &text, &ms.to_string()])
                }
                IpcCommand::OsdOverlay { .. } => {
                    Err("osd-overlay: send it on the tile's socket, not from a binding".to_string())
                }
            }
        }

        fn tile_cmd(&self, n: usize, args: &[&str]) -> Result<Value, String> {
            let v = self.tile_video(n).ok_or(proto::ERR_UNAVAILABLE)?;
            code(v.command(args))
        }

        /// A tile's binding that names an mpv command blik does not know (`seek 5`): its core runs it.
        pub(crate) fn tile_words(&self, target: Target, words: &[Value]) -> Result<Value, String> {
            let Target::Tile(n) = target else {
                return Err(proto::ERR_COMMAND.to_string());
            };
            let words: Vec<String> = words
                .iter()
                .map(|w| match w {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .collect();
            let args: Vec<&str> = words.iter().map(String::as_str).collect();
            self.tile_cmd(n, &args)
        }

        /// Tile `n`'s list from a `loadlist` / `loadfile`: an EDL blik's check refuses stays out
        /// (D-211); replace plays the first, append adds to mpv's own playlist.
        fn tile_load(
            &mut self,
            n: usize,
            files: Vec<String>,
            mode: LoadMode,
        ) -> Result<Value, String> {
            if mode == LoadMode::ComparePairs {
                return Err("compare pairs: not in a video tile".to_string());
            }
            if mode == LoadMode::ClipScreens {
                return Err(
                    "clip screens: send them to the window's socket, not a tile's".to_string(),
                );
            }
            let total = files.len();
            let files: Vec<String> = files.into_iter().filter(|f| edl_ok(f)).collect();
            let refused = total - files.len();
            if refused > 0 {
                let why = format!("tile {n}: {refused} EDL file(s) refused");
                if self.verbose {
                    println!("blik: {why}");
                }
                self.alert(why);
            }
            let tile = self.tile_mut(n).ok_or(proto::ERR_UNAVAILABLE)?;
            let replace = mode == LoadMode::Replace;
            match tile.video.as_mut() {
                Some(_) if files.is_empty() => {}
                Some(v) if replace => {
                    if !v.load_list(&files) {
                        return Err(proto::ERR_COMMAND.to_string());
                    }
                }
                Some(v) => v.append_list(&files, mode == LoadMode::AppendPlay),
                None if replace => tile.files = files,
                None => tile.files.extend(files),
            }
            if refused > 0 && total == refused {
                return Err(format!("{refused} EDL file(s) refused"));
            }
            Ok(Value::Null)
        }
    }
}

/// The pointer's part of egui's input, taken out while the view tiles draw in the reorder mode
/// (T-384).
struct HiddenPointer {
    pointer: egui::PointerState,
    scroll: egui::Vec2,
    events: Vec<egui::Event>,
}

/// T-384: an event of the pointer (a move, a button, the wheel, a pinch, a touch).
fn pointer_event(e: &egui::Event) -> bool {
    matches!(
        e,
        egui::Event::PointerMoved(_)
            | egui::Event::MouseMoved(_)
            | egui::Event::PointerButton { .. }
            | egui::Event::PointerGone
            | egui::Event::MouseWheel { .. }
            | egui::Event::Zoom(_)
            | egui::Event::Rotate(_)
            | egui::Event::Touch { .. }
    )
}

/// T-384: the pointer's events, its state and the scroll out of this frame's input, so the code
/// that runs until `show_pointer` sees no pointer at all.
fn hide_pointer(ctx: &egui::Context) -> HiddenPointer {
    ctx.input_mut(|i| {
        let (events, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut i.events)
            .into_iter()
            .partition(pointer_event);
        i.events = rest;
        HiddenPointer {
            pointer: std::mem::take(&mut i.pointer),
            scroll: std::mem::take(&mut i.smooth_scroll_delta),
            events,
        }
    })
}

/// T-390: the presses and wheel turns over `rects` out of this frame's input (the moves stay), so a view
/// drawn before the row or a list over it never hands them to its mpv; put back after the views.
fn take_presses_in(ctx: &egui::Context, rects: &[egui::Rect]) -> Vec<egui::Event> {
    ctx.input_mut(|i| {
        let hover = i.pointer.hover_pos();
        let inside = |p: egui::Pos2| rects.iter().any(|r| r.contains(p));
        let (taken, rest): (Vec<_>, Vec<_>) =
            std::mem::take(&mut i.events)
                .into_iter()
                .partition(|e| match e {
                    egui::Event::PointerButton { pos, .. } => inside(*pos),
                    egui::Event::MouseWheel { .. } => hover.is_some_and(inside),
                    _ => false,
                });
        i.events = rest;
        taken
    })
}

/// T-384: the pointer `hide_pointer` took out, back in this frame's input.
fn show_pointer(ctx: &egui::Context, h: HiddenPointer) {
    ctx.input_mut(|i| {
        i.pointer = h.pointer;
        i.smooth_scroll_delta = h.scroll;
        i.events.extend(h.events);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    // T-384: the reorder mode's views draw with no pointer at all, and the reorder's own sense after
    // them gets every pointer event back
    // T-471: a press names what it landed on; a row new this frame says so (egui hit-tests the frame
    // before), a press beside the row names its tile, the row's state and the last move
    #[test]
    fn a_press_names_what_it_landed_on() {
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
            egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
        };
        let row = rect(100.0, 0.0, 200.0, 30.0);
        let at = PressRects {
            row: Some((2, row)),
            row_last: Some(row),
            line: Some(rect(0.0, 280.0, 300.0, 300.0)),
            column: Some(rect(280.0, 150.0, 300.0, 280.0)),
            list: None,
            bar: Some(rect(0.0, 300.0, 600.0, 340.0)),
        };
        let p = egui::pos2(150.0, 10.0);
        assert_eq!(press_target(p, at, Some(2), Some((2, 300))), "row 2");
        let fresh = PressRects {
            row_last: None,
            ..at
        };
        assert_eq!(
            press_target(p, fresh, Some(2), Some((2, 300))),
            "row 2, not drawn there the frame before"
        );
        assert_eq!(
            press_target(egui::pos2(10.0, 290.0), at, Some(2), None),
            "strip 2"
        );
        assert_eq!(
            press_target(egui::pos2(290.0, 200.0), at, Some(2), None),
            "slider 2"
        );
        assert_eq!(
            press_target(egui::pos2(400.0, 320.0), at, None, None),
            "bar"
        );
        let hidden = PressRects {
            row: None,
            line: None,
            column: None,
            ..at
        };
        assert_eq!(
            press_target(p, hidden, Some(2), Some((2, 2140))),
            "tile 2 (no row; moved 2140 ms ago over tile 2)"
        );
        assert_eq!(
            press_target(egui::pos2(50.0, 100.0), at, Some(1), None),
            "tile 1 (the row on tile 2; no move yet)"
        );
        assert_eq!(
            press_target(egui::pos2(900.0, 900.0), hidden, None, None),
            "no tile"
        );
    }

    // T-447 (D-397): a move under 3 points inside the tile is a resting hand's; into another tile or
    // 3 points and more, it counts
    #[test]
    fn a_small_move_inside_a_tile_does_not_wake_its_row() {
        let from = Some(egui::pos2(100.0, 100.0));
        assert!(!row_wakes(Some(1), from, 1, egui::pos2(102.0, 100.0)));
        assert!(!row_wakes(Some(1), from, 1, egui::pos2(101.5, 101.5)));
        assert!(row_wakes(Some(1), from, 1, egui::pos2(103.0, 100.0)));
        assert!(row_wakes(Some(1), from, 1, egui::pos2(104.0, 100.0)));
        assert!(row_wakes(Some(0), from, 1, egui::pos2(101.0, 100.0)));
        assert!(row_wakes(None, None, 1, egui::pos2(101.0, 100.0)));
    }

    // T-448 (loupe#1): a motion that moved no device pixel keeps no outline; a pixel step, a key,
    // a button or the wheel does; each motion is told against the one before it in the frame
    #[test]
    fn a_motion_that_moved_no_pixel_keeps_no_outline() {
        let at = |x: f32| egui::Event::PointerMoved(egui::pos2(x, 100.0));
        let last = Some(egui::pos2(100.0, 100.0));
        assert!(!input_active(&[], last, 1.0));
        assert!(!input_active(&[at(100.0)], last, 1.0), "the same place");
        assert!(!input_active(&[at(100.25)], last, 1.0), "a quarter pixel");
        assert!(input_active(&[at(101.0)], last, 1.0), "a pixel on");
        assert!(
            input_active(&[at(100.25)], last, 2.0),
            "half a device pixel at scale 2"
        );
        assert!(
            !input_active(&[at(100.25), at(100.4)], last, 1.0),
            "steps inside one pixel"
        );
        assert!(
            input_active(&[at(100.25), at(100.75)], last, 1.0),
            "steps onto the next"
        );
        assert!(input_active(&[at(100.0)], None, 1.0), "the first motion");
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        };
        assert!(input_active(&[at(100.0), wheel], last, 1.0), "the wheel");
    }

    // T-447 (D-397): the row's 2 s start again while the pointer rests on the row or the strip
    #[test]
    fn a_row_under_a_resting_pointer_counts_from_now() {
        let now = std::time::Instant::now();
        let at = now - std::time::Duration::from_secs(5);
        let row = egui::Rect::from_min_max(egui::pos2(100.0, 0.0), egui::pos2(200.0, 30.0));
        let strip = egui::Rect::from_min_max(egui::pos2(0.0, 270.0), egui::pos2(300.0, 300.0));
        assert_eq!(
            row_since(at, egui::pos2(150.0, 10.0), [Some(row), None, None], now),
            now
        );
        assert_eq!(
            row_since(
                at,
                egui::pos2(50.0, 280.0),
                [Some(row), Some(strip), None],
                now
            ),
            now
        );
        assert_eq!(
            row_since(
                at,
                egui::pos2(50.0, 100.0),
                [Some(row), Some(strip), None],
                now
            ),
            at
        );
        assert_eq!(
            row_since(at, egui::pos2(150.0, 10.0), [None, None, None], now),
            at
        );
    }

    #[test]
    fn the_reorder_mode_hides_the_pointer_from_the_views_and_gives_it_back() {
        let ctx = egui::Context::default();
        let pos = egui::pos2(10.0, 10.0);
        let raw = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::Text("a".to_string()),
            ],
            ..Default::default()
        };
        let mut checked = false;
        let mut output = ctx.run_pass(raw, |ctx| {
            let h = hide_pointer(ctx);
            ctx.input(|i| {
                assert_eq!(i.events.len(), 1, "only the text stays: {:?}", i.events);
                assert!(!i.events.iter().any(pointer_event));
                assert!(!i.pointer.any_down());
                assert_eq!(i.pointer.hover_pos(), None);
            });
            show_pointer(ctx, h);
            ctx.input(|i| {
                assert_eq!(i.events.iter().filter(|e| pointer_event(e)).count(), 2);
                assert!(i.pointer.secondary_down());
                assert_eq!(i.pointer.hover_pos(), Some(pos));
            });
            checked = true;
        });
        // the font atlas's upload, which no painter takes here (epaint asserts it was handled)
        output.textures_delta.clear();
        assert!(checked);
    }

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
                    let mut t = Tile::new(i + 1, vec![format!("{i}.mkv")]);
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
            last_pointer: None,
            share: None,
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
    fn the_pointer_focuses_another_tile_only_when_asked_and_no_button_is_held() {
        // T-271 (D-313): moving into tile 2 with tile 0 focused
        assert_eq!(pointer_focus(true, 0, Some(2), false, true), Some(2));
        // the focused tile, no tile (a gap, outside), a held button, the click mode, the window's
        // enter under a still pointer (no move): nothing
        assert_eq!(pointer_focus(true, 2, Some(2), false, true), None);
        assert_eq!(pointer_focus(true, 0, None, false, true), None);
        assert_eq!(pointer_focus(true, 0, Some(2), true, true), None);
        assert_eq!(pointer_focus(false, 0, Some(2), false, true), None);
        assert_eq!(pointer_focus(true, 0, Some(2), false, false), None);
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
