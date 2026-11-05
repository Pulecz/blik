//! blik's dominant-colours plugin (T-103, D-163 N, DESIGN 14.1): the measure contract. blik copies
//! an RGBA8 frame (at most 512 px on its long side) into this module's memory and calls `measure`;
//! the result is up to five swatches, four f32 values each: red, green, blue (0-255) and the share
//! of the picture's opaque pixels (0-1), the largest share first. Fully transparent pixels are not
//! counted.
//!
//! How: k-means with k = 5 on at most 16384 of the frame's pixels. The seeds come from a coarse
//! colour histogram (16 levels per channel): the fullest cells, each at least `SEPARATION` away
//! from the seeds before it, so the same picture always gives the same swatches and a picture of
//! two colours gives two. Then Lloyd's rounds (each pixel to its nearest centre, each centre to its
//! pixels' mean) until nothing moves or 20 rounds.

/// How many swatches at most.
const K: usize = 5;
/// How many pixels k-means looks at, at most (evenly spread over the frame).
const SAMPLES: usize = 16384;
/// Seeds closer than this (RGB distance, 0-441) are one colour.
const SEPARATION: f32 = 40.0;
/// A cluster under this share of the pixels is no dominant colour.
const MIN_SHARE: f32 = 0.005;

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
/// many it wrote (4 per swatch, at most 20; 0 for a frame with no opaque pixel), or -1 when `cap` is
/// under 20.
///
/// # Safety
/// `px` holds `w * h * 4` bytes and `out` room for `cap` f32 values, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn measure(px: *const u8, w: u32, h: u32, out: *mut f32, cap: u32) -> i32 {
    if cap < 4 * K as u32 {
        return -1;
    }
    let px = core::slice::from_raw_parts(px, w as usize * h as usize * 4);
    let swatches = dominant(px);
    let out = core::slice::from_raw_parts_mut(out, 4 * swatches.len());
    for (o, s) in out.as_chunks_mut::<4>().0.iter_mut().zip(&swatches) {
        *o = *s;
    }
    4 * swatches.len() as i32
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// The swatches as [r, g, b, share], the largest share first.
fn dominant(px: &[u8]) -> Vec<[f32; 4]> {
    let opaque = px.as_chunks::<4>().0.iter().filter(|p| p[3] != 0).count();
    if opaque == 0 {
        return Vec::new();
    }
    let stride = opaque.div_ceil(SAMPLES);
    let samples: Vec<[f32; 3]> = px
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] != 0)
        .step_by(stride)
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect();
    // seeds: the coarse histogram's fullest cells, far enough apart
    let mut count = vec![0u32; 4096];
    let mut sum = vec![[0f32; 3]; 4096];
    for s in &samples {
        let cell = ((s[0] as usize >> 4) << 8) | ((s[1] as usize >> 4) << 4) | (s[2] as usize >> 4);
        count[cell] += 1;
        for (a, v) in sum[cell].iter_mut().zip(s) {
            *a += v;
        }
    }
    let mut cells: Vec<usize> = (0..4096).filter(|&c| count[c] > 0).collect();
    // the fullest first; a tie goes to the lower cell, so the order never depends on the sort
    cells.sort_by(|&a, &b| count[b].cmp(&count[a]).then(a.cmp(&b)));
    let mut centres: Vec<[f32; 3]> = Vec::with_capacity(K);
    for c in cells {
        let n = count[c] as f32;
        let mean = [sum[c][0] / n, sum[c][1] / n, sum[c][2] / n];
        if centres
            .iter()
            .all(|m| dist2(*m, mean) >= SEPARATION * SEPARATION)
        {
            centres.push(mean);
            if centres.len() == K {
                break;
            }
        }
    }
    // Lloyd's rounds
    let mut label = vec![usize::MAX; samples.len()];
    for _ in 0..20 {
        let mut moved = false;
        for (s, l) in samples.iter().zip(label.iter_mut()) {
            let best = (0..centres.len())
                .min_by(|&a, &b| dist2(*s, centres[a]).total_cmp(&dist2(*s, centres[b])))
                .unwrap_or(0);
            if *l != best {
                *l = best;
                moved = true;
            }
        }
        if !moved {
            break;
        }
        let mut acc = vec![([0f32; 3], 0u32); centres.len()];
        for (s, &l) in samples.iter().zip(&label) {
            for (a, v) in acc[l].0.iter_mut().zip(s) {
                *a += v;
            }
            acc[l].1 += 1;
        }
        for (m, (a, n)) in centres.iter_mut().zip(acc) {
            if n > 0 {
                *m = [a[0] / n as f32, a[1] / n as f32, a[2] / n as f32];
            }
        }
    }
    let mut members = vec![0u32; centres.len()];
    for &l in &label {
        members[l] += 1;
    }
    let total = samples.len() as f32;
    let mut swatches: Vec<[f32; 4]> = centres
        .iter()
        .zip(members)
        .map(|(m, n)| [m[0], m[1], m[2], n as f32 / total])
        .filter(|s| s[3] >= MIN_SHARE)
        .collect();
    swatches.sort_by(|a, b| b[3].total_cmp(&a[3]));
    swatches
}
