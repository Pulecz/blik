//! blik spike S1 - egui/eframe viewer (GPU via wgpu). REACTIVE.
//!
//! Decodes one image, uploads it to an egui texture ONCE, and draws it under a zoom+pan transform - so
//! zoom/pan are a transform, not a re-scale (the GPU bet). Reactive: eframe repaints on input only (the
//! vendored eframe + PR #8398 means idle/occluded do not busy-spin on Wayland). `--bench N` drives N
//! zoom frames and prints the per-frame update (CPU-build) time; run it under measure.sh to also get the
//! CPU% + fps of continuous zoom. app_id BlikEgui.
//!
//! Keys: +/- zoom, arrows pan, r reset, q/Esc quit.  Usage: blik-s1-egui <image> [--bench N]
//!
//! NOTE: this uses the vendored eframe fork whose App trait exposes `ui(&mut Ui, ..)` (not `update`), and
//! egui via `eframe::egui` (no separate egui dep). A clean-vendored eframe would use `update`; the GPU
//! numbers are the same either way.

use eframe::egui;
use std::time::Instant;

fn load_upright(path: &str) -> Result<image::RgbaImage, String> {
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

fn apply_orientation(img: image::RgbaImage, orient: u32) -> image::RgbaImage {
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
    color: egui::ColorImage,
    tex: Option<egui::TextureHandle>,
    zoom: f32,
    pan: egui::Vec2,
    bench: Option<usize>,
    bench_done: bool,
    bench_frames: usize,
    upd_ms: Vec<f64>,
}

impl App {
    fn new(color: egui::ColorImage, bench: Option<usize>) -> Self {
        App {
            color,
            tex: None,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            bench,
            bench_done: false,
            bench_frames: 0,
            upd_ms: Vec::new(),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let t = Instant::now();
        let ctx = ui.ctx().clone();

        if self.tex.is_none() {
            self.tex = Some(ctx.load_texture("img", self.color.clone(), egui::TextureOptions::LINEAR));
        }
        let tex = self.tex.as_ref().unwrap();
        let tex_size = tex.size_vec2();
        let tex_id = tex.id();

        let benching = self.bench.is_some() && !self.bench_done;
        if benching {
            self.zoom *= 1.05;
            self.bench_frames += 1;
        }

        let mut quit = false;
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                self.zoom *= 1.1;
            }
            if i.key_pressed(egui::Key::Minus) {
                self.zoom /= 1.1;
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                self.pan.x += 40.0;
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                self.pan.x -= 40.0;
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                self.pan.y += 40.0;
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                self.pan.y -= 40.0;
            }
            if i.key_pressed(egui::Key::R) {
                self.zoom = 1.0;
                self.pan = egui::Vec2::ZERO;
            }
            if i.key_pressed(egui::Key::Q) || i.key_pressed(egui::Key::Escape) {
                quit = true;
            }
        });
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let rect = ui.max_rect();
        ui.painter()
            .rect_filled(rect, 0.0, egui::Color32::from_rgb(0x20, 0x20, 0x24));
        let fit = (rect.width() / tex_size.x).min(rect.height() / tex_size.y);
        let disp = tex_size * (fit * self.zoom);
        let img_rect = egui::Rect::from_center_size(rect.center() + self.pan, disp);
        ui.painter().image(
            tex_id,
            img_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if benching {
            self.upd_ms.push(ms);
            if self.bench_frames >= self.bench.unwrap() {
                self.bench_done = true;
                let v = &self.upd_ms;
                let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
                let min = v.iter().cloned().fold(f64::INFINITY, f64::min);
                let max = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                let line = format!(
                    "BENCH egui frames={} update_ms(mean/min/max)={:.3}/{:.3}/{:.3}",
                    v.len(),
                    mean,
                    min,
                    max
                );
                println!("{line}");
                eprintln!("{line}");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }
}

fn main() -> eframe::Result<()> {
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
    let path = path.unwrap_or_else(|| {
        eprintln!("usage: blik-s1-egui <image> [--bench N]");
        std::process::exit(2);
    });

    let t = Instant::now();
    let rgba = load_upright(&path).unwrap_or_else(|e| {
        eprintln!("load error: {e}");
        std::process::exit(1);
    });
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let color = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
    eprintln!(
        "open-to-pixels {:.3} ms  {}x{}  app_id=BlikEgui",
        t.elapsed().as_secs_f64() * 1000.0,
        w,
        h
    );

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_app_id("BlikEgui")
            .with_title("blik s1 egui"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "blik s1 egui",
        options,
        Box::new(move |_cc| Ok(Box::new(App::new(color, bench)))),
    )
}
