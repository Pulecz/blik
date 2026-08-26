//! blik spike S1 - CPU softbuffer viewer (the --no-gpu baseline/fallback), REACTIVE model.
//!
//! An image viewer is reactive: idle until you zoom/pan/rotate/next. So this draws ONLY on input/resize
//! (idle and occluded -> ~0% CPU), CACHES the scaled bitmap (re-scale only when zoom/rotation/window-size
//! changes; pan just moves the blit offset), and presents with a fast raw-slice blit. Scaling uses
//! fast_image_resize (SIMD).
//!
//! Metrics: idle/occluded CPU come from measure.sh. The zoom-interaction cost comes from `--bench N`,
//! which does N zoom steps and prints scale_ms/present_ms (mean/min/max) then exits - a bounded benchmark,
//! not a busy loop.
//!
//! Keys: +/- zoom, arrows pan, [ ] rotate 90, r reset, q/Esc quit.
//! Usage: blik-s1-softbuffer <image> [--bench N]

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::Instant;

use fast_image_resize::images::Image as FirImage;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::RgbaImage;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

fn load_upright(path: &str) -> Result<RgbaImage, String> {
    let dyn_img = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| e.to_string())?;
    let mut img = dyn_img.to_rgba8();
    if let Some(orient) = read_orientation(path) {
        img = apply_orientation(img, orient);
    }
    Ok(img)
}

fn read_orientation(path: &str) -> Option<u32> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = std::io::BufReader::new(&file);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)
}

fn apply_orientation(img: RgbaImage, orient: u32) -> RgbaImage {
    use image::imageops::{flip_horizontal, flip_vertical, rotate180, rotate270, rotate90};
    match orient {
        2 => flip_horizontal(&img),
        3 => rotate180(&img),
        4 => flip_vertical(&img),
        5 => rotate90(&flip_horizontal(&img)),
        6 => rotate90(&img),
        7 => rotate270(&flip_horizontal(&img)),
        8 => rotate270(&img),
        _ => img,
    }
}

/// A scaled RGBA bitmap cached for the current (window, zoom, rotation).
struct Scaled {
    rgba: Vec<u8>,
    w: u32,
    h: u32,
}

struct App {
    base: RgbaImage, // upright (EXIF applied), unrotated
    work: RgbaImage, // base rotated by `rot` quarter-turns
    rot: u8,
    zoom: f32,
    pan: (f32, f32),
    bench: Option<usize>,
    bench_done: bool,

    resizer: Resizer,
    cache: Option<Scaled>,
    cache_key: Option<(u32, u32, i32, u8)>, // win_w, win_h, zoom*1000, rot

    window: Option<Rc<Window>>,
    ctx: Option<softbuffer::Context<Rc<Window>>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    occluded: bool,
}

impl App {
    fn new(base: RgbaImage, bench: Option<usize>) -> Self {
        App {
            work: base.clone(),
            base,
            rot: 0,
            zoom: 1.0,
            pan: (0.0, 0.0),
            bench,
            bench_done: false,
            resizer: Resizer::new(),
            cache: None,
            cache_key: None,
            window: None,
            ctx: None,
            surface: None,
            occluded: false,
        }
    }

    fn rebuild_work(&mut self) {
        use image::imageops::{rotate180, rotate270, rotate90};
        self.work = match self.rot % 4 {
            1 => rotate90(&self.base),
            2 => rotate180(&self.base),
            3 => rotate270(&self.base),
            _ => self.base.clone(),
        };
        self.cache_key = None; // force re-scale
    }

    /// Re-scale into the cache if the (window,zoom,rot) key changed. Returns Some(scale_ms) if it scaled.
    fn scale_to(&mut self, win_w: u32, win_h: u32) -> Option<f64> {
        let key = (win_w, win_h, (self.zoom * 1000.0) as i32, self.rot);
        if self.cache_key == Some(key) && self.cache.is_some() {
            return None;
        }
        let (iw, ih) = (self.work.width(), self.work.height());
        let fit = (win_w as f32 / iw as f32).min(win_h as f32 / ih as f32);
        let scale = (fit * self.zoom).max(0.001);
        let dw = ((iw as f32 * scale) as u32).max(1);
        let dh = ((ih as f32 * scale) as u32).max(1);

        let t = Instant::now();
        let src =
            FirImage::from_vec_u8(iw, ih, self.work.as_raw().to_vec(), PixelType::U8x4).unwrap();
        let mut dst = FirImage::new(dw, dh, PixelType::U8x4);
        let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear));
        self.resizer.resize(&src, &mut dst, &opts).unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.0;

        self.cache = Some(Scaled {
            rgba: dst.buffer().to_vec(),
            w: dw,
            h: dh,
        });
        self.cache_key = Some(key);
        Some(ms)
    }

    /// Fill background + blit the cached bitmap at the centered+pan offset. Returns present_ms.
    fn present(&mut self, win_w: u32, win_h: u32) -> f64 {
        let t = Instant::now();
        let surface = self.surface.as_mut().unwrap();
        surface
            .resize(
                NonZeroU32::new(win_w).unwrap(),
                NonZeroU32::new(win_h).unwrap(),
            )
            .unwrap();
        let scaled = self.cache.as_ref().unwrap();
        let mut buffer = surface.buffer_mut().unwrap();
        buffer.fill(0x0020_2024); // dark background

        let ox = ((win_w as f32 - scaled.w as f32) / 2.0 + self.pan.0) as i32;
        let oy = ((win_h as f32 - scaled.h as f32) / 2.0 + self.pan.1) as i32;
        for row in 0..scaled.h as i32 {
            let dy = oy + row;
            if dy < 0 || dy >= win_h as i32 {
                continue;
            }
            let srow = &scaled.rgba[(row as usize * scaled.w as usize * 4)
                ..((row as usize + 1) * scaled.w as usize * 4)];
            let dst_row_start = dy as usize * win_w as usize;
            for (col, px) in srow.chunks_exact(4).enumerate() {
                let dx = ox + col as i32;
                if dx < 0 || dx >= win_w as i32 {
                    continue;
                }
                buffer[dst_row_start + dx as usize] =
                    ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | (px[2] as u32);
            }
        }
        buffer.present().unwrap();
        t.elapsed().as_secs_f64() * 1000.0
    }

    fn redraw(&mut self) {
        let window = match &self.window {
            Some(w) => w.clone(),
            None => return,
        };
        if self.occluded {
            return;
        }
        let size = window.inner_size();
        let (w, h) = (size.width.max(1), size.height.max(1));
        self.scale_to(w, h);
        self.present(w, h);
    }

    fn run_bench(&mut self, n: usize, event_loop: &ActiveEventLoop) {
        let window = self.window.as_ref().unwrap().clone();
        let size = window.inner_size();
        let (w, h) = (size.width.max(1), size.height.max(1));
        let mut scale_ms: Vec<f64> = Vec::new();
        let mut present_ms: Vec<f64> = Vec::new();
        for _ in 0..n {
            self.zoom *= 1.05;
            if let Some(s) = self.scale_to(w, h) {
                scale_ms.push(s);
            }
            present_ms.push(self.present(w, h));
        }
        let stat = |v: &[f64]| -> (f64, f64, f64) {
            if v.is_empty() {
                return (0.0, 0.0, 0.0);
            }
            let mean = v.iter().sum::<f64>() / v.len() as f64;
            let min = v.iter().cloned().fold(f64::INFINITY, f64::min);
            let max = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            (mean, min, max)
        };
        let (sm, smin, smax) = stat(&scale_ms);
        let (pm, pmin, pmax) = stat(&present_ms);
        let line = format!(
            "BENCH softbuffer window={}x{} steps={} scale_ms(mean/min/max)={:.2}/{:.2}/{:.2} present_ms={:.2}/{:.2}/{:.2}",
            w, h, n, sm, smin, smax, pm, pmin, pmax
        );
        println!("{line}");
        eprintln!("{line}");
        event_loop.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Reactive (Wait) for interactive use; Poll while benching so about_to_wait keeps firing until the
        // window is configured (then the bench runs and exits).
        event_loop.set_control_flow(if self.bench.is_some() {
            ControlFlow::Poll
        } else {
            ControlFlow::Wait
        });
        let mut attrs = Window::default_attributes()
            .with_title("blik s1 softbuffer")
            .with_inner_size(winit::dpi::LogicalSize::new(1920.0, 1080.0));
        #[cfg(target_os = "linux")]
        {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attrs = attrs.with_name("BlikSoftbuffer", "blik");
        }
        let window = Rc::new(event_loop.create_window(attrs).unwrap());
        let ctx = softbuffer::Context::new(window.clone()).unwrap();
        let surface = softbuffer::Surface::new(&ctx, window.clone()).unwrap();
        self.ctx = Some(ctx);
        self.surface = Some(surface);
        self.window = Some(window.clone());
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Occluded(o) => self.occluded = o,
            WindowEvent::Resized(_) => {
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                let mut dirty = true;
                match logical_key {
                    Key::Character(c) if c == "+" || c == "=" => self.zoom *= 1.1,
                    Key::Character(c) if c == "-" => self.zoom /= 1.1,
                    Key::Character(c) if c == "[" => {
                        self.rot = (self.rot + 3) % 4;
                        self.rebuild_work();
                    }
                    Key::Character(c) if c == "]" => {
                        self.rot = (self.rot + 1) % 4;
                        self.rebuild_work();
                    }
                    Key::Character(c) if c == "r" => {
                        self.zoom = 1.0;
                        self.pan = (0.0, 0.0);
                    }
                    Key::Character(c) if c == "q" => {
                        event_loop.exit();
                        dirty = false;
                    }
                    Key::Named(NamedKey::Escape) => {
                        event_loop.exit();
                        dirty = false;
                    }
                    Key::Named(NamedKey::ArrowLeft) => self.pan.0 += 40.0,
                    Key::Named(NamedKey::ArrowRight) => self.pan.0 -= 40.0,
                    Key::Named(NamedKey::ArrowUp) => self.pan.1 += 40.0,
                    Key::Named(NamedKey::ArrowDown) => self.pan.1 -= 40.0,
                    _ => dirty = false,
                }
                if dirty {
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Reliable bench trigger: fires once the window exists and is configured (a real size), unlike the
        // first RedrawRequested which may never arrive on some compositors.
        if let Some(n) = self.bench {
            if !self.bench_done {
                if let Some(w) = &self.window {
                    let size = w.inner_size();
                    if size.width > 100 && size.height > 100 {
                        self.bench_done = true;
                        self.run_bench(n, event_loop);
                    }
                }
            }
        }
    }
}

fn main() {
    let mut path: Option<String> = None;
    let mut bench: Option<usize> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--bench" => bench = args.next().and_then(|s| s.parse().ok()),
            _ if !a.starts_with("--") => path = Some(a),
            _ => {}
        }
    }
    let path = match path {
        Some(p) => p,
        None => {
            eprintln!("usage: blik-s1-softbuffer <image> [--bench N]");
            std::process::exit(2);
        }
    };

    let t = Instant::now();
    let base = match load_upright(&path) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("load error: {e}");
            std::process::exit(1);
        }
    };
    eprintln!(
        "open-to-pixels {:.3} ms  {}x{}  app_id=BlikSoftbuffer",
        t.elapsed().as_secs_f64() * 1000.0,
        base.width(),
        base.height()
    );

    // Watchdog: a --bench run must never hang. Exit hard after 15s no matter what.
    if bench.is_some() {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(15));
            eprintln!("watchdog: bench exceeded 15s, exiting");
            std::process::exit(0);
        });
    }

    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new(base, bench);
    event_loop.run_app(&mut app).unwrap();
}
