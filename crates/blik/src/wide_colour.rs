//! Wide colours and HDR on screen (T-460, D-436, DESIGN 30.1; T-526, D-439, DESIGN 30.2): blik speaks Wayland's
//! `wp_color_manager_v1` on eframe's own window, since egui and eframe do not. While a picture with colours past
//! sRGB is the one shown, the window is tagged BT.2020 with gamma 2.2, for an HDR one BT.2020 with PQ;
//! otherwise it carries no tag, as before.
//!
//! - The tag is double-buffered: it goes with the frame that draws the converted picture.
//! - The whole window has one colour space, so blik's own colours are converted on the finished shapes.
//! - The link is made with the window, before it is on a screen: sway tells a window its screen's colours
//!   when it enters the screen, and one that asks later is told sRGB for good.

use std::sync::atomic::Ordering;

use blik_core::colour::{Reach, Space};
use blik_core::config::WideColour as Setting;
use eframe::egui;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::color_management::v1::client::{
    wp_color_management_surface_feedback_v1::WpColorManagementSurfaceFeedbackV1 as Feedback,
    wp_color_management_surface_v1::WpColorManagementSurfaceV1 as Tag,
    wp_color_manager_v1::{self as manager, WpColorManagerV1 as Manager},
    wp_image_description_creator_params_v1::WpImageDescriptionCreatorParamsV1 as Creator,
    wp_image_description_info_v1::{self as info, WpImageDescriptionInfoV1 as Info},
    wp_image_description_v1::{self as description, WpImageDescriptionV1 as Description},
};

pub(crate) use crate::own_colours::space;
use crate::own_colours::{OwnColours, TAGGED};

/// After the first picture with such colours, when to look for the compositor's word, in ms: it comes when
/// the window is on its screen, maybe after that picture's frame, and an idle window draws none to hear it.
const LISTEN: [u64; 3] = [0, 50, 250];

/// The window's display and surface, as winit owns them.
#[derive(Clone, Copy)]
struct Handles {
    display: usize,
    surface: usize,
}

impl Handles {
    fn of(cc: &eframe::CreationContext<'_>) -> Option<Handles> {
        match (
            cc.display_handle().ok()?.as_raw(),
            cc.window_handle().ok()?.as_raw(),
        ) {
            (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(w)) => Some(Handles {
                display: d.display.as_ptr() as usize,
                surface: w.surface.as_ptr() as usize,
            }),
            _ => None,
        }
    }
}

/// What the compositor says about the window's screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Srgb,
    /// BT.2020 or PQ: the screen is in HDR.
    Hdr,
}

enum Link {
    /// Not here, and why: the setting, the renderer, the compositor.
    None(String),
    Made(Box<Made>),
}

pub(crate) struct WideColour {
    setting: Setting,
    /// `[view] hdr = "auto"`.
    hdr: bool,
    link: Link,
    /// A picture past sRGB has been here: before it nothing is said.
    met: bool,
    /// The space of what this frame draws.
    drawn: Space,
    /// How many of [`LISTEN`] are left.
    listen: usize,
    verbose: bool,
}

impl WideColour {
    /// A view tile's: it shares the tiles window, whose other tiles are sRGB.
    pub(crate) fn off() -> WideColour {
        WideColour {
            setting: Setting::Off,
            hdr: false,
            link: Link::None(String::new()),
            met: false,
            drawn: Space::Srgb,
            listen: 0,
            verbose: false,
        }
    }

    /// The window's. Only with eframe's OpenGL renderer: under Vulkan the driver may take the window's one
    /// colour object for itself (T-527).
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        setting: Setting,
        hdr: bool,
        verbose: bool,
    ) -> WideColour {
        let made = if setting == Setting::Off && !hdr {
            Err("wide_colour and hdr are \"off\"".to_string())
        } else if cc.gl.is_none() {
            Err("the renderer is not glow".to_string())
        } else {
            Handles::of(cc)
                .ok_or_else(|| "the window is not a Wayland one".to_string())
                .and_then(Made::new)
        };
        let link = match made {
            Ok(m) => {
                cc.egui_ctx.add_plugin(OwnColours);
                Link::Made(Box::new(m))
            }
            Err(why) => Link::None(why),
        };
        WideColour {
            setting,
            hdr,
            link,
            met: false,
            drawn: Space::Srgb,
            listen: 0,
            verbose,
        }
    }

    /// The frame starts: what the compositor said since the last one.
    pub(crate) fn begin(&mut self, ctx: &egui::Context) {
        self.drawn = Space::Srgb;
        let Link::Made(m) = &mut self.link else {
            return;
        };
        let was = m.state.screen;
        match m.follow() {
            Ok(()) if m.state.screen != was => {
                self.listen = 0;
                self.say_screen();
            }
            Ok(()) => {
                if let Some(ms) = LISTEN.iter().rev().take(self.listen).next_back() {
                    ctx.request_repaint_after(std::time::Duration::from_millis(*ms));
                    self.listen -= 1;
                }
            }
            Err(e) => {
                self.link = Link::None(e);
                self.say_screen();
            }
        }
    }

    /// A picture past sRGB is here: the first one makes blik look for the compositor's word.
    pub(crate) fn met(&mut self, ctx: &egui::Context) {
        if self.met {
            return;
        }
        self.met = true;
        self.say_screen();
        let now = self.reach();
        let more = (self.setting != Setting::Off && !now.wide) || (self.hdr && !now.hdr);
        if matches!(self.link, Link::Made(_)) && more {
            self.listen = LISTEN.len();
            ctx.request_repaint();
        }
    }

    /// What the window should show past sRGB now, as far as the settings and the screen go.
    pub(crate) fn reach(&self) -> Reach {
        let Link::Made(m) = &self.link else {
            return Reach::default();
        };
        let in_hdr = m.state.screen == Screen::Hdr;
        Reach {
            wide: self.setting == Setting::On || (self.setting == Setting::Auto && in_hdr),
            hdr: self.hdr && in_hdr && m.pq.is_some(),
        }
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
        let Link::Made(m) = &self.link else {
            return;
        };
        let (tag, what) = match self.drawn {
            Space::Srgb => (None, "sRGB, no tag"),
            Space::Wide => (Some(&m.bt2020), "BT.2020"),
            // nothing is decoded or drawn for HDR without the description (`reach`)
            Space::Hdr => (m.pq.as_ref(), "BT.2020 PQ, HDR"),
        };
        match tag {
            Some(t) => m
                .tag
                .set_image_description(t, manager::RenderIntent::Perceptual),
            None => m.tag.unset_image_description(),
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
        let m = match &self.link {
            Link::Made(m) => m,
            Link::None(why) => {
                println!("blik: wide colour: not here: {why}");
                return;
            }
        };
        let screen = match m.state.screen {
            Screen::Hdr => "the screen is in HDR",
            Screen::Srgb => "the screen is sRGB, says the compositor",
        };
        let reach = self.reach();
        let does = if reach.wide { "wide" } else { "sRGB" };
        let hdr = if reach.hdr { ", HDR as HDR" } else { "" };
        println!("blik: wide colour: {screen}: {does}{hdr}");
    }
}

/// The compositor's side: an event queue of blik's own on winit's connection.
struct Made {
    queue: EventQueue<State>,
    state: State,
    tag: Tag,
    feedback: Feedback,
    bt2020: Description,
    /// BT.2020 with PQ, where the compositor takes it.
    pq: Option<Description>,
}

struct State {
    parametric: bool,
    gamma22: bool,
    pq: bool,
    primaries_2020: bool,
    /// The answer about blik's own description.
    ready: Option<Result<(), String>>,
    screen: Screen,
    /// What the description being read says so far.
    read: Screen,
    asked: bool,
    changed: bool,
}

impl Made {
    fn new(h: Handles) -> Result<Made, String> {
        let said = |e: &dyn std::fmt::Display| e.to_string();
        // SAFETY: winit's wl_display, alive as long as its event loop; this backend never closes it, and
        // eframe drops App, which holds it, while the loop still runs (`save_and_destroy`)
        let backend = unsafe { Backend::from_foreign_display(h.display as *mut _) };
        let conn = Connection::from_backend(backend);
        let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| said(&e))?;
        let qh = queue.handle();
        let manager: Manager = globals
            .bind(&qh, 1..=2, ())
            .map_err(|_| "the compositor has no wp_color_manager_v1".to_string())?;
        let mut state = State {
            parametric: false,
            gamma22: false,
            pq: false,
            primaries_2020: false,
            ready: None,
            screen: Screen::Srgb,
            read: Screen::Srgb,
            asked: false,
            changed: false,
        };
        queue.roundtrip(&mut state).map_err(|e| said(&e))?;
        if !(state.parametric && state.gamma22 && state.primaries_2020) {
            return Err("the compositor takes no BT.2020 window with gamma 2.2".into());
        }
        // SAFETY: winit's wl_surface of this window, alive as long as it
        let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), h.surface as *mut _) };
        let surface = WlSurface::from_id(&conn, id.map_err(|e| said(&e))?).map_err(|e| said(&e))?;
        let tag = manager.get_surface(&surface, &qh, ());
        let feedback = manager.get_surface_feedback(&surface, &qh, ());
        let describe = |tf| {
            let creator = manager.create_parametric_creator(&qh, ());
            creator.set_primaries_named(manager::Primaries::Bt2020);
            creator.set_tf_named(tf);
            creator.create(&qh, Whose::Ours)
        };
        let bt2020 = describe(manager::TransferFunction::Gamma22);
        let mut made = Made {
            queue,
            state,
            tag,
            feedback,
            bt2020,
            pq: None,
        };
        made.ask()?;
        made.answer()?;
        if made.state.pq {
            let pq = describe(manager::TransferFunction::St2084Pq);
            // refused after all: colours past sRGB still work
            made.pq = made.answer().is_ok().then_some(pq);
        }
        Ok(made)
    }

    /// Wait for the compositor's answer about the description made last.
    fn answer(&mut self) -> Result<(), String> {
        loop {
            if let Some(said) = self.state.ready.take() {
                return said;
            }
            self.queue
                .blocking_dispatch(&mut self.state)
                .map_err(|e| e.to_string())?;
        }
    }

    /// Ask what the window's screen is, and wait for the answer (70 us, S36).
    fn ask(&mut self) -> Result<(), String> {
        self.state.asked = true;
        self.feedback
            .get_preferred_parametric(&self.queue.handle(), Whose::Screens);
        while self.state.asked {
            self.queue
                .blocking_dispatch(&mut self.state)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Take the events winit has read for this queue; a changed screen is asked about again.
    fn follow(&mut self) -> Result<(), String> {
        self.queue
            .dispatch_pending(&mut self.state)
            .map_err(|e| e.to_string())?;
        if std::mem::take(&mut self.state.changed) {
            self.ask()?;
        }
        Ok(())
    }
}

/// Whose description an event is about.
#[derive(Clone, Copy, PartialEq)]
enum Whose {
    Ours,
    Screens,
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<Manager, ()> for State {
    fn event(
        s: &mut Self,
        _: &Manager,
        e: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use manager::{Feature, Primaries, TransferFunction};
        match e {
            manager::Event::SupportedFeature { feature } => {
                s.parametric |= matches!(feature, WEnum::Value(Feature::Parametric));
            }
            manager::Event::SupportedTfNamed { tf } => {
                s.gamma22 |= matches!(tf, WEnum::Value(TransferFunction::Gamma22));
                s.pq |= matches!(tf, WEnum::Value(TransferFunction::St2084Pq));
            }
            manager::Event::SupportedPrimariesNamed { primaries } => {
                s.primaries_2020 |= matches!(primaries, WEnum::Value(Primaries::Bt2020));
            }
            _ => {}
        }
    }
}

impl Dispatch<Description, Whose> for State {
    fn event(
        s: &mut Self,
        d: &Description,
        e: description::Event,
        whose: &Whose,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match (e, whose) {
            (description::Event::Failed { msg, .. }, Whose::Ours) => {
                s.ready = Some(Err(format!("the compositor refused BT.2020: {msg}")));
            }
            (_, Whose::Ours) => s.ready = Some(Ok(())),
            // no screen under the window yet: sRGB until the compositor says otherwise
            (description::Event::Failed { .. }, Whose::Screens) => {
                (s.screen, s.asked) = (Screen::Srgb, false);
                d.destroy();
            }
            (_, Whose::Screens) => {
                s.read = Screen::Srgb;
                d.get_information(qh, ());
                d.destroy();
            }
        }
    }
}

impl Dispatch<Info, ()> for State {
    fn event(
        s: &mut Self,
        _: &Info,
        e: info::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use manager::{Primaries, TransferFunction};
        match e {
            info::Event::PrimariesNamed {
                primaries: WEnum::Value(Primaries::Bt2020),
            } => {
                s.read = Screen::Hdr;
            }
            info::Event::TfNamed {
                tf: WEnum::Value(TransferFunction::St2084Pq),
            } => {
                s.read = Screen::Hdr;
            }
            info::Event::Done => (s.screen, s.asked) = (s.read, false),
            _ => {}
        }
    }
}

impl Dispatch<Feedback, ()> for State {
    fn event(
        s: &mut Self,
        _: &Feedback,
        _: <Feedback as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.changed = true;
    }
}

macro_rules! silent {
    ($($t:ty),*) => {$(
        impl Dispatch<$t, ()> for State {
            fn event(
                _: &mut Self,
                _: &$t,
                _: <$t as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}
silent!(Tag, Creator);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_wayland_window_nothing_is_wide() {
        let mut w = WideColour::off();
        let ctx = egui::Context::default();
        w.begin(&ctx);
        w.met(&ctx);
        assert_eq!(w.reach(), Reach::default());
        w.drew(Space::Hdr);
        assert_eq!(w.in_this_frame(), Space::Hdr);
        w.end();
        assert_eq!(space(), Space::Srgb);
    }
}
