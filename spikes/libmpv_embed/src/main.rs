//! Spike S22 (T-104, D-164): libmpv inside an egui window, by three bridges. Spike code, never promoted
//! (CLAUDE.md SPIKE GATE).
//!
//! usage: blik-libmpv-spike --bridge sw|glow|dmabuf --ipc SOCKET [--hwdec vaapi] FILE
//!
//! The spike embeds libmpv and draws its frames; everything it is measured on goes through mpv's own
//! JSON IPC (`input-ipc-server`), the same way run.py drives a standalone mpv, so both get the same
//! timeline. It prints `spike: event <name> <ms>` for mpv's events and, at exit, `spike: stats ...`
//! (frames rendered, the first render, the time each render call took).

mod dmabuf;
mod ffi;
mod glbridge;
mod sw;

use eframe::egui;
use std::ffi::{c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The libmpv core. Its client functions are thread-safe (client.h); the handle lives until exit.
pub struct Mpv {
    pub h: *mut ffi::mpv_handle,
}
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

impl Mpv {
    fn new(opts: &[(&str, &str)]) -> Result<Mpv, String> {
        let h = unsafe { ffi::mpv_create() };
        if h.is_null() {
            return Err("mpv_create failed".into());
        }
        for (k, v) in opts {
            let (k, v) = (CString::new(*k).unwrap(), CString::new(*v).unwrap());
            let r = unsafe { ffi::mpv_set_option_string(h, k.as_ptr(), v.as_ptr()) };
            if r < 0 {
                return Err(format!("option {k:?}={v:?}: {}", err(r)));
            }
        }
        let r = unsafe { ffi::mpv_initialize(h) };
        if r < 0 {
            return Err(format!("mpv_initialize: {}", err(r)));
        }
        Ok(Mpv { h })
    }

    pub fn command(&self, args: &[&str]) -> i32 {
        let owned: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
        let mut ptrs: Vec<*const std::ffi::c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        unsafe { ffi::mpv_command(self.h, ptrs.as_mut_ptr()) }
    }

    pub fn get(&self, name: &str) -> Option<String> {
        let n = CString::new(name).unwrap();
        let p = unsafe { ffi::mpv_get_property_string(self.h, n.as_ptr()) };
        if p.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        unsafe { ffi::mpv_free(p.cast()) };
        Some(s)
    }
}

pub fn err(code: i32) -> String {
    unsafe { CStr::from_ptr(ffi::mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned()
}

/// What the render side counts; printed at exit.
pub struct Stats {
    pub t0: Instant,
    pub renders: AtomicU64,
    pub render_us_sum: AtomicU64,
    pub render_us_max: AtomicU64,
    pub first_render_us: AtomicU64,
}

impl Stats {
    pub fn note_render(&self, started: Instant) {
        let us = started.elapsed().as_micros() as u64;
        self.renders.fetch_add(1, Ordering::Relaxed);
        self.render_us_sum.fetch_add(us, Ordering::Relaxed);
        self.render_us_max.fetch_max(us, Ordering::Relaxed);
        let at = self.t0.elapsed().as_micros() as u64;
        if self
            .first_render_us
            .compare_exchange(u64::MAX, at, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            println!("spike: first-render {:.1}", at as f64 / 1000.0);
        }
    }

    pub fn print(&self) {
        let n = self.renders.load(Ordering::Relaxed);
        println!(
            "spike: stats renders {n} first_render_ms {:.1} render_ms_mean {:.3} render_ms_max {:.3}",
            self.first_render_us.load(Ordering::Relaxed) as f64 / 1000.0,
            self.render_us_sum.load(Ordering::Relaxed) as f64 / 1000.0 / n.max(1) as f64,
            self.render_us_max.load(Ordering::Relaxed) as f64 / 1000.0
        );
    }
}

/// Set by libmpv's update callback (which may not call mpv itself): a new frame or redraw may be due.
pub struct Wake {
    pub pending: AtomicBool,
    pub ctx: egui::Context,
    pub cond: std::sync::Condvar,
    pub lock: std::sync::Mutex<()>,
}

/// # Safety
/// `ctx` is the `Wake` registered with `mpv_render_context_set_update_callback`, alive for the process.
pub unsafe extern "C" fn on_update(ctx: *mut c_void) {
    let w = unsafe { &*(ctx as *const Wake) };
    w.pending.store(true, Ordering::Release);
    w.cond.notify_all();
    w.ctx.request_repaint();
}

/// mpv's events, stamped, until it shuts down (the IPC `quit`), which closes the window.
pub fn event_thread(mpv: Arc<Mpv>, stats: Arc<Stats>, ctx: egui::Context) {
    let mut hwdec_said = false;
    std::thread::spawn(move || loop {
        let ev = unsafe { &*ffi::mpv_wait_event(mpv.h, 1.0) };
        let ms = stats.t0.elapsed().as_secs_f64() * 1000.0;
        let name = match ev.event_id {
            ffi::EVENT_FILE_LOADED => "file-loaded",
            ffi::EVENT_VIDEO_RECONFIG => "video-reconfig",
            ffi::EVENT_PLAYBACK_RESTART => {
                if !hwdec_said {
                    hwdec_said = true;
                    println!(
                        "spike: hwdec {}",
                        mpv.get("hwdec-current").unwrap_or_default()
                    );
                }
                "playback-restart"
            }
            ffi::EVENT_END_FILE => "end-file",
            ffi::EVENT_SHUTDOWN => {
                println!("spike: event shutdown {ms:.1}");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx.request_repaint();
                return;
            }
            _ => continue,
        };
        println!("spike: event {name} {ms:.1}");
    });
}

/// mpv's default keys, for trying the spike by hand (H-74): Space pause, Left / Right seek 5 s,
/// Down / Up seek 60 s, m mute, 9 / 0 volume down / up, q quit.
pub fn keys(ctx: &egui::Context, mpv: &Mpv) {
    use egui::Key;
    let map: [(Key, &[&str]); 9] = [
        (Key::Space, &["cycle", "pause"]),
        (Key::ArrowLeft, &["seek", "-5"]),
        (Key::ArrowRight, &["seek", "5"]),
        (Key::ArrowDown, &["seek", "-60"]),
        (Key::ArrowUp, &["seek", "60"]),
        (Key::M, &["cycle", "mute"]),
        (Key::Num9, &["add", "volume", "-2"]),
        (Key::Num0, &["add", "volume", "2"]),
        (Key::Q, &["quit"]),
    ];
    for (key, cmd) in map {
        if ctx.input(|i| i.key_pressed(key)) {
            let r = mpv.command(cmd);
            println!("spike: key {key:?} {} {r}", cmd.join(" "));
        }
    }
}

pub struct Args {
    pub bridge: String,
    pub ipc: String,
    pub hwdec: String,
    pub file: String,
}

fn parse() -> Result<Args, String> {
    let mut a = Args {
        bridge: String::new(),
        ipc: String::new(),
        hwdec: "vaapi".into(),
        file: String::new(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--bridge" => a.bridge = it.next().ok_or("--bridge needs a value")?,
            "--ipc" => a.ipc = it.next().ok_or("--ipc needs a value")?,
            "--hwdec" => a.hwdec = it.next().ok_or("--hwdec needs a value")?,
            f => a.file = f.to_string(),
        }
    }
    if a.file.is_empty() || a.ipc.is_empty() {
        return Err(
            "usage: blik-libmpv-spike --bridge sw|glow|dmabuf --ipc SOCKET [--hwdec vaapi] FILE"
                .into(),
        );
    }
    Ok(a)
}

fn main() {
    let t0 = Instant::now();
    let args = match parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    // The decoder: `vaapi` is zero-copy only where the bridge can take a hardware frame (GL); the
    // software bridge decodes through `vaapi-copy`, the rest falls back by itself.
    let hwdec = if args.bridge == "sw" && args.hwdec == "vaapi" {
        "vaapi-copy".to_string()
    } else {
        args.hwdec.clone()
    };
    // SPIKE_MPV_LOG=<file>: mpv's verbose log (why a decoder or interop was refused)
    let log = std::env::var("SPIKE_MPV_LOG").unwrap_or_default();
    let mut opts: Vec<(&str, &str)> = Vec::new();
    if !log.is_empty() {
        opts.push(("log-file", &log));
        opts.push(("msg-level", "all=v"));
    }
    let mpv = match Mpv::new(
        &[
            opts.as_slice(),
            &[
                ("vo", "libmpv"),
                ("hwdec", &hwdec),
                ("input-ipc-server", &args.ipc),
                ("idle", "yes"),
                ("keep-open", "yes"),
                ("config", "no"),
                ("terminal", "no"),
                ("osc", "no"),
            ],
        ]
        .concat(),
    ) {
        Ok(m) => Arc::new(m),
        Err(e) => {
            eprintln!("spike: {e}");
            std::process::exit(1);
        }
    };
    let stats = Arc::new(Stats {
        t0,
        renders: AtomicU64::new(0),
        render_us_sum: AtomicU64::new(0),
        render_us_max: AtomicU64::new(0),
        first_render_us: AtomicU64::new(u64::MAX),
    });
    let renderer = if args.bridge == "glow" {
        eframe::Renderer::Glow
    } else {
        eframe::Renderer::Wgpu
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_app_id("blik-libmpv-spike")
            .with_title("blik-libmpv-spike"),
        renderer,
        ..Default::default()
    };
    let bridge = args.bridge.clone();
    let file = args.file.clone();
    let run = eframe::run_native(
        "blik-libmpv-spike",
        options,
        Box::new(move |cc| {
            let app: Box<dyn eframe::App> = match bridge.as_str() {
                "sw" => Box::new(sw::Sw::new(cc, Arc::clone(&mpv), Arc::clone(&stats))?),
                "glow" => Box::new(glbridge::Glow::new(
                    cc,
                    Arc::clone(&mpv),
                    Arc::clone(&stats),
                )?),
                "dmabuf" => Box::new(dmabuf::Dmabuf::new(
                    cc,
                    Arc::clone(&mpv),
                    Arc::clone(&stats),
                )?),
                b => return Err(format!("unknown bridge {b}").into()),
            };
            event_thread(Arc::clone(&mpv), Arc::clone(&stats), cc.egui_ctx.clone());
            let r = mpv.command(&["loadfile", &file]);
            println!(
                "spike: loadfile {} {:.1}",
                r,
                t0.elapsed().as_secs_f64() * 1000.0
            );
            Ok(app)
        }),
    );
    if let Err(e) = run {
        eprintln!("spike: eframe: {e}");
        std::process::exit(1);
    }
    // Let a pending `quit` reply leave before the process goes.
    std::thread::sleep(Duration::from_millis(50));
}

/// The video rectangle: the picture's aspect inside `area`, centred (what mpv itself does in a window).
pub fn fit(area: egui::Rect, w: f32, h: f32) -> egui::Rect {
    if w <= 0.0 || h <= 0.0 {
        return area;
    }
    let s = (area.width() / w).min(area.height() / h);
    egui::Rect::from_center_size(area.center(), egui::vec2(w * s, h * s))
}
