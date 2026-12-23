//! How a player starts: its options, the scripts of the user's profile, which sound output is there.

use super::calls::{append_files, bound_keys, command, get, get_json, node_json, Call};
use super::close::close_detached;
use super::mirror::{
    is_screenshot, Mirror, Wake2, ASPECT_ID, CLOSE_ACK_ID, DROPS_ID, DURATION_ID, EOF_ID,
    FULLSCREEN_ID, HDR_ID, INFO_BASE, INFO_PROPS, MUTE_ID, OBSERVE_BASE, PAUSE_ID, PLAYLIST_POS_ID,
    SEEKING_ID, TIME_POS_ID, VOLUME_ID, VO_ID,
};
use super::render::{get_proc, held_aspect, on_update, standard_state, ProcFn, RenderNote};
use super::{err, ffi, hdr, GlSetup, Handle, Video, Wake};
use eframe::egui;
use std::ffi::{c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// mpv's Linux audio drivers in its own probe order (mpv 0.41 audio/out/ao.c), pipewire, openal
/// and sdl left out (D-329). With no PipeWire server every core walks the whole list, all at once
/// when several start together: mpv's openal output allows one instance per process ("Not
/// reentrant!"), and its sdl output checks `SDL_WasInit` before `SDL_InitSubSystem` with nothing
/// locked between them (ao_sdl.c), so two cores entered SDL3's global PipeWire start together and
/// one hung (1 of 200 three-core starts, with this list 0 of 1200). A name this libmpv was built
/// without is skipped: ao's list has no unknown-entry check (options/m_option.c), and a full list
/// with no trailing comma brings no other driver back.
const AO_WITHOUT_PIPEWIRE: &str = "pulse,alsa,oss,jack,sndio";

/// T-318 (D-326): true when no PipeWire server answers where a client looks for one. libmpv's
/// pipewire AO then fails to connect and stops its thread loop right after starting it, and
/// libpipewire 1.6's `pw_thread_loop_stop` can then wait forever on a loop thread asleep in its
/// poll (PipeWire issue 5581, fixed on master by 2aee8b43, not in 1.6.11; T-324): that hung one
/// core in about six when several cores of one blik started together (13 of 80 tile starts in
/// bench_kit's rig, 0 of 40 with pipewire out of the list), the core never drew. So
/// the cores leave pipewire out of their `ao` list there; an mpv.conf in blik's mpv folder still
/// sets its own. Asked once per process: one connect to each socket, closed at once.
fn pipewire_down() -> bool {
    static DOWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DOWN
        .get_or_init(|| pipewire_sockets(|k| std::env::var_os(k)).is_some_and(|s| !any_answers(&s)))
}

/// Whether a server accepts a connection on one of `socks` (the connection is closed at once).
fn any_answers(socks: &[PathBuf]) -> bool {
    socks
        .iter()
        .any(|p| std::os::unix::net::UnixStream::connect(p).is_ok())
}

/// The sockets a PipeWire client tries, in its order (pipewire 1.6 local-socket.c): the name is
/// PIPEWIRE_REMOTE, or `pipewire-0` when it is unset or empty; a name from `/` is the path itself;
/// else the first of PIPEWIRE_RUNTIME_DIR, XDG_RUNTIME_DIR and USERPROFILE that is set (an empty
/// one counts, as getenv's), then /run/pipewire. None for an abstract name (`@...`) or a JSON list
/// (`[...]`): blik cannot tell those, and leaves mpv's list alone.
fn pipewire_sockets(env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<Vec<PathBuf>> {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStrExt;
    let name = env("PIPEWIRE_REMOTE")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| OsString::from("pipewire-0"));
    match name.as_bytes().first() {
        Some(b'/') => return Some(vec![PathBuf::from(name)]),
        Some(b'@' | b'[') => return None,
        _ => {}
    }
    let join = |dir: OsString| {
        // pipewire's "%s/%s": an empty dir gives "/NAME"
        let mut p = dir;
        p.push("/");
        p.push(&name);
        PathBuf::from(p)
    };
    let mut socks = Vec::new();
    if let Some(dir) = ["PIPEWIRE_RUNTIME_DIR", "XDG_RUNTIME_DIR", "USERPROFILE"]
        .iter()
        .find_map(|k| env(k))
    {
        socks.push(join(dir));
    }
    socks.push(join(OsString::from("/run/pipewire")));
    Some(socks)
}

/// Where the mpv config comes from (D-180): blik's own folder by default, or a controller's
/// (`--mpv-config DIR --mpv-profile NAME`, the controller's uosc + thumbfast profile).
#[derive(Debug, Clone, Default)]
pub struct MpvConfig {
    pub dir: Option<PathBuf>,
    pub profile: Option<String>,
    /// `--log-file=PATH` (T-203, D-255): the viewer's core logs there, the window's tiles at
    /// PATH-tileN (`tile_log`).
    pub log_file: Option<PathBuf>,
}

impl MpvConfig {
    /// blik's own mpv folder: `$XDG_CONFIG_HOME/blik/mpv` (else ~/.config/blik/mpv).
    pub fn default_dir() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("blik").join("mpv"))
    }
}

/// How a core starts (T-161, D-226).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The viewer's one core: blik's end rule decides what follows a file (keep-open always, D-184).
    Viewer,
    /// The viewer's under `[video] single_ui = "blik"`, the default (T-495, D-419): no osc and no scripts, as a
    /// tile's.
    Strip,
    /// A video tile, an mpv of its own: mpv's playlist plays the tile's list through and holds the
    /// last file's last frame. Its sound (`[video] tile_sound`) is set after the start, so a config
    /// file read at `mpv_initialize` cannot undo it. No osc and no scripts (no uosc, no thumbfast;
    /// `load-scripts=no`, a profile's scripts not loaded): blik draws its controls (D-394, D-396).
    Tile,
    /// A collage cell (D-262): plays as a tile does, with the osc and the scripts of a single video.
    Cell,
}

/// T-264: how many updates and window passes after a load print their times under `--verbose`.
pub(crate) const START_LINES: u32 = 40;

/// T-526 (S37): what makes mpv draw PQ. `target-peak` stays the user's own; at mpv's own no light is squeezed.
pub(crate) const HDR_OPTS: [(&str, &str); 3] = [
    ("tone-mapping", "bt.2390"),
    ("target-prim", "bt.2020"),
    ("target-trc", "pq"),
];

/// The value of an `HDR_OPTS` option: `pq` while the window is in HDR, else `sdr`, what it was before. A
/// `tone-mapping` of the user's own stays in HDR too; hable (D-384) darkens all of it under a `target-peak`,
/// where bt.2390 squeezes only what is above.
pub(crate) fn hdr_value<'a>(name: &str, pq: &'a str, sdr: &'a str, on: bool) -> &'a str {
    if on && (name != "tone-mapping" || sdr == "hable") {
        pq
    } else {
        sdr
    }
}

impl Video {
    /// Start the core: options, config, the renderer on eframe's OpenGL context. Called inside a
    /// frame (the context is current) on the first video. `log`: libmpv's own log file for this
    /// core (mpv's `log-file`, D-255).
    pub fn new(
        setup: &GlSetup,
        ctx: &egui::Context,
        cfg: &MpvConfig,
        role: Role,
        log: Option<&Path>,
        verbose: bool,
    ) -> Result<Video, String> {
        ffi::load()?;
        let t_create = crate::unix_ms_now();
        // SAFETY: plain constructor; null on failure
        let h = unsafe { ffi::mpv_create() };
        if h.is_null() {
            return Err("libmpv: mpv_create failed".into());
        }
        let dir = cfg.dir.clone().or_else(MpvConfig::default_dir);
        let dir_s = dir.as_ref().map(|d| d.to_string_lossy().into_owned());
        // "always": the end holds even with blik's neighbours after it in the playlist (T-129);
        // D-184's end rule decides what comes next. A tile is an mpv: its playlist plays through and
        // the last file holds (T-161, D-226).
        let keep_open = match role {
            Role::Viewer | Role::Strip => "always",
            Role::Tile | Role::Cell => "yes",
        };
        let bare = matches!(role, Role::Tile | Role::Strip);
        let mut opts: Vec<(&str, &str)> = vec![
            ("vo", "libmpv"),
            ("hwdec", "auto-safe"),
            // no `gpu-hwdec-interop` pick (T-132): mpv 0.42 routes ffnvcodec's "Cannot load
            // libcuda.so.1" through its log (8e88661), so libmpv's default `auto` stays quiet (D-195)
            ("keep-open", keep_open),
            ("idle", "yes"),
            ("terminal", "no"),
            // libmpv's embedding profile switches these off; mpv's own controls back on (D-180), the
            // osc off on a tile (T-369, D-394)
            ("osc", if bare { "no" } else { "yes" }),
            ("input-default-bindings", "yes"),
        ];
        // T-369 (D-394): a tile's core auto-loads no script from the folder (uosc, thumbfast)
        if bare {
            opts.push(("load-scripts", "no"));
        }
        // T-318 (D-326): before the config, so an mpv.conf's own `ao` wins
        let ao = if pipewire_down() {
            opts.push(("ao", AO_WITHOUT_PIPEWIRE));
            AO_WITHOUT_PIPEWIRE
        } else {
            "mpv's"
        };
        // D-384 (T-404, B-91): HDR tone-mapped with hable, the gl_video curve closest to the owner's
        // gpu-next mpv; before the config, so an mpv.conf's own `tone-mapping` wins (a profile, applied
        // after the start, too). SDR is untouched: gl_video maps only a source brighter than the screen
        opts.push(("tone-mapping", "hable"));
        if let Some(d) = dir_s.as_deref() {
            opts.push(("config-dir", d));
            opts.push(("config", "yes"));
        }
        // D-254: thumbfast's names of its own for this core, before the scripts start (a config's own
        // `script-opts-append` of either key wins over these); D-369: uosc's resting bar a fill, as
        // blik's picture bar, unless the folder's uosc.conf picks its own style
        let mut own: Vec<String> =
            thumbfast_names(CORES.fetch_add(1, Ordering::Relaxed) + 1).into();
        if !uosc_conf_names(dir.as_deref(), "timeline_style") {
            own.push(UOSC_BAR.to_string());
        }
        let own_opts = own.join(",");
        opts.push(("script-opts", own_opts.as_str()));
        // D-255: mpv opens (and truncates) it in mpv_initialize, at least at -v -v; the args are UTF-8
        let log_s = log.map(|p| p.to_string_lossy().into_owned());
        if let Some(l) = log_s.as_deref() {
            opts.push(("log-file", l));
            if verbose {
                println!("blik: video log {l}");
            }
        }
        for (k, v) in opts {
            let (kc, vc) = (CString::new(k).unwrap(), CString::new(v).unwrap());
            // SAFETY: valid handle, NUL-terminated strings
            let r = unsafe { ffi::mpv_set_option_string(h, kc.as_ptr(), vc.as_ptr()) };
            if r < 0 {
                // SAFETY: the handle is ours and not yet shared
                unsafe { ffi::mpv_terminate_destroy(h) };
                return Err(format!("libmpv: option {k}={v}: {}", err(r)));
            }
        }
        // SAFETY: valid handle; reads the config in dir (if any)
        let r = unsafe { ffi::mpv_initialize(h) };
        if r < 0 {
            // SAFETY: the handle mpv_create gave, no render context on it yet, not used after this
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("libmpv: initialize: {}", err(r)));
        }
        let handle = Arc::new(Handle(h));
        let partial = Partial(Arc::clone(&handle));
        if let Some(p) = cfg.profile.as_deref() {
            if let Err(e) = partial.apply_profile(p, &own, !bare, verbose) {
                partial.quit_and_destroy();
                return Err(e);
            }
        }
        // T-526: what an HDR switch puts back
        let sdr_opts = HDR_OPTS.map(|(k, _)| get(h, k).unwrap_or_else(|| "auto".into()));
        // T-504: what the folder and the profile would have loaded
        let idle_scripts = if role == Role::Strip {
            let named = get(handle.0, "scripts").unwrap_or_default();
            let n = new_scripts("", &named).len() + folder_scripts(dir.as_deref());
            if verbose && n > 0 {
                println!("blik: video strip leaves {n} mpv scripts out");
            }
            n
        } else {
            0
        };
        // T-369 (D-394): no osc on a tile whatever its mpv.conf or profile set (mpv loads and
        // unloads its own osc as the option changes)
        if bare {
            command(handle.0, &["set", "osc", "no"]);
        }
        // T-495, T-524: a seek or a volume by key shows on blik's strip, not on a second bar of mpv's
        if role == Role::Strip {
            command(handle.0, &["set", "osd-bar", "no"]);
        }
        // The renderer, on eframe's OpenGL context.
        let gpa: ProcFn<'_> = &*setup.get_proc_address;
        let mut init = ffi::mpv_opengl_init_params {
            get_proc_address: Some(get_proc),
            get_proc_address_ctx: (&gpa as *const ProcFn<'_>) as *mut c_void,
        };
        let api = CString::new("opengl").unwrap();
        let mut params = [
            ffi::mpv_render_param {
                type_: ffi::PARAM_API_TYPE,
                data: api.as_ptr() as *mut c_void,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_WL_DISPLAY,
                data: setup.wl_display as *mut c_void,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_OPENGL_INIT_PARAMS,
                data: (&mut init as *mut ffi::mpv_opengl_init_params).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        let mut rc: *mut ffi::mpv_render_context = std::ptr::null_mut();
        standard_state(&setup.gl);
        // SAFETY: valid handle and params; `gpa` outlives the call (libmpv loads its GL functions here)
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, h, params.as_mut_ptr()) };
        if r < 0 {
            partial.quit_and_destroy();
            return Err(format!("libmpv: OpenGL renderer: {}", err(r)));
        }
        // T-192: the values the window thread reads every frame, heard here (`Mirror`)
        let mirror = Arc::new(Mirror::new());
        let wake: &'static Wake = Box::leak(Box::new(Wake {
            pending: AtomicBool::new(false),
            ctx: ctx.clone(),
            mirror: Arc::clone(&mirror),
            verbose,
            updates: AtomicU32::new(0),
        }));
        // SAFETY: `wake` lives for the process
        unsafe {
            ffi::mpv_render_context_set_update_callback(
                rc,
                Some(on_update),
                wake as *const Wake as *mut c_void,
            )
        };
        let shutdown = Arc::new(AtomicBool::new(false));
        let started = Arc::new(AtomicBool::new(false));
        // the end of a file wakes the window (D-184): with keep-open mpv sends no end-file, only
        // this property change
        for (id, prop, format) in [
            (EOF_ID, "eof-reached", ffi::FORMAT_FLAG_OBSERVE),
            (PLAYLIST_POS_ID, "playlist-pos", ffi::FORMAT_INT64_OBSERVE),
            (PAUSE_ID, "pause", ffi::FORMAT_FLAG_OBSERVE),
            (TIME_POS_ID, "time-pos", ffi::FORMAT_DOUBLE_OBSERVE),
            (FULLSCREEN_ID, "fullscreen", ffi::FORMAT_FLAG_OBSERVE),
            (DURATION_ID, "duration", ffi::FORMAT_DOUBLE_OBSERVE),
            (VOLUME_ID, "volume", ffi::FORMAT_DOUBLE_OBSERVE),
            (MUTE_ID, "mute", ffi::FORMAT_FLAG_OBSERVE),
            (DROPS_ID, "frame-drop-count", ffi::FORMAT_INT64_OBSERVE),
            (VO_ID, "vo-configured", ffi::FORMAT_FLAG_OBSERVE),
        ]
        .into_iter()
        .chain(
            INFO_PROPS
                .iter()
                .enumerate()
                .map(|(i, p)| (INFO_BASE + i as u64, *p, ffi::FORMAT_STRING)),
        ) {
            let name = CString::new(prop).expect("no NUL");
            // SAFETY: valid handle, a NUL-terminated name
            let rc = unsafe { ffi::mpv_observe_property(handle.0, id, name.as_ptr(), format) };
            if rc < 0 {
                eprintln!("blik: libmpv refused to watch `{prop}`: {}", err(rc));
            }
        }
        // the tiles' layout takes each video's own shape (T-161): read on the event thread, never by
        // a blocking get on the window thread
        let aspect = Arc::new(AtomicU32::new(0));
        let name = CString::new("video-params/aspect").expect("no NUL");
        // SAFETY: valid handle, a NUL-terminated name
        unsafe {
            ffi::mpv_observe_property(
                handle.0,
                ASPECT_ID,
                name.as_ptr(),
                ffi::FORMAT_DOUBLE_OBSERVE,
            )
        };
        // a seek that starts and ends between two socket polls still reaches a controller (T-188)
        let seeks = Arc::new(AtomicU64::new(0));
        let name = CString::new("seeking").expect("no NUL");
        // SAFETY: valid handle, a NUL-terminated name
        unsafe {
            ffi::mpv_observe_property(
                handle.0,
                SEEKING_ID,
                name.as_ptr(),
                ffi::FORMAT_FLAG_OBSERVE,
            )
        };
        // T-409 (D-387): mpv's info lines, for its "Screenshot: 'PATH'" (`is_screenshot`), which a
        // key, uosc's menu and a socket's command all write; the other lines (a score a file) leave
        // the window asleep
        let level = CString::new("info").expect("no NUL");
        // SAFETY: valid handle, a NUL-terminated level name
        unsafe { ffi::mpv_request_log_messages(handle.0, level.as_ptr()) };
        let events = {
            let h = Arc::clone(&handle);
            let flag = Arc::clone(&shutdown);
            let playing = Arc::clone(&started);
            let shape = Arc::clone(&aspect);
            let seek_count = Arc::clone(&seeks);
            let heard = Arc::clone(&mirror);
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name("blik-mpv-events".into())
                .spawn(move || loop {
                    // SAFETY: the only thread that waits on this handle
                    let ev = unsafe { &*ffi::mpv_wait_event(h.0, -1.0) };
                    if ev.event_id == ffi::EVENT_SHUTDOWN {
                        flag.store(true, Ordering::Release);
                        // T-415: a close waiting on the vo (`vo_first`) learns the core is gone
                        heard.nudge();
                        ctx.request_repaint();
                        return;
                    }
                    // the window wakes for every event, twice (egui's settle frame), except
                    // `time-pos` (each frame: the frame wakes it already) and a socket's
                    // properties (once, T-126's way)
                    let mut wake = Wake2::Twice;
                    match ev.event_id {
                        ffi::EVENT_START_FILE => {
                            playing.store(false, Ordering::Release);
                            heard.eof.store(false, Ordering::Release);
                            heard
                                .kind
                                .store(hdr::Kind::Unknown.code(), Ordering::Release);
                            // T-486: when, before the path's read below calls into the core
                            let now = crate::unix_ms_now();
                            heard.started_unix.store(now as u64, Ordering::Release);
                            // T-353: which file started; this thread may call into the core
                            heard.note_start(get(h.0, "path"));
                            if let Ok(mut at) = heard.started.lock() {
                                *at = Some(Instant::now());
                            }
                        }
                        ffi::EVENT_FILE_LOADED => {
                            heard.loads.fetch_add(1, Ordering::AcqRel);
                        }
                        ffi::EVENT_LOG_MESSAGE => {
                            // SAFETY: a LOG_MESSAGE event's data is an mpv_event_log_message whose
                            // NUL-terminated strings stay valid until the next mpv_wait_event
                            let (prefix, text) = unsafe {
                                let m = &*(ev.data as *const ffi::mpv_event_log_message);
                                (CStr::from_ptr(m.prefix), CStr::from_ptr(m.text))
                            };
                            if is_screenshot(&prefix.to_string_lossy(), &text.to_string_lossy()) {
                                heard.screenshots.fetch_add(1, Ordering::AcqRel);
                            } else {
                                wake = Wake2::No;
                            }
                        }
                        // a script's message to its own clients: nothing of blik's
                        ffi::EVENT_CLIENT_MESSAGE => wake = Wake2::No,
                        // T-526: sent once the new file's video is set up, before its first frame
                        ffi::EVENT_VIDEO_RECONFIG => {
                            let kind = hdr::Kind::of(get(h.0, "video-params/gamma").as_deref());
                            heard.kind.store(kind.code(), Ordering::Release);
                        }
                        ffi::EVENT_COMMAND_REPLY if ev.reply_userdata == HDR_ID => {
                            heard.hdr_done.fetch_add(1, Ordering::AcqRel);
                        }
                        ffi::EVENT_PLAYBACK_RESTART => {
                            playing.store(true, Ordering::Release);
                            heard.seeks_ended.fetch_add(1, Ordering::AcqRel);
                            heard.nudge();
                        }
                        ffi::EVENT_COMMAND_REPLY if ev.reply_userdata == CLOSE_ACK_ID => {
                            heard.close_ack.store(true, Ordering::Release);
                            heard.nudge();
                        }
                        ffi::EVENT_PROPERTY_CHANGE
                            if matches!(
                                ev.reply_userdata,
                                EOF_ID
                                    | PLAYLIST_POS_ID
                                    | PAUSE_ID
                                    | TIME_POS_ID
                                    | FULLSCREEN_ID
                                    | DURATION_ID
                                    | VOLUME_ID
                                    | MUTE_ID
                                    | DROPS_ID
                                    | VO_ID
                            ) =>
                        {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            // SAFETY: the format says what the data points at (NONE: unavailable)
                            unsafe { heard.store(ev.reply_userdata, prop) };
                            if matches!(ev.reply_userdata, TIME_POS_ID | DURATION_ID | DROPS_ID) {
                                wake = Wake2::No;
                            }
                        }
                        // the `i` overlay's values (T-211): the window reads them each frame it
                        // shows them, so none of them wakes it
                        ffi::EVENT_PROPERTY_CHANGE
                            if (INFO_BASE..INFO_BASE + INFO_PROPS.len() as u64)
                                .contains(&ev.reply_userdata) =>
                        {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            // a changed value is read again as mpv's OSD prints it; NONE means
                            // unavailable now (this thread may call into the core, D-243 is the
                            // window's)
                            let text = (prop.format != ffi::FORMAT_NONE && !prop.name.is_null())
                                .then(|| {
                                    // SAFETY: valid handle; the event's name is NUL-terminated
                                    // and valid until the next mpv_wait_event
                                    let c =
                                        unsafe { ffi::mpv_get_property_osd_string(h.0, prop.name) };
                                    (!c.is_null()).then(|| {
                                        // SAFETY: libmpv's NUL-terminated string, ours to free
                                        let t = unsafe { CStr::from_ptr(c) }
                                            .to_string_lossy()
                                            .into_owned();
                                        // SAFETY: allocated by libmpv for this call
                                        unsafe { ffi::mpv_free(c.cast()) };
                                        t
                                    })
                                })
                                .flatten()
                                .filter(|t| !t.is_empty());
                            heard.set_info((ev.reply_userdata - INFO_BASE) as usize, text);
                            wake = Wake2::No;
                        }
                        ffi::EVENT_PROPERTY_CHANGE if ev.reply_userdata >= OBSERVE_BASE => {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            let v = if prop.format == ffi::FORMAT_NODE && !prop.data.is_null() {
                                // SAFETY: a NODE's data points at an mpv_node, valid until the
                                // next mpv_wait_event
                                unsafe { node_json(&*(prop.data as *const ffi::Node)) }
                            } else {
                                serde_json::Value::Null
                            };
                            if let Ok(mut o) = heard.observed.lock() {
                                o.store(ev.reply_userdata, v);
                            }
                            wake = Wake2::Once;
                        }
                        ffi::EVENT_PROPERTY_CHANGE if ev.reply_userdata == ASPECT_ID => {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            let reported = (prop.format == ffi::FORMAT_DOUBLE_OBSERVE
                                && !prop.data.is_null())
                            // SAFETY: a DOUBLE's data points at a double
                            .then(|| unsafe { *(prop.data as *const f64) });
                            // the only writer: a load and a store on this thread never race
                            let held = f32::from_bits(shape.load(Ordering::Acquire));
                            shape.store(held_aspect(held, reported).to_bits(), Ordering::Release);
                        }
                        ffi::EVENT_PROPERTY_CHANGE if ev.reply_userdata == SEEKING_ID => {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            // SAFETY: a FLAG's data points at an int
                            let on = prop.format == ffi::FORMAT_FLAG_OBSERVE
                                && !prop.data.is_null()
                                && unsafe { *(prop.data as *const c_int) } != 0;
                            // T-192: the value before the count, so a reader that sees the count
                            // sees this value or a later one (`Video::seeking`)
                            heard.seeking.store(on, Ordering::Release);
                            if on {
                                seek_count.fetch_add(1, Ordering::AcqRel);
                            }
                        }
                        _ => {}
                    }
                    if ev.event_id != ffi::EVENT_NONE {
                        // a seek, a pause, the end: the OSC and the end-of-file check redraw
                        match wake {
                            Wake2::Twice => ctx.request_repaint(),
                            Wake2::Once => {
                                ctx.request_repaint_after(std::time::Duration::from_millis(1));
                            }
                            Wake2::No => {}
                        }
                    }
                })
                .map_err(|e| format!("libmpv: event thread: {e}"))?
        };
        let (calls, inbox) = std::sync::mpsc::channel::<Call>();
        let caller = {
            let h = Arc::clone(&handle);
            let m = Arc::clone(&mirror);
            let ask = ctx.clone();
            std::thread::Builder::new()
                .name("blik-mpv-calls".into())
                .spawn(move || {
                    // T-197, T-524: the keys that seek ahead or change the volume, from mpv's own bindings
                    // (its defaults and input.conf), read here once, off the window thread (D-243)
                    let bound = get_json(h.0, "input-bindings")
                        .map(|b| bound_keys(&b))
                        .unwrap_or_default();
                    if verbose {
                        println!("blik: video keys that seek ahead {}", bound.ahead.len());
                    }
                    #[expect(
                        let_underscore_drop,
                        reason = "set once per core: a second list keeps the first"
                    )]
                    let _ = m.bound.set(bound);
                    for call in inbox {
                        match call {
                            Call::Command(args) => {
                                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                                let r = command(h.0, &a);
                                if verbose && r < 0 {
                                    println!(
                                        "blik: video call {}: {}",
                                        a.first().copied().unwrap_or(""),
                                        err(r)
                                    );
                                }
                            }
                            Call::AddTrack(cmd, path) => {
                                if command(h.0, &[cmd, &path]) < 0 {
                                    if let Ok(mut r) = m.refused.lock() {
                                        *r = Some(path);
                                    }
                                }
                                // the window reads the refusal, or the new track, in a frame of its own
                                ask.request_repaint();
                            }
                            Call::Append { files, mode, epoch } => {
                                let t0 = std::time::Instant::now();
                                let (added, refused) =
                                    append_files(&m.list_epoch, epoch, &files, |f| {
                                        command(h.0, &["loadfile", f, mode])
                                    });
                                if verbose {
                                    println!(
                                        "blik: tile list appended {added} ({mode}) in {} ms{}{}",
                                        t0.elapsed().as_millis(),
                                        if refused > 0 {
                                            format!(", {refused} refused")
                                        } else {
                                            String::new()
                                        },
                                        if added + refused < files.len() {
                                            ", the rest dropped: a later list replaced it"
                                        } else {
                                            ""
                                        }
                                    );
                                }
                            }
                            Call::PlayAt(at) => {
                                std::thread::sleep(
                                    at.saturating_duration_since(std::time::Instant::now()),
                                );
                                command(h.0, &["set", "pause", "no"]);
                            }
                            Call::Observe(id, name) => {
                                if let Ok(n) = CString::new(name) {
                                    // SAFETY: valid handle, a NUL-terminated name
                                    unsafe {
                                        ffi::mpv_observe_property(
                                            h.0,
                                            id,
                                            n.as_ptr(),
                                            ffi::FORMAT_NODE,
                                        )
                                    };
                                }
                            }
                            #[cfg(feature = "ipc")]
                            Call::Ask(ask, answering) => answering.answer(ask.run(h.0)),
                        }
                    }
                })
                .map_err(|e| format!("libmpv: calls thread: {e}"))?
        };
        if verbose {
            // T-264: libmpv's log counts from the process's first mpv_create, `create_ms` here
            println!(
                "blik: video core up (config {}, hwdec interop auto, ao {ao}) \
                 create_ms={t_create} unix_ms={}",
                dir_s.as_deref().unwrap_or("none"),
                crate::unix_ms_now()
            );
        }
        Ok(Video {
            h: handle,
            idle_scripts,
            rc,
            gl: Arc::clone(&setup.gl),
            wake,
            target: None,
            shutdown,
            mouse_in: AtomicBool::new(false),
            volume_key: std::cell::Cell::new(None),
            last_key: std::cell::Cell::new(None),
            mouse_at: AtomicU64::new(0),
            events: Some(events),
            current: None,
            started,
            end_taken: false,
            replays: false,
            screenshots_seen: 0,
            pos: 0,
            near: None,
            inserted: None,
            adopt: None,
            aspect,
            seeks,
            mirror,
            pos_synced: false,
            calls: Some(calls),
            caller: Some(caller),
            verbose,
            render_note: RenderNote {
                logged: log.is_some(),
                ..RenderNote::default()
            },
            drawn: false,
            event_kind: match role {
                Role::Viewer | Role::Strip => "viewer",
                Role::Tile | Role::Cell => "tile",
            },
            first_frame: None,
            first_asked: None,
            redraw: false,
            had_frame: false,
            passes: 0,
            passes_seek: 0,
            ring: None,
            new_frame_drawn: false,
            video_drawn: false,
            close_began: None,
            close_answered: false,
            hdr: hdr::Switch::default(),
            sdr_opts,
        })
    }
}

/// A core between `mpv_initialize` and the end of `Video::new`: its profile, and its cleanup when a
/// later step fails.
struct Partial(Arc<Handle>);

impl Partial {
    /// `apply-profile NAME`, then load the scripts the profile appended (mpv loads scripts at start
    /// only), unless `scripts` is false (a tile, T-369). A profile whose `script-opts=` dropped
    /// blik's own entries (thumbfast's names, D-254; uosc's bar, D-369) gets this core's back first,
    /// unless it names them itself.
    pub(crate) fn apply_profile(
        &self,
        name: &str,
        own: &[String],
        scripts: bool,
        verbose: bool,
    ) -> Result<(), String> {
        let before = get(self.0 .0, "scripts").unwrap_or_default();
        let r = command(self.0 .0, &["apply-profile", name]);
        if r < 0 {
            return Err(format!("libmpv: profile {name}: {}", err(r)));
        }
        let opts = get(self.0 .0, "script-opts").unwrap_or_default();
        for kv in missing_opts(&opts, own) {
            command(self.0 .0, &["change-list", "script-opts", "append", kv]);
        }
        let after = get(self.0 .0, "scripts").unwrap_or_default();
        // a tile (T-369, D-394) loads none of them
        let load = if scripts {
            new_scripts(&before, &after)
        } else {
            Vec::new()
        };
        for path in load {
            let r = command(self.0 .0, &["load-script", path]);
            if verbose {
                println!("blik: video profile {name} script {path} {r}");
            }
        }
        Ok(())
    }

    /// On the closer thread (D-328), as a started core's close: a core stuck in libmpv during its
    /// start holds neither the window nor the exit.
    fn quit_and_destroy(&self) {
        let h = Arc::clone(&self.0);
        close_detached("being started", move || {
            // SAFETY: no event thread exists yet; the handle is destroyed once, after its start
            // failed, and the window no longer uses it
            unsafe { ffi::mpv_terminate_destroy(h.0) };
        });
    }
}

/// How many scripts mpv would load from the folder's `scripts/`: a .lua, .js or .so file, a folder with a
/// `main` one (T-504).
fn folder_scripts(dir: Option<&Path>) -> usize {
    let kind = |p: &Path| {
        let e = p.extension().and_then(|e| e.to_str());
        matches!(e, Some("lua" | "js" | "so")) && p.is_file()
    };
    let Some(Ok(list)) = dir.map(|d| std::fs::read_dir(d.join("scripts"))) else {
        return 0;
    };
    let mains = ["main.lua", "main.js", "main.so"];
    list.flatten()
        .map(|e| e.path())
        .filter(|p| kind(p) || mains.iter().any(|m| kind(&p.join(m))))
        .count()
}

/// The entries of mpv's `scripts` path list (`:` between entries) that `after` adds to `before`.
fn new_scripts<'a>(before: &str, after: &'a str) -> Vec<&'a str> {
    let had: Vec<&str> = before.split(':').filter(|x| !x.is_empty()).collect();
    after
        .split(':')
        .filter(|x| !x.is_empty() && !had.contains(x))
        .collect()
}

/// The log of the window's tile `n` (D-255): `PATH-tileN` beside the window's `--log-file=PATH`.
pub fn tile_log(path: &Path, n: usize) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(format!("-tile{n}"));
    PathBuf::from(s)
}

/// The libmpv cores this process has started with the mpv folder (D-254).
static CORES: AtomicUsize = AtomicUsize::new(0);

/// thumbfast's `socket` and `thumbnail` for core `n` (D-254). mpv runs one core per process, and
/// thumbfast names its helper's socket and its thumbnail file by the pid (it appends it to these),
/// which every core of a blik shares: without these the tiles' helpers wrote one file, and one
/// rewrote it under another core's `overlay-add` (the controller's SIGBUS, journal 0261).
fn thumbfast_names(n: usize) -> [String; 2] {
    [
        format!("thumbfast-socket=/tmp/thumbfast-blik{n}-"),
        format!("thumbfast-thumbnail=/tmp/thumbfast.out-blik{n}-"),
    ]
}

/// uosc's resting progress as a fill from the left (D-369, DESIGN 41): one bar with blik's picture
/// slideshow bar. uosc's own default is `line` (a 20 px segment riding the track).
const UOSC_BAR: &str = "uosc-timeline_style=bar";

/// Whether the mpv folder's `script-opts/uosc.conf` sets `key` (a `key=value` line, comments and
/// blanks skipped). A script-opts entry wins over that file in mpv, so blik's own entry would
/// overrule the user's style; with the key there, blik leaves it out (D-369). No folder, no file or
/// an unreadable one: not set.
fn uosc_conf_names(dir: Option<&Path>, key: &str) -> bool {
    let Some(text) =
        dir.and_then(|d| std::fs::read_to_string(d.join("script-opts").join("uosc.conf")).ok())
    else {
        return false;
    };
    text.lines().any(|line| {
        let line = line.trim();
        !line.starts_with('#') && line.split_once('=').is_some_and(|(k, _)| k.trim() == key)
    })
}

/// The `key=value` entries of `want` whose key mpv's `script-opts` (`have`, `key=value` between
/// commas) does not hold.
fn missing_opts<'a>(have: &str, want: &'a [String]) -> Vec<&'a str> {
    let keys: Vec<&str> = have
        .split(',')
        .filter_map(|kv| kv.split_once('=').map(|(k, _)| k))
        .collect();
    want.iter()
        .map(String::as_str)
        .filter(|kv| kv.split_once('=').is_some_and(|(k, _)| !keys.contains(&k)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::tests::pw_env;
    #[cfg(feature = "ipc")]
    use std::ffi::c_char;
    use std::sync::Mutex;

    #[test]
    fn hdr_takes_blik_s_curve_and_leaves_the_users() {
        assert_eq!(
            hdr_value("tone-mapping", "bt.2390", "hable", true),
            "bt.2390"
        );
        assert_eq!(
            hdr_value("tone-mapping", "bt.2390", "mobius", true),
            "mobius"
        );
        assert_eq!(hdr_value("target-trc", "pq", "auto", true), "pq");
        assert_eq!(hdr_value("target-trc", "pq", "srgb", false), "srgb");
    }

    #[test]
    fn pipewire_sockets_follow_the_clients_own_order() {
        let p = |s: &str| PathBuf::from(s);
        // the default name in XDG_RUNTIME_DIR, then the system dir
        assert_eq!(
            pipewire_sockets(pw_env(&[("XDG_RUNTIME_DIR", "/run/user/7")])),
            Some(vec![
                p("/run/user/7/pipewire-0"),
                p("/run/pipewire/pipewire-0")
            ])
        );
        // PIPEWIRE_RUNTIME_DIR first; an empty PIPEWIRE_REMOTE is the default name
        assert_eq!(
            pipewire_sockets(pw_env(&[
                ("PIPEWIRE_REMOTE", ""),
                ("PIPEWIRE_RUNTIME_DIR", "/pw"),
                ("XDG_RUNTIME_DIR", "/run/user/7"),
            ])),
            Some(vec![p("/pw/pipewire-0"), p("/run/pipewire/pipewire-0")])
        );
        // a set but empty dir counts, as getenv's: "%s/%s" gives "/NAME"
        assert_eq!(
            pipewire_sockets(pw_env(&[
                ("PIPEWIRE_RUNTIME_DIR", ""),
                ("XDG_RUNTIME_DIR", "/x")
            ])),
            Some(vec![p("/pipewire-0"), p("/run/pipewire/pipewire-0")])
        );
        // USERPROFILE last; no dir at all: the system dir alone
        assert_eq!(
            pipewire_sockets(pw_env(&[
                ("USERPROFILE", "/u"),
                ("PIPEWIRE_REMOTE", "other")
            ])),
            Some(vec![p("/u/other"), p("/run/pipewire/other")])
        );
        assert_eq!(
            pipewire_sockets(pw_env(&[])),
            Some(vec![p("/run/pipewire/pipewire-0")])
        );
        // a path is itself; an abstract name or a JSON list: blik cannot tell
        assert_eq!(
            pipewire_sockets(pw_env(&[
                ("PIPEWIRE_REMOTE", "/s/pw"),
                ("XDG_RUNTIME_DIR", "/x")
            ])),
            Some(vec![p("/s/pw")])
        );
        assert_eq!(
            pipewire_sockets(pw_env(&[("PIPEWIRE_REMOTE", "@pw")])),
            None
        );
        assert_eq!(
            pipewire_sockets(pw_env(&[("PIPEWIRE_REMOTE", "[\"a\", \"b\"]")])),
            None
        );
    }

    #[test]
    fn a_socket_answers_only_while_a_server_listens_on_it() {
        let dir = std::env::temp_dir().join(format!("blik-t318-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("pipewire-0");
        if sock.exists() {
            // an earlier run of this test that panicked midway
            std::fs::remove_file(&sock).unwrap();
        }
        let absent = vec![dir.join("none"), sock.clone()];
        assert!(!any_answers(&absent), "no socket file: no server");
        let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
        assert!(any_answers(&absent), "a listening socket answers");
        drop(listener);
        // the file stays after its server is gone (a crashed server's): it no longer answers
        assert!(sock.exists());
        assert!(!any_answers(&absent), "a stale socket file: no server");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_audio_list_without_pipewire_keeps_mpvs_order_and_brings_nothing_back() {
        let names: Vec<&str> = AO_WITHOUT_PIPEWIRE.split(',').collect();
        assert!(!names.contains(&"pipewire"));
        // D-329: one instance per process (openal), an unlocked global init (sdl)
        assert!(!names.contains(&"openal") && !names.contains(&"sdl"));
        // no trailing comma: mpv would add the drivers not named, pipewire among them
        assert!(names.iter().all(|n| !n.is_empty()));
        assert_eq!(names, ["pulse", "alsa", "oss", "jack", "sndio"]);
    }

    /// T-267: a close's wait between frames ends at the next nudge (an update, the vo's change), a
    /// nudge it would have missed included, and at its deadline without one.
    #[test]
    fn a_close_wait_ends_at_a_nudge_or_its_deadline() {
        let m = Arc::new(Mirror::new());
        // a nudge between the count's read and the wait: no wait at all
        let seen = m.nudge_count();
        m.nudge();
        let t0 = Instant::now();
        m.wait_nudge(seen, t0 + std::time::Duration::from_secs(5));
        assert!(t0.elapsed() < std::time::Duration::from_secs(1));
        // a nudge from another thread during the wait ends it
        let seen = m.nudge_count();
        let other = Arc::clone(&m);
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let h = std::thread::spawn(move || {
            rx.recv().unwrap();
            other.nudge();
        });
        let t0 = Instant::now();
        tx.send(()).unwrap();
        m.wait_nudge(seen, t0 + std::time::Duration::from_secs(5));
        assert!(t0.elapsed() < std::time::Duration::from_secs(1));
        h.join().unwrap();
        // none: the deadline
        let seen = m.nudge_count();
        let t0 = Instant::now();
        m.wait_nudge(seen, t0 + std::time::Duration::from_millis(30));
        assert!(t0.elapsed() >= std::time::Duration::from_millis(30));
    }

    /// T-270: a list's files after its first, appended off the window thread.
    #[test]
    fn a_lists_files_append_in_order_only_while_it_is_the_current_list() {
        // T-270: the calls thread appends list 3's files while list 3 is the current one
        let current = Mutex::new(3);
        let files: Vec<String> = ["b", "c", "d"].map(String::from).to_vec();
        let mut seen = Vec::new();
        let got = append_files(&current, 3, &files, |f| {
            seen.push(f.to_owned());
            if f == "c" {
                -4
            } else {
                0
            }
        });
        assert_eq!(got, (2, 1), "c refused, b and d added");
        assert_eq!(seen, files, "in the list's order");
        // a later load_list took number 4 before its replace: list 3's files still queued are dropped
        *current.lock().unwrap() = 4;
        let mut late = 0;
        assert_eq!(
            append_files(&current, 3, &files, |_| {
                late += 1;
                0
            }),
            (0, 0)
        );
        assert_eq!(late, 0, "nothing of the replaced list reaches mpv");
    }

    /// D-255: the window's tiles log beside its own path.
    #[test]
    fn tile_logs_sit_beside_the_window_log() {
        assert_eq!(
            tile_log(Path::new("/l/blik.log"), 3),
            PathBuf::from("/l/blik.log-tile3")
        );
    }

    /// D-254: each core its own thumbfast names; a profile that names a key keeps its own value.
    #[test]
    fn thumbfast_names_differ_per_core_and_yield_to_the_profile() {
        let (a, b) = (thumbfast_names(1), thumbfast_names(2));
        assert_ne!(a, b);
        assert_eq!(a[0], "thumbfast-socket=/tmp/thumbfast-blik1-");
        assert_eq!(a[1], "thumbfast-thumbnail=/tmp/thumbfast.out-blik1-");
        // the profile's `script-opts=` dropped both: both come back
        assert_eq!(
            missing_opts("osc-layout=box", &a),
            vec![a[0].as_str(), a[1].as_str()]
        );
        assert_eq!(missing_opts("", &a).len(), 2);
        // still there, or the profile names the socket itself: only the rest
        assert!(missing_opts(&a.join(","), &a).is_empty());
        assert_eq!(
            missing_opts("x=1,thumbfast-socket=/run/mine", &a),
            vec![a[1].as_str()]
        );
        // a key that merely starts the same is another key
        assert_eq!(missing_opts("thumbfast-socket2=x", &a).len(), 2);
    }

    /// D-369: blik's uosc bar stays out when the folder's uosc.conf picks a style itself.
    #[test]
    fn uosc_conf_names_reads_the_folders_uosc_conf() {
        let d = std::env::temp_dir().join(format!("blik-uosc-conf-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&d));
        // no folder, or a folder without the file: not set, blik's bar goes in
        assert!(!uosc_conf_names(None, "timeline_style"));
        assert!(!uosc_conf_names(Some(&d), "timeline_style"));
        std::fs::create_dir_all(d.join("script-opts")).unwrap();
        let conf = d.join("script-opts").join("uosc.conf");
        std::fs::write(&conf, "# timeline_style=line\nprogress=always\n").unwrap();
        assert!(
            !uosc_conf_names(Some(&d), "timeline_style"),
            "a comment sets nothing"
        );
        assert!(uosc_conf_names(Some(&d), "progress"));
        std::fs::write(&conf, "timeline_size=40\n  timeline_style = line\n").unwrap();
        assert!(uosc_conf_names(Some(&d), "timeline_style"));
        // a key that merely starts the same is another key
        assert!(!uosc_conf_names(Some(&d), "timeline"));
        drop(std::fs::remove_dir_all(&d));
        // the entry blik adds, kept by a profile's `script-opts=` as thumbfast's are
        let own = vec![UOSC_BAR.to_string()];
        assert_eq!(missing_opts("osc-layout=box", &own), vec![UOSC_BAR]);
        assert!(missing_opts("uosc-timeline_style=line", &own).is_empty());
    }

    #[test]
    fn a_profile_loads_only_the_scripts_it_added() {
        assert_eq!(
            new_scripts("", "/a/x.lua:/b/uosc"),
            vec!["/a/x.lua", "/b/uosc"]
        );
        assert_eq!(new_scripts("/a/x.lua", "/a/x.lua:/b/uosc"), vec!["/b/uosc"]);
        assert!(new_scripts("/a/x.lua", "/a/x.lua").is_empty());
    }

    #[test]
    fn the_folders_scripts_are_counted_as_mpv_loads_them() {
        assert_eq!(folder_scripts(None), 0);
        let dir = std::env::temp_dir().join(format!("blik-scripts-{}", std::process::id()));
        assert_eq!(folder_scripts(Some(&dir)), 0, "no folder");
        let s = dir.join("scripts");
        std::fs::create_dir_all(s.join("uosc")).unwrap();
        std::fs::create_dir_all(s.join("notes")).unwrap();
        for f in [
            "a.lua",
            "b.js",
            "readme.txt",
            "uosc/main.lua",
            "notes/x.lua",
        ] {
            std::fs::write(s.join(f), "").unwrap();
        }
        assert_eq!(folder_scripts(Some(&dir)), 3, "a.lua, b.js, uosc");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn blik_mpv_folder_sits_under_its_config() {
        let d = MpvConfig::default_dir().expect("HOME or XDG_CONFIG_HOME in tests");
        assert!(d.ends_with("blik/mpv"), "{}", d.display());
    }

    #[cfg(feature = "ipc")]
    #[test]
    fn nodes_come_back_in_mpv_ipc_json() {
        // a hand-built node, the shape of track-list: [{"id": 1, "title": "2001", "default": true,
        // "fps": 59.94}] (a title of digits stays a string)
        let mut keys: Vec<CString> = ["id", "title", "default", "fps"]
            .iter()
            .map(|k| CString::new(*k).unwrap())
            .collect();
        let title = CString::new("2001").unwrap();
        let mut values = [
            ffi::Node {
                u: ffi::NodeU { int64: 1 },
                format: ffi::FORMAT_INT64,
            },
            ffi::Node {
                u: ffi::NodeU {
                    string: title.as_ptr().cast_mut(),
                },
                format: ffi::FORMAT_STRING,
            },
            ffi::Node {
                u: ffi::NodeU { flag: 1 },
                format: ffi::FORMAT_FLAG,
            },
            ffi::Node {
                u: ffi::NodeU { double: 59.94 },
                format: ffi::FORMAT_DOUBLE,
            },
        ];
        let mut key_ptrs: Vec<*mut c_char> =
            keys.iter_mut().map(|k| k.as_ptr().cast_mut()).collect();
        let mut map = ffi::NodeList {
            num: 4,
            values: values.as_mut_ptr(),
            keys: key_ptrs.as_mut_ptr(),
        };
        let mut items = [ffi::Node {
            u: ffi::NodeU { list: &mut map },
            format: ffi::FORMAT_NODE_MAP,
        }];
        let mut array = ffi::NodeList {
            num: 1,
            values: items.as_mut_ptr(),
            keys: std::ptr::null_mut(),
        };
        let top = ffi::Node {
            u: ffi::NodeU { list: &mut array },
            format: ffi::FORMAT_NODE_ARRAY,
        };
        // SAFETY: every pointer above lives to the end of the test
        let v = unsafe { node_json(&top) };
        assert_eq!(
            v,
            serde_json::json!([{"id": 1, "title": "2001", "default": true, "fps": 59.94}])
        );
    }
}
