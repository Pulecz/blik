//! How a player starts: its options, the scripts of the user's profile, which sound output is there.

use super::calls::{command, get};
use super::close::close_detached;
use super::mirror::{
    Mirror, ASPECT_ID, DROPS_ID, DURATION_ID, EOF_ID, FULLSCREEN_ID, INFO_BASE, INFO_PROPS,
    MUTE_ID, PAUSE_ID, PLAYLIST_POS_ID, SEEKING_ID, TIME_POS_ID, VOLUME_ID, VO_ID,
};
use super::render::{get_proc, on_update, standard_state, ProcFn, RenderNote};
use super::threads::{call_later, Heard};
use super::{err, ffi, hdr, GlSetup, Handle, Video, Wake};
use blik_core::source::{Logins, ServerFields};
use eframe::egui;
use std::ffi::{c_void, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};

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
#[cfg(unix)]
fn pipewire_down() -> bool {
    static DOWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DOWN.get_or_init(|| {
        // macOS has no PipeWire to be down, and its sound output is not in the list
        !cfg!(target_os = "macos")
            && pipewire_sockets(|k| std::env::var_os(k)).is_some_and(|s| !any_answers(&s))
    })
}

/// Windows has no PipeWire.
#[cfg(windows)]
fn pipewire_down() -> bool {
    false
}

/// Whether a server accepts a connection on one of `socks` (the connection is closed at once).
#[cfg(unix)]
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
#[cfg(unix)]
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
    /// blik's own mpv folder: `$XDG_CONFIG_HOME/blik/mpv` (else ~/.config/blik/mpv); on Windows `mpv` beside
    /// its config.toml.
    pub fn default_dir() -> Option<PathBuf> {
        if cfg!(windows) {
            return blik_core::config::config_dir().map(|d| d.join("mpv"));
        }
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
#[cfg(not(target_os = "macos"))]
pub(crate) const HDR_OPTS: [(&str, &str); 3] = [
    ("tone-mapping", "bt.2390"),
    ("target-prim", "bt.2020"),
    ("target-trc", "pq"),
];
/// On macOS also what ties mpv to the screen's refresh signal, which draws the video there (`layer_mac`); the layer names
/// the screen's own rate.
/// shortcut: what is brighter than the screen can show is cut, `target-peak` from the screen's headroom if that is missed
#[cfg(target_os = "macos")]
pub(crate) const HDR_OPTS: [(&str, &str); 6] = [
    ("video-sync", "display-resample"), // the first: `Video::tie_to_screen`
    ("video-timing-offset", "0"),
    ("override-display-fps", "60"),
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
        fields: &ServerFields,
        verbose: bool,
    ) -> Result<Video, String> {
        ffi::load()?;
        let t_create = crate::unix_ms_now();
        let dir = cfg.dir.clone().or_else(MpvConfig::default_dir);
        let Core { partial, own, ao } = Core::start(
            dir.as_deref(),
            role,
            setup.by_processor,
            log,
            fields,
            verbose,
        )?;
        let handle = Arc::clone(&partial.0);
        if let Some(p) = cfg.profile.as_deref() {
            if let Err(e) = partial.apply_profile(p, &own, !role.is_bare(), verbose) {
                partial.quit_and_destroy();
                return Err(e);
            }
        }
        // T-526: what an HDR switch puts back
        let sdr_opts = HDR_OPTS.map(|(k, _)| get(handle.0, k).unwrap_or_else(|| "auto".into()));
        let idle_scripts = role_settings(&handle, role, dir.as_deref(), verbose);
        let rc = match renderer(setup, handle.0) {
            Ok(rc) => rc,
            Err(e) => {
                partial.quit_and_destroy();
                return Err(e);
            }
        };
        // T-192: the values the window thread reads every frame, heard here (`Mirror`)
        let mirror = Arc::new(Mirror::new());
        *mirror.logins.lock().unwrap_or_else(PoisonError::into_inner) = Logins::new(fields.clone());
        *mirror.held.lock().unwrap_or_else(PoisonError::into_inner) = fields.clone();
        // only a tile's core may get a login (`before_opening`); after mpv's own scripts, which may name another address
        if role == Role::Tile {
            // SAFETY: valid handle, a NUL-terminated name
            let r = unsafe { ffi::mpv_hook_add(handle.0, 0, c"on_load".as_ptr(), 100) };
            if r < 0 {
                partial.quit_and_destroy();
                return Err(format!("libmpv: on_load: {}", err(r)));
            }
        }
        let wake: &'static Wake = Box::leak(Box::new(Wake {
            pending: AtomicBool::new(false),
            #[cfg(target_os = "macos")]
            layer: AtomicBool::new(false),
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
        let aspect = Arc::new(AtomicU32::new(0));
        let seeks = Arc::new(AtomicU64::new(0));
        watch(handle.0);
        let events = Heard {
            h: Arc::clone(&handle),
            ctx: ctx.clone(),
            mirror: Arc::clone(&mirror),
            shutdown: Arc::clone(&shutdown),
            started: Arc::clone(&started),
            aspect: Arc::clone(&aspect),
            seeks: Arc::clone(&seeks),
            antiring: std::cell::Cell::new(super::threads::rings(&handle)),
        }
        .listen()?;
        let (calls, caller) = call_later(
            Arc::clone(&handle),
            Arc::clone(&mirror),
            ctx.clone(),
            verbose,
        )?;
        if verbose {
            // T-264: libmpv's log counts from the process's first mpv_create, `create_ms` here
            println!(
                "blik: video core up (config {}, hwdec interop auto, ao {ao}) \
                 create_ms={t_create} unix_ms={}",
                dir.as_deref()
                    .map_or("none".into(), |d| d.to_string_lossy()),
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
            entry: None,
            started,
            end_taken: false,
            replays: false,
            screenshots_seen: 0,
            pos: 0,
            near: None,
            inserted: None,
            adopt: None,
            refusal: None,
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
            #[cfg(target_os = "macos")]
            layer: None,
            #[cfg(target_os = "macos")]
            layer_failed: false,
            #[cfg(target_os = "macos")]
            hidden: false,
            #[cfg(target_os = "macos")]
            area: egui::Rect::ZERO,
        })
    }
}

impl Role {
    /// A tile of the wall or a video with blik's own strip: no osc and no scripts of mpv's.
    fn is_bare(self) -> bool {
        matches!(self, Role::Tile | Role::Strip)
    }
}

/// What mpv's `fast` profile sets for scaling (its HDR part is left out), option by option, so that a change of
/// the profile in a newer mpv changes nothing here.
const FAST_SCALING: [(&str, &str); 6] = [
    ("scale", "bilinear"),
    ("dscale", "bilinear"),
    ("dither", "no"),
    ("correct-downscaling", "no"),
    ("linear-downscaling", "no"),
    ("sigmoid-upscaling", "no"),
];

/// A core that libmpv has just initialized with its options and its config.
struct Core {
    partial: Partial,
    /// blik's own `script-opts`, put back when a profile drops them.
    own: Vec<String>,
    /// The sound outputs, for the log line.
    ao: &'static str,
}

impl Core {
    fn start(
        dir: Option<&Path>,
        role: Role,
        by_processor: bool,
        log: Option<&Path>,
        fields: &ServerFields,
        verbose: bool,
    ) -> Result<Core, String> {
        // SAFETY: plain constructor; null on failure
        let h = unsafe { ffi::mpv_create() };
        if h.is_null() {
            return Err("libmpv: mpv_create failed".into());
        }
        let dir_s = dir.map(|d| d.to_string_lossy().into_owned());
        // "always": the end holds even with blik's neighbours after it in the playlist (T-129);
        // D-184's end rule decides what comes next. A tile is an mpv: its playlist plays through and
        // the last file holds (T-161, D-226).
        let keep_open = match role {
            Role::Viewer | Role::Strip => "always",
            Role::Tile | Role::Cell => "yes",
        };
        let bare = role.is_bare();
        let mut opts: Vec<(&str, &str)> = vec![
            ("vo", "libmpv"),
            ("hwdec", "auto-safe"),
            // auditer 3f382f61 (D-448): a file that is a list in disguise is not followed; `loadfile`
            // says so for the ones blik looked into. Before the config: an mpv.conf's own line wins
            ("access-references", "no"),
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
        // T-562 (D-461): what mpv's own `fast` profile sets for scaling; before the config, so an mpv.conf wins
        if by_processor {
            opts.extend(FAST_SCALING);
            if verbose {
                println!("blik: video scaled the fast way, OpenGL is drawn by the processor");
            }
        }
        if let Some(d) = dir_s.as_deref() {
            opts.push(("config-dir", d));
            opts.push(("config", "yes"));
        }
        // D-254: thumbfast's names of its own for this core, before the scripts start (a config's own
        // `script-opts-append` of either key wins over these); D-369: uosc's resting bar a fill, as
        // blik's picture bar, unless the folder's uosc.conf picks its own style
        let mut own: Vec<String> =
            thumbfast_names(CORES.fetch_add(1, Ordering::Relaxed) + 1).into();
        if !uosc_conf_names(dir, "timeline_style") {
            own.push(UOSC_BAR.to_string());
        }
        let own_opts = own.join(",");
        opts.push(("script-opts", own_opts.as_str()));
        // D-255: mpv opens (and truncates) it in mpv_initialize, at least at -v -v; the args are UTF-8
        let log_s = log
            .filter(|p| {
                let made = blik_core::os::private_log(p);
                made.map_err(|e| eprintln!("blik: no video log: {e}"))
                    .is_ok()
            })
            .map(|p| p.to_string_lossy().into_owned());
        // before the start: libmpv writes no option that is set now into its log, and every later one (T-571)
        let fields = fields.as_word();
        if !fields.is_empty() {
            opts.push(("http-header-fields", &fields));
        }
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
                let v = if k == "http-header-fields" { "..." } else { v };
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
        Ok(Core {
            partial: Partial(Arc::new(Handle(h))),
            own,
            ao,
        })
    }
}

/// What a role sets after the config and the profile, so that neither can undo it. Gives the number of
/// mpv scripts that a video with blik's strip leaves out.
fn role_settings(handle: &Handle, role: Role, dir: Option<&Path>, verbose: bool) -> usize {
    // T-504: what the folder and the profile would have loaded
    let idle_scripts = if role == Role::Strip {
        let named = get(handle.0, "scripts").unwrap_or_default();
        let n = new_scripts("", &named).len() + folder_scripts(dir);
        if verbose && n > 0 {
            println!("blik: video strip leaves {n} mpv scripts out");
        }
        n
    } else {
        0
    };
    // T-369 (D-394): no osc on a tile whatever its mpv.conf or profile set (mpv loads and
    // unloads its own osc as the option changes)
    if role.is_bare() {
        command(handle.0, &["set", "osc", "no"]);
    }
    // T-495, T-524: a seek or a volume by key shows on blik's strip, not on a second bar of mpv's
    if role == Role::Strip {
        command(handle.0, &["set", "osd-bar", "no"]);
    }
    idle_scripts
}

/// The renderer, on eframe's OpenGL context.
fn renderer(
    setup: &GlSetup,
    h: *mut ffi::mpv_handle,
) -> Result<*mut ffi::mpv_render_context, String> {
    let gpa: ProcFn<'_> = &*setup.get_proc_address;
    let mut init = ffi::mpv_opengl_init_params {
        get_proc_address: Some(get_proc),
        get_proc_address_ctx: (&gpa as *const ProcFn<'_>) as *mut c_void,
    };
    let api = CString::new("opengl").unwrap();
    let mut params = vec![
        ffi::mpv_render_param {
            type_: ffi::PARAM_API_TYPE,
            data: api.as_ptr() as *mut c_void,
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
    if let Some(wl) = setup.wl_display {
        // before the closing PARAM_INVALID
        params.insert(
            1,
            ffi::mpv_render_param {
                type_: ffi::PARAM_WL_DISPLAY,
                data: wl as *mut c_void,
            },
        );
    }
    let mut rc: *mut ffi::mpv_render_context = std::ptr::null_mut();
    standard_state(&setup.gl);
    // SAFETY: valid handle and params; `gpa` outlives the call (libmpv loads its GL functions here)
    let r = unsafe { ffi::mpv_render_context_create(&mut rc, h, params.as_mut_ptr()) };
    if r < 0 {
        return Err(format!("libmpv: OpenGL renderer: {}", err(r)));
    }
    Ok(rc)
}

/// Ask the core to say when one of these changes: the event thread hears it (`Heard::property`).
fn watch(h: *mut ffi::mpv_handle) {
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
        let rc = unsafe { ffi::mpv_observe_property(h, id, name.as_ptr(), format) };
        if rc < 0 {
            eprintln!("blik: libmpv refused to watch `{prop}`: {}", err(rc));
        }
    }
    // the tiles' layout takes each video's own shape (T-161): read on the event thread, never by
    // a blocking get on the window thread
    let name = CString::new("video-params/aspect").expect("no NUL");
    // SAFETY: valid handle, a NUL-terminated name
    unsafe { ffi::mpv_observe_property(h, ASPECT_ID, name.as_ptr(), ffi::FORMAT_DOUBLE_OBSERVE) };
    // a seek that starts and ends between two socket polls still reaches a controller (T-188)
    let name = CString::new("seeking").expect("no NUL");
    // SAFETY: valid handle, a NUL-terminated name
    unsafe { ffi::mpv_observe_property(h, SEEKING_ID, name.as_ptr(), ffi::FORMAT_FLAG_OBSERVE) };
    // T-409 (D-387): mpv's info lines, for its "Screenshot: 'PATH'" (`is_screenshot`), which a
    // key, uosc's menu and a socket's command all write; the other lines (a score a file) leave
    // the window asleep
    let level = CString::new("info").expect("no NUL");
    // SAFETY: valid handle, a NUL-terminated level name
    unsafe { ffi::mpv_request_log_messages(h, level.as_ptr()) };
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
/// rewrote it under another core's `overlay-add` (the controller's SIGBUS, journal 0261). They stand in blik's own folder
/// of the session: in `/tmp` anybody could make one of these names first (T-570). Without that folder there are no previews
/// (T-580): the names lie where no file can be made.
fn thumbfast_names(n: usize) -> [String; 2] {
    thumbfast_in(blik_core::os::run_dir(), n)
}

fn thumbfast_in(own: std::io::Result<PathBuf>, n: usize) -> [String; 2] {
    // a comma or a quote would end the entry in mpv's list
    let fits = |d: &String| !d.contains([',', '"', '%']);
    let dir = own.and_then(|d| {
        let d = d.to_string_lossy().into_owned();
        let odd = || std::io::Error::other(format!("mpv cannot take the folder {d}"));
        Some(d.clone()).filter(fits).ok_or_else(odd)
    });
    let dir = dir.unwrap_or_else(|e| {
        eprintln!("blik: no previews over the seek bar: {e}");
        if cfg!(windows) { "NUL" } else { "/dev/null" }.to_string()
    });
    // on Windows the socket is a pipe, which has no folder
    let pipe = if cfg!(windows) {
        ""
    } else {
        &format!("{dir}/")
    };
    [
        format!("thumbfast-socket={pipe}thumbfast-blik{n}-"),
        format!("thumbfast-thumbnail={dir}/thumbfast.out-blik{n}-"),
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
        dir.and_then(|d| blik_core::os::read_text(&d.join("script-opts").join("uosc.conf")).ok())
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
    use crate::video::calls::append_files;
    #[cfg(feature = "ipc")]
    use crate::video::calls::node_json;
    use crate::video::tests::pw_env;
    #[cfg(feature = "ipc")]
    use std::ffi::c_char;
    use std::sync::Mutex;
    use std::time::Instant;

    /// T-562: the names Mesa and Google give their software renderers, and three cards that are none.
    #[test]
    fn the_processor_as_renderer_is_known_by_name() {
        for name in [
            "llvmpipe (LLVM 22.1.2, 256 bits)",
            "softpipe",
            "virgl (LLVMPIPE (LLVM 19.1.7, 256 bits))",
            "Google SwiftShader",
            "Software Rasterizer",
        ] {
            assert!(crate::video::by_processor(name), "{name}");
        }
        for name in [
            "AMD Radeon RX 6700 XT (radeonsi, navi22, LLVM 22.1.2, DRM 3.61)",
            "NVIDIA GeForce RTX 5090/PCIe/SSE2",
            "Mesa Intel(R) Arc(tm) Graphics (MTL)",
        ] {
            assert!(!crate::video::by_processor(name), "{name}");
        }
    }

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
        m.wait_nudge(seen, t0 + std::time::Duration::from_secs(120));
        assert!(t0.elapsed() < std::time::Duration::from_secs(60));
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
        m.wait_nudge(seen, t0 + std::time::Duration::from_secs(120));
        assert!(t0.elapsed() < std::time::Duration::from_secs(60));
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
        let files = ["b", "c", "d"].map(std::ffi::OsString::from).to_vec();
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
        assert!(a[0].starts_with("thumbfast-socket=") && a[0].ends_with("thumbfast-blik1-"));
        assert!(a[1].ends_with("/thumbfast.out-blik1-"));
        // auditer 9e873b33, 829c21d2 (T-580): where others can write there is no preview
        for own in [Err(std::io::Error::other("no")), Ok("/run/a,b".into())] {
            for name in thumbfast_in(own, 1) {
                let (_, file) = name.split_once('=').unwrap();
                assert!(cfg!(windows) || file.starts_with("/dev/null/"), "{name}");
            }
        }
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
