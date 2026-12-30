//! The ORGANIZE commands (v0.7, D-066, D-074): `blik rename` names images by their capture date,
//! `blik datefolders` moves them into date folders. Unlike the produce commands they change the
//! sources, so they are careful in three ways: nothing happens without `--apply` (the default prints
//! the plan); nothing is ever replaced (`fileops::rename_noclobber`, clashes get ` (n)` before
//! anything moves); and every applied run leaves a log that `blik undo` reverses.
//!
//! Companion files (XMP / JSON sidecars, the RAW of a pair, D-056) move with their image and take its
//! new name, so `P1260112.xmp` follows `P1260112.jpg` to `20261007_143205_P1260112.xmp`.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::edit_undo::Stamp;
use crate::fileops::{self, CompanionRule, DirListing};

/// Built-in `[organize] rename_pattern`: date, time, then the original name (bursts in one second
/// never clash, the camera's number stays traceable).
pub const DEFAULT_RENAME_PATTERN: &str = "%Y%m%d_%H%M%S_{name}";
/// Built-in `[organize] folder_pattern`.
pub const DEFAULT_FOLDER_PATTERN: &str = "%Y/%Y-%m-%d";

/// When a photo was taken (local time, as cameras record it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CaptureDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// The capture date from EXIF: DateTimeOriginal, else DateTimeDigitized. `None` when the file has no
/// EXIF or neither tag (a blank or malformed date counts as none).
pub fn capture_date(path: &Path) -> Option<CaptureDate> {
    capture_date_of(&crate::exif::of_file(path)?)
}

/// [`capture_date`] from EXIF already read (`blik stats` reads it once for several fields).
pub fn capture_date_of(exif: &exif::Exif) -> Option<CaptureDate> {
    for tag in [exif::Tag::DateTimeOriginal, exif::Tag::DateTimeDigitized] {
        let Some(field) = exif.get_field(tag, exif::In::PRIMARY) else {
            continue;
        };
        if let exif::Value::Ascii(ref v) = field.value {
            if let Some(dt) = v.first().and_then(|a| exif::DateTime::from_ascii(a).ok()) {
                return Some(CaptureDate {
                    year: dt.year,
                    month: dt.month,
                    day: dt.day,
                    hour: dt.hour,
                    minute: dt.minute,
                    second: dt.second,
                });
            }
        }
    }
    None
}

/// The file's modification time in local time - the opt-in fallback for undated files
/// (`--mtime-fallback`, D-067; off by default because copies and downloads get fresh mtimes).
pub fn mtime_date(path: &Path) -> Option<CaptureDate> {
    let meta = std::fs::metadata(path).ok()?;
    let secs = filetime::FileTime::from_last_modification_time(&meta).unix_seconds();
    local_time(secs)
}

/// Seconds since the epoch -> local calendar time (libc `localtime_r`, on Windows `localtime_s`; no date crate).
pub fn local_time(secs: i64) -> Option<CaptureDate> {
    let t: libc::time_t = secs;
    // SAFETY: `tm` is a plain C struct that localtime_r fully writes on success; both pointers are to
    // live locals; localtime_r is the thread-safe variant (no shared static buffer).
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        #[cfg(unix)]
        let failed = libc::localtime_r(&t, &mut tm).is_null();
        #[cfg(windows)]
        let failed = libc::localtime_s(&mut tm, &t) != 0;
        if failed {
            return None;
        }
        tm
    };
    Some(CaptureDate {
        year: (tm.tm_year + 1900) as u16,
        month: (tm.tm_mon + 1) as u8,
        day: tm.tm_mday as u8,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        second: tm.tm_sec as u8,
    })
}

/// Fill a pattern: `%Y %m %d %H %M %S` (zero-padded), `%%`, and `{name}` = the original file stem.
/// Anything else is copied as is.
pub fn format(pattern: &str, d: &CaptureDate, name: &str) -> String {
    dates(pattern, d).replace("{name}", name)
}

/// The EXIF tokens `[organize] rename_pattern` can name besides the date (T-094, D-272): `{make}`,
/// `{model}`, `{lens}` from EXIF Make, Model and LensModel, `{genre}` from the `genre` plugin, each in
/// a name-safe form ([`name_safe`]), empty when the picture has none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tokens {
    pub make: String,
    pub model: String,
    pub lens: String,
    pub genre: String,
}

impl Tokens {
    /// Make, Model and LensModel of `exif` (the genre is the plugin's, filled by the plan).
    pub fn of(exif: &exif::Exif) -> Tokens {
        let text = |tag| match exif.get_field(tag, exif::In::PRIMARY).map(|f| &f.value) {
            Some(exif::Value::Ascii(v)) => v
                .first()
                .map(|a| {
                    name_safe(
                        String::from_utf8_lossy(a)
                            .lines()
                            .next()
                            .unwrap_or_default(),
                    )
                })
                .unwrap_or_default(),
            _ => String::new(),
        };
        Tokens {
            make: text(exif::Tag::Make),
            model: text(exif::Tag::Model),
            lens: text(exif::Tag::LensModel),
            genre: String::new(),
        }
    }
}

/// Whether a pattern names `{genre}`: the run needs the `genre` plugin (`[plugins] genre`).
pub fn wants_genre(pattern: &str) -> bool {
    pattern.contains("{genre}")
}

/// A token's value fit for a file name: letters and digits (any script) and `-` `_` `.` `+` stay,
/// every other run of characters (a space, a `/`) becomes one `-`; no `-` or `.` at either end.
/// "FE 24-70mm F2.8 GM" -> "FE-24-70mm-F2.8-GM", "NIKON CORPORATION" -> "NIKON-CORPORATION".
pub fn name_safe(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        let c = if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '+') {
            c
        } else {
            '-'
        };
        if !(c == '-' && out.ends_with('-')) {
            out.push(c);
        }
    }
    out.trim_matches(|c| c == '-' || c == '.').to_string()
}

/// [`format`] with the EXIF tokens and `{n}` (the run's counter, already padded) (T-094): the dates
/// first, then the tokens, `{name}` last, so a file stem that holds `{make}` stays as it is.
pub fn format_with(pattern: &str, d: &CaptureDate, name: &str, t: &Tokens, n: &str) -> String {
    dates(pattern, d)
        .replace("{make}", &t.make)
        .replace("{model}", &t.model)
        .replace("{lens}", &t.lens)
        .replace("{genre}", &t.genre)
        .replace("{n}", n)
        .replace("{name}", name)
}

/// Whether a filled `folder_pattern` still names a folder below its base: the config refuses `..` in the pattern, a file's
/// name can bring it (T-574).
fn stays_below(folder: &str) -> bool {
    let mut parts = Path::new(folder).components();
    parts.all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// `%Y %m %d %H %M %S` (zero-padded) and `%%` of a pattern; anything else is copied as is.
fn dates(pattern: &str, d: &CaptureDate) -> String {
    let mut out = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next() {
                Some('Y') => out += &format!("{:04}", d.year),
                Some('m') => out += &format!("{:02}", d.month),
                Some('d') => out += &format!("{:02}", d.day),
                Some('H') => out += &format!("{:02}", d.hour),
                Some('M') => out += &format!("{:02}", d.minute),
                Some('S') => out += &format!("{:02}", d.second),
                Some('%') => out.push('%'),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// In [`already_named`]'s patterns: one or more ASCII digits (an earlier run's `{n}`).
const DIGITS: char = '\u{1}';
/// In [`already_named`]'s patterns: anything, nothing included (the original name, a clash's ` (n)`).
const ANY: char = '\u{2}';

/// Whether `stem` already has the name `pattern` would give it - so running `blik rename` twice
/// does not stack dates (`20261007_..._20261007_..._P1.jpg`). An earlier run's counter may differ
/// from this run's, so `{n}` matches any number.
fn already_named(pattern: &str, d: &CaptureDate, stem: &str, t: &Tokens) -> bool {
    let digits = DIGITS.to_string();
    let fill = |p: &str| format_with(p, d, "", t, &digits);
    let shape = match pattern.split_once("{name}") {
        Some((pre, post)) => format!("{}{ANY}{}", fill(pre), fill(post)),
        None => {
            let full = fill(pattern);
            if glob(stem, &full) {
                return true;
            }
            format!("{full} ({ANY}")
        }
    };
    glob(stem, &shape)
}

/// `text` against `shape`, whose [`DIGITS`] match one or more ASCII digits and [`ANY`] any run of
/// characters; everything else matches itself.
fn glob(text: &str, shape: &str) -> bool {
    fn go(t: &[char], s: &[char]) -> bool {
        match s.first() {
            None => t.is_empty(),
            Some(&ANY) => (0..=t.len()).any(|i| go(&t[i..], &s[1..])),
            Some(&DIGITS) => {
                let run = t.iter().take_while(|c| c.is_ascii_digit()).count();
                (1..=run).any(|i| go(&t[i..], &s[1..]))
            }
            Some(c) => t.first() == Some(c) && go(&t[1..], &s[1..]),
        }
    }
    let (t, s): (Vec<char>, Vec<char>) = (text.chars().collect(), shape.chars().collect());
    go(&t, &s)
}

/// What an organize run does.
#[derive(Debug, Clone)]
pub enum Kind {
    /// Rename in place by `pattern`.
    Rename { pattern: String },
    /// Move into `<base>/<pattern>`; the base is each input folder, or `root` when given.
    DateFolders {
        pattern: String,
        root: Option<PathBuf>,
    },
    /// Rename a file whose bytes are another format to that format's extension (D-085).
    FixExt,
    /// Move the RAW half of each RAW+JPEG pair into a `RAW/` subfolder next to it (D-085).
    RawSplit,
}

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Rename { .. } => "rename",
            Kind::DateFolders { .. } => "datefolders",
            Kind::FixExt => "fixext",
            Kind::RawSplit => "rawsplit",
        }
    }
}

/// One planned move. `companion` = it rides with the image move right before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
    pub companion: bool,
    /// The folder that `to` lies below, when blik chose a folder in it: none on the way there may be a link (T-581).
    pub below: Option<PathBuf>,
}

impl Move {
    fn no_link(&self) -> Result<(), String> {
        match (&self.below, self.to.parent()) {
            (Some(base), Some(dir)) => crate::os::no_link(base, dir),
            _ => Ok(()),
        }
    }
}

/// The planned moves and what was skipped, for the dry run and for [`apply`].
#[derive(Debug, Default)]
pub struct Plan {
    pub moves: Vec<Move>,
    /// Images that will move (companions not counted).
    pub images: usize,
    pub undated: usize,
    pub in_place: usize,
    /// Names that are not valid UTF-8 (the log is TOML text): skipped.
    pub not_utf8: usize,
    /// fixext: files whose bytes match no format blik knows - left alone.
    pub unknown: usize,
    /// rename with `{genre}`: images the `genre` plugin gave no word for (skipped, never misnamed),
    /// and the first such error.
    pub no_genre: usize,
    /// The folder an image would go to is a link, or lies behind one: skipped, blik moves nothing through a link that
    /// came with the folder (D-467).
    pub linked: usize,
    /// datefolders with `{name}`: the file's name makes the folder one outside the base (`...jpg` gives `..`): skipped.
    pub outside: usize,
    pub genre_error: Option<String>,
}

/// What fills `{genre}` (T-094, D-272): the `genre` plugin over a picture's
/// [`crate::stats::genre_fields`] lines, a word or the plugin's error.
pub type GenreFn<'a> = &'a dyn Fn(&str) -> Result<String, String>;

/// One image to organize and its base folder (datefolders puts its tree there).
#[derive(Debug, Clone)]
pub struct Input {
    pub path: PathBuf,
    pub base: PathBuf,
}

/// Plan the run: dates, target names, clashes (against the disk AND the plan itself), companions.
/// Reads EXIF and lists folders; changes nothing.
pub fn plan(inputs: &[Input], kind: &Kind, mtime_fallback: bool, rule: &CompanionRule) -> Plan {
    plan_with(inputs, kind, mtime_fallback, rule, None)
}

/// [`plan`] with the `genre` plugin for a rename pattern that names `{genre}` (T-094); without it
/// `{genre}` is empty. `{n}` counts the run's dated images in their order, padded to the width of
/// the input count.
pub fn plan_with(
    inputs: &[Input],
    kind: &Kind,
    mtime_fallback: bool,
    rule: &CompanionRule,
    genre: Option<GenreFn>,
) -> Plan {
    match kind {
        Kind::FixExt => return plan_fixext(inputs, rule),
        Kind::RawSplit => return plan_rawsplit(inputs, rule),
        Kind::Rename { .. } | Kind::DateFolders { .. } => {}
    }
    let mut out = Plan::default();
    let mut linked: HashMap<PathBuf, bool> = HashMap::new();
    let mut going: HashSet<PathBuf> = HashSet::new();
    let mut ended = fileops::Ended::new();
    let mut listings: HashMap<PathBuf, DirListing> = HashMap::new();
    let mut taken: HashSet<PathBuf> = HashSet::new();
    let width = inputs.len().max(1).to_string().len();
    let mut counter = 0usize;
    for input in inputs {
        let path = &input.path;
        let (Some(dir), Some(stem), Some(_)) = (
            path.parent(),
            path.file_stem().and_then(|s| s.to_str()),
            path.file_name().and_then(|s| s.to_str()),
        ) else {
            out.not_utf8 += 1;
            continue;
        };
        let exif = crate::exif::of_file(path);
        let date = exif.as_ref().and_then(capture_date_of).or_else(|| {
            if mtime_fallback {
                mtime_date(path)
            } else {
                None
            }
        });
        let Some(date) = date else {
            out.undated += 1;
            continue;
        };
        counter += 1;
        let (target_dir, target_stem, below) = match kind {
            Kind::Rename { pattern } => {
                let mut tokens = exif.as_ref().map(Tokens::of).unwrap_or_default();
                if let (true, Some(genre)) = (wants_genre(pattern), genre) {
                    let fields = exif
                        .as_ref()
                        .map(crate::stats::genre_fields)
                        .unwrap_or_default();
                    match genre(&fields) {
                        Ok(word) => tokens.genre = name_safe(&word),
                        Err(e) => {
                            out.no_genre += 1;
                            out.genre_error.get_or_insert(e);
                            continue;
                        }
                    }
                }
                if already_named(pattern, &date, stem, &tokens) {
                    out.in_place += 1;
                    continue;
                }
                let n = format!("{counter:0width$}");
                (
                    dir.to_path_buf(),
                    format_with(pattern, &date, stem, &tokens, &n),
                    None,
                )
            }
            Kind::DateFolders { pattern, root } => {
                let base = root.as_deref().unwrap_or(&input.base);
                let folder = format(pattern, &date, stem);
                if !stays_below(&folder) {
                    out.outside += 1;
                    continue;
                }
                let target = base.join(folder);
                if target == dir {
                    out.in_place += 1;
                    continue;
                }
                if *linked
                    .entry(target.clone())
                    .or_insert_with(|| crate::os::link_below(base, &target))
                {
                    out.linked += 1;
                    continue;
                }
                (target, stem.to_string(), Some(base.to_path_buf()))
            }
            Kind::FixExt | Kind::RawSplit => unreachable!("planned by their own functions above"),
        };
        let listing = listings
            .entry(dir.to_path_buf())
            .or_insert_with(|| DirListing::read(dir));
        let mut companions = fileops::companions(path, listing, rule);
        // a.jpg, a.png and one a.cr2: it goes with the first
        companions.retain(|c| going.insert(c.clone()));
        let free = |t: &Path| !taken.contains(t) && !fileops::occupied(t);
        let targets = fileops::group_dests(
            path,
            &companions,
            &target_dir,
            target_stem.as_ref(),
            &mut ended,
            free,
        );
        out.images += 1;
        let sources = std::iter::once(path.clone()).chain(companions);
        for (i, (from, to)) in sources.zip(targets).enumerate() {
            taken.insert(to.clone());
            out.moves.push(Move {
                from,
                to,
                companion: i > 0,
                below: below.clone(),
            });
        }
    }
    out
}

/// The first `stem`, `stem (1)`, ... under `dir` for which every `stem + suffix` is free - on disk
/// and in the plan so far.
fn claim(
    dir: &Path,
    stem: &str,
    suffixes: &[String],
    taken: &HashSet<PathBuf>,
) -> Option<Vec<PathBuf>> {
    (0..10_000).find_map(|n| {
        let s = if n == 0 {
            stem.to_string()
        } else {
            format!("{stem} ({n})")
        };
        let targets: Vec<PathBuf> = suffixes
            .iter()
            .map(|x| dir.join(format!("{s}{x}")))
            .collect();
        targets
            .iter()
            .all(|t| !fileops::occupied(t) && !taken.contains(t))
            .then_some(targets)
    })
}

/// The full-name sidecars of `name` in `listing` (`shot.cr2.xmp`): the part after the name.
fn full_name_rests(name: &str, listing: &DirListing, rule: &CompanionRule) -> Vec<String> {
    listing
        .names()
        .iter()
        .filter_map(|n| n.to_str())
        .filter_map(|n| n.strip_prefix(name))
        .filter(|rest| {
            rest.strip_prefix('.')
                .is_some_and(|e| !e.contains('.') && rule.has(&e.to_ascii_lowercase()))
        })
        .map(str::to_string)
        .collect()
}

/// The extension a format is written with, and the spellings that already count as right.
fn canonical_ext(kind: crate::check::Kind, head: &[u8]) -> (&'static str, &'static [&'static str]) {
    use crate::check::Kind as K;
    match kind {
        K::Jpeg => ("jpg", &["jpg", "jpeg", "jpe", "jfif"]),
        K::Png => ("png", &["png"]),
        K::Webp => ("webp", &["webp"]),
        K::Gif => ("gif", &["gif"]),
        K::Tiff => ("tif", &["tif", "tiff"]),
        K::Bmp => ("bmp", &["bmp"]),
        K::Svg => ("svg", &["svg", "svgz"]),
        K::Jxl => ("jxl", &["jxl"]),
        K::Heif
            if head
                .get(8..12)
                .is_some_and(|b| b == b"avif" || b == b"avis") =>
        {
            ("avif", &["avif"])
        }
        K::Heif => ("heic", &["heic", "heif", "hif"]),
    }
}

fn read_head(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut head = Vec::with_capacity(512);
    crate::os::open_file(path)
        .and_then(|f| f.take(512).read_to_end(&mut head))
        .ok()?;
    Some(head)
}

/// `blik fixext`: each file whose bytes are another format gets that format's extension (same
/// case style: `.JPG` -> `.PNG`); its full-name sidecars (`shot.jpg.xmp`) follow, same-stem ones
/// (`shot.xmp`) still match and stay.
fn plan_fixext(inputs: &[Input], rule: &CompanionRule) -> Plan {
    let mut out = Plan::default();
    let mut listings: HashMap<PathBuf, DirListing> = HashMap::new();
    let mut taken: HashSet<PathBuf> = HashSet::new();
    for input in inputs {
        let path = &input.path;
        let (Some(dir), Some(stem), Some(name)) = (
            path.parent(),
            path.file_stem().and_then(|s| s.to_str()),
            path.file_name().and_then(|s| s.to_str()),
        ) else {
            out.not_utf8 += 1;
            continue;
        };
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let head = read_head(path).unwrap_or_default();
        let Some(kind) = crate::check::sniff(Some(&ext.to_ascii_lowercase()), &head) else {
            out.unknown += 1;
            continue;
        };
        let (canon, aliases) = canonical_ext(kind, &head);
        if aliases.contains(&ext.to_ascii_lowercase().as_str()) {
            out.in_place += 1;
            continue;
        }
        let canon = if !ext.is_empty() && ext.chars().all(|c| c.is_ascii_uppercase()) {
            canon.to_ascii_uppercase()
        } else {
            canon.to_string()
        };
        let listing = listings
            .entry(dir.to_path_buf())
            .or_insert_with(|| DirListing::read(dir));
        let rests = full_name_rests(name, listing, rule);
        let suffixes: Vec<String> = std::iter::once(format!(".{canon}"))
            .chain(rests.iter().map(|r| format!(".{canon}{r}")))
            .collect();
        let Some(targets) = claim(dir, stem, &suffixes, &taken) else {
            continue;
        };
        out.images += 1;
        let sources = std::iter::once(path.clone())
            .chain(rests.iter().map(|r| dir.join(format!("{name}{r}"))));
        for (i, (from, to)) in sources.zip(targets).enumerate() {
            taken.insert(to.clone());
            out.moves.push(Move {
                from,
                to,
                companion: i > 0,
                below: None,
            });
        }
    }
    out
}

/// `blik rawsplit`: the RAW partner of each image (`shot.jpg` + `shot.CR2`) moves into `RAW/` next
/// to it, with its full-name sidecars (`shot.CR2.xmp`); the image stays. Images without a RAW
/// partner count as in place; a pair already inside a folder named `RAW` is left alone.
fn plan_rawsplit(inputs: &[Input], rule: &CompanionRule) -> Plan {
    let mut out = Plan::default();
    let mut listings: HashMap<PathBuf, DirListing> = HashMap::new();
    let mut taken: HashSet<PathBuf> = HashSet::new();
    for input in inputs {
        let path = &input.path;
        let (Some(dir), Some(stem)) = (path.parent(), path.file_stem().and_then(|s| s.to_str()))
        else {
            out.not_utf8 += 1;
            continue;
        };
        if dir.file_name().is_some_and(|n| n == "RAW") {
            out.in_place += 1;
            continue;
        }
        let listing = listings
            .entry(dir.to_path_buf())
            .or_insert_with(|| DirListing::read(dir));
        let raws: Vec<String> = listing
            .names()
            .iter()
            .filter_map(|n| n.to_str())
            .filter(|n| {
                let p = Path::new(n);
                p.file_stem().and_then(|s| s.to_str()) == Some(stem)
                    && p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                        fileops::RAW_EXTS.contains(&e.to_ascii_lowercase().as_str())
                    })
            })
            .map(str::to_string)
            .collect();
        if raws.is_empty() {
            out.in_place += 1;
            continue;
        }
        let raw_dir = dir.join("RAW");
        if raw_dir.is_symlink() {
            out.linked += 1;
            continue;
        }
        let mut any = false;
        for raw in raws {
            let raw_ext = Path::new(&raw)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_string();
            let rests = full_name_rests(&raw, listing, rule);
            let suffixes: Vec<String> = std::iter::once(format!(".{raw_ext}"))
                .chain(rests.iter().map(|r| format!(".{raw_ext}{r}")))
                .collect();
            let Some(targets) = claim(&raw_dir, stem, &suffixes, &taken) else {
                continue;
            };
            any = true;
            let sources = std::iter::once(dir.join(&raw))
                .chain(rests.iter().map(|r| dir.join(format!("{raw}{r}"))));
            for (i, (from, to)) in sources.zip(targets).enumerate() {
                taken.insert(to.clone());
                out.moves.push(Move {
                    from,
                    to,
                    companion: i > 0,
                    below: Some(dir.to_path_buf()),
                });
            }
        }
        if any {
            out.images += 1;
        }
    }
    out
}

/// A plan of `moves` already made once (T-227's redo after an undo): the same moves again.
pub fn plan_of(moves: Vec<Move>) -> Plan {
    let images = moves.iter().filter(|m| !m.companion).count();
    Plan {
        moves,
        images,
        ..Plan::default()
    }
}

/// What a plan skipped, for a status line: `2 skipped (no capture date 1, already named 1)`, empty
/// when nothing was.
pub fn skipped_line(plan: &Plan) -> String {
    skipped_as(plan, "already named")
}

/// [`skipped_line`] with the word for a file that would not move (`already in its folder` for
/// datefolders).
fn skipped_as(plan: &Plan, in_place: &str) -> String {
    let mut why = Vec::new();
    for (n, what) in [
        (plan.undated, "no capture date"),
        (plan.in_place, in_place),
        (plan.not_utf8, "non-UTF-8 name"),
        (plan.no_genre, "no genre"),
        (plan.linked, "its folder is a link"),
        (plan.outside, "its name leads out of the folder"),
    ] {
        if n > 0 {
            why.push(format!("{what} {n}"));
        }
    }
    let total =
        plan.undated + plan.in_place + plan.not_utf8 + plan.no_genre + plan.linked + plan.outside;
    if total == 0 {
        String::new()
    } else {
        format!("{total} skipped ({})", why.join(", "))
    }
}

/// F2's plan for its plate (T-227, D-281, D-427): the first picture's old name, its new one in parts (true =
/// not in the old name), and the keys' words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameWords {
    pub old: String,
    pub new: Vec<(String, bool)>,
    /// "Enter renames 40 pictures".
    pub enter: String,
    /// The companions and what was skipped, or empty.
    pub rest: String,
}

/// `new` in parts, each with whether it is an addition to `old`: around the old name when that is still in
/// it, else between what both begin and end with.
fn added(old: &str, new: &str) -> Vec<(String, bool)> {
    let parts = if let Some((head, tail)) = new.split_once(old) {
        let kept = old.to_string();
        [
            (head.to_string(), true),
            (kept, false),
            (tail.to_string(), true),
        ]
    } else {
        let (o, n): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
        let front = o.iter().zip(&n).take_while(|(a, b)| a == b).count();
        let most = o.len().min(n.len()) - front;
        let ends = o.iter().rev().zip(n.iter().rev()).take(most);
        let back = ends.take_while(|(a, b)| a == b).count();
        let text = |from: usize, len: usize| n.iter().skip(from).take(len).collect::<String>();
        let mid = n.len() - front - back;
        [
            (text(0, front), false),
            (text(front, mid), true),
            (text(front + mid, back), false),
        ]
    };
    parts.into_iter().filter(|(t, _)| !t.is_empty()).collect()
}

/// F2's plan in words; `None` when nothing would move.
pub fn rename_words(plan: &Plan) -> Option<RenameWords> {
    let first = plan.moves.iter().find(|m| !m.companion)?;
    let name = |p: &Path| {
        p.file_name().map_or_else(
            || p.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    };
    let (old, new) = (name(&first.from), name(&first.to));
    let n = plan.images;
    let mut rest = Vec::new();
    let companions = plan.moves.iter().filter(|m| m.companion).count();
    if companions > 0 {
        rest.push(format!("+{companions} companions"));
    }
    let skipped = skipped_line(plan);
    if !skipped.is_empty() {
        rest.push(skipped);
    }
    Some(RenameWords {
        new: added(&old, &new),
        old,
        enter: format!("Enter renames {n} picture{}", if n == 1 { "" } else { "s" }),
        rest: rest.join(", "),
    })
}

/// The palette's datefolders plan on the status line (T-338): `move 12 files (+3 companions) into
/// 2 folders: 2026/2026-05-03 ...  Enter moves, Esc cancels`, the first folder named as the pattern
/// made it under the file's own folder, with what was skipped; `None` when nothing would move.
pub fn datefolders_line(plan: &Plan) -> Option<String> {
    let first = plan.moves.iter().find(|m| !m.companion)?;
    let folders: std::collections::BTreeSet<&Path> = plan
        .moves
        .iter()
        .filter(|m| !m.companion)
        .filter_map(|m| m.to.parent())
        .collect();
    let base = first.from.parent().unwrap_or(Path::new(""));
    let to = first.to.parent().unwrap_or(Path::new(""));
    let shown = to.strip_prefix(base).unwrap_or(to).display().to_string();
    let companions = plan.moves.iter().filter(|m| m.companion).count();
    let with = if companions > 0 {
        format!(" (+{companions} companions)")
    } else {
        String::new()
    };
    let n = folders.len();
    let more = if n > 1 { " ..." } else { "" };
    let skipped = skipped_as(plan, "already in its folder");
    let skipped = if skipped.is_empty() {
        String::new()
    } else {
        format!(", {skipped}")
    };
    Some(format!(
        "move {} file{}{with} into {n} folder{}: {shown}{more}{skipped}  Enter moves, Esc cancels",
        plan.images,
        if plan.images == 1 { "" } else { "s" },
        if n == 1 { "" } else { "s" }
    ))
}

/// The result of [`apply`].
#[derive(Debug, Default)]
pub struct Applied {
    pub moved: usize,
    pub failed: Vec<(PathBuf, String)>,
}

fn toml_str(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

/// The log's line for where a folder is once links are followed: undo asks whether it still is there (T-588). `false` when
/// nobody could say, or the log cannot hold the name: without a line it would pass for an older log's (T-594).
fn real_line(real: Option<PathBuf>) -> String {
    let real = real.as_deref().and_then(Path::to_str);
    format!("real = {}\n", real.map_or("false".into(), toml_str))
}

/// Refuses a folder of a log's `entry` that is another one now than when the log was written, by a link on the way, or
/// whose place the log could not say. An older log has no line for it; there no link may lie below `shared`.
fn still_there(entry: &toml::Table, dir: &Path, shared: &Path) -> Result<(), String> {
    match entry.get("real") {
        Some(was) => crate::os::still_at(dir, was.as_str().map(Path::new)),
        None => crate::os::no_link(shared, dir),
    }
}

/// Carry out `plan`, writing the undo log at `log` as it goes (each finished move is appended and
/// flushed, so a crash still leaves a log of what moved). An image that fails keeps its companions
/// where they are. Returns what moved and what failed.
pub fn apply(plan: &Plan, log: &Path, command: &str) -> Result<Applied, String> {
    if let Some(parent) = log.parent() {
        crate::os::private_dir(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let mut open = std::fs::OpenOptions::new();
    let mut file = crate::os::private(open.write(true).create_new(true))
        .open(log)
        .map_err(|e| format!("create {}: {e}", log.display()))?;
    let mut whole = 0;
    let mut write = |text: String| -> Result<(), String> {
        let written = file.write_all(text.as_bytes()).and_then(|_| file.flush());
        if written.is_ok() {
            whole += text.len() as u64;
        } else if let Err(e) = file.set_len(whole) {
            // half an entry makes the whole log unreadable, and with it the undo of what has moved (T-622)
            return Err(format!("shorten {}: {e}", log.display()));
        }
        written.map_err(|e| format!("write {}: {e}", log.display()))
    };
    write(format!(
        "# blik organize log - `blik undo` reverses it (newest first)\ncommand = {}\n\n",
        toml_str(command)
    ))?;
    let mut out = Applied::default();
    let mut image_failed = false;
    'moves: for m in &plan.moves {
        if m.companion && image_failed {
            continue;
        }
        if !m.companion {
            image_failed = false;
        }
        let (Some(from), Some(to)) = (m.from.to_str(), m.to.to_str()) else {
            out.failed
                .push((m.from.clone(), "name is not UTF-8".to_string()));
            image_failed = !m.companion;
            continue;
        };
        // the plan may be minutes old, or a redo's (auditer 46937543)
        if let Err(e) = m.no_link() {
            out.failed.push((m.from.clone(), e));
            image_failed = !m.companion;
            continue;
        }
        // Create missing folders outermost-first and log each, so undo can remove them again.
        if let Some(dir) = m.to.parent() {
            let mut missing = Vec::new();
            let mut d = dir;
            while !d.as_os_str().is_empty() && !fileops::occupied(d) {
                missing.push(d.to_path_buf());
                match d.parent() {
                    Some(p) => d = p,
                    None => break,
                }
            }
            let mut refused = None;
            for dir in missing.iter().rev() {
                match std::fs::create_dir(dir) {
                    Ok(()) => {
                        if let Some(s) = dir.to_str() {
                            let real = real_line(crate::os::real_place(dir));
                            let entry = format!("[[dir]]\npath = {}\n{real}\n", toml_str(s));
                            if let Err(why) = write(entry) {
                                // empty, so nothing is lost with it
                                std::fs::remove_dir(dir).ok();
                                out.failed.push((m.from.clone(), why));
                                break 'moves;
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(e) => {
                        refused = Some(format!("mkdir {}: {e}", dir.display()));
                        break;
                    }
                }
            }
            // T-622: this picture's failure; the run ended here, and nobody was told what it had moved
            if let Some(why) = refused {
                out.failed.push((m.from.clone(), why));
                image_failed = !m.companion;
                continue;
            }
        }
        let go = || {
            m.no_link()
                .and_then(|()| fileops::rename_noclobber(&m.from, &m.to))
        };
        let (real, gone) = crate::os::noting(m.from.parent(), go);
        match gone {
            Ok(()) => {
                let st = Stamp::of(&m.to).unwrap_or(Stamp {
                    len: 0,
                    mtime_s: 0,
                    mtime_ns: 0,
                });
                let noted = write(format!(
                    "[[move]]\nfrom = {}\nto = {}\nlen = {}\nmtime_s = {}\nmtime_ns = {}\n{}\n",
                    toml_str(from),
                    toml_str(to),
                    st.len,
                    st.mtime_s,
                    st.mtime_ns,
                    real_line(real)
                ));
                // what the log does not hold cannot be undone: that file goes back, and the run ends (T-622)
                if let Err(why) = noted {
                    let why = match fileops::rename_noclobber(&m.to, &m.from) {
                        Ok(()) => why,
                        Err(e) => {
                            out.moved += 1;
                            format!("{why}; it is at {} now: {e}", m.to.display())
                        }
                    };
                    out.failed.push((m.from.clone(), why));
                    break;
                }
                out.moved += 1;
            }
            Err(e) => {
                out.failed.push((m.from.clone(), e));
                image_failed = !m.companion;
            }
        }
    }
    if let Err(e) = file.sync_data() {
        out.failed.push((log.to_path_buf(), format!("sync: {e}")));
    }
    Ok(out)
}

/// The folder organize logs live in: `<state>/organize/`.
pub fn log_dir() -> Option<PathBuf> {
    crate::config::state_dir().map(|d| d.join("organize"))
}

/// The run number a log name starts with (`000042-...`), if it has one.
fn log_seq(path: &Path) -> Option<u64> {
    let name = path.file_name()?.to_str()?;
    name.split('-').next()?.parse().ok()
}

/// A new, unused log path `<dir>/<NNNNNN>-<YYYYmmdd-HHMMSS>-<command>.toml`. The leading run number
/// is one more than any log there (undone ones included), so names sort in run order even when two
/// runs fall in the same second - the clock part is for people, the number for `blik undo`.
pub fn new_log_path(dir: &Path, command: &str) -> PathBuf {
    let next = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| log_seq(&e.path()))
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
        + 1;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let stamp = local_time(now)
        .map(|d| format("%Y%m%d-%H%M%S", &d, ""))
        .unwrap_or_else(|| now.to_string());
    let mut seq = next;
    let mut path = dir.join(format!("{seq:06}-{stamp}-{command}.toml"));
    while fileops::occupied(&path) {
        seq += 1;
        path = dir.join(format!("{seq:06}-{stamp}-{command}.toml"));
    }
    path
}

/// The newest log in `dir` that has not been undone yet (highest run number).
pub fn newest_log(dir: &Path) -> Option<PathBuf> {
    let mut logs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "toml")
                && !p.to_string_lossy().ends_with(".undone.toml")
        })
        .collect();
    logs.sort_by_key(|p| log_seq(p).unwrap_or(0));
    logs.pop()
}

/// The result of [`undo`].
#[derive(Debug, Default)]
pub struct Undone {
    pub restored: usize,
    /// Already back at its old name (an earlier, partial undo).
    pub already: usize,
    pub refused: Vec<(PathBuf, String)>,
    pub dirs_removed: usize,
    /// Every move is reversed: the log was renamed to `*.undone.toml`.
    pub complete: bool,
}

/// Reverse the moves of `log`, newest first. A file whose size or mtime changed since the move, or
/// whose old name is taken now, is REFUSED and named - never overwritten, never guessed. Folders the
/// run created are removed once empty. When everything is back, the log becomes `*.undone.toml`;
/// otherwise it stays, and running undo again retries what was refused.
pub fn undo(log: &Path) -> Result<Undone, String> {
    let text = crate::os::read_text(log).map_err(|e| format!("read {}: {e}", log.display()))?;
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("{}: not an organize log ({e})", log.display()))?;
    let entries = |key: &str| -> Vec<toml::Table> {
        table
            .get(key)
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_table().cloned()).collect())
            .unwrap_or_default()
    };
    let mut out = Undone::default();
    for m in entries("move").iter().rev() {
        let (Some(from), Some(to)) = (
            m.get("from").and_then(|v| v.as_str()).map(PathBuf::from),
            m.get("to").and_then(|v| v.as_str()).map(PathBuf::from),
        ) else {
            continue;
        };
        let int = |k: &str| m.get(k).and_then(|v| v.as_integer()).unwrap_or(-1);
        let stamp = Stamp {
            len: int("len") as u64,
            mtime_s: int("mtime_s"),
            mtime_ns: int("mtime_ns") as u32,
        };
        if !fileops::occupied(&to) {
            if fileops::occupied(&from) {
                out.already += 1;
            } else {
                out.refused.push((to, "the file is gone".into()));
            }
            continue;
        }
        if Stamp::of(&to).ok() != Some(stamp) {
            out.refused
                .push((to, "changed since it was moved - left as is".into()));
            continue;
        }
        if fileops::occupied(&from) {
            out.refused.push((
                to,
                format!("{} is taken now - nothing replaced", from.display()),
            ));
            continue;
        }
        // asked before the folder is made and before the file moves (auditer 82a880a6)
        let shared = (from.ancestors()).find(|a| to.starts_with(a));
        let (dir, shared) = (from.parent(), shared.unwrap_or(Path::new("")));
        let there = || dir.map_or(Ok(()), |d| still_there(m, d, shared));
        let back = there().and_then(|()| {
            #[expect(
                let_underscore_drop,
                reason = "the rename below reports a folder that could not be made"
            )]
            let _ = dir.map(std::fs::create_dir_all);
            there()?;
            fileops::rename_noclobber(&to, &from)
        });
        match back {
            Ok(()) => out.restored += 1,
            Err(e) => out.refused.push((to, e)),
        }
    }
    for d in entries("dir").iter().rev() {
        if let Some(p) = d.get("path").and_then(|v| v.as_str()) {
            // remove_dir only removes an EMPTY folder: anything the user put there keeps it.
            let p = Path::new(p);
            if still_there(d, p, p).is_ok() && std::fs::remove_dir(p).is_ok() {
                out.dirs_removed += 1;
            }
        }
    }
    if out.refused.is_empty() {
        let done = log.with_extension("undone.toml");
        std::fs::rename(log, &done).map_err(|e| format!("rename {}: {e}", log.display()))?;
        out.complete = true;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f2_says_the_first_name_what_is_added_the_count_and_the_skipped() {
        let mv = |from: &str, to: &str, companion| Move {
            from: PathBuf::from(from),
            to: PathBuf::from(to),
            companion,
            below: None,
        };
        let mut plan = plan_of(vec![
            mv("/d/P1.jpg", "/d/20261007_143205_P1.jpg", false),
            mv("/d/P1.jpg.xmp", "/d/20261007_143205_P1.jpg.xmp", true),
            mv("/d/P2.jpg", "/d/20261007_143300_P2.jpg", false),
        ]);
        assert_eq!(plan.images, 2);
        let part = |t: &str, lit| (t.to_string(), lit);
        let w = rename_words(&plan).unwrap();
        assert_eq!(w.old, "P1.jpg");
        assert_eq!(
            w.new,
            [part("20261007_143205_", true), part("P1.jpg", false)]
        );
        assert_eq!(w.enter, "Enter renames 2 pictures");
        assert_eq!(w.rest, "+1 companions");
        plan.undated = 1;
        plan.in_place = 2;
        assert_eq!(
            skipped_line(&plan),
            "3 skipped (no capture date 1, already named 2)"
        );
        assert_eq!(
            rename_words(&plan).unwrap().rest,
            "+1 companions, 3 skipped (no capture date 1, already named 2)"
        );
        assert_eq!(rename_words(&Plan::default()), None);
        // the stem gone: what both names share stays plain
        assert_eq!(
            added("DSC_1.jpg", "2026-10-07.jpg"),
            [part("2026-10-07", true), part(".jpg", false)]
        );
        assert_eq!(
            added("a.jpg", "a_2.jpg"),
            [part("a", false), part("_2", true), part(".jpg", false)]
        );
        assert_eq!(skipped_line(&Plan::default()), "");
    }

    #[test]
    fn datefolders_line_counts_the_images_and_the_folders() {
        // T-338: the count line before the second Enter
        let mv = |from: &str, to: &str, companion| Move {
            from: PathBuf::from(from),
            to: PathBuf::from(to),
            companion,
            below: None,
        };
        let mut plan = plan_of(vec![
            mv("/d/a.jpg", "/d/2026/2026-05-03/a.jpg", false),
            mv("/d/a.jpg.xmp", "/d/2026/2026-05-03/a.jpg.xmp", true),
            mv("/d/b.jpg", "/d/2026/2026-05-03/b.jpg", false),
            mv("/d/c.jpg", "/d/2025/2025-12-31/c.jpg", false),
        ]);
        assert_eq!(
            datefolders_line(&plan).as_deref(),
            Some("move 3 files (+1 companions) into 2 folders: 2026/2026-05-03 ...  Enter moves, Esc cancels")
        );
        plan.undated = 1;
        plan.in_place = 1;
        assert!(datefolders_line(&plan)
            .unwrap()
            .contains(", 2 skipped (no capture date 1, already in its folder 1)  Enter"));
        let one = plan_of(vec![mv("/d/a.jpg", "/d/2026/2026-05-03/a.jpg", false)]);
        assert_eq!(
            datefolders_line(&one).as_deref(),
            Some("move 1 file into 1 folder: 2026/2026-05-03  Enter moves, Esc cancels")
        );
        assert_eq!(datefolders_line(&Plan::default()), None);
    }
    use crate::encode::{self, Format, Meta, Settings};

    fn scratch(name: &str) -> crate::testutil::Scratch {
        crate::testutil::Scratch::new("organize", name)
    }

    /// TIFF: IFD0 -> Exif IFD holding one ASCII date `tag` (0x9003 original / 0x9004 digitized).
    fn exif_date(tag: u16, date: &str) -> Vec<u8> {
        let mut t = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
        // IFD0: 1 entry, ExifIFDPointer -> offset 26
        t.extend_from_slice(&1u16.to_le_bytes());
        t.extend_from_slice(&0x8769u16.to_le_bytes());
        t.extend_from_slice(&4u16.to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&26u32.to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        // Exif IFD at 26: 1 entry, ASCII count 20 at offset 44
        t.extend_from_slice(&1u16.to_le_bytes());
        t.extend_from_slice(&tag.to_le_bytes());
        t.extend_from_slice(&2u16.to_le_bytes());
        t.extend_from_slice(&20u32.to_le_bytes());
        t.extend_from_slice(&44u32.to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        t.extend_from_slice(date.as_bytes());
        t.push(0);
        t
    }

    fn photo(dir: &Path, name: &str, exif: Option<Vec<u8>>) -> PathBuf {
        let img = crate::DecodedImage {
            width: 8,
            height: 8,
            rgba: vec![120; 8 * 8 * 4],
        };
        let meta = exif.map(|e| Meta {
            exif: Some(e),
            ..Meta::default()
        });
        let s = Settings {
            quality: 80,
            avif_speed: 10,
            webp_lossless: false,
        };
        let bytes = encode::encode(&img, Format::Jpeg, s, meta.as_ref())
            .unwrap()
            .bytes;
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    fn dated(dir: &Path, name: &str, date: &str) -> PathBuf {
        photo(dir, name, Some(exif_date(0x9003, date)))
    }

    fn inputs(paths: &[PathBuf], base: &Path) -> Vec<Input> {
        paths
            .iter()
            .map(|p| Input {
                path: p.clone(),
                base: base.to_path_buf(),
            })
            .collect()
    }

    /// T-623, the audit's entry 15: each of many pictures of one second began its search for a free name at ` (1)`.
    #[test]
    fn thousands_of_one_second_are_named_at_once() {
        let d = scratch("one-second");
        let first = dated(&d, "a0000.jpg", "2024:05:01 10:00:00");
        let bytes = std::fs::read(&first).unwrap();
        let mut paths = vec![first];
        for i in 1..3_000 {
            paths.push(d.join(format!("a{i:04}.jpg")));
            std::fs::write(&paths[i], &bytes).unwrap();
        }
        // a RAW beside the last: it needs a number of its own only where both names are taken
        std::fs::write(d.join("a2999.cr2"), b"raw").unwrap();
        let kind = Kind::Rename {
            pattern: "%Y-%m-%d".into(),
        };
        let t = std::time::Instant::now();
        let plan = plan(&inputs(&paths, &d), &kind, false, &CompanionRule::builtin());
        let took = t.elapsed();
        println!("{:.0} ms", took.as_secs_f64() * 1000.0);
        let to = |i: usize| plan.moves[i].to.file_name().unwrap().to_str().unwrap();
        assert_eq!(
            [to(0), to(1), to(2_999), to(3_000)],
            [
                "2024-05-01.jpg",
                "2024-05-01 (1).jpg",
                "2024-05-01 (2999).jpg",
                "2024-05-01 (2999).cr2"
            ]
        );
        assert!(took < std::time::Duration::from_secs(1), "{took:?}");
    }

    fn rename_kind() -> Kind {
        Kind::Rename {
            pattern: DEFAULT_RENAME_PATTERN.into(),
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn dates_come_from_original_then_digitized_and_format_fills_the_pattern() {
        let d = scratch("dates");
        let a = dated(&d, "a.jpg", "2026:10:07 14:32:05");
        let b = photo(&d, "b.jpg", Some(exif_date(0x9004, "2025:01:02 03:04:05")));
        let c = photo(&d, "c.jpg", None);
        let da = capture_date(&a).unwrap();
        assert_eq!(
            format(DEFAULT_RENAME_PATTERN, &da, "P1"),
            "20261007_143205_P1"
        );
        assert_eq!(format(DEFAULT_FOLDER_PATTERN, &da, "x"), "2026/2026-10-07");
        assert_eq!(format("%%Y=%Y %q", &da, ""), "%Y=2026 %q");
        assert_eq!(capture_date(&b).unwrap().year, 2025);
        assert_eq!(capture_date(&c), None);
        assert!(mtime_date(&c).is_some_and(|m| m.year >= 2026));
    }

    #[test]
    fn dry_plan_changes_nothing_and_counts_skips() {
        let d = scratch("plan");
        let a = dated(&d, "P1.jpg", "2026:10:07 14:32:05");
        let u = photo(&d, "undated.jpg", None);
        let before = names(&d);
        let p = plan(
            &inputs(&[a.clone(), u.clone()], &d),
            &rename_kind(),
            false,
            &CompanionRule::builtin(),
        );
        assert_eq!(names(&d), before, "planning moves nothing");
        assert_eq!((p.images, p.undated), (1, 1));
        assert_eq!(p.moves[0].to, d.join("20261007_143205_P1.jpg"));
        let p = plan(
            &inputs(&[u], &d),
            &rename_kind(),
            true,
            &CompanionRule::builtin(),
        );
        assert_eq!((p.images, p.undated), (1, 0), "mtime fallback opts in");
    }

    /// T-622: a file has the name of a folder the plan needs. The run ended there with an error, so nothing said what it had
    /// moved, and u took back the action before it. It is that picture's failure, and the others go on.
    #[test]
    fn a_folder_that_cannot_be_made_fails_its_picture_alone() {
        let d = scratch("in-the-way");
        let three = [("a.jpg", "2024"), ("b.jpg", "2025"), ("c.jpg", "2026")]
            .map(|(n, year)| dated(&d, n, &format!("{year}:10:07 14:32:05")));
        std::fs::write(d.join("b.cr2"), b"r").unwrap();
        std::fs::write(d.join("2025"), b"no folder").unwrap();
        let kind = Kind::DateFolders {
            pattern: "%Y/%m".into(),
            root: None,
        };
        let p = plan(&inputs(&three, &d), &kind, false, &CompanionRule::builtin());
        let log = d.join("log.toml");
        let done = apply(&p, &log, "datefolders").unwrap();
        assert_eq!(done.moved, 2);
        let failed: Vec<_> = done.failed.iter().map(|(f, _)| f.clone()).collect();
        assert_eq!(failed, [d.join("b.jpg")]);
        assert!(d.join("2024/10/a.jpg").exists() && d.join("2026/10/c.jpg").exists());
        assert!(d.join("b.jpg").exists() && d.join("b.cr2").exists());
        let back = undo(&log).unwrap();
        assert!(back.complete && back.restored == 2, "{back:?}");
        assert!(three.iter().all(|f| f.exists()));
        crate::testutil::remove_tree(&d);
    }

    /// T-621: two pictures and one RAW of one name. The plan moved the RAW twice, and the run failed at the second time.
    #[test]
    fn a_raw_that_two_pictures_share_is_moved_once() {
        let d = scratch("shared");
        let both = ["P1.jpg", "P1.jpeg"].map(|n| dated(&d, n, "2026:10:07 14:32:05"));
        std::fs::write(d.join("P1.cr2"), b"r").unwrap();
        let rule = CompanionRule::builtin();
        let p = plan(&inputs(&both, &d), &rename_kind(), false, &rule);
        let from: Vec<_> = p.moves.iter().map(|m| m.from.as_path()).collect();
        assert_eq!(from, [&both[0], &d.join("P1.cr2"), &both[1]]);
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn apply_renames_with_companions_logs_and_undo_restores_everything() {
        let d = scratch("roundtrip");
        let a = dated(&d, "P1.jpg", "2026:10:07 14:32:05");
        std::fs::write(d.join("P1.xmp"), b"x").unwrap();
        std::fs::write(d.join("P1.jpg.json"), b"j").unwrap();
        let before = names(&d);
        let p = plan(
            &inputs(&[a], &d),
            &rename_kind(),
            false,
            &CompanionRule::builtin(),
        );
        assert_eq!(p.moves.len(), 3);
        let log = d.join("logs").join("run.toml");
        let r = apply(&p, &log, "rename").unwrap();
        assert_eq!((r.moved, r.failed.len()), (3, 0));
        let after = names(&d);
        for n in [
            "20261007_143205_P1.jpg",
            "20261007_143205_P1.xmp",
            "20261007_143205_P1.jpg.json",
        ] {
            assert!(after.contains(&n.to_string()), "{after:?}");
        }
        // idempotent: a second rename finds nothing to do
        let again = plan(
            &inputs(&[d.join("20261007_143205_P1.jpg")], &d),
            &rename_kind(),
            false,
            &CompanionRule::builtin(),
        );
        assert_eq!((again.images, again.in_place), (0, 1));
        let u = undo(&log).unwrap();
        assert_eq!((u.restored, u.refused.len()), (3, 0));
        assert!(u.complete && d.join("logs/run.undone.toml").is_file());
        let mut restored = names(&d);
        restored.retain(|n| n != "logs");
        let mut expected = before.clone();
        expected.retain(|n| n != "logs");
        assert_eq!(restored, expected);
    }

    #[test]
    fn clashes_get_n_against_disk_and_plan_and_nothing_is_replaced() {
        let d = scratch("clash");
        let a = dated(&d, "P1.jpg", "2026:10:07 14:32:05");
        std::fs::write(d.join("20261007_143205_P1.jpg"), b"precious").unwrap();
        let p = plan(
            &inputs(&[a], &d),
            &rename_kind(),
            false,
            &CompanionRule::none(),
        );
        assert_eq!(p.moves[0].to, d.join("20261007_143205_P1 (1).jpg"));
        // two images planned onto one name (date-only pattern, same second)
        let e = scratch("clash2");
        let x = dated(&e, "x.jpg", "2026:10:07 14:32:05");
        let y = dated(&e, "y.jpg", "2026:10:07 14:32:05");
        let kind = Kind::Rename {
            pattern: "%Y%m%d_%H%M%S".into(),
        };
        let p = plan(&inputs(&[x, y], &e), &kind, false, &CompanionRule::none());
        let tos: Vec<_> = p.moves.iter().map(|m| m.to.clone()).collect();
        assert_eq!(
            tos,
            vec![
                e.join("20261007_143205.jpg"),
                e.join("20261007_143205 (1).jpg")
            ]
        );
        // a file appearing after planning is never replaced
        std::fs::write(e.join("20261007_143205.jpg"), b"late").unwrap();
        let r = apply(&p, &e.join("log.toml"), "rename").unwrap();
        assert_eq!((r.moved, r.failed.len()), (1, 1));
        assert_eq!(
            std::fs::read(e.join("20261007_143205.jpg")).unwrap(),
            b"late"
        );
        assert!(e.join("x.jpg").is_file(), "the refused source stays");
    }

    fn png_bytes() -> Vec<u8> {
        let img = crate::DecodedImage {
            width: 4,
            height: 4,
            rgba: vec![9; 64],
        };
        let s = Settings {
            quality: 80,
            avif_speed: 10,
            webp_lossless: false,
        };
        encode::encode(&img, Format::Png, s, None).unwrap().bytes
    }

    #[test]
    fn fixext_renames_by_content_and_takes_full_name_sidecars() {
        let d = scratch("fixext");
        std::fs::write(d.join("a.jpg"), png_bytes()).unwrap();
        std::fs::write(d.join("a.jpg.xmp"), b"x").unwrap();
        std::fs::write(d.join("a.xmp"), b"same stem").unwrap();
        std::fs::write(d.join("B.JPG"), png_bytes()).unwrap();
        std::fs::write(d.join("B.PNG"), b"taken").unwrap();
        photo(&d, "c.jpeg", None);
        std::fs::write(d.join("d.jpg"), b"not an image").unwrap();
        let files: Vec<PathBuf> = ["a.jpg", "B.JPG", "c.jpeg", "d.jpg"]
            .iter()
            .map(|n| d.join(n))
            .collect();
        let p = plan(
            &inputs(&files, &d),
            &Kind::FixExt,
            false,
            &CompanionRule::builtin(),
        );
        let pairs: Vec<(String, String)> = p
            .moves
            .iter()
            .map(|m| {
                let n = |q: &Path| q.file_name().unwrap().to_string_lossy().into_owned();
                (n(&m.from), n(&m.to))
            })
            .collect();
        assert_eq!(
            pairs,
            [
                ("a.jpg".into(), "a.png".into()),
                ("a.jpg.xmp".into(), "a.png.xmp".into()),
                ("B.JPG".into(), "B (1).PNG".into()),
            ]
        );
        assert_eq!((p.images, p.in_place, p.unknown), (2, 1, 1));
        let log = d.join("log.toml");
        let r = apply(&p, &log, "fixext").unwrap();
        assert_eq!(r.moved, 3);
        assert!(
            d.join("a.xmp").is_file(),
            "same-stem sidecar still matches a.png"
        );
        let again = plan(
            &inputs(&[d.join("a.png")], &d),
            &Kind::FixExt,
            false,
            &CompanionRule::builtin(),
        );
        assert_eq!(
            (again.moves.len(), again.in_place),
            (0, 1),
            "a second run finds it right"
        );
        let u = undo(&log).unwrap();
        assert_eq!(u.restored, 3);
        assert_eq!(
            names(&d),
            [
                "B.JPG",
                "B.PNG",
                "a.jpg",
                "a.jpg.xmp",
                "a.xmp",
                "c.jpeg",
                "d.jpg",
                "log.undone.toml"
            ]
        );
    }

    #[test]
    fn rawsplit_moves_the_raw_half_into_raw_and_undo_brings_it_back() {
        let d = scratch("rawsplit");
        let x = photo(&d, "x.jpg", None);
        std::fs::write(d.join("x.CR2"), b"raw").unwrap();
        std::fs::write(d.join("x.CR2.xmp"), b"raw sidecar").unwrap();
        std::fs::write(d.join("x.xmp"), b"jpeg sidecar").unwrap();
        let y = photo(&d, "y.jpg", None);
        let p = plan(
            &inputs(&[x, y], &d),
            &Kind::RawSplit,
            false,
            &CompanionRule::builtin(),
        );
        let tos: Vec<PathBuf> = p.moves.iter().map(|m| m.to.clone()).collect();
        assert_eq!(tos, [d.join("RAW/x.CR2"), d.join("RAW/x.CR2.xmp")]);
        assert_eq!((p.images, p.in_place), (1, 1));
        let log = d.join("log.toml");
        apply(&p, &log, "rawsplit").unwrap();
        assert_eq!(names(&d.join("RAW")), ["x.CR2", "x.CR2.xmp"]);
        assert!(d.join("x.xmp").is_file(), "the JPEG's own sidecar stays");
        let u = undo(&log).unwrap();
        assert_eq!(u.restored, 2);
        assert!(!d.join("RAW").exists(), "the folder it made is gone again");
        assert!(d.join("x.CR2").is_file() && d.join("x.CR2.xmp").is_file());
    }

    #[test]
    fn datefolders_build_the_tree_and_undo_removes_it_when_empty() {
        let d = scratch("folders");
        let a = dated(&d, "a.jpg", "2026:10:07 14:32:05");
        let b = dated(&d, "b.jpg", "2025:12:31 23:59:59");
        let kind = Kind::DateFolders {
            pattern: DEFAULT_FOLDER_PATTERN.into(),
            root: None,
        };
        let p = plan(&inputs(&[a, b], &d), &kind, false, &CompanionRule::none());
        let log = d.join("log.toml");
        apply(&p, &log, "datefolders").unwrap();
        assert!(d.join("2026/2026-10-07/a.jpg").is_file());
        assert!(d.join("2025/2025-12-31/b.jpg").is_file());
        // already in place: nothing to do
        let again = plan(
            &inputs(&[d.join("2026/2026-10-07/a.jpg")], &d),
            &kind,
            false,
            &CompanionRule::none(),
        );
        assert_eq!(again.in_place, 1);
        let u = undo(&log).unwrap();
        assert_eq!((u.restored, u.dirs_removed), (2, 4));
        assert!(d.join("a.jpg").is_file() && !d.join("2026").exists());
    }

    #[test]
    fn undo_refuses_a_changed_file_and_an_occupied_old_name() {
        let d = scratch("refuse");
        let a = dated(&d, "a.jpg", "2026:10:07 14:32:05");
        let b = dated(&d, "b.jpg", "2026:10:07 14:32:06");
        let p = plan(
            &inputs(&[a, b], &d),
            &rename_kind(),
            false,
            &CompanionRule::none(),
        );
        let log = d.join("log.toml");
        apply(&p, &log, "rename").unwrap();
        std::fs::write(d.join("20261007_143205_a.jpg"), b"edited").unwrap();
        std::fs::write(d.join("b.jpg"), b"new file with the old name").unwrap();
        let u = undo(&log).unwrap();
        assert_eq!((u.restored, u.refused.len()), (0, 2));
        assert!(!u.complete && log.is_file(), "the log stays for a retry");
        assert_eq!(
            std::fs::read(d.join("b.jpg")).unwrap(),
            b"new file with the old name"
        );
    }

    #[test]
    fn newest_log_follows_run_order_and_skips_undone_ones() {
        let d = scratch("logs");
        // same second, alphabetically "datefolders" < "rename": the run number decides
        std::fs::write(d.join("000001-20261007-132019-rename.toml"), "").unwrap();
        std::fs::write(d.join("000002-20261007-132019-datefolders.toml"), "").unwrap();
        std::fs::write(d.join("000003-20261007-140000-rename.undone.toml"), "").unwrap();
        assert_eq!(
            newest_log(&d),
            Some(d.join("000002-20261007-132019-datefolders.toml"))
        );
        let p = new_log_path(&d, "rename");
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("000004-") && name.ends_with("-rename.toml"),
            "{name}"
        );
    }

    /// A little-endian TIFF: IFD0 Make + Model (when given) + ExifIFD pointer; the EXIF IFD with
    /// DateTimeOriginal and LensModel (when given). Values follow the directories.
    fn exif_camera(make: Option<&str>, model: &str, lens: Option<&str>, date: &str) -> Vec<u8> {
        let ascii = |s: &str| {
            let mut v = s.as_bytes().to_vec();
            v.push(0);
            v
        };
        let mut ifd0: Vec<(u16, u16, Vec<u8>)> = Vec::new();
        if let Some(m) = make {
            ifd0.push((0x010F, 2, ascii(m)));
        }
        ifd0.push((0x0110, 2, ascii(model)));
        ifd0.push((0x8769, 4, Vec::new()));
        let mut sub = vec![(0x9003u16, 2u16, ascii(date))];
        if let Some(l) = lens {
            sub.push((0xA434, 2, ascii(l)));
        }
        let dir_len = |n: usize| 2 + n * 12 + 4;
        let exif_at = 8 + dir_len(ifd0.len());
        let data0 = exif_at + dir_len(sub.len());
        let mut t = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
        let mut data = Vec::new();
        for entries in [&ifd0, &sub] {
            t.extend_from_slice(&(entries.len() as u16).to_le_bytes());
            for (tag, kind, value) in entries.iter() {
                t.extend_from_slice(&tag.to_le_bytes());
                t.extend_from_slice(&kind.to_le_bytes());
                if *tag == 0x8769 {
                    t.extend_from_slice(&1u32.to_le_bytes());
                    t.extend_from_slice(&(exif_at as u32).to_le_bytes());
                } else {
                    t.extend_from_slice(&(value.len() as u32).to_le_bytes());
                    t.extend_from_slice(&((data0 + data.len()) as u32).to_le_bytes());
                    data.extend_from_slice(value);
                    if data.len() % 2 == 1 {
                        data.push(0);
                    }
                }
            }
            t.extend_from_slice(&0u32.to_le_bytes());
        }
        assert_eq!(t.len(), data0);
        t.extend_from_slice(&data);
        t
    }

    #[test]
    fn name_safe_keeps_letters_digits_and_joins_the_rest_with_one_dash() {
        assert_eq!(name_safe("FE 24-70mm F2.8 GM"), "FE-24-70mm-F2.8-GM");
        assert_eq!(name_safe("  NIKON CORPORATION  "), "NIKON-CORPORATION");
        assert_eq!(name_safe("a / b\\c"), "a-b-c");
        assert_eq!(name_safe("..hidden."), "hidden");
        assert_eq!(
            name_safe("Olympus M.Zuiko 12-40mm"),
            "Olympus-M.Zuiko-12-40mm"
        );
        assert_eq!(name_safe("ZEISS Batis 2/25"), "ZEISS-Batis-2-25");
        assert_eq!(name_safe(""), "");
    }

    #[test]
    fn tokens_and_the_counter_fill_the_pattern_and_a_second_run_finds_them_named() {
        let d = scratch("tokens");
        let date = "2026:10:07 14:32:05";
        let cam =
            |name: &str, make, lens| photo(&d, name, Some(exif_camera(make, "DC-G9", lens, date)));
        let a = cam(
            "P1.jpg",
            Some("Panasonic"),
            Some("LUMIX G VARIO 12-60/F3.5-5.6"),
        );
        let b = cam("P2.jpg", None, None);
        let undated = photo(&d, "P3.jpg", None);
        let c = cam("P{make}.jpg", Some("Panasonic"), None);
        let kind = Kind::Rename {
            pattern: "%Y%m%d_{make}_{model}_{lens}_{n}_{name}".into(),
        };
        let input = inputs(&[a, b, undated, c], &d);
        let rule = CompanionRule::builtin();
        let p = plan(&input, &kind, false, &rule);
        let to: Vec<String> = p
            .moves
            .iter()
            .map(|m| m.to.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        // the undated one takes no number; a stem that holds `{make}` stays as it is
        assert_eq!(
            to,
            [
                "20261007_Panasonic_DC-G9_LUMIX-G-VARIO-12-60-F3.5-5.6_1_P1.jpg",
                "20261007__DC-G9__2_P2.jpg",
                "20261007_Panasonic_DC-G9__3_P{make}.jpg",
            ]
        );
        assert_eq!(p.undated, 1);
        // the dry run's names are the names the apply gives
        let log = d.join("log.toml");
        let r = apply(&p, &log, "rename").unwrap();
        assert!(r.failed.is_empty(), "{:?}", r.failed);
        let mut want = to.clone();
        want.push("P3.jpg".into());
        want.sort();
        assert_eq!(
            names(&d)
                .into_iter()
                .filter(|n| n != "log.toml")
                .collect::<Vec<_>>(),
            want
        );
        // run again: every image is already named, whatever its number this time
        let again: Vec<PathBuf> = to.iter().map(|n| d.join(n)).collect();
        let p2 = plan(&inputs(&again, &d), &kind, false, &rule);
        assert!(p2.moves.is_empty(), "{:?}", p2.moves);
        assert_eq!(p2.in_place, 3);
    }

    #[test]
    fn the_counter_pads_to_the_input_count_and_genre_comes_from_the_plugin_or_skips() {
        let d = scratch("genre");
        let paths: Vec<PathBuf> = (0..12)
            .map(|i| dated(&d, &format!("p{i:02}.jpg"), "2026:10:07 14:32:05"))
            .collect();
        let kind = Kind::Rename {
            pattern: "{n}_{genre}".into(),
        };
        let rule = CompanionRule::builtin();
        let seen = std::cell::RefCell::new(Vec::new());
        let word = |fields: &str| -> Result<String, String> {
            seen.borrow_mut().push(fields.to_string());
            Ok("Uncategorized Wide".into())
        };
        let p = plan_with(&inputs(&paths, &d), &kind, false, &rule, Some(&word));
        let first = p.moves[0]
            .to
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!(first, "01_Uncategorized-Wide.jpg");
        assert_eq!(p.moves.len(), 12);
        assert_eq!(
            seen.borrow().len(),
            12,
            "the plugin is asked once per image"
        );
        // a date-only EXIF has none of the genre's fields
        assert_eq!(seen.borrow()[0], "");
        let fails = |_: &str| -> Result<String, String> { Err("trap".into()) };
        let p = plan_with(&inputs(&paths, &d), &kind, false, &rule, Some(&fails));
        assert!(p.moves.is_empty());
        assert_eq!((p.no_genre, p.genre_error.as_deref()), (12, Some("trap")));
        // no plugin at all: `{genre}` is empty (the CLI refuses that run before it plans)
        assert!(wants_genre("{genre}") && !wants_genre("{name}"));
    }

    /// auditer d808cbbd, a655fbf6: pictures left the folder through a link named like a year.
    #[cfg(unix)]
    #[test]
    fn no_picture_moves_through_a_link_that_came_with_the_folder() {
        let d = scratch("linked");
        std::fs::create_dir_all(d.join("in")).unwrap();
        std::fs::create_dir_all(d.join("out")).unwrap();
        let inside = d.join("in");
        for name in ["2026", "RAW"] {
            std::os::unix::fs::symlink(d.join("out"), inside.join(name)).unwrap();
        }
        let a = dated(&inside, "a.jpg", "2026:10:07 14:32:05");
        let b = dated(&inside, "b.jpg", "2025:12:31 23:59:59");
        std::fs::write(inside.join("a.CR2"), b"raw").unwrap();
        let folders = |root: Option<PathBuf>| Kind::DateFolders {
            pattern: DEFAULT_FOLDER_PATTERN.into(),
            root,
        };
        let these = inputs(&[a, b], &inside);
        let none = CompanionRule::none();
        let p = plan(&these, &folders(None), false, &none);
        assert_eq!((p.images, p.linked), (1, 1));
        assert!(skipped_line(&p).contains("its folder is a link 1"));
        // a root the user named may be a link
        let p = plan(&these, &folders(Some(inside.join("2026"))), false, &none);
        assert_eq!((p.images, p.linked), (2, 0));
        let p = plan(&these, &Kind::RawSplit, false, &none);
        assert_eq!((p.images, p.linked, p.in_place), (0, 1, 1));
        // auditer 46937543 (T-581): the links came after the plan was made, and before a redo
        for name in ["2026", "RAW"] {
            std::fs::rename(inside.join(name), d.join(name)).unwrap();
        }
        let plans = [folders(None), Kind::RawSplit].map(|k| plan(&these, &k, false, &none));
        for name in ["2026", "RAW"] {
            std::fs::rename(d.join(name), inside.join(name)).unwrap();
        }
        for (i, p) in plans.iter().enumerate() {
            assert_eq!(p.linked, 0);
            let done = apply(&plan_of(p.moves.clone()), &d.join(format!("log{i}")), "x").unwrap();
            assert!(done.failed.iter().any(|(_, e)| e.contains("is a link")));
        }
        assert_eq!(std::fs::read_dir(d.join("out")).unwrap().count(), 0);
    }

    /// auditer 82a880a6: the folder a picture came from became a link after the run, and undo moved the picture through it.
    #[cfg(unix)]
    #[test]
    fn undo_moves_nothing_through_a_link_that_came_after_the_run() {
        let d = scratch("undo-link");
        let (inside, out) = (d.join("in"), d.join("out"));
        std::fs::create_dir_all(inside.join("old/deep")).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        // the user's own way to the pictures may be a link, before and after
        let way = d.join("way");
        std::os::unix::fs::symlink(&inside, &way).unwrap();
        let of = |name: &str| dated(&way, name, "2026:10:07 14:32:05");
        let these = [of("old/a.jpg"), of("old/deep/b.jpg"), of("c.jpg")];
        let kind = Kind::DateFolders {
            pattern: DEFAULT_FOLDER_PATTERN.into(),
            root: None,
        };
        let p = plan(&inputs(&these, &way), &kind, false, &CompanionRule::none());
        let log = d.join("log.toml");
        assert_eq!(apply(&p, &log, "datefolders").unwrap().moved, 3);
        let text = std::fs::read_to_string(&log).unwrap();
        let before: String = (text.lines().filter(|l| !l.starts_with("real = ")))
            .map(|l| format!("{l}\n"))
            .collect();
        std::fs::rename(inside.join("old"), d.join("aside")).unwrap();
        std::os::unix::fs::symlink(&out, inside.join("old")).unwrap();
        // a log of 0.7.0's time and an older one, which knows only the two paths
        for text in [text, before] {
            std::fs::write(&log, text).unwrap();
            let u = undo(&log).unwrap();
            assert_eq!(u.refused.len(), 2, "{:?}", u.refused);
            assert!(!u.complete && std::fs::read_dir(&out).unwrap().count() == 0);
        }
        assert!(inside.join("c.jpg").exists());
        // the folder is back: the rest goes home, one of them into a folder that is made again
        std::fs::remove_file(inside.join("old")).unwrap();
        let u = undo(&log).unwrap();
        assert!(u.complete && u.restored == 2, "{:?}", u.refused);
        assert!(inside.join("old/deep/b.jpg").exists());
    }

    /// auditer 55c289f9 (T-594): a folder whose real name the log cannot hold was taken for one of an older log, and undo
    /// asked less. macOS' disks take no such name.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn undo_refuses_a_folder_whose_place_the_log_could_not_say() {
        use std::os::unix::ffi::OsStrExt;
        let d = scratch("undo-bytes");
        let (real, way) = (d.join(std::ffi::OsStr::from_bytes(b"\xff")), d.join("way"));
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, &way).unwrap();
        let these = [dated(&way, "a.jpg", "2026:10:07 14:32:05")];
        let kind = Kind::DateFolders {
            pattern: DEFAULT_FOLDER_PATTERN.into(),
            root: None,
        };
        let p = plan(&inputs(&these, &way), &kind, false, &CompanionRule::none());
        let log = d.join("log.toml");
        assert_eq!(apply(&p, &log, "datefolders").unwrap().moved, 1);
        let u = undo(&log).unwrap();
        assert_eq!((u.restored, u.dirs_removed, u.complete), (0, 0, false));
        assert!(u.refused[0].1.contains("nobody noted"), "{:?}", u.refused);
        assert!(p.moves[0].to.exists() && !these[0].exists());
    }

    /// T-574: `...jpg` has the stem `..`, so a pattern with `{name}` would leave the folder.
    #[test]
    fn datefolders_never_leaves_the_folder_by_a_file_s_name() {
        let d = scratch("outside");
        let inside = d.join("in");
        std::fs::create_dir_all(&inside).unwrap();
        let odd = dated(&inside, "...jpg", "2026:10:07 14:32:05");
        let good = dated(&inside, "a.jpg", "2026:10:07 14:32:05");
        let kind = Kind::DateFolders {
            pattern: "{name}/%Y".into(),
            root: None,
        };
        let p = plan(
            &inputs(&[odd, good], &inside),
            &kind,
            false,
            &CompanionRule::none(),
        );
        assert_eq!((p.images, p.outside), (1, 1));
        assert_eq!(p.moves[0].to, inside.join("a/2026/a.jpg"));
        assert!(skipped_line(&p).contains("its name leads out of the folder 1"));
    }
}
