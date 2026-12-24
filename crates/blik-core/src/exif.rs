//! EXIF orientation: read the tag and rotate/flip pixels so images display upright.
//!
//! Cameras store the sensor pixels as-shot and set an Orientation tag (1..8) saying how to rotate/mirror
//! for display. Ignoring it shows portrait phone photos sideways, so the decode path always applies it.

use crate::DecodedImage;

/// A file's EXIF, `None` when it has none or cannot be read. A TIFF is read to its end for it: at most as much as a
/// picture may take in memory (T-579).
pub(crate) fn of_file(path: &std::path::Path) -> Option<exif::Exif> {
    use std::io::Read;
    let most = (crate::decode::max_mb() as u64) << 20;
    let file = crate::os::open_file(path).ok()?.take(most);
    exif::Reader::new()
        .read_from_container(&mut std::io::BufReader::new(file))
        .ok()
}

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

/// The picture's density in dots per inch from EXIF XResolution + ResolutionUnit (2 = inch, the
/// default; 3 = cm). `None` without a usable value (missing, zero, or unit 1 "no unit").
pub fn read_dpi_bytes(bytes: &[u8]) -> Option<f64> {
    let mut cursor = std::io::Cursor::new(bytes);
    let exif = exif::Reader::new().read_from_container(&mut cursor).ok()?;
    let exif::Value::Rational(r) = &exif
        .get_field(exif::Tag::XResolution, exif::In::PRIMARY)?
        .value
    else {
        return None;
    };
    let x = r.first().filter(|r| r.denom != 0)?.to_f64();
    let unit = exif
        .get_field(exif::Tag::ResolutionUnit, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .unwrap_or(2);
    match unit {
        2 if x > 0.0 => Some(x),
        3 if x > 0.0 => Some(x * 2.54),
        _ => None,
    }
}

/// Apply an EXIF orientation to pixels, returning upright pixels. Orientation 1 (and any unknown value) is
/// a no-op the caller should skip; kept total here for safety. Values 5..8 swap width and height.
///
/// Flips and 180 (2, 3, 4) happen in the decoded buffer itself, and so does the flip half of 5 and 7;
/// only the quarter turns (5..8) build a second picture (T-151: spike S26 found no in-place quarter
/// turn within 1.3x the time, journal 0192). The pixels are the same as `image::imageops` gives.
pub fn apply_orientation(img: DecodedImage, orient: u32) -> DecodedImage {
    use image::imageops::{rotate270, rotate90};

    let (w, h) = (img.width as usize, img.height as usize);
    let mut rgba = img.rgba;
    // Length invariant broken (should be impossible): return an empty image rather than panic.
    if rgba.len() != w * h * 4 {
        return DecodedImage {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
    }
    match orient {
        2 | 5 | 7 => {
            for row in rgba.chunks_exact_mut(w * 4) {
                row.as_chunks_mut::<4>().0.reverse();
            }
        }
        3 => rgba.as_chunks_mut::<4>().0.reverse(),
        4 => {
            let row = w * 4;
            for y in 0..h / 2 {
                let (top, rest) = rgba.split_at_mut((h - 1 - y) * row);
                top[y * row..(y + 1) * row].swap_with_slice(&mut rest[..row]);
            }
        }
        _ => {}
    }
    if !(5..=8).contains(&orient) {
        return DecodedImage {
            width: img.width,
            height: img.height,
            rgba,
        };
    }
    let Some(buf) = image::RgbaImage::from_raw(img.width, img.height, rgba) else {
        unreachable!("the length was checked above")
    };
    let out = if orient <= 6 {
        rotate90(&buf)
    } else {
        rotate270(&buf)
    };
    DecodedImage {
        width: out.width(),
        height: out.height(),
        rgba: out.into_raw(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::imageops::{flip_horizontal, flip_vertical, rotate180, rotate270, rotate90};

    /// The pre-T-151 table, one new buffer per step: what every orientation must still give.
    fn reference(img: &image::RgbaImage, orient: u32) -> image::RgbaImage {
        match orient {
            2 => flip_horizontal(img),
            3 => rotate180(img),
            4 => flip_vertical(img),
            5 => rotate90(&flip_horizontal(img)),
            6 => rotate90(img),
            7 => rotate270(&flip_horizontal(img)),
            8 => rotate270(img),
            _ => img.clone(),
        }
    }

    #[test]
    fn every_orientation_equals_imageops_on_odd_sizes() {
        // odd and even sides, a single row, a single column, one pixel; every pixel distinct
        for (w, h) in [(5u32, 3u32), (7, 4), (4, 7), (1, 6), (6, 1), (1, 1), (9, 9)] {
            let img = image::RgbaImage::from_fn(w, h, |x, y| {
                image::Rgba([x as u8, y as u8, (x * 7 + y) as u8, 255])
            });
            for orient in 0..=9 {
                let want = reference(&img, orient);
                let got = apply_orientation(
                    DecodedImage {
                        width: w,
                        height: h,
                        rgba: img.as_raw().clone(),
                    },
                    orient,
                );
                assert_eq!(
                    (got.width, got.height),
                    want.dimensions(),
                    "{w}x{h} orientation {orient}"
                );
                assert_eq!(&got.rgba, want.as_raw(), "{w}x{h} orientation {orient}");
            }
        }
    }

    #[test]
    fn a_wrong_length_gives_an_empty_image() {
        let bad = DecodedImage {
            width: 3,
            height: 3,
            rgba: vec![0; 5],
        };
        assert_eq!(apply_orientation(bad, 6).width, 0);
    }
}
