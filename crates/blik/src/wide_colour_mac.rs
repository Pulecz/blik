//! Wide colours on macOS: while a picture with colours past sRGB is the one shown, blik's window is tagged Display P3, else
//! sRGB (`mac.rs`). The rest is as on Wayland (`wide_colour.rs`). HDR is for videos only, on a layer of their own
//! (`video/layer_mac.rs`).

use std::sync::atomic::Ordering;

use blik_core::colour::{Reach, Space};
use blik_core::config::WideColour as Setting;
use eframe::egui;
use objc2::rc::Retained;
#[cfg(feature = "video")]
use objc2::{runtime::NSObjectProtocol, sel};
use objc2_app_kit::{NSColorSpace, NSDisplayGamut, NSView};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub(crate) use crate::own_colours::space;
use crate::own_colours::{OwnColours, TAGGED};

pub(crate) struct WideColour {
    setting: Setting,
    /// `[view] hdr`.
    #[cfg_attr(not(feature = "video"), expect(dead_code))]
    hdr: bool,
    /// winit's view in the window, or why there is no wide colour.
    view: Result<Retained<NSView>, &'static str>,
    /// The window's screen shows Display P3.
    screen: bool,
    /// A picture past sRGB has been here: before it nothing is said.
    met: bool,
    /// The space of what this frame draws.
    drawn: Space,
    verbose: bool,
}

impl WideColour {
    /// A view tile's: it shares the tiles window, whose other tiles are sRGB.
    pub(crate) fn off() -> WideColour {
        WideColour {
            setting: Setting::Off,
            hdr: false,
            view: Err("a view tile"),
            screen: false,
            met: false,
            drawn: Space::Srgb,
            verbose: false,
        }
    }

    /// The window's. Only with eframe's OpenGL renderer: Metal's layer has a colour space of its own.
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        setting: Setting,
        hdr: bool,
        verbose: bool,
    ) -> WideColour {
        let view = if setting == Setting::Off && !hdr {
            Err("wide_colour and hdr are \"off\"")
        } else if cc.gl.is_none() {
            Err("the renderer is not glow")
        } else {
            match cc.window_handle().map(|h| h.as_raw()) {
                Ok(RawWindowHandle::AppKit(h)) => {
                    // SAFETY: winit's live view, retained from here on; eframe calls this on the main thread
                    let view = unsafe { Retained::retain(h.ns_view.as_ptr().cast::<NSView>()) };
                    view.ok_or("the window has no view")
                }
                _ => Err("the window is not macOS' own"),
            }
        };
        if view.is_ok() {
            cc.egui_ctx.add_plugin(OwnColours);
        }
        WideColour {
            setting,
            hdr,
            view,
            met: false,
            verbose,
            ..WideColour::off()
        }
    }

    /// The frame starts: the window may be on another screen now.
    pub(crate) fn begin(&mut self, _ctx: &egui::Context) {
        self.drawn = Space::Srgb;
        let Ok(view) = &self.view else {
            return;
        };
        let screen = view.window().and_then(|w| w.screen());
        // between two screens there is none: the last one's word stays
        let wide = screen.map(|s| s.canRepresentDisplayGamut(NSDisplayGamut::P3));
        if wide.is_some_and(|wide| wide != self.screen) {
            self.screen = !self.screen;
            self.say_screen();
        }
    }

    /// A picture past sRGB is here.
    pub(crate) fn met(&mut self, _ctx: &egui::Context) {
        if !self.met {
            self.met = true;
            self.say_screen();
        }
    }

    /// What the window should show past sRGB now, as far as the settings and the screen go.
    pub(crate) fn reach(&self) -> Reach {
        Reach {
            wide: self.view.is_ok()
                && (self.setting == Setting::On || (self.setting == Setting::Auto && self.screen)),
            // a photo's: the window itself cannot be in HDR
            hdr: false,
        }
    }

    /// Whether a video can have its real brightness: the setting, a screen that goes past white, and macOS 14's refresh
    /// signal.
    #[cfg(feature = "video")]
    pub(crate) fn video_hdr(&self) -> bool {
        let Some(view) = self.view.as_ref().ok().filter(|_| self.hdr) else {
            return false;
        };
        view.respondsToSelector(sel!(displayLinkWithTarget:selector:))
            && view
                .window()
                .and_then(|w| w.screen())
                .is_some_and(|s| s.maximumPotentialExtendedDynamicRangeColorComponentValue() > 1.0)
    }

    /// The frame draws a picture in `space`: the whole window is in it.
    pub(crate) fn drew(&mut self, space: Space) {
        self.drawn = space;
    }

    /// The space of what this frame has drawn so far: an sRGB texture beside it is converted.
    pub(crate) fn in_this_frame(&self) -> Space {
        self.drawn
    }

    /// The frame ends, before its buffer goes out: the tag it needs.
    pub(crate) fn end(&mut self) {
        if space() == self.drawn {
            return;
        }
        let Some(window) = self.view.as_ref().ok().and_then(|v| v.window()) else {
            return;
        };
        let (tag, what) = match self.drawn {
            Space::Wide => (NSColorSpace::displayP3ColorSpace(), "Display P3"),
            // nothing is decoded or drawn for HDR (`reach`)
            Space::Srgb | Space::Hdr => (NSColorSpace::sRGBColorSpace(), "sRGB"),
        };
        window.setColorSpace(Some(&tag));
        // the surface OpenGL draws to takes the window's new space only when the context is told to look
        #[expect(deprecated, reason = "eframe's glow renderer draws with macOS' OpenGL")]
        if let Some(context) = objc2_app_kit::NSOpenGLContext::currentContext() {
            if let Some(main) = objc2::MainThreadMarker::new() {
                context.update(main);
            }
        }
        TAGGED.store(self.drawn as u8, Ordering::Relaxed);
        if self.verbose {
            println!("blik: window colours {what}");
        }
    }

    fn say_screen(&self) {
        if !(self.verbose && self.met) {
            return;
        }
        if let Err(why) = &self.view {
            println!("blik: wide colour: not here: {why}");
            return;
        }
        let screen = if self.screen { "Display P3" } else { "sRGB" };
        let does = if self.reach().wide { "wide" } else { "sRGB" };
        println!("blik: wide colour: the screen is {screen}: {does}");
    }
}
