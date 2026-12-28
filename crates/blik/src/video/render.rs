//! Drawing a video's frame: libmpv renders into a texture egui shows, and what is known about that frame.

use super::calls::{command_async_id, next_frame_flags};
use super::close::CLOSE_WAIT;
use super::mirror::{HDR_ID, INFO_PROPS};
use super::setup::{hdr_value, HDR_OPTS, START_LINES};
use super::{err, ffi, hdr, ring, Video, Wake};
use eframe::glow::HasContext;
use eframe::{egui, glow};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::atomic::Ordering;
use std::time::Instant;

/// # Safety
/// `data` is the leaked `Wake` given to `mpv_render_context_set_update_callback`; it lives for the
/// process.
pub(crate) unsafe extern "C" fn on_update(data: *mut c_void) {
    // SAFETY: `data` is the leaked `Wake` (this fn's contract above), never freed, only read
    let w = unsafe { &*(data as *const Wake) };
    // SeqCst: `layer_mac` looks at `pending` after it lets go of `layer`, this the other way round
    w.pending.store(true, Ordering::SeqCst);
    w.mirror.nudge();
    if w.verbose {
        let n = w.updates.fetch_add(1, Ordering::Relaxed);
        if n < START_LINES {
            println!("blik: vupdate unix_ms={} n={n}", crate::unix_ms_now());
        }
    }
    #[cfg(target_os = "macos")]
    if w.layer.load(Ordering::SeqCst) {
        return;
    }
    // One frame per mpv update (T-126): egui's `request_repaint()` asks for a second, "settle" frame
    // after each request (egui 0.36.2 context.rs, `outstanding = 1` for a zero delay), which drew
    // every video frame twice (120 frames a second on a 60 fps clip). Any delay under egui's
    // predicted frame time is an immediate repaint, so 1 ms is "now, once".
    w.ctx
        .request_repaint_after(std::time::Duration::from_millis(1));
}

pub(crate) type ProcFn<'a> = &'a (dyn Fn(&CStr) -> *const c_void + Send + Sync);

/// # Safety
/// libmpv's `get_proc_address` callback: `ctx` is the `ProcFn` `Video::new` passed in
/// `mpv_opengl_init_params`, `name` a NUL-terminated GL function name (render_gl.h).
pub(crate) unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` points at the `ProcFn` on `Video::new`'s stack, alive through the create call
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    // SAFETY: libmpv passes a NUL-terminated name that lives through this call (render_gl.h)
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

/// The tile's shape after mpv reports `video-params/aspect` (T-222, D-268): a new shape replaces the
/// held one; "unavailable" (`None`, or no positive finite value), which mpv reports between two files
/// and while a video starts again, keeps the held one. Before T-222 it went to 0, the layout gave the
/// tile 16:9 for that moment and reshaped every tile twice a file (H-116: a restarting tile swung
/// four tiles in step, dozens of times). 0 (none yet) stays 0 until the first shape.
pub(crate) fn held_aspect(held: f32, reported: Option<f64>) -> f32 {
    match reported {
        Some(a) if a.is_finite() && a > 0.0 => a as f32,
        _ => held,
    }
}

/// The share of an RGBA row's pixels (every 4th) with any colour channel over 12 (T-221).
fn lit_share(row: &[u8]) -> f32 {
    let (mut n, mut lit) = (0u32, 0u32);
    for px in row.as_chunks::<4>().0.iter().step_by(4) {
        n += 1;
        lit += u32::from(px[..3].iter().any(|&c| c > 12));
    }
    if n == 0 {
        0.0
    } else {
        lit as f32 / n as f32
    }
}

/// Clear our framebuffer `fbo` to opaque black, whatever egui's scissor and mask state is, and bind
/// eframe's own framebuffer back.
/// A core's texture given up: its framebuffer deleted, its storage one pixel. eframe 0.36.2 has no
/// call to free a registered texture, so only the name stays (a closed tile, T-161).
pub(crate) fn retire(gl: &glow::Context, t: &Target) {
    // SAFETY: our own framebuffer and texture on the current context
    unsafe {
        gl.delete_framebuffer(t.fbo);
        gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            1,
            1,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.bind_texture(glow::TEXTURE_2D, None);
    }
}

/// OpenGL as libmpv expects it when it draws (render_gl.h, "OpenGL state"): blending and the scissor test off.
/// egui leaves blending on, and sets both itself before it paints. With it on, mpv mixes each pass into what its
/// new float textures' memory held, and a pixel that is not a number there stays black for good (T-529).
pub(crate) fn standard_state(gl: &glow::Context) {
    // SAFETY: two switches of the current context
    unsafe {
        gl.disable(glow::BLEND);
        gl.disable(glow::SCISSOR_TEST);
    }
}

/// mpv's current frame into `fbo`: a plain texture's, or with `ten_bits` a 10-bit buffer's.
pub(super) fn draw_into(
    rc: *mut ffi::mpv_render_context,
    gl: &glow::Context,
    fbo: glow::Framebuffer,
    size: (i32, i32),
    ten_bits: bool,
) -> c_int {
    let mut f = ffi::mpv_opengl_fbo {
        fbo: fbo.0.get() as c_int,
        w: size.0,
        h: size.1,
        internal_format: if ten_bits { glow::RGB10_A2 as c_int } else { 0 },
    };
    let mut flip: c_int = 0;
    let mut depth: c_int = 10;
    // never wait for the frame's display time on the window thread (S22)
    let mut block: c_int = 0;
    let mut rp = [
        ffi::mpv_render_param {
            type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
            data: (&mut block as *mut c_int).cast(),
        },
        ffi::mpv_render_param {
            type_: ffi::PARAM_OPENGL_FBO,
            data: (&mut f as *mut ffi::mpv_opengl_fbo).cast(),
        },
        ffi::mpv_render_param {
            type_: ffi::PARAM_FLIP_Y,
            data: (&mut flip as *mut c_int).cast(),
        },
        ffi::mpv_render_param {
            // the list ends at the first invalid one
            type_: if ten_bits {
                ffi::PARAM_DEPTH
            } else {
                ffi::PARAM_INVALID
            },
            data: (&mut depth as *mut c_int).cast(),
        },
        ffi::mpv_render_param {
            type_: ffi::PARAM_INVALID,
            data: std::ptr::null_mut(),
        },
    ];
    standard_state(gl);
    // SAFETY: the caller's valid render context, params alive through the call
    unsafe { ffi::mpv_render_context_render(rc, rp.as_mut_ptr()) }
}

fn clear_black(gl: &glow::Context, fbo: glow::Framebuffer) {
    // SAFETY: our own framebuffer on the current context; the scissor test is put back as found
    unsafe {
        let scissor = gl.is_enabled(glow::SCISSOR_TEST);
        gl.disable(glow::SCISSOR_TEST);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.color_mask(true, true, true, true);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if scissor {
            gl.enable(glow::SCISSOR_TEST);
        }
    }
}

/// The framebuffer libmpv draws into, the size of the video's area in pixels.
pub(crate) struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    id: egui::TextureId,
    size: (i32, i32),
}

/// T-221: the last framebuffer size change, and which of its two lit samples are taken.
#[derive(Debug, Default)]
pub(crate) struct RenderNote {
    /// The core has a `--log-file`: the notes go into it as `print-text` lines; without one no sample is read.
    pub(crate) logged: bool,
    pub(crate) since: Option<(std::time::Instant, (i32, i32))>,
    pub(crate) taken: u8,
    /// T-253: the last sample read dark: the next render at that size is read again, once.
    pub(crate) again: bool,
    /// T-269: the samples after each file's first frame.
    pub(crate) file: FileNote,
    /// T-269: this core's last pass (`frame` or `take_hidden_frame`), for `render gap` lines.
    pub(crate) last_pass: Option<std::time::Instant>,
}

/// T-269: a core's passes more than this far apart while it plays are a `render gap` line: vo_libmpv
/// waits this long for a render of a frame it queued before it logs `not being called or stuck`.
const RENDER_GAP: std::time::Duration = std::time::Duration::from_millis(200);

/// T-269: the ms between a core's last pass and this one when they are `RENDER_GAP` or more apart
/// and its video plays (a paused video asks for no render), else None.
fn render_gap(
    last: Option<std::time::Instant>,
    now: std::time::Instant,
    playing: bool,
) -> Option<u128> {
    let gap = now.duration_since(last?);
    (playing && gap >= RENDER_GAP).then_some(gap.as_millis())
}

/// T-269: when the samples after a file's first frame are due: 1 s and 5 s (`LIT_AFTER`) after the
/// first new video frame drawn once libmpv reported the file loaded (its FILE_LOADED count, whoever
/// asked for the file: blik, a socket's `playlist-next`, mpv's own `>` key).
#[derive(Debug, Default)]
pub(crate) struct FileNote {
    /// FILE_LOADED events seen.
    loads: u64,
    /// The loaded file's first new video frame drawn; None until it is.
    since: Option<std::time::Instant>,
    /// Samples taken since it.
    taken: u8,
}

impl FileNote {
    /// After a render at `now` (`video_frame`: it drew a new video frame) with `loads` files loaded:
    /// the s since the file's first frame when a sample is due now, else None.
    pub(crate) fn step(
        &mut self,
        loads: u64,
        video_frame: bool,
        now: std::time::Instant,
    ) -> Option<f32> {
        if loads != self.loads {
            self.loads = loads;
            self.since = None;
            self.taken = 0;
        }
        let Some(at) = self.since else {
            if video_frame && loads > 0 {
                self.since = Some(now);
            }
            return None;
        };
        let after = now.duration_since(at).as_secs_f32();
        let due = LIT_AFTER.get(usize::from(self.taken))?;
        if after < *due {
            return None;
        }
        self.taken += 1;
        Some(after)
    }
}

/// The lit samples after a size change: seconds after it.
const LIT_AFTER: [f32; 2] = [1.0, 5.0];

impl Video {
    /// T-266 (D-308): keep this clip tile's share of `budget_mib` over `tiles` as frames at its
    /// target's size; a new share or size starts an empty ring, 0 frames none. On the GL context.
    pub fn ring_fit(&mut self, budget_mib: usize, tiles: usize) {
        let Some(size) = self.target.as_ref().map(|t| t.size) else {
            return;
        };
        let frames = blik_core::clip_screens::ring_frames(budget_mib, tiles, size.0, size.1);
        if self.ring.as_ref().is_some_and(|r| r.fits(frames, size)) {
            return;
        }
        if let Some(mut old) = self.ring.take() {
            if old.showing.is_some() {
                self.redraw = true;
            }
            old.free(&self.gl);
        }
        if self.verbose {
            println!(
                "blik: clip ring made: {frames} frames at {}x{} ({budget_mib} MiB over {tiles} tiles)",
                size.0, size.1
            );
        }
        self.ring = (frames > 0).then(|| ring::Ring::new(frames, size));
    }

    /// T-266 (D-311): copy the frame in the target now into the ring as `frame`.
    pub fn keep(&mut self, frame: i64) {
        if let (Some(r), Some(t)) = (self.ring.as_mut(), self.target.as_ref()) {
            if r.showing.is_none() {
                r.keep(&self.gl, t.fbo, frame);
            }
        }
    }

    /// The ring holds `frame`.
    pub fn kept(&self, frame: i64) -> bool {
        self.ring.as_ref().is_some_and(|r| r.has(frame))
    }

    /// Show the kept `frame` in place of the core's own (the core held from drawing over it until
    /// `show_live`); false when it is not kept.
    pub fn show_kept(&mut self, frame: i64) -> bool {
        match (self.ring.as_mut(), self.target.as_ref()) {
            (Some(r), Some(t)) => r.show(&self.gl, t.fbo, frame),
            _ => false,
        }
    }

    /// The core's own frame again, drawn at the next `frame`.
    pub fn show_live(&mut self) {
        if let Some(r) = self.ring.as_mut() {
            if r.showing.take().is_some() {
                self.redraw = true;
            }
        }
    }

    /// Nothing kept any longer (a zoom, a pan, a new file); the core's own frame shown.
    pub fn ring_clear(&mut self) {
        self.show_live();
        if let Some(r) = self.ring.as_mut() {
            r.clear();
        }
    }

    /// The kept frame shown in place of the core's own, if any.
    pub fn showing_kept(&self) -> Option<i64> {
        self.ring.as_ref().and_then(|r| r.showing)
    }

    /// The kept frames and the video memory their slots take.
    pub fn ring_use(&self) -> (usize, u64) {
        self.ring.as_ref().map_or((0, 0), |r| (r.kept(), r.bytes()))
    }

    /// Draw the current frame into the framebuffer when libmpv has one, at `size` pixels, and return
    /// the texture egui shows. Called once per frame while a video is on screen, inside eframe's
    /// frame (its OpenGL context is current).
    /// T-256: a video frame libmpv has waiting, taken without drawing it, for a core that has no
    /// texture yet (a plain tile before mpv reports its video's shape). mpv's core thread waits for
    /// its first frame after a start to be shown (`vo_wait_frame`, player/video.c), and vo_libmpv
    /// waits up to 200 ms for the render (`flip_page`); the shape reaches blik only from the core
    /// thread, so a tile that waited for it before drawing waited out those 200 ms every time
    /// (journal 0316). The frame taken stays libmpv's current one: the texture made at the shape's
    /// size draws it. Returns whether one was taken.
    pub fn take_hidden_frame(&mut self) -> bool {
        self.note_pass();
        if !self.take_undrawn() {
            return false;
        }
        self.had_frame = true;
        if self.render_note.logged {
            self.call(&["print-text", "blik: first frame taken before the shape"]);
        }
        true
    }

    /// The video frame libmpv has waiting, taken without drawing it (`SKIP_RENDERING`): vo_libmpv's
    /// `flip_page` waits up to 200 ms for exactly this. False when none was waiting.
    fn take_undrawn(&self) -> bool {
        // SAFETY: valid render context
        if unsafe { ffi::mpv_render_context_update(self.rc) } & ffi::UPDATE_FRAME == 0 {
            return false;
        }
        // SAFETY: valid render context; as `frame`, each render call follows a reported swap
        unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        let mut skip: c_int = 1;
        let mut block: c_int = 0;
        let mut rp = [
            ffi::mpv_render_param {
                type_: ffi::PARAM_SKIP_RENDERING,
                data: (&mut skip as *mut c_int).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&mut block as *mut c_int).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        // SAFETY: valid render context, params alive through the call
        let r = unsafe { ffi::mpv_render_context_render(self.rc, rp.as_mut_ptr()) };
        if r < 0 {
            eprintln!("blik: video render: {}", err(r));
            return false;
        }
        true
    }

    /// T-267: mpv lets its vo go before the render context is freed, while this thread still takes
    /// the frames the vo queues. `mpv_render_context_free` stops the video and waits for the vo to
    /// go (v0.41.0 vo_libmpv.c:252-297), but a vo in `flip_page` waits up to 200 ms for a render of
    /// the frame it queued (vo_libmpv.c:504-521), and nothing renders while this thread sits in the
    /// free: every close with a frame queued waited out those 200 ms. `vid=no` (with
    /// `force-window=no`) makes the core drop its vo at once (player/playloop.c
    /// `handle_force_window`); meanwhile each queued frame is taken undrawn, until `vo-configured`
    /// says the vo is gone or `CLOSE_WAIT` passed (D-328; 500 ms before it). Then the free has no vo
    /// to wait for. Returns whether the core answered `vid no` (its reply, `CLOSE_ACK_ID`) and let
    /// its vo go: a core that never answers is stuck in libmpv, and the free, which stops the video
    /// through that core's loop, would wait on it for good (D-328), configured vo or not.
    pub(crate) fn vo_first(&mut self) -> bool {
        self.begin_close();
        let t0 = self.close_began.unwrap_or_else(Instant::now);
        let until = t0 + CLOSE_WAIT;
        let mut taken = 0u32;
        let gone = loop {
            let seen = self.mirror.nudge_count();
            // T-415: a core that quit by itself (mpv's `q` on a video): this core's event thread
            // ended at the shutdown event, so no `vo-configured` change is heard again and the wait
            // sat out all of CLOSE_WAIT behind a "starting the video" text (bug.md, 2026-12-04).
            // While it waits for its clients the core still serves its dispatch queue (mpv
            // player/client.c `mp_shutdown_clients` -> `mp_wait_events`), so the free's own
            // `kill_video_async` takes the vo down (vo_libmpv.c `mpv_render_context_free`)
            if self.shut_down() {
                break true;
            }
            let answered = self.close_answered || self.mirror.close_ack.load(Ordering::Acquire);
            if answered && self.mirror.vo.load(Ordering::Acquire) != 2 {
                break true;
            }
            if self.take_undrawn() {
                taken += 1;
            }
            if Instant::now() >= until {
                break false;
            }
            self.mirror.wait_nudge(seen, until);
        };
        if self.verbose {
            println!(
                "blik: video close vo {} in {} ms, {taken} frame(s) taken undrawn",
                if gone { "gone" } else { "still up" },
                t0.elapsed().as_millis()
            );
        }
        gone
    }

    /// T-526: whether the window can be in HDR for this core's video. The next `frame` acts on it.
    pub fn allow_hdr(&mut self, may: bool) {
        self.hdr.may = may;
        #[cfg(target_os = "macos")]
        {
            self.hdr.may &= !self.layer_failed;
        }
    }

    /// The video is drawn beneath the window (`layer_mac`), which leaves a hole for it.
    pub fn beneath(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.layer.is_some();
        #[cfg(not(target_os = "macos"))]
        false
    }

    /// Where in the window the next `frame` is, in pixels.
    #[cfg(target_os = "macos")]
    pub fn place(&mut self, area: egui::Rect) {
        self.area = area;
    }

    /// The window is out of sight: no refresh signal comes, and tied to it mpv would wait 200 ms for each refresh. The
    /// next `frame` ties it again.
    #[cfg(target_os = "macos")]
    pub fn hide(&mut self) {
        if let Some(l) = self.layer.as_ref().filter(|_| !self.hidden) {
            l.rest();
            self.hidden = true;
            self.tie_to_screen(false);
        }
    }

    #[cfg(target_os = "macos")]
    fn tie_to_screen(&self, tied: bool) {
        let (name, pq) = HDR_OPTS[0];
        let value = hdr_value(name, pq, &self.sdr_opts[0], tied);
        command_async_id(self.h.0, 0, &["set", name, value]);
        if self.verbose {
            println!(
                "blik: video layer {}",
                if tied { "back" } else { "out of sight" }
            );
        }
    }

    /// An HDR video goes to its layer. False: it is not one, `frame` draws it.
    #[cfg(target_os = "macos")]
    fn frame_beneath(&mut self, size: (i32, i32)) -> bool {
        let hidden = std::mem::take(&mut self.hidden);
        if !self.hdr.on {
            self.layer = None;
            return false;
        }
        if self.close_began.is_some() {
            return true;
        }
        if hidden {
            self.tie_to_screen(true);
        }
        let took = std::mem::take(&mut self.hdr.took);
        let again = std::mem::take(&mut self.redraw) || took;
        let size = (size.0.max(1), size.1.max(1));
        let news = match self.layer.take() {
            Some(l) => Ok(l),
            None => super::layer_mac::Layer::new(self.rc, &self.gl, self.wake),
        }
        .and_then(|l| Ok((l.show(self.area, size, again)?, l)));
        let (news, mut layer) = match news {
            Ok(shown) => shown,
            Err(why) => {
                eprintln!("blik: video: no HDR: {why}");
                self.layer_failed = true;
                self.redraw = true;
                self.wake.ctx.request_repaint();
                return true;
            }
        };
        if let Some(rate) = layer.new_rate() {
            let rate = format!("{rate:.3}");
            command_async_id(self.h.0, 0, &["set", "override-display-fps", &rate]);
            if self.verbose {
                println!("blik: video layer at {rate} Hz");
            }
        }
        if layer.runs() {
            self.wake
                .ctx
                .request_repaint_after(super::layer_mac::WINDOW_EVERY);
        }
        self.layer = Some(layer);
        if let Some(fbo) = news.drawn {
            let video = news.video || took;
            self.note_file(fbo, size, video);
            self.drawn = true;
            self.had_frame = true;
            self.new_frame_drawn |= video;
            self.video_drawn |= video;
        }
        true
    }

    /// The texture is PQ in BT.2020: the window that draws it needs the tag.
    pub fn in_hdr(&self) -> bool {
        self.hdr.on
    }

    /// T-526: ask mpv for the drawing the file and the window need (`hdr`). True: nothing new is drawn yet.
    fn hdr_hold(&mut self) -> bool {
        let kind = hdr::Kind::from_code(self.mirror.kind.load(Ordering::Acquire));
        let done = self.mirror.hdr_done.load(Ordering::Acquire);
        let was = self.hdr.on;
        let now = Instant::now();
        let step = self.hdr.step(kind, done, now);
        if let Some(on) = step.ask {
            let last = HDR_OPTS.len() - 1;
            for (i, ((name, pq), sdr)) in HDR_OPTS.iter().zip(&self.sdr_opts).enumerate() {
                let value = hdr_value(name, pq, sdr, on);
                let id = if i == last { HDR_ID } else { 0 };
                let r = command_async_id(self.h.0, id, &["set", name, value]);
                if r < 0 {
                    eprintln!("blik: libmpv refused {name}={value}: {}", err(r));
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(l) = self.layer.as_mut().filter(|_| step.ask.is_some()) {
            l.forget_rate();
        }
        if step.hold {
            // taken, not drawn: mpv's core answers nothing while its frame waits (`take_hidden_frame`)
            if self.wake.pending.swap(false, Ordering::AcqRel) && self.take_undrawn() {
                (self.hdr.took, self.had_frame) = (true, true);
            }
            self.wake.ctx.request_repaint_after(self.hdr.left(now));
        }
        self.redraw |= step.redraw;
        if self.verbose && self.hdr.on != was {
            println!("blik: video drawn as {}", if was { "SDR" } else { "HDR" });
        }
        step.hold
    }

    pub fn frame(&mut self, frame: &mut eframe::Frame, size: (i32, i32)) -> egui::TextureId {
        self.note_pass();
        // the layer tells of its own frames
        if !self.beneath() {
            // SAFETY: valid render context; tells libmpv a frame was presented (its timing)
            unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        }
        let was = self.target.as_ref().map(|t| t.size);
        let (fbo, id, fresh) = {
            let (t, fresh) = self.target(frame, size);
            (t.fbo, t.id, fresh)
        };
        if fresh {
            self.note_size(was, size);
        }
        if self.hdr_hold() {
            // a new target is black until the draw after the wait
            self.redraw |= fresh;
            #[cfg(target_os = "macos")]
            if let Some(l) = &self.layer {
                l.rest();
            }
            return id;
        }
        #[cfg(target_os = "macos")]
        if self.frame_beneath(size) {
            return id;
        }
        // a new or resized texture holds only black (cleared in `target`): draw mpv's current frame
        // into it now, since a resize is no new frame and mpv sets no UPDATE_FRAME for it; a picture
        // or a paused video would show black (before T-179 the GPU's leftovers) until its next frame
        let mut draw = fresh || std::mem::take(&mut self.redraw);
        // a frame taken while mpv was asked about HDR is drawn now, as new as it was then
        let took = std::mem::take(&mut self.hdr.took);
        let mut new_frame = took;
        if self.wake.pending.swap(false, Ordering::AcqRel) {
            // SAFETY: valid render context
            let flags = unsafe { ffi::mpv_render_context_update(self.rc) };
            new_frame |= flags & ffi::UPDATE_FRAME != 0;
        }
        draw |= new_frame;
        // T-266 (D-311): whether this render is a new video frame, not a redraw or a repeat
        let video_frame = took
            || new_frame && {
                let f = next_frame_flags(self.rc);
                f & ffi::FRAME_INFO_PRESENT != 0
                    && f & (ffi::FRAME_INFO_REDRAW | ffi::FRAME_INFO_REPEAT) == 0
            };
        if let Some(r) = self.ring.as_mut() {
            // a new size holds none of the kept copies; a new video frame is never hidden
            if fresh || video_frame {
                if let (Some(k), true) = (r.showing.take(), self.verbose) {
                    let why = if fresh {
                        "a new target"
                    } else {
                        "a new video frame"
                    };
                    println!("blik: clip ring let go of frame {k}: {why}");
                }
            }
            if r.showing.is_some() {
                // a kept frame is in the target: no draw over it (a redraw request never blocks
                // libmpv's vo, vo_libmpv.c:527-528)
                draw = false;
            }
        }
        // T-264: the first passes after a load, whether an update was pending and a render ran;
        // T-268: and after each seek (a seek's waits come 0.25-0.64 s after it, B-76)
        if self.verbose {
            let seeks = self.seeks.load(Ordering::Acquire);
            if seeks != self.passes_seek {
                self.passes_seek = seeks;
                self.passes = 0;
                self.wake.updates.store(0, Ordering::Relaxed);
                println!("blik: vpass seek {seeks} unix_ms={}", crate::unix_ms_now());
            }
        }
        if self.verbose && self.passes < START_LINES {
            println!(
                "blik: vpass unix_ms={} n={} new_frame={new_frame} draw={draw} fresh={fresh}",
                crate::unix_ms_now(),
                self.passes
            );
        }
        self.passes = self.passes.saturating_add(1);
        if draw {
            let t_render = std::time::Instant::now();
            let r = draw_into(self.rc, &self.gl, fbo, size, false);
            if r >= 0 {
                self.note_lit(fbo, size);
                self.note_file(fbo, size, video_frame);
                self.drawn = true;
                self.had_frame |= new_frame;
                self.new_frame_drawn |= video_frame;
                self.video_drawn |= video_frame;
            }
            // SAFETY: back to eframe's own framebuffer
            unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
            if r < 0 {
                eprintln!("blik: video render: {}", err(r));
            }
            // T-184: one line per video frame blik draws (when, and the render call's time), so a
            // bench run can place a stall: libmpv's frames arriving late or blik's frame taking long
            if self.verbose {
                println!(
                    "blik: vframe unix_ms={} render_ms={:.2}",
                    crate::unix_ms_now(),
                    t_render.elapsed().as_secs_f32() * 1000.0
                );
            }
        }
        id
    }

    /// T-221: a framebuffer size change: its lit samples are due again, and with a log file a line.
    fn note_size(&mut self, was: Option<(i32, i32)>, size: (i32, i32)) {
        let note = &mut self.render_note;
        let size = (size.0.max(1), size.1.max(1));
        note.since = Some((std::time::Instant::now(), size));
        note.taken = 0;
        note.again = false;
        if !note.logged {
            return;
        }
        let was = was.map_or("new".to_string(), |(w, h)| format!("was {w}x{h}"));
        self.call(&[
            "print-text",
            &format!("blik: render {}x{} ({was})", size.0, size.1),
        ]);
    }

    /// T-221: 1 s and 5 s after a size change, right after a render into `fbo`, the share of three
    /// rows (a quarter, half and three quarters down) with any channel over 12, into libmpv's log.
    /// One read of three rows per sample: two per size change, only with a log file. T-253: a
    /// sample under 0.9 reads the next render again (`lit ... again after`), and a sample names the
    /// OpenGL error and pixel-pack buffer it met, when there is one, so a dark line tells a black
    /// frame drawn by libmpv from a read that failed.
    fn note_lit(&mut self, fbo: glow::Framebuffer, size: (i32, i32)) {
        let note = &mut self.render_note;
        let Some((at, noted)) = note.since.filter(|_| note.logged) else {
            return;
        };
        let k = usize::from(note.taken);
        let after = at.elapsed().as_secs_f32();
        let again = note.again;
        if noted != (size.0.max(1), size.1.max(1))
            || (!again && (k >= LIT_AFTER.len() || after < LIT_AFTER[k]))
        {
            return;
        }
        if again {
            note.again = false;
        } else {
            note.taken += 1;
        }
        let (w, h) = noted;
        let (lit, gl) = self.read_lit(fbo, w, h);
        if !again && lit.iter().any(|&v| v < 0.9) {
            self.render_note.again = true;
        }
        let line = format!(
            "blik: render {w}x{h} lit {:.2} {:.2} {:.2} {}after {after:.1} s{gl}",
            lit[0],
            lit[1],
            lit[2],
            if again { "again " } else { "" }
        );
        self.call(&["print-text", &line]);
    }

    /// T-269: a pass of this core (`frame` or `take_hidden_frame`) after none for `RENDER_GAP` or more
    /// while its video plays, into libmpv's log: whether blik's passes stopped (a window thread held,
    /// a window out of sight) when vo_libmpv logs `not being called or stuck`, or went on while the
    /// tile drew nothing. None without a log file.
    pub(crate) fn note_pass(&mut self) {
        let playing = self.mirror.pause.load(Ordering::Acquire) == 1;
        let note = &mut self.render_note;
        let now = std::time::Instant::now();
        let gap = render_gap(note.last_pass.replace(now), now, playing);
        if !note.logged {
            return;
        }
        if let Some(ms) = gap {
            self.call(&["print-text", &format!("blik: render gap {ms} ms")]);
        }
    }

    /// T-269: 1 s and 5 s after each file's first new video frame (`FileNote`), right after a render
    /// into `fbo`, the same three rows' lit share as `note_lit`'s, marked `file`: a next or previous
    /// at one size changes no size, so `note_lit` leaves no number for it. `video_frame`: this
    /// render drew a new video frame (libmpv's next-frame info). The sample and its line only with a log file.
    fn note_file(&mut self, fbo: glow::Framebuffer, size: (i32, i32), video_frame: bool) {
        let loads = self.mirror.loads.load(Ordering::Acquire);
        let waiting = self.render_note.file.loads != loads || self.render_note.file.since.is_none();
        let due = self
            .render_note
            .file
            .step(loads, video_frame, std::time::Instant::now());
        if waiting && self.render_note.file.since.is_some() {
            self.note_first_frame();
        }
        let Some(after) = due.filter(|_| self.render_note.logged) else {
            return;
        };
        let (w, h) = (size.0.max(1), size.1.max(1));
        let (lit, gl) = self.read_lit(fbo, w, h);
        let line = format!(
            "blik: render {w}x{h} file lit {:.2} {:.2} {:.2} after {after:.1} s{gl}",
            lit[0], lit[1], lit[2]
        );
        self.call(&["print-text", &line]);
    }

    /// T-399 (DESIGN 43.2): the event log's `video` line at a file's first drawn frame: the ms since
    /// its `START_FILE`, the codec's word and the height class (numbers and blik's own words only).
    fn note_first_frame(&mut self) {
        let since = self.mirror.started.lock().ok().and_then(|mut at| at.take());
        // T-418: the viewer's `shown` line for a video (app/shown.rs `note_ask`) reads it
        self.first_frame = Some((self.loads(), crate::unix_ms_now()));
        let asked = self.mirror.started_unix.swap(0, Ordering::AcqRel);
        self.first_asked = (asked > 0).then_some(u128::from(asked));
        if !blik_core::events::on() {
            return;
        }
        use blik_core::events::{codec_word, height_class, Event, Val};
        let info = self.info();
        let prop = |name: &str| {
            INFO_PROPS
                .iter()
                .position(|p| *p == name)
                .and_then(|i| info[i].clone())
        };
        let mut fields = vec![("kind", Val::Word(self.event_kind))];
        if let Some(at) = since {
            fields.push(("ms", Val::Int(at.elapsed().as_millis() as i64)));
        }
        fields.push((
            "codec",
            Val::Word(codec_word(prop("video-format").as_deref())),
        ));
        let h = prop("video-params/h").and_then(|h| h.trim().parse::<i64>().ok());
        fields.push(("h", Val::Int(height_class(h))));
        blik_core::events::emit(Event::Video, &fields);
    }

    /// T-399: this core's word in the event log (`cell` for a collage cell; `viewer` and `tile` come
    /// from its role).
    pub fn set_event_kind(&mut self, kind: &'static str) {
        self.event_kind = kind;
    }

    /// T-221: the share of three rows of `fbo` (a quarter, half and three quarters down, `w` x `h`)
    /// with any channel over 12, and, T-253, the OpenGL error and pixel-pack buffer the read met
    /// (empty when none), so a dark line tells a black frame drawn by libmpv from a read that failed.
    fn read_lit(&self, fbo: glow::Framebuffer, w: i32, h: i32) -> ([f32; 3], String) {
        let mut row = vec![0u8; w as usize * 4];
        let mut lit = [0.0; 3];
        // an error left by an earlier call (libmpv's, egui's) is not the read's own
        let mut earlier = 0;
        for _ in 0..8 {
            // SAFETY: a state query on the current context
            match unsafe { self.gl.get_error() } {
                glow::NO_ERROR => break,
                e => earlier = e,
            }
        }
        // SAFETY: a state query on the current context
        let pack = unsafe { self.gl.get_parameter_i32(glow::PIXEL_PACK_BUFFER_BINDING) };
        for (share, y) in lit.iter_mut().zip([h / 4, h / 2, h * 3 / 4]) {
            // SAFETY: our own framebuffer on the current context; `row` holds one row of RGBA8
            unsafe {
                self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
                self.gl.read_pixels(
                    0,
                    y,
                    w,
                    1,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut row)),
                );
                self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
            }
            *share = lit_share(&row);
        }
        // SAFETY: a state query on the current context
        let read_err = unsafe { self.gl.get_error() };
        let gl = if read_err != glow::NO_ERROR || earlier != 0 || pack != 0 {
            format!(" (gl error {read_err:#x}, earlier {earlier:#x}, pack buffer {pack})")
        } else {
            String::new()
        };
        (lit, gl)
    }

    /// The framebuffer at `size`, and whether its storage is new (made or resized this call). New
    /// storage is cleared to black at once: `tex_image_2d` without data leaves it undefined, and on
    /// amdgpu that is VRAM the process used before (other tiles' pictures, noise), shown until mpv
    /// draws into it (T-179).
    pub(crate) fn target(
        &mut self,
        frame: &mut eframe::Frame,
        size: (i32, i32),
    ) -> (&Target, bool) {
        let size = (size.0.max(1), size.1.max(1));
        let mut fresh = false;
        // eframe owns a registered texture and has no call to free one: a new size reallocates the
        // same texture's storage, so the TextureId stays
        if let Some(t) = self.target.as_mut().filter(|t| t.size != size) {
            // SAFETY: our own texture on the current context
            unsafe {
                self.gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
                self.gl.tex_image_2d(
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
                self.gl.bind_texture(glow::TEXTURE_2D, None);
            }
            t.size = size;
            clear_black(&self.gl, t.fbo);
            fresh = true;
        }
        if self.target.is_none() {
            let gl = &self.gl;
            // SAFETY: plain object creation on the current context
            let (tex, fbo) = unsafe {
                let tex = gl.create_texture().expect("a GL texture");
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
                for (k, v) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                    (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
                let fbo = gl.create_framebuffer().expect("a GL framebuffer");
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
            clear_black(gl, fbo);
            let id = frame.register_native_glow_texture(tex);
            self.target = Some(Target { fbo, tex, id, size });
            fresh = true;
        }
        (self.target.as_ref().expect("made above"), fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-221: the lit share reads every 4th pixel's colour, never its alpha.
    #[test]
    fn lit_share_counts_coloured_pixels_not_alpha() {
        let px = |r: u8, a: u8| [r, 0, 0, a];
        // 8 pixels: every 4th read (0 and 4); pixel 0 dark with full alpha, pixel 4 lit
        let mut row = Vec::new();
        for k in 0..8 {
            row.extend_from_slice(&if k == 4 { px(200, 255) } else { px(5, 255) });
        }
        assert!((lit_share(&row) - 0.5).abs() < 1e-6);
        assert_eq!(lit_share(&[0, 0, 0, 255]), 0.0);
        assert_eq!(lit_share(&[]), 0.0);
        assert_eq!(lit_share(&[13, 0, 0, 0]), 1.0);
    }

    /// T-269: a file's samples count from its first new video frame, 1 s and 5 s, and start again
    /// with the next file loaded; no file loaded, no samples.
    #[test]
    fn file_samples_follow_each_file_first_frame() {
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let mut n = FileNote::default();
        // frames before any file loaded: nothing
        assert_eq!(n.step(0, true, at(0)), None);
        assert_eq!(n.step(0, true, at(2000)), None);
        // a file loaded: redraws do not start it, its first new video frame does (at 100 ms)
        assert_eq!(n.step(1, false, at(50)), None);
        assert_eq!(n.step(1, true, at(100)), None);
        assert_eq!(n.step(1, true, at(900)), None);
        let s = n.step(1, false, at(1150)).unwrap();
        assert!((s - 1.05).abs() < 1e-3, "{s}");
        // once per due time: the next render is no sample
        assert_eq!(n.step(1, true, at(1200)), None);
        assert_eq!(n.step(1, true, at(5000)), None);
        let s = n.step(1, true, at(5100)).unwrap();
        assert!((s - 5.0).abs() < 1e-3, "{s}");
        // both taken: nothing more for this file
        assert_eq!(n.step(1, true, at(20_000)), None);
        // the next file (two loads seen at once count as one new file): its own first frame
        assert_eq!(n.step(3, false, at(20_100)), None);
        assert_eq!(n.step(3, true, at(20_200)), None);
        assert!(n.step(3, true, at(21_200)).is_some());
        // a file loaded before its first sample: the count starts again at the new file's frame
        assert_eq!(n.step(4, true, at(21_300)), None);
        assert_eq!(n.step(4, true, at(21_900)), None);
        assert!(n.step(4, true, at(22_300)).is_some());
    }

    /// T-269: a gap is logged only while the video plays and only from `RENDER_GAP` on.
    #[test]
    fn a_render_gap_counts_only_while_playing_and_past_vo_libmpvs_wait() {
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        assert_eq!(
            render_gap(None, at(5000), true),
            None,
            "the first pass has no gap"
        );
        assert_eq!(render_gap(Some(t0), at(16), true), None);
        assert_eq!(render_gap(Some(t0), at(199), true), None);
        assert_eq!(render_gap(Some(t0), at(200), true), Some(200));
        assert_eq!(render_gap(Some(t0), at(3500), true), Some(3500));
        assert_eq!(
            render_gap(Some(t0), at(3500), false),
            None,
            "paused: no render is asked"
        );
    }

    /// T-222: a reported shape replaces the held one; "unavailable" between files keeps it.
    #[test]
    fn held_aspect_keeps_the_last_shape_through_a_file_change() {
        // none yet: stays none (the layout's 16:9 guess) until the first shape
        assert_eq!(held_aspect(0.0, None), 0.0);
        let four_three = held_aspect(0.0, Some(4.0 / 3.0));
        assert!((four_three - 4.0 / 3.0).abs() < 1e-6);
        // the file ends, the next starts: unavailable, then the same shape again
        assert_eq!(held_aspect(four_three, None), four_three);
        assert_eq!(held_aspect(four_three, Some(0.0)), four_three);
        assert_eq!(held_aspect(four_three, Some(f64::NAN)), four_three);
        assert_eq!(held_aspect(four_three, Some(-1.0)), four_three);
        // a new shape replaces it
        assert!((held_aspect(four_three, Some(9.0 / 16.0)) - 9.0 / 16.0).abs() < 1e-6);
    }
}
