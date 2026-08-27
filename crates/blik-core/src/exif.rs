//! EXIF orientation: read the tag and rotate/flip pixels so images display upright.
//!
//! Cameras store the sensor pixels as-shot and set an Orientation tag (1..8) saying how to rotate/mirror
//! for display. Ignoring it shows portrait phone photos sideways, so the decode path always applies it.

use crate::DecodedImage;

/// Read the EXIF Orientation tag (1..8) from encoded image bytes, if present.
///
/// 1 = normal; 3/6/8 = rotated; 2/4/5/7 = mirrored. Returns `None` when there is no EXIF block (e.g. PNG).
pub fn read_orientation_bytes(bytes: &[u8]) -> Option<u32> {
    let mut cursor = std::io::Cursor::new(bytes);
    let exif = exif::Reader::new().read_from_container(&mut cursor).ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)
}

/// Apply an EXIF orientation to pixels, returning upright pixels. Orientation 1 (and any unknown value) is
/// a no-op the caller should skip; kept total here for safety. Values 5..8 swap width and height.
pub fn apply_orientation(img: DecodedImage, orient: u32) -> DecodedImage {
    use image::imageops::{flip_horizontal, flip_vertical, rotate180, rotate270, rotate90};

    let buf = match image::RgbaImage::from_raw(img.width, img.height, img.rgba) {
        Some(b) => b,
        // Length invariant broken (should be impossible): return an empty image rather than panic.
        None => {
            return DecodedImage {
                width: 0,
                height: 0,
                rgba: Vec::new(),
            }
        }
    };
    let out = match orient {
        2 => flip_horizontal(&buf),
        3 => rotate180(&buf),
        4 => flip_vertical(&buf),
        5 => rotate90(&flip_horizontal(&buf)),
        6 => rotate90(&buf),
        7 => rotate270(&flip_horizontal(&buf)),
        8 => rotate270(&buf),
        _ => buf,
    };
    DecodedImage {
        width: out.width(),
        height: out.height(),
        rgba: out.into_raw(),
    }
}
