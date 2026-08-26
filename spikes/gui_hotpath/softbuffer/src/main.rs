//! blik spike S1 - CPU softbuffer viewer (the --no-gpu baseline/fallback).
//!
//! Opens one image in a winit window, presents via softbuffer (CPU, no GPU), supports zoom/pan/rotate,
//! and prints a once-per-second `DIAG fps=.. mean=.. focused=..` line on stderr that the shared
//! measure.sh counts. Reactive by default (idle -> ~0 redraws -> ~0% CPU). `--pace free` renders
//! continuously with a small zoom oscillation to measure sustained frame cost.
//!
//! THROWAWAY spike. Keys: +/- zoom, arrows pan, [ ] rotate 90, r reset, q/Esc quit.
//! Usage: blik-s1-softbuffer <image> [--pace free|reactive]

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::Instant;

use image::RgbaImage;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

#[derive(PartialEq, Clone, Copy)]
enum Pace {
    Reactive,
    Free,
}

/// Load an image and bake in EXIF orientation so it displays upright.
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

/// Apply the 8 EXIF orientation cases (1 = none).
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

struct App {
    pace: Pace,
    base: RgbaImage, // upright, unrotated (EXIF applied)
    work: RgbaImage, // base rotated by `rot` quarter-turns
    rot: u8,
    zoom: f32,
    pan: (f32, f32),
    anim: f32,

    window: Option<Rc<Window>>,
    ctx: Option<softbuffer::Context<Rc<Window>>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    focused: bool,

    win_frames: u32,
    win_build_ms: f64,
    win_start: Instant,
}

impl App {
    fn new(base: RgbaImage, pace: Pace) -> Self {
        App {
            pace,
            work: base.clone(),
            base,
            rot: 0,
            zoom: 1.0,
            pan: (0.0, 0.0),
            anim: 0.0,
            window: None,
            ctx: None,
            surface: None,
            focused: true,
            win_frames: 0,
            win_build_ms: 0.0,
            win_start: Instant::now(),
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
    }

    fn render(&mut self) {
        let frame_start = Instant::now();
        let window = match &self.window {
            Some(w) => w.clone(),
            None => return,
        };
        let size = window.inner_size();
        let (w, h) = (size.width.max(1), size.height.max(1));
        let surface = self.surface.as_mut().unwrap();
        surface
            .resize(NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap())
            .unwrap();

        let (iw, ih) = (self.work.width() as f32, self.work.height() as f32);
        let fit = (w as f32 / iw).min(h as f32 / ih);
        // In free/pace mode oscillate the zoom a little so the resize runs each frame (realistic cost).
        let zoom = if self.pace == Pace::Free {
            self.anim += 0.03;
            self.zoom * (1.0 + 0.15 * self.anim.sin())
        } else {
            self.zoom
        };
        let scale = (fit * zoom).max(0.001);
        let dw = ((iw * scale) as u32).max(1);
        let dh = ((ih * scale) as u32).max(1);
        let scaled =
            image::imageops::resize(&self.work, dw, dh, image::imageops::FilterType::Nearest);

        let mut buffer = surface.buffer_mut().unwrap();
        for p in buffer.iter_mut() {
            *p = 0x0020_2024; // dark background
        }
        // Blit centered + pan.
        let ox = (w as f32 - dw as f32) / 2.0 + self.pan.0;
        let oy = (h as f32 - dh as f32) / 2.0 + self.pan.1;
        let ox = ox as i32;
        let oy = oy as i32;
        for sy in 0..dh as i32 {
            let dy = oy + sy;
            if dy < 0 || dy >= h as i32 {
                continue;
            }
            for sx in 0..dw as i32 {
                let dx = ox + sx;
                if dx < 0 || dx >= w as i32 {
                    continue;
                }
                let px = scaled.get_pixel(sx as u32, sy as u32).0;
                let val = ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | (px[2] as u32);
                buffer[(dy as u32 * w + dx as u32) as usize] = val;
            }
        }
        buffer.present().unwrap();

        self.win_frames += 1;
        self.win_build_ms += frame_start.elapsed().as_secs_f64() * 1000.0;
        let win = self.win_start.elapsed();
        if win.as_secs_f64() >= 1.0 {
            eprintln!(
                "DIAG fps={:.1} mean={:.3} focused={}",
                self.win_frames as f64 / win.as_secs_f64(),
                self.win_build_ms / self.win_frames as f64,
                self.focused
            );
            self.win_frames = 0;
            self.win_build_ms = 0.0;
            self.win_start = Instant::now();
        }

        if self.pace == Pace::Free {
            window.request_redraw();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        let mut attrs = Window::default_attributes().with_title("blik s1 softbuffer");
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
            WindowEvent::Focused(f) => self.focused = f,
            WindowEvent::Resized(_) => {
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.render(),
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
}

fn main() {
    let mut path: Option<String> = None;
    let mut pace = Pace::Reactive;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--pace" => {
                pace = match args.next().as_deref() {
                    Some("free") => Pace::Free,
                    _ => Pace::Reactive,
                }
            }
            _ if !a.starts_with("--") => path = Some(a),
            _ => {}
        }
    }
    let path = match path {
        Some(p) => p,
        None => {
            eprintln!("usage: blik-s1-softbuffer <image> [--pace free|reactive]");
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

    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new(base, pace);
    event_loop.run_app(&mut app).unwrap();
}
