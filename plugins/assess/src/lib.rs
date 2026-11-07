//! blik's assess plugin (T-091, D-160 A E F, DESIGN 14.1): the measure contract. blik copies an
//! RGBA8 frame (at most 512 px on its long side, area-averaged, the aspect kept; D-252) into this
//! module's memory and calls `measure`; the result is seven f32 values:
//! - sharpness: the variance of the Laplacian of the luma (higher = sharper; no threshold yet);
//! - brightness: the mean luma, 0 to 255;
//! - blown: the share of pixels whose luma is 250 or more; crushed: 5 or less;
//! - noise r, g, b: the median absolute deviation of each channel's Laplacian.
//!
//! The four functions are copied from Luminary (../luminer), crates/luminary-core/src/assess.rs as
//! of commit 8491de3 (last changed in cf02e41): `laplacian_variance`, `channel_noise`, `mad` and
//! `exposure_stats`, under GPL-3.0-or-later by the copyright holder's grant (blik D-161; Luminary
//! itself is AGPL-3.0-only). Changed: the `image` crate's `GrayImage` / `RgbImage` reads become
//! reads of blik's RGBA bytes, and the luma is `luma` below, the `image` crate's `to_luma8` as
//! Luminary's lock runs it (0.25.10 `metadata/cicp.rs`: through f32, BT.709 coefficients from
//! moxcms 0.8.1, rounded; it matches `to_luma8` on all 16777216 colours, x86_64 without FMA,
//! journal 0259). The sums run in the same order and in f64, as Luminary's do. Left out:
//! `assess_image`'s 300 x 300 resize (D-252) and the BRISQUE score (T-199, D-251).

/// Room for `len` bytes in this module's memory, for blik to write into. Never freed: every call gets
/// a fresh instance (DESIGN 14.1), so the memory goes with it.
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    core::mem::forget(v);
    p
}

/// The measure contract: `w` x `h` RGBA8 at `px` in, up to `cap` f32 values at `out`. Returns how
/// many it wrote (7: sharpness, brightness, blown, crushed, noise r, g, b), or -1 when `cap` is too
/// small.
///
/// # Safety
/// `px` holds `w * h * 4` bytes and `out` room for `cap` f32 values, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn measure(px: *const u8, w: u32, h: u32, out: *mut f32, cap: u32) -> i32 {
    if cap < 7 {
        return -1;
    }
    let px = core::slice::from_raw_parts(px, w as usize * h as usize * 4);
    let v = assess(px, w, h);
    let out = core::slice::from_raw_parts_mut(out, 7);
    for (o, x) in out.iter_mut().zip(v) {
        *o = x as f32;
    }
    7
}

fn assess(px: &[u8], w: u32, h: u32) -> [f64; 7] {
    let gray = luma(px);
    let sharpness = laplacian_variance(&gray, w, h);
    let (brightness, highlights, shadows) = exposure_stats(&gray);
    let (r, g, b) = channel_noise(px, w, h);
    [sharpness, brightness, highlights, shadows, r, g, b]
}

/// The `image` crate's `to_luma8` of an RGBA8 frame, alpha ignored as there: each channel / 255
/// in f32, times the Y row of moxcms's BT.709 RGB -> XYZ matrix (D65), summed R, G, B without a
/// fused multiply-add, times 255, rounded (`cicp.rs` `expand_to_f32`, `clamp_rgb_luma`,
/// `clamp_from_f32`; `math/utils.rs` `multiply_accumulate` without the `fma` target feature).
fn luma(px: &[u8]) -> Vec<u8> {
    // moxcms 0.8.1 `ColorPrimaries::BT_709.transform_to_xyz(Chromaticity::D65).v[1]`:
    // 0.21264784, 0.7151792, 0.07217304, as bits so no decimal rounding creeps in.
    const K: [f32; 3] = [
        f32::from_bits(0x3e59_c05b),
        f32::from_bits(0x3f37_15fc),
        f32::from_bits(0x3d93_cf75),
    ];
    const R: f32 = 1.0 / u8::MAX as f32;
    px.as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let mut l = 0.0f32;
            for (c, k) in p[..3].iter().zip(K) {
                l += (*c as f32 * R) * k;
            }
            (l * u8::MAX as f32).round() as u8
        })
        .collect()
}

/// Compute Laplacian variance as a sharpness/blur metric.
///
/// Uses a 3x3 Laplacian kernel [0,1,0; 1,-4,1; 0,1,0].
/// Low variance = blur. Typical threshold: 100-400 (Luminary's, on its 300 x 300 copy).
fn laplacian_variance(img: &[u8], w: u32, h: u32) -> f64 {
    if w < 3 || h < 3 {
        return 0.0;
    }
    let at = |x: u32, y: u32| img[(y * w + x) as usize] as f64;

    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut count = 0u64;

    for y in 1..h - 1 {
        for x in 1..w - 1 {
            // Laplacian: center * -4 + top + bottom + left + right
            let center = at(x, y);
            let top = at(x, y - 1);
            let bottom = at(x, y + 1);
            let left = at(x - 1, y);
            let right = at(x + 1, y);

            let laplacian = -4.0 * center + top + bottom + left + right;
            sum += laplacian;
            sum_sq += laplacian * laplacian;
            count += 1;
        }
    }

    if count == 0 {
        return 0.0;
    }

    let mean = sum / count as f64;
    (sum_sq / count as f64) - (mean * mean)
}

/// Compute per-channel noise via Median Absolute Deviation (MAD) of Laplacian.
///
/// For each R/G/B channel, applies Laplacian filter and computes MAD.
/// MAD = median(|x_i - median(x)|) -- more robust than variance for noise estimation.
/// Returns (noise_r, noise_g, noise_b).
fn channel_noise(px: &[u8], w: u32, h: u32) -> (f64, f64, f64) {
    if w < 3 || h < 3 {
        return (0.0, 0.0, 0.0);
    }
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    };

    let mut laplacian_r = Vec::with_capacity(((w - 2) * (h - 2)) as usize);
    let mut laplacian_g = Vec::with_capacity(((w - 2) * (h - 2)) as usize);
    let mut laplacian_b = Vec::with_capacity(((w - 2) * (h - 2)) as usize);

    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let c = at(x, y);
            let t = at(x, y - 1);
            let b = at(x, y + 1);
            let l = at(x - 1, y);
            let r = at(x + 1, y);

            // Laplacian per channel: -4*center + top + bottom + left + right
            for (ch, laplacian) in [
                (0, &mut laplacian_r),
                (1, &mut laplacian_g),
                (2, &mut laplacian_b),
            ] {
                let val =
                    -4.0 * c[ch] as f64 + t[ch] as f64 + b[ch] as f64 + l[ch] as f64 + r[ch] as f64;
                laplacian.push(val);
            }
        }
    }

    (
        mad(&mut laplacian_r),
        mad(&mut laplacian_g),
        mad(&mut laplacian_b),
    )
}

/// Median Absolute Deviation: median(|x_i - median(x)|)
fn mad(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let median = values[values.len() / 2];
    let mut deviations: Vec<f64> = values.iter().map(|v| (v - median).abs()).collect();
    deviations.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    deviations[deviations.len() / 2]
}

/// Compute basic exposure statistics.
fn exposure_stats(img: &[u8]) -> (f64, f64, f64) {
    let total = img.len() as f64;

    if total == 0.0 {
        return (0.0, 0.0, 0.0);
    }

    let brightness = img.iter().map(|&p| p as f64).sum::<f64>() / total;
    let highlights = img.iter().filter(|&&p| p >= 250).count() as f64 / total;
    let shadows = img.iter().filter(|&&p| p <= 5).count() as f64 / total;

    (brightness, highlights, shadows)
}
