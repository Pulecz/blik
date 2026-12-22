//! Wide colours on screen (T-460, D-436, DESIGN 30.1): blik speaks Wayland's `wp_color_manager_v1` on
//! eframe's own window, since egui and eframe do not. While a picture with colours past sRGB is the
//! one shown, the window is tagged BT.2020 with gamma 2.2; otherwise it carries no tag, as before.
//!
//! - The tag is double-buffered: it goes with the frame that draws the converted picture.
//! - The whole window has one colour space, so blik's own colours are converted on the finished shapes.
//! - The link is made with the window, before it is on a screen: sway tells a window its screen's colours
//!   when it enters the screen, and one that asks later is told sRGB for good.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use blik_core::config::WideColour as Setting;
use eframe::egui::{self, Color32};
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

/// After the first picture with such colours, when to look for the compositor's word, in ms: it comes when
/// the window is on its screen, maybe after that picture's frame, and an idle window draws none to hear it.
const LISTEN: [u64; 3] = [0, 50, 250];

/// blik's one window is tagged BT.2020.
static TAGGED: AtomicBool = AtomicBool::new(false);

/// Whether the window is tagged BT.2020 now: an sRGB texture made for it is converted (`wide::from_srgb`).
pub(crate) fn tagged() -> bool {
    TAGGED.load(Ordering::Relaxed)
}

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
    link: Link,
    /// A picture with colours past sRGB has been here: before it nothing is said.
    met: bool,
    /// This frame draws a wide picture.
    drawn: bool,
    /// How many of [`LISTEN`] are left.
    listen: usize,
    verbose: bool,
}

impl WideColour {
    /// A view tile's: it shares the tiles window, whose other tiles are sRGB.
    pub(crate) fn off() -> WideColour {
        WideColour {
            setting: Setting::Off,
            link: Link::None(String::new()),
            met: false,
            drawn: false,
            listen: 0,
            verbose: false,
        }
    }

    /// The window's. Only with eframe's OpenGL renderer: under Vulkan the driver may take the window's one
    /// colour object for itself (T-527).
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        setting: Setting,
        verbose: bool,
    ) -> WideColour {
        let made = if setting == Setting::Off {
            Err("wide_colour = \"off\"".to_string())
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
            link,
            met: false,
            drawn: false,
            listen: 0,
            verbose,
        }
    }

    /// The frame starts: what the compositor said since the last one.
    pub(crate) fn begin(&mut self, ctx: &egui::Context) {
        self.drawn = false;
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

    /// A picture with colours past sRGB is here: the first one makes blik look for the compositor's word.
    pub(crate) fn met(&mut self, ctx: &egui::Context) {
        if self.met {
            return;
        }
        self.met = true;
        self.say_screen();
        if matches!(self.link, Link::Made(_)) && !self.wanted() {
            self.listen = LISTEN.len();
            ctx.request_repaint();
        }
    }

    /// Whether the window should show colours past sRGB now, as far as the screen goes.
    pub(crate) fn wanted(&self) -> bool {
        match &self.link {
            Link::Made(m) => self.setting == Setting::On || m.state.screen == Screen::Hdr,
            _ => false,
        }
    }

    /// The frame draws a wide picture: the whole window is BT.2020.
    pub(crate) fn drew(&mut self) {
        self.drawn = true;
    }

    /// Whether this frame has drawn a wide picture so far: an sRGB texture beside it is converted.
    pub(crate) fn in_this_frame(&self) -> bool {
        self.drawn
    }

    /// The frame ends, before its buffer goes out: the tag it needs.
    pub(crate) fn end(&mut self) {
        if TAGGED.load(Ordering::Relaxed) == self.drawn {
            return;
        }
        let Link::Made(m) = &self.link else {
            return;
        };
        if self.drawn {
            m.tag
                .set_image_description(&m.bt2020, manager::RenderIntent::Perceptual);
        } else {
            m.tag.unset_image_description();
        }
        TAGGED.store(self.drawn, Ordering::Relaxed);
        if self.verbose {
            let what = if self.drawn {
                "BT.2020"
            } else {
                "sRGB, no tag"
            };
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
        let does = if self.wanted() { "wide" } else { "sRGB" };
        println!("blik: wide colour: {screen}: {does}");
    }
}

/// The compositor's side: an event queue of blik's own on winit's connection.
struct Made {
    queue: EventQueue<State>,
    state: State,
    tag: Tag,
    feedback: Feedback,
    bt2020: Description,
}

struct State {
    parametric: bool,
    gamma22: bool,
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
        let creator = manager.create_parametric_creator(&qh, ());
        creator.set_primaries_named(manager::Primaries::Bt2020);
        creator.set_tf_named(manager::TransferFunction::Gamma22);
        let bt2020 = creator.create(&qh, Whose::Ours);
        let mut made = Made {
            queue,
            state,
            tag,
            feedback,
            bt2020,
        };
        made.ask()?;
        while made.state.ready.is_none() {
            made.queue
                .blocking_dispatch(&mut made.state)
                .map_err(|e| said(&e))?;
        }
        made.state.ready.clone().unwrap_or(Ok(()))?;
        Ok(made)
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

/// blik's own colours for a tagged window, on the shapes egui has finished.
struct OwnColours;

impl egui::Plugin for OwnColours {
    fn debug_name(&self) -> &'static str {
        "blik-own-colours"
    }

    fn output_hook(&mut self, _: &egui::Context, output: &mut egui::FullOutput) {
        if !tagged() {
            return;
        }
        for s in &mut output.shapes {
            egui::epaint::shape_transform::adjust_colors(&mut s.shape, own_colour);
        }
    }
}

thread_local! {
    /// The colours converted so far: a frame has a few dozen, each on many shapes.
    static KNOWN: RefCell<HashMap<Color32, Color32>> = RefCell::default();
}

/// A picture's tint and every grey stay as they are.
#[expect(
    clippy::disallowed_methods,
    reason = "a role's colour in the window's colour space, not a new colour"
)]
fn own_colour(c: &mut Color32) {
    // PLACEHOLDER is egui's mark for "the text's fallback colour", which is converted on its own
    if (c.r() == c.g() && c.g() == c.b()) || *c == Color32::PLACEHOLDER {
        return;
    }
    KNOWN.with_borrow_mut(|known| {
        if known.len() > 4096 {
            known.clear();
        }
        *c = *known.entry(*c).or_insert_with(|| {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            let [r, g, b] = blik_core::wide::own_colour([r, g, b]);
            Color32::from_rgba_unmultiplied(r, g, b, a)
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greys_and_a_pictures_tint_stay_and_a_colour_moves() {
        for c in [
            Color32::WHITE,
            Color32::TRANSPARENT,
            Color32::PLACEHOLDER,
            Color32::WHITE.gamma_multiply(0.4),
            Color32::BLACK.gamma_multiply(0.8),
        ] {
            let mut d = c;
            own_colour(&mut d);
            assert_eq!(c, d);
        }
        let mut accent = crate::style::color([0x54, 0xa0, 0xf0]);
        own_colour(&mut accent);
        let [r, g, b, a] = accent.to_array();
        assert_eq!([r, g, b], blik_core::wide::own_colour([0x54, 0xa0, 0xf0]));
        assert_eq!(a, 255);
    }

    #[test]
    fn without_a_wayland_window_nothing_is_wide() {
        let mut w = WideColour::off();
        let ctx = egui::Context::default();
        w.begin(&ctx);
        w.met(&ctx);
        assert!(!w.wanted());
        w.drew();
        assert!(w.in_this_frame());
        w.end();
        assert!(!tagged());
    }
}
