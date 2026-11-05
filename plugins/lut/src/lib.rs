//! blik's LUT preview plugin (T-093, D-160 D, D-221, DESIGN 14.1): the pixel contract. blik copies
//! the shown frame (RGBA8) into this module's memory and calls `pixel`; the plugin reads the 3D LUT
//! blik parsed from a `.cube` file through the `data_get` import (block "lut": little-endian f32s,
//! the size, the domain's min r g b and max r g b, then size^3 entries of r g b, red fastest), and
//! puts every pixel through it in place, by trilinear interpolation between the eight grid points
//! around its colour. Alpha is kept. A preview only: blik never saves the result.

#[link(wasm_import_module = "blik")]
extern "C" {
    /// The named byte block blik handed this call: its full size, copied to `ptr` only when it
    /// fits `cap`; -1 when there is none (D-221).
    fn data_get(name: *const u8, len: usize, ptr: *mut u8, cap: usize) -> i32;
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

/// The block "lut" as f32s, or None when blik gave none or it is malformed.
fn lut_block() -> Option<Vec<f32>> {
    let name = b"lut";
    // SAFETY: a null pointer with cap 0 asks only for the size
    let n = unsafe { data_get(name.as_ptr(), name.len(), core::ptr::null_mut(), 0) };
    let n = usize::try_from(n)
        .ok()
        .filter(|n| n.is_multiple_of(4) && *n >= 4 * 7)?;
    let mut bytes = vec![0u8; n];
    // SAFETY: `bytes` has room for `n` bytes
    let got = unsafe { data_get(name.as_ptr(), name.len(), bytes.as_mut_ptr(), n) };
    if usize::try_from(got).ok()? != n {
        return None;
    }
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect(),
    )
}

/// The pixel contract: `w` x `h` RGBA8 at `px`, changed in place. Returns 0, or -1 when blik gave
/// no usable LUT.
///
/// # Safety
/// `px` holds `w * h * 4` bytes from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn pixel(px: *mut u8, w: u32, h: u32) -> i32 {
    let Some(block) = lut_block() else {
        return -1;
    };
    let size = block[0] as usize;
    let (lo, hi) = (
        [block[1], block[2], block[3]],
        [block[4], block[5], block[6]],
    );
    let table = &block[7..];
    if size < 2 || table.len() != size * size * size * 3 {
        return -1;
    }
    let px = core::slice::from_raw_parts_mut(px, w as usize * h as usize * 4);
    let top = (size - 1) as f32;
    let at = |r: usize, g: usize, b: usize| {
        let i = ((b * size + g) * size + r) * 3;
        [table[i], table[i + 1], table[i + 2]]
    };
    for p in px.as_chunks_mut::<4>().0 {
        // the colour's place in the grid, per channel: the lower point and the way to the next
        let t: [f32; 3] = core::array::from_fn(|k| {
            ((p[k] as f32 / 255.0 - lo[k]) / (hi[k] - lo[k])).clamp(0.0, 1.0) * top
        });
        let i: [usize; 3] = core::array::from_fn(|k| (t[k] as usize).min(size - 2));
        let f: [f32; 3] = core::array::from_fn(|k| t[k] - i[k] as f32);
        let lerp = |a: [f32; 3], b: [f32; 3], f: f32| -> [f32; 3] {
            core::array::from_fn(|k| a[k] + (b[k] - a[k]) * f)
        };
        let [r, g, b] = i;
        let c00 = lerp(at(r, g, b), at(r + 1, g, b), f[0]);
        let c10 = lerp(at(r, g + 1, b), at(r + 1, g + 1, b), f[0]);
        let c01 = lerp(at(r, g, b + 1), at(r + 1, g, b + 1), f[0]);
        let c11 = lerp(at(r, g + 1, b + 1), at(r + 1, g + 1, b + 1), f[0]);
        let c = lerp(lerp(c00, c10, f[1]), lerp(c01, c11, f[1]), f[2]);
        for (out, v) in p.iter_mut().zip(c) {
            *out = (v * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    0
}
