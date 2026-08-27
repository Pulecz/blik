//! blik - v0.1 walking skeleton.
//!
//! `blik <dir>`: scan a folder, open the first image fit-to-window (upright via EXIF), riffle next/prev
//! with a background prefetch window so navigation is instant, basic zoom/pan. Reactive GPU render
//! (egui/eframe, the vendored PR #8398 fork - reactive, ~0% idle/occluded on Wayland).
//!
//! Keys: Right/Space next, Left/Backspace prev, +/- or scroll zoom, drag pan, f fit, q/Esc quit.
//!
//! `blik --selftest <dir>`: headless - drive the scan + prefetch + handoff loop with no window and print
//! per-image ready latency. Validates the integration seam where a display is not available.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;

use blik_core::{fit_scale, scan_dir, Prefetcher, Source, ViewState};

/// How many neighbors on each side the prefetch worker decodes ahead.
const PREFETCH_RADIUS: usize = 3;

struct App {
    sources: Arc<[Source]>,
    prefetch: Prefetcher,
    current: usize,
    view: ViewState,
    /// The uploaded texture and which index / dimensions it holds.
    tex: Option<egui::TextureHandle>,
    tex_index: Option<usize>,
    tex_dims: (u32, u32),
    /// Which index the window title currently reflects.
    title_index: Option<usize>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, sources: Arc<[Source]>) -> Self {
        // Wake the UI (a repaint) whenever a background decode lands - keeps idle CPU at ~0.
        let ctx = cc.egui_ctx.clone();
        let prefetch = Prefetcher::new(Arc::clone(&sources), PREFETCH_RADIUS, move || {
            ctx.request_repaint()
        });
        prefetch.focus(0);
        App {
            sources,
            prefetch,
            current: 0,
            view: ViewState::default(),
            tex: None,
            tex_index: None,
            tex_dims: (0, 0),
            title_index: None,
        }
    }

    /// Move to `next`, reset the view to fit, and tell the prefetch worker to re-center.
    fn go(&mut self, next: usize) {
        if next != self.current {
            self.current = next;
            self.view.reset();
            self.prefetch.focus(next);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let last = self.sources.len().saturating_sub(1);

        // --- keyboard intents (gathered inside the input closure, acted on after) ---
        let (mut next, mut prev, mut zoom_in, mut zoom_out, mut fit, mut quit) =
            (false, false, false, false, false, false);
        ctx.input(|i| {
            next = i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::Space);
            prev = i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::Backspace);
            zoom_in = i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals);
            zoom_out = i.key_pressed(egui::Key::Minus);
            fit = i.key_pressed(egui::Key::F);
            quit = i.key_pressed(egui::Key::Q) || i.key_pressed(egui::Key::Escape);
        });
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if next {
            self.go((self.current + 1).min(last));
        }
        if prev {
            self.go(self.current.saturating_sub(1));
        }
        if zoom_in {
            self.view.zoom_by(1.1);
        }
        if zoom_out {
            self.view.zoom_by(1.0 / 1.1);
        }
        if fit {
            self.view.reset();
        }

        // --- draw region: reserve it so drag = pan and scroll = zoom ---
        let rect = ui.max_rect();
        let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        if resp.dragged() {
            let d = resp.drag_delta();
            self.view.pan_by(d.x, d.y);
        }
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 && resp.hovered() {
            self.view.zoom_by(1.0 + scroll * 0.0015);
        }

        // --- upload the current image once it is decoded ---
        if self.tex_index != Some(self.current) {
            if let Some(img) = self.prefetch.get(self.current) {
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width as usize, img.height as usize],
                    &img.rgba,
                );
                self.tex = Some(ctx.load_texture("current", color, egui::TextureOptions::LINEAR));
                self.tex_index = Some(self.current);
                self.tex_dims = (img.width, img.height);
            }
        }

        // --- paint ---
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(0x20, 0x20, 0x24));

        if self.tex_index == Some(self.current) {
            let tex = self.tex.as_ref().unwrap();
            let (w, h) = self.tex_dims;
            let fit_s = fit_scale(w, h, rect.width(), rect.height());
            let disp = egui::vec2(w as f32, h as f32) * (fit_s * self.view.zoom);
            let center = rect.center() + egui::vec2(self.view.pan.0, self.view.pan.1);
            let img_rect = egui::Rect::from_center_size(center, disp);
            painter.image(
                tex.id(),
                img_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        } else {
            // Not decoded yet (or failed). The worker will wake us when it lands; no continuous repaint.
            let msg = match self.prefetch.error(self.current) {
                Some(err) => format!("{}: {err}", self.sources[self.current].label()),
                None => format!("decoding {}/{} ...", self.current + 1, self.sources.len()),
            };
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                msg,
                egui::FontId::proportional(18.0),
                egui::Color32::from_gray(180),
            );
        }

        // --- window title reflects the current image ---
        if self.title_index != Some(self.current) {
            let title = format!(
                "blik - {} ({}/{})",
                self.sources[self.current].label(),
                self.current + 1,
                self.sources.len()
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
            self.title_index = Some(self.current);
        }
    }
}

/// Headless validation of the scan + prefetch loop (no window). Focuses each of the first `n` indices in
/// turn and measures how long until it is ready. `dwell_ms` models the user pausing to look at each image
/// (browse), which lets the worker run ahead; 0 means scrubbing as fast as decode allows (worst case).
fn run_selftest(sources: Arc<[Source]>, n: usize, dwell_ms: u64) {
    use std::time::{Duration, Instant};
    let mode = if dwell_ms > 0 { "browse" } else { "scrub" };
    let pf = Prefetcher::new(Arc::clone(&sources), PREFETCH_RADIUS, || {});
    let n = n.min(sources.len());
    let mut worst = 0.0_f64;
    for i in 0..n {
        let t = Instant::now();
        pf.focus(i);
        loop {
            if pf.get(i).is_some() {
                break;
            }
            if let Some(e) = pf.error(i) {
                println!("  [{}/{}] {} FAILED: {e}", i + 1, n, sources[i].label());
                break;
            }
            if t.elapsed() > Duration::from_secs(30) {
                println!("  [{}/{}] {} TIMEOUT", i + 1, n, sources[i].label());
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        worst = worst.max(ms);
        println!(
            "  [{}/{}] {} ready in {:.1} ms",
            i + 1,
            n,
            sources[i].label(),
            ms
        );
        if dwell_ms > 0 {
            std::thread::sleep(Duration::from_millis(dwell_ms));
        }
    }
    println!("selftest ({mode}): {n} images, worst {worst:.1} ms");
}

/// Validate the in-flight handoff: fire several focus jumps WITHOUT waiting, then time until the newest is
/// ready. The worker must abandon the stale window and prioritize the latest focus (newest wins).
fn run_race(sources: Arc<[Source]>) {
    use std::time::{Duration, Instant};
    let len = sources.len();
    if len < 3 {
        return;
    }
    let pf = Prefetcher::new(Arc::clone(&sources), PREFETCH_RADIUS, || {});
    let targets = [0usize, len / 2, len - 2];
    let final_idx = targets[targets.len() - 1];
    let t = Instant::now();
    for &i in &targets {
        pf.focus(i);
    }
    loop {
        if pf.get(final_idx).is_some() || pf.error(final_idx).is_some() {
            break;
        }
        if t.elapsed() > Duration::from_secs(30) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    println!(
        "race: focus {:?} rapid -> newest ({}) ready in {:.1} ms",
        targets,
        final_idx,
        t.elapsed().as_secs_f64() * 1000.0
    );
}

fn main() -> eframe::Result<()> {
    let mut selftest = false;
    let mut dir: Option<PathBuf> = None;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--selftest" => selftest = true,
            s if !s.starts_with('-') => dir = Some(PathBuf::from(s)),
            _ => {}
        }
    }
    let dir = match dir {
        Some(d) => d,
        None => {
            eprintln!("usage: blik [--selftest] <dir>");
            std::process::exit(2);
        }
    };
    if !dir.is_dir() {
        eprintln!("blik: not a directory: {}", dir.display());
        std::process::exit(2);
    }

    let files = scan_dir(&dir);
    if files.is_empty() {
        eprintln!("blik: no images in {}", dir.display());
        std::process::exit(1);
    }
    eprintln!("blik: {} images in {}", files.len(), dir.display());
    let sources: Arc<[Source]> = files
        .into_iter()
        .map(Source::File)
        .collect::<Vec<_>>()
        .into();

    if selftest {
        println!("=== browse (dwell 150ms: prefetch runs ahead -> should be near-zero) ===");
        run_selftest(Arc::clone(&sources), 20, 150);
        println!("=== scrub (no dwell: worst case ~ one decode each) ===");
        run_selftest(Arc::clone(&sources), 20, 0);
        println!("=== race (rapid focus jumps: in-flight handoff, newest wins) ===");
        run_race(sources);
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_app_id("blik")
            .with_title("blik"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "blik",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, sources)))),
    )
}
