//! Colour management in the viewer (T-052, D-285, DESIGN 30): a picture whose embedded profile is
//! not sRGB is shown converted to sRGB, in the viewer and in the grid's thumbs. The conversion is
//! [`crate::srgb::convert`] (D-105, spike S13); this module finds the profile, decides whether it
//! needs converting, and says what it did for `i` and the status plate.
//!
//! Only the viewer and the grid call it: the batch commands keep a file's pixels and its profile
//! as they are (`--srgb` is their own, opt-in conversion).

use std::sync::atomic::{AtomicBool, Ordering};

use moxcms::{
    CicpColorPrimaries, CicpProfile, ColorProfile, Layout, MatrixCoefficients, ProfileText,
    TransferCharacteristics,
};

use crate::{DecodedImage, Frames};

/// `[view] colour_management` (D-285, default on); the config loader sets it.
static ON: AtomicBool = AtomicBool::new(true);

/// Turn colour management on or off for the process (`[view] colour_management`).
pub fn set_enabled(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Whether the viewer converts profiles now.
pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// A picture's colour profile as the file carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Profile {
    /// ICC bytes (JPEG APP2, PNG iCCP, WebP ICCP, TIFF, HEIF / AVIF, JPEG XL).
    Icc(Vec<u8>),
    /// A HEIF / AVIF colour tag (ITU-T H.273 codes) without an ICC profile.
    Cicp { primaries: u8, transfer: u8 },
}

/// What colour management did to a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Colour {
    /// The file carries no profile: shown as decoded (sRGB by convention).
    NoProfile,
    /// The profile is sRGB in effect (its conversion changes no colour by more than 1 step).
    Srgb(String),
    /// Converted from the named profile to sRGB, which holds every colour of it.
    Converted(String),
    /// Converted to sRGB from a wider profile, its strongest colours cut; [`Colour::Wide`] on a wide screen.
    Clipped(String),
    /// In BT.2020 with gamma 2.2 (`crate::wide`), for a window that tells the compositor so (T-460).
    Wide(String),
    /// Shown as decoded: the profile's name and why it was not converted.
    Refused(String, String),
    /// `[view] colour_management = false`.
    Off,
}

impl Colour {
    /// The `colour` line of `i`.
    pub fn line(&self) -> String {
        match self {
            Colour::NoProfile => "colour: no profile".into(),
            Colour::Srgb(name) => format!("colour: {name}"),
            Colour::Converted(name) | Colour::Clipped(name) => format!("colour: {name} -> sRGB"),
            Colour::Wide(name) => format!("colour: {name}, wide"),
            Colour::Refused(name, _) => format!("colour: {name}, shown as decoded"),
            Colour::Off => "colour: not managed ([view] colour_management = false)".into(),
        }
    }

    /// The status plate's note for a profile shown as decoded; `None` otherwise.
    pub fn note(&self) -> Option<String> {
        match self {
            Colour::Refused(name, why) => Some(format!("colour: {name} shown as decoded: {why}")),
            _ => None,
        }
    }
}

/// The longest profile name `i` shows, in characters.
const NAME_MAX: usize = 40;

/// A profile's name for `i`: its description, ASCII only (blik's output rule), cut to
/// [`NAME_MAX`] characters; "an unnamed profile" without one.
fn name_of(profile: &ColorProfile) -> String {
    let text = match &profile.description {
        Some(ProfileText::PlainString(s)) => s.clone(),
        Some(ProfileText::Localizable(v)) => v
            .iter()
            .find(|l| l.language.eq_ignore_ascii_case("en"))
            .or_else(|| v.first())
            .map(|l| l.value.clone())
            .unwrap_or_default(),
        Some(ProfileText::Description(d)) => {
            if d.ascii_string.trim().is_empty() {
                d.unicode_string.clone()
            } else {
                d.ascii_string.clone()
            }
        }
        None => String::new(),
    };
    let clean: String = text
        .trim()
        .trim_end_matches('\0')
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .take(NAME_MAX)
        .collect();
    if clean.trim().is_empty() {
        "an unnamed profile".into()
    } else {
        clean.trim().to_string()
    }
}

/// The name of a colour tag's primaries.
fn primaries_name(code: u8) -> String {
    match code {
        1 => "BT.709".into(),
        9 => "BT.2020".into(),
        11 => "DCI-P3".into(),
        12 => "Display P3".into(),
        other => format!("primaries {other}"),
    }
}

/// Whether `profile` is sRGB in effect: 27 colours (each channel 0, 128, 255) through its
/// conversion change by at most 1 step. Cheap beside converting a picture, and true for the
/// slightly different sRGB profiles cameras and editors write.
fn is_srgb(profile: &ColorProfile) -> bool {
    let srgb = ColorProfile::new_srgb();
    let Ok(t) = profile.create_transform_8bit(Layout::Rgb, &srgb, Layout::Rgb, Default::default())
    else {
        return false;
    };
    const LEVELS: [u8; 3] = [0, 128, 255];
    let mut src = Vec::with_capacity(27 * 3);
    for r in LEVELS {
        for g in LEVELS {
            for b in LEVELS {
                src.extend_from_slice(&[r, g, b]);
            }
        }
    }
    let mut out = vec![0u8; src.len()];
    t.transform(&src, &mut out).is_ok() && src.iter().zip(&out).all(|(a, b)| a.abs_diff(*b) <= 1)
}

/// The moxcms profile and its name for a file's profile, or what to say instead.
fn resolve(profile: &Profile) -> Result<(ColorProfile, String), Colour> {
    match profile {
        Profile::Icc(bytes) => match ColorProfile::new_from_slice(bytes) {
            Ok(p) => {
                let name = name_of(&p);
                Ok((p, name))
            }
            Err(e) => Err(Colour::Refused(
                "an unreadable profile".into(),
                format!("moxcms cannot read it ({e:?})"),
            )),
        },
        Profile::Cicp {
            primaries,
            transfer,
        } => {
            let name = format!("{} (colour tag)", primaries_name(*primaries));
            // unspecified or BT.709 primaries: sRGB's gamut, shown as decoded (no gamut change)
            if matches!(*primaries, 0..=2) {
                return Err(Colour::Srgb(name));
            }
            let Ok(cp) = CicpColorPrimaries::try_from(*primaries) else {
                return Err(Colour::Refused(
                    name,
                    "primaries moxcms does not know".into(),
                ));
            };
            let Ok(tc) = TransferCharacteristics::try_from(*transfer) else {
                return Err(Colour::Refused(
                    name,
                    "a transfer moxcms does not know".into(),
                ));
            };
            let p = ColorProfile::new_from_cicp(CicpProfile {
                color_primaries: cp,
                transfer_characteristics: tc,
                matrix_coefficients: MatrixCoefficients::Bt709,
                full_range: true,
            });
            Ok((p, name))
        }
    }
}

/// The threads a conversion takes: one for a small picture, up to four for a big one.
pub(crate) fn threads_for(img: &DecodedImage) -> usize {
    let pixels = img.width as usize * img.height as usize;
    if pixels < 1 << 20 {
        return 1;
    }
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, 4)
}

/// Bring `images` to sRGB from `profile` (one profile for every frame of the file), or with `wide` to
/// BT.2020 when the profile holds colours sRGB does not.
fn manage_images<'a>(
    images: impl IntoIterator<Item = &'a mut DecodedImage>,
    profile: Option<&Profile>,
    wide: bool,
) -> Colour {
    if !enabled() {
        return Colour::Off;
    }
    let Some(profile) = profile else {
        return Colour::NoProfile;
    };
    let (p, name) = match resolve(profile) {
        Ok(found) => found,
        Err(said) => return said,
    };
    if is_srgb(&p) {
        return Colour::Srgb(name);
    }
    // an HDR profile (PQ, HLG) is refused by the sRGB conversion, on every screen
    let past = crate::srgb::refused(&p).is_none() && crate::wide::exceeds_srgb(&p);
    let convert = if past && wide {
        crate::wide::convert
    } else {
        crate::srgb::convert
    };
    for img in images {
        let threads = threads_for(img);
        if let Err(why) = convert(img, &p, threads) {
            return Colour::Refused(name, why);
        }
    }
    match (past, wide) {
        (true, true) => Colour::Wide(name),
        (true, false) => Colour::Clipped(name),
        (false, _) => Colour::Converted(name),
    }
}

/// The viewer's colour management of a decoded file: every frame brought to sRGB from the file's
/// profile (read from `bytes`), or to BT.2020 for a wide window, and what was done recorded on the frames.
pub fn manage(frames: &mut Frames, ext: Option<&str>, bytes: &[u8], wide: bool) -> Colour {
    let profile = if enabled() {
        crate::decode::profile_of(ext, bytes)
    } else {
        None
    };
    let colour = manage_images(
        frames.frames.iter_mut().map(|f| &mut f.image),
        profile.as_ref(),
        wide,
    );
    frames.colour = Some(colour.clone());
    colour
}

/// One picture (a thumb, a fit copy) brought to sRGB from the profile in `bytes`, or to BT.2020 for a wide
/// window (never a thumb).
pub fn manage_image(img: &mut DecodedImage, ext: Option<&str>, bytes: &[u8], wide: bool) -> Colour {
    let profile = if enabled() {
        crate::decode::profile_of(ext, bytes)
    } else {
        None
    };
    manage_images([img], profile.as_ref(), wide)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(colours: &[[u8; 3]]) -> DecodedImage {
        DecodedImage {
            width: colours.len() as u32,
            height: 1,
            rgba: colours
                .iter()
                .flat_map(|c| [c[0], c[1], c[2], 255])
                .collect(),
        }
    }

    #[test]
    fn a_wide_window_gets_bt2020_only_where_srgb_is_too_small() {
        let icc = |p: ColorProfile| Profile::Icc(p.encode().unwrap());
        let mut img = picture(&[[255, 0, 0]]);
        let c = manage_images([&mut img], Some(&icc(ColorProfile::new_display_p3())), true);
        assert!(matches!(c, Colour::Wide(_)), "{c:?}");
        assert!(c.line().ends_with(", wide"), "{}", c.line());
        let near = |a: &[u8], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
        assert!(near(&img.rgba[..3], [224, 65, 18]), "{:?}", img.rgba);
        // sRGB, a grey profile and no profile: the same answer and pixels on every screen
        for p in [
            Some(icc(ColorProfile::new_srgb())),
            Some(icc(ColorProfile::new_gray_with_gamma(1.8))),
            None,
        ] {
            let (mut a, mut b) = (picture(&[[90, 90, 90]]), picture(&[[90, 90, 90]]));
            let wide = manage_images([&mut a], p.as_ref(), true);
            assert_eq!(wide, manage_images([&mut b], p.as_ref(), false));
            assert!(
                !matches!(wide, Colour::Wide(_) | Colour::Clipped(_)),
                "{wide:?}"
            );
            assert_eq!(a.rgba, b.rgba);
        }
        // HDR stays refused: brightness is not colour (T-526)
        let mut pq = ColorProfile::new_display_p3_pq();
        pq.description = None;
        let mut img = picture(&[[200, 100, 0]]);
        let c = manage_images([&mut img], Some(&icc(pq)), true);
        assert!(matches!(c, Colour::Refused(..)), "{c:?}");
    }

    #[test]
    fn a_display_p3_profile_converts_and_says_so() {
        let mut img = picture(&[[200, 100, 0], [128, 128, 128]]);
        let icc = Profile::Icc(ColorProfile::new_display_p3().encode().unwrap());
        let c = manage_images([&mut img], Some(&icc), false);
        assert!(matches!(c, Colour::Clipped(_)), "{c:?}");
        assert!(c.line().ends_with("-> sRGB"), "{}", c.line());
        // S13's lcms2 reference for P3 (200, 100, 0): (215, 93, 0)
        assert!(
            img.rgba[0].abs_diff(215) <= 1 && img.rgba[1].abs_diff(93) <= 1,
            "{:?}",
            img.rgba
        );
        assert_eq!(&img.rgba[4..7], &[128, 128, 128], "grey stays grey");
    }

    #[test]
    fn srgb_and_no_profile_leave_the_pixels() {
        let mut img = picture(&[[200, 100, 0]]);
        let srgb = Profile::Icc(ColorProfile::new_srgb().encode().unwrap());
        let c = manage_images([&mut img], Some(&srgb), false);
        assert_eq!(c, Colour::Srgb("sRGB IEC61966-2.1".into()));
        assert_eq!(&img.rgba[..3], &[200, 100, 0]);
        assert_eq!(manage_images([&mut img], None, false), Colour::NoProfile);
        assert_eq!(&img.rgba[..3], &[200, 100, 0]);
    }

    #[test]
    fn hdr_and_unreadable_profiles_are_shown_as_decoded_with_a_note() {
        let mut img = picture(&[[200, 100, 0]]);
        let pq = Profile::Icc(ColorProfile::new_bt2020_pq().encode().unwrap());
        let c = manage_images([&mut img], Some(&pq), false);
        assert!(
            matches!(&c, Colour::Refused(_, why) if why.contains("HDR")),
            "{c:?}"
        );
        assert!(c.note().is_some_and(|n| n.contains("shown as decoded")));
        let bad = Profile::Icc(b"not a profile".to_vec());
        assert!(matches!(
            manage_images([&mut img], Some(&bad), false),
            Colour::Refused(..)
        ));
        assert_eq!(
            &img.rgba[..3],
            &[200, 100, 0],
            "pixels untouched on refusal"
        );
    }

    #[test]
    fn colour_tags_convert_wide_primaries_and_keep_bt709() {
        let mut img = picture(&[[200, 100, 0]]);
        let p3 = Profile::Cicp {
            primaries: 12,
            transfer: 13,
        };
        let c = manage_images([&mut img], Some(&p3), false);
        assert_eq!(c, Colour::Clipped("Display P3 (colour tag)".into()));
        assert!(img.rgba[0].abs_diff(215) <= 1, "{:?}", img.rgba);
        let mut img = picture(&[[200, 100, 0]]);
        let bt709 = Profile::Cicp {
            primaries: 1,
            transfer: 1,
        };
        assert!(matches!(
            manage_images([&mut img], Some(&bt709), false),
            Colour::Srgb(_)
        ));
        assert_eq!(&img.rgba[..3], &[200, 100, 0]);
        let hlg = Profile::Cicp {
            primaries: 9,
            transfer: 18,
        };
        assert!(matches!(
            manage_images([&mut img], Some(&hlg), false),
            Colour::Refused(..)
        ));
    }

    #[test]
    fn names_are_ascii_and_cut_by_characters() {
        let mut p = ColorProfile::new_srgb();
        p.description = Some(ProfileText::PlainString(format!(
            "{}{}",
            "\u{e9}".repeat(3),
            "x".repeat(60)
        )));
        let n = name_of(&p);
        assert!(
            n.is_ascii() && n.starts_with("???") && n.chars().count() == NAME_MAX,
            "{n}"
        );
        p.description = None;
        assert_eq!(name_of(&p), "an unnamed profile");
    }

    /// S13's lcms2 reference for Display P3 (200, 100, 0) in sRGB.
    const P3_IN_SRGB: [u8; 3] = [215, 93, 0];

    /// The fixtures (testdata/colour-p3*), 16x12 of (200, 100, 0) in Display P3: moxcms 0.8.1's
    /// `new_display_p3()` profile (598 bytes, padded to 600 and its size field set to that, since
    /// libpng refuses a length that is no multiple of 4), assigned with ImageMagick 7 (`magick
    /// -size 16x12 'xc:rgb(200,100,0)' -profile p3.icc PNG24:colour-p3.png`, `-compress none`
    /// for colour-p3.tif); `heif-enc -L colour-p3.png -o colour-p3-icc.heic` (libheif 1.23.7, ICC);
    /// `avifenc -l --cicp 12/13/0` on the untagged PNG -> colour-p3-nclx.avif (a colour tag, no
    /// ICC); `cjxl -d 0 colour-p3.png colour-p3.jxl` (libjxl 0.12). JPEG and WebP are written by
    /// blik's encoder in the test.
    fn fixture(name: &str) -> Vec<u8> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata")
            .join(name);
        std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    /// A P3 file decodes, converts and shows P3's red as sRGB's within `tolerance` steps.
    fn shows_p3_as_srgb(ext: &str, bytes: &[u8], tolerance: u8) {
        assert!(
            crate::decode::profile_of(Some(ext), bytes).is_some(),
            "{ext}: profile found"
        );
        let mut frames = crate::decode::decode_bytes(Some(ext), bytes).unwrap();
        let c = manage(&mut frames, Some(ext), bytes, false);
        assert!(
            matches!(&c, Colour::Clipped(n) if n.contains("P3")),
            "{ext}: {c:?}"
        );
        assert_eq!(
            frames.colour.as_ref(),
            Some(&c),
            "{ext}: recorded on the frames"
        );
        let px = &frames.frames[0].image.rgba[..3];
        let near = px
            .iter()
            .zip(P3_IN_SRGB)
            .all(|(a, b)| a.abs_diff(b) <= tolerance);
        assert!(
            near,
            "{ext}: {px:?}, want {P3_IN_SRGB:?} within {tolerance}"
        );
    }

    #[test]
    fn p3_png_and_tiff_fixtures_show_as_srgb() {
        shows_p3_as_srgb("png", &fixture("colour-p3.png"), 1);
        let tif = fixture("colour-p3.tif");
        shows_p3_as_srgb("tif", &tif, 1);
        assert!(
            crate::encode::Meta::read(&tif).icc.is_some(),
            "the batch commands keep it too"
        );
    }

    #[cfg(feature = "heif")]
    #[test]
    fn p3_heif_icc_and_avif_colour_tag_fixtures_show_as_srgb() {
        shows_p3_as_srgb("heic", &fixture("colour-p3-icc.heic"), 1);
        let avif = fixture("colour-p3-nclx.avif");
        assert_eq!(
            crate::decode::profile_of(Some("avif"), &avif),
            Some(Profile::Cicp {
                primaries: 12,
                transfer: 13
            }),
            "a colour tag, no ICC"
        );
        shows_p3_as_srgb("avif", &avif, 1);
    }

    #[cfg(feature = "jxl")]
    #[test]
    fn p3_jpeg_xl_fixture_shows_as_srgb() {
        shows_p3_as_srgb("jxl", &fixture("colour-p3.jxl"), 1);
    }

    /// JPEG and WebP from blik's own encoder, the P3 profile attached (JPEG APP2, WebP ICCP).
    #[test]
    fn p3_jpeg_and_webp_show_as_srgb() {
        use crate::encode::{Format, Meta, Settings};
        let img = DecodedImage {
            width: 16,
            height: 16,
            rgba: [200u8, 100, 0, 255].repeat(256),
        };
        let meta = Meta {
            icc: Some(ColorProfile::new_display_p3().encode().unwrap()),
            ..Meta::default()
        };
        for (format, lossless, tolerance) in [(Format::Jpeg, false, 3), (Format::Webp, true, 1)] {
            let s = Settings {
                quality: 98,
                avif_speed: 10,
                webp_lossless: lossless,
            };
            let bytes = crate::encode::encode(&img, format, s, Some(&meta))
                .unwrap()
                .bytes;
            shows_p3_as_srgb(format.ext(), &bytes, tolerance);
        }
    }
}
