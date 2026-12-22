//! To sRGB (T-041, D-105): pixels in an embedded ICC profile's colour space rewritten as sRGB, so a
//! wide-gamut photo (Adobe RGB, Display P3) looks right where profiles are ignored. Spike S13:
//! moxcms in floating point, relative colorimetric, is within 1 of lcms2 on every 8-bit colour.
//!
//! Converts only when the profile describes the decoded pixels: an RGB profile on RGB pixels, a
//! grey profile on grey ones. blik's decoder has already turned a CMYK JPEG into RGB, so a CMYK
//! profile no longer fits its pixels; it, and anything moxcms cannot connect (HDR PQ / HLG), is
//! refused with the reason. HDR profiles (PQ / HLG) are refused too: no tone mapping.

use moxcms::{ColorProfile, DataColorSpace, Layout, RenderingIntent, TransformOptions};

use crate::DecodedImage;

fn options() -> TransformOptions {
    TransformOptions {
        rendering_intent: RenderingIntent::RelativeColorimetric,
        // fixed point misses lcms2 by 2 steps on wide gamuts (S13); float is exact to 1
        prefer_fixed_point: false,
        ..TransformOptions::default()
    }
}

/// Rewrite `img` (RGBA8, straight alpha, alpha untouched) from the colour space of `icc` to sRGB.
pub fn to_srgb(img: &mut DecodedImage, icc: &[u8]) -> Result<(), String> {
    let profile =
        ColorProfile::new_from_slice(icc).map_err(|e| format!("unreadable ICC profile ({e:?})"))?;
    convert(img, &profile, 1)
}

/// Why `profile` is not converted at all: HDR (PQ / HLG).
pub(crate) fn refused(profile: &ColorProfile) -> Option<String> {
    use moxcms::TransferCharacteristics as T;
    let cicp = profile.cicp.as_ref()?;
    // moxcms would convert it, but HDR into sRGB without tone mapping clips the highlights and darkens
    // the rest
    matches!(cicp.transfer_characteristics, T::Smpte2084 | T::Hlg)
        .then(|| "an HDR (PQ / HLG) profile needs tone mapping, which blik does not do".to_string())
}

/// [`to_srgb`] from a parsed profile, its rows split over `threads` (1 or more): the viewer's
/// colour management (T-052, D-285) takes the picture's worker plus a few more, as glycin does.
pub fn convert(
    img: &mut DecodedImage,
    profile: &ColorProfile,
    threads: usize,
) -> Result<(), String> {
    if let Some(why) = refused(profile) {
        return Err(why);
    }
    let srgb = ColorProfile::new_srgb();
    let fail = |e: moxcms::CmsError| format!("profile cannot convert to sRGB ({e:?})");
    let row = img.width as usize * 4;
    match profile.color_space {
        DataColorSpace::Rgb => {
            let t = profile
                .create_transform_8bit(Layout::Rgba, &srgb, Layout::Rgba, options())
                .map_err(fail)?;
            in_bands(&mut img.rgba, row, threads, |band| {
                let src = band.to_vec();
                t.transform(&src, band).map_err(fail)
            })
        }
        DataColorSpace::Gray => {
            let t = profile
                .create_transform_8bit(Layout::Gray, &srgb, Layout::Rgb, options())
                .map_err(fail)?;
            in_bands(&mut img.rgba, row, threads, |band| {
                let grey: Vec<u8> = band.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
                let mut rgb = vec![0u8; grey.len() * 3];
                t.transform(&grey, &mut rgb).map_err(fail)?;
                for (px, c) in band
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(rgb.as_chunks::<3>().0)
                {
                    px[..3].copy_from_slice(c);
                }
                Ok(())
            })
        }
        other => Err(format!(
            "a {other:?} profile does not describe the decoded RGB pixels"
        )),
    }
}

/// Run `work` over `rgba` in up to `threads` bands of whole rows (`row` bytes each), on scoped
/// threads when more than one; the first error wins.
pub(crate) fn in_bands(
    rgba: &mut [u8],
    row: usize,
    threads: usize,
    work: impl Fn(&mut [u8]) -> Result<(), String> + Sync,
) -> Result<(), String> {
    let rows = rgba.len().checked_div(row).unwrap_or(0);
    let threads = threads.clamp(1, rows.max(1));
    if threads == 1 || row == 0 {
        return work(rgba);
    }
    let band = rows.div_ceil(threads) * row;
    std::thread::scope(|s| {
        let handles: Vec<_> = rgba.chunks_mut(band).map(|b| s.spawn(|| work(b))).collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err("a colour thread panicked".into()))
            })
            .collect::<Result<Vec<()>, String>>()
            .map(|_| ())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(colours: &[[u8; 3]]) -> DecodedImage {
        DecodedImage {
            width: colours.len() as u32,
            height: 1,
            rgba: colours
                .iter()
                .flat_map(|c| [c[0], c[1], c[2], 77])
                .collect(),
        }
    }

    fn near(got: &[u8], want: [u8; 3]) -> bool {
        got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 1)
    }

    #[test]
    fn display_p3_matches_lcms2() {
        // want = lcms2 2.19 `transicc -t1` from the same profile, clipped and rounded (S13)
        let cases = [
            ([200, 100, 0], [215, 93, 0]),
            ([100, 150, 200], [83, 152, 205]),
            ([128, 128, 128], [128, 128, 128]),
            ([255, 255, 255], [255, 255, 255]),
            ([0, 255, 0], [0, 255, 0]),
            ([30, 60, 90], [17, 61, 93]),
        ];
        let mut img = image(&cases.map(|c| c.0));
        let icc = ColorProfile::new_display_p3().encode().unwrap();
        to_srgb(&mut img, &icc).unwrap();
        for (px, (from, want)) in img.rgba.as_chunks::<4>().0.iter().zip(cases) {
            assert!(near(&px[..3], want), "{from:?} -> {px:?}, want {want:?}");
            assert_eq!(px[3], 77, "alpha untouched");
        }
    }

    #[test]
    fn bands_on_threads_give_the_same_pixels() {
        let colours: Vec<[u8; 3]> = (0..=255u8).map(|v| [v, 255 - v, v / 2]).collect();
        let mut one = image(&colours);
        one.width = 16;
        one.height = 16;
        let mut four = one.clone();
        let p3 = ColorProfile::new_display_p3();
        convert(&mut one, &p3, 1).unwrap();
        convert(&mut four, &p3, 4).unwrap();
        assert_eq!(one.rgba, four.rgba);
        let mut seven = image(&colours);
        seven.width = 16;
        seven.height = 16;
        convert(&mut seven, &p3, 7).unwrap();
        assert_eq!(
            one.rgba, seven.rgba,
            "a band count that does not divide the rows"
        );
    }

    #[test]
    fn grey_profile_maps_its_curve_to_srgb() {
        let mut img = image(&[[0; 3], [64; 3], [128; 3], [255; 3]]);
        let icc = ColorProfile::new_gray_with_gamma(2.2).encode().unwrap();
        to_srgb(&mut img, &icc).unwrap();
        for px in img.rgba.as_chunks::<4>().0 {
            assert!(px[0] == px[1] && px[1] == px[2], "stays grey: {px:?}");
        }
        // the reference by hand: decode gamma 2.2, encode the sRGB curve
        let srgb = |v: f64| {
            let l = (v / 255.0).powf(2.2);
            let e = if l <= 0.0031308 {
                12.92 * l
            } else {
                1.055 * l.powf(1.0 / 2.4) - 0.055
            };
            (e * 255.0).round() as u8
        };
        for (px, v) in img
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip([0.0, 64.0, 128.0, 255.0])
        {
            assert!(
                px[0].abs_diff(srgb(v)) <= 1,
                "{v} -> {px:?}, want {}",
                srgb(v)
            );
        }
    }

    #[test]
    fn profiles_that_do_not_fit_are_refused() {
        let mut img = image(&[[10, 20, 30]]);
        let mut cmyk = ColorProfile::new_srgb().encode().unwrap();
        cmyk[16..20].copy_from_slice(b"CMYK");
        let e = to_srgb(&mut img, &cmyk).unwrap_err();
        assert!(e.contains("Cmyk"), "{e}");
        let pq = ColorProfile::new_bt2020_pq().encode().unwrap();
        assert!(to_srgb(&mut img, &pq).unwrap_err().contains("HDR"));
        let hlg = ColorProfile::new_bt2020_hlg().encode().unwrap();
        assert!(to_srgb(&mut img, &hlg).unwrap_err().contains("HDR"));
        assert!(to_srgb(&mut img, b"not a profile").is_err());
        assert_eq!(&img.rgba[..3], &[10, 20, 30], "pixels untouched on refusal");
    }
}
