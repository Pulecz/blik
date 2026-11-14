//! Big EXIF-turned JPEGs decoded in strips (T-154, D-209).
//!
//! A JPEG whose EXIF orientation says "turn a quarter" (5-8, what phones write) used to be decoded
//! whole and then turned into a second picture: two pictures at the peak, 1.7 GB for a 216 MP
//! photo. Here libjpeg-turbo decodes the picture a quarter at a time (a cropped decode of whole
//! rows) and each quarter is turned straight into the final buffer, so the peak is the picture plus
//! a quarter of it. Spike S26 measured it at 1.31x the picture and 1.67x the time on 216 MP, with
//! the pixels equal (journal 0192); the time is why it starts only at [`MIN_PX`] (the owner's
//! choice, 2026-10-29). Each cropped decode reads the file from its start, so a progressive JPEG,
//! whose every row needs every scan, keeps the whole decode.

use crate::DecodedImage;

/// The picture size (stored pixels) from which a quarter turn decodes in strips; below it the whole
/// decode and turn is faster and its second picture small.
pub const MIN_PX: u64 = 100_000_000;

/// Strips per picture: S26's 4 (1.31x RGBA, 1.67x time; 8 strips 1.18x at 2.46x).
#[cfg(feature = "turbo")]
const STRIPS: usize = 4;

/// Strip heights are a multiple of the tallest JPEG MCU (4:4:1's 32 rows), so every strip starts on
/// an MCU row whatever the subsampling.
#[cfg(feature = "turbo")]
const ROW_STEP: usize = 32;

/// The JPEG decoded upright for EXIF orientation 5-8, in strips. `None` when `orient` is not 5-8,
/// the picture is under `min_px` stored pixels, the bytes are not a baseline lossy JPEG
/// libjpeg-turbo reads, or a strip fails: the caller decodes whole and turns as before.
#[cfg(feature = "turbo")]
pub fn decode(bytes: &[u8], orient: u32, min_px: u64) -> Option<DecodedImage> {
    decode_within(bytes, orient, min_px, crate::decode::max_mb())
}

/// `decode` under the ceiling `max_mb` (T-299): `None` as well when the turned picture's RGBA
/// would pass it, read from libjpeg-turbo's own header before the buffer is made.
#[cfg(feature = "turbo")]
pub(crate) fn decode_within(
    bytes: &[u8],
    orient: u32,
    min_px: u64,
    max_mb: usize,
) -> Option<DecodedImage> {
    if !(5..=8).contains(&orient) || !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return None;
    }
    let tj = Decoder::new()?;
    let (w, h) = tj.header(bytes)?;
    if (w as u64) * (h as u64) < min_px {
        return None;
    }
    crate::decode::check_size(u32::try_from(w).ok()?, u32::try_from(h).ok()?, max_mb).ok()?;
    let per = h.div_ceil(STRIPS).div_ceil(ROW_STEP) * ROW_STEP;
    let mut out = vec![0u8; w.checked_mul(h)?.checked_mul(4)?];
    let mut strip = vec![0u8; w * per.min(h) * 4];
    let mut y = 0;
    while y < h {
        let rows = per.min(h - y);
        let part = &mut strip[..w * rows * 4];
        tj.rows(bytes, w, y, rows, part)?;
        turn_rows(part, w, h, y, orient, &mut out);
        y += rows;
    }
    // the turned picture is h wide and w high
    Some(DecodedImage {
        width: h as u32,
        height: w as u32,
        rgba: out,
    })
}

/// Without libjpeg-turbo the caller decodes and turns as before.
#[cfg(not(feature = "turbo"))]
pub fn decode(_: &[u8], _: u32, _: u64) -> Option<DecodedImage> {
    None
}

/// Without libjpeg-turbo the caller decodes and turns as before.
#[cfg(not(feature = "turbo"))]
pub(crate) fn decode_within(_: &[u8], _: u32, _: u64, _: usize) -> Option<DecodedImage> {
    None
}

/// Writes `strip` (`rows` rows of a `w` x `h` picture, from row `y0`) into `out`, the picture turned
/// for `orient` (5-8): `h` wide, `w` high. The same pixels as [`crate::exif::apply_orientation`]: 5
/// and 7 mirror each row first, then 5 and 6 turn clockwise, 7 and 8 counter-clockwise. A stored
/// row becomes an output column; 32 stored rows go out together, so each output row gets 128
/// bytes in a row instead of 4.
#[cfg(feature = "turbo")]
fn turn_rows(strip: &[u8], w: usize, h: usize, y0: usize, orient: u32, out: &mut [u8]) {
    let clockwise = orient <= 6;
    // output row of stored column x
    let mirrored = matches!(orient, 5 | 8);
    let rows = strip.len() / (w * 4);
    let mut r0 = 0;
    while r0 < rows {
        let r1 = (r0 + 32).min(rows);
        for x in 0..w {
            let row = if mirrored { w - 1 - x } else { x };
            let line = &mut out[row * h * 4..(row + 1) * h * 4];
            for r in r0..r1 {
                let y = y0 + r;
                let col = if clockwise { h - 1 - y } else { y };
                let at = (r * w + x) * 4;
                line[col * 4..col * 4 + 4].copy_from_slice(&strip[at..at + 4]);
            }
        }
        r0 = r1;
    }
}

/// A TurboJPEG decompressor handle, destroyed on drop.
#[cfg(feature = "turbo")]
struct Decoder(turbojpeg_sys::tjhandle);

#[cfg(feature = "turbo")]
impl Decoder {
    fn new() -> Option<Decoder> {
        // SAFETY: tj3Init takes a plain integer and returns a handle or null.
        let tj = unsafe { turbojpeg_sys::tj3Init(turbojpeg_sys::TJINIT_TJINIT_DECOMPRESS as i32) };
        (!tj.is_null()).then_some(Decoder(tj))
    }

    /// The stored width and height of a baseline lossy JPEG; `None` for a progressive or lossless
    /// one, or bytes libjpeg-turbo cannot read.
    fn header(&self, bytes: &[u8]) -> Option<(usize, usize)> {
        use turbojpeg_sys::*;
        // SAFETY: the handle is alive; `bytes` is a valid slice of the length given.
        let read = unsafe { tj3DecompressHeader(self.0, bytes.as_ptr(), bytes.len() as size_t) };
        // SAFETY: tj3Get reads a parameter of a live handle.
        let get = |p: TJPARAM| unsafe { tj3Get(self.0, p as i32) };
        if read != 0 || get(TJPARAM_TJPARAM_PROGRESSIVE) == 1 || get(TJPARAM_TJPARAM_LOSSLESS) == 1
        {
            return None;
        }
        let (w, h) = (
            get(TJPARAM_TJPARAM_JPEGWIDTH),
            get(TJPARAM_TJPARAM_JPEGHEIGHT),
        );
        (w > 0 && h > 0).then_some((w as usize, h as usize))
    }

    /// Rows `y..y + rows`, every column, as RGBA into `out` (`w * rows * 4` bytes).
    fn rows(&self, bytes: &[u8], w: usize, y: usize, rows: usize, out: &mut [u8]) -> Option<()> {
        use turbojpeg_sys::*;
        if out.len() != w * rows * 4 {
            return None;
        }
        let region = tjregion {
            x: 0,
            y: i32::try_from(y).ok()?,
            w: i32::try_from(w).ok()?,
            h: i32::try_from(rows).ok()?,
        };
        let pitch = i32::try_from(w * 4).ok()?;
        // SAFETY: the handle is alive; a cropping region needs the header read again first (each
        // call reads it, as `header` did). With the region set, libjpeg-turbo writes exactly the
        // region's rows at `pitch` bytes each: `out` holds `rows` rows of `w * 4` (checked above).
        let ok = unsafe {
            tj3DecompressHeader(self.0, bytes.as_ptr(), bytes.len() as size_t) == 0
                && tj3SetCroppingRegion(self.0, region) == 0
                && tj3Decompress8(
                    self.0,
                    bytes.as_ptr(),
                    bytes.len() as size_t,
                    out.as_mut_ptr(),
                    pitch,
                    TJPF_TJPF_RGBA,
                ) == 0
        };
        ok.then_some(())
    }
}

#[cfg(feature = "turbo")]
impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: created by tj3Init, destroyed exactly once here.
        unsafe { turbojpeg_sys::tj3Destroy(self.0) }
    }
}

#[cfg(all(test, feature = "turbo"))]
mod tests {
    use super::*;

    /// A JPEG of a busy pattern (edges everywhere, so a strip seam would show), at `sub`.
    fn jpeg(w: usize, h: usize, sub: turbojpeg::Subsamp, progressive: bool) -> Vec<u8> {
        let mut px = vec![0u8; w * h * 3];
        let mut s = 0x2545_f491_u32;
        for (i, p) in px.iter_mut().enumerate() {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            *p = ((i / 3 % w) * 255 / w) as u8 ^ (s as u8 & 0x3f);
        }
        let mut c = turbojpeg::Compressor::new().unwrap();
        c.set_quality(90).unwrap();
        c.set_subsamp(sub).unwrap();
        c.set_progressive(progressive).unwrap();
        c.compress_to_vec(turbojpeg::Image {
            pixels: px.as_slice(),
            width: w,
            pitch: w * 3,
            height: h,
            format: turbojpeg::PixelFormat::RGB,
        })
        .unwrap()
    }

    #[test]
    fn strips_equal_the_whole_decode_turned_on_odd_sizes() {
        for sub in [turbojpeg::Subsamp::None, turbojpeg::Subsamp::Sub2x2] {
            // 1, 3 and 4 strips; widths and heights off every MCU size
            for (w, h) in [(77, 65), (333, 301), (129, 517)] {
                let bytes = jpeg(w, h, sub, false);
                let whole = crate::jpeg_thumb::full(&bytes).unwrap();
                for orient in 5..=8 {
                    let want = crate::exif::apply_orientation(whole.clone(), orient);
                    let got = decode(&bytes, orient, 0).unwrap();
                    assert_eq!(
                        (got.width, got.height),
                        (want.width, want.height),
                        "{sub:?} {w}x{h} {orient}"
                    );
                    assert!(
                        got.rgba == want.rgba,
                        "{sub:?} {w}x{h} orientation {orient}: pixels differ"
                    );
                }
            }
        }
    }

    #[test]
    fn the_whole_decode_below_the_size_or_progressive_or_not_a_quarter_turn() {
        let bytes = jpeg(129, 65, turbojpeg::Subsamp::Sub2x2, false);
        assert!(decode(&bytes, 6, 129 * 65 + 1).is_none());
        assert!(decode(&bytes, 6, 129 * 65).is_some());
        for orient in [0, 1, 2, 3, 4, 9] {
            assert!(decode(&bytes, orient, 0).is_none(), "{orient}");
        }
        let progressive = jpeg(129, 65, turbojpeg::Subsamp::Sub2x2, true);
        assert!(decode(&progressive, 6, 0).is_none());
        assert!(decode(b"\xFF\xD8\xFF not a JPEG", 6, 0).is_none());
        assert!(decode(&bytes[..bytes.len() / 2], 6, 0).is_none());
    }

    /// T-299: the turned buffer is held to blik's ceiling, read from libjpeg-turbo's own header:
    /// 640 x 480 needs 1.2 MB of RGBA, refused under 1 MB, decoded (turned) under 2.
    #[test]
    fn the_turned_buffer_is_held_to_the_ceiling() {
        let bytes = jpeg(640, 480, turbojpeg::Subsamp::Sub2x2, false);
        assert!(decode_within(&bytes, 6, 0, 1).is_none());
        let img = decode_within(&bytes, 6, 0, 2).expect("under the ceiling it decodes");
        assert_eq!((img.width, img.height), (480, 640));
    }
}
