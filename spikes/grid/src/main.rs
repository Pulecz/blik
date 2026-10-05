//! blik spike S1 Phase 2 - virtualized thumbnail grid over a big folder. THROWAWAY.
//!
//! Answers DESIGN's unmeasured grid risk (feature catalog "SPIKE (S1)", DESIGN sec 6 grid-scroll cost):
//! does a virtualized egui grid + a background thumbnail worker-pool + visible-window GPU-texture
//! load/unload hold the reactive / ~0%-idle bet (D-010) AND scroll smoothly AND keep RSS bounded (NOT
//! proportional to folder size) over 5k-50k images?
//!
//! Design (lifted patterns, NOT app code - a spike is never promoted):
//! - Virtualization: egui ScrollArea::show_viewport - only rows inside the viewport rect are painted.
//! - Worker-pool: N std::threads pull indices off a shared VecDeque+Condvar, decode+downscale to a thumb
//!   bucket, store in a shared cache, and call ctx.request_repaint() (the reactive wake). LAZY: only the
//!   visible range + a small look-ahead is ever requested; a per-frame "wanted" set lets workers CANCEL
//!   an index that scrolled off before they got to it. The UI thread NEVER decodes.
//! - Visible-window textures: a HashMap<idx, TextureHandle> holding ONLY currently-visible cells; textures
//!   for cells that scroll out are dropped (RAII frees the GPU texture). This is the O-4 load/unload bound.
//!
//! Worst-case honesty: a FULL decode per thumbnail (no embedded-EXIF-thumb fast path, no on-disk cache) -
//! if the pool keeps up under that, the real thing only gets faster.
//!
//! Keys: arrows / PageUp / PageDown / Home / End scroll; q / Esc quit.
//! Usage: blik-grid-spike <dir> [--bench-scroll N]   (app_id BlikGridSpike; MEASURE --release)

use eframe::egui;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const BUCKET: u32 = 256; // thumbnail long-side pixels (fd bucket)
const CELL: f32 = 160.0; // grid cell size in points (square)
const SCROLLBAR_W: f32 = 16.0;

// ---------------------------------------------------------------------------------------------------
// Thumbnail worker-pool + shared cache
// ---------------------------------------------------------------------------------------------------

enum ThumbState {
    Pending,
    Ready(Arc<egui::ColorImage>),
    Failed,
}

struct Shared {
    paths: Arc<[PathBuf]>,
    queue: Mutex<VecDeque<usize>>,
    cv: Condvar,
    cache: Mutex<HashMap<usize, ThumbState>>,
    wanted: Mutex<HashSet<usize>>, // the current visible+lookahead set (for cancellation)
    stop: AtomicBool,
    ctx: egui::Context,
}

struct Thumbnailer {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl Thumbnailer {
    fn new(paths: Arc<[PathBuf]>, ctx: egui::Context, n_workers: usize) -> Self {
        let shared = Arc::new(Shared {
            paths,
            queue: Mutex::new(VecDeque::new()),
            cv: Condvar::new(),
            cache: Mutex::new(HashMap::new()),
            wanted: Mutex::new(HashSet::new()),
            stop: AtomicBool::new(false),
            ctx,
        });
        let mut workers = Vec::with_capacity(n_workers);
        for w in 0..n_workers {
            let sh = Arc::clone(&shared);
            workers.push(
                thread::Builder::new()
                    .name(format!("thumb-{w}"))
                    .spawn(move || worker_loop(sh))
                    .expect("spawn thumb worker"),
            );
        }
        Thumbnailer { shared, workers }
    }

    /// Set the wanted window and enqueue any not-yet-cached index in it. Called once per frame.
    fn request(&self, range: Range<usize>) {
        {
            let mut wanted = self.shared.wanted.lock().unwrap();
            wanted.clear();
            wanted.extend(range.clone());
        }
        {
            let mut cache = self.shared.cache.lock().unwrap();
            let mut q = self.shared.queue.lock().unwrap();
            for idx in range {
                if !cache.contains_key(&idx) {
                    cache.insert(idx, ThumbState::Pending);
                    q.push_back(idx);
                }
            }
        }
        self.shared.cv.notify_all();
    }

    fn get_ready(&self, idx: usize) -> Option<Arc<egui::ColorImage>> {
        match self.shared.cache.lock().unwrap().get(&idx) {
            Some(ThumbState::Ready(a)) => Some(Arc::clone(a)),
            _ => None,
        }
    }

    /// (ready, pending, failed) counts - for the DIAG line.
    fn counts(&self) -> (usize, usize, usize) {
        let cache = self.shared.cache.lock().unwrap();
        let (mut r, mut p, mut f) = (0, 0, 0);
        for v in cache.values() {
            match v {
                ThumbState::Ready(_) => r += 1,
                ThumbState::Pending => p += 1,
                ThumbState::Failed => f += 1,
            }
        }
        (r, p, f)
    }
}

impl Drop for Thumbnailer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.cv.notify_all();
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

fn worker_loop(sh: Arc<Shared>) {
    loop {
        // Wait for work (or stop).
        let idx = {
            let mut q = sh.queue.lock().unwrap();
            let idx;
            loop {
                if sh.stop.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(i) = q.pop_front() {
                    idx = i;
                    break;
                }
                q = sh.cv.wait(q).unwrap();
            }
            idx
        };
        // Cancel if it scrolled out of the wanted window before we got to it.
        if !sh.wanted.lock().unwrap().contains(&idx) {
            sh.cache.lock().unwrap().remove(&idx); // drop the Pending so it can be re-requested later
            continue;
        }
        let state = match decode_thumb(&sh.paths[idx]) {
            Some(ci) => ThumbState::Ready(Arc::new(ci)),
            None => ThumbState::Failed,
        };
        sh.cache.lock().unwrap().insert(idx, state);
        sh.ctx.request_repaint(); // reactive wake: a decoded thumb repaints the UI
    }
}

fn decode_thumb(path: &PathBuf) -> Option<egui::ColorImage> {
    let img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let thumb = img.thumbnail(BUCKET, BUCKET); // fast, aspect-preserving
    let rgba = thumb.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [w, h],
        rgba.as_raw(),
    ))
}

// ---------------------------------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------------------------------

struct App {
    paths: Arc<[PathBuf]>,
    thumb: Thumbnailer,
    textures: HashMap<usize, egui::TextureHandle>,
    scroll_y: f32,
    start: Instant,
    first_reported: bool,
    frames: u32,
    last_diag: Instant,
    // bench-scroll:
    bench: Option<usize>,
    bench_offset: f32,
    bench_frames: usize,
    bench_done: bool,
    bench_ms: Vec<f64>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, paths: Arc<[PathBuf]>, bench: Option<usize>) -> Self {
        let n_workers = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let thumb = Thumbnailer::new(Arc::clone(&paths), cc.egui_ctx.clone(), n_workers);
        App {
            paths,
            thumb,
            textures: HashMap::new(),
            scroll_y: 0.0,
            start: Instant::now(),
            first_reported: false,
            frames: 0,
            last_diag: Instant::now(),
            bench,
            bench_offset: 0.0,
            bench_frames: 0,
            bench_done: false,
            bench_ms: Vec::new(),
        }
    }

    /// Load textures for ready visible cells; drop textures no longer visible (the O-4 bound).
    fn sync_textures(&mut self, ctx: &egui::Context, vis: Range<usize>) {
        let visset: HashSet<usize> = vis.clone().collect();
        self.textures.retain(|k, _| visset.contains(k));
        for idx in vis {
            if self.textures.contains_key(&idx) {
                continue;
            }
            if let Some(ci) = self.thumb.get_ready(idx) {
                let tex = ctx.load_texture(
                    format!("t{idx}"),
                    (*ci).clone(),
                    egui::TextureOptions::LINEAR,
                );
                self.textures.insert(idx, tex);
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let t0 = Instant::now();
        let ctx = ui.ctx().clone();

        // ----- input (interactive; bench drives its own offset) -----
        let mut quit = false;
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Q) || i.key_pressed(egui::Key::Escape) {
                quit = true;
            }
        });
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // ----- layout -----
        let n = self.paths.len();
        // Clamp reported geometry: when a window is occluded/unmapped some compositors report a degenerate
        // or ballooning size. Unclamped, that made the request window EXPLODE (spike finding: on occlusion
        // inflight jumped 0 -> ~200 and the worker wakes drove ~10 fps at rest). Clamp + a degenerate guard.
        let avail_w = ui.available_width().clamp(0.0, 10_000.0);
        let view_h = ui.available_height().clamp(0.0, 10_000.0);
        let cols = (((avail_w - SCROLLBAR_W) / CELL).floor() as usize).max(1);
        let rows = n.div_ceil(cols);
        let row_h = CELL;
        let total_h = rows as f32 * row_h;

        // Not laid out (occluded / zero-size): stay reactive - do NOT churn the pool or textures this frame.
        if avail_w < CELL || view_h < row_h {
            return;
        }

        // ----- visible range from last frame's offset (bookkeeping is async, a 1-frame lag is fine) -----
        // The prefetch window is a FIXED number of rows, never raw geometry, so a bad occluded size can't
        // blow it up. (App-code takeaway: bound the read-ahead by rows, like the viewer's PREFETCH_RADIUS.)
        let first_row = (self.scroll_y / row_h).floor() as isize;
        let vis_rows = ((view_h / row_h).ceil() as isize).clamp(1, 40);
        let last_row = first_row + vis_rows;
        let clampidx = |row: isize| -> usize { (row.max(0) as usize).saturating_mul(cols).min(n) };
        let tex_start = clampidx(first_row - 1);
        let tex_end = clampidx(last_row + 1);
        let req_end = clampidx(last_row + 3); // a little more look-ahead for requests than for textures

        // 1) drive the worker-pool (lazy: only the wanted window) and 2) the texture window
        self.thumb.request(tex_start..req_end);
        self.sync_textures(&ctx, tex_start..tex_end);

        if !self.first_reported && !self.textures.is_empty() {
            eprintln!(
                "open-to-first-thumbs {:.1} ms",
                self.start.elapsed().as_secs_f64() * 1000.0
            );
            self.first_reported = true;
        }

        // ----- draw (virtualized: paint only the rows in the viewport rect) -----
        let textures = &self.textures;
        let mut scroll = egui::ScrollArea::vertical();
        let benching = self.bench.is_some() && !self.bench_done;
        if benching {
            scroll = scroll.vertical_scroll_offset(self.bench_offset);
        }
        let out = scroll.show_viewport(ui, |ui, viewport| {
            let (area, _) = ui.allocate_exact_size(
                egui::vec2(avail_w - SCROLLBAR_W, total_h),
                egui::Sense::hover(),
            );
            let origin = area.min;
            let painter = ui.painter();
            let fr = (viewport.min.y / row_h).floor().max(0.0) as usize;
            let lr = ((viewport.max.y / row_h).ceil() as usize).min(rows);
            for row in fr..lr {
                for c in 0..cols {
                    let idx = row * cols + c;
                    if idx >= n {
                        break;
                    }
                    let cell = egui::Rect::from_min_size(
                        origin + egui::vec2(c as f32 * CELL, row as f32 * CELL),
                        egui::vec2(CELL, CELL),
                    );
                    draw_cell(painter, cell, idx, textures);
                }
            }
        });
        self.scroll_y = out.state.offset.y;

        // ----- DIAG line once per second (only emitted while frames are actually being produced) -----
        self.frames += 1;
        let since = self.last_diag.elapsed();
        if since >= Duration::from_secs(1) {
            let fps = self.frames as f64 / since.as_secs_f64();
            let (ready, pending, failed) = self.thumb.counts();
            eprintln!(
                "DIAG fps={:.0} thumbs_ready={} inflight={} failed={} textures={} aw={:.0} cols={} reqspan={}",
                fps,
                ready,
                pending,
                failed,
                self.textures.len(),
                avail_w,
                cols,
                req_end - tex_start
            );
            self.frames = 0;
            self.last_diag = Instant::now();
        }

        // ----- bench-scroll: one row per frame, record CPU-build ms, exit after N (or at the end) -----
        if benching {
            self.bench_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            self.bench_frames += 1;
            self.bench_offset = (self.bench_offset + row_h).min((total_h - view_h).max(0.0));
            let at_end = self.bench_offset >= (total_h - view_h - 1.0).max(0.0);
            if self.bench_frames >= self.bench.unwrap() || at_end {
                self.bench_done = true;
                let v = &self.bench_ms;
                let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
                let min = v.iter().cloned().fold(f64::INFINITY, f64::min);
                let max = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                let line = format!(
                    "BENCH grid-scroll frames={} build_ms(mean/min/max)={:.3}/{:.3}/{:.3} cols={} rows={}",
                    v.len(),
                    mean,
                    min,
                    max,
                    cols,
                    rows
                );
                println!("{line}");
                eprintln!("{line}");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint(); // keep the bench frames coming
            }
        }
    }
}

fn draw_cell(
    painter: &egui::Painter,
    cell: egui::Rect,
    idx: usize,
    textures: &HashMap<usize, egui::TextureHandle>,
) {
    let inner = cell.shrink(6.0);
    match textures.get(&idx) {
        Some(tex) => {
            painter.rect_filled(inner, 4.0, egui::Color32::from_gray(24));
            let ts = tex.size_vec2();
            let fit = (inner.width() / ts.x).min(inner.height() / ts.y);
            let disp = ts * fit;
            let r = egui::Rect::from_center_size(inner.center(), disp);
            painter.image(
                tex.id(),
                r,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        None => {
            // loading placeholder
            painter.rect_filled(inner, 4.0, egui::Color32::from_gray(44));
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------------------------------

const IMG_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "svg", "svgz", "heic", "heif",
    "hif", "avif",
];

fn scan_dir(root: &PathBuf) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .max_depth(1)
        .same_file_system(true)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|s| IMG_EXTS.contains(&s.to_ascii_lowercase().as_str()))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files
}

fn main() -> eframe::Result<()> {
    let mut dir: Option<PathBuf> = None;
    let mut bench: Option<usize> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--bench-scroll" => bench = args.next().and_then(|s| s.parse().ok()),
            _ if !a.starts_with("--") => dir = Some(PathBuf::from(a)),
            _ => {}
        }
    }
    let dir = dir.unwrap_or_else(|| {
        eprintln!("usage: blik-grid-spike <dir> [--bench-scroll N]");
        std::process::exit(2);
    });

    let t = Instant::now();
    let paths = scan_dir(&dir);
    let n = paths.len();
    eprintln!(
        "open-to-scan {:.1} ms  {} images  app_id=BlikGridSpike",
        t.elapsed().as_secs_f64() * 1000.0,
        n
    );
    if n == 0 {
        eprintln!("no images found in {}", dir.display());
        std::process::exit(1);
    }
    let paths: Arc<[PathBuf]> = Arc::from(paths);

    // bench can never hang: a watchdog kills the process if the run does not finish in time.
    if bench.is_some() {
        thread::spawn(|| {
            thread::sleep(Duration::from_secs(30));
            eprintln!("BENCH watchdog: timeout, forcing exit");
            std::process::exit(3);
        });
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_app_id("BlikGridSpike")
            .with_title("blik s1 grid spike"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "blik s1 grid spike",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, paths, bench)))),
    )
}
