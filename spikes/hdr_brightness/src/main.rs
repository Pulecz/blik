//! Spike S37 (RUN.md): an HDR video as PQ in eframe's own window. Throwaway code, never promoted. The Wayland part is
//! S36's, libmpv's calls are S22's.
//!
//! `blik-hdr-spike [--peak NITS] [--curve NAME] [--hwdec X]`; commands on stdin: `sdr`, `hdr`, `load FILE [SUB]`,
//! `say TEXT`, `stats`, `quit`.
mod ffi;

use eframe::egui::{self, Color32};
use eframe::glow::{self, HasContext};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use wayland_client::protocol::{wl_registry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::wp::color_management::v1::client::{
    wp_color_management_surface_feedback_v1::{self as fb, WpColorManagementSurfaceFeedbackV1},
    wp_color_management_surface_v1::WpColorManagementSurfaceV1,
    wp_color_manager_v1::{self as mgr, WpColorManagerV1},
    wp_image_description_creator_params_v1::WpImageDescriptionCreatorParamsV1,
    wp_image_description_info_v1::{self as info, WpImageDescriptionInfoV1},
    wp_image_description_v1::{self as desc, WpImageDescriptionV1},
};

const TO_2020: [[f64; 3]; 3] = [
    [0.6274038959, 0.3292830384, 0.0433130657],
    [0.0690972894, 0.9195403951, 0.0113623156],
    [0.0163914389, 0.0880133079, 0.8955952532],
];
/// Where SDR's white goes: BT.2408's 203 nits, wlroots' reference for a PQ window.
const WHITE: f64 = 203.0;

fn pq(nits: f64) -> f64 {
    let y = (nits / 10000.0).max(0.0).powf(2610.0 / 16384.0);
    ((3424.0 / 4096.0 + 2413.0 / 128.0 * y) / (1.0 + 2392.0 / 128.0 * y)).powf(2523.0 / 32.0)
}

/// One of blik's own colours in the PQ window: decoded with gamma 2.2, as sway decodes an untagged window.
fn ui_pq(c: [u8; 3]) -> [u8; 3] {
    let lin = c.map(|v| (f64::from(v) / 255.0).powf(2.2));
    [0, 1, 2].map(|r| {
        let v = TO_2020[r][0] * lin[0] + TO_2020[r][1] * lin[1] + TO_2020[r][2] * lin[2];
        (pq(v * WHITE) * 255.0).round() as u8
    })
}

/// blik's palette (config.rs) and two colours at sRGB's corners, as S36's.
const UI: [[u8; 3]; 12] = [
    [0x20, 0x20, 0x24], [0x16, 0x16, 0x1a], [0x1c, 0x1c, 0x20], [0x54, 0xa0, 0xf0], [0xf0, 0xc0, 0x40], [0xff, 0xb0, 0x00],
    [0xeb, 0xeb, 0xeb], [0x8c, 0x8c, 0x8c], [0x80, 0xd0, 0x80], [0xf0, 0x70, 0x40], [0xc8, 0x5a, 0x5a], [0x28, 0x50, 0xb4],
];
const W: i32 = 1200;
const TOP: i32 = 100;
const VH: i32 = 600;

#[derive(Default)]
struct Wl {
    features: Vec<u32>,
    tfs: Vec<u32>,
    primaries: Vec<u32>,
    ready: Option<bool>,
    changed: bool,
    info_done: bool,
}
impl Dispatch<wl_registry::WlRegistry, wayland_client::globals::GlobalListContents> for Wl {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &wayland_client::globals::GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpColorManagerV1, ()> for Wl {
    fn event(s: &mut Self, _: &WpColorManagerV1, e: mgr::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            mgr::Event::SupportedFeature { feature } => s.features.push(feature.into()),
            mgr::Event::SupportedTfNamed { tf } => s.tfs.push(tf.into()),
            mgr::Event::SupportedPrimariesNamed { primaries } => s.primaries.push(primaries.into()),
            _ => {}
        }
    }
}
macro_rules! silent {
    ($($t:ty),*) => {$(
        impl Dispatch<$t, ()> for Wl {
            fn event(_: &mut Self, _: &$t, _: <$t as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
silent!(WpColorManagementSurfaceV1, WpImageDescriptionCreatorParamsV1);
impl Dispatch<WpImageDescriptionV1, bool> for Wl {
    fn event(s: &mut Self, d: &WpImageDescriptionV1, e: desc::Event, own: &bool, _: &Connection, qh: &QueueHandle<Self>) {
        match e {
            desc::Event::Failed { cause, msg } => {
                println!("description failed own={own} {cause:?} {msg}");
                if *own {
                    s.ready = Some(false);
                } else {
                    s.info_done = true;
                }
            }
            _ if *own => s.ready = Some(true),
            _ => {
                d.get_information(qh, ());
            }
        }
    }
}
impl Dispatch<WpImageDescriptionInfoV1, ()> for Wl {
    fn event(s: &mut Self, _: &WpImageDescriptionInfoV1, e: info::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        println!("preferred: {e:?}");
        s.info_done |= matches!(e, info::Event::Done);
    }
}
impl Dispatch<WpColorManagementSurfaceFeedbackV1, ()> for Wl {
    fn event(s: &mut Self, _: &WpColorManagementSurfaceFeedbackV1, _: fb::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        s.changed = true;
    }
}

struct Colour {
    queue: EventQueue<Wl>,
    state: Wl,
    surface: WpColorManagementSurfaceV1,
    feedback: WpColorManagementSurfaceFeedbackV1,
    pq: WpImageDescriptionV1,
}

impl Colour {
    fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
        let Ok(RawDisplayHandle::Wayland(d)) = cc.display_handle().map(|d| d.as_raw()) else {
            return Err("not Wayland".into());
        };
        let Ok(RawWindowHandle::Wayland(w)) = cc.window_handle().map(|w| w.as_raw()) else {
            return Err("no surface".into());
        };
        // SAFETY: winit's display and surface live as long as the window; the spike ends with it
        let backend = unsafe { wayland_backend::client::Backend::from_foreign_display(d.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let (globals, mut queue) = wayland_client::globals::registry_queue_init::<Wl>(&conn).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let m: WpColorManagerV1 = globals.bind(&qh, 1..=2, ()).map_err(|e| e.to_string())?;
        let id = unsafe { wayland_backend::client::ObjectId::from_ptr(WlSurface::interface(), w.surface.as_ptr().cast()) }
            .map_err(|e| e.to_string())?;
        let surface = WlSurface::from_id(&conn, id).map_err(|e| e.to_string())?;
        let mut state = Wl::default();
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        println!("manager v{} features {:?} tf {:?} primaries {:?}", m.version(), state.features, state.tfs, state.primaries);
        let cms = m.get_surface(&surface, &qh, ());
        let feedback = m.get_surface_feedback(&surface, &qh, ());
        let p = m.create_parametric_creator(&qh, ());
        p.set_primaries_named(mgr::Primaries::Bt2020);
        p.set_tf_named(mgr::TransferFunction::St2084Pq);
        let pq = p.create(&qh, true);
        while state.ready.is_none() {
            queue.blocking_dispatch(&mut state).map_err(|e| e.to_string())?;
        }
        println!("a PQ window: {:?}", state.ready);
        Ok(Self { queue, state, surface: cms, feedback, pq })
    }
    fn poll(&mut self) {
        self.queue.dispatch_pending(&mut self.state).expect("dispatch");
        if std::mem::take(&mut self.state.changed) {
            self.state.info_done = false;
            self.feedback.get_preferred_parametric(&self.queue.handle(), false);
            while !self.state.info_done {
                self.queue.blocking_dispatch(&mut self.state).expect("dispatch");
            }
        }
        self.queue.flush().expect("flush");
    }
}

struct Hook(Arc<AtomicBool>);
impl egui::Plugin for Hook {
    fn debug_name(&self) -> &'static str {
        "pq"
    }
    fn output_hook(&mut self, _: &egui::Context, out: &mut egui::FullOutput) {
        if !self.0.load(Ordering::Relaxed) {
            return;
        }
        for s in &mut out.shapes {
            egui::epaint::shape_transform::adjust_colors(&mut s.shape, |c: &mut Color32| {
                // white is a picture's tint; the spike draws none of its own
                if *c == Color32::WHITE || *c == Color32::PLACEHOLDER {
                    return;
                }
                let [r, g, b, a] = c.to_srgba_unmultiplied();
                let [r, g, b] = ui_pq([r, g, b]);
                *c = Color32::from_rgba_unmultiplied(r, g, b, a);
            });
        }
    }
}

struct Mpv(*mut ffi::mpv_handle);
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

/// What mpv said, written by the event thread: the window thread asks mpv nothing (render.h: it would block while mpv
/// waits for that thread to draw).
#[derive(Default)]
struct Mirror {
    gamma: Mutex<String>,
    /// The id of the last HDR switch mpv has carried out.
    done: AtomicU64,
}

fn events(mpv: Arc<Mpv>, mirror: Arc<Mirror>, ctx: egui::Context) {
    std::thread::spawn(move || loop {
        let ev = unsafe { &*ffi::mpv_wait_event(mpv.0, -1.0) };
        match ev.event_id {
            ffi::EVENT_SHUTDOWN => return,
            ffi::EVENT_START_FILE => mirror.gamma.lock().unwrap().clear(),
            ffi::EVENT_VIDEO_RECONFIG => {
                let g = mpv.get("video-params/gamma");
                if g != "-" {
                    *mirror.gamma.lock().unwrap() = g;
                }
            }
            ffi::EVENT_COMMAND_REPLY if ev.reply_userdata > 0 => mirror.done.store(ev.reply_userdata, Ordering::Release),
            _ => continue,
        }
        ctx.request_repaint();
    });
}

impl Mpv {
    fn new(opts: &[(&str, &str)]) -> Mpv {
        let h = unsafe { ffi::mpv_create() };
        assert!(!h.is_null());
        for (k, v) in opts {
            let (k, v) = (CString::new(*k).unwrap(), CString::new(*v).unwrap());
            let r = unsafe { ffi::mpv_set_option_string(h, k.as_ptr(), v.as_ptr()) };
            assert!(r >= 0, "option {k:?}={v:?}");
        }
        assert!(unsafe { ffi::mpv_initialize(h) } >= 0);
        Mpv(h)
    }
    /// Carried out at mpv's time, in order; `id` > 0 comes back in `Mirror::done`.
    fn command(&self, args: &[&str], id: u64) {
        let owned: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let r = unsafe { ffi::mpv_command_async(self.0, id, ptrs.as_mut_ptr()) };
        if r < 0 {
            println!("mpv: {args:?}: {r}");
        }
    }
    fn get(&self, name: &str) -> String {
        let n = CString::new(name).unwrap();
        let p = unsafe { ffi::mpv_get_property_string(self.0, n.as_ptr()) };
        if p.is_null() {
            return "-".into();
        }
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        unsafe { ffi::mpv_free(p.cast()) };
        s
    }
}

type ProcFn<'a> = &'a dyn Fn(&CStr) -> *const c_void;
unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}
struct Wake {
    pending: AtomicBool,
    ctx: egui::Context,
}
unsafe extern "C" fn on_update(ctx: *mut c_void) {
    let w = unsafe { &*(ctx as *const Wake) };
    w.pending.store(true, Ordering::Release);
    w.ctx.request_repaint();
}

struct App {
    cmds: Receiver<String>,
    colour: Colour,
    mpv: Arc<Mpv>,
    mirror: Arc<Mirror>,
    /// The HDR switch asked of mpv last: its id and what it switches to.
    asked: (u64, bool),
    rc: *mut ffi::mpv_render_context,
    wake: &'static Wake,
    gl: Arc<glow::Context>,
    target: Option<(glow::Framebuffer, egui::TextureId)>,
    hdr_wanted: bool,
    tagged: Arc<AtomicBool>,
    peak: String,
    curve: String,
    file: String,
    renders: Vec<u128>,
    frames: u32,
    say: bool,
    raw: bool,
    held: bool,
    loaded: Option<Instant>,
    steps: String,
}

impl App {
    fn target(&mut self, frame: &mut eframe::Frame) -> (glow::Framebuffer, egui::TextureId) {
        if self.target.is_none() {
            let gl = &self.gl;
            let (tex, fbo) = unsafe {
                let tex = gl.create_texture().unwrap();
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, W, VH, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                for k in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::LINEAR as i32);
                }
                let fbo = gl.create_framebuffer().unwrap();
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
                gl.clear_color(0.0, 0.0, 0.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                gl.bind_texture(glow::TEXTURE_2D, None);
                (tex, fbo)
            };
            self.target = Some((fbo, frame.register_native_glow_texture(tex)));
        }
        self.target.unwrap()
    }

    fn render(&mut self, fbo: glow::Framebuffer, skip: bool) {
        let t = Instant::now();
        let mut f = ffi::mpv_opengl_fbo { fbo: fbo.0.get() as c_int, w: W, h: VH, internal_format: 0 };
        let (mut flip, mut block, mut skip): (c_int, c_int, c_int) = (0, 0, skip.into());
        let p = |type_, data| ffi::mpv_render_param { type_, data };
        let mut rp = [
            p(ffi::PARAM_BLOCK_FOR_TARGET_TIME, (&mut block as *mut c_int).cast()),
            p(ffi::PARAM_OPENGL_FBO, (&mut f as *mut ffi::mpv_opengl_fbo).cast()),
            p(ffi::PARAM_FLIP_Y, (&mut flip as *mut c_int).cast()),
            p(ffi::PARAM_SKIP_RENDERING, (&mut skip as *mut c_int).cast()),
            p(ffi::PARAM_INVALID, std::ptr::null_mut()),
        ];
        unsafe {
            ffi::mpv_render_context_render(self.rc, rp.as_mut_ptr());
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.renders.push(t.elapsed().as_micros());
    }

    fn set_hdr(&mut self, on: bool) {
        self.asked = (self.asked.0 + 1, on);
        let (peak, curve) = (self.peak.clone(), self.curve.clone());
        let opts = [("target-trc", "pq", "auto"), ("target-prim", "bt.2020", "auto"), ("target-peak", &peak, "auto"), ("tone-mapping", &curve, "hable")];
        for (i, (k, h, s)) in opts.into_iter().enumerate() {
            self.mpv.command(&["set", k, if on { h } else { s }], if i == 3 { self.asked.0 } else { 0 });
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut force = false;
        while let Ok(c) = self.cmds.try_recv() {
            let mut w = c.split(' ');
            match w.next().unwrap_or_default() {
                "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                "hdr" => self.hdr_wanted = true,
                "sdr" => self.hdr_wanted = false,
                // the PQ codes without the tag: what blik hands over, on a screen that passes them on
                "raw" => {
                    self.set_hdr(true);
                    self.raw = true;
                }
                "load" => {
                    self.file = w.next().unwrap_or_default().to_string();
                    self.loaded = Some(Instant::now());
                    self.steps.clear();
                    self.mirror.gamma.lock().unwrap().clear();
                    self.mpv.command(&["change-list", "sub-files", "clr", ""], 0);
                    if let Some(sub) = w.next() {
                        self.mpv.command(&["change-list", "sub-files", "append", sub], 0);
                    }
                    self.mpv.command(&["loadfile", &self.file.clone()], 0);
                }
                "set" => {
                    self.mpv.command(&["set", w.next().unwrap_or_default(), w.next().unwrap_or("")], 0);
                    force = true;
                }
                "say" => self.mpv.command(&["show-text", c.trim_start_matches("say "), "100000"], 0),
                "play" => {
                    self.renders.clear();
                    self.mpv.command(&["set", "pause", "no"], 0);
                }
                "stats" => {
                    let mut r = std::mem::take(&mut self.renders);
                    r.sort_unstable();
                    let n = r.len().max(1);
                    println!("stats renders {n} median_us {} p95_us {} drops vo {} decoder {} hwdec {}", r.get(n / 2).unwrap_or(&0), r.get(n * 95 / 100).unwrap_or(&0),
                             self.mpv.get("frame-drop-count"), self.mpv.get("decoder-frame-drop-count"), self.mpv.get("hwdec-current"));
                }
                _ => println!("? {c}"),
            }
            self.say = true;
        }
        self.colour.poll();
        // the file decides: its transfer comes before its first frame
        let gamma = self.mirror.gamma.lock().unwrap().clone();
        let hdr_file = matches!(gamma.as_str(), "pq" | "hlg");
        let want = if gamma.is_empty() { self.asked.1 } else { (self.hdr_wanted || self.raw) && hdr_file };
        if want != self.asked.1 {
            self.set_hdr(want);
        }
        // nothing is drawn between the question and mpv's answer; then the tag goes out with the first frame drawn by it
        let switching = self.mirror.done.load(Ordering::Acquire) != self.asked.0;
        let hdr = if switching { self.tagged.load(Ordering::Relaxed) } else { self.asked.1 };
        if self.tagged.swap(hdr, Ordering::Relaxed) != hdr {
            force = true;
            if hdr && !self.raw {
                self.colour.surface.set_image_description(&self.colour.pq, mgr::RenderIntent::Perceptual);
            } else {
                self.colour.surface.unset_image_description();
            }
            self.say = true;
        }
        unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        let (fbo, id) = self.target(frame);
        // a new file's first frame waits until mpv has said what the file is, or it is drawn the last file's way
        let hold = switching || gamma.is_empty();
        let ms = self.loaded.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0);
        if self.wake.pending.load(Ordering::Acquire) && hold && !self.steps.contains("frame") {
            self.steps += &format!(" frame {ms:.1}");
        }
        if !gamma.is_empty() && !self.steps.contains("kind") {
            self.steps += &format!(" kind {ms:.1}");
        }
        if switching && !self.steps.contains("asked") {
            self.steps += &format!(" asked {ms:.1}");
        }
        if hold {
            self.held = true;
            // taken but not drawn: mpv's core answers nothing while it waits for its frame to go
            if self.wake.pending.swap(false, Ordering::AcqRel) && unsafe { ffi::mpv_render_context_update(self.rc) } & ffi::UPDATE_FRAME != 0 {
                self.render(fbo, true);
            }
        } else {
            force |= std::mem::take(&mut self.held);
        }
        if !hold && self.wake.pending.swap(false, Ordering::AcqRel) {
            force |= unsafe { ffi::mpv_render_context_update(self.rc) } & ffi::UPDATE_FRAME != 0;
        }
        if force && !hold {
            self.render(fbo, false);
            if self.loaded.take().is_some() {
                println!("steps in ms after the load:{} drawn {ms:.1}", self.steps);
            }
        }
        let p = ui.painter();
        p.rect_filled(ctx.content_rect(), 0.0, Color32::from_rgb(UI[0][0], UI[0][1], UI[0][2]));
        for (i, c) in UI.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(i as f32 * 100.0, 0.0), egui::vec2(100.0, TOP as f32));
            p.rect_filled(r, 0.0, Color32::from_rgb(c[0], c[1], c[2]));
        }
        let r = egui::Rect::from_min_size(egui::pos2(0.0, TOP as f32), egui::vec2(W as f32, VH as f32));
        p.image(id, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        self.frames += 1;
        if self.say {
            println!("frame {} hdr {hdr} gamma {gamma} file {}", self.frames, self.file);
            self.say = false;
        }
    }
    fn on_exit(&mut self, _: Option<&glow::Context>) {
        unsafe { ffi::mpv_render_context_free(self.rc) };
    }
}

fn arg(name: &str, default: &str) -> String {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned()).unwrap_or(default.into())
}

fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--table") {
        for c in UI {
            println!("ui {c:?} {:?}", ui_pq(c));
        }
        return Ok(());
    }
    let (tx, cmds) = channel();
    let opts = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        dithering: false,
        viewport: egui::ViewportBuilder::default().with_app_id("blik-hdr-spike").with_inner_size([W as f32, (TOP + VH) as f32]),
        ..Default::default()
    };
    let hwdec = arg("--hwdec", "no");
    eframe::run_native("blik-hdr-spike", opts, Box::new(move |cc| {
        let colour = Colour::new(cc)?;
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let _ = tx.send(line.trim().to_string());
                ctx.request_repaint();
            }
        });
        let mpv = Arc::new(Mpv::new(&[("vo", "libmpv"), ("hwdec", &hwdec), ("idle", "yes"), ("keep-open", "always"), ("pause", "yes"), ("ao", "null"), ("terminal", "yes"), ("msg-level", "all=warn"),
                             ("tone-mapping", "hable"), ("sub-font-size", "160"), ("sub-border-size", "0"), ("sub-outline-size", "0"), ("sub-shadow-offset", "0"), ("osd-level", "1")]));
        let mirror = Arc::new(Mirror::default());
        events(mpv.clone(), mirror.clone(), cc.egui_ctx.clone());
        let gl = cc.gl.clone().ok_or("no glow")?;
        let gpa_arc = cc.get_proc_address.clone().ok_or("no get_proc_address")?;
        let gpa: ProcFn<'_> = &*gpa_arc;
        let mut init = ffi::mpv_opengl_init_params { get_proc_address: Some(get_proc), get_proc_address_ctx: (&gpa as *const ProcFn<'_>) as *mut c_void };
        let api = CString::new("opengl").unwrap();
        let wl = match cc.display_handle().map(|d| d.as_raw()) {
            Ok(RawDisplayHandle::Wayland(h)) => h.display.as_ptr(),
            _ => return Err("not a Wayland display".into()),
        };
        let p = |type_, data| ffi::mpv_render_param { type_, data };
        let mut params = [
            p(ffi::PARAM_API_TYPE, api.as_ptr() as *mut c_void),
            p(ffi::PARAM_WL_DISPLAY, wl),
            p(ffi::PARAM_OPENGL_INIT_PARAMS, (&mut init as *mut ffi::mpv_opengl_init_params).cast()),
            p(ffi::PARAM_INVALID, std::ptr::null_mut()),
        ];
        let mut rc = std::ptr::null_mut();
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, mpv.0, params.as_mut_ptr()) };
        assert!(r >= 0, "render context {r}");
        let wake: &'static Wake = Box::leak(Box::new(Wake { pending: AtomicBool::new(false), ctx: cc.egui_ctx.clone() }));
        unsafe { ffi::mpv_render_context_set_update_callback(rc, Some(on_update), wake as *const Wake as *mut c_void) };
        let tagged = Arc::new(AtomicBool::new(false));
        cc.egui_ctx.add_plugin(Hook(tagged.clone()));
        Ok(Box::new(App {
            cmds, colour, mpv, mirror, asked: (0, false), rc, wake, gl, target: None, hdr_wanted: false, tagged, peak: arg("--peak", "1000"), curve: arg("--curve", "bt.2390"),
            file: String::new(), renders: Vec::new(), frames: 0, say: true, raw: false, held: false, loaded: None, steps: String::new(),
        }))
    }))
}
