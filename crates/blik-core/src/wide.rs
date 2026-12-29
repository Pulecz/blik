//! Wide colours for the screen (T-460, D-436, DESIGN 30.1, spike S36): a picture whose profile reaches
//! past sRGB goes to the compositor in BT.2020 with gamma 2.2 instead of being cut to sRGB.
//!
//! The compositor decodes a plain window with gamma 2.2, not with sRGB's own curve. So a picture is
//! first written in sRGB's encoding, past 0..1 where sRGB does not reach, then decoded with gamma 2.2
//! and moved to BT.2020: a colour sRGB can show looks the same in both windows.
//!
//! macOS decodes a window by its tag, so there the wide window is Display P3 with sRGB's curve: what its wide screens
//! show, and a Display P3 photo keeps its codes.

use std::sync::OnceLock;

use moxcms::{ColorProfile, DataColorSpace, Layout, RenderingIntent, TransformOptions};

use crate::DecodedImage;

pub(crate) type Matrix = [[f32; 3]; 3];

/// Linear sRGB to linear BT.2020, both D65.
pub(crate) const TO_2020: Matrix = [
    [0.627_403_9, 0.329_283_04, 0.043_313_067],
    [0.069_097_29, 0.919_540_4, 0.011_362_316],
    [0.016_391_44, 0.088_013_31, 0.895_595_25],
];
/// The inverse of [`TO_2020`].
pub(crate) const TO_SRGB: Matrix = [
    [1.660_491, -0.587_641_1, -0.072_849_86],
    [-0.124_550_47, 1.132_899_9, -0.008_349_423],
    [-0.018_150_763, -0.100_578_9, 1.118_729_7],
];

/// Linear sRGB to the wide window's linear primaries, and back.
#[cfg(not(target_os = "macos"))]
const TO_WIDE: Matrix = TO_2020;
#[cfg(not(target_os = "macos"))]
const FROM_WIDE: Matrix = TO_SRGB;
#[cfg(target_os = "macos")]
const TO_WIDE: Matrix = [
    [0.822_462, 0.177_538, 0.0],
    [0.033_194_2, 0.966_805_8, 0.0],
    [0.017_082_7, 0.072_397_4, 0.910_519_9],
];
#[cfg(target_os = "macos")]
const FROM_WIDE: Matrix = [
    [1.224_940_2, -0.224_940_2, 0.0],
    [-0.042_056_9, 1.042_056_9, 0.0],
    [-0.019_637_6, -0.078_636, 1.098_273_6],
];

/// How far past 0..1 (linear) a profile's strongest colours must reach to count as wider than sRGB.
const PAST: f32 = 0.005;

pub(crate) fn mul(m: &Matrix, v: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
}

/// sRGB's own curve, for `v` of 0 or more.
fn srgb_code(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// The light of a code in blik's window, sRGB or wide, and back.
#[cfg(not(target_os = "macos"))]
fn decode(code: f32) -> f32 {
    code.powf(2.2)
}
#[cfg(not(target_os = "macos"))]
fn encode(light: f32) -> f32 {
    light.powf(1.0 / 2.2)
}
#[cfg(target_os = "macos")]
fn decode(code: f32) -> f32 {
    if code <= 0.040_45 {
        code / 12.92
    } else {
        ((code + 0.055) / 1.055).powf(2.4)
    }
}
#[cfg(target_os = "macos")]
fn encode(light: f32) -> f32 {
    srgb_code(light)
}

/// Linear light as sRGB's curve encodes it and the window decodes it again, for `v` of 0 or more.
fn as_screen_decodes(v: f32) -> f32 {
    decode(srgb_code(v))
}

/// Steps of the tables below, over the square root of the light (even steps to the eye).
const STEPS: usize = 4096;
/// The most linear light a table holds: ProPhoto's red is 2.03 in sRGB's red.
const MOST: f32 = 2.1;

struct Tables {
    /// [`decode`] at every 8-bit code.
    decode8: [f32; 256],
    /// [`as_screen_decodes`] over `sqrt(v / MOST)`.
    screen: Vec<f32>,
    /// Linear light to the window's 8-bit code over its square root.
    encode8: Vec<u8>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let at = |i: usize| (i as f32 / STEPS as f32).powi(2);
        Tables {
            decode8: std::array::from_fn(|v| decode(v as f32 / 255.0)),
            screen: (0..=STEPS + 1)
                .map(|i| as_screen_decodes(at(i) * MOST))
                .collect(),
            encode8: (0..=STEPS)
                .map(|i| (encode(at(i)) * 255.0).round() as u8)
                .collect(),
        }
    })
}

impl Tables {
    fn screen(&self, v: f32) -> f32 {
        let x = (v.abs() / MOST).min(1.0).sqrt() * STEPS as f32;
        let i = x as usize;
        let (a, b) = (self.screen[i], self.screen[i + 1]);
        (a + (b - a) * (x - i as f32)).copysign(v)
    }
    fn encode(&self, v: f32) -> u8 {
        self.encode8[(v.clamp(0.0, 1.0).sqrt() * STEPS as f32 + 0.5) as usize]
    }
}

/// The way from a profile's 8-bit codes to linear sRGB, past 0..1 where sRGB does not reach: a curve per
/// channel and a matrix. moxcms's own transforms cut at the edge of the space they write, and Display P3's
/// red lies outside every space there is a profile for (its Z is below 0).
struct Linear {
    curves: [Vec<f32>; 3],
    matrix: Matrix,
}

impl Linear {
    /// `None` for a profile that is not three curves and three primaries (grey, or tables of its own).
    fn of(profile: &ColorProfile) -> Option<Linear> {
        let tables = profile.lut_a_to_b_perceptual.is_some()
            || profile.lut_a_to_b_colorimetric.is_some()
            || profile.lut_a_to_b_saturation.is_some();
        if profile.color_space != DataColorSpace::Rgb || tables {
            return None;
        }
        let srgb = ColorProfile::new_srgb();
        // the curves alone: the profile with sRGB's primaries, written as linear sRGB
        let mut bare = profile.clone();
        bare.red_colorant = srgb.red_colorant;
        bare.green_colorant = srgb.green_colorant;
        bare.blue_colorant = srgb.blue_colorant;
        let mut linear = srgb.clone();
        let line = moxcms::ToneReprCurve::Lut(Vec::new());
        linear.red_trc = Some(line.clone());
        linear.green_trc = Some(line.clone());
        linear.blue_trc = Some(line);
        linear.cicp = None;
        let options = TransformOptions {
            rendering_intent: RenderingIntent::RelativeColorimetric,
            prefer_fixed_point: false,
            ..TransformOptions::default()
        };
        let t = bare
            .create_transform_f32(Layout::Rgb, &linear, Layout::Rgb, options)
            .ok()?;
        let ramp: Vec<f32> = (0..=255u8)
            .flat_map(|v| [f32::from(v) / 255.0; 3])
            .collect();
        let mut out = vec![0f32; ramp.len()];
        t.transform(&ramp, &mut out).ok()?;
        let to_srgb = srgb.colorant_matrix().inverse();
        Some(Linear {
            curves: [0, 1, 2].map(|k| out.iter().skip(k).step_by(3).copied().collect()),
            matrix: to_srgb
                .mat_mul(profile.colorant_matrix())
                .v
                .map(|r| r.map(|v| v as f32)),
        })
    }

    fn pixel(&self, [r, g, b, _]: [u8; 4]) -> [f32; 3] {
        let [cr, cg, cb] = &self.curves;
        mul(
            &self.matrix,
            [cr[usize::from(r)], cg[usize::from(g)], cb[usize::from(b)]],
        )
    }
}

/// Whether `profile` holds colours sRGB cannot show: one of the cube's corners lands past sRGB.
pub fn exceeds_srgb(profile: &ColorProfile) -> bool {
    let Some(l) = Linear::of(profile) else {
        return false;
    };
    (0..8u8).any(|i| {
        let corner = [i & 1, (i >> 1) & 1, (i >> 2) & 1, 1].map(|b| b * 255);
        let c = l.pixel(corner);
        c.iter().any(|v| !(-PAST..=1.0 + PAST).contains(v))
    })
}

/// Rewrite `img` (RGBA8, alpha untouched) from `profile` for the wide window, its rows split over
/// `threads`.
pub fn convert(
    img: &mut DecodedImage,
    profile: &ColorProfile,
    threads: usize,
) -> Result<(), String> {
    let l = Linear::of(profile).ok_or("the profile has no primaries to convert from")?;
    let tab = tables();
    let row = img.width as usize * 4;
    crate::srgb::in_bands(&mut img.rgba, row, threads, |band| {
        for p in band.as_chunks_mut::<4>().0 {
            let srgb = l.pixel(*p).map(|v| tab.screen(v));
            for (c, v) in p.iter_mut().zip(mul(&TO_WIDE, srgb)) {
                *c = tab.encode(v);
            }
        }
        Ok(())
    })
}

/// sRGB pixels (RGBA8, alpha untouched) for the wide window: a thumbnail beside a wide picture.
pub fn from_srgb(rgba: &mut [u8]) {
    let tab = tables();
    for p in rgba.as_chunks_mut::<4>().0 {
        if p[0] == p[1] && p[1] == p[2] {
            continue; // a grey is the same code in both
        }
        let lin = [p[0], p[1], p[2]].map(|v| tab.decode8[usize::from(v)]);
        for (c, v) in p.iter_mut().zip(mul(&TO_WIDE, lin)) {
            *c = tab.encode(v);
        }
    }
}

/// A wide pixel's sRGB numbers, cut to what sRGB holds: what the loupe says and draws.
pub fn to_srgb(rgb: [u8; 3]) -> [u8; 3] {
    let lin = rgb.map(|v| decode(f32::from(v) / 255.0));
    mul(&FROM_WIDE, lin).map(|v| (encode(v.clamp(0.0, 1.0)) * 255.0).round() as u8)
}

/// One of blik's own colours for the wide window. Plain rounding misses some by more than a step
/// (S36: the accent by 1.4), so of the 64 codes around the exact value the one that comes back closest.
pub fn own_colour(rgb: [u8; 3]) -> [u8; 3] {
    if rgb[0] == rgb[1] && rgb[1] == rgb[2] {
        return rgb;
    }
    let want = rgb.map(|v| f32::from(v) / 255.0);
    let exact = mul(&TO_WIDE, want.map(decode)).map(|v| encode(v) * 255.0);
    let low = exact.map(|v| v.floor() as i32 - 1);
    let miss = |c: [u8; 3]| {
        let back = mul(&FROM_WIDE, c.map(|v| decode(f32::from(v) / 255.0)))
            .map(|v| encode(v.clamp(0.0, 1.0)));
        (0..3)
            .map(|k| (back[k] - want[k]).abs())
            .fold(0.0, f32::max)
    };
    (0..64)
        .filter_map(|i| {
            let c = [0, 1, 2].map(|k| low[k] + ((i >> (2 * k)) & 3));
            let mut code = [0u8; 3];
            for (to, v) in code.iter_mut().zip(c) {
                *to = u8::try_from(v).ok()?;
            }
            Some(code)
        })
        .min_by(|a, b| miss(*a).total_cmp(&miss(*b)))
        .unwrap_or_else(|| exact.map(|v| v.round() as u8))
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

    #[test]
    fn display_p3_matches_the_trials_numbers() {
        // S36's table (f64, no lookup tables), which sway's HDR output confirmed within 1.0
        let cases = [
            ([255, 0, 0], [224, 65, 18]),
            ([0, 255, 0], [121, 248, 43]),
            ([0, 0, 255], [64, 35, 253]),
            ([255, 255, 255], [255, 255, 255]),
            ([200, 100, 0], [180, 106, 24]),
            ([120, 160, 90], [128, 158, 92]),
            ([60, 40, 30], [56, 41, 30]),
            ([90, 140, 210], [111, 139, 209]),
        ];
        // macOS' wide window is Display P3 itself
        let cases = cases.map(|(from, want)| {
            (
                from,
                if cfg!(target_os = "macos") {
                    from
                } else {
                    want
                },
            )
        });
        let mut img = image(&cases.map(|c| c.0));
        convert(&mut img, &ColorProfile::new_display_p3(), 1).unwrap();
        for (px, (from, want)) in img.rgba.as_chunks::<4>().0.iter().zip(cases) {
            let near = px.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 1);
            assert!(near, "{from:?} -> {px:?}, want {want:?}");
            assert_eq!(px[3], 77, "alpha untouched");
        }
    }

    #[test]
    fn only_profiles_past_srgb_count_as_wide() {
        assert!(exceeds_srgb(&ColorProfile::new_display_p3()));
        assert!(exceeds_srgb(&ColorProfile::new_adobe_rgb()));
        assert!(exceeds_srgb(&ColorProfile::new_bt2020()));
        assert!(!exceeds_srgb(&ColorProfile::new_srgb()));
        assert!(!exceeds_srgb(&ColorProfile::new_gray_with_gamma(2.2)));
        // sRGB's primaries under another curve: converted, but sRGB holds every colour of it
        let mut gamma = ColorProfile::new_srgb();
        let g22 = moxcms::ToneReprCurve::Lut(vec![(2.2f32 * 256.0).round() as u16]);
        gamma.red_trc = Some(g22.clone());
        gamma.green_trc = Some(g22.clone());
        gamma.blue_trc = Some(g22);
        gamma.cicp = None;
        assert!(!exceeds_srgb(&gamma));
    }

    #[test]
    fn own_colours_come_back_within_one_step() {
        let p = crate::config::Palette::default();
        for c in [
            p.background,
            p.accent,
            p.mark,
            p.alert,
            p.text,
            p.ok,
            p.armed,
            p.tree_unreadable,
        ] {
            let back = to_srgb(own_colour(c));
            let near = back.iter().zip(c).all(|(g, w)| g.abs_diff(w) <= 1);
            assert!(near, "{c:?} -> {:?} -> {back:?}", own_colour(c));
        }
        for v in 0..=255u8 {
            assert_eq!(own_colour([v; 3]), [v; 3], "a grey is the same code");
        }
    }

    #[test]
    fn a_thumbnail_takes_the_same_way_as_an_own_colour() {
        let mut rgba = [84, 160, 240, 9, 20, 20, 20, 255];
        from_srgb(&mut rgba);
        let want = if cfg!(target_os = "macos") {
            [103, 158, 234]
        } else {
            [126, 157, 233]
        };
        assert!(
            rgba[..3].iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1),
            "{rgba:?}"
        );
        assert_eq!(rgba[3..], [9, 20, 20, 20, 255]);
    }

    #[test]
    fn a_whole_picture_takes_it_too_and_the_first_stays() {
        let mut img = image(&[[84, 160, 240], [20, 20, 20]]);
        // over a megapixel: on threads
        (img.width, img.height) = (2048, 1024);
        img.rgba = img.rgba.repeat(1 << 20);
        let before = img.clone();
        let out = crate::colour::Space::Wide.picture_from_srgb(&img);
        assert_eq!(img.rgba, before.rgba);
        let mut one = img.rgba[..8].to_vec();
        from_srgb(&mut one);
        assert!(out.rgba.as_chunks::<8>().0.iter().all(|p| p[..] == one[..]));
    }

    #[test]
    fn bands_on_threads_give_the_same_pixels() {
        let colours: Vec<[u8; 3]> = (0..=255u8).map(|v| [v, 255 - v, v / 2]).collect();
        let mut one = image(&colours);
        (one.width, one.height) = (16, 16);
        let mut four = one.clone();
        let p3 = ColorProfile::new_display_p3();
        convert(&mut one, &p3, 1).unwrap();
        convert(&mut four, &p3, 4).unwrap();
        assert_eq!(one.rgba, four.rgba);
    }
}
