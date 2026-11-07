//! Spike S28 (T-171): the collage's cells as playing tiles over one list, against D-226's tiles.
//!
//! Started from S27's source (spikes/video_tiles, spike to spike; nothing here goes into crates/).
//! The command line is ONE list of 2N clips; N cells (6: 3 x 2), each its own libmpv core
//! (`vo=libmpv`, `hwdec=auto-safe`, `keep-open=no`, `idle=yes`) and render context, as S27. Two
//! ways for a cell to go on at the end of its clip:
//! - `--mode tiles` (D-226, blik's tiles): cell i's core gets its own playlist, entries i and i + N
//!   (`loadfile` + `loadfile append`); mpv moves on by itself.
//! - `--mode cells` (T-171, the collage's cells of one list): cell i's core loads entry i; at its
//!   END_FILE (reason eof) its event thread loads entry i + N, as a host that walks one list would.
//!
//! Each core's events print with a time (`spike: tile I end-file|start-file|playback-restart MS`), so
//! run.py measures the switch gap (end-file -> the next playback-restart). Sockets as S27.
//!
//! Spike code, never promoted (CLAUDE.md, SPIKE GATE).
//!
//! usage: blik-collage-cells-spike --mode tiles|cells [--sound all|focused] --ipc-dir DIR CLIP...

mod ffi;

use eframe::egui;
use eframe::glow::{self, HasContext};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn err(code: i32) -> String {
    // SAFETY: libmpv returns a static string for any code
    unsafe { CStr::from_ptr(ffi::mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned()
}

/// A core's handle, handed to its event thread (libmpv's client API is thread-safe).
#[derive(Clone, Copy)]
struct Handle(*mut ffi::mpv_handle);
// SAFETY: libmpv allows any thread to call the client API on a handle until it is destroyed; the
// window thread destroys each handle only after its event thread has ended (`on_exit`).
unsafe impl Send for Handle {}

impl Handle {
    /// The pointer, through a method so a closure moves the whole (Send) `Handle`, not its field.
    fn raw(self) -> *mut ffi::mpv_handle {
        self.0
    }

    fn command(self, args: &[&str]) -> i32 {
        let owned: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        // SAFETY: a live handle and a NULL-terminated array of NUL-terminated strings
        unsafe { ffi::mpv_command(self.0, ptrs.as_mut_ptr()) }
    }
}

/// What libmpv's update callback touches: a "new frame" flag and the window to wake.
struct Wake {
    pending: AtomicBool,
    ctx: egui::Context,
}

/// # Safety
/// `ctx` is a leaked `Wake` registered with `mpv_render_context_set_update_callback`.
unsafe extern "C" fn on_update(ctx: *mut c_void) {
    // SAFETY: see above; the `Wake` lives for the process
    let w = unsafe { &*(ctx as *const Wake) };
    w.pending.store(true, Ordering::Release);
    // one frame per update, never egui's settle frame (blik journal 0226, the GUI KB's lesson)
    w.ctx.request_repaint_after(Duration::from_millis(1));
}

struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    id: egui::TextureId,
    size: (i32, i32),
}

struct Tile {
    h: Handle,
    rc: *mut ffi::mpv_render_context,
    wake: &'static Wake,
    target: Option<Target>,
    events: Option<std::thread::JoinHandle<()>>,
    renders: u64,
    render_us_max: u128,
}

struct Tiles {
    gl: Arc<glow::Context>,
    tiles: Vec<Tile>,
    t0: Instant,
}

type ProcFn<'a> = &'a dyn Fn(&CStr) -> *const c_void;

unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` points at a `ProcFn` that outlives `mpv_render_context_create`
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

/// A core for tile `i`: its options, its socket, looping, and its sound on or muted.
fn core(i: usize, ipc_dir: &std::path::Path, sound: bool) -> Result<Handle, String> {
    // SAFETY: plain constructor; null on failure
    let h = unsafe { ffi::mpv_create() };
    if h.is_null() {
        return Err("mpv_create failed".into());
    }
    let sock = ipc_dir.join(format!("tile-{i}.sock"));
    let sock = sock.to_string_lossy().into_owned();
    let name = format!("collage-cells-{i}");
    let opts: [(&str, &str); 10] = [
        ("vo", "libmpv"),
        ("hwdec", "auto-safe"),
        // blik's choice on a box without NVIDIA's driver (D-195): load only the vaapi interop
        ("gpu-hwdec-interop", "vaapi"),
        // no loop: each cell goes on to its next entry (the mode decides who loads it)
        ("keep-open", "no"),
        ("idle", "yes"),
        ("terminal", "no"),
        ("input-ipc-server", &sock),
        ("audio-client-name", &name),
        ("mute", if sound { "no" } else { "yes" }),
        ("config", "no"),
    ];
    for (k, v) in opts {
        let (kc, vc) = (CString::new(k).unwrap(), CString::new(v).unwrap());
        // SAFETY: a live handle, NUL-terminated strings
        let r = unsafe { ffi::mpv_set_option_string(h, kc.as_ptr(), vc.as_ptr()) };
        if r < 0 {
            // SAFETY: not yet shared
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("tile {i}: option {k}={v}: {}", err(r)));
        }
    }
    // SAFETY: a configured handle
    let r = unsafe { ffi::mpv_initialize(h) };
    if r < 0 {
        // SAFETY: not yet shared
        unsafe { ffi::mpv_terminate_destroy(h) };
        return Err(format!("tile {i}: initialize: {}", err(r)));
    }
    Ok(Handle(h))
}

/// Each core's events until it shuts down (run.py's `quit` on any socket closes the window).
/// `next`: cells mode, the entry this cell loads at its first end (the host walking one list).
fn event_thread(
    i: usize,
    h: Handle,
    ctx: egui::Context,
    t0: Instant,
    mut next: Option<String>,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name(format!("tile-{i}-events"))
        .spawn(move || loop {
            // SAFETY: the handle lives until this thread has ended (`on_exit` joins it first)
            let ev = unsafe { &*ffi::mpv_wait_event(h.raw(), 1.0) };
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            match ev.event_id {
                ffi::EVENT_START_FILE => println!("spike: tile {i} start-file {ms:.1}"),
                ffi::EVENT_END_FILE => {
                    // SAFETY: an END_FILE event's data is an mpv_event_end_file
                    let reason = unsafe { (*(ev.data as *const ffi::mpv_event_end_file)).reason };
                    println!("spike: tile {i} end-file {reason} {ms:.1}");
                    if reason == ffi::END_FILE_REASON_EOF {
                        if let Some(clip) = next.take() {
                            // the event thread may call the client API (never the render thread)
                            let r = h.command(&["loadfile", &clip]);
                            let ms = t0.elapsed().as_secs_f64() * 1000.0;
                            println!("spike: tile {i} loadfile-next {r} {ms:.1}");
                        }
                    }
                }
                ffi::EVENT_FILE_LOADED => println!("spike: tile {i} file-loaded {ms:.1}"),
                ffi::EVENT_PLAYBACK_RESTART => println!("spike: tile {i} playback-restart {ms:.1}"),
                ffi::EVENT_SHUTDOWN => {
                    println!("spike: tile {i} shutdown {ms:.1}");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                _ => {}
            }
        })
        .expect("event thread")
}

impl Tiles {
    fn new(
        cc: &eframe::CreationContext<'_>,
        clips: &[String],
        ipc_dir: &std::path::Path,
        sound: &str,
        cells_mode: bool,
    ) -> Result<Tiles, Box<dyn std::error::Error + Send + Sync>> {
        let t0 = Instant::now();
        let gl = cc
            .gl
            .clone()
            .ok_or("eframe gave no glow context (run on glow)")?;
        let gpa_arc = cc
            .get_proc_address
            .clone()
            .ok_or("eframe gave no get_proc_address")?;
        let gpa: ProcFn<'_> = &*gpa_arc;
        use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        // VA-API's interop builds its display from the Wayland display (render.h: WL_DISPLAY)
        let wl = match cc.display_handle().map(|d| d.as_raw()) {
            Ok(RawDisplayHandle::Wayland(h)) => h.display.as_ptr(),
            _ => return Err("not a Wayland display".into()),
        };
        // SAFETY: a plain GL query on the current context
        let renderer = unsafe { gl.get_parameter_string(glow::RENDERER) };
        let n = clips.len() / 2;
        let mode = if cells_mode { "cells" } else { "tiles" };
        println!("spike: gl {renderer}; {n} cells over {} entries, mode {mode}, sound {sound}", clips.len());
        let mut tiles = Vec::new();
        for (i, clip) in clips[..n].iter().enumerate() {
            let second = &clips[i + n];
            let h = core(i, ipc_dir, sound == "all" || i == 0)?;
            let mut init = ffi::mpv_opengl_init_params {
                get_proc_address: Some(get_proc),
                get_proc_address_ctx: (&gpa as *const ProcFn<'_>) as *mut c_void,
            };
            let api = CString::new("opengl").unwrap();
            let mut params = [
                ffi::mpv_render_param {
                    type_: ffi::PARAM_API_TYPE,
                    data: api.as_ptr() as *mut c_void,
                },
                ffi::mpv_render_param {
                    type_: ffi::PARAM_WL_DISPLAY,
                    data: wl,
                },
                ffi::mpv_render_param {
                    type_: ffi::PARAM_OPENGL_INIT_PARAMS,
                    data: (&mut init as *mut ffi::mpv_opengl_init_params).cast(),
                },
                ffi::mpv_render_param {
                    type_: ffi::PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
            ];
            let mut rc: *mut ffi::mpv_render_context = std::ptr::null_mut();
            // SAFETY: an initialized core; libmpv loads its GL functions during this call
            let r = unsafe { ffi::mpv_render_context_create(&mut rc, h.0, params.as_mut_ptr()) };
            if r < 0 {
                return Err(format!("tile {i}: render_context_create: {}", err(r)).into());
            }
            let wake: &'static Wake = Box::leak(Box::new(Wake {
                pending: AtomicBool::new(false),
                ctx: cc.egui_ctx.clone(),
            }));
            // SAFETY: a live render context; `wake` lives for the process
            unsafe {
                ffi::mpv_render_context_set_update_callback(
                    rc,
                    Some(on_update),
                    wake as *const Wake as *mut c_void,
                )
            };
            let next = cells_mode.then(|| second.clone());
            let events = event_thread(i, h, cc.egui_ctx.clone(), t0, next);
            let r = h.command(&["loadfile", clip]);
            // tiles mode (D-226): the second entry in the core's own playlist
            let r2 = if cells_mode {
                0
            } else {
                h.command(&["loadfile", second, "append"])
            };
            println!(
                "spike: tile {i} loadfile {r} {r2} {:.1}",
                t0.elapsed().as_secs_f64() * 1000.0
            );
            tiles.push(Tile {
                h,
                rc,
                wake,
                target: None,
                events: Some(events),
                renders: 0,
                render_us_max: 0,
            });
        }
        Ok(Tiles { gl, tiles, t0 })
    }
}

/// The grid for `n` tiles: columns and rows, as square as the count allows (6: 3 x 2).
fn grid(n: usize) -> (usize, usize) {
    let cols = (n as f64).sqrt().ceil().max(1.0) as usize;
    (cols, n.div_ceil(cols).max(1))
}

fn target<'t>(
    gl: &glow::Context,
    frame: &mut eframe::Frame,
    tile: &'t mut Tile,
    size: (i32, i32),
) -> &'t Target {
    if tile.target.as_ref().is_some_and(|t| t.size != size) {
        let t = tile.target.take().unwrap();
        // SAFETY: objects of this context, no longer drawn
        unsafe {
            gl.delete_framebuffer(t.fbo);
            gl.delete_texture(t.tex);
        }
    }
    if tile.target.is_none() {
        // SAFETY: plain GL object setup on the current context
        let (tex, fbo) = unsafe {
            let tex = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                size.0,
                size.1,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            let fbo = gl.create_framebuffer().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            (tex, fbo)
        };
        let id = frame.register_native_glow_texture(tex);
        tile.target = Some(Target { fbo, tex, id, size });
        // a new target: draw the current frame into it now
        tile.wake.pending.store(true, Ordering::Release);
    }
    tile.target.as_ref().unwrap()
}

impl eframe::App for Tiles {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let full = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let (cols, rows) = grid(self.tiles.len());
        let cell = egui::vec2(full.width() / cols as f32, full.height() / rows as f32);
        let painter = ui.painter().clone();
        painter.rect_filled(full, 0.0, egui::Color32::BLACK);
        let gl = Arc::clone(&self.gl);
        for (i, tile) in self.tiles.iter_mut().enumerate() {
            let r = egui::Rect::from_min_size(
                full.min + egui::vec2((i % cols) as f32 * cell.x, (i / cols) as f32 * cell.y),
                cell,
            );
            let size = (
                (r.width() * ppp).round() as i32,
                (r.height() * ppp).round() as i32,
            );
            // SAFETY: a live render context; this frame's swap
            unsafe { ffi::mpv_render_context_report_swap(tile.rc) };
            let (fbo, id) = {
                let t = target(&gl, frame, tile, size);
                (t.fbo, t.id)
            };
            if tile.wake.pending.swap(false, Ordering::AcqRel) {
                // SAFETY: a live render context
                let flags = unsafe { ffi::mpv_render_context_update(tile.rc) };
                if flags & ffi::UPDATE_FRAME != 0 {
                    let started = Instant::now();
                    let mut f = ffi::mpv_opengl_fbo {
                        fbo: fbo.0.get() as i32,
                        w: size.0,
                        h: size.1,
                        internal_format: 0,
                    };
                    let (mut flip, mut block): (i32, i32) = (0, 0);
                    let mut rp = [
                        // never wait for a frame's display time on the window thread: six tiles share it
                        ffi::mpv_render_param {
                            type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
                            data: (&mut block as *mut i32).cast(),
                        },
                        ffi::mpv_render_param {
                            type_: ffi::PARAM_OPENGL_FBO,
                            data: (&mut f as *mut ffi::mpv_opengl_fbo).cast(),
                        },
                        ffi::mpv_render_param {
                            type_: ffi::PARAM_FLIP_Y,
                            data: (&mut flip as *mut i32).cast(),
                        },
                        ffi::mpv_render_param {
                            type_: ffi::PARAM_INVALID,
                            data: std::ptr::null_mut(),
                        },
                    ];
                    // SAFETY: a live render context, params valid for the call
                    let rr = unsafe { ffi::mpv_render_context_render(tile.rc, rp.as_mut_ptr()) };
                    // SAFETY: back to the window's framebuffer for egui
                    unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
                    if rr < 0 {
                        eprintln!("spike: tile {i} render: {}", err(rr));
                    } else {
                        tile.renders += 1;
                        tile.render_us_max = tile.render_us_max.max(started.elapsed().as_micros());
                    }
                }
            }
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(id, r, uv, egui::Color32::WHITE);
        }
    }

    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        let secs = self.t0.elapsed().as_secs_f64();
        for (i, tile) in self.tiles.iter_mut().enumerate() {
            println!(
                "spike: tile {i} renders {} ({:.1} a second), longest {:.2} ms",
                tile.renders,
                tile.renders as f64 / secs,
                tile.render_us_max as f64 / 1000.0
            );
            // the GL context is current here; a render context goes before its core
            // SAFETY: a live render context, freed once
            unsafe { ffi::mpv_render_context_free(tile.rc) };
        }
        for tile in &mut self.tiles {
            tile.h.command(&["quit"]);
            if let Some(t) = tile.events.take() {
                let _ = t.join();
            }
            // SAFETY: its render context is freed and its event thread has ended
            unsafe { ffi::mpv_terminate_destroy(tile.h.0) };
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut sound = "all".to_string();
    let mut mode = String::new();
    let mut ipc_dir: Option<PathBuf> = None;
    let mut clips = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--sound" => sound = args.next().ok_or("--sound needs all or focused")?,
            "--mode" => mode = args.next().ok_or("--mode needs tiles or cells")?,
            "--ipc-dir" => {
                ipc_dir = Some(PathBuf::from(
                    args.next().ok_or("--ipc-dir needs a folder")?,
                ))
            }
            _ if a.starts_with("--") => return Err(format!("unknown option {a}").into()),
            _ => clips.push(a),
        }
    }
    if !matches!(sound.as_str(), "all" | "focused") {
        return Err(format!("--sound {sound}: all or focused").into());
    }
    let ipc_dir = ipc_dir.ok_or("--ipc-dir DIR is required (one mpv socket per tile)")?;
    if !matches!(mode.as_str(), "tiles" | "cells") {
        return Err(format!("--mode '{mode}': tiles or cells").into());
    }
    if clips.is_empty() || clips.len() % 2 != 0 {
        return Err("usage: blik-collage-cells-spike --mode tiles|cells [--sound all|focused] \
                    --ipc-dir DIR CLIP... (an even count: two entries per cell)"
            .into());
    }
    let cells_mode = mode == "cells";
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_fullscreen(true)
            .with_app_id("blik-collage-cells-spike")
            .with_title("blik-collage-cells-spike"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "blik-collage-cells-spike",
        options,
        Box::new(move |cc| {
            Ok(
                Box::new(Tiles::new(cc, &clips, &ipc_dir, &sound, cells_mode)?)
                    as Box<dyn eframe::App>,
            )
        }),
    )
    .map_err(|e| e.to_string().into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn six_tiles_are_three_by_two() {
        assert_eq!(super::grid(6), (3, 2));
        assert_eq!(super::grid(4), (2, 2));
        assert_eq!(super::grid(1), (1, 1));
    }
}
