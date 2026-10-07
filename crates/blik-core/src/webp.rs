//! Lossy WebP output (D-072): the system libwebp through a four-function FFI, plus the RIFF container
//! work that puts EXIF and the ICC profile next to libwebp's image data.
//!
//! libwebp's one-call encoders (`WebPEncodeRGB` / `WebPEncodeRGBA`) return a bare WebP - `VP8 `, or
//! `VP8X` + `ALPH` + `VP8 ` with transparency - and no metadata. [`with_metadata`] rebuilds the file
//! in the extended layout the container spec orders: `VP8X`, `ICCP`, the image chunks, `EXIF`.
//! Lossless WebP stays on the pure-Rust `image-webp` (exact pixels; libwebp's simple lossless call
//! rewrites the colour under transparent pixels).

/// Whether this build can write lossy WebP (the `libwebp` feature).
pub const LOSSY: bool = cfg!(feature = "libwebp");

/// The largest side a WebP can have.
pub const MAX_SIDE: u32 = 16383;

#[cfg(feature = "libwebp")]
mod ffi {
    use std::os::raw::{c_float, c_int, c_void};

    // From <webp/encode.h> and <webp/types.h> (libwebp >= 1.0; linked by build.rs via pkg-config).
    extern "C" {
        pub fn WebPEncodeRGB(
            rgb: *const u8,
            width: c_int,
            height: c_int,
            stride: c_int,
            quality_factor: c_float,
            output: *mut *mut u8,
        ) -> usize;
        pub fn WebPEncodeRGBA(
            rgba: *const u8,
            width: c_int,
            height: c_int,
            stride: c_int,
            quality_factor: c_float,
            output: *mut *mut u8,
        ) -> usize;
        pub fn WebPFree(ptr: *mut c_void);
    }
}

/// Encode straight RGBA pixels as lossy WebP at `quality` (1-100). Opaque images go in as RGB (no
/// alpha plane). The result has no metadata yet - see [`with_metadata`].
#[cfg(feature = "libwebp")]
pub fn encode_lossy(rgba: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    check_size(width, height)?;
    if rgba.len() != width as usize * height as usize * 4 {
        return Err("pixel buffer does not match the image size".into());
    }
    let opaque = rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let rgb: Vec<u8>;
    let (pixels, stride) = if opaque {
        rgb = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        (rgb.as_slice(), width * 3)
    } else {
        (rgba, width * 4)
    };
    let mut out: *mut u8 = std::ptr::null_mut();
    let q = quality.clamp(1, 100) as f32;
    // SAFETY: `pixels` holds height rows of `stride` bytes (checked above: RGBA length, or the RGB
    // copy made from it); width / height fit in c_int (check_size caps them at 16383). libwebp writes
    // a malloc'ed buffer pointer into `out` and returns its length, or 0 with `out` untouched on
    // failure.
    let len = unsafe {
        if opaque {
            ffi::WebPEncodeRGB(
                pixels.as_ptr(),
                width as i32,
                height as i32,
                stride as i32,
                q,
                &mut out,
            )
        } else {
            ffi::WebPEncodeRGBA(
                pixels.as_ptr(),
                width as i32,
                height as i32,
                stride as i32,
                q,
                &mut out,
            )
        }
    };
    if len == 0 || out.is_null() {
        return Err("libwebp could not encode the image".into());
    }
    // SAFETY: libwebp returned `len` valid bytes at `out`; they are copied before the buffer is
    // released with libwebp's own free, exactly once.
    let bytes = unsafe {
        let v = std::slice::from_raw_parts(out, len).to_vec();
        ffi::WebPFree(out.cast());
        v
    };
    Ok(bytes)
}

fn check_size(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!(
            "WebP holds at most {MAX_SIDE} px per side ({width}x{height})"
        ));
    }
    Ok(())
}

/// One RIFF chunk of a WebP file.
pub(crate) struct Chunk<'a> {
    pub(crate) id: [u8; 4],
    pub(crate) data: &'a [u8],
}

pub(crate) fn chunks(webp: &[u8]) -> Result<Vec<Chunk<'_>>, String> {
    if webp.len() < 12 || &webp[0..4] != b"RIFF" || &webp[8..12] != b"WEBP" {
        return Err("not a WebP file".into());
    }
    let mut out = Vec::new();
    let mut pos = 12;
    while pos + 8 <= webp.len() {
        let id = [webp[pos], webp[pos + 1], webp[pos + 2], webp[pos + 3]];
        let size = u32::from_le_bytes([webp[pos + 4], webp[pos + 5], webp[pos + 6], webp[pos + 7]])
            as usize;
        let start = pos + 8;
        let end = start + size;
        if end > webp.len() {
            return Err("WebP chunk overruns the file".into());
        }
        out.push(Chunk {
            id,
            data: &webp[start..end],
        });
        pos = end + (size & 1);
    }
    Ok(out)
}

pub(crate) fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

/// [`with_all_metadata`] without XMP.
pub fn with_metadata(
    webp: &[u8],
    width: u32,
    height: u32,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    with_all_metadata(webp, width, height, icc, exif, None)
}

/// Rebuild a single-image WebP with an ICC profile, an EXIF block (TIFF body) and / or an XMP packet,
/// in the order the container spec requires: `VP8X`, `ICCP`, `ALPH` + `VP8 ` (or `VP8L`), `EXIF`,
/// `XMP `. Returns the input unchanged when there is nothing to add.
pub fn with_all_metadata(
    webp: &[u8],
    width: u32,
    height: u32,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    xmp: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    if icc.is_none() && exif.is_none() && xmp.is_none() {
        return Ok(webp.to_vec());
    }
    check_size(width, height)?;
    let all = chunks(webp)?;
    let image: Vec<&Chunk> = all
        .iter()
        .filter(|c| matches!(&c.id, b"ALPH" | b"VP8 " | b"VP8L"))
        .collect();
    if !image.iter().any(|c| matches!(&c.id, b"VP8 " | b"VP8L")) {
        return Err("WebP without image data".into());
    }
    let alpha = image.iter().any(|c| &c.id == b"ALPH")
        || all
            .iter()
            .any(|c| &c.id == b"VP8X" && c.data.first().is_some_and(|f| f & 0x10 != 0));
    let mut flags = 0u8;
    if icc.is_some() {
        flags |= 0x20;
    }
    if alpha {
        flags |= 0x10;
    }
    if exif.is_some() {
        flags |= 0x08;
    }
    if xmp.is_some() {
        flags |= 0x04;
    }
    let mut vp8x = vec![flags, 0, 0, 0];
    vp8x.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
    vp8x.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
    let mut body = b"WEBP".to_vec();
    push_chunk(&mut body, b"VP8X", &vp8x);
    if let Some(p) = icc {
        push_chunk(&mut body, b"ICCP", p);
    }
    for c in &image {
        push_chunk(&mut body, &c.id, c.data);
    }
    if let Some(t) = exif {
        push_chunk(&mut body, b"EXIF", t);
    }
    if let Some(x) = xmp {
        push_chunk(&mut body, b"XMP ", x);
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(webp: &[u8]) -> Vec<String> {
        chunks(webp)
            .unwrap()
            .iter()
            .map(|c| String::from_utf8_lossy(&c.id).into_owned())
            .collect()
    }

    /// A tiny lossless WebP from image-webp (no libwebp needed): a VP8L image chunk.
    fn vp8l(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut out)
            .encode(
                &vec![90u8; (w * h * 3) as usize],
                w,
                h,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        out
    }

    #[test]
    fn metadata_chunks_are_placed_in_spec_order_with_flags() {
        let plain = vp8l(5, 3);
        assert_eq!(ids(&plain), ["VP8L"]);
        let icc = [1u8, 2, 3];
        let exif = b"II*\0\x08\0\0\0\0\0\0\0\0\0";
        let out = with_metadata(&plain, 5, 3, Some(&icc), Some(exif)).unwrap();
        assert_eq!(ids(&out), ["VP8X", "ICCP", "VP8L", "EXIF"]);
        let all = chunks(&out).unwrap();
        let vp8x = all[0].data;
        assert_eq!(vp8x[0], 0x20 | 0x08, "ICC + EXIF flags, no alpha");
        assert_eq!(&vp8x[4..7], &[4, 0, 0], "canvas width - 1");
        assert_eq!(&vp8x[7..10], &[2, 0, 0], "canvas height - 1");
        assert_eq!(all[1].data, icc, "odd-sized chunk padded, data intact");
        assert_eq!(
            u32::from_le_bytes(out[4..8].try_into().unwrap()) as usize,
            out.len() - 8,
            "RIFF size"
        );
        // still a valid image
        let img = image::load_from_memory(&out).unwrap();
        assert_eq!((img.width(), img.height()), (5, 3));
        // nothing to add = untouched
        assert_eq!(with_metadata(&plain, 5, 3, None, None).unwrap(), plain);
    }

    #[test]
    fn too_large_and_broken_inputs_are_refused() {
        assert!(check_size(16384, 10).is_err());
        assert!(check_size(16383, 16383).is_ok());
        assert!(with_metadata(b"RIFF\0\0\0\0WEBP", 1, 1, Some(&[1]), None).is_err());
        assert!(with_metadata(b"not webp", 1, 1, Some(&[1]), None).is_err());
    }

    #[cfg(feature = "libwebp")]
    #[test]
    fn lossy_round_trip_keeps_the_picture() {
        let (w, h) = (96u32, 64u32);
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                [(x * 255 / w) as u8, (y * 255 / h) as u8, 100, 255]
            })
            .collect();
        let out = encode_lossy(&rgba, w, h, 80).unwrap();
        assert_eq!(ids(&out), ["VP8 "]);
        let back = image::load_from_memory(&out).unwrap().to_rgba8();
        assert_eq!((back.width(), back.height()), (w, h));
        let mse: f64 = back
            .as_raw()
            .iter()
            .zip(&rgba)
            .map(|(a, b)| (*a as f64 - *b as f64).powi(2))
            .sum::<f64>()
            / rgba.len() as f64;
        let psnr = 10.0 * (255.0f64 * 255.0 / mse.max(1e-9)).log10();
        assert!(psnr > 35.0, "PSNR {psnr:.1} dB");
        // with transparency: ALPH + VP8 inside VP8X, and the flag survives a metadata rebuild
        let mut holes = rgba.clone();
        holes[3] = 0;
        let out = encode_lossy(&holes, w, h, 80).unwrap();
        let out = with_metadata(&out, w, h, None, Some(b"II*\0\x08\0\0\0\0\0\0\0\0\0")).unwrap();
        assert_eq!(ids(&out), ["VP8X", "ALPH", "VP8 ", "EXIF"]);
        assert_eq!(chunks(&out).unwrap()[0].data[0], 0x10 | 0x08);
    }
}
