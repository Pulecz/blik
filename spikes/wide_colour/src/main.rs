//! Spike S36 (RUN.md): the Wayland colour protocol on eframe's own window. Throwaway code, never promoted.
//!
//! `blik-wide-spike [--icc OUT]`; commands on stdin: `srgb`, `wide`, `auto`, `photo srgb`, `photo p3`, `quit`.
use eframe::egui;
use egui::Color32;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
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

type M3 = [[f64; 3]; 3];
const P3_TO_SRGB: M3 = [
    [1.2249401763, -0.2249401763, 0.0],
    [-0.0420569547, 1.0420569547, 0.0],
    [-0.0196375546, -0.0786360456, 1.0982736001],
];
const SRGB_TO_2020: M3 = [
    [0.6274038959, 0.3292830384, 0.0433130657],
    [0.0690972894, 0.9195403951, 0.0113623156],
    [0.0163914389, 0.0880133079, 0.8955952532],
];
const BT2020_TO_SRGB: M3 = [
    [1.6604910021, -0.5876411388, -0.0728498633],
    [-0.1245504745, 1.1328998971, -0.0083494226],
    [-0.0181507634, -0.1005788980, 1.1187296614],
];

fn mul(m: &M3, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
}
fn g22(v: f64) -> f64 {
    v.signum() * v.abs().powf(2.2)
}
fn g22_inv(v: f64) -> f64 {
    v.signum() * v.abs().powf(1.0 / 2.2)
}
fn srgb_eotf(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
fn srgb_oetf(v: f64) -> f64 {
    let a = v.abs();
    v.signum() * if a <= 0.0031308 { a * 12.92 } else { 1.055 * a.powf(1.0 / 2.4) - 0.055 }
}
fn to8(v: [f64; 3]) -> [u8; 3] {
    v.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)
}
/// A Display P3 pixel in sRGB's encoding, past 0..1 where sRGB does not reach.
fn p3_in_srgb(c: [u8; 3]) -> [f64; 3] {
    mul(&P3_TO_SRGB, c.map(|x| srgb_eotf(f64::from(x) / 255.0))).map(srgb_oetf)
}
fn p3_today(c: [u8; 3]) -> [u8; 3] {
    to8(p3_in_srgb(c))
}
/// The same light in BT.2020 with gamma 2.2: what the compositor decodes an untagged window with.
fn p3_wide(c: [u8; 3]) -> [u8; 3] {
    to8(mul(&SRGB_TO_2020, p3_in_srgb(c).map(g22)).map(g22_inv))
}
/// One of blik's own colours in the tagged window: of the triples next to the exact one, the one that comes back
/// closest.
fn ui_wide(c: [u8; 3]) -> [u8; 3] {
    let want = c.map(|x| f64::from(x) / 255.0);
    let x = mul(&SRGB_TO_2020, want.map(g22)).map(|v| g22_inv(v) * 255.0);
    let mut best = (f64::INFINITY, to8(x.map(|v| v / 255.0)));
    for i in 0..64 {
        let q = [0, 1, 2].map(|k| x[k].floor() + f64::from((i >> (2 * k)) & 3) - 1.0);
        if q.iter().any(|v| !(0.0..=255.0).contains(v)) {
            continue;
        }
        let back = mul(&BT2020_TO_SRGB, q.map(|v| g22(v / 255.0))).map(|v| g22_inv(v).clamp(0.0, 1.0));
        let e = (0..3).map(|k| (back[k] - want[k]).abs()).fold(0.0, f64::max);
        if e < best.0 {
            best = (e, q.map(|v| v as u8));
        }
    }
    best.1
}

/// blik's palette (config.rs) and two colours at sRGB's corners.
pub const UI: [[u8; 3]; 12] = [
    [0x20, 0x20, 0x24], [0x16, 0x16, 0x1a], [0x1c, 0x1c, 0x20], [0x54, 0xa0, 0xf0], [0xf0, 0xc0, 0x40], [0xff, 0xb0, 0x00],
    [0xeb, 0xeb, 0xeb], [0x8c, 0x8c, 0x8c], [0x80, 0xd0, 0x80], [0xf0, 0x70, 0x40], [0xc8, 0x5a, 0x5a], [0x28, 0x50, 0xb4],
];
const PATCHES: [[u8; 3]; 8] = [
    [255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255], [200, 100, 0], [120, 160, 90], [60, 40, 30], [90, 140, 210],
];
const W: usize = 1200;
const ROW: usize = 100;

/// The photo: a row of flat patches, a sky gradient, a dark gradient, in the picture's own encoding.
fn photo() -> Vec<[u8; 3]> {
    let mut v = Vec::with_capacity(W * ROW * 3);
    let lerp = |a: [f64; 3], b: [f64; 3], x: usize| {
        let t = x as f64 / (W - 1) as f64;
        [0, 1, 2].map(|k| (a[k] + (b[k] - a[k]) * t).round() as u8)
    };
    for y in 0..ROW * 3 {
        for x in 0..W {
            v.push(match y / ROW {
                0 => PATCHES[x / (W / PATCHES.len())],
                1 => lerp([60.0, 120.0, 200.0], [130.0, 180.0, 235.0], x),
                _ => lerp([10.0, 12.0, 20.0], [70.0, 50.0, 40.0], x),
            });
        }
    }
    v
}

#[derive(Default)]
struct Wl {
    features: Vec<u32>,
    tfs: Vec<u32>,
    primaries: Vec<u32>,
    ready: Option<bool>,
    preferred_changed: bool,
    screen: Option<(u32, u32)>,
    seen: (u32, u32),
    info_done: bool,
}
impl Dispatch<wl_registry::WlRegistry, wayland_client::globals::GlobalListContents> for Wl {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &wayland_client::globals::GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpColorManagerV1, ()> for Wl {
    fn event(s: &mut Self, _: &WpColorManagerV1, e: mgr::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let raw = |w: u32| w;
        match e {
            mgr::Event::SupportedFeature { feature } => s.features.push(raw(feature.into())),
            mgr::Event::SupportedTfNamed { tf } => s.tfs.push(raw(tf.into())),
            mgr::Event::SupportedPrimariesNamed { primaries } => s.primaries.push(raw(primaries.into())),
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
/// true: blik's own description; false: the preferred one, whose values are then asked for.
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
        match e {
            info::Event::PrimariesNamed { primaries } => s.seen.0 = primaries.into(),
            info::Event::TfNamed { tf } => s.seen.1 = tf.into(),
            info::Event::Done => {
                s.screen = Some(s.seen);
                s.info_done = true;
            }
            _ => {}
        }
    }
}
impl Dispatch<WpColorManagementSurfaceFeedbackV1, ()> for Wl {
    fn event(s: &mut Self, _: &WpColorManagementSurfaceFeedbackV1, e: fb::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        println!("feedback: {e:?}");
        s.preferred_changed = true;
    }
}

struct Colour {
    queue: EventQueue<Wl>,
    state: Wl,
    surface: WpColorManagementSurfaceV1,
    feedback: WpColorManagementSurfaceFeedbackV1,
    bt2020: WpImageDescriptionV1,
}

impl Colour {
    fn new(frame: &eframe::Frame) -> Result<Self, String> {
        let t0 = std::time::Instant::now();
        let Ok(RawDisplayHandle::Wayland(d)) = frame.display_handle().map(|d| d.as_raw()) else {
            return Err("not Wayland".into());
        };
        let Ok(RawWindowHandle::Wayland(w)) = frame.window_handle().map(|w| w.as_raw()) else {
            return Err("no surface".into());
        };
        // SAFETY: winit's display and surface live as long as the window; the spike ends with it
        let backend = unsafe { wayland_backend::client::Backend::from_foreign_display(d.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let (globals, mut queue) = wayland_client::globals::registry_queue_init::<Wl>(&conn).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let mgr: WpColorManagerV1 = globals.bind(&qh, 1..=2, ()).map_err(|e| e.to_string())?;
        let id = unsafe { wayland_backend::client::ObjectId::from_ptr(WlSurface::interface(), w.surface.as_ptr().cast()) }
            .map_err(|e| e.to_string())?;
        let surface = WlSurface::from_id(&conn, id).map_err(|e| e.to_string())?;
        let mut state = Wl::default();
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        println!("manager v{} features {:?} tf {:?} primaries {:?}", mgr.version(), state.features, state.tfs, state.primaries);
        let cms = mgr.get_surface(&surface, &qh, ());
        let feedback = mgr.get_surface_feedback(&surface, &qh, ());
        let p = mgr.create_parametric_creator(&qh, ());
        p.set_primaries_named(mgr::Primaries::Bt2020);
        p.set_tf_named(mgr::TransferFunction::Gamma22);
        let bt2020 = p.create(&qh, true);
        feedback.get_preferred_parametric(&qh, false);
        while state.ready.is_none() || !state.info_done {
            queue.blocking_dispatch(&mut state).map_err(|e| e.to_string())?;
        }
        println!("set up in {:?}", t0.elapsed());
        println!("ours ready {:?}, preferred (primaries, tf) {:?}", state.ready, state.screen);
        Ok(Self { queue, state, surface: cms, feedback, bt2020 })
    }
    fn poll(&mut self) {
        self.queue.dispatch_pending(&mut self.state).expect("dispatch");
        if std::mem::take(&mut self.state.preferred_changed) {
            self.state.info_done = false;
            self.feedback.get_preferred_parametric(&self.queue.handle(), false);
            let t = std::time::Instant::now();
            while !self.state.info_done {
                self.queue.blocking_dispatch(&mut self.state).expect("dispatch");
            }
            println!("asked again in {:?}", t.elapsed());
        }
        self.queue.flush().expect("flush");
    }
    /// Wider than sRGB, or PQ.
    fn screen_wide(&self) -> bool {
        self.state.screen.is_some_and(|(p, tf)| p == 6 || tf == 11)
    }
}

/// blik's own colours into the tagged window's space, on the finished shapes.
struct Hook(Arc<AtomicBool>);
impl egui::Plugin for Hook {
    fn debug_name(&self) -> &'static str {
        "wide"
    }
    fn output_hook(&mut self, _: &egui::Context, out: &mut egui::FullOutput) {
        if !self.0.load(Ordering::Relaxed) {
            return;
        }
        for s in &mut out.shapes {
            egui::epaint::shape_transform::adjust_colors(&mut s.shape, |c: &mut Color32| {
                if c.r() == c.g() && c.g() == c.b() {
                    return;
                }
                let [r, g, b, a] = c.to_srgba_unmultiplied();
                let [r, g, b] = ui_wide([r, g, b]);
                *c = Color32::from_rgba_unmultiplied(r, g, b, a);
            });
        }
    }
}

struct App {
    cmds: Receiver<String>,
    colour: Option<Colour>,
    mode: String,
    p3: bool,
    tagged: Arc<AtomicBool>,
    tex: Option<(egui::TextureHandle, bool, bool)>,
    n: u32,
    say: bool,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.colour.is_none() {
            match Colour::new(frame) {
                Ok(c) => self.colour = Some(c),
                Err(e) => {
                    println!("no colour protocol: {e}");
                    std::process::exit(3);
                }
            }
        }
        while let Ok(c) = self.cmds.try_recv() {
            match c.as_str() {
                "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                "photo p3" => self.p3 = true,
                "photo srgb" => self.p3 = false,
                m => self.mode = m.to_string(),
            }
            self.say = true;
        }
        let colour = self.colour.as_mut().expect("made above");
        colour.poll();
        let wide = self.p3 && (self.mode == "wide" || (self.mode == "auto" && colour.screen_wide()));
        if self.tex.as_ref().is_none_or(|t| (t.1, t.2) != (wide, self.p3)) {
            let px: Vec<u8> = photo().into_iter().flat_map(|c| match (self.p3, wide) {
                (false, _) => c,
                (true, false) => p3_today(c),
                (true, true) => p3_wide(c),
            }).collect();
            let img = egui::ColorImage::from_rgb([W, ROW * 3], &px);
            self.tex = Some((ctx.load_texture("photo", img, egui::TextureOptions::NEAREST), wide, self.p3));
        }
        if self.tagged.swap(wide, Ordering::Relaxed) != wide {
            // double-buffered: taken by the commit of this frame's swap
            if wide {
                colour.surface.set_image_description(&colour.bt2020, mgr::RenderIntent::Perceptual);
            } else {
                colour.surface.unset_image_description();
            }
        }
        let p = ui.painter();
        p.rect_filled(ctx.content_rect(), 0.0, Color32::from_rgb(UI[0][0], UI[0][1], UI[0][2]));
        for (i, c) in UI.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(i as f32 * 100.0, 0.0), egui::vec2(100.0, 100.0));
            p.rect_filled(r, 0.0, Color32::from_rgb(c[0], c[1], c[2]));
        }
        let r = egui::Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(W as f32, ROW as f32 * 3.0));
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        p.image(self.tex.as_ref().expect("made above").0.id(), r, uv, Color32::WHITE);
        self.n += 1;
        if self.say {
            println!("frame {} mode {} p3 {} wide {wide}", self.n, self.mode, self.p3);
            self.say = false;
        }
    }
}

fn icc(path: &str) {
    let mut p = moxcms::ColorProfile::new_display_p3();
    let g = moxcms::ToneReprCurve::Lut(vec![(2.2f32 * 256.0).round() as u16]);
    (p.red_trc, p.green_trc, p.blue_trc) = (Some(g.clone()), Some(g.clone()), Some(g));
    p.cicp = None;
    std::fs::write(path, p.encode().expect("encode")).expect("write");
}

/// What the output should show (RUN.md): every colour, today and wide, for run.py.
fn table() {
    for (i, c) in UI.iter().enumerate() {
        println!("ui {i} {c:?} {:?}", ui_wide(*c));
    }
    for (i, c) in PATCHES.iter().enumerate() {
        println!("patch {i} {c:?} {:?} {:?} {:?}", p3_today(*c), p3_wide(*c), p3_in_srgb(*c));
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--icc") => {
            icc(&args[1]);
            return Ok(());
        }
        Some("--table") => {
            table();
            return Ok(());
        }
        _ => {}
    }
    let (tx, cmds) = channel();
    let opts = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        dithering: false,
        viewport: egui::ViewportBuilder::default().with_app_id("blik-wide-spike").with_inner_size([1200.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native("blik-wide-spike", opts, Box::new(move |cc| {
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let _ = tx.send(line.trim().to_string());
                ctx.request_repaint();
            }
        });
        let tagged = Arc::new(AtomicBool::new(false));
        cc.egui_ctx.add_plugin(Hook(tagged.clone()));
        Ok(Box::new(App { cmds, colour: None, mode: "srgb".into(), p3: true, tagged, tex: None, n: 0, say: true }))
    }))
}
