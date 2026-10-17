//! blik's shake-risk plugin (T-100, D-163 K, DESIGN 14.1): the metadata contract. blik passes the
//! picture's EXIF as `key=value` lines - `ExposureTime=n/d`, `FocalLengthIn35mmFilm=mm`,
//! `FocalLength=mm`, any of them missing - and gets one line back: "shake risk: 1/30 s at 50 mm"
//! when the shutter was slower than 1 / focal length (the hand-held rule, on the 35 mm equivalent),
//! else nothing. Without the 35 mm field it uses the lens's own focal length and says so.

/// Room for `len` bytes in this module's memory, for blik to write into. Never freed: every call gets
/// a fresh instance (DESIGN 14.1), so the memory goes with it.
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    core::mem::forget(v);
    p
}

/// The metadata contract: `n` bytes of `key=value` lines at `inp`, up to `cap` bytes of UTF-8 at
/// `out`. Returns how many it wrote (0 = no risk, or not enough EXIF to tell), or -1 when `cap` is
/// too small.
///
/// # Safety
/// `inp` holds `n` bytes and `out` room for `cap`, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn metadata(inp: *const u8, n: usize, out: *mut u8, cap: usize) -> i32 {
    let fields = core::slice::from_raw_parts(inp, n);
    let text = verdict(&String::from_utf8_lossy(fields));
    if text.len() > cap {
        return -1;
    }
    core::ptr::copy_nonoverlapping(text.as_ptr(), out, text.len());
    text.len() as i32
}

fn verdict(fields: &str) -> String {
    let (mut exposure, mut f35, mut focal) = (None, None, None);
    for line in fields.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "ExposureTime" => exposure = rational(value),
            "FocalLengthIn35mmFilm" => f35 = positive(value),
            "FocalLength" => focal = positive(value),
            _ => {}
        }
    }
    let Some((num, den)) = exposure else {
        return String::new();
    };
    let (f, note) = match (f35, focal) {
        (Some(f), _) => (f, ""),
        (None, Some(f)) => (f, " (no 35 mm focal length)"),
        (None, None) => return String::new(),
    };
    // slower than 1 / f: num / den > 1 / f, i.e. num * f > den (a hair of slack for a decimal focal)
    if num * f <= den * (1.0 + 1e-9) {
        return String::new();
    }
    format!("shake risk: {} s at {} mm{note}", shutter(num, den), mm(f))
}

/// `n/d` (EXIF's rational) or a decimal, as (numerator, denominator); None unless both are positive.
fn rational(v: &str) -> Option<(f64, f64)> {
    let (n, d) = match v.split_once('/') {
        Some((n, d)) => (n.trim().parse().ok()?, d.trim().parse().ok()?),
        None => (v.trim().parse().ok()?, 1.0),
    };
    (n > 0.0 && d > 0.0).then_some((n, d))
}

fn positive(v: &str) -> Option<f64> {
    v.trim().parse::<f64>().ok().filter(|x| *x > 0.0)
}

/// The shutter the way a camera shows it: 1/30 below a second, 2 or 2.5 from one second up.
fn shutter(num: f64, den: f64) -> String {
    let t = num / den;
    if t >= 1.0 {
        trim(t)
    } else {
        format!("1/{}", (den / num).round())
    }
}

fn mm(f: f64) -> String {
    trim(f)
}

fn trim(x: f64) -> String {
    if x.fract() == 0.0 {
        format!("{x:.0}")
    } else {
        format!("{x:.1}")
    }
}
