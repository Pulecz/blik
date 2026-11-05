//! blik's tilt plugin (T-099, D-163 J, DESIGN 14.1): the measure contract. blik copies an RGBA8 frame
//! (an averaged copy, at most 1024 px on its long side: `plugin::TILT_SIDE`) into this module's
//! memory and calls `measure`; the result is two f32 values: the picture's tilt in degrees (positive
//! = its lines run clockwise of level, so it wants a turn counter-clockwise) and a confidence from 0
//! (no dominant lines) to 1. A hint only: blik never straightens a picture.
//!
//! How: the strongest edges (Sobel, the top tenth by strength, none at the frame's own edge) vote
//! for the turn that lines them up.
//! Edges across a near-level line and edges across a near-upright line both count, so a horizon and
//! a wall agree. For each candidate turn every edge point is projected onto the line's normal and
//! binned; lined-up points fall into few bins, so the sum of the squared bins peaks at the turn that
//! fits (a Hough vote with one angle shared by both line families; a point's own square is left out,
//! so only points lining up with others count). The search covers 20 degrees each way, in
//! 0.1 degree steps, then 0.02 degree steps around the best, refined by a parabola.

/// How far either way a tilt is looked for, in degrees: past that a turn is the photographer's.
const SEARCH: f32 = 20.0;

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
/// many it wrote (2: degrees, confidence), or -1 when `cap` is too small.
///
/// # Safety
/// `px` holds `w * h * 4` bytes and `out` room for `cap` f32 values, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn measure(px: *const u8, w: u32, h: u32, out: *mut f32, cap: u32) -> i32 {
    if cap < 2 {
        return -1;
    }
    let px = core::slice::from_raw_parts(px, w as usize * h as usize * 4);
    let (degrees, confidence) = tilt(px, w as usize, h as usize);
    let out = core::slice::from_raw_parts_mut(out, 2);
    out[0] = degrees;
    out[1] = confidence;
    2
}

/// An edge point: where it is and how strong.
struct Point {
    x: f32,
    y: f32,
    weight: f32,
}

fn tilt(px: &[u8], w: usize, h: usize) -> (f32, f32) {
    if w < 32 || h < 32 {
        return (0.0, 0.0);
    }
    let luma: Vec<f32> = px
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
        .collect();
    let at = |x: usize, y: usize| luma[y * w + x];
    // the frame's own edges say nothing about the scene (a black last row, letterboxing, a scan's
    // border): a margin of 1 % of the short side is left out
    let margin = (w.min(h) / 100).max(3);
    let mut grads = Vec::with_capacity((w - 2) * (h - 2));
    for y in margin..h - margin {
        for x in margin..w - margin {
            let gx = at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1)
                - at(x - 1, y - 1)
                - 2.0 * at(x - 1, y)
                - at(x - 1, y + 1);
            let gy = at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1)
                - at(x - 1, y - 1)
                - 2.0 * at(x, y - 1)
                - at(x + 1, y - 1);
            grads.push((x as f32, y as f32, gx, gy));
        }
    }
    // the top tenth by strength, and never the faint ones (noise, JPEG blocks)
    let floor = {
        let mut bins = [0u32; 512];
        for &(_, _, gx, gy) in &grads {
            bins[((gx * gx + gy * gy).sqrt() / 4.0).min(511.0) as usize] += 1;
        }
        let mut left = grads.len() / 10;
        let mut cut = 511;
        while cut > 0 && left > bins[cut] as usize {
            left -= bins[cut] as usize;
            cut -= 1;
        }
        (cut as f32 * 4.0).max(60.0)
    };
    // gradient within 30 degrees of upright: an edge across a near-level line; of level: a near-upright one
    let steep = 3f32.sqrt();
    let (mut level, mut upright) = (Vec::new(), Vec::new());
    for &(x, y, gx, gy) in &grads {
        let weight = (gx * gx + gy * gy).sqrt();
        if weight < floor {
            continue;
        }
        let p = Point { x, y, weight };
        if gy.abs() > gx.abs() * steep {
            level.push(p);
        } else if gx.abs() > gy.abs() * steep {
            upright.push(p);
        }
    }
    if level.len() + upright.len() < 20 {
        return (0.0, 0.0);
    }
    let reach = w + h + 2;
    // f64 sums: the score is a big sum less an almost equal one, and f32 rounding alone made peaks
    let mut bins = vec![0f64; 2 * reach + 2];
    let mut score = |degrees: f32| -> f64 {
        let (s, c) = (degrees as f64).to_radians().sin_cos();
        let mut total = 0.0;
        // each point's own square is left out, so only pairs of points count: at 0 degrees every point
        // lands whole in one bin (the pixel grid), and its own square alone would pull the peak to 0
        let mut alone = 0.0;
        // a level line turned clockwise by `a` keeps y*cos(a) - x*sin(a); an upright one x*cos(a) + y*sin(a)
        for (points, family) in [(&level, 0usize), (&upright, 1)] {
            bins.iter_mut().for_each(|b| *b = 0.0);
            for p in points.iter() {
                let (x, y, weight) = (p.x as f64, p.y as f64, p.weight as f64);
                let rho = if family == 0 {
                    y * c - x * s
                } else {
                    x * c + y * s
                } + reach as f64;
                let i = rho.floor();
                let f = rho - i;
                let i = i as usize;
                bins[i] += weight * (1.0 - f);
                bins[i + 1] += weight * f;
                alone += weight * weight * ((1.0 - f) * (1.0 - f) + f * f);
            }
            total += bins.iter().map(|b| b * b).sum::<f64>();
        }
        total - alone
    };
    // a line across the frame peaks within about 0.2 degrees, so the first pass steps 0.1
    let steps = (2.0 * SEARCH / 0.1).round() as i32;
    let coarse: Vec<(f32, f64)> = (0..=steps)
        .map(|i| {
            let a = -SEARCH + i as f32 * 0.1;
            (a, score(a))
        })
        .collect();
    let (best, peak) = coarse
        .iter()
        .copied()
        .fold((0.0, f64::MIN), |m, s| if s.1 > m.1 { s } else { m });
    let mean = coarse.iter().map(|s| s.1).sum::<f64>() / coarse.len() as f64;
    let fine: Vec<(f32, f64)> = (-10..=10)
        .map(|i| {
            let a = (best + i as f32 * 0.02).clamp(-SEARCH, SEARCH);
            (a, score(a))
        })
        .collect();
    let k = fine
        .iter()
        .enumerate()
        .fold(0, |m, (i, s)| if s.1 > fine[m].1 { i } else { m });
    let mut degrees = fine[k].0;
    if k > 0 && k + 1 < fine.len() {
        let (l, m, r) = (fine[k - 1].1, fine[k].1, fine[k + 1].1);
        let bend = l - 2.0 * m + r;
        if bend < 0.0 {
            degrees += (0.02 * 0.5 * (l - r) / bend) as f32;
        }
    }
    // a peak on the search's edge is lines past it (a diagonal), not a tilt
    let confidence = if peak > 0.0 && best.abs() < SEARCH - 0.25 {
        ((peak - mean) / peak).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    (degrees, confidence)
}
