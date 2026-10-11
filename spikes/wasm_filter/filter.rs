// The pixel filter both sides run: a 5-tap separable blur ([1 4 6 4 1] / 16) on RGBA, edges clamped.
// Shared source: the host compiles it natively, the plugin to wasm32 (spike S19).

pub fn blur(px: &mut [u8], tmp: &mut [u8], w: usize, h: usize) {
    const K: [u32; 5] = [1, 4, 6, 4, 1];
    let at = |x: isize, max: usize| x.clamp(0, max as isize - 1) as usize;
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let mut s = 0u32;
                for (i, k) in K.iter().enumerate() {
                    let xx = at(x as isize + i as isize - 2, w);
                    s += k * px[(y * w + xx) * 4 + c] as u32;
                }
                tmp[(y * w + x) * 4 + c] = ((s + 8) >> 4) as u8;
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let mut s = 0u32;
                for (i, k) in K.iter().enumerate() {
                    let yy = at(y as isize + i as isize - 2, h);
                    s += k * tmp[(yy * w + x) * 4 + c] as u32;
                }
                px[(y * w + x) * 4 + c] = ((s + 8) >> 4) as u8;
            }
        }
    }
}
