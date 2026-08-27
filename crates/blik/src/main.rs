//! blik - v0.1.x viewer (walking skeleton + the O-1 input architecture).
//!
//! `blik [--config PATH] <path>`: `<path>` is an image FILE (opens positioned at it) or a DIRECTORY (opens
//! the first image). Scan the folder, open fit-to-window (upright via EXIF), riffle with a background
//! prefetch window so navigation is instant, basic zoom/pan. Reactive GPU render (egui/eframe, the vendored
//! PR #8398 fork - reactive, ~0% idle/occluded on Wayland).
//!
//! Keys route through blik-core's command keymap (DESIGN O-1). Defaults: arrows / hjkl / Space / Backspace
//! navigate, Home/End (g / shift+g) first/last, +/- zoom, f (or 0) fit, Shift+arrows pan, q/Esc quit.
//! Override under `[keys.viewer]` in `${XDG_CONFIG_HOME:-~/.config}/blik/config.toml`, or `--config PATH`.
//!
//! `blik --selftest <path>`: headless - drive the scan + prefetch loop with no window and print per-image
//! ready latency. Validates the integration seam where a display is not available.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use blik_core::{
    base_scale, scan_dir, Command, Key, KeyChord, Keymap, Mode, Mods, Prefetcher, ScaleMode,
    Source, ViewState,
};

/// How many neighbors on each side the prefetch worker decodes ahead.
const PREFETCH_RADIUS: usize = 3;
/// Pixels moved per keyboard pan step.
const PAN_STEP: f32 = 60.0;

struct App {
    sources: Arc<[Source]>,
    prefetch: Prefetcher,
    current: usize,
    view: ViewState,
    keymap: Keymap,
    mode: Mode,
    /// The uploaded texture and which index / dimensions it holds.
    tex: Option<egui::TextureHandle>,
    /// (image index, frame index) the current texture holds.
    tex_key: Option<(usize, usize)>,
    tex_dims: (u32, u32),
    /// Animation clock: elapsed = anim_offset_ms + (playing ? since anim_base : 0).
    anim_base: Instant,
    anim_offset_ms: u32,
    playing: bool,
    /// Which index the window title currently reflects.
    title_index: Option<usize>,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        sources: Arc<[Source]>,
        start: usize,
        keymap: Keymap,
    ) -> Self {
        // Wake the UI (a repaint) whenever a background decode lands - keeps idle CPU at ~0.
        let ctx = cc.egui_ctx.clone();
        let prefetch = Prefetcher::new(Arc::clone(&sources), PREFETCH_RADIUS, move || {
            ctx.request_repaint()
        });
        prefetch.focus(start);
        App {
            sources,
            prefetch,
            current: start,
            view: ViewState::default(),
            keymap,
            mode: Mode::Viewer,
            tex: None,
            tex_key: None,
            tex_dims: (0, 0),
            anim_base: Instant::now(),
            anim_offset_ms: 0,
            playing: true,
            title_index: None,
        }
    }

    /// Move to `next`, reset the view to fit, and tell the prefetch worker to re-center.
    fn go(&mut self, next: usize) {
        if next != self.current {
            self.current = next;
            self.view.reset();
            self.anim_base = Instant::now();
            self.anim_offset_ms = 0;
            self.playing = true;
            self.prefetch.focus(next);
        }
    }

    /// Run one named command - the key -> command -> fn seam (DESIGN O-1).
    fn execute(&mut self, cmd: Command, ctx: &egui::Context) {
        let last = self.sources.len().saturating_sub(1);
        match cmd {
            Command::Next => self.go((self.current + 1).min(last)),
            Command::Prev => self.go(self.current.saturating_sub(1)),
            Command::First => self.go(0),
            Command::Last => self.go(last),
            Command::ZoomIn => self.view.zoom_by(1.1),
            Command::ZoomOut => self.view.zoom_by(1.0 / 1.1),
            Command::Fit => self.view.reset(),
            Command::ScaleFit => self.view.set_mode(ScaleMode::Fit),
            Command::ScaleFill => self.view.set_mode(ScaleMode::Fill),
            Command::ScaleActual => self.view.set_mode(ScaleMode::Actual),
            Command::ScaleWidth => self.view.set_mode(ScaleMode::Width),
            Command::ScaleHeight => self.view.set_mode(ScaleMode::Height),
            Command::RotateCW => self.view.rotate_cw(),
            Command::RotateCCW => self.view.rotate_ccw(),
            Command::TogglePlay => self.toggle_play(),
            Command::PanLeft => self.view.pan_by(-PAN_STEP, 0.0),
            Command::PanRight => self.view.pan_by(PAN_STEP, 0.0),
            Command::PanUp => self.view.pan_by(0.0, -PAN_STEP),
            Command::PanDown => self.view.pan_by(0.0, PAN_STEP),
            Command::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Elapsed milliseconds into the current image's animation clock.
    fn elapsed_ms(&self) -> u32 {
        let running = if self.playing {
            self.anim_base.elapsed().as_millis() as u32
        } else {
            0
        };
        self.anim_offset_ms.saturating_add(running)
    }

    /// Pause/resume animation, banking elapsed time on pause.
    fn toggle_play(&mut self) {
        if self.playing {
            self.anim_offset_ms = self
                .anim_offset_ms
                .saturating_add(self.anim_base.elapsed().as_millis() as u32);
            self.playing = false;
        } else {
            self.anim_base = Instant::now();
            self.playing = true;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // --- input: turn this frame's key presses into chords, look each up, run its command ---
        let chords: Vec<KeyChord> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|ev| match ev {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } => to_core_key(*key).map(|k| KeyChord::new(k, to_core_mods(*modifiers))),
                    _ => None,
                })
                .collect()
        });
        for chord in chords {
            if let Some(cmd) = self.keymap.lookup(self.mode, &chord) {
                self.execute(cmd, &ctx);
                if matches!(cmd, Command::Quit) {
                    return;
                }
            }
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

        // --- resolve the current image's active frame + upload it if changed ---
        let frames = self.prefetch.get(self.current);
        let have_tex = frames.is_some();
        if let Some(frames) = &frames {
            let elapsed = self.elapsed_ms();
            let fidx = frames.frame_at(elapsed);
            if self.tex_key != Some((self.current, fidx)) {
                let img = &frames.frames[fidx].image;
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width as usize, img.height as usize],
                    &img.rgba,
                );
                self.tex = Some(ctx.load_texture("current", color, egui::TextureOptions::LINEAR));
                self.tex_key = Some((self.current, fidx));
                self.tex_dims = (img.width, img.height);
            }
            // Reactive animation: wake exactly at the next frame boundary (a still image never does).
            if self.playing && frames.is_animated() {
                let next = frames.ms_to_next_frame(elapsed).clamp(1, 1000);
                ctx.request_repaint_after(Duration::from_millis(next as u64));
            }
        }

        // --- paint ---
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(0x20, 0x20, 0x24));

        if have_tex {
            let tex = self.tex.as_ref().unwrap();
            let (w, h) = self.tex_dims;
            // Base scale uses rotation-adjusted dims so a rotated portrait still fits the viewport.
            let (fw, fh) = if self.view.rotation_swaps_axes() {
                (h, w)
            } else {
                (w, h)
            };
            let scale =
                base_scale(self.view.mode, fw, fh, rect.width(), rect.height()) * self.view.zoom;
            let half = egui::vec2(w as f32, h as f32) * (scale * 0.5);
            let center = rect.center() + egui::vec2(self.view.pan.0, self.view.pan.1);
            let angle = self.view.rotation_quarters as f32 * std::f32::consts::FRAC_PI_2;
            draw_image_quad(painter, tex.id(), center, half, angle);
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

/// Map an egui key to blik-core's toolkit-agnostic `Key`. Unmapped keys return `None` (ignored). This is
/// the egui-specific half of the input seam; a TUI front-end writes its own version.
fn to_core_key(k: egui::Key) -> Option<Key> {
    use egui::Key as E;
    Some(match k {
        E::ArrowLeft => Key::Left,
        E::ArrowRight => Key::Right,
        E::ArrowUp => Key::Up,
        E::ArrowDown => Key::Down,
        E::Space => Key::Space,
        E::Enter => Key::Enter,
        E::Escape => Key::Esc,
        E::Backspace => Key::Backspace,
        E::Tab => Key::Tab,
        E::Home => Key::Home,
        E::End => Key::End,
        E::PageUp => Key::PageUp,
        E::PageDown => Key::PageDown,
        E::Plus => Key::Plus,
        E::Minus => Key::Minus,
        E::Equals => Key::Equals,
        E::Num0 => Key::Char('0'),
        E::Num1 => Key::Char('1'),
        E::Num2 => Key::Char('2'),
        E::Num3 => Key::Char('3'),
        E::Num4 => Key::Char('4'),
        E::Num5 => Key::Char('5'),
        E::Num6 => Key::Char('6'),
        E::Num7 => Key::Char('7'),
        E::Num8 => Key::Char('8'),
        E::Num9 => Key::Char('9'),
        E::A => Key::Char('a'),
        E::B => Key::Char('b'),
        E::C => Key::Char('c'),
        E::D => Key::Char('d'),
        E::E => Key::Char('e'),
        E::F => Key::Char('f'),
        E::G => Key::Char('g'),
        E::H => Key::Char('h'),
        E::I => Key::Char('i'),
        E::J => Key::Char('j'),
        E::K => Key::Char('k'),
        E::L => Key::Char('l'),
        E::M => Key::Char('m'),
        E::N => Key::Char('n'),
        E::O => Key::Char('o'),
        E::P => Key::Char('p'),
        E::Q => Key::Char('q'),
        E::R => Key::Char('r'),
        E::S => Key::Char('s'),
        E::T => Key::Char('t'),
        E::U => Key::Char('u'),
        E::V => Key::Char('v'),
        E::W => Key::Char('w'),
        E::X => Key::Char('x'),
        E::Y => Key::Char('y'),
        E::Z => Key::Char('z'),
        E::F1 => Key::F(1),
        E::F2 => Key::F(2),
        E::F3 => Key::F(3),
        E::F4 => Key::F(4),
        E::F5 => Key::F(5),
        E::F6 => Key::F(6),
        E::F7 => Key::F(7),
        E::F8 => Key::F(8),
        E::F9 => Key::F(9),
        E::F10 => Key::F(10),
        E::F11 => Key::F(11),
        E::F12 => Key::F(12),
        _ => return None,
    })
}

/// Map egui modifiers to blik-core's. egui does not report the Linux Super/Logo key, so `super_` stays false.
fn to_core_mods(m: egui::Modifiers) -> Mods {
    Mods {
        ctrl: m.ctrl,
        alt: m.alt,
        shift: m.shift,
        super_: false,
    }
}

/// Draw a textured quad centered at `center` with half-extents `half`, rotated by `angle` radians. A mesh
/// (not `Painter::image`) so 90-degree view rotation is a transform on the once-uploaded texture (D-5b),
/// never a re-decode.
fn draw_image_quad(
    painter: &egui::Painter,
    tex: egui::TextureId,
    center: egui::Pos2,
    half: egui::Vec2,
    angle: f32,
) {
    let (sin, cos) = angle.sin_cos();
    let corner = |dx: f32, dy: f32| {
        egui::pos2(
            center.x + dx * cos - dy * sin,
            center.y + dx * sin + dy * cos,
        )
    };
    let white = egui::Color32::WHITE;
    let vert = |pos: egui::Pos2, uv: egui::Pos2| egui::epaint::Vertex {
        pos,
        uv,
        color: white,
    };
    let mut mesh = egui::Mesh::with_texture(tex);
    mesh.vertices
        .push(vert(corner(-half.x, -half.y), egui::pos2(0.0, 0.0)));
    mesh.vertices
        .push(vert(corner(half.x, -half.y), egui::pos2(1.0, 0.0)));
    mesh.vertices
        .push(vert(corner(half.x, half.y), egui::pos2(1.0, 1.0)));
    mesh.vertices
        .push(vert(corner(-half.x, half.y), egui::pos2(0.0, 1.0)));
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(mesh);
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

/// Resolve a CLI path into (sorted image list, start index). A directory -> its images from index 0. A file
/// -> its directory's images, positioned at the file (index 0 if the file itself is not an image).
fn resolve_target(target: &Path) -> Result<(Vec<PathBuf>, usize), String> {
    if target.is_dir() {
        Ok((scan_dir(target), 0))
    } else if target.is_file() {
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let files = scan_dir(parent);
        let start = files
            .iter()
            .position(|f| f.as_path() == target)
            .or_else(|| {
                let ct = target.canonicalize().ok()?;
                files
                    .iter()
                    .position(|f| f.canonicalize().ok().as_deref() == Some(ct.as_path()))
            })
            .unwrap_or(0);
        Ok((files, start))
    } else {
        Err(format!("not found: {}", target.display()))
    }
}

fn main() -> eframe::Result<()> {
    // `blik init` seeds the user config with the complete defaults (explicit, opt-in - never automatic).
    if std::env::args().nth(1).as_deref() == Some("init") {
        use blik_core::config::InitResult;
        match blik_core::config::init() {
            InitResult::Written(p) => println!("blik: wrote {}", p.display()),
            InitResult::Exists(p) => {
                println!(
                    "blik: config already exists at {} (not overwritten)",
                    p.display()
                )
            }
            InitResult::Failed(e) => {
                eprintln!("blik: init failed: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // Pacnew-style notice: if the shipped defaults changed and a user config exists, write config.toml.new.
    if let Some(new_path) = blik_core::config::maybe_write_template_update() {
        eprintln!(
            "blik: config defaults changed - wrote {}; diff + merge, then delete it",
            new_path.display()
        );
    }

    let mut selftest = false;
    let mut config_path: Option<PathBuf> = None;
    let mut path_arg: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--selftest" => selftest = true,
            "--config" => config_path = args.next().map(PathBuf::from),
            s if !s.starts_with('-') => path_arg = Some(PathBuf::from(s)),
            _ => {}
        }
    }
    let target = match path_arg {
        Some(p) => p,
        None => {
            eprintln!("usage: blik [--config PATH] [--selftest] <file-or-dir>");
            std::process::exit(2);
        }
    };

    let (files, start) = resolve_target(&target).unwrap_or_else(|e| {
        eprintln!("blik: {e}");
        std::process::exit(2);
    });
    if files.is_empty() {
        eprintln!("blik: no images at {}", target.display());
        std::process::exit(1);
    }
    eprintln!("blik: {} images (start {})", files.len(), start);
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

    // Keymap: built-in defaults, then config overrides. A broken config warns but never blocks the viewer.
    let loaded = blik_core::config::load(config_path.as_deref());
    for w in &loaded.warnings {
        eprintln!("blik: {w}");
    }
    let keymap = loaded.keymap;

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
        Box::new(move |cc| Ok(Box::new(App::new(cc, sources, start, keymap)))),
    )
}
