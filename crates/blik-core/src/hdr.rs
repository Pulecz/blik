//! HDR on screen (T-526, D-439, DESIGN 30.2, spike S37): a picture whose numbers mean brightness (PQ or HLG,
//! ITU-R BT.2100) goes to the compositor as PQ in BT.2020, and blik's own colours go with it.
//!
//! PQ's codes are nits, 0 to 10,000. SDR's white is 203 of them (BT.2408), where sway puts the white of a
//! plain window: so a button looks the same in both windows.

use std::sync::OnceLock;

use moxcms::{CicpColorPrimaries, ColorProfile, TransferCharacteristics};

use crate::wide::{mul, Matrix, TO_2020, TO_SRGB};
use crate::DecodedImage;

/// SDR's white, in nits.
const WHITE: f32 = 203.0;
/// PQ's end, in nits.
const MOST: f32 = 10_000.0;
/// The screen HLG's curve is made for here, in nits (BT.2100's reference, mpv's too).
const HLG_PEAK: f32 = 1000.0;
/// BT.2020's share of each colour in the light seen.
const LUMA: [f32; 3] = [0.2627, 0.6780, 0.0593];

/// PQ's curve: nits to 0..1.
fn pq(nits: f32) -> f32 {
    let y = (nits.max(0.0) / MOST).powf(2610.0 / 16384.0);
    ((3424.0 / 4096.0 + 2413.0 / 128.0 * y) / (1.0 + 2392.0 / 128.0 * y)).powf(2523.0 / 32.0)
}

/// PQ's curve back: 0..1 to nits.
fn nits(code: f32) -> f32 {
    let y = code.max(0.0).powf(32.0 / 2523.0);
    let up = (y - 3424.0 / 4096.0).max(0.0);
    MOST * (up / (2413.0 / 128.0 - 2392.0 / 128.0 * y)).powf(16384.0 / 2610.0)
}

/// HLG's curve back: 0..1 to the light the camera saw, 0..1.
fn hlg_scene(code: f32) -> f32 {
    const A: f32 = 0.178_832_77;
    const B: f32 = 0.284_668_92;
    const C: f32 = 0.559_910_7;
    if code <= 0.5 {
        code * code / 3.0
    } else {
        (((code - C) / A).exp() + B) / 12.0
    }
}

/// HLG's scene light to nits: BT.2100's system gamma for a 1000 nits screen.
fn hlg_light(scene: [f32; 3]) -> [f32; 3] {
    let seen: f32 = scene.iter().zip(LUMA).map(|(s, l)| s * l).sum();
    let gain = HLG_PEAK * seen.max(1e-6).powf(0.2);
    scene.map(|s| s * gain)
}

/// Steps of [`Tables::encode8`], over the fourth root of the light: fine near black, where PQ is steep.
const STEPS: usize = 8192;

struct Tables {
    /// An sRGB code's nits as a plain window shows it (gamma 2.2).
    sdr: [f32; 256],
    /// A PQ code's nits.
    pq: [f32; 256],
    /// An HLG code's scene light.
    hlg: [f32; 256],
    encode8: Vec<u8>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let code = |v: usize| v as f32 / 255.0;
        Tables {
            sdr: std::array::from_fn(|v| code(v).powf(2.2) * WHITE),
            pq: std::array::from_fn(|v| nits(code(v))),
            hlg: std::array::from_fn(|v| hlg_scene(code(v))),
            encode8: (0..=STEPS)
                .map(|i| (pq((i as f32 / STEPS as f32).powi(4) * MOST) * 255.0).round() as u8)
                .collect(),
        }
    })
}

impl Tables {
    fn encode(&self, nits: f32) -> u8 {
        let x = (nits / MOST).clamp(0.0, 1.0).sqrt().sqrt();
        self.encode8[(x * STEPS as f32 + 0.5) as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Curve {
    Pq,
    Hlg,
}

/// How an HDR picture's numbers read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Source {
    curve: Curve,
    /// To BT.2020's primaries; `None` when they are the file's own.
    matrix: Option<Matrix>,
}

/// What `profile` says of an HDR picture; `None` for every other one.
pub fn source(profile: &ColorProfile) -> Option<Source> {
    let cicp = profile.cicp.as_ref()?;
    let curve = match cicp.transfer_characteristics {
        TransferCharacteristics::Smpte2084 => Curve::Pq,
        TransferCharacteristics::Hlg => Curve::Hlg,
        _ => return None,
    };
    let matrix = (cicp.color_primaries != CicpColorPrimaries::Bt2020).then(|| {
        let to_srgb = ColorProfile::new_srgb().colorant_matrix().inverse();
        let own = to_srgb.mat_mul(profile.colorant_matrix()).v;
        let own = own.map(|r| r.map(|v| v as f32));
        // TO_2020 after it, column by column
        let columns = [0, 1, 2].map(|c| mul(&TO_2020, own.map(|r| r[c])));
        [0, 1, 2].map(|r| columns.map(|c| c[r]))
    });
    Some(Source { curve, matrix })
}

/// Rewrite `img` (RGBA8, alpha untouched) from `source` to PQ in BT.2020, its rows split over `threads`.
pub fn convert(img: &mut DecodedImage, source: Source, threads: usize) -> Result<(), String> {
    if source.curve == Curve::Pq && source.matrix.is_none() {
        return Ok(()); // PQ in BT.2020 already
    }
    let tab = tables();
    let row = img.width as usize * 4;
    crate::srgb::in_bands(&mut img.rgba, row, threads, |band| {
        for p in band.as_chunks_mut::<4>().0 {
            let codes = [p[0], p[1], p[2]].map(usize::from);
            let mut light = match source.curve {
                Curve::Pq => codes.map(|c| tab.pq[c]),
                Curve::Hlg => hlg_light(codes.map(|c| tab.hlg[c])),
            };
            if let Some(m) = &source.matrix {
                light = mul(m, light);
            }
            for (c, v) in p.iter_mut().zip(light) {
                *c = tab.encode(v);
            }
        }
        Ok(())
    })
}

/// One of blik's own colours for a window in PQ.
pub fn own_colour(rgb: [u8; 3]) -> [u8; 3] {
    let tab = tables();
    mul(&TO_2020, rgb.map(|v| tab.sdr[usize::from(v)])).map(|v| tab.encode(v))
}

/// A see-through colour of blik's own for a window in PQ, premultiplied. The card mixes codes, and PQ's are spread
/// otherwise: with today's alpha a black plate of 60 % would leave a fifth of the light it leaves now. A colour
/// and an alpha hold two answers, so what is under it comes out exactly as in a plain window when it is black
/// and when it is a middle grey, and near it between and above.
pub fn own_see_through(rgb: [u8; 3], alpha: u8) -> [u8; 4] {
    const GREY: f32 = 0.5;
    if alpha == 255 {
        let [r, g, b] = own_colour(rgb);
        return [r, g, b, 255];
    }
    let a = f32::from(alpha) / 255.0;
    let over = |under: f32| {
        let mixed = rgb.map(|v| a * f32::from(v) / 255.0 + (1.0 - a) * under);
        mul(&TO_2020, mixed.map(|v| v.powf(2.2) * WHITE)).map(pq)
    };
    let (black, grey) = (over(0.0), over(GREY));
    let left: f32 = (0..3).map(|i| LUMA[i] * (grey[i] - black[i])).sum();
    let alpha = 1.0 - left / pq(GREY.powf(2.2) * WHITE);
    let [r, g, b] = black;
    [r, g, b, alpha].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// sRGB pixels (RGBA8, alpha untouched) for a window in PQ: a thumbnail over an HDR video.
pub fn from_srgb(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        let [r, g, b] = own_colour([p[0], p[1], p[2]]);
        (p[0], p[1], p[2]) = (r, g, b);
    }
}

/// A PQ pixel's sRGB numbers, cut to what sRGB and its white hold: what the loupe says.
pub fn to_srgb(rgb: [u8; 3]) -> [u8; 3] {
    let tab = tables();
    let light = rgb.map(|v| tab.pq[usize::from(v)] / WHITE);
    mul(&TO_SRGB, light).map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8)
}

/// How far light above SDR's white is bent down to it: Hable's curve, not yet scaled to its end.
fn hable(v: f32) -> f32 {
    let v = v.max(0.0);
    (v * (0.15 * v + 0.05) + 0.004) / (v * (0.15 * v + 0.5) + 0.06) - 0.02 / 0.3
}

/// A small frame of an HDR video (RGBA8, its codes as the file has them) into sRGB, as mpv draws it in a plain
/// window with `tone-mapping=hable` (T-538, D-384): libmpv's software renderer, which makes the grid's frames, cuts
/// all light above SDR's white off instead. `gamma` and `primaries` are mpv's names of them. False: not HDR,
/// nothing touched.
pub fn frame_to_sdr(img: &mut DecodedImage, gamma: &str, primaries: &str) -> bool {
    let curve = match gamma {
        "pq" => Curve::Pq,
        "hlg" => Curve::Hlg,
        _ => return false,
    };
    let tab = tables();
    // 1.0 is SDR's white
    let light = |p: &[u8; 4]| {
        let codes = [p[0], p[1], p[2]].map(usize::from);
        match curve {
            Curve::Pq => codes.map(|c| tab.pq[c] / WHITE),
            Curve::Hlg => hlg_light(codes.map(|c| tab.hlg[c])).map(|v| v / WHITE),
        }
    };
    let most = |c: [f32; 3]| c[0].max(c[1]).max(c[2]);
    // how bright this frame gets, and is in the middle: mpv measures both too
    let (mut peak, mut logs) = (1.0f32, 0.0f64);
    for p in img.rgba.as_chunks::<4>().0 {
        let m = most(light(p));
        peak = peak.max(m);
        logs += f64::from(m.max(1e-3).ln());
    }
    let average = (logs / (img.rgba.len() / 4).max(1) as f64).exp() as f32;
    let slope = (0.25 / average.max(1e-3)).min(1.0);
    let end = hable(peak * slope);
    for p in img.rgba.as_chunks_mut::<4>().0 {
        let c = light(p);
        let brightest = most(c);
        let bent = c.map(|v| hable(v * slope) / end);
        // between one factor for all three, which keeps the hue, and each bent alone, which pales the brightest
        let to = most(bent);
        let factor = if brightest > 0.0 { to / brightest } else { 0.0 };
        let pale = 0.9 * ((to - 0.18).max(1e-6) / to.max(1.0)).powf(0.2);
        let mut rgb = [0, 1, 2].map(|i| c[i] * factor * (1.0 - pale) + bent[i] * pale);
        if primaries == "bt.2020" {
            rgb = into_srgb(mul(&TO_SRGB, rgb));
        }
        for (code, v) in p.iter_mut().zip(rgb) {
            *code = (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
        }
    }
    true
}

/// A colour sRGB cannot hold moved toward its own grey until it can, then darkened if it is still too bright.
fn into_srgb(c: [f32; 3]) -> [f32; 3] {
    const LUMA_SRGB: [f32; 3] = [0.2126, 0.7152, 0.0722];
    let mut c = c;
    let least = c[0].min(c[1]).min(c[2]);
    if least < 0.0 {
        let grey: f32 = c.iter().zip(LUMA_SRGB).map(|(v, l)| v * l).sum();
        let share = least / (least - grey);
        c = c.map(|v| v + (grey - v) * share);
    }
    let most = c[0].max(c[1]).max(c[2]);
    if most > 1.0 {
        c = c.map(|v| v / most);
    }
    c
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

    fn near(a: &[u8], b: [u8; 3], tolerance: u8) -> bool {
        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= tolerance)
    }

    #[test]
    fn pq_is_the_trials_and_comes_back() {
        // S37's codes (its clip's 10 bits moved them by up to 0.2), which sway's HDR output confirmed within 0.7
        for (n, code) in [(100.0, 129.5), (203.0, 148.2), (400.0, 166.5), (0.0, 0.0)] {
            assert!(
                (pq(n) * 255.0 - code).abs() < 0.2,
                "{n} nits: {}",
                pq(n) * 255.0
            );
        }
        for v in 0..=255u8 {
            let back = tables().encode(tables().pq[usize::from(v)]);
            assert_eq!(back, v, "a PQ code comes back the same");
        }
    }

    #[test]
    fn own_colours_are_as_bright_as_in_a_plain_window() {
        assert_eq!(own_colour([255; 3]), [148; 3], "white is 203 nits");
        assert_eq!(own_colour([0; 3]), [0; 3]);
        let p = crate::config::Palette::default();
        for c in [
            p.background,
            p.accent,
            p.mark,
            p.alert,
            p.text,
            p.ok,
            p.armed,
        ] {
            let back = to_srgb(own_colour(c));
            // 8 bits of PQ are coarser than sRGB's, most in a channel near black beside a bright one
            assert!(
                near(&back, c, 5),
                "{c:?} -> {:?} -> {back:?}",
                own_colour(c)
            );
        }
    }

    #[test]
    fn a_plate_covers_as_much_as_in_a_plain_window() {
        assert_eq!(own_see_through([0; 3], 0), [0; 4]);
        assert_eq!(own_see_through([255; 3], 255), [148, 148, 148, 255]);
        let sdr = |code: f32| pq(code.powf(2.2) * WHITE) * 255.0;
        for (own, a) in [(0u8, 153u8), (0, 80), (20, 200), (255, 60), (200, 230)] {
            for (under, within) in [
                (0.0f32, 1.0),
                (0.2, 12.0),
                (0.5, 1.0),
                (0.72, 6.0),
                (1.0, 14.0),
            ] {
                let (c, alpha) = (f32::from(own) / 255.0, f32::from(a) / 255.0);
                let plain = sdr(alpha * c + (1.0 - alpha) * under);
                let [r, _, _, a1] = own_see_through([own; 3], a).map(f32::from);
                let ours = r + (1.0 - a1 / 255.0) * sdr(under);
                assert!(
                    (ours - plain).abs() <= within,
                    "{own} at {a} over {under}: {ours:.1}, plain {plain:.1}"
                );
            }
        }
    }

    #[test]
    fn only_pq_and_hlg_are_hdr() {
        assert_eq!(source(&ColorProfile::new_srgb()), None);
        assert_eq!(source(&ColorProfile::new_bt2020()), None);
        let pq = source(&ColorProfile::new_bt2020_pq()).unwrap();
        assert_eq!((pq.curve, pq.matrix), (Curve::Pq, None));
        let p3 = source(&ColorProfile::new_display_p3_pq()).unwrap();
        assert!(p3.matrix.is_some());
    }

    #[test]
    fn a_pq_picture_in_bt2020_keeps_its_codes() {
        let mut img = image(&[[129, 40, 200], [0, 0, 0]]);
        let before = img.clone();
        convert(&mut img, source(&ColorProfile::new_bt2020_pq()).unwrap(), 1).unwrap();
        assert_eq!(img.rgba, before.rgba);
    }

    #[test]
    fn display_p3_in_pq_moves_to_bt2020_and_grey_stays() {
        let mut img = image(&[[129, 129, 129], [148, 0, 0]]);
        convert(
            &mut img,
            source(&ColorProfile::new_display_p3_pq()).unwrap(),
            1,
        )
        .unwrap();
        assert!(near(&img.rgba[..3], [129; 3], 1), "{:?}", img.rgba);
        // P3's red at 203 nits: 153.0, 9.3 and none in BT.2020 (0.7538, 0.0457, -0.0012 of it)
        let want = [pq(0.7538 * WHITE), pq(0.0457 * WHITE), 0.0].map(|v| (v * 255.0).round() as u8);
        assert!(
            near(&img.rgba[4..7], want, 2),
            "{:?}, want {want:?}",
            &img.rgba[4..7]
        );
        assert_eq!(img.rgba[7], 77, "alpha untouched");
    }

    #[test]
    fn hlg_white_is_203_nits_and_its_end_1000() {
        let hlg = Source {
            curve: Curve::Hlg,
            matrix: None,
        };
        // BT.2408: HLG's 75 % is 203 nits on a 1000 nits screen
        let mut img = image(&[[191, 191, 191], [255, 255, 255], [0, 0, 0]]);
        convert(&mut img, hlg, 1).unwrap();
        assert!(near(&img.rgba[..3], [148; 3], 1), "{:?}", img.rgba);
        let end = (pq(1000.0) * 255.0).round() as u8;
        assert!(
            near(&img.rgba[4..7], [end; 3], 1),
            "{:?}, want {end}",
            img.rgba
        );
        assert_eq!(&img.rgba[8..11], &[0; 3]);
    }

    #[test]
    fn an_hdr_frame_becomes_sdr_and_any_other_stays() {
        let mut img = image(&[[191, 191, 191], [255, 255, 255], [0, 0, 0], [120, 60, 60]]);
        let before = img.clone();
        assert!(!frame_to_sdr(&mut img, "bt.1886", "bt.709"));
        assert_eq!(img.rgba, before.rgba);
        assert!(frame_to_sdr(&mut img, "hlg", "bt.2020"));
        let px = img.rgba.as_chunks::<4>().0;
        // grey stays grey, the brightest is white, black is black, a colour keeps its order
        assert_eq!(px[1][..3], [255; 3]);
        assert_eq!(px[2][..3], [0; 3]);
        assert!(
            near(&px[0][..3], [px[0][0]; 3], 1) && px[0][0] < 255,
            "{px:?}"
        );
        assert!(px[3][0] > 2 * px[3][1].max(px[3][2]), "{px:?}");
        assert_eq!(px[3][3], 77, "alpha untouched");
        // BT.2020's pure green is outside sRGB: it comes out as a green, not cut to a wrong hue
        let mut green = image(&[[0, 200, 0], [255; 3]]);
        assert!(frame_to_sdr(&mut green, "pq", "bt.2020"));
        assert!(
            green.rgba[1] > 100 && green.rgba[1] > green.rgba[0],
            "{:?}",
            green.rgba
        );
    }

    #[test]
    fn a_thumbnail_takes_the_same_way_as_an_own_colour() {
        let mut rgba = [84, 160, 240, 9, 20, 20, 20, 255];
        from_srgb(&mut rgba);
        assert_eq!(rgba[..3], own_colour([84, 160, 240]));
        assert_eq!((rgba[3], rgba[7]), (9, 255));
    }
}
