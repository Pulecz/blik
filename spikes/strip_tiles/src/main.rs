//! Spike S21 (T-114): draw a strip taller than the GPU's texture limit (8192) sharp at the width fit,
//! in tiles, and measure what it costs. Spike code, never promoted (CLAUDE.md SPIKE GATE).
//!
//! usage:
//!   blik-strip-tiles-spike gen <out.png> <height> <src.png|jpg>...   stack the sources to a strip
//!   blik-strip-tiles-spike show <single|all|lazy> <strip> [--tile H] [--overlap N] [--at ROW]
//!                               [--scroll PX] [--hold]
//!   blik-strip-tiles-spike diff <a.png> <b.png>                      max channel difference, rows over 2
//!
//! show: `single` = today's blik, one texture shrunk to the limit; `all` = every tile uploaded at the
//! start, the decoded copy dropped; `lazy` = the decoded copy kept, only the tiles in view plus one each
//! side uploaded, the rest freed. `--overlap N` gives each tile N source rows of its neighbours, drawn
//! through the UV so the linear filter at a tile's edge reads the real next row. `--at ROW` puts that
//! source row at the window's top. `--scroll PX` scrolls PX screen pixels per frame to the bottom, then
//! prints the frame numbers and quits; `--hold` stays until killed (a capture).

use eframe::egui;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("gen") if args.len() >= 4 => {
            gen(&args[1], args[2].parse().expect("height"), &args[3..])
        }
        Some("diff") if args.len() == 3 => diff(&args[1], &args[2]),
        Some("show") if args.len() >= 3 => show(&args[1..]),
        _ => {
            eprintln!("usage: see the top of src/main.rs");
            2
        }
    };
    std::process::exit(code);
}

fn gen(out: &str, height: u32, srcs: &[String]) -> i32 {
    let pics: Vec<image::RgbaImage> = srcs
        .iter()
        .map(|s| image::open(s).expect("open a source").to_rgba8())
        .collect();
    let w = pics[0].width();
    assert!(
        pics.iter().all(|p| p.width() == w),
        "the sources differ in width"
    );
    let mut strip = image::RgbaImage::new(w, height);
    let (mut y, mut i) = (0u32, 0usize);
    while y < height {
        let p = &pics[i % pics.len()];
        let rows = p.height().min(height - y);
        let src = &p.as_raw()[..(rows * w * 4) as usize];
        let at = (y * w * 4) as usize;
        strip
            .as_mut()
            .get_mut(at..at + src.len())
            .expect("inside")
            .copy_from_slice(src);
        y += rows;
        i += 1;
    }
    strip.save(out).expect("write the strip");
    println!("gen {out} {w}x{height}");
    0
}

fn diff(a: &str, b: &str) -> i32 {
    let a = image::open(a).expect("a").to_rgba8();
    let b = image::open(b).expect("b").to_rgba8();
    if a.dimensions() != b.dimensions() {
        println!(
            "diff sizes differ: {:?} {:?}",
            a.dimensions(),
            b.dimensions()
        );
        return 1;
    }
    let (w, h) = a.dimensions();
    let (mut max, mut over2) = (0u8, 0u64);
    let mut rows = Vec::new();
    for y in 0..h {
        let mut row_bad = false;
        for x in 0..w {
            let (pa, pb) = (a.get_pixel(x, y), b.get_pixel(x, y));
            for c in 0..3 {
                let d = pa[c].abs_diff(pb[c]);
                max = max.max(d);
                if d > 2 {
                    over2 += 1;
                    row_bad = true;
                }
            }
        }
        if row_bad {
            rows.push(y);
        }
    }
    let head: Vec<String> = rows.iter().take(12).map(u32::to_string).collect();
    println!(
        "diff max {max} samples_over_2 {over2} rows_over_2 {} first_rows [{}]",
        rows.len(),
        head.join(",")
    );
    0
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Single,
    All,
    Lazy,
}

struct Tile {
    /// Source rows this tile draws.
    y0: u32,
    y1: u32,
    /// Source rows its texture holds (y0..y1 plus the overlap).
    t0: u32,
    t1: u32,
    tex: Option<egui::TextureHandle>,
}

struct App {
    mode: Mode,
    img: Option<image::RgbaImage>,
    w: u32,
    h: u32,
    single: Option<egui::TextureHandle>,
    single_bytes: u64,
    tiles: Vec<Tile>,
    pos: f32,
    scroll: Option<f32>,
    hold: bool,
    frames: u32,
    t_decoded: Instant,
    decode_ms: f64,
    last: Option<Instant>,
    intervals: Vec<f64>,
    works: Vec<f64>,
    uploads: u32,
    upload_frames: Vec<usize>,
    tex_peak: u64,
    reported: bool,
}

fn rss_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next()?.parse::<f64>().ok())
        .map_or(-1.0, |kb| kb / 1024.0)
}

fn upload(ctx: &egui::Context, img: &image::RgbaImage, t0: u32, t1: u32) -> egui::TextureHandle {
    let w = img.width();
    let raw = &img.as_raw()[(t0 * w * 4) as usize..(t1 * w * 4) as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, (t1 - t0) as usize], raw);
    ctx.load_texture(format!("tile{t0}"), color, egui::TextureOptions::LINEAR)
}

fn pct(v: &[f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[((s.len() - 1) as f64 * p).round() as usize]
}

impl App {
    fn tex_bytes(&self) -> u64 {
        self.single_bytes
            + self
                .tiles
                .iter()
                .filter(|t| t.tex.is_some())
                .map(|t| u64::from(self.w) * u64::from(t.t1 - t.t0) * 4)
                .sum::<u64>()
    }

    /// Lazy: the tiles in view plus one each side are uploaded, the rest freed.
    fn keep_near(&mut self, ctx: &egui::Context, view_rows: f32) {
        let top = self.pos.max(0.0) as u32;
        let bottom = (self.pos + view_rows).ceil() as u32;
        let n = self.tiles.len();
        let first = self.tiles.iter().position(|t| t.y1 > top).unwrap_or(0);
        let last = self
            .tiles
            .iter()
            .rposition(|t| t.y0 < bottom)
            .unwrap_or(n - 1);
        let (lo, hi) = (first.saturating_sub(1), (last + 1).min(n - 1));
        let img = self.img.as_ref().expect("lazy keeps the decoded copy");
        let mut uploaded = false;
        for (i, t) in self.tiles.iter_mut().enumerate() {
            if (lo..=hi).contains(&i) {
                if t.tex.is_none() {
                    t.tex = Some(upload(ctx, img, t.t0, t.t1));
                    self.uploads += 1;
                    uploaded = true;
                }
            } else {
                t.tex = None;
            }
        }
        if uploaded {
            self.upload_frames.push(self.intervals.len());
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let start = Instant::now();
        if let Some(l) = self.last {
            if self.scroll.is_some() && self.frames > 3 {
                self.intervals
                    .push(start.duration_since(l).as_secs_f64() * 1000.0);
            }
        }
        self.last = Some(start);
        self.frames += 1;
        let ctx = ui.ctx().clone();
        let r = ctx.content_rect();
        let zoom = r.width() / self.w as f32;
        let view_rows = r.height() / zoom;
        let max_pos = (self.h as f32 - view_rows).max(0.0);
        self.pos = self.pos.clamp(0.0, max_pos);
        if self.mode == Mode::Lazy {
            self.keep_near(&ctx, view_rows);
        }
        let painter = ui.painter();
        painter.rect_filled(r, 0.0, egui::Color32::BLACK);
        let white = egui::Color32::WHITE;
        if let Some(tex) = &self.single {
            let top = r.top() - self.pos * zoom;
            let rect = egui::Rect::from_min_size(
                egui::pos2(r.left(), top),
                egui::vec2(r.width(), self.h as f32 * zoom),
            );
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(tex.id(), rect, uv, white);
        }
        for t in &self.tiles {
            let Some(tex) = &t.tex else { continue };
            let top = r.top() + (t.y0 as f32 - self.pos) * zoom;
            let bottom = r.top() + (t.y1 as f32 - self.pos) * zoom;
            if bottom < r.top() || top > r.bottom() {
                continue;
            }
            let th = (t.t1 - t.t0) as f32;
            let uv = egui::Rect::from_min_max(
                egui::pos2(0.0, (t.y0 - t.t0) as f32 / th),
                egui::pos2(1.0, (t.y1 - t.t0) as f32 / th),
            );
            let rect =
                egui::Rect::from_min_max(egui::pos2(r.left(), top), egui::pos2(r.right(), bottom));
            painter.image(tex.id(), rect, uv, white);
        }
        self.tex_peak = self.tex_peak.max(self.tex_bytes());
        if self.frames == 2 {
            println!(
                "ready first_frame_ms {:.1} decode_ms {:.1} tex_mb {:.1} rss_mb {:.1} win {}x{} ppp {} zoom {:.3}",
                self.t_decoded.elapsed().as_secs_f64() * 1000.0,
                self.decode_ms,
                self.tex_bytes() as f64 / 1048576.0,
                rss_mb(),
                r.width(),
                r.height(),
                ctx.pixels_per_point(),
                zoom
            );
        }
        if let Some(step) = self.scroll {
            if self.frames > 3 {
                if self.pos >= max_pos {
                    if !self.reported {
                        self.reported = true;
                        let p50 = pct(&self.intervals, 0.5);
                        let dropped = self.intervals.iter().filter(|&&i| i > 1.5 * p50).count();
                        let near_upload = self
                            .upload_frames
                            .iter()
                            .filter(|&&f| self.intervals.get(f).is_some_and(|&i| i > 1.5 * p50))
                            .count();
                        println!(
                            "scroll frames {} interval_p50 {:.2} p95 {:.2} max {:.2} dropped {} \
                             work_p50 {:.3} p95 {:.3} max {:.3} uploads {} upload_frames_dropped {} \
                             tex_peak_mb {:.1} rss_mb {:.1}",
                            self.intervals.len(),
                            p50,
                            pct(&self.intervals, 0.95),
                            pct(&self.intervals, 1.0),
                            dropped,
                            pct(&self.works, 0.5),
                            pct(&self.works, 0.95),
                            pct(&self.works, 1.0),
                            self.uploads,
                            near_upload,
                            self.tex_peak as f64 / 1048576.0,
                            rss_mb()
                        );
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    return;
                }
                self.pos = (self.pos + step / zoom).min(max_pos);
            }
            self.works.push(start.elapsed().as_secs_f64() * 1000.0);
            ctx.request_repaint();
        } else if !self.hold && self.frames < 3 {
            ctx.request_repaint();
        }
    }
}

fn show(args: &[String]) -> i32 {
    let mode = match args[0].as_str() {
        "single" => Mode::Single,
        "all" => Mode::All,
        "lazy" => Mode::Lazy,
        m => {
            eprintln!("unknown mode {m}");
            return 2;
        }
    };
    let path = args[1].clone();
    let (mut tile_h, mut overlap, mut at, mut scroll, mut hold) =
        (4096u32, 0u32, 0f32, None, false);
    let mut it = args[2..].iter();
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .expect("a value")
                .parse::<f32>()
                .expect("a number")
        };
        match a.as_str() {
            "--tile" => tile_h = val() as u32,
            "--overlap" => overlap = val() as u32,
            "--at" => at = val(),
            "--scroll" => scroll = Some(val()),
            "--hold" => hold = true,
            o => {
                eprintln!("unknown option {o}");
                return 2;
            }
        }
    }
    let t = Instant::now();
    let img = image::open(&path).expect("decode the strip").to_rgba8();
    let decode_ms = t.elapsed().as_secs_f64() * 1000.0;
    let (w, h) = img.dimensions();
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    // blik's default renderer (D-110): Vulkan with small memory blocks.
    let base = setup.device_descriptor.clone();
    setup.device_descriptor = std::sync::Arc::new(move |adapter| eframe::wgpu::DeviceDescriptor {
        memory_hints: eframe::wgpu::MemoryHints::MemoryUsage,
        ..base(adapter)
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_app_id("blik-strip-tiles")
            .with_title("blik-strip-tiles"),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(setup),
            ..Default::default()
        },
        ..Default::default()
    };
    let run = eframe::run_native(
        "blik-strip-tiles",
        options,
        Box::new(move |cc| {
            let t_decoded = Instant::now();
            let max = cc
                .wgpu_render_state
                .as_ref()
                .map_or(8192, |rs| rs.device.limits().max_texture_dimension_2d);
            println!(
                "limit {max} strip {w}x{h} mode {} tile {tile_h} overlap {overlap}",
                args[0]
            );
            let mut app = App {
                mode,
                img: None,
                w,
                h,
                single: None,
                single_bytes: 0,
                tiles: Vec::new(),
                pos: at,
                scroll,
                hold,
                frames: 0,
                t_decoded,
                decode_ms,
                last: None,
                intervals: Vec::new(),
                works: Vec::new(),
                uploads: 0,
                upload_frames: Vec::new(),
                tex_peak: 0,
                reported: false,
            };
            match mode {
                Mode::Single => {
                    // Today's blik: shrunk to fit the limit (fit_dims), then one texture.
                    let small = if h > max || w > max {
                        let s = f64::from(max) / f64::from(w.max(h));
                        let (nw, nh) = (
                            ((f64::from(w) * s).round() as u32).max(1),
                            ((f64::from(h) * s).round() as u32).max(1),
                        );
                        image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
                    } else {
                        img
                    };
                    app.single_bytes = u64::from(small.width()) * u64::from(small.height()) * 4;
                    app.single = Some(upload(&cc.egui_ctx, &small, 0, small.height()));
                    println!("single texture {}x{}", small.width(), small.height());
                }
                Mode::All | Mode::Lazy => {
                    let mut y0 = 0;
                    while y0 < h {
                        let y1 = (y0 + tile_h).min(h);
                        let (t0, t1) = (y0.saturating_sub(overlap), (y1 + overlap).min(h));
                        assert!(t1 - t0 <= max, "a tile is over the limit");
                        app.tiles.push(Tile {
                            y0,
                            y1,
                            t0,
                            t1,
                            tex: None,
                        });
                        y0 = y1;
                    }
                    if mode == Mode::All {
                        for t in &mut app.tiles {
                            t.tex = Some(upload(&cc.egui_ctx, &img, t.t0, t.t1));
                            app.uploads += 1;
                        }
                    } else {
                        app.img = Some(img);
                    }
                    println!("tiles {}", app.tiles.len());
                }
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = run {
        eprintln!("eframe: {e}");
        return 1;
    }
    0
}
