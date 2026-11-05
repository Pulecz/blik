//! blik's screenshot-or-photo plugin (T-102, D-163 M, DESIGN 14.1): the measure contract. blik
//! copies an RGBA8 frame (at most 512 px on its long side) into this module's memory and calls
//! `measure`; the result is two f32 values, both 0 to 1:
//! - flat: the share of pixels equal to their right and lower neighbours, exactly. A screen is
//!   mostly flat fills (backgrounds, bars, panels); a camera's sensor noise leaves almost no two
//!   neighbours equal (the CC0 camera photos: at most 0.11; drawn screens 0.84, the same saved as
//!   JPEG 0.53 to 0.67). A dark photo saved small as JPEG can reach 0.39: its blacks merge;
//! - edges: the share of neighbour pairs across a row whose luma steps by more than 48, the sharp
//!   strokes of text and borders. Screens full of text 0.08 to 0.09; the dark photo 0.0001.
//!
//! blik decides (journal 0213, `plugin::Screen`): flat times edges past a bar, so a screenshot
//! needs both, and no camera EXIF (a camera's EXIF means a photo whatever the pixels say); the
//! plugin only measures. A ratio of the edges that sit next
//! to unchanged pixels (glyph strokes on a flat fill) was tried and dropped: JPEG's ringing pulls
//! it under the photos' own values.

/// A step in luma (0-255) bigger than this is a sharp edge.
const STRONG: i32 = 48;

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
/// many it wrote (2: flat, edges), or -1 when `cap` is too small.
///
/// # Safety
/// `px` holds `w * h * 4` bytes and `out` room for `cap` f32 values, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn measure(px: *const u8, w: u32, h: u32, out: *mut f32, cap: u32) -> i32 {
    if cap < 2 {
        return -1;
    }
    let px = core::slice::from_raw_parts(px, w as usize * h as usize * 4);
    let (flat, edges) = stats(px, w as usize, h as usize);
    let out = core::slice::from_raw_parts_mut(out, 2);
    out[0] = flat;
    out[1] = edges;
    2
}

fn stats(px: &[u8], w: usize, h: usize) -> (f32, f32) {
    if w < 3 || h < 2 {
        return (0.0, 0.0);
    }
    let pixel = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    };
    let mut flat = 0usize;
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let p = pixel(x, y);
            if p == pixel(x + 1, y) && p == pixel(x, y + 1) {
                flat += 1;
            }
        }
    }
    let luma: Vec<i32> = px
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| (p[0] as i32 * 299 + p[1] as i32 * 587 + p[2] as i32 * 114) / 1000)
        .collect();
    let edges = luma
        .chunks_exact(w)
        .flat_map(|row| row.windows(2))
        .filter(|p| (p[1] - p[0]).abs() > STRONG)
        .count();
    (
        flat as f32 / ((w - 1) * (h - 1)) as f32,
        edges as f32 / ((w - 1) * h) as f32,
    )
}
