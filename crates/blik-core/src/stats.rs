//! `blik stats` (D-076): what is in a folder, from headers and EXIF only - no picture is decoded.
//! The output is aggregates only: no file names, so it can be pasted anywhere.

use crate::decode::DecodeError;
use std::collections::BTreeMap;
use std::io::{BufReader, Read};
use std::path::Path;

use crate::check::Kind;
use crate::organize::CaptureDate;

/// What one file's header and EXIF say.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Facts {
    pub kind: Option<Kind>,
    pub bytes: u64,
    pub dims: Option<(u32, u32)>,
    pub date: Option<CaptureDate>,
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub iso: Option<u32>,
    /// Millimetres.
    pub focal: Option<f64>,
    /// The f-number.
    pub aperture: Option<f64>,
    /// The exposure time as EXIF gives it (numerator, denominator), T-106.
    pub exposure: Option<(u32, u32)>,
    /// The 35 mm equivalent focal length, T-106.
    pub focal35: Option<u32>,
}

/// Read a file's facts: its first bytes for the format, the header for the size, EXIF for the rest. A reader that crashes
/// on the file is this file's error (T-583).
pub fn facts(path: &Path) -> Result<Facts, String> {
    let read = || read_facts(path).map_err(DecodeError::Io);
    crate::decode::guarded(read).map_err(|e| match e {
        DecodeError::Io(why) | DecodeError::Format(why) => why,
    })
}

fn read_facts(path: &Path) -> Result<Facts, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let mut head = Vec::with_capacity(512);
    crate::os::open_file(path)
        .and_then(|f| f.take(512).read_to_end(&mut head))
        .map_err(|e| e.to_string())?;
    #[cfg(test)]
    crate::decode::planted(&head);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let kind = crate::check::sniff(ext.as_deref(), &head);
    let dims = match kind {
        None | Some(Kind::Svg) => None,
        Some(Kind::Heif) => heif_dims(path),
        Some(_) => crate::os::open_file(path)
            .and_then(|f| image::ImageReader::new(BufReader::new(f)).with_guessed_format())
            .ok()
            .and_then(|r| r.into_dimensions().ok()),
    };
    let mut f = Facts {
        kind,
        bytes: meta.len(),
        dims,
        ..Facts::default()
    };
    if let Some(e) = crate::exif::of_file(path) {
        f.date = crate::organize::capture_date_of(&e);
        let make = text(&e, exif::Tag::Make);
        let model = text(&e, exif::Tag::Model);
        f.camera = match (make, model) {
            (Some(make), Some(model)) if model.starts_with(&make) => Some(model),
            (Some(make), Some(model)) => Some(format!("{make} {model}")),
            (make, model) => make.or(model),
        };
        f.lens = text(&e, exif::Tag::LensModel);
        f.iso = e
            .get_field(exif::Tag::PhotographicSensitivity, exif::In::PRIMARY)
            .and_then(|v| v.value.get_uint(0));
        f.focal = rational(&e, exif::Tag::FocalLength);
        f.aperture = rational(&e, exif::Tag::FNumber);
        f.exposure = match e
            .get_field(exif::Tag::ExposureTime, exif::In::PRIMARY)
            .map(|f| &f.value)
        {
            Some(exif::Value::Rational(v)) => v
                .first()
                .filter(|r| r.denom != 0 && r.num != 0)
                .map(|r| (r.num, r.denom)),
            _ => None,
        };
        f.focal35 = e
            .get_field(exif::Tag::FocalLengthIn35mmFilm, exif::In::PRIMARY)
            .and_then(|f| f.value.get_uint(0))
            .filter(|mm| *mm > 0);
    }
    Ok(f)
}

/// A picture's EXIF for the metadata plugins: `Make=`, `Model=`, `Software=` (the phone plugin,
/// T-095), `ExposureTime=n/d`, `FocalLengthIn35mmFilm=mm` and `FocalLength=mm` (shake risk, T-100)
/// lines, each only when the file has it. A text value is cut at its first line break, so it can
/// never pose as another line.
pub fn exif_fields(path: &Path) -> String {
    let Some(e) = crate::exif::of_file(path) else {
        return String::new();
    };
    let mut lines = Vec::new();
    for (key, tag) in [
        ("Make", exif::Tag::Make),
        ("Model", exif::Tag::Model),
        ("Software", exif::Tag::Software),
    ] {
        if let Some(v) = text(&e, tag) {
            let v = v.lines().next().unwrap_or_default().trim();
            if !v.is_empty() {
                lines.push(format!("{key}={v}"));
            }
        }
    }
    if let Some(exif::Value::Rational(v)) = e
        .get_field(exif::Tag::ExposureTime, exif::In::PRIMARY)
        .map(|f| &f.value)
    {
        if let Some(r) = v.first() {
            lines.push(format!("ExposureTime={}/{}", r.num, r.denom));
        }
    }
    if let Some(mm) = e
        .get_field(exif::Tag::FocalLengthIn35mmFilm, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
    {
        lines.push(format!("FocalLengthIn35mmFilm={mm}"));
    }
    if let Some(mm) = rational(&e, exif::Tag::FocalLength) {
        lines.push(format!("FocalLength={mm}"));
    }
    lines.join("\n")
}

/// The genre plugin's EXIF lines (T-094, D-272): `FocalLength` (mm), `ISO`, `ExposureTime` (`n/d`),
/// `GPS=1` when there is a GPS latitude, `LensModel` (its first line), `Flash=fired` when the Flash
/// tag's fired bit is set; a field the picture lacks is left out.
pub fn genre_fields(e: &exif::Exif) -> String {
    let mut lines = Vec::new();
    if let Some(mm) = rational(e, exif::Tag::FocalLength) {
        lines.push(format!("FocalLength={mm}"));
    }
    if let Some(iso) = e
        .get_field(exif::Tag::PhotographicSensitivity, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
    {
        lines.push(format!("ISO={iso}"));
    }
    if let Some(exif::Value::Rational(v)) = e
        .get_field(exif::Tag::ExposureTime, exif::In::PRIMARY)
        .map(|f| &f.value)
    {
        if let Some(r) = v.first().filter(|r| r.denom != 0) {
            lines.push(format!("ExposureTime={}/{}", r.num, r.denom));
        }
    }
    if e.get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY)
        .is_some()
    {
        lines.push("GPS=1".to_string());
    }
    if let Some(lens) = text(e, exif::Tag::LensModel) {
        lines.push(format!(
            "LensModel={}",
            lens.lines().next().unwrap_or_default().trim()
        ));
    }
    if e.get_field(exif::Tag::Flash, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .is_some_and(|v| v & 1 == 1)
    {
        lines.push("Flash=fired".to_string());
    }
    lines.join("\n")
}

/// Whether `exif_fields` lines carry a camera's EXIF: a Make, a Model, an exposure or a focal
/// length (T-102: a screenshot tool writes at most a Software line).
pub fn camera_exif(fields: &str) -> bool {
    fields.lines().any(|l| {
        let key = l.split_once('=').map_or("", |(k, _)| k);
        matches!(
            key,
            "Make" | "Model" | "ExposureTime" | "FocalLength" | "FocalLengthIn35mmFilm"
        )
    })
}

/// The `i` panel's line for an EXIF field (T-106, D-282): `camera` "Panasonic DMC-FZ1000", `lens`,
/// `exposure` "1/250 s" or "2.5 s", `aperture` "f/2.8", `iso` "ISO 200", `focal` "35 mm" (with
/// "(52 mm in 35 mm)" when the file has a different equivalent), `taken` "taken 2026-10-07
/// 14:32:05". `None` for a field the file has no value for, or that is not an EXIF field.
pub fn info_line(field: crate::InfoField, f: &Facts) -> Option<String> {
    use crate::InfoField as F;
    let num = |x: f64| {
        let t = format!("{x:.1}");
        t.strip_suffix(".0").map_or(t.clone(), str::to_string)
    };
    match field {
        F::Camera => f.camera.clone(),
        F::Lens => f.lens.clone(),
        F::Exposure => f.exposure.map(|(n, d)| {
            let secs = f64::from(n) / f64::from(d);
            if secs >= 0.3 {
                format!("{} s", num(secs))
            } else {
                format!("1/{} s", (1.0 / secs).round())
            }
        }),
        F::Aperture => f.aperture.map(|a| format!("f/{}", num(a))),
        F::Iso => f.iso.map(|i| format!("ISO {i}")),
        F::Focal => f.focal.map(|mm| {
            let eq = f
                .focal35
                .filter(|e| (f64::from(*e) - mm).abs() >= 1.0)
                .map_or(String::new(), |e| format!(" ({e} mm in 35 mm)"));
            format!("{} mm{eq}", num(mm))
        }),
        F::Taken => f.date.map(|d| {
            format!(
                "taken {:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                d.year, d.month, d.day, d.hour, d.minute, d.second
            )
        }),
        _ => None,
    }
}

/// [`camera_exif`] on parsed EXIF (T-200's folder pass reads the bytes it already holds): a Make, a
/// Model, an exposure or a focal length, as [`exif_fields`] would write them.
pub fn camera_of(e: &exif::Exif) -> bool {
    text(e, exif::Tag::Make).is_some()
        || text(e, exif::Tag::Model).is_some()
        || matches!(
            e.get_field(exif::Tag::ExposureTime, exif::In::PRIMARY).map(|f| &f.value),
            Some(exif::Value::Rational(v)) if !v.is_empty()
        )
        || e.get_field(exif::Tag::FocalLengthIn35mmFilm, exif::In::PRIMARY)
            .and_then(|f| f.value.get_uint(0))
            .is_some()
        || rational(e, exif::Tag::FocalLength).is_some()
}

fn text(e: &exif::Exif, tag: exif::Tag) -> Option<String> {
    match &e.get_field(tag, exif::In::PRIMARY)?.value {
        exif::Value::Ascii(v) => {
            // cut here, so no panel, name under a tile or report lays out a lens of 100 000 characters (T-566)
            let s = crate::units::value(&crate::say::line(
                String::from_utf8_lossy(v.first()?).trim(),
            ));
            (!s.is_empty()).then_some(s)
        }
        _ => None,
    }
}

fn rational(e: &exif::Exif, tag: exif::Tag) -> Option<f64> {
    match &e.get_field(tag, exif::In::PRIMARY)?.value {
        exif::Value::Rational(v) => v
            .first()
            .filter(|r| r.denom != 0)
            .map(|r| r.to_f64())
            .filter(|x| *x > 0.0),
        _ => None,
    }
}

#[cfg(feature = "heif")]
pub(crate) fn heif_dims(path: &Path) -> Option<(u32, u32)> {
    // libheif opens the name itself, and waits where blik would not
    crate::os::open_file(path).ok()?;
    let ctx = libheif_rs::HeifContext::read_from_file(path.to_str()?).ok()?;
    let h = ctx.primary_image_handle().ok()?;
    Some((h.width(), h.height()))
}

#[cfg(not(feature = "heif"))]
pub(crate) fn heif_dims(_: &Path) -> Option<(u32, u32)> {
    None
}

/// The aggregates over many files.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Stats {
    pub files: usize,
    pub unreadable: usize,
    pub bytes: u64,
    pub formats: BTreeMap<&'static str, usize>,
    /// Smallest and largest picture by pixel count.
    pub smallest: Option<(u32, u32)>,
    pub largest: Option<(u32, u32)>,
    pub per_day: BTreeMap<(u16, u8, u8), usize>,
    pub first: Option<CaptureDate>,
    pub last: Option<CaptureDate>,
    pub undated: usize,
    pub cameras: BTreeMap<String, usize>,
    pub lenses: BTreeMap<String, usize>,
    pub iso: Vec<u32>,
    pub focal: Vec<f64>,
    pub aperture: Vec<f64>,
}

impl Stats {
    pub fn add(&mut self, f: &Facts) {
        self.files += 1;
        self.bytes += f.bytes;
        *self
            .formats
            .entry(f.kind.map_or("other", Kind::name))
            .or_default() += 1;
        if let Some((w, h)) = f.dims {
            let px = |d: Option<(u32, u32)>| d.map(|(w, h)| w as u64 * h as u64);
            let n = Some(w as u64 * h as u64);
            if self.smallest.is_none() || n < px(self.smallest) {
                self.smallest = Some((w, h));
            }
            if n > px(self.largest) {
                self.largest = Some((w, h));
            }
        }
        match f.date {
            Some(d) => {
                *self.per_day.entry((d.year, d.month, d.day)).or_default() += 1;
                self.first = Some(self.first.map_or(d, |x| x.min(d)));
                self.last = Some(self.last.map_or(d, |x| x.max(d)));
            }
            None => self.undated += 1,
        }
        if let Some(c) = &f.camera {
            *self.cameras.entry(c.clone()).or_default() += 1;
        }
        if let Some(l) = &f.lens {
            *self.lenses.entry(l.clone()).or_default() += 1;
        }
        self.iso.extend(f.iso);
        self.focal.extend(f.focal);
        self.aperture.extend(f.aperture);
    }

    /// The report, one fact per line; no file names.
    pub fn render(&self) -> String {
        let mut out = Vec::new();
        let counts = |m: &BTreeMap<_, usize>, key: &dyn Fn(usize) -> String| -> String {
            m.iter()
                .enumerate()
                .map(|(i, (_, n))| format!("{} {n}", key(i)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let formats: Vec<String> = self
            .formats
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        out.push(format!(
            "stats: {} images, {:.1} MB ({}), {} unreadable",
            self.files,
            self.bytes as f64 / 1_000_000.0,
            formats.join(", "),
            self.unreadable
        ));
        if let (Some((sw, sh)), Some((lw, lh))) = (self.smallest, self.largest) {
            let mp = |w: u32, h: u32| w as f64 * h as f64 / 1_000_000.0;
            out.push(format!(
                "pixels: {sw}x{sh} ({:.1} MP) .. {lw}x{lh} ({:.1} MP)",
                mp(sw, sh),
                mp(lw, lh)
            ));
        }
        let day = |d: CaptureDate| format!("{:04}-{:02}-{:02}", d.year, d.month, d.day);
        match (self.first, self.last) {
            (Some(a), Some(b)) => out.push(format!(
                "taken: {} .. {} ({} dated, {} days, {} undated)",
                day(a),
                day(b),
                self.files - self.undated - self.unreadable,
                self.per_day.len(),
                self.undated
            )),
            _ => out.push(format!(
                "taken: no capture dates ({} undated)",
                self.undated
            )),
        }
        for ((y, m, d), n) in &self.per_day {
            out.push(format!("  {y:04}-{m:02}-{d:02}  {n}"));
        }
        let names: Vec<&String> = self.cameras.keys().collect();
        out.push(format!(
            "cameras: {}",
            if names.is_empty() {
                "none recorded".into()
            } else {
                counts(&self.cameras, &|i| names[i].clone())
            }
        ));
        let lenses: Vec<&String> = self.lenses.keys().collect();
        out.push(format!(
            "lenses: {}",
            if lenses.is_empty() {
                "none recorded".into()
            } else {
                counts(&self.lenses, &|i| lenses[i].clone())
            }
        ));
        let iso: Vec<f64> = self.iso.iter().map(|v| *v as f64).collect();
        for (label, values, fmt) in [
            (
                "ISO",
                &iso,
                (|v: f64| format!("{v:.0}")) as fn(f64) -> String,
            ),
            ("focal length", &self.focal, |v| format!("{v:.1} mm")),
            ("aperture", &self.aperture, |v| format!("f/{v:.1}")),
        ] {
            out.push(match spread(values) {
                Some((lo, mid, hi)) => format!(
                    "{label}: {} / {} / {} (min / median / max, {} images)",
                    fmt(lo),
                    fmt(mid),
                    fmt(hi),
                    values.len()
                ),
                None => format!("{label}: none recorded"),
            });
        }
        out.join("\n")
    }
}

/// Min, (lower) median, max.
fn spread(values: &[f64]) -> Option<(f64, f64, f64)> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    Some((v[0], v[(v.len() - 1) / 2], v[v.len() - 1]))
}

/// The stats plate's heading (T-339): how many files, and whether they are the marked or the list.
pub fn plate_heading(files: usize, marked: bool) -> String {
    format!(
        "Stats - {files} file{} ({})",
        if files == 1 { "" } else { "s" },
        if marked { "the marked" } else { "the list" }
    )
}

/// Gather the stats of `files` (header + EXIF reads, sequential).
pub fn gather(files: &[std::path::PathBuf]) -> Stats {
    let mut s = Stats::default();
    for p in files {
        match facts(p) {
            Ok(f) => s.add(&f),
            Err(_) => {
                s.files += 1;
                s.unreadable += 1;
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// auditer fe9874ca (T-583): a crash there ended the thread of whoever asked, and the open dialog asked again.
    #[test]
    fn a_reader_that_crashes_is_the_files_error() {
        let d = crate::testutil::Scratch::new("stats", "crash");
        std::fs::write(d.join("a.jpg"), crate::decode::PLANTED_PANIC).unwrap();
        let why = facts(&d.join("a.jpg")).unwrap_err();
        assert!(why.contains("crashed on it"), "{why}");
        assert!(facts(&d.join("gone.jpg"))
            .unwrap_err()
            .contains("os error 2"));
    }

    #[test]
    fn the_plate_heading_names_the_count_and_the_source() {
        assert_eq!(plate_heading(1, true), "Stats - 1 file (the marked)");
        assert_eq!(plate_heading(12, false), "Stats - 12 files (the list)");
    }
    use crate::encode::{encode, Format, Meta, Settings};

    /// A little-endian TIFF: IFD0 Make + Model + ExifIFD pointer; EXIF IFD with ExposureTime (1/30),
    /// DateTimeOriginal, ISO, FNumber, FocalLength, FocalLengthIn35mmFilm (50), LensModel. Values out
    /// of line follow the directories.
    fn exif(
        model: &str,
        date: &str,
        iso: u16,
        f: (u32, u32),
        focal: (u32, u32),
        lens: &str,
    ) -> Vec<u8> {
        struct E(u16, u16, u32, Vec<u8>);
        let ascii = |s: &str| {
            let mut v = s.as_bytes().to_vec();
            v.push(0);
            v
        };
        let rat = |(n, d): (u32, u32)| [n.to_le_bytes(), d.to_le_bytes()].concat();
        let ifd0 = vec![
            E(0x010F, 2, 10, ascii("Panasonic")),
            E(0x0110, 2, model.len() as u32 + 1, ascii(model)),
            E(0x8769, 4, 1, vec![0; 4]), // patched below
        ];
        let exif_ifd = vec![
            E(0x829A, 5, 1, rat((1, 30))),
            E(0x829D, 5, 1, rat(f)),
            E(0x8827, 3, 1, iso.to_le_bytes().to_vec()),
            E(0x9003, 2, 20, ascii(date)),
            E(0x920A, 5, 1, rat(focal)),
            E(0xA405, 3, 1, 50u16.to_le_bytes().to_vec()),
            E(0xA434, 2, lens.len() as u32 + 1, ascii(lens)),
        ];
        let dir_len = |n: usize| 2 + n * 12 + 4;
        let mut t = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
        let exif_at = 8 + dir_len(ifd0.len());
        let data0 = exif_at + dir_len(exif_ifd.len());
        let mut data = Vec::new();
        let write_dir = |t: &mut Vec<u8>, entries: &[E], data: &mut Vec<u8>| {
            t.extend_from_slice(&(entries.len() as u16).to_le_bytes());
            for E(tag, kind, count, value) in entries {
                t.extend_from_slice(&tag.to_le_bytes());
                t.extend_from_slice(&kind.to_le_bytes());
                t.extend_from_slice(&count.to_le_bytes());
                if *tag == 0x8769 {
                    t.extend_from_slice(&(exif_at as u32).to_le_bytes());
                } else if value.len() <= 4 {
                    let mut v = value.clone();
                    v.resize(4, 0);
                    t.extend_from_slice(&v);
                } else {
                    t.extend_from_slice(&((data0 + data.len()) as u32).to_le_bytes());
                    data.extend_from_slice(value);
                    if data.len() % 2 == 1 {
                        data.push(0);
                    }
                }
            }
            t.extend_from_slice(&0u32.to_le_bytes());
        };
        write_dir(&mut t, &ifd0, &mut data);
        assert_eq!(t.len(), exif_at);
        write_dir(&mut t, &exif_ifd, &mut data);
        assert_eq!(t.len(), data0);
        t.extend_from_slice(&data);
        t
    }

    fn write(dir: &Path, name: &str, format: Format, w: u32, h: u32, tiff: Option<Vec<u8>>) {
        let img = crate::DecodedImage {
            width: w,
            height: h,
            rgba: vec![128; (w * h * 4) as usize],
        };
        let s = Settings {
            quality: 80,
            avif_speed: 10,
            webp_lossless: false,
        };
        let meta = Meta {
            exif: tiff,
            ..Meta::default()
        };
        let bytes = encode(&img, format, s, Some(&meta)).unwrap().bytes;
        std::fs::write(dir.join(name), bytes).unwrap();
    }

    #[test]
    fn aggregates_without_names() {
        let dir = std::env::temp_dir().join(format!("blik-stats-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = exif(
            "DC-TZ200",
            "2026:10:07 14:32:05",
            200,
            (56, 10),
            (88, 10),
            "LUMIX 15X",
        );
        let b = exif(
            "DC-TZ200",
            "2026:10:09 08:00:00",
            800,
            (40, 10),
            (1320, 10),
            "LUMIX 15X",
        );
        let c = exif(
            "DC-TZ200",
            "2026:10:09 09:00:00",
            125,
            (80, 10),
            (240, 10),
            "LUMIX 15X",
        );
        write(&dir, "a.jpg", Format::Jpeg, 64, 48, Some(a));
        write(&dir, "b.jpg", Format::Jpeg, 32, 24, Some(b));
        write(&dir, "c.jpg", Format::Jpeg, 80, 60, Some(c));
        write(&dir, "d.png", Format::Png, 16, 16, None);
        std::fs::write(dir.join("e.jpg"), b"not really").unwrap();
        let files = crate::check::expand(std::slice::from_ref(&dir), false).unwrap();
        let s = gather(&files);
        let r = s.render();
        assert!(r.starts_with("stats: 5 images"), "{r}");
        assert!(r.contains("JPEG 3, PNG 1, other 1"), "{r}");
        assert!(
            r.contains("pixels: 16x16 (0.0 MP) .. 80x60 (0.0 MP)"),
            "{r}"
        );
        assert!(
            r.contains("taken: 2026-10-07 .. 2026-10-09 (3 dated, 2 days, 2 undated)"),
            "{r}"
        );
        assert!(r.contains("\n  2026-10-07  1\n  2026-10-09  2\n"), "{r}");
        assert!(r.contains("cameras: Panasonic DC-TZ200 3"), "{r}");
        assert!(r.contains("lenses: LUMIX 15X 3"), "{r}");
        assert!(r.contains("ISO: 125 / 200 / 800"), "{r}");
        assert!(
            r.contains("focal length: 8.8 mm / 24.0 mm / 132.0 mm"),
            "{r}"
        );
        assert!(r.contains("aperture: f/4.0 / f/5.6 / f/8.0"), "{r}");
        // the metadata plugins' input (T-100, T-095)
        assert_eq!(
            exif_fields(&dir.join("a.jpg")),
            "Make=Panasonic\nModel=DC-TZ200\nExposureTime=1/30\nFocalLengthIn35mmFilm=50\nFocalLength=8.8"
        );
        assert!(camera_exif(&exif_fields(&dir.join("a.jpg"))));
        assert!(!camera_exif("Software=gnome-screenshot"));
        assert!(!camera_exif(""));
        assert_eq!(exif_fields(&dir.join("d.png")), "");
        assert_eq!(exif_fields(&dir.join("e.jpg")), "");
        assert!(
            !r.contains("a.jpg") && !r.contains(dir.to_str().unwrap()),
            "no names"
        );
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn spread_is_min_lower_median_max() {
        assert_eq!(spread(&[3.0, 1.0, 2.0, 4.0]), Some((1.0, 2.0, 4.0)));
        assert_eq!(spread(&[]), None);
    }

    #[test]
    fn info_lines_format_the_exif_fields() {
        use crate::InfoField as F;
        let f = Facts {
            camera: Some("Panasonic DMC-FZ1000".into()),
            lens: Some("LUMIX 25mm".into()),
            exposure: Some((1, 250)),
            aperture: Some(2.8),
            iso: Some(200),
            focal: Some(35.0),
            focal35: Some(52),
            date: Some(CaptureDate {
                year: 2026,
                month: 10,
                day: 7,
                hour: 14,
                minute: 32,
                second: 5,
            }),
            ..Facts::default()
        };
        let line = |field| info_line(field, &f);
        assert_eq!(line(F::Camera).as_deref(), Some("Panasonic DMC-FZ1000"));
        assert_eq!(line(F::Lens).as_deref(), Some("LUMIX 25mm"));
        assert_eq!(line(F::Exposure).as_deref(), Some("1/250 s"));
        assert_eq!(line(F::Aperture).as_deref(), Some("f/2.8"));
        assert_eq!(line(F::Iso).as_deref(), Some("ISO 200"));
        assert_eq!(line(F::Focal).as_deref(), Some("35 mm (52 mm in 35 mm)"));
        assert_eq!(line(F::Taken).as_deref(), Some("taken 2026-10-07 14:32:05"));
        assert_eq!(line(F::Name), None, "not an EXIF field");
        // long exposures in seconds, f-numbers without a trailing .0, the equivalent only when it differs
        let g = Facts {
            exposure: Some((5, 2)),
            aperture: Some(8.0),
            focal: Some(50.0),
            focal35: Some(50),
            ..Facts::default()
        };
        assert_eq!(info_line(F::Exposure, &g).as_deref(), Some("2.5 s"));
        assert_eq!(info_line(F::Aperture, &g).as_deref(), Some("f/8"));
        assert_eq!(info_line(F::Focal, &g).as_deref(), Some("50 mm"));
        assert_eq!(info_line(F::Camera, &Facts::default()), None);
    }
}
