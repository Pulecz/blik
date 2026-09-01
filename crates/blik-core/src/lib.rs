//! blik-core - the toolkit-agnostic core of the blik image viewer/organizer.
//!
//! v0.1 walking skeleton: the pieces a front-end sits on - a decode input `Source`, `decode` + EXIF
//! orientation, a directory `scan`, the background `Prefetcher` window (the read-ahead + in-flight-handoff
//! model), and plain `view` math. NO GUI/toolkit dependency lives here (DESIGN.md section 4, risk R-1): the
//! egui front-end (crates/blik) and any future softbuffer / CLI / TUI front-end all reuse this.

pub mod config;
pub mod cull;
pub mod decode;
pub mod exif;
pub mod fileops;
pub mod input;
pub mod playlist;
pub mod prefetch;
pub mod scan;
pub mod source;
pub mod thumbs;
pub mod view;

pub use config::{default_info_fields, InfoField, LoadedConfig};
pub use decode::{decode, DecodeError, Decoder, ImageDecoder};
pub use input::{Command, Key, KeyChord, Keymap, Mode, Mods};
pub use playlist::{Item, ItemId, Playlist};
pub use prefetch::{prefetch_radius, Prefetcher, Ready, FRAME_BYTES_ESTIMATE};
pub use scan::{scan_dir, sort_paths, SortKey};
pub use source::Source;
pub use thumbs::Thumbnailer;
pub use view::{base_scale, fit_scale, ScaleMode, ViewState};

/// The complete shipped default configuration - also the `blik init` payload and the upgrade-notice
/// template (a packaging standard/xdg-config-defaults.md). blik runs identically with no config file.
pub const DEFAULT_CONFIG: &str = include_str!("../default-config.toml");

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

/// Downscale `img` to fit within `max` pixels on each side, preserving aspect (bilinear). Returns a clone
/// unchanged if already within bounds. Used to keep a texture under the GPU's max dimension (a huge image
/// otherwise crashes the wgpu texture upload).
pub fn downscale_to_fit(img: &DecodedImage, max: u32) -> DecodedImage {
    if max == 0 || (img.width <= max && img.height <= max) {
        return img.clone();
    }
    let scale = max as f32 / img.width.max(img.height) as f32;
    let nw = ((img.width as f32 * scale).round() as u32).clamp(1, max);
    let nh = ((img.height as f32 * scale).round() as u32).clamp(1, max);
    let buf = image::RgbaImage::from_raw(img.width, img.height, img.rgba.clone())
        .expect("DecodedImage rgba length matches width*height*4");
    let resized = image::imageops::resize(&buf, nw, nh, image::imageops::FilterType::Triangle);
    DecodedImage {
        width: resized.width(),
        height: resized.height(),
        rgba: resized.into_raw(),
    }
}

/// One frame of a (possibly animated) image: pixels plus how long to show them.
#[derive(Debug, Clone)]
pub struct Frame {
    pub image: DecodedImage,
    /// Display duration in milliseconds (0 for a still image; clamped to a sane minimum for animations).
    pub delay_ms: u16,
}

/// A decoded image as one or more frames. A still image is exactly one frame (delay 0); an animated GIF /
/// WebP is many. This is what the decoder returns and the prefetch cache holds.
#[derive(Debug, Clone)]
pub struct Frames {
    pub frames: Vec<Frame>,
}

impl Frames {
    /// Wrap a single still image.
    pub fn still(image: DecodedImage) -> Self {
        Frames {
            frames: vec![Frame { image, delay_ms: 0 }],
        }
    }

    /// More than one frame.
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// Total decoded bytes across all frames (for cache budgeting).
    pub fn bytes(&self) -> usize {
        self.frames.iter().map(|f| f.image.rgba.len()).sum()
    }

    /// Total loop duration in milliseconds (at least 1). Saturates at `u32::MAX` rather than overflowing:
    /// a hostile file with 65k+ frames of maximal delay must not panic the decode path (it just loops
    /// once per ~49 days).
    pub fn total_ms(&self) -> u32 {
        self.frames
            .iter()
            .map(|f| f.delay_ms.max(1) as u32)
            .fold(0u32, |acc, d| acc.saturating_add(d))
            .max(1)
    }

    /// Cumulative delay in milliseconds to the START of frame `k` (0 for frame 0). Feeding this to the
    /// animation clock pins the view on frame `k` - used by mpv-style manual frame stepping (`,` / `.`).
    /// `k` past the last frame clamps to the last frame's start. Saturating, like `total_ms`.
    pub fn start_ms_of_frame(&self, k: usize) -> u32 {
        let k = k.min(self.frames.len().saturating_sub(1));
        self.frames
            .iter()
            .take(k)
            .map(|f| f.delay_ms.max(1) as u32)
            .fold(0u32, |acc, d| acc.saturating_add(d))
    }

    /// The frame index shown at `elapsed_ms` into a looping animation.
    pub fn frame_at(&self, elapsed_ms: u32) -> usize {
        if self.frames.len() <= 1 {
            return 0;
        }
        let mut t = elapsed_ms % self.total_ms();
        for (i, f) in self.frames.iter().enumerate() {
            let d = f.delay_ms.max(1) as u32;
            if t < d {
                return i;
            }
            t -= d;
        }
        self.frames.len() - 1
    }

    /// Milliseconds from `elapsed_ms` until the next frame boundary (for scheduling a repaint). `u32::MAX`
    /// for a still image (never repaint on a timer).
    pub fn ms_to_next_frame(&self, elapsed_ms: u32) -> u32 {
        if self.frames.len() <= 1 {
            return u32::MAX;
        }
        let mut t = elapsed_ms % self.total_ms();
        for f in &self.frames {
            let d = f.delay_ms.max(1) as u32;
            if t < d {
                return d - t;
            }
            t -= d;
        }
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_ms_of_frame_accumulates_delays() {
        let frame = |d: u16| Frame {
            image: DecodedImage {
                width: 1,
                height: 1,
                rgba: vec![0; 4],
            },
            delay_ms: d,
        };
        let fs = Frames {
            frames: vec![frame(100), frame(50), frame(30)],
        };
        assert_eq!(fs.start_ms_of_frame(0), 0);
        assert_eq!(fs.start_ms_of_frame(1), 100);
        assert_eq!(fs.start_ms_of_frame(2), 150);
        // pinning the clock to a frame's start ms round-trips through frame_at
        assert_eq!(fs.frame_at(fs.start_ms_of_frame(2)), 2);
        // past the end clamps to the last frame's start
        assert_eq!(fs.start_ms_of_frame(99), 150);
    }

    #[test]
    fn animation_clocks_saturate_on_pathological_delays() {
        // 65,600 frames x 65,535 ms exceeds u32::MAX; the sum must saturate, never panic or wrap.
        let frame = Frame {
            image: DecodedImage {
                width: 1,
                height: 1,
                rgba: vec![0; 4],
            },
            delay_ms: u16::MAX,
        };
        let fs = Frames {
            frames: vec![frame; 65_600],
        };
        assert_eq!(fs.total_ms(), u32::MAX);
        assert_eq!(fs.start_ms_of_frame(65_599), u32::MAX);
        // the clock helpers still answer with in-range values
        assert!(fs.frame_at(u32::MAX - 1) < fs.frames.len());
        assert!(fs.ms_to_next_frame(u32::MAX - 1) >= 1);
    }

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
