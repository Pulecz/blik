//! HDR video on macOS (journal 0580): mpv draws PQ into buffers of a layer of its own beneath blik's window, which leaves a
//! hole there. The window itself stays sRGB: tagged PQ, macOS shows white wrong.
//!
//! The screen's refresh signal draws the video, not the window's frames: driven by those, every picture stood for an
//! uneven number of refreshes. All of it is on the main thread.

use super::calls::next_frame_flags;
use super::render::draw_into;
use super::{err, ffi, Wake};
use eframe::glow::{self, HasContext};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSColor, NSView, NSWindowOrderingMode};
#[expect(deprecated, reason = "eframe's glow renderer draws with macOS' OpenGL")]
use objc2_app_kit::{NSOpenGLContext, NSOpenGLContextParameter};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString};
use objc2_core_graphics::{kCGColorSpaceITUR_2100_PQ, CGColor, CGColorSpace};
use objc2_foundation::{NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize};
use objc2_io_surface::{
    kIOSurfaceBytesPerElement, kIOSurfaceColorSpace, kIOSurfaceHeight, kIOSurfacePixelFormat,
    kIOSurfaceWidth, IOSurfaceRef,
};
use objc2_quartz_core::{
    kCAGravityResize, CADisplayLink, CAFrameRateRange, CALayer, CAToneMapMode, CATransaction,
};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

/// The buffers mpv draws into in turn: one on screen, one on its way there, two to draw into.
const RING: usize = 4;

/// Refresh signals with nothing to draw before they are switched off: a paused video costs nothing.
const IDLE: u32 = 30;

/// How often the window draws beside a playing video: its progress line, the video's end.
pub(super) const WINDOW_EVERY: Duration = Duration::from_millis(100);

#[link(name = "OpenGL", kind = "framework")]
extern "C" {
    fn CGLGetCurrentContext() -> *mut c_void;
    fn CGLTexImageIOSurface2D(
        context: *mut c_void,
        target: u32,
        internal_format: u32,
        width: i32,
        height: i32,
        format: u32,
        kind: u32,
        surface: &IOSurfaceRef,
        plane: u32,
    ) -> i32;
}

/// The buffer after `last` that macOS does not hold.
fn next_free(last: usize, in_use: impl Fn(usize) -> bool) -> Option<usize> {
    (1..=RING).map(|k| (last + k) % RING).find(|&i| !in_use(i))
}

struct Buffer {
    surface: CFRetained<IOSurfaceRef>,
    tex: glow::Texture,
    fbo: glow::Framebuffer,
}

/// What was drawn since the window last asked.
#[derive(Clone, Copy, Default)]
pub(super) struct News {
    /// The framebuffer of the last draw.
    pub(super) drawn: Option<glow::Framebuffer>,
    /// A new picture of the video was among it.
    pub(super) video: bool,
}

#[expect(deprecated, reason = "eframe's glow renderer draws with macOS' OpenGL")]
struct Film {
    rc: *mut ffi::mpv_render_context,
    gl: Arc<glow::Context>,
    wake: &'static Wake,
    context: Retained<NSOpenGLContext>,
    host: Retained<NSView>,
    layer: Retained<CALayer>,
    ring: Vec<Buffer>,
    last: usize,
    size: (i32, i32),
    /// Draw mpv's current picture once more, new or not.
    again: bool,
    idle: u32,
    news: News,
    drawn: u64,
    no_buffer: u64,
}

impl Film {
    fn due(&self) -> bool {
        self.again || self.wake.pending.load(Ordering::SeqCst)
    }

    /// Runs `f` with the window's OpenGL context current, and the one before it afterwards.
    #[expect(deprecated, reason = "eframe's glow renderer draws with macOS' OpenGL")]
    fn in_context(&mut self, f: impl FnOnce(&mut Film)) {
        let was = NSOpenGLContext::currentContext();
        self.context.makeCurrentContext();
        f(self);
        if let Some(was) = was {
            was.makeCurrentContext();
        }
    }

    /// Who draws the video from here on: the refresh signal (true) or, as without a layer, the window. While the signal does,
    /// the window's own frames do not wait for the screen: that wait is on this thread too, and with the pointer moving over
    /// the video every second refresh was lost to it. macOS puts the window together with the layer, so nothing tears.
    /// shortcut: nothing paces the window then, 360 frames a second under a moving pointer; a pace of its own if that costs
    /// too much
    #[expect(deprecated, reason = "eframe's glow renderer draws with macOS' OpenGL")]
    fn by_signal(&self, on: bool) {
        self.wake.layer.store(on, Ordering::SeqCst);
        let wait = i32::from(!on);
        // SAFETY: the context is retained; the parameter takes one number, read during the call. By hand, since the bindings
        // want one more package for it
        unsafe {
            let _: () = msg_send![
                &*self.context,
                setValues: std::ptr::from_ref(&wait),
                forParameter: NSOpenGLContextParameter::SwapInterval,
            ];
        }
    }

    /// One refresh of the screen. True: nothing to draw for a while, the signals can rest.
    fn beat(&mut self) -> bool {
        if self.due() {
            self.idle = 0;
            self.in_context(Film::draw);
            return false;
        }
        self.idle += 1;
        if self.idle < IDLE {
            return false;
        }
        self.idle = 0;
        self.by_signal(false);
        // an update between the look and the line above asked nobody
        let late = self.due();
        if late {
            self.by_signal(true);
        }
        !late
    }

    /// mpv's newest picture into the next buffer, and that one onto the screen.
    fn draw(&mut self) {
        if !self.due() {
            return;
        }
        let Some(i) = next_free(self.last, |i| self.ring[i].surface.is_in_use()) else {
            // still due: the next refresh tries again
            self.no_buffer += 1;
            return;
        };
        let mut new = false;
        if self.wake.pending.swap(false, Ordering::SeqCst) {
            // SAFETY: valid render context: the layer goes before it (`begin_close`)
            new = unsafe { ffi::mpv_render_context_update(self.rc) } & ffi::UPDATE_FRAME != 0;
        }
        if !std::mem::take(&mut self.again) && !new {
            return;
        }
        let flags = next_frame_flags(self.rc);
        let video = new
            && flags & ffi::FRAME_INFO_PRESENT != 0
            && flags & (ffi::FRAME_INFO_REDRAW | ffi::FRAME_INFO_REPEAT) == 0;
        let t0 = std::time::Instant::now();
        let fbo = self.ring[i].fbo;
        let r = draw_into(self.rc, &self.gl, fbo, self.size, true);
        // SAFETY: back to the window's own framebuffer; the draw goes to the GPU before the layer shows the buffer; a valid
        // render context, told of the picture shown
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.flush();
            ffi::mpv_render_context_report_swap(self.rc);
        }
        if r < 0 {
            eprintln!("blik: video render: {}", err(r));
            return;
        }
        self.last = i;
        self.drawn += 1;
        self.news = News {
            drawn: Some(fbo),
            video: self.news.video || video,
        };
        let surface: &AnyObject = self.ring[i].surface.as_ref();
        at_once(|| {
            // SAFETY: an IOSurface is one of the things a layer shows
            unsafe { self.layer.setContents(Some(surface)) }
        });
        if self.wake.verbose {
            println!(
                "blik: vframe unix_ms={} render_ms={:.2} layer",
                crate::unix_ms_now(),
                t0.elapsed().as_secs_f32() * 1000.0
            );
        }
    }

    /// The layer beneath `area` of the window (pixels, y down from the top).
    fn place(&mut self, area: eframe::egui::Rect, main: MainThreadMarker) -> Result<(), String> {
        #[expect(deprecated, reason = "eframe's glow renderer draws with macOS' OpenGL")]
        let view = self.context.view(main).ok_or("OpenGL has no view")?;
        let window = view.window().ok_or("the view has no window")?;
        // SAFETY: the window keeps its frame view, and it is retained here
        let above = unsafe { view.superview() }.ok_or("the view has no frame")?;
        let k = window.backingScaleFactor();
        let (w, h) = (f64::from(area.width()) / k, f64::from(area.height()) / k);
        let top = f64::from(area.top()) / k;
        let y = if view.isFlipped() {
            top
        } else {
            view.bounds().size.height - top - h
        };
        let at = NSRect::new(
            NSPoint::new(f64::from(area.left()) / k, y),
            NSSize::new(w, h),
        );
        let at = view.convertRect_toView(at, Some(&above));
        at_once(|| {
            // SAFETY: as above
            if unsafe { self.host.superview() }.as_ref() != Some(&above) {
                above.addSubview_positioned_relativeTo(
                    &self.host,
                    NSWindowOrderingMode::Below,
                    Some(&view),
                );
            }
            if self.host.frame() != at {
                self.host.setFrame(at);
            }
        });
        Ok(())
    }

    /// The buffers at `size`; the window's context is current.
    fn fit(&mut self, size: (i32, i32)) -> Result<(), String> {
        if self.size == size && !self.ring.is_empty() {
            return Ok(());
        }
        self.drop_ring();
        self.size = size;
        for _ in 0..RING {
            let made = self.buffer(size)?;
            self.ring.push(made);
        }
        self.again = true;
        Ok(())
    }

    fn buffer(&self, (w, h): (i32, i32)) -> Result<Buffer, String> {
        // SAFETY: constants of the system's frameworks
        let (keys, pq, space) = unsafe {
            (
                [
                    kIOSurfaceWidth,
                    kIOSurfaceHeight,
                    kIOSurfaceBytesPerElement,
                    kIOSurfacePixelFormat,
                ],
                kCGColorSpaceITUR_2100_PQ,
                kIOSurfaceColorSpace,
            )
        };
        let format = i32::from_be_bytes(*b"l10r");
        let values = [w, h, 4, format].map(CFNumber::new_i32);
        let what = CFDictionary::<CFString, CFNumber>::from_slices(
            &keys,
            &values.each_ref().map(|v| &**v),
        );
        // SAFETY: the keys and numbers IOSurface names
        let surface =
            unsafe { IOSurfaceRef::new(what.as_opaque()) }.ok_or("macOS gives no buffer")?;
        let pq = CGColorSpace::with_name(Some(pq))
            .and_then(|s| s.property_list())
            .ok_or("macOS has no PQ colour space")?;
        // SAFETY: a colour space's property list is what this key takes
        unsafe { surface.set_value(space, &pq) };
        let gl = &self.gl;
        // SAFETY: objects of our own on the current context; the texture keeps the surface
        unsafe {
            let tex = gl.create_texture()?;
            let fbo = match gl.create_framebuffer() {
                Ok(fbo) => fbo,
                Err(e) => {
                    gl.delete_texture(tex);
                    return Err(e);
                }
            };
            gl.bind_texture(glow::TEXTURE_RECTANGLE, Some(tex));
            let bound = CGLTexImageIOSurface2D(
                CGLGetCurrentContext(),
                glow::TEXTURE_RECTANGLE,
                glow::RGB10_A2,
                w,
                h,
                glow::BGRA,
                glow::UNSIGNED_INT_2_10_10_10_REV,
                &surface,
                0,
            );
            gl.bind_texture(glow::TEXTURE_RECTANGLE, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_RECTANGLE,
                Some(tex),
                0,
            );
            let whole = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            if bound != 0 || whole != glow::FRAMEBUFFER_COMPLETE {
                gl.delete_framebuffer(fbo);
                gl.delete_texture(tex);
                return Err(format!(
                    "OpenGL cannot draw into a 10-bit buffer ({bound}, {whole:#x})"
                ));
            }
            Ok(Buffer { surface, tex, fbo })
        }
    }

    fn drop_ring(&mut self) {
        for b in self.ring.drain(..) {
            // SAFETY: objects of our own on the current context
            unsafe {
                self.gl.delete_framebuffer(b.fbo);
                self.gl.delete_texture(b.tex);
            }
        }
        self.last = 0;
    }
}

/// Changes to a layer without the fade macOS gives them.
fn at_once(f: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    f();
    CATransaction::commit();
}

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses; `Beat` has no Drop
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlikVideoBeat"]
    #[ivars = RefCell<Film>]
    struct Beat;

    // SAFETY: NSObjectProtocol has no safety requirements
    unsafe impl NSObjectProtocol for Beat {}

    impl Beat {
        // SAFETY: the signature of a display link's selector
        #[unsafe(method(beat:))]
        fn beat(&self, link: &CADisplayLink) {
            if let Ok(mut film) = self.ivars().try_borrow_mut() {
                if film.beat() {
                    link.setPaused(true);
                }
            }
        }
    }
);

/// The layer with its refresh signal, from an HDR video's first picture to its end.
pub(super) struct Layer {
    beat: Retained<Beat>,
    link: Retained<CADisplayLink>,
    /// The screen's refreshes a second, as mpv was told.
    rate: f64,
}

impl Layer {
    /// Inside a frame of eframe's: its OpenGL context is the current one.
    pub(super) fn new(
        rc: *mut ffi::mpv_render_context,
        gl: &Arc<glow::Context>,
        wake: &'static Wake,
    ) -> Result<Layer, String> {
        let main = MainThreadMarker::new().ok_or("not the main thread")?;
        #[expect(deprecated, reason = "eframe's glow renderer draws with macOS' OpenGL")]
        let context = NSOpenGLContext::currentContext().ok_or("no OpenGL context")?;
        #[expect(deprecated, reason = "eframe's glow renderer draws with macOS' OpenGL")]
        let view = context.view(main).ok_or("OpenGL has no view")?;
        // where the hole and the layer do not meet for a frame (a resize, the end) it is black, not the desktop
        if let Some(window) = view.window() {
            window.setBackgroundColor(Some(&NSColor::blackColor()));
        }
        let layer = CALayer::new();
        // SAFETY: a constant of the system's framework
        layer.setContentsGravity(unsafe { kCAGravityResize });
        // as mpv's own layers: nothing is blended, and before the first picture the desktop does not show through
        layer.setOpaque(true);
        layer.setBackgroundColor(Some(&CGColor::new_generic_gray(0.0, 1.0)));
        #[expect(deprecated, reason = "the newer property needs macOS 26")]
        layer.setWantsExtendedDynamicRangeContent(true);
        // macOS 15; before it nothing squeezes a layer's light
        if layer.respondsToSelector(sel!(setToneMapMode:)) {
            // looked up, not linked: on macOS 14 blik would not even start
            // SAFETY: the name of a constant that is a string for good, or null
            let never = unsafe {
                libc::dlsym(libc::RTLD_DEFAULT, c"CAToneMapModeNever".as_ptr())
                    .cast::<&CAToneMapMode>()
                    .as_ref()
            };
            if let Some(never) = never {
                layer.setToneMapMode(never);
            }
        }
        let host = NSView::new(main);
        host.setLayer(Some(&layer));
        host.setWantsLayer(true);
        let film = Film {
            rc,
            gl: Arc::clone(gl),
            wake,
            context,
            host,
            layer,
            ring: Vec::new(),
            last: 0,
            size: (0, 0),
            again: true,
            idle: 0,
            news: News::default(),
            drawn: 0,
            no_buffer: 0,
        };
        let beat = Beat::alloc(main).set_ivars(RefCell::new(film));
        // SAFETY: NSObject's own init
        let beat: Retained<Beat> = unsafe { msg_send![super(beat), init] };
        // SAFETY: `beat:` takes the link; the main thread's run loop, on the main thread
        let link = unsafe {
            let link = view.displayLinkWithTarget_selector(&beat, sel!(beat:));
            link.setPaused(true);
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
            link
        };
        Ok(Layer {
            beat,
            link,
            rate: 0.0,
        })
    }

    /// The window draws: the layer follows its place and size, and says what it drew meanwhile. `again`: draw mpv's current
    /// picture now, new or not.
    pub(super) fn show(
        &self,
        area: eframe::egui::Rect,
        size: (i32, i32),
        again: bool,
    ) -> Result<News, String> {
        let main = MainThreadMarker::new().ok_or("not the main thread")?;
        let mut film = self.beat.ivars().borrow_mut();
        film.fit(size)?;
        film.place(area, main)?;
        film.again |= again;
        if film.again {
            film.draw();
        }
        if film.due() {
            film.by_signal(true);
            self.link.setPaused(false);
        }
        Ok(std::mem::take(&mut film.news))
    }

    /// The refresh signals run: the window need not follow each picture.
    pub(super) fn runs(&self) -> bool {
        !self.link.isPaused()
    }

    /// Draw nothing by itself until the next `show`; mpv's updates go to the window again.
    pub(super) fn rest(&self) {
        self.link.setPaused(true);
        let film = self.beat.ivars().borrow();
        film.by_signal(false);
        if film.due() {
            film.wake
                .ctx
                .request_repaint_after(Duration::from_millis(1));
        }
    }

    /// mpv was told a rate by someone else (`HDR_OPTS`): the next `new_rate` tells the screen's again.
    pub(super) fn forget_rate(&mut self) {
        self.rate = 0.0;
    }

    /// The refreshes a second of the screen the window is on, when mpv has not been told.
    /// Not a whole number everywhere (59.94). A screen that runs slower for a while (low power) is mpv's to measure.
    pub(super) fn new_rate(&mut self) -> Option<f64> {
        let screen = self.beat.ivars().borrow().host.window()?.screen()?;
        let rate = 1.0 / screen.minimumRefreshInterval();
        if !rate.is_finite() || rate <= 0.0 || rate == self.rate {
            return None;
        }
        self.rate = rate;
        let hz = rate as f32;
        self.link.setPreferredFrameRateRange(CAFrameRateRange {
            minimum: hz,
            maximum: hz,
            preferred: hz,
        });
        Some(rate)
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        self.link.invalidate();
        let mut film = self.beat.ivars().borrow_mut();
        film.by_signal(false);
        film.in_context(Film::drop_ring);
        at_once(|| film.host.removeFromSuperview());
        if film.wake.verbose {
            println!(
                "blik: video layer gone, {} drawn, {} refreshes without a free buffer",
                film.drawn, film.no_buffer
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_are_taken_in_turn_and_never_one_macos_holds() {
        assert_eq!(next_free(0, |_| false), Some(1));
        assert_eq!(next_free(RING - 1, |_| false), Some(0));
        assert_eq!(next_free(0, |i| i == 1 || i == 2), Some(3));
        assert_eq!(next_free(2, |i| i != 2), Some(2), "the last one, let go of");
        assert_eq!(next_free(2, |_| true), None);
    }
}
