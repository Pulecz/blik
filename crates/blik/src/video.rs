//! Videos inside blik's window through libmpv, the core of the mpv program (T-116, D-164, D-179,
//! D-180). Spike S22 measured the bridge; this is written fresh from its findings (the SPIKE GATE).
//!
//! One mpv core per session, made on the first video, so a still picture's start never loads it.
//! libmpv draws each frame with OpenGL into a framebuffer whose texture egui shows: it needs eframe's
//! glow renderer (`[perf] renderer = "glow"`). Keys and the mouse are handed to mpv's own input system
//! by mpv's key names, so mpv's default bindings, its on-screen controller (OSC) and the input.conf /
//! scripts in blik's mpv folder act on the video as in the mpv program (D-180).
//!
//! What S22 found and this relies on:
//! - VA-API needs the Wayland display (`MPV_RENDER_PARAM_WL_DISPLAY`), or mpv decodes on the CPU;
//! - the render call waits for the frame's display time unless told not to
//!   (`BLOCK_FOR_TARGET_TIME` 0), which would block the window thread ~16 ms a frame;
//! - with FLIP_Y 0 the framebuffer holds the top row first, drawn as is;
//! - a profile applied after `mpv_initialize` sets its `scripts-append` but loads nothing: the
//!   scripts it added are loaded with `load-script` (the list is `:` separated).

#![allow(non_camel_case_types)]

mod calls;
mod close;
mod ffi;
mod hdr;
#[cfg(target_os = "macos")]
mod layer_mac;
mod mirror;
mod player;
mod render;
mod ring;
mod setup;
mod stills;
mod threads;

use calls::Call;
use eframe::{egui, glow};
use mirror::Mirror;
use render::{RenderNote, Target};
use setup::HDR_OPTS;
use std::ffi::{c_int, c_void, CStr, OsString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
use std::sync::Arc;
use std::time::Instant;

#[cfg(feature = "ipc")]
pub(crate) use calls::{Answer, Answering, Ask, Asker};
pub(crate) use close::wait_closes;
pub(crate) use mirror::{OwnMute, INFO_PROPS};
pub(crate) use player::button_name;
pub(crate) use setup::{tile_log, MpvConfig, Role};
pub(crate) use stills::{grid_frame, write_sheet, GridShows, PlaceFrames};

/// libmpv's error text for a negative return code (the IPC passes it on; a tile's flags say it).
pub fn error_text(code: c_int) -> String {
    err(code)
}

/// libmpv's error text for a negative return code.
fn err(code: c_int) -> String {
    // SAFETY: mpv_error_string returns a static string for any code
    unsafe { CStr::from_ptr(ffi::mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned()
}

/// What a Windows PC without a graphics driver of its own says to a video (T-543).
pub(crate) const NO_OPENGL: &str = "videos need OpenGL 3, and this PC's graphics driver has none";

/// Why the window has no OpenGL to play a video through (D-179).
pub(crate) fn need_glow() -> &'static str {
    if crate::app::launch::plays_videos() {
        "videos play on the OpenGL renderer: set [perf] renderer = \"glow\""
    } else {
        NO_OPENGL
    }
}

/// What eframe hands over at start that the core needs later, when the first video comes. Clone: a
/// view tile's core starts on the window's (T-208).
#[derive(Clone)]
pub struct GlSetup {
    pub gl: Arc<glow::Context>,
    pub get_proc_address: Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>,
    /// The window's `wl_display`, as an address (VA-API builds its display from it); none on X11 and Windows.
    pub wl_display: Option<usize>,
    /// OpenGL is drawn by the processor ([`by_processor`]).
    pub by_processor: bool,
}

/// Whether this OpenGL renderer is Mesa's or Google's software one: a virtual machine, a PC without a
/// driver. mpv's quality scaler comes out black on some versions of llvmpipe (Debian 13, Ubuntu 26.04) and
/// is slow on all, so a core starts with its fast one there (T-562, D-461).
pub(crate) fn by_processor(renderer: &str) -> bool {
    let name = renderer.to_ascii_lowercase();
    ["llvmpipe", "softpipe", "software rasterizer", "swiftshader"]
        .iter()
        .any(|s| name.contains(s))
}

/// Set by libmpv's update callback (which may not call back into mpv): a frame or a redraw is due.
struct Wake {
    pending: AtomicBool,
    /// The screen's refresh signal draws the updates (`layer_mac`): the window is not asked to.
    #[cfg(target_os = "macos")]
    layer: AtomicBool,
    ctx: egui::Context,
    /// T-267: each update nudges a close waiting between the frames it takes.
    mirror: Arc<Mirror>,
    /// T-264: under `--verbose` the first updates print when they came (the first frame's waits).
    verbose: bool,
    updates: AtomicU32,
}

/// The core's handle, shared with the event thread. libmpv's client calls are thread-safe; only
/// `mpv_wait_event` must stay on one thread (the event thread).
struct Handle(*mut ffi::mpv_handle);

// SAFETY: libmpv's client API may be called from any thread (client.h, "Threading")
unsafe impl Send for Handle {}

// SAFETY: as above; `mpv_wait_event`, the one call that is not, runs only on the event thread
unsafe impl Sync for Handle {}

/// The mpv core and its OpenGL renderer.
pub struct Video {
    h: Arc<Handle>,
    /// The mpv scripts this core left out under blik's strip (T-504), until they are said.
    idle_scripts: usize,
    rc: *mut ffi::mpv_render_context,
    gl: Arc<glow::Context>,
    wake: &'static Wake,
    target: Option<Target>,
    /// mpv shut itself down (its `quit` from a binding or a script): blik quits too.
    shutdown: Arc<AtomicBool>,
    /// The pointer was last handed to this core inside its area and no leave followed (T-343).
    mouse_in: AtomicBool,
    /// When a key or the wheel last asked for another volume (T-524).
    volume_key: std::cell::Cell<Option<Instant>>,
    /// The last key or wheel turn: the seeks started before it, and when.
    last_key: std::cell::Cell<Option<(u64, Instant)>>,
    /// T-448: the pixel last handed to the core (`mouse_place`), so a motion that moved no pixel
    /// sends nothing.
    mouse_at: AtomicU64,
    events: Option<std::thread::JoinHandle<()>>,
    /// The file loaded now, if any.
    current: Option<PathBuf>,
    /// Its number in libmpv's playlist; None for a file the core went to by itself.
    entry: Option<i64>,
    /// The loaded file has started playing (its first playback-restart): only then is its
    /// `eof-reached` its own, not the file before's (T-124).
    started: Arc<AtomicBool>,
    /// The end of this load was acted on (D-184: once per load).
    end_taken: bool,
    /// It starts again from 0 (`again`): the next end is a new one.
    replays: bool,
    /// The core's screenshot count `take_screenshot` last read (T-409).
    screenshots_seen: u64,
    /// The current file's index in libmpv's playlist (1 with a previous item before it, T-129).
    pos: i64,
    /// blik's previous and next items, added to libmpv's playlist once the file plays (T-129).
    near: Option<(Option<OsString>, Option<OsString>)>,
    /// T-465: the neighbours `moved` put into libmpv's playlist around `current`, until the next
    /// load: a start after them that names another file is still the core's own load (`strayed`).
    inserted: Option<(Option<OsString>, Option<OsString>)>,
    /// The file the core loaded by itself (T-353, `strayed`): blik's next `load` of it takes what
    /// plays instead of loading it again.
    adopt: Option<PathBuf>,
    /// Why blik did not hand the last file to the core (`refusal`).
    refusal: Option<String>,
    /// The video's display aspect (width / height) as f32 bits, 0 until mpv reports it (T-161); the
    /// last one reported is held between files (T-222, `held_aspect`).
    aspect: Arc<AtomicU32>,
    /// Seeks libmpv started (its `seeking` true events), counted on the event thread, so the socket
    /// can report a seek that began and ended between two of its polls (T-188); read by the socket.
    seeks: Arc<AtomicU64>,
    /// The values the window thread reads every frame, from the event thread (T-192).
    mirror: Arc<Mirror>,
    /// The core has reported `pos` since the last load or insert (`moved_dir`).
    pos_synced: bool,
    /// The calls the window thread hands over, and their thread (T-192).
    calls: Option<std::sync::mpsc::Sender<Call>>,
    caller: Option<std::thread::JoinHandle<()>>,
    verbose: bool,
    /// T-221: the share of the framebuffer that is lit 1 s and 5 s after each size change and each
    /// file's first frame; with a `--log-file` these and the size changes go into libmpv's own log
    /// (`print-text`), so a broken tile on the owner's screen leaves numbers in the log a controller
    /// keeps.
    render_note: RenderNote,
    /// T-217: `frame` drew this core (a new frame, a resize, or a redraw asked) since `take_drawn`.
    drawn: bool,
    /// T-399: the event log's word for this core (`viewer`, `tile`, `cell`).
    event_kind: &'static str,
    /// T-418: the last file's first drawn frame: this core's `loads()` then and the unix ms.
    first_frame: Option<(u64, u128)>,
    /// T-486: the unix ms of the `START_FILE` before that frame, when the core said one.
    first_asked: Option<u128>,
    /// T-217: draw the current frame again at the next `frame`, new or not.
    redraw: bool,
    /// T-256: libmpv handed this core a video frame (drawn, or taken by `take_hidden_frame`).
    had_frame: bool,
    /// T-264: `frame` calls since the last `load`; the first `START_LINES` print under `--verbose`.
    passes: u32,
    /// T-268: the seek count the `vpass` lines last started over at (under `--verbose`).
    passes_seek: u64,
    /// T-266 (D-308): a clip tile's kept frames; None elsewhere and with no budget.
    ring: Option<ring::Ring>,
    /// T-266 (D-311): the last render drew a new video frame (libmpv's next-frame info: present,
    /// not a redraw, not a repeat), since `take_new_frame`.
    new_frame_drawn: bool,
    /// T-277: a render drew a video frame into this core's texture, ever (libmpv's next-frame info,
    /// as `new_frame_drawn`). Until then the texture holds only black: mpv reports a position before
    /// its first frame, which under load comes a second later.
    video_drawn: bool,
    /// D-328: when this core's close began (`begin_close`), the clock of its `CLOSE_WAIT`.
    close_began: Option<Instant>,
    /// D-328: nothing to wait on for the reply to the close's `vid no`: the core quit by itself, or
    /// libmpv refused the submit.
    close_answered: bool,
    /// T-526: whether this core draws PQ for a window in HDR.
    hdr: hdr::Switch,
    /// `HDR_OPTS` as the config and the profile left them.
    sdr_opts: [String; HDR_OPTS.len()],
    /// Where an HDR video is drawn on macOS.
    #[cfg(target_os = "macos")]
    layer: Option<layer_mac::Layer>,
    /// It could not be: no HDR for this core any more.
    #[cfg(target_os = "macos")]
    layer_failed: bool,
    /// The window is out of sight, and the layer rests (`hide`).
    #[cfg(target_os = "macos")]
    hidden: bool,
    /// The video's place in the window, in pixels.
    #[cfg(target_os = "macos")]
    area: egui::Rect,
}

#[cfg(test)]
mod tests {

    /// A PipeWire environment from a list of (name, value); every other name is unset.
    pub(crate) fn pw_env(
        vars: &'static [(&'static str, &'static str)],
    ) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        move |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| (*v).into())
    }

    /// T-529: libmpv never runs its OpenGL code with egui's blending on: each renderer made on the window's
    /// context and each render into a framebuffer comes after `standard_state`. A black picture on one graphics
    /// card is what a miss looks like, so the rule is read from this file.
    #[test]
    fn libmpv_draws_only_in_the_standard_state() {
        let code: String = [
            include_str!("video/setup.rs"),
            include_str!("video/render.rs"),
            include_str!("video/player.rs"),
            include_str!("video/stills.rs"),
        ]
        .iter()
        .filter_map(|file| file.split("mod tests {").next())
        .collect();
        let mut seen = 0;
        for (mark, call) in [
            (
                "ffi::PARAM_OPENGL_INIT_PARAMS,",
                "mpv_render_context_create(&mut rc",
            ),
            ("ffi::PARAM_OPENGL_FBO,", "mpv_render_context_render(rc"),
        ] {
            for after in code.split(mark).skip(1) {
                let (upto, _) = after.split_once(call).expect("the parameters' own call");
                assert!(upto.contains("standard_state("), "{mark} without it");
                seen += 1;
            }
        }
        assert_eq!(seen, 2, "a new OpenGL call: is it in the standard state?");
    }
}
