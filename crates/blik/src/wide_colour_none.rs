//! Wide colours go over a Wayland protocol (`wide_colour.rs`); a window on Windows or macOS gets every picture in sRGB.

use blik_core::colour::{Reach, Space};
use blik_core::config::WideColour as Setting;
use eframe::egui;

pub(crate) fn space() -> Space {
    Space::Srgb
}

pub(crate) struct WideColour;

impl WideColour {
    pub(crate) fn off() -> WideColour {
        WideColour
    }

    pub(crate) fn new(
        _cc: &eframe::CreationContext<'_>,
        _setting: Setting,
        _gpu: bool,
        _verbose: bool,
    ) -> WideColour {
        WideColour
    }

    pub(crate) fn begin(&mut self, _ctx: &egui::Context) {}

    pub(crate) fn met(&mut self, _ctx: &egui::Context) {}

    pub(crate) fn reach(&self) -> Reach {
        Reach::default()
    }

    pub(crate) fn drew(&mut self, _space: Space) {}

    pub(crate) fn in_this_frame(&self) -> Space {
        Space::Srgb
    }

    pub(crate) fn end(&mut self) {}
}
