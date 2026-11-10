//! blik's brisque plugin (T-199, D-287, DESIGN 14.1): the measure contract. blik copies an RGBA8
//! frame (at most 512 px on its long side, area-averaged, the aspect kept; the copy assess reads,
//! D-252) into this module's memory and calls `measure`; the result is 37 f32 values: the BRISQUE
//! score (0 best to 100 worst), then its 36 features before scaling.
//!
//! The arithmetic is OpenCV contrib's quality module (modules/quality/src/qualitybrisque.cpp,
//! `QualityBRISQUE::compute`, read 2026-11-10, Apache-2.0), written fresh, step by step, in the
//! same precision (f32 maps, f64 sums), so the score matches `cv2.quality.QualityBRISQUE` given
//! the same pixels. The model is OpenCV's LIVE SVR, `brisque-live.bin` (NOTICE, made by
//! scripts/brisque-weights.py).

const MODEL: &[u8] = include_bytes!("brisque-live.bin");
/// Features a picture: 18 a scale, two scales.
const FEATURES: usize = 36;
/// The score and the features.
const VALUES: usize = 1 + FEATURES;
/// The smallest side measured: the half scale's 7 x 7 blur needs room.
const MIN_SIDE: u32 = 16;

/// Room for `len` bytes in this module's memory, for blik to write into. Never freed: every call
/// gets a fresh instance (DESIGN 14.1), so the memory goes with it.
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    core::mem::forget(v);
    p
}

/// The measure contract: `w` x `h` RGBA8 at `px` in, up to `cap` f32 values at `out`. Returns how
/// many it wrote (37: the score, then the 36 features), -1 when `cap` is too small, -2 when a side
/// is under 16 px, -3 when the model asset is malformed.
///
/// # Safety
/// `px` holds `w * h * 4` bytes and `out` room for `cap` f32 values, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn measure(px: *const u8, w: u32, h: u32, out: *mut f32, cap: u32) -> i32 {
    if (cap as usize) < VALUES {
        return -1;
    }
    if w < MIN_SIDE || h < MIN_SIDE {
        return -2;
    }
    let Some(model) = Model::read(MODEL) else {
        return -3;
    };
    let px = core::slice::from_raw_parts(px, w as usize * h as usize * 4);
    let feats = features(&grey(px), w as usize, h as usize);
    let score = model.predict(&feats);
    let out = core::slice::from_raw_parts_mut(out, VALUES);
    out[0] = score;
    out[1..].copy_from_slice(&feats);
    VALUES as i32
}

/// A grey plane, row by row.
struct Plane {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Plane {
    fn at(&self, x: usize, y: usize) -> f32 {
        self.v[y * self.w + x]
    }
}

/// OpenCV's `cvtColor(BGR2GRAY)` of 8-bit pixels (fixed point, 14 bits, rounded; alpha ignored),
/// then `convertTo(CV_32F, 1 / 255)`.
fn grey(px: &[u8]) -> Vec<f32> {
    let k = (1.0f64 / 255.0) as f32;
    px.as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let y =
                (p[0] as u32 * 4899 + p[1] as u32 * 9617 + p[2] as u32 * 1868 + (1 << 13)) >> 14;
            y as f32 * k
        })
        .collect()
}

/// The 36 features: 18 on the picture, 18 on its bicubic half (`ComputeBrisqueFeature`).
fn features(grey: &[f32], w: usize, h: usize) -> [f32; FEATURES] {
    let gammas = GammaTable::new();
    let full = Plane {
        w,
        h,
        v: grey.to_vec(),
    };
    let half = resize_cubic(&full, w / 2, h / 2);
    let mut out = [0f32; FEATURES];
    out[..18].copy_from_slice(&scale_features(&full, &gammas));
    out[18..].copy_from_slice(&scale_features(&half, &gammas));
    out
}

/// One scale's 18 features: the AGGD fit of the MSCN map (gamma, mean of the two variances), then
/// of each of its four neighbour products (gamma, mean, left and right variance).
fn scale_features(img: &Plane, gammas: &GammaTable) -> [f32; 18] {
    let mscn = mscn(img);
    let mut out = [0f32; 18];
    let fit = aggd_fit(&mscn.v, gammas);
    out[0] = fit.gamma as f32;
    out[1] = (fit.left * fit.left + fit.right * fit.right) as f32 / 2.0;
    // (row, column) offsets: right, down, down-right, up-right.
    const SHIFTS: [(isize, isize); 4] = [(0, 1), (1, 0), (1, 1), (-1, 1)];
    for (n, (di, dj)) in SHIFTS.into_iter().enumerate() {
        let mut prod = Vec::with_capacity(mscn.v.len());
        for i in 0..mscn.h {
            for j in 0..mscn.w {
                let (si, sj) = (i as isize + di, j as isize + dj);
                let other = if si >= 0 && si < mscn.h as isize && sj >= 0 && sj < mscn.w as isize {
                    mscn.at(sj as usize, si as usize)
                } else {
                    0.0
                };
                prod.push(mscn.at(j, i) * other);
            }
        }
        let fit = aggd_fit(&prod, gammas);
        let g = fit.gamma;
        let constant = gamma_fn(1.0 / g).sqrt() / gamma_fn(3.0 / g).sqrt();
        let mean = (fit.right - fit.left) * (gamma_fn(2.0 / g) / gamma_fn(1.0 / g)) * constant;
        let base = 2 + n * 4;
        out[base] = g as f32;
        out[base + 1] = mean as f32;
        out[base + 2] = (fit.left * fit.left) as f32;
        out[base + 3] = (fit.right * fit.right) as f32;
    }
    out
}

/// The mean-subtracted contrast-normalised map: (I - mu) / (sigma + 1/255), mu = blur(I), sigma =
/// sqrt(blur(I^2) - mu^2). Where float rounding makes the variance negative, OpenCV's `cv::pow(x,
/// 0.5)` gives NaN (checked with cv2 5.0.0), and so does `f32::sqrt`: such pixels drop out of the
/// fits' sums but stay in their totals, as in OpenCV.
fn mscn(img: &Plane) -> Plane {
    let mu = blur(img);
    let sq = Plane {
        w: img.w,
        h: img.h,
        v: img.v.iter().map(|x| x * x).collect(),
    };
    let sq = blur(&sq);
    let eps = (1.0f64 / 255.0) as f32;
    let v = img
        .v
        .iter()
        .zip(&mu.v)
        .zip(&sq.v)
        .map(|((&i, &m), &s)| (i - m) / ((s - m * m).sqrt() + eps))
        .collect();
    Plane {
        w: img.w,
        h: img.h,
        v,
    }
}

/// OpenCV's `getGaussianKernel(7, 7 / 6, CV_32F)`: computed in f64, normalised, stored as f32.
fn gauss_kernel() -> [f32; 7] {
    let sigma = 7.0f64 / 6.0;
    let scale2 = -0.5 / (sigma * sigma);
    let mut k = [0f64; 7];
    let mut sum = 0.0;
    for (i, v) in k.iter_mut().enumerate() {
        let x = i as f64 - 3.0;
        *v = (scale2 * x * x).exp();
        sum += *v;
    }
    let mut out = [0f32; 7];
    for (o, v) in out.iter_mut().zip(k) {
        *o = (v / sum) as f32;
    }
    out
}

/// `a * b + c` rounded once, as the fused multiply-add of OpenCV's AVX2 filter code: through f64,
/// where the product of two f32 is exact (wasm32 has no fused instruction; `f32::mul_add` would
/// run libm's software one per tap).
fn fma(a: f32, b: f32, c: f32) -> f32 {
    (a as f64 * b as f64 + c as f64) as f32
}

/// `GaussianBlur(7 x 7, sigma 7 / 6, BORDER_REPLICATE)` on f32 as OpenCV's AVX2 code runs it: the
/// row pass (the first tap's product, then a fused multiply-add a tap), then the column pass (the
/// centre's product, then the symmetric pairs summed and fused in). It matched cv2 5.0.0's
/// `GaussianBlur` on every pixel of a test frame (journal 0295); a plain sum matched a quarter, and
/// in flat areas that one-ulp difference flips the MSCN's sign.
fn blur(img: &Plane) -> Plane {
    let k = gauss_kernel();
    let (w, h) = (img.w, img.h);
    let clamp = |i: isize, n: usize| i.clamp(0, n as isize - 1) as usize;
    let mut rows = vec![0f32; w * h];
    for y in 0..h {
        let line = &img.v[y * w..(y + 1) * w];
        for x in 0..w {
            let mut s = line[clamp(x as isize - 3, w)] * k[0];
            for (t, kt) in k.iter().enumerate().skip(1) {
                s = fma(line[clamp(x as isize + t as isize - 3, w)], *kt, s);
            }
            rows[y * w + x] = s;
        }
    }
    let mut v = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = rows[y * w + x] * k[3];
            for t in 1..4isize {
                let up = rows[clamp(y as isize - t, h) * w + x];
                let down = rows[clamp(y as isize + t, h) * w + x];
                s = fma(down + up, k[(3 + t) as usize], s);
            }
            v[y * w + x] = s;
        }
    }
    Plane { w, h, v }
}

/// OpenCV's cubic weights for a fraction `x` (`interpolateCubic`, A = -0.75), in f32.
fn cubic_weights(x: f32) -> [f32; 4] {
    const A: f32 = -0.75;
    let c0 = ((A * (x + 1.0) - 5.0 * A) * (x + 1.0) + 8.0 * A) * (x + 1.0) - 4.0 * A;
    let c1 = ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0;
    let c2 = ((A + 2.0) * (1.0 - x) - (A + 3.0)) * (1.0 - x) * (1.0 - x) + 1.0;
    [c0, c1, c2, 1.0 - c0 - c1 - c2]
}

/// Each output index's first source tap and its four weights (OpenCV `resize`, INTER_CUBIC:
/// fx = (d + 0.5) * scale - 0.5 in f32, its floor the second of four taps).
fn cubic_taps(src: usize, dst: usize) -> Vec<(isize, [f32; 4])> {
    let scale = 1.0 / (dst as f64 / src as f64);
    (0..dst)
        .map(|d| {
            let fx = ((d as f64 + 0.5) * scale - 0.5) as f32;
            let sx = fx.floor();
            (sx as isize - 1, cubic_weights(fx - sx))
        })
        .collect()
}

/// `resize(INTER_CUBIC)` to `dw` x `dh`: the horizontal pass, then the vertical, both clamping the
/// taps at the borders.
fn resize_cubic(img: &Plane, dw: usize, dh: usize) -> Plane {
    let (w, h) = (img.w, img.h);
    let clamp = |i: isize, n: usize| i.clamp(0, n as isize - 1) as usize;
    let xt = cubic_taps(w, dw);
    let yt = cubic_taps(h, dh);
    let mut rows = vec![0f32; dw * h];
    for y in 0..h {
        let line = &img.v[y * w..(y + 1) * w];
        for (dx, (sx, a)) in xt.iter().enumerate() {
            let mut s = 0f32;
            for (j, aj) in a.iter().enumerate() {
                s += line[clamp(sx + j as isize, w)] * aj;
            }
            rows[y * dw + dx] = s;
        }
    }
    let mut v = vec![0f32; dw * dh];
    for (dy, (sy, b)) in yt.iter().enumerate() {
        let r = |j: isize| &rows[clamp(sy + j, h) * dw..][..dw];
        let (r0, r1, r2, r3) = (r(0), r(1), r(2), r(3));
        for x in 0..dw {
            v[dy * dw + x] = r0[x] * b[0] + r1[x] * b[1] + r2[x] * b[2] + r3[x] * b[3];
        }
    }
    Plane { w: dw, h: dh, v }
}

/// An asymmetric generalised Gaussian fit's three numbers.
struct Fit {
    left: f64,
    right: f64,
    gamma: f64,
}

/// OpenCV's `AGGDfit`: the left and right sigmas, then the shape gamma whose ratio
/// Gamma(2/g)^2 / (Gamma(1/g) Gamma(3/g)) is nearest the sample's normalised ratio, walking g up
/// from 0.2 by 0.001 until the distance grows.
fn aggd_fit(v: &[f32], gammas: &GammaTable) -> Fit {
    let (mut pos, mut neg) = (0u64, 0u64);
    let (mut possq, mut negsq, mut abs) = (0f64, 0f64, 0f64);
    for &x in v {
        let p = x as f64;
        if p > 0.0 {
            pos += 1;
            possq += p * p;
            abs += p;
        } else if p < 0.0 {
            neg += 1;
            negsq += p * p;
            abs -= p;
        }
    }
    let left = (negsq / neg as f64).sqrt();
    let right = (possq / pos as f64).sqrt();
    let gammahat = left / right;
    let total = v.len() as f64;
    let rhat = (abs / total) * (abs / total) / ((negsq + possq) / total);
    let rhatnorm =
        rhat * (gammahat.powi(3) + 1.0) * (gammahat + 1.0) / (gammahat.powi(2) + 1.0).powi(2);
    let mut prevgamma = 0.0;
    let mut prevdiff = 1e10;
    for &(g, r) in &gammas.0 {
        let diff = (r - rhatnorm).abs();
        if diff > prevdiff {
            break;
        }
        prevdiff = diff;
        prevgamma = g;
    }
    Fit {
        left,
        right,
        gamma: prevgamma,
    }
}

/// Each searched g (0.2, then += 0.001 in f64 while under 10, as OpenCV's loop accumulates it)
/// with its ratio, computed once a call for the ten fits.
struct GammaTable(Vec<(f64, f64)>);

impl GammaTable {
    fn new() -> Self {
        let mut t = Vec::with_capacity(9800);
        let mut g = 0.2f64;
        while g < 10.0 {
            let a = gamma_fn(2.0 / g);
            t.push((g, a * a / (gamma_fn(1.0 / g) * gamma_fn(3.0 / g))));
            g += 0.001;
        }
        Self(t)
    }
}

/// The gamma function for x > 0 (the arguments here are 0.1 to 15): Lanczos's approximation,
/// g = 7, nine terms (about 15 digits), Gamma(x) = Gamma(x + 1) / x under 0.5. wasm32 has no
/// `tgamma`.
fn gamma_fn(x: f64) -> f64 {
    const G: f64 = 7.0;
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return gamma_fn(x + 1.0) / x;
    }
    let x = x - 1.0;
    let mut a = C[0];
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    let t = x + G + 0.5;
    (2.0 * core::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

/// The LIVE model, read in place from `brisque-live.bin` (layout: scripts/brisque-weights.py).
struct Model<'a> {
    n: usize,
    gamma: f64,
    rho: f64,
    min: &'a [u8],
    max: &'a [u8],
    alpha: &'a [u8],
    sv: &'a [u8],
}

impl<'a> Model<'a> {
    fn read(b: &'a [u8]) -> Option<Self> {
        let u32_at = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
        let f64_at = |o: usize| Some(f64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?));
        if b.get(..8)? != b"BRISQUE1" || u32_at(12)? as usize != FEATURES {
            return None;
        }
        let n = u32_at(8)? as usize;
        let (gamma, rho) = (f64_at(16)?, f64_at(24)?);
        let mut o = 32;
        let mut take = |len: usize| {
            let s = b.get(o..o + len);
            o += len;
            s
        };
        let min = take(FEATURES * 4)?;
        let max = take(FEATURES * 4)?;
        let alpha = take(n * 8)?;
        let sv = take(n * FEATURES * 4)?;
        (o == b.len()).then_some(Self {
            n,
            gamma,
            rho,
            min,
            max,
            alpha,
            sv,
        })
    }

    /// `quality_utils::scale` to -1..1 in f32, then `SVM::predict` (EPS_SVR, RBF): the kernel's
    /// exponent in f64 stored as f32, its exp in f32, `-rho + sum alpha_i K_i` in f64; clamped to
    /// 0..100.
    fn predict(&self, feats: &[f32; FEATURES]) -> f32 {
        let f32_at =
            |s: &[u8], i: usize| f32::from_le_bytes(s[i * 4..i * 4 + 4].try_into().unwrap());
        let mut x = [0f32; FEATURES];
        for (i, xi) in x.iter_mut().enumerate() {
            let (lo, hi) = (f32_at(self.min, i), f32_at(self.max, i));
            *xi = -1.0 + 2.0 * (feats[i] - lo) / (hi - lo);
        }
        let mut sum = -self.rho;
        for k in 0..self.n {
            let mut s = 0f64;
            for (i, xi) in x.iter().enumerate() {
                let t = (f32_at(self.sv, k * FEATURES + i) - xi) as f64;
                s += t * t;
            }
            let kernel = ((s * -self.gamma) as f32).exp();
            let alpha = f64::from_le_bytes(self.alpha[k * 8..k * 8 + 8].try_into().unwrap());
            sum += alpha * kernel as f64;
        }
        (sum as f32).clamp(0.0, 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gamma_function_matches_known_values() {
        let pi = core::f64::consts::PI;
        for (x, want) in [
            (1.0, 1.0),
            (2.0, 1.0),
            (5.0, 24.0),
            (0.5, pi.sqrt()),
            (0.1, 9.513507698668732),
        ] {
            let got = gamma_fn(x);
            assert!(
                (got / want - 1.0).abs() < 1e-13,
                "Gamma({x}) = {got}, want {want}"
            );
        }
    }

    #[test]
    fn the_model_reads_whole() {
        let m = Model::read(MODEL).expect("brisque-live.bin");
        assert_eq!(m.n, 774);
        assert!((m.gamma - 0.05).abs() < 1e-12);
    }

    #[test]
    fn the_cubic_half_of_an_even_side_takes_opencvs_four_weights() {
        let taps = cubic_taps(8, 4);
        for (d, (sx, w)) in taps.iter().enumerate() {
            assert_eq!(*sx, 2 * d as isize - 1);
            assert_eq!(*w, [-0.09375, 0.59375, 0.59375, -0.09375]);
        }
    }
}
