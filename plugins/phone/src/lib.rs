//! blik's phone-processing plugin (T-095, D-160, DESIGN 14.1): the metadata contract. blik passes
//! the picture's EXIF as `key=value` lines (`Make=`, `Model=`, `Software=`, any of them missing,
//! other keys ignored) and gets one line back, "phone processing: Google (HDR+ multi-frame merge)",
//! when the picture came out of a phone's computational pipeline, else nothing.
//!
//! The detection is copied from Luminary (../luminer), crates/luminary-core/src/comp_photo.rs at
//! commit b36c2c1 (`detect` and its vendor rules), under GPL-3.0-or-later by the copyright
//! holder's grant (blik D-161; Luminary itself is AGPL-3.0-only). Left out: the attribution lists
//! and the JSON (blik shows neither). Changed: a Sony camera (Alpha, RX, ZV, ...) is not a phone;
//! Luminary counts every Sony make as one (told to Luminary by handoff).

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
/// `out`. Returns how many it wrote (0 = not a phone, or no EXIF to tell), or -1 when `cap` is too
/// small.
///
/// # Safety
/// `inp` holds `n` bytes and `out` room for `cap`, both from `alloc`.
#[no_mangle]
pub unsafe extern "C" fn metadata(inp: *const u8, n: usize, out: *mut u8, cap: usize) -> i32 {
    let fields = core::slice::from_raw_parts(inp, n);
    let text = line(&String::from_utf8_lossy(fields));
    if text.len() > cap {
        return -1;
    }
    core::ptr::copy_nonoverlapping(text.as_ptr(), out, text.len());
    text.len() as i32
}

/// The overlay line for these EXIF lines: the vendor and its signature method, or empty.
fn line(fields: &str) -> String {
    let (mut make, mut model, mut software) = ("", "", "");
    for l in fields.lines() {
        let Some((key, value)) = l.split_once('=') else {
            continue;
        };
        match key.trim() {
            "Make" => make = value.trim(),
            "Model" => model = value.trim(),
            "Software" => software = value.trim(),
            _ => {}
        }
    }
    let r = detect(make, model, software);
    let Some(vendor) = r.vendor else {
        return String::new();
    };
    let name = match vendor {
        // a generic phone is named by its make, at most 40 characters of it
        Vendor::GenericPhone if !make.is_empty() => make.chars().take(40).collect(),
        v => v.as_str().to_string(),
    };
    // the method that tells this pipeline apart, in this order; the shared ones (noise
    // reduction, tone mapping, "... image processing") say nothing a reader can use
    const SIGNATURES: &[&str] = &[
        "ProRAW: demosaiced, not true raw",
        "HDR+ multi-frame merge",
        "Scene Optimizer AI",
        "Nightscape multi-frame merge",
        "Smart HDR / Deep Fusion",
        "Multi-frame noise reduction",
    ];
    match SIGNATURES.iter().find(|s| r.methods.contains(s)) {
        Some(m) => format!("phone processing: {name} ({m})"),
        None => format!("phone processing: {name}"),
    }
}

/// What `detect` found (Luminary's `CompPhotoResult` without the attribution).
struct Found {
    vendor: Option<Vendor>,
    methods: Vec<&'static str>,
}

/// Known computational photography vendors / pipelines.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Vendor {
    /// Google HDR+, Night Sight, ... (Pixel phones)
    Google,
    /// Apple Deep Fusion, Smart HDR, Night Mode (iPhone)
    Apple,
    /// Samsung Scene Optimizer, Night Mode (Galaxy)
    Samsung,
    /// OnePlus Nightscape, ...
    OnePlus,
    /// Generic phone camera processing
    GenericPhone,
}

impl Vendor {
    fn as_str(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Apple => "Apple",
            Self::Samsung => "Samsung",
            Self::OnePlus => "OnePlus",
            Self::GenericPhone => "Generic Phone",
        }
    }
}

/// Detect computational photography from the EXIF Software tag and Make / Model.
fn detect(make: &str, model: &str, software: &str) -> Found {
    if let Some(r) = detect_google(software, make, model) {
        return r;
    }
    if let Some(r) = detect_apple(make, model, software) {
        return r;
    }
    if let Some(r) = detect_samsung(make, model, software) {
        return r;
    }
    if let Some(r) = detect_oneplus(make, model, software) {
        return r;
    }
    if is_likely_phone(make, model) {
        return Found {
            vendor: Some(Vendor::GenericPhone),
            methods: vec!["Unknown phone processing"],
        };
    }
    // not computational: a traditional camera
    Found {
        vendor: None,
        methods: vec![],
    }
}

/// Google Pixel: the Software tag says "HDR+ 1.0.xxxxxxxxx" for HDR+ (Night Sight uses the same
/// pipeline, so the two cannot be told apart from it).
fn detect_google(software: &str, make: &str, model: &str) -> Option<Found> {
    let is_google = make.contains("Google") || model.contains("Pixel");
    if software.contains("HDR+") {
        return Some(Found {
            vendor: Some(Vendor::Google),
            methods: vec!["HDR+ multi-frame merge", "Noise reduction", "Tone mapping"],
        });
    }
    if is_google {
        // a Google camera without the HDR+ tag: a DNG is close to raw, not computational
        if software.contains("DNG") || software.is_empty() {
            return None;
        }
        return Some(Found {
            vendor: Some(Vendor::Google),
            methods: vec!["Google camera processing"],
        });
    }
    None
}

/// Apple: Make "Apple" or an iPhone / iPad model; every modern iPhone (6s on) processes
/// computationally. The MakerNote (HDRImageType, ImageCaptureType) is not read.
fn detect_apple(make: &str, model: &str, software: &str) -> Option<Found> {
    let is_apple = make.contains("Apple") || model.contains("iPhone") || model.contains("iPad");
    if !is_apple {
        return None;
    }
    let mut methods = vec![
        "Smart HDR / Deep Fusion",
        "Neural Engine processing",
        "Noise reduction",
    ];
    if software.contains("ProRAW") || software.contains("DNG") {
        methods.push("ProRAW: demosaiced, not true raw");
    }
    Some(Found {
        vendor: Some(Vendor::Apple),
        methods,
    })
}

/// Samsung Galaxy: Scene Optimizer and Night Mode are hard to see in EXIF alone (the SEFT trailer
/// holds the real data and is not read).
fn detect_samsung(make: &str, model: &str, software: &str) -> Option<Found> {
    let is_samsung = make.contains("SAMSUNG") || make.contains("Samsung") || model.contains("SM-");
    if !is_samsung {
        return None;
    }
    let mut methods = vec!["Samsung image processing"];
    if software.contains("Scene Optimizer") || software.contains("SceneOptimizer") {
        methods.push("Scene Optimizer AI");
    }
    methods.push("Multi-frame noise reduction");
    Some(Found {
        vendor: Some(Vendor::Samsung),
        methods,
    })
}

/// OnePlus.
fn detect_oneplus(make: &str, model: &str, software: &str) -> Option<Found> {
    let is_oneplus =
        make.contains("OnePlus") || model.contains("OnePlus") || model.contains("IN20");
    if !is_oneplus {
        return None;
    }
    let mut methods = vec!["OnePlus image processing"];
    if software.contains("Nightscape") || software.contains("Night") {
        methods.push("Nightscape multi-frame merge");
    }
    Some(Found {
        vendor: Some(Vendor::OnePlus),
        methods,
    })
}

/// A phone by its Make / Model.
fn is_likely_phone(make: &str, model: &str) -> bool {
    let phone_makes = [
        "Xiaomi", "HUAWEI", "Oppo", "vivo", "Motorola", "Nokia", "Sony", "LG", "HTC", "ZTE",
        "Realme", "Nothing",
    ];
    let make_upper = make.to_uppercase();
    let model_upper = model.to_uppercase();
    // blik's change: Sony's cameras (ILCE / ILCA Alpha, DSC Cyber-shot and RX, NEX, SLT, DSLR,
    // ILME cinema, ZV vlog, HDR Handycam and action cams, ILX-LR1) share the make with its Xperia
    // phones. HDR- and ILX- are in exiftool 13.55's Sony tables (T-205); FDR-, MVC- and UMC- are
    // not, so they are left out until a public source shows them as EXIF Model strings.
    let sony_camera = make_upper.contains("SONY")
        && [
            "ILCE", "ILCA", "DSC-", "NEX-", "SLT-", "DSLR-", "ILME", "ZV-", "HDR-", "ILX-",
        ]
        .iter()
        .any(|p| model_upper.starts_with(p));
    if sony_camera {
        return false;
    }
    phone_makes
        .iter()
        .any(|m| make_upper.contains(&m.to_uppercase()))
        || model_upper.contains("PHONE")
        || model_upper.contains("ANDROID")
}
