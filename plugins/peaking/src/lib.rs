//! blik's focus peaking and clipping plugin (T-092, D-160 B, DESIGN 14.1): the pixel contract. blik
//! copies the shown frame (RGBA8) into this module's memory and calls `pixel`; the plugin marks, in
//! place:
//! - blown highlights (the brightest channel at `blown` or above, default 253) in red,
//! - crushed shadows (the brightest channel at `crushed` or below, default 2) in blue,
//! - in-focus edges in green: where the 3 x 3 Laplacian of the luma is at least `threshold`
//!   (default 40). A blurred edge keeps much of its slope but little of its curvature (a step
//!   blurred by a Gaussian of 2 pixels keeps about 1/18 of the sharp step's Laplacian but 1/5 of
//!   its slope), so the Laplacian tells a sharp edge from a soft one of the same contrast.
//!
//! Clipping wins over peaking. Alpha is kept. A preview only: blik never saves the result.

#[link(wasm_import_module = "blik")]
extern "C" {
    /// The named parameter's value, NaN when blik gave none (DESIGN 14.1).
    fn params_get(name: *const u8, len: usize) -> f64;
}

/// Room for `len` bytes in this module's memory, for blik to write into. Never freed: every call gets
/// a fresh instance (DESIGN 14.1), so the memory goes with it.
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    core::mem::forget(v);
    p
}

/// The parameter `name` in `lo..=hi`, else `default`.
fn param(name: &[u8], default: i32, lo: i32, hi: i32) -> i32 {
    // SAFETY: `name` is a valid byte slice for the call
    let v = unsafe { params_get(name.as_ptr(), name.len()) };
    if v.is_finite() && v >= lo as f64 && v <= hi as f64 {
        v as i32
    } else {
        default
    }
}

const PEAK: [u8; 3] = [0, 255, 0];
const BLOWN: [u8; 3] = [255, 0, 0];
const CRUSHED: [u8; 3] = [0, 64, 255];

/// The pixel contract: `w` x `h` RGBA8 at `px`, marked in place. Returns 0.
///
/// # Safety
/// `px` holds `w * h * 4` bytes from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn pixel(px: *mut u8, w: u32, h: u32) -> i32 {
    let threshold = param(b"threshold", 40, 1, 1020);
    let blown = param(b"blown", 253, 1, 255) as u8;
    let crushed = param(b"crushed", 2, 0, 254) as u8;
    let (w, h) = (w as usize, h as usize);
    let px = core::slice::from_raw_parts_mut(px, w * h * 4);
    // luma first (Rec. 601 weights, in 1/256), so the marks below never feed the next pixel's edge
    let luma: Vec<u8> = px
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| ((77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32) >> 8) as u8)
        .collect();
    let l = |i: usize| luma[i] as i32;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let p = &mut px[i * 4..i * 4 + 3];
            let top = p[0].max(p[1]).max(p[2]);
            if top >= blown {
                p.copy_from_slice(&BLOWN);
                continue;
            }
            if top <= crushed {
                p.copy_from_slice(&CRUSHED);
                continue;
            }
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                continue;
            }
            let lap = 4 * l(i) - l(i - 1) - l(i + 1) - l(i - w) - l(i + w);
            if lap.abs() >= threshold {
                p.copy_from_slice(&PEAK);
            }
        }
    }
    0
}
