//! blik's histogram plugin (T-098, DESIGN 14.1): the measure contract. blik copies an RGBA8 frame
//! (at most 512 px on its long side) into this module's memory at the address `alloc` returns, then
//! calls `measure`; the result is 768 f32 values: 256 red counts, 256 green, 256 blue. Fully
//! transparent pixels are not counted.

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
/// many it wrote (768), or -1 when `cap` is too small.
///
/// # Safety
/// `px` holds `w * h * 4` bytes and `out` room for `cap` f32 values, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn measure(px: *const u8, w: u32, h: u32, out: *mut f32, cap: u32) -> i32 {
    if cap < 768 {
        return -1;
    }
    let px = core::slice::from_raw_parts(px, w as usize * h as usize * 4);
    let mut bins = [0u32; 768];
    // `px` is whole pixels, so nothing is left over
    for p in px.as_chunks::<4>().0 {
        if p[3] == 0 {
            continue;
        }
        bins[p[0] as usize] += 1;
        bins[256 + p[1] as usize] += 1;
        bins[512 + p[2] as usize] += 1;
    }
    let out = core::slice::from_raw_parts_mut(out, 768);
    for (o, b) in out.iter_mut().zip(bins) {
        *o = b as f32;
    }
    768
}
