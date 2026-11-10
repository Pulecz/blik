//! blik's genre plugin (T-094, D-272, DESIGN 14.1): the metadata contract. blik passes a picture's
//! EXIF as `key=value` lines (`FocalLength=` in mm, `ISO=`, `ExposureTime=` as `n/d`, `GPS=1` when
//! the picture has a GPS latitude, `LensModel=`, `Flash=fired`; any of them missing, other keys
//! ignored) and gets one word back, the genre `blik rename`'s `{genre}` names: landscape, portrait,
//! street, macro, wildlife, architecture, night, astro, sports, event or uncategorized.
//!
//! The decision tree is copied from Luminary (../luminer), crates/luminary-core/src/genre.rs at
//! commit 2a259c6 (`classify`, `parse_focal_length`, `parse_shutter_speed`), under
//! GPL-3.0-or-later by the copyright holder's grant (blik D-161; Luminary itself is
//! AGPL-3.0-only). Left out: the genres `classify` never returns (product, abstract, documentary,
//! aerial, self_portrait, food_and_still) and serde. Changed: the flash comes from EXIF's Flash tag
//! (its "fired" bit, which blik reads), where Luminary looks for "Flash" in exiftool's maker-note
//! summary, which blik does not have.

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
/// `out`. Returns how many it wrote (always a word, `uncategorized` when nothing fits), or -1 when
/// `cap` is too small.
///
/// # Safety
/// `inp` holds `n` bytes and `out` room for `cap`, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn metadata(inp: *const u8, n: usize, out: *mut u8, cap: usize) -> i32 {
    let fields = core::slice::from_raw_parts(inp, n);
    let text = classify(&Exif::parse(&String::from_utf8_lossy(fields))).as_str();
    if text.len() > cap {
        return -1;
    }
    core::ptr::copy_nonoverlapping(text.as_ptr(), out, text.len());
    text.len() as i32
}

/// The EXIF fields the tree reads (Luminary's `ExifData`, the ones `classify` uses).
#[derive(Default)]
struct Exif<'a> {
    focal_length: Option<&'a str>,
    iso: Option<u32>,
    shutter_speed: Option<&'a str>,
    has_gps: bool,
    lens_model: Option<&'a str>,
    flash: bool,
}

impl<'a> Exif<'a> {
    fn parse(fields: &'a str) -> Exif<'a> {
        let mut e = Exif::default();
        for l in fields.lines() {
            let Some((key, value)) = l.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "FocalLength" => e.focal_length = Some(value),
                "ISO" => e.iso = value.parse().ok(),
                "ExposureTime" => e.shutter_speed = Some(value),
                "GPS" => e.has_gps = value == "1",
                "LensModel" => e.lens_model = Some(value),
                "Flash" => e.flash = value == "fired",
                _ => {}
            }
        }
        e
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Genre {
    Landscape,
    Portrait,
    Street,
    Macro,
    Wildlife,
    Architecture,
    Night,
    Astro,
    Sports,
    Event,
    Uncategorized,
}

impl Genre {
    fn as_str(self) -> &'static str {
        match self {
            Genre::Landscape => "landscape",
            Genre::Portrait => "portrait",
            Genre::Street => "street",
            Genre::Macro => "macro",
            Genre::Wildlife => "wildlife",
            Genre::Architecture => "architecture",
            Genre::Night => "night",
            Genre::Astro => "astro",
            Genre::Sports => "sports",
            Genre::Event => "event",
            Genre::Uncategorized => "uncategorized",
        }
    }
}

/// Luminary's decision tree, in its order: the first rule that fits names the genre.
fn classify(exif: &Exif) -> Genre {
    let focal = parse_focal_length(exif.focal_length);
    let iso = exif.iso.unwrap_or(0) as f64;
    let shutter = parse_shutter_speed(exif.shutter_speed);
    // Astro: very long exposure + high ISO
    if shutter > 10.0 && iso >= 1600.0 {
        return Genre::Astro;
    }
    // Night: high ISO + slower shutter
    if iso >= 3200.0 && shutter >= 0.5 {
        return Genre::Night;
    }
    // Macro: the lens says so
    if let Some(lens) = exif.lens_model {
        let lens = lens.to_lowercase();
        if lens.contains("macro") || lens.contains("mikro") {
            return Genre::Macro;
        }
    }
    // Event: flash fired + moderate focal length
    if exif.flash && focal > 0.0 && focal <= 85.0 {
        return Genre::Event;
    }
    // Portrait: 85 to 200 mm
    if (85.0..=200.0).contains(&focal) {
        return Genre::Portrait;
    }
    // Wildlife: past 200 mm
    if focal > 200.0 {
        return Genre::Wildlife;
    }
    // Landscape: wide angle, 28 mm or less, without flash
    if focal > 0.0 && focal <= 28.0 && !exif.flash {
        return Genre::Landscape;
    }
    // Street: 35 to 50 mm with GPS
    if (35.0..=50.0).contains(&focal) && exif.has_gps {
        return Genre::Street;
    }
    // Architecture: moderate wide (20 to 35 mm) with GPS
    if focal > 20.0 && focal < 35.0 && exif.has_gps {
        return Genre::Architecture;
    }
    // Sports: fast shutter + moderate tele
    if shutter > 0.0 && shutter < 0.004 && focal >= 70.0 {
        return Genre::Sports;
    }
    Genre::Uncategorized
}

/// "50", "50 mm", "85.0mm" -> 50.0, 85.0; anything else 0.
fn parse_focal_length(s: Option<&str>) -> f64 {
    s.and_then(|v| {
        v.replace("mm", "")
            .replace("MM", "")
            .trim()
            .parse::<f64>()
            .ok()
    })
    .unwrap_or(0.0)
}

/// "1/250" -> 0.004, "2" -> 2.0 (seconds); anything else 0.
fn parse_shutter_speed(s: Option<&str>) -> f64 {
    let s = s.unwrap_or("");
    let cleaned = s.replace(" s", "").replace('s', "").trim().to_string();
    if let Some((num, den)) = cleaned.split_once('/') {
        let n: f64 = num.trim().parse().unwrap_or(1.0);
        let d: f64 = den.trim().parse().unwrap_or(1.0);
        if d > 0.0 {
            return n / d;
        }
    }
    cleaned.parse().unwrap_or(0.0)
}
