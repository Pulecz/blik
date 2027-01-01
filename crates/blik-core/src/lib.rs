//! blik-core - the toolkit-agnostic core of the blik image viewer/organizer.
//!
//! v0.1 walking skeleton: the pieces a front-end sits on - a decode input `Source`, `decode` + EXIF
//! orientation, a directory `scan`, the background `Prefetcher` window (the read-ahead + in-flight-handoff
//! model), and plain `view` math. NO GUI/toolkit dependency lives here (DESIGN.md section 4, risk R-1): the
//! egui front-end (crates/blik) and any future softbuffer / CLI / TUI front-end all reuse this.

#[macro_use]
pub mod say;

pub mod archive;
pub mod batch;
pub mod beside;
pub mod besteffort;
pub mod burst;
pub mod capture;
pub mod cell_name;
pub mod check;
pub mod chrome;
pub mod clip_screens;
pub mod clipboard;
pub mod collage;
pub mod colour;
pub mod compare;
pub mod config;
pub mod counts;
pub mod cull;
pub mod decode;
pub mod details;
pub mod dupes;
pub mod edit;
pub mod edit_undo;
pub mod edl;
pub mod encode;
pub mod events;
pub mod exif;
pub mod fileops;
pub mod filter;
pub mod grid_layout;
pub mod hdr;
#[cfg(feature = "heif")]
mod heif_tiles;
pub mod history;
pub mod icon;
pub mod input;
#[cfg(feature = "ipc")]
pub mod ipc;
pub(crate) mod jpeg_meta;
pub mod jpeg_thumb;
pub mod jpeg_turn;
#[cfg(feature = "jxl")]
pub mod jxl;
pub mod link;
pub mod lut;
#[cfg(test)]
mod manual;
pub mod module;
pub mod mosaic;
pub mod names;
pub mod open_with;
pub mod organize;
pub mod os;
pub mod pack;
pub mod palette;
pub mod pass;
pub mod places;
pub mod playable;
pub mod playlist;
pub mod plugin;
#[cfg(feature = "wasm")]
pub mod plugin_jobs;
pub mod prefetch;
mod previews;
pub mod query;
pub mod raw;
pub mod recent;
pub mod recompress;
#[cfg(any(windows, test))]
mod recycled;
pub mod save;
pub mod scan;
pub mod session;
mod share;
pub mod sharpness;
pub mod sheet;
pub mod sizes;
pub mod slideshow;
pub mod source;
pub mod spread;
pub mod srgb;
pub mod stats;
pub mod strip;
mod svg_cost;
pub mod svg_helper;
#[cfg(test)]
mod temp_root;
#[cfg(test)]
mod testutil;
pub mod thumb_cache;
pub mod thumbs;
pub mod tile_menu;
pub mod tiles;
pub mod tone;
pub mod tracks;
pub mod tree;
#[cfg(feature = "turbo")]
mod turbo;
pub mod turns;
pub mod units;
pub mod videotools;
pub mod view;
pub mod watch;
pub mod webp;
pub mod wide;
pub mod written;
pub mod xmp;

pub use config::{
    default_full_info_fields, default_info_fields, default_video_info_fields, InfoField,
    LoadedConfig, Palette, VideoInfoField,
};
pub use decode::{decode, DecodeError, Decoder, ImageDecoder};
pub use edit::{
    bulk_class, crop_grid, write_bulk, write_crop, write_crop_undoable, write_transform,
    write_transform_undoable, BulkClass, BulkResult, CropRect, EditOp, EditOptions, Orient,
    WriteOutcome,
};
pub use input::{Command, Key, KeyChord, KeyProfile, Keymap, Mode, Mods};
pub use playlist::{Item, ItemId, Playlist};
pub use prefetch::{prefetch_radius, Limits, Prefetcher, Ready, FRAME_BYTES_ESTIMATE};

pub use scan::{natural_cmp, natural_path_cmp, scan_dir, scan_dir_with, sort_paths, SortKey};
pub use source::Source;
pub use thumbs::Thumbnailer;
pub use tree::{Nav, NavEffect, Row, RowKind, Tree};
pub use view::{base_scale, fit_scale, ScaleMode, ViewState};

/// The complete shipped default configuration - also the `blik init` payload and the upgrade-notice
/// template (the packaging standard's xdg-config-defaults.md). blik runs identically with no config file.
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

/// Downscale `img` to fit within `max` pixels on each side, preserving aspect. Returns a clone unchanged
/// if already within bounds. Used to keep a texture under the GPU's max dimension (a huge image otherwise
/// crashes the wgpu texture upload) and for thumbnails. See [`scale_to_fit`].
pub fn downscale_to_fit(img: &DecodedImage, max: u32) -> DecodedImage {
    if max == 0 {
        return img.clone();
    }
    scale_to_fit(img, max, max)
}

/// The size `img` gets when downscaled to fit inside `max_w` x `max_h` (aspect kept, never enlarged);
/// its own size when it already fits. A zero bound means "no bound on that axis".
pub fn fit_dims(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (w, h);
    }
    let sw = if max_w == 0 {
        1.0
    } else {
        max_w as f64 / w as f64
    };
    let sh = if max_h == 0 {
        1.0
    } else {
        max_h as f64 / h as f64
    };
    let s = sw.min(sh).min(1.0);
    if s >= 1.0 {
        return (w, h);
    }
    (
        ((w as f64 * s).round() as u32).max(1),
        ((h as f64 * s).round() as u32).max(1),
    )
}

/// Downscale `img` to fit inside `max_w` x `max_h` (aspect kept, never enlarged; a zero bound = no bound
/// on that axis). Returns a clone unchanged when it already fits. Box filter through `fast_image_resize`:
/// 17 ms for a 16 MP frame to a 3440x1416 region on the bench rig, where `image::imageops::resize` took
/// 92 ms (spikes/decode_crates) - the step every decode-to-fit cache entry pays on the worker thread.
pub fn scale_to_fit(img: &DecodedImage, max_w: u32, max_h: u32) -> DecodedImage {
    let (nw, nh) = fit_dims(img.width, img.height, max_w, max_h);
    scale_to(img, nw, nh)
}

/// Resample `img` to exactly `nw` x `nh` for an OUTPUT file (the batch commands): Lanczos3, the sharp
/// filter libvips and ImageMagick shrink photos with, and alpha-aware (premultiplied while resampling,
/// so a transparent pixel's hidden colour cannot bleed into its neighbours). The viewer keeps the
/// cheaper Box filter of [`scale_to`] - a display copy is thrown away, a written file is not.
pub fn scale_for_output(img: &DecodedImage, nw: u32, nh: u32) -> DecodedImage {
    use fast_image_resize as fir;
    if (nw, nh) == (img.width, img.height)
        || img.width == 0
        || img.height == 0
        || nw == 0
        || nh == 0
    {
        return img.clone();
    }
    let src = fir::images::ImageRef::new(img.width, img.height, &img.rgba, fir::PixelType::U8x4)
        .expect("DecodedImage rgba length matches width*height*4");
    let mut dst = fir::images::Image::new(nw, nh, fir::PixelType::U8x4);
    let opts = fir::ResizeOptions::new()
        .resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Lanczos3))
        .use_alpha(true);
    fir::Resizer::new()
        .resize(&src, &mut dst, &opts)
        .expect("same pixel type on both sides");
    DecodedImage {
        width: nw,
        height: nh,
        rgba: dst.into_vec(),
    }
}

/// Resample `img` to exactly `nw` x `nh` (Box filter, see [`scale_to_fit`]). A clone when the size is
/// already right or either side is zero. Takes the exact target so a caller that computed the fit size
/// once ([`fit_dims`]) gets that size back, not a second rounding of it.
pub fn scale_to(img: &DecodedImage, nw: u32, nh: u32) -> DecodedImage {
    use fast_image_resize as fir;
    if (nw, nh) == (img.width, img.height)
        || img.width == 0
        || img.height == 0
        || nw == 0
        || nh == 0
    {
        return img.clone();
    }
    let src = fir::images::ImageRef::new(img.width, img.height, &img.rgba, fir::PixelType::U8x4)
        .expect("DecodedImage rgba length matches width*height*4");
    let mut dst = fir::images::Image::new(nw, nh, fir::PixelType::U8x4);
    let opts = fir::ResizeOptions::new()
        .resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Box))
        // The pixels are straight (unpremultiplied) RGBA and the GPU samples them as such; resampling
        // them premultiplied and back would only cost time here.
        .use_alpha(false);
    fir::Resizer::new()
        .resize(&src, &mut dst, &opts)
        .expect("same pixel type on both sides");
    DecodedImage {
        width: nw,
        height: nh,
        rgba: dst.into_vec(),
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
    /// Why the file is damaged although it decoded (a cut-off JPEG: zune-jpeg pads it silently,
    /// spike S12) - the viewer shows it on screen (T-045). `None` for an intact file.
    pub damage: Option<String>,
    /// What the viewer's colour management did (T-052, D-285); `None` where it did not run (the
    /// batch commands, the plugins' copies).
    pub colour: Option<crate::colour::Colour>,
}

impl Frames {
    /// Wrap a single still image.
    pub fn still(image: DecodedImage) -> Self {
        Frames {
            frames: vec![Frame { image, delay_ms: 0 }],
            damage: None,
            colour: None,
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
    fn fit_dims_keeps_aspect_never_enlarges_and_treats_zero_as_unbounded() {
        assert_eq!(fit_dims(4592, 3448, 3440, 1416), (1886, 1416));
        assert_eq!(fit_dims(1342, 11035, 3440, 1416), (172, 1416));
        assert_eq!(fit_dims(1342, 11035, 8192, 8192), (996, 8192));
        assert_eq!(fit_dims(1000, 800, 3440, 1416), (1000, 800));
        assert_eq!(fit_dims(1000, 800, 0, 0), (1000, 800));
        assert_eq!(fit_dims(1000, 800, 0, 400), (500, 400));
        assert_eq!(fit_dims(0, 800, 100, 100), (0, 800));
    }

    #[test]
    fn scale_to_returns_the_exact_target_and_a_clone_when_unchanged() {
        let img = DecodedImage {
            width: 40,
            height: 20,
            rgba: (0..40 * 20 * 4).map(|i| (i % 251) as u8).collect(),
        };
        let out = scale_to(&img, 7, 3);
        assert_eq!((out.width, out.height), (7, 3));
        assert_eq!(out.rgba.len(), out.expected_len());
        let same = scale_to(&img, 40, 20);
        assert_eq!(same.rgba, img.rgba);
        // The fit path lands on the fit size without a second rounding (the 172x1414 bug).
        let tall = DecodedImage {
            width: 1342,
            height: 11035,
            rgba: vec![0u8; 1342 * 11035 * 4],
        };
        let f = scale_to_fit(&tall, 3440, 1416);
        assert_eq!((f.width, f.height), (172, 1416));
        assert_eq!(downscale_to_fit(&tall, 8192).height, 8192);
    }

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
            damage: None,
            colour: None,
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
            damage: None,
            colour: None,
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
