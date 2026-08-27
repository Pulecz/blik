//! blik-core - the toolkit-agnostic core of the blik image viewer/organizer.
//!
//! v0.1 walking skeleton: the pieces a front-end sits on - a decode input `Source`, `decode` + EXIF
//! orientation, a directory `scan`, the background `Prefetcher` window (the read-ahead + in-flight-handoff
//! model), and plain `view` math. NO GUI/toolkit dependency lives here (DESIGN.md section 4, risk R-1): the
//! egui front-end (crates/blik) and any future softbuffer / CLI / TUI front-end all reuse this.

pub mod config;
pub mod decode;
pub mod exif;
pub mod input;
pub mod prefetch;
pub mod scan;
pub mod source;
pub mod view;

pub use config::LoadedConfig;
pub use decode::{decode, DecodeError, Decoder, ImageDecoder};
pub use input::{Command, Key, KeyChord, Keymap, Mode, Mods};
pub use prefetch::Prefetcher;
pub use scan::scan_dir;
pub use source::Source;
pub use view::{base_scale, fit_scale, ScaleMode, ViewState};

/// A decoded image held in memory: 8-bit RGBA pixels plus dimensions.
///
/// `rgba` is row-major RGBA8 with `rgba.len() == width * height * 4`. This is exactly the buffer an egui
/// `ColorImage` (or a softbuffer blit) wants, so a front-end uploads it without a conversion copy.
#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl DecodedImage {
    /// The RGBA8 length invariant: `width * height * 4`.
    pub fn expected_len(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoded_image_len_invariant_holds_for_empty() {
        let img = DecodedImage {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
        assert_eq!(img.rgba.len(), img.expected_len());
    }
}
