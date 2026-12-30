//! The filter's words (T-516, D-423, DESIGN 46.4): `coast rating:>=3 -kind:video date:2024..2026`.
//!
//! The grammar is the media library organizer's where it has the word, so one habit serves both: words beside
//! each other are "and", `-` before one is "not", `|` between two is "or", quotes hold spaces. A word that cannot
//! be read filters nothing and says why.
//!
//! What a word asks of a picture may not be read yet (its header, its XMP file, the screenshot pass). The
//! answer is then `None`, "not known", and stays that through `-`: the picture is shown until it is known.

use std::path::Path;

use crate::organize::{local_time, CaptureDate};
use crate::tracks::{self, Tracks};
use crate::{cell_name, filter};

/// What the filter knows about one picture. An outer `None` is "not read yet", never "there is none".
#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    pub path: &'a Path,
    pub marked: bool,
    pub sidecar: Option<&'a filter::Facts>,
    pub file: Option<&'a FileFacts>,
    pub screenshot: Option<bool>,
}

/// What the filter reads of one file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileFacts {
    pub cell: cell_name::Facts,
    /// A video's languages; None for a picture, and while no word asks for them.
    pub tracks: Option<Tracks>,
}

/// What a filter reads of the pictures, beyond their names and marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub sidecars: bool,
    pub screenshots: bool,
    /// A `stat`.
    pub bytes: bool,
    /// The picture's header.
    pub dims: bool,
    /// EXIF, else the file's time.
    pub taken: bool,
    /// The languages of a video's tracks, with a program run for each.
    pub tracks: bool,
    /// The marks: they change while the filter is on.
    pub marks: bool,
}

impl Needs {
    pub fn file(self) -> bool {
        self.bytes || self.dims || self.taken || self.tracks
    }

    /// Of the file, what either reads.
    pub fn with_file_of(self, o: Needs) -> Needs {
        Needs {
            bytes: self.bytes || o.bytes,
            dims: self.dims || o.dims,
            taken: self.taken || o.taken,
            tracks: self.tracks || o.tracks,
            ..self
        }
    }
}

/// The part of `needs` that stands in the file. Off the window's thread.
pub fn read(path: &Path, needs: Needs, beside: &tracks::Beside) -> FileFacts {
    let cell = cell_name::Facts {
        bytes: needs
            .bytes
            .then(|| std::fs::metadata(path).ok().map(|m| m.len()))
            .flatten(),
        dims: needs
            .dims
            .then(|| {
                crate::sizes::shown_size(path)
                    .or_else(|| crate::stats::facts(path).ok().and_then(|f| f.dims))
            })
            .flatten(),
        taken: needs
            .taken
            .then(|| crate::capture::read(path).map(|c| c.date))
            .flatten(),
    };
    let video = needs.tracks && crate::scan::is_video(path);
    FileFacts {
        cell,
        tracks: video.then(|| tracks::read(path, beside)),
    }
}

/// From one end to the other, each end in or out, either open.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    from: Option<(f64, bool)>,
    to: Option<(f64, bool)>,
}

impl Span {
    fn holds(&self, v: f64) -> bool {
        self.from.is_none_or(|(a, with)| v > a || with && v == a)
            && self.to.is_none_or(|(b, with)| v < b || with && v == b)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Picture,
    Video,
    Raw,
    Gif,
    Screenshot,
    Book,
}

const KINDS: [(&str, Kind); 6] = [
    ("picture", Kind::Picture),
    ("video", Kind::Video),
    ("raw", Kind::Raw),
    ("gif", Kind::Gif),
    ("screenshot", Kind::Screenshot),
    ("book", Kind::Book),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Orient {
    Portrait,
    Landscape,
    Square,
}

const ORIENTS: [(&str, Orient); 3] = [
    ("portrait", Orient::Portrait),
    ("landscape", Orient::Landscape),
    ("square", Orient::Square),
];

/// The five labels a camera or an editor writes; the bar has a dot for each.
pub const LABELS: [&str; 5] = ["red", "yellow", "green", "blue", "purple"];

#[derive(Clone, Debug, PartialEq)]
enum Test {
    Name(String),
    Path(String),
    Rating(Span),
    Rated,
    Label(String),
    Labelled,
    Format(String),
    Kind(Kind),
    /// Days since 1970, the end day out.
    Date(Span),
    Size(Span),
    Res(Span),
    Orient(Orient),
    Marked(bool),
    Audio(tracks::Wanted),
    Subs(tracks::Wanted),
}

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Test(Test),
    Not(Box<Expr>),
    Any(Vec<Expr>),
}

/// A word that could not be read, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub word: String,
    pub why: String,
}

/// A line of filter words, read once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    all: Vec<Expr>,
    pub problems: Vec<Problem>,
}

/// Today, as days since 1970 in local time.
pub fn today() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    local_time(now).map_or(0, |d| day_of(&d))
}

fn day_of(d: &CaptureDate) -> i64 {
    crate::capture::seconds(d).div_euclid(86_400)
}

/// `text` at each blank outside quotes; an open quote runs to the end.
fn words(text: &str) -> Vec<String> {
    split_outside_quotes(text, char::is_whitespace)
}

fn split_outside_quotes(text: &str, at: impl Fn(char) -> bool) -> Vec<String> {
    let mut quoted = false;
    let parts = text.split(|c: char| {
        quoted ^= c == '"';
        !quoted && at(c)
    });
    parts
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

fn unquote(s: &str) -> String {
    s.replace('"', "")
}

/// `key:value` taken apart, the key in small letters. Not a key: `12:30`, `"a:b"`. `marked:`, the word before 0.8.7, is
/// `selected:`.
fn keyed(word: &str) -> Option<(String, &str)> {
    let (key, value) = word.split_once(':')?;
    let is_key = !key.is_empty() && key.chars().all(|c| c.is_ascii_alphabetic());
    let key = is_key.then(|| key.to_ascii_lowercase())?;
    Some((
        if key == "marked" {
            "selected".into()
        } else {
            key
        },
        value,
    ))
}

impl Query {
    /// Read `text`; `today` counts `date:7d` back.
    pub fn parse(text: &str, today: i64) -> Query {
        let mut q = Query::default();
        // a `|` standing alone joins the words beside it; at an end (still being typed) it joins nothing
        let mut runs: Vec<Vec<String>> = Vec::new();
        let mut joined = false;
        for w in words(text) {
            if w.chars().all(|c| c == '|') {
                joined = !runs.is_empty();
                continue;
            }
            match runs.last_mut() {
                Some(run) if joined => run.push(w),
                _ => runs.push(vec![w]),
            }
            joined = false;
        }
        for run in runs {
            let mut any = Vec::new();
            for w in run {
                let (read, why) = read_word(&w, today);
                any.extend(read);
                q.problems.extend(why.map(|why| Problem { word: w, why }));
            }
            match any.len() {
                0 => {}
                1 => q.all.extend(any),
                _ => q.all.push(Expr::Any(any)),
            }
        }
        q
    }

    /// Whether both show the same pictures.
    pub fn same(&self, other: &Query) -> bool {
        self.all == other.all
    }

    /// Nothing in it filters.
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Whether the filter shows this picture; `None` while what it asks is not read.
    pub fn shows(&self, f: &Facts) -> Option<bool> {
        all(self.all.iter().map(|e| e.holds(f)))
    }

    pub fn needs(&self) -> Needs {
        let mut n = Needs::default();
        self.all.iter().for_each(|e| e.needs(&mut n));
        n
    }
}

/// Three answers joined: one no is a no, else one "not known" is that.
fn all(answers: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    let mut known = Some(true);
    for a in answers {
        match a {
            Some(false) => return Some(false),
            None => known = None,
            Some(true) => {}
        }
    }
    known
}

impl Expr {
    fn holds(&self, f: &Facts) -> Option<bool> {
        match self {
            Expr::Test(t) => t.holds(f),
            Expr::Not(e) => e.holds(f).map(|h| !h),
            // one of them: not all of them fail
            Expr::Any(any) => all(any.iter().map(|e| e.holds(f).map(|h| !h))).map(|none| !none),
        }
    }

    fn needs(&self, n: &mut Needs) {
        match self {
            Expr::Not(e) => e.needs(n),
            Expr::Any(any) => any.iter().for_each(|e| e.needs(n)),
            Expr::Test(t) => match t {
                Test::Rating(_) | Test::Rated | Test::Label(_) | Test::Labelled => {
                    n.sidecars = true;
                }
                Test::Kind(Kind::Screenshot) => n.screenshots = true,
                Test::Size(_) => n.bytes = true,
                Test::Res(_) | Test::Orient(_) => n.dims = true,
                Test::Date(_) => n.taken = true,
                Test::Marked(_) => n.marks = true,
                Test::Audio(_) | Test::Subs(_) => n.tracks = true,
                Test::Name(_) | Test::Path(_) | Test::Format(_) | Test::Kind(_) => {}
            },
        }
    }
}

impl Test {
    fn holds(&self, f: &Facts) -> Option<bool> {
        let low = |s: &std::ffi::OsStr| folded(&s.to_string_lossy());
        // the picture has it (`Some`), and it passes
        let of_file = |pass: &dyn Fn(&cell_name::Facts) -> Option<bool>| {
            f.file.map(|facts| pass(&facts.cell).unwrap_or(false))
        };
        let of_tracks = |pass: &dyn Fn(&Tracks) -> bool| match crate::scan::is_video(f.path) {
            true => f
                .file
                .map(|x| pass(x.tracks.as_ref().unwrap_or(&Tracks::default()))),
            false => Some(false),
        };
        match self {
            Test::Name(t) => Some(f.path.file_name().is_some_and(|n| low(n).contains(t))),
            Test::Path(t) => Some(low(f.path.as_os_str()).contains(t)),
            // no star is 0 stars
            Test::Rating(span) => f
                .sidecar
                .map(|s| span.holds(f64::from(s.rating.unwrap_or(0)))),
            Test::Rated => f.sidecar.map(|s| s.rating.is_some_and(|r| r != 0)),
            Test::Label(t) => f
                .sidecar
                .map(|s| s.label.as_ref().is_some_and(|l| l.to_lowercase() == *t)),
            Test::Labelled => f.sidecar.map(|s| s.label.is_some()),
            Test::Format(t) => Some(f.path.extension().is_some_and(|e| format_of(&low(e)) == t)),
            Test::Kind(k) => is_kind(*k, f),
            Test::Date(span) => of_file(&|x| Some(span.holds(day_of(&x.taken?) as f64))),
            Test::Size(span) => of_file(&|x| Some(span.holds(x.bytes? as f64))),
            Test::Res(span) => of_file(&|x| {
                let (w, h) = x.dims?;
                Some(span.holds(f64::from(w.min(h))))
            }),
            Test::Orient(o) => of_file(&|x| {
                let (w, h) = x.dims?;
                Some(
                    *o == match w.cmp(&h) {
                        std::cmp::Ordering::Less => Orient::Portrait,
                        std::cmp::Ordering::Equal => Orient::Square,
                        std::cmp::Ordering::Greater => Orient::Landscape,
                    },
                )
            }),
            Test::Marked(m) => Some(f.marked == *m),
            Test::Audio(w) => of_tracks(&|t| t.has_audio(w)),
            Test::Subs(w) => of_tracks(&|t| t.has_subs(w)),
        }
    }
}

fn is_kind(kind: Kind, f: &Facts) -> Option<bool> {
    let video = crate::scan::is_video(f.path);
    let book = crate::archive::is_book_name(f.path);
    let gif = |e: &std::ffi::OsStr| e.eq_ignore_ascii_case("gif");
    match kind {
        Kind::Picture => Some(!video && !book),
        Kind::Video => Some(video),
        Kind::Book => Some(book),
        Kind::Raw => Some(crate::raw::is_raw_path(f.path)),
        Kind::Gif => Some(f.path.extension().is_some_and(gif)),
        // nobody looks whether a film is a screenshot
        Kind::Screenshot if video || book => Some(false),
        Kind::Screenshot => f.screenshot,
    }
}

/// One name for one format.
fn format_of(ext: &str) -> &str {
    match ext {
        "jpg" | "jpe" | "jfif" => "jpeg",
        "tif" => "tiff",
        other => other,
    }
}

/// One word: its `-`, its alternatives. No test for one that is only begun or cannot be read, and then why not.
fn read_word(word: &str, today: i64) -> (Option<Expr>, Option<String>) {
    let (not, body) = match word.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, word),
    };
    let parts = split_outside_quotes(body, |c| c == '|');
    // `label:red|blue`: a part without a key of its own takes the first one's
    let first = parts.first().and_then(|p| keyed(p)).map(|(k, _)| k);
    let mut any = Vec::new();
    let mut unread = None;
    for p in &parts {
        let (key, read) = match (keyed(p), &first) {
            (Some((key, value)), _) => {
                let read = read_keyed(&key, value.trim_end_matches(':'), today);
                (key, read)
            }
            (None, Some(key)) => (key.clone(), read_keyed(key, p, today)),
            (None, None) => {
                any.push(Expr::Test(Test::Name(folded(&unquote(p)))));
                continue;
            }
        };
        match read {
            Ok(e) => any.push(e),
            // a language nobody knows leaves the other ones standing, as the organizer reads it
            Err(why) if matches!(key.as_str(), "audio" | "subs") => unread = Some(why),
            Err(why) => return (None, Some(why)),
        }
    }
    let one = match any.len() {
        0 => return (None, unread),
        1 => any.remove(0),
        _ => Expr::Any(any),
    };
    let one = if not { Expr::Not(Box::new(one)) } else { one };
    (Some(one), unread)
}

fn read_keyed(key: &str, value: &str, today: i64) -> Result<Expr, String> {
    let known = WORDS.iter().find(|w| w.key == key).ok_or_else(|| {
        format!("no such word; in quotes, \"{key}:{value}\", it is looked for in the name")
    })?;
    let v = folded(&unquote(value));
    if v.is_empty() {
        return Err(format!("needs a value: {}", known.example));
    }
    let pick = |names: &[&str]| format!("one of {}", names.join(", "));
    let test = match key {
        "path" => Test::Path(v),
        "label" => Test::Label(v),
        "format" => Test::Format(format_of(&v).to_string()),
        "rating" => Test::Rating(span(&v, |s| {
            let n = s
                .parse()
                .map_err(|_| "a number of stars, 0 to 5".to_string())?;
            match (0.0..=5.0).contains(&n) {
                true => Ok((n, false)),
                false => Err("stars go from 0 to 5".into()),
            }
        })?),
        "size" => Test::Size(span(&v, size)?),
        "res" => Test::Res(span(&v, |s| match s.parse::<f64>() {
            Ok(n) if n >= 0.0 => Ok((n, false)),
            _ => Err("the smaller side in pixels, res:>=1080".into()),
        })?),
        "date" => Test::Date(days(&v, today)?),
        "kind" => match KINDS.iter().find(|(n, _)| *n == v) {
            Some((_, k)) => Test::Kind(*k),
            None => return Err(pick(&KINDS.map(|k| k.0))),
        },
        "orient" => match ORIENTS.iter().find(|(n, _)| *n == v) {
            Some((_, o)) => Test::Orient(*o),
            None => return Err(pick(&ORIENTS.map(|o| o.0))),
        },
        "selected" => match v.as_str() {
            "yes" => Test::Marked(true),
            "no" => Test::Marked(false),
            _ => return Err(pick(&["yes", "no"])),
        },
        "audio" | "subs" => {
            let wanted = tracks::Wanted::named(&v).ok_or_else(|| {
                format!(
                    "no language '{v}': a code or its English name, {}",
                    known.example
                )
            })?;
            match key {
                "audio" => Test::Audio(wanted),
                _ => Test::Subs(wanted),
            }
        }
        // has, no
        _ => match v.as_str() {
            "rating" => Test::Rated,
            "label" => Test::Labelled,
            _ => return Err(pick(&["rating", "label"])),
        },
    };
    let test = Expr::Test(test);
    Ok(if key == "no" {
        Expr::Not(Box::new(test))
    } else {
        test
    })
}

/// `>=3`, `<3`, `=3`, `3`, `2..4`: the two ends, each read by `value`, which also says whether it had a unit.
fn span(v: &str, value: impl Fn(&str) -> Result<(f64, bool), String>) -> Result<Span, String> {
    if let Some((a, b)) = v.split_once("..") {
        let ((lo, unit_a), (hi, unit_b)) = (value(a)?, value(b)?);
        if unit_a != unit_b {
            return Err("write the unit at both ends, size:1gb..4gb".into());
        }
        if hi < lo {
            return Err("the first is larger than the second".into());
        }
        return Ok(Span {
            from: Some((lo, true)),
            to: Some((hi, true)),
        });
    }
    let (op, rest) = operator(v);
    let n = value(rest)?.0;
    let with = op.ends_with('=');
    Ok(Span {
        from: (op != "<" && op != "<=").then_some((n, with)),
        to: (op != ">" && op != ">=").then_some((n, with)),
    })
}

fn operator(v: &str) -> (&str, &str) {
    [">=", "<=", ">", "<", "="]
        .iter()
        .find_map(|op| v.strip_prefix(op).map(|rest| (*op, rest)))
        .unwrap_or(("=", v))
}

/// Bytes, or with a unit 1024 times each.
fn size(s: &str) -> Result<(f64, bool), String> {
    let (digits, times) = [
        ("kb", 1u64 << 10),
        ("mb", 1 << 20),
        ("gb", 1 << 30),
        ("tb", 1 << 40),
    ]
    .iter()
    .find_map(|(unit, times)| s.strip_suffix(unit).map(|d| (d, Some(*times))))
    .unwrap_or((s, None));
    match digits.parse::<f64>() {
        Ok(n) if n >= 0.0 => Ok((n * times.unwrap_or(1) as f64, times.is_some())),
        _ => Err("a size as 500kb, 5mb or 1.5gb".into()),
    }
}

/// A day, a month or a year: its first day and the first one after it.
fn period(s: &str) -> Option<(i64, i64)> {
    let digits = |s: &str, n: usize| {
        (s.len() == n && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u16>().ok())?
    };
    let mut parts = s.split('-');
    let year = digits(parts.next()?, 4)?;
    let month = parts.next().map(|m| digits(m, 2));
    let day = parts.next().map(|d| digits(d, 2));
    if parts.next().is_some() {
        return None;
    }
    let first = |year: u16, month: u16| {
        day_of(&CaptureDate {
            year,
            month: month as u8,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        })
    };
    let Some(month) = month else {
        return Some((first(year, 1), first(year + 1, 1)));
    };
    let month = month.filter(|m| (1..=12).contains(m))?;
    let next = match month {
        12 => first(year + 1, 1),
        m => first(year, m + 1),
    };
    let start = first(year, month);
    match day {
        None => Some((start, next)),
        Some(day) => {
            let at = start + i64::from(day.filter(|d| *d >= 1)?) - 1;
            (at < next).then_some((at, at + 1))
        }
    }
}

/// `2026`, `2026-10`, `2026-10-14`, with an operator before it, two of them with `..`, or `7d`: the last days
/// with today.
fn days(v: &str, today: i64) -> Result<Span, String> {
    let wrong = || "a day as 2026-10-14, 2026-10 or 2026; 7d is the last 7 days".to_string();
    let span = |from: Option<i64>, to: Option<i64>| Span {
        from: from.map(|d| (d as f64, true)),
        to: to.map(|d| (d as f64, false)),
    };
    if let Some(n) = v.strip_suffix('d').and_then(|n| n.parse::<u16>().ok()) {
        return match n {
            0 => Err(wrong()),
            n => Ok(span(Some(today + 1 - i64::from(n)), Some(today + 1))),
        };
    }
    if let Some((a, b)) = v.split_once("..") {
        let (from, to) = (period(a).ok_or_else(wrong)?, period(b).ok_or_else(wrong)?);
        return match to.1 > from.0 {
            true => Ok(span(Some(from.0), Some(to.1))),
            false => Err("the first day is after the second".into()),
        };
    }
    let (op, rest) = operator(v);
    let (start, end) = period(rest).ok_or_else(wrong)?;
    Ok(match op {
        ">=" => span(Some(start), None),
        ">" => span(Some(end), None),
        "<" => span(None, Some(start)),
        "<=" => span(None, Some(end)),
        _ => span(Some(start), Some(end)),
    })
}

/// A word of the filter, for its list and the manual.
#[derive(Clone, Copy, Debug)]
pub struct Word {
    pub key: &'static str,
    pub example: &'static str,
    pub tells: &'static str,
}

pub const WORDS: [Word; 14] = [
    Word {
        key: "rating",
        example: "rating:>=3",
        tells: "stars, 0 to 5; rating:2..4",
    },
    Word {
        key: "label",
        example: "label:red|blue",
        tells: "the colour label",
    },
    Word {
        key: "kind",
        example: "kind:raw",
        tells: "picture, video, raw, gif, screenshot, book",
    },
    Word {
        key: "date",
        example: "date:2026-10",
        tells: "the day it was taken; date:2024..2026, date:7d",
    },
    Word {
        key: "size",
        example: "size:>5mb",
        tells: "its size on the disk",
    },
    Word {
        key: "res",
        example: "res:>=1080",
        tells: "the smaller side in pixels",
    },
    Word {
        key: "orient",
        example: "orient:portrait",
        tells: "portrait, landscape, square",
    },
    Word {
        key: "format",
        example: "format:png",
        tells: "the file type",
    },
    Word {
        key: "subs",
        example: "subs:en|de",
        tells: "a video's subtitles; any, none, und, unread",
    },
    Word {
        key: "audio",
        example: "audio:japanese",
        tells: "a video's sound tracks; any, none, und, unread",
    },
    Word {
        key: "path",
        example: "path:2024",
        tells: "a text anywhere in the path",
    },
    Word {
        key: "selected",
        example: "selected:yes",
        tells: "yes, no",
    },
    Word {
        key: "has",
        example: "has:label",
        tells: "rating, label: it has any",
    },
    Word {
        key: "no",
        example: "no:rating",
        tells: "rating, label: it has none",
    },
];

/// One entry of the list under the line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// What it writes, `rating:` or `kind:video`'s `video`.
    pub text: String,
    pub tells: String,
    /// The length of what is typed of it so far, which it takes the place of.
    typed: usize,
}

/// What can follow in `line` up to the text cursor: a word while no colon is typed, else the word's values.
pub fn suggest(line: &str) -> Vec<Suggestion> {
    let open_quote = line.matches('"').count() % 2 == 1;
    if open_quote {
        return Vec::new();
    }
    let word = line.rsplit(char::is_whitespace).next().unwrap_or("");
    let bare = word.strip_prefix('-').unwrap_or(word);
    let last = bare.rsplit('|').next().unwrap_or("");
    let key = keyed(last)
        .or_else(|| keyed(bare).filter(|_| last != bare))
        .map(|(k, _)| k);
    let Some(key) = key else {
        let low = last.to_lowercase();
        return WORDS
            .iter()
            .filter(|w| w.key.starts_with(&low) && !last.contains('"'))
            .map(|w| Suggestion {
                text: format!("{}:", w.key),
                tells: format!("{}   {}", w.example, w.tells),
                typed: last.len(),
            })
            .collect();
    };
    let typed = keyed(last).map_or(last, |(_, v)| v);
    let low = typed.to_lowercase();
    if matches!(key.as_str(), "audio" | "subs") {
        return suggest_language(typed);
    }
    let values: Vec<&str> = match key.as_str() {
        "label" => LABELS.to_vec(),
        "kind" => KINDS.iter().map(|k| k.0).collect(),
        "orient" => ORIENTS.iter().map(|o| o.0).collect(),
        "selected" => vec!["yes", "no"],
        "has" | "no" => vec!["rating", "label"],
        _ => Vec::new(),
    };
    values
        .into_iter()
        .filter(|v| v.starts_with(&low) && *v != low)
        .map(|v| Suggestion {
            text: v.to_string(),
            tells: String::new(),
            typed: typed.len(),
        })
        .collect()
}

/// The most languages offered at once.
const LANGUAGES_MOST: usize = 10;

/// `any`, `none`, `und`, `unread`, and once a letter is typed the languages whose code or name begins so.
fn suggest_language(typed: &str) -> Vec<Suggestion> {
    let low = typed.to_lowercase();
    let one = |text: &str, tells: &str| Suggestion {
        text: text.to_string(),
        tells: format!("{text}   {tells}"),
        typed: typed.len(),
    };
    let words = tracks::WORDS
        .iter()
        .filter(|(w, ..)| w.starts_with(&low) && *w != low)
        .map(|(w, _, tells)| one(w, tells));
    let said = tracks::named(typed);
    let begins = |l: &&tracks::Language| {
        !low.is_empty()
            && said.as_deref() != Some(l.code)
            && (l.code.starts_with(&low) || l.name.to_lowercase().starts_with(&low))
    };
    let languages = tracks::languages().iter().filter(begins);
    words
        .chain(languages.take(LANGUAGES_MOST).map(|l| one(l.code, l.name)))
        .collect()
}

impl Suggestion {
    /// `line` (up to the text cursor) with this in it.
    pub fn take(&self, line: &str) -> String {
        let kept = line.len().saturating_sub(self.typed);
        format!("{}{}", line.get(..kept).unwrap_or(line), self.text)
    }
}

/// Whether the word that ends `line` (up to the text cursor) is on its way to one of the filter's: `ra`, `rating:`,
/// `label:gr`. The list then stays as it is, so it does not empty in between. A blank or Enter makes it whole.
pub fn half_typed(line: &str) -> bool {
    let word = line.rsplit(char::is_whitespace).next().unwrap_or("");
    suggest(line).first().is_some_and(|s| s.typed > 0)
        || Query::parse(line, 0)
            .problems
            .iter()
            .any(|p| p.word == word)
}

/// The stars the bar lights: the fewest `rating:` asks for, 0 when it asks for none or for at most some.
pub fn least_stars(line: &str) -> u8 {
    let Some(v) = value(line, "rating") else {
        return 0;
    };
    match read_keyed("rating", &v, 0) {
        Ok(Expr::Test(Test::Rating(Span {
            from: Some((n, with)),
            ..
        }))) => {
            let least = if with { n.ceil() } else { n.floor() + 1.0 };
            least.clamp(0.0, 5.0) as u8
        }
        _ => 0,
    }
}

/// `line` with one star more asked for: 1 or more, 2, ... 5, then the word goes.
pub fn one_star_more(line: &str) -> String {
    let next = match least_stars(line) {
        5.. => None,
        n => Some(format!(">={}", n + 1)),
    };
    with_value(line, "rating", next.as_deref())
}

/// The value `line` gives `key` in a word of its own without `-`: what the bar's icons show as lit.
pub fn value(line: &str, key: &str) -> Option<String> {
    let of = |w: &String| {
        keyed(w)
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.to_string())
    };
    words(line).iter().find_map(of)
}

/// `line` with `key:value` in the place of the word that has `key` now, at the end when none has; without a
/// value the word goes.
pub fn with_value(line: &str, key: &str, value: Option<&str>) -> String {
    let mut new = value.map(|v| format!("{key}:{v}"));
    let mut out = Vec::new();
    for w in words(line) {
        match keyed(&w) {
            Some((k, _)) if k == key => out.extend(new.take()),
            _ => out.push(w),
        }
    }
    out.extend(new);
    out.join(" ")
}

/// Whether `one` is among the alternatives `line` gives `key`.
pub fn has_alternative(line: &str, key: &str, one: &str) -> bool {
    value(line, key).is_some_and(|v| v.split('|').any(|a| a.eq_ignore_ascii_case(one)))
}

/// `line` with `one` put among `key`'s alternatives, or taken out when it is there.
pub fn with_alternative(line: &str, key: &str, one: &str) -> String {
    let now = value(line, key).unwrap_or_default();
    let mut alts: Vec<&str> = now.split('|').filter(|a| !a.is_empty()).collect();
    let before = alts.len();
    alts.retain(|a| !a.eq_ignore_ascii_case(one));
    if alts.len() == before {
        alts.push(one);
    }
    let v = alts.join("|");
    with_value(line, key, Some(v.as_str()).filter(|v| !v.is_empty()))
}

/// `s` in small letters, a letter and its accent as one sign: on macOS names have them apart, and the keyboard does not.
fn folded(s: &str) -> String {
    #[cfg(target_os = "macos")]
    if !s.is_ascii() {
        let s = objc2_foundation::NSString::from_str(s);
        return (s.precomposedStringWithCanonicalMapping().to_string()).to_lowercase();
    }
    s.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-22.
    const TODAY: i64 = 20_809;

    fn date(year: u16, month: u8, day: u8) -> CaptureDate {
        CaptureDate {
            year,
            month,
            day,
            hour: 13,
            minute: 5,
            second: 9,
        }
    }

    struct Pic {
        path: &'static str,
        side: filter::Facts,
        file: FileFacts,
        marked: bool,
        shot: Option<bool>,
    }

    fn pic(path: &'static str) -> Pic {
        Pic {
            path,
            side: filter::Facts::default(),
            file: FileFacts {
                cell: cell_name::Facts {
                    bytes: Some(3 << 20),
                    dims: Some((4000, 3000)),
                    taken: Some(date(2026, 10, 14)),
                },
                tracks: None,
            },
            marked: false,
            shot: Some(false),
        }
    }

    impl Pic {
        fn rated(mut self, stars: i32) -> Pic {
            self.side.rating = Some(stars);
            self
        }
        fn labelled(mut self, label: &str) -> Pic {
            self.side.label = Some(label.into());
            self
        }
        fn facts(&self) -> Facts<'_> {
            Facts {
                path: Path::new(self.path),
                marked: self.marked,
                sidecar: Some(&self.side),
                file: Some(&self.file),
                screenshot: self.shot,
            }
        }
    }

    fn ok(line: &str) -> Query {
        let q = Query::parse(line, TODAY);
        assert_eq!(q.problems, [], "{line}");
        q
    }

    fn shows(line: &str, p: &Pic) -> bool {
        ok(line)
            .shows(&p.facts())
            .unwrap_or_else(|| panic!("{line}: not known"))
    }

    fn why(line: &str) -> String {
        let q = Query::parse(line, TODAY);
        assert!(q.is_empty(), "{line} filters nothing");
        assert_eq!(q.problems.len(), 1, "{line}: {:?}", q.problems);
        q.problems[0].why.clone()
    }

    #[test]
    fn today_is_the_day_the_tests_count_from() {
        assert_eq!(day_of(&date(2026, 12, 22)), TODAY);
        assert!(today() > 20_000);
    }

    #[test]
    fn a_video_by_its_languages() {
        let list = |l: &[&str]| l.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        let video = |audio: &[&str], subs: &[&str], files: &[&str]| {
            let mut p = pic("/v/clip.mkv");
            p.file.tracks = Some(Tracks {
                read: true,
                audio: list(audio),
                subs: list(subs),
                files: list(files),
                ..Tracks::default()
            });
            p
        };
        let mut broken = pic("/v/broken.mkv");
        broken.file.tracks = Some(Tracks {
            files: list(&["de"]),
            ..Tracks::default()
        });
        let all = [
            video(&["ja"], &["en"], &[]),
            video(&["en"], &["fr", ""], &[]),
            video(&[""], &[], &[]),
            video(&[], &[], &[]),
            video(&["pt-br"], &[], &["pt"]),
            broken,
            pic("/v/photo.jpg"),
        ];
        // the media library organizer's own cases (its TestTrackTokens)
        for (line, want) in [
            ("subs:en", "0"),
            ("subs:eng", "0"),
            ("subs:English", "0"),
            ("subs:fr", "1"),
            ("subs:de", "5"),
            ("subs:pt", "4"),
            ("audio:pt", "4"),
            ("audio:pt-br", "4"),
            ("subs:pt-br", ""),
            ("subs:en|fr", "01"),
            ("subs:en|subs:fr", "01"),
            ("subs:und", "1"),
            ("subs:any", "0145"),
            ("subs:none", "23"),
            ("subs:none|en", "023"),
            ("subs:unread", "5"),
            ("-subs:en", "123456"),
            ("-subs:any", "236"),
            ("-subs:none", "01456"),
            ("audio:ja -audio:en", "0"),
            ("audio:none", "3"),
            ("audio:any", "0124"),
            ("subs:en | subs:de", "05"),
        ] {
            let q = ok(line);
            assert!(q.needs().tracks && q.needs().file(), "{line}");
            let got: String = (0..all.len())
                .filter(|i| q.shows(&all[*i].facts()).unwrap())
                .map(|i| i.to_string())
                .collect();
            assert_eq!(got, want, "{line}");
        }
        // a value that names no language filters nothing and says so, the ones beside it stand
        assert!(why("subs:klingonish").contains("klingonish"));
        assert!(why("audio:").contains("needs a value"));
        let q = Query::parse("subs:klingonish|en", TODAY);
        assert_eq!(q.problems.len(), 1);
        assert!(q.same(&ok("subs:en")));
        // not read yet: a video is shown, a picture is known
        let waits = |p: &Pic, line: &str| {
            ok(line).shows(&Facts {
                file: None,
                ..p.facts()
            })
        };
        assert_eq!(waits(&all[0], "subs:en"), None);
        assert_eq!(waits(&all[0], "-subs:unread"), None);
        assert_eq!(waits(&all[6], "subs:en"), Some(false));
    }

    #[test]
    fn languages_are_offered_by_code_and_name() {
        let texts = |line: &str| {
            let s = suggest(line);
            s.iter().map(|s| s.text.clone()).collect::<Vec<_>>()
        };
        assert_eq!(texts("subs:"), ["any", "none", "und", "unread"]);
        assert_eq!(texts("subs:ger"), [""; 0], "named: nothing to offer");
        assert_eq!(texts("subs:germ"), ["de"]);
        assert_eq!(texts("-audio:en|jap"), ["ja"]);
        assert_eq!(texts("subs:e").first().map(String::as_str), Some("en"));
        assert!(texts("subs:s").len() <= LANGUAGES_MOST);
        let s = suggest("coast subs:germ");
        assert_eq!(s[0].take("coast subs:germ"), "coast subs:de");
        assert_eq!(s[0].tells, "de   German");
        assert!(half_typed("subs:germ") && !half_typed("subs:german") && !half_typed("subs:de"));
    }

    #[test]
    fn words_are_and_a_bar_is_or_a_dash_is_not() {
        let p = pic("/p/Coast Walk 01.jpg");
        for (line, want) in [
            ("coast", true),
            ("coast walk", true),
            ("coast beach", false),
            ("coast|beach", true),
            ("beach | coast", true),
            ("beach | coast walk", true),
            ("beach | coast hill", false),
            ("-beach", true),
            ("-coast", false),
            ("-coast|beach", false),
            ("-beach|hill", true),
            ("-coast | walk", true),
            ("\"coast walk\"", true),
            ("\"walk coast\"", false),
            ("-\"coast walk\"", false),
            // still being typed: nothing yet
            ("coast|", true),
            ("coast |", true),
            ("| coast", true),
            ("coast -", true),
            ("coast \"wal", true),
            ("", true),
        ] {
            assert_eq!(shows(line, &p), want, "{line}");
        }
        assert!(ok("").is_empty() && ok(" | ").is_empty() && ok("-").is_empty());
        assert!(!ok("coast").is_empty());
    }

    #[test]
    fn stars_as_the_organizer_reads_them() {
        let (none, four, out) = (
            pic("/a.jpg"),
            pic("/a.jpg").rated(4),
            pic("/a.jpg").rated(-1),
        );
        for (line, want) in [
            ("rating:4", [false, true, false]),
            ("-rating:4", [true, false, true]),
            ("rating:>=4", [false, true, false]),
            ("rating:>4", [false, false, false]),
            ("rating:<3.5", [true, false, true]),
            ("rating:>0", [false, true, false]),
            ("rating:0", [true, false, false]),
            ("rating:2..4", [false, true, false]),
            ("rating:5|4", [false, true, false]),
            ("has:rating", [false, true, true]),
            ("no:rating", [true, false, false]),
        ] {
            let got = [&none, &four, &out].map(|p| shows(line, p));
            assert_eq!(got, want, "{line}");
        }
        for line in [
            "rating:9",
            "rating:>=6",
            "rating:x",
            "rating:4..2",
            "rating:",
        ] {
            assert!(!why(line).is_empty(), "{line}");
        }
    }

    #[test]
    fn labels_kinds_formats_and_marks() {
        let red = pic("/p/a.JPG").labelled("Red");
        assert!(shows("label:red", &red) && shows("label:blue|RED", &red));
        assert!(!shows("label:blue", &red) && shows("has:label", &red) && !shows("no:label", &red));
        assert!(shows("label:\"to do\"", &pic("/a.jpg").labelled("To Do")));
        assert!(
            shows("format:jpg", &red) && shows("format:jpeg", &red) && !shows("format:png", &red)
        );
        assert!(shows("format:png|jpg", &red));
        for (path, kinds) in [
            ("/a.jpg", vec!["picture"]),
            ("/a.gif", vec!["picture", "gif"]),
            ("/a.CR2", vec!["picture", "raw"]),
            ("/a.mp4", vec!["video"]),
            ("/a.cbz", vec!["book"]),
        ] {
            let got: Vec<&str> = KINDS
                .iter()
                .map(|k| k.0)
                .filter(|k| shows(&format!("kind:{k}"), &pic(path)))
                .collect();
            assert_eq!(got, kinds, "{path}");
        }
        let mut shot = pic("/a.png");
        shot.shot = Some(true);
        assert!(shows("kind:screenshot", &shot) && !shows("-kind:screenshot", &shot));
        shot.marked = true;
        assert!(shows("selected:yes", &shot) && !shows("selected:no", &shot));
        assert!(why("kind:film").starts_with("one of picture, video"));
        assert!(shows("marked:yes", &shot), "the word before 0.8.7");
        assert!(has_alternative("marked:yes", "selected", "yes"));
        assert_eq!(why("selected:maybe"), "one of yes, no");
    }

    #[test]
    fn sizes_and_sides() {
        let p = pic("/a.jpg"); // 3 MB, 4000 x 3000
        for (line, want) in [
            ("size:>2mb", true),
            ("size:>500MB", false),
            ("size:3mb", true),
            ("size:1mb..4mb", true),
            ("size:<=3145728", true),
            ("res:>=1080", true),
            ("res:>=3001", false),
            ("res:3000", true),
            ("orient:landscape", true),
            ("orient:portrait", false),
            ("orient:portrait|square", false),
        ] {
            assert_eq!(shows(line, &p), want, "{line}");
        }
        assert!(why("size:1..4gb").contains("both ends"));
        assert!(why("size:5m").contains("5mb"));
        assert!(why("res:hd").contains("1080"));
    }

    #[test]
    fn days_months_years() {
        let p = pic("/a.jpg"); // 2026-10-14
        for (line, want) in [
            ("date:2026", true),
            ("date:2026-10", true),
            ("date:2026-10-14", true),
            ("date:2026-10-13", false),
            ("date:2024..2026", true),
            ("date:2026-01..2026-10", true),
            ("date:2026-01..2026-09", false),
            ("date:>=2026-10-14", true),
            ("date:>2026-10", false),
            ("date:<2026-10-14", false),
            ("date:<=2026-10", true),
            ("date:70d", true),
            ("date:69d", false),
        ] {
            assert_eq!(shows(line, &p), want, "{line}");
        }
        for line in [
            "date:2026-13",
            "date:2026-02-30",
            "date:26",
            "date:2026-1",
            "date:0d",
            "date:2026..2025",
            "date:2026-10-14-1",
        ] {
            assert!(!why(line).is_empty(), "{line}");
        }
        assert_eq!(period("2024-02-29").map(|p| p.1 - p.0), Some(1));
        assert_eq!(period("2024").map(|p| p.1 - p.0), Some(366));
        assert_eq!(period("2026-12").map(|p| p.1 - p.0), Some(31));
    }

    #[test]
    fn a_word_that_cannot_be_read_filters_nothing_the_others_do() {
        let q = Query::parse("coast ratng:3 size:big", TODAY);
        let words: Vec<&str> = q.problems.iter().map(|p| p.word.as_str()).collect();
        assert_eq!(words, ["ratng:3", "size:big"]);
        assert_eq!(q.shows(&pic("/coast.jpg").facts()), Some(true));
        assert_eq!(q.shows(&pic("/hill.jpg").facts()), Some(false));
        // a colon inside a name is no word
        assert!(shows("12:30", &pic("/at 12:30.png")));
        assert!(shows("\"a:b\"", &pic("/a:b.png")));
        // a sentence's colon is copied along
        assert!(shows("format:jpg:", &pic("/a.jpg")));
        assert!(shows("path:p/2024 A", &pic("/P/2024/a.jpg")));
    }

    /// The organizer's reader went into a group that nothing opened until its stack was full (its round 0439).
    #[test]
    fn a_parenthesis_and_a_row_of_dashes_are_text() {
        assert!(shows("a) | b", &pic("/x (a).jpg")));
        assert!(!shows("a) | b", &pic("/x a.jpg")));
        assert!(shows("@A) | @B", &pic("/@b.jpg")));
        let long = "(".repeat(100_000) + &"-".repeat(100_000) + &"|(".repeat(100_000);
        assert!(!shows(&long, &pic("/a.jpg")));
    }

    #[test]
    fn what_is_not_read_yet_stays_shown_through_not_and_or() {
        let p = pic("/coast.jpg");
        let blank = Facts {
            sidecar: None,
            file: None,
            screenshot: None,
            ..p.facts()
        };
        for line in [
            "rating:3",
            "-rating:3",
            "date:2026",
            "size:>1kb",
            "-kind:screenshot",
        ] {
            assert_eq!(ok(line).shows(&blank), None, "{line}");
        }
        // what is known decides where it can
        assert_eq!(ok("hill rating:3").shows(&blank), Some(false));
        assert_eq!(ok("coast rating:3").shows(&blank), None);
        assert_eq!(ok("coast | rating:3").shows(&blank), Some(true));
        assert_eq!(ok("hill | rating:3").shows(&blank), None);
        // read, and there is none: a no, and with a dash a yes
        let mut bare = pic("/a.svg");
        bare.file = FileFacts::default();
        assert!(!shows("res:>=10", &bare) && shows("-res:>=10", &bare));
        assert!(!shows("orient:portrait", &bare) && shows("-orient:portrait", &bare));
    }

    #[test]
    fn a_filter_reads_only_what_its_words_ask() {
        let n = |line| ok(line).needs();
        assert_eq!(n("coast kind:raw format:png path:x"), Needs::default());
        assert!(n("rating:3").sidecars && n("-label:red | x").sidecars && n("no:label").sidecars);
        assert!(n("size:1kb").bytes && !n("size:1kb").taken && n("size:1kb").file());
        assert!(n("orient:square").dims && n("date:7d").taken && n("-kind:screenshot").screenshots);
        assert!(!n("rating:3").file());
        assert!(n("-selected:yes").marks && !n("coast").marks);
        let both = n("size:1kb rating:3").with_file_of(n("date:7d"));
        assert!(both.bytes && both.taken && both.sidecars && !both.dims);
    }

    #[test]
    fn an_icon_writes_its_word_and_reads_it_back() {
        let l = with_value("coast", "rating", Some(">=3"));
        assert_eq!(l, "coast rating:>=3");
        assert_eq!(
            with_value("rating:1 coast", "rating", Some(">=4")),
            "rating:>=4 coast"
        );
        assert_eq!(with_value(&l, "rating", None), "coast");
        assert_eq!(value(&l, "rating").as_deref(), Some(">=3"));
        assert_eq!(value("-rating:3", "rating"), None, "a not is no lit star");
        let l = with_alternative("coast", "label", "red");
        let l = with_alternative(&l, "label", "blue");
        assert_eq!(l, "coast label:red|blue");
        assert!(has_alternative(&l, "label", "Blue") && !has_alternative(&l, "label", "green"));
        let l = with_alternative(&l, "label", "red");
        assert_eq!(l, "coast label:blue");
        assert_eq!(with_alternative(&l, "label", "blue"), "coast");
        assert_eq!(
            with_value("\"a b\" -c", "selected", Some("yes")),
            "\"a b\" -c selected:yes"
        );
    }

    #[test]
    fn a_word_on_its_way_is_half_typed() {
        for line in [
            "coast ra",
            "rating",
            "rating:",
            "rating:>=",
            "rating:2..",
            "-ki",
            "coast|si",
            "label:red|b",
            "kind:vi",
            "date:2026-1",
        ] {
            assert!(half_typed(line), "{line}");
        }
        for line in [
            "",
            "coast",
            "coast ",
            "rating ",
            "rating:9 ",
            "rating:>=3",
            "label:red",
            "label:red|",
            "label:mine",
            "kind:video",
            "\"two s",
            "ratng:3 coast",
        ] {
            assert!(!half_typed(line), "{line}");
        }
        assert!(ok("a  rating:3").same(&ok("a rating:3")) && !ok("a").same(&ok("b")));
    }

    #[test]
    fn a_star_more_goes_round() {
        let mut line = String::from("coast");
        let mut seen = Vec::new();
        for _ in 0..6 {
            line = one_star_more(&line);
            seen.push((line.clone(), least_stars(&line)));
        }
        let want: Vec<(String, u8)> = (1..=5)
            .map(|n| (format!("coast rating:>={n}"), n))
            .chain([("coast".to_string(), 0)])
            .collect();
        assert_eq!(seen, want);
        for (line, lit) in [
            ("rating:3", 3),
            ("rating:>3", 4),
            ("rating:2..4", 2),
            ("rating:<3", 0),
            ("rating:x", 0),
            ("rating:>=3.5", 4),
        ] {
            assert_eq!(least_stars(line), lit, "{line}");
        }
    }

    #[test]
    fn the_list_offers_words_then_values() {
        let texts = |line| -> Vec<String> { suggest(line).into_iter().map(|s| s.text).collect() };
        assert_eq!(texts("").len(), WORDS.len());
        assert_eq!(texts("coast ra"), ["rating:"]);
        assert_eq!(texts("coast -o"), ["orient:"]);
        assert_eq!(
            texts("kind:"),
            ["picture", "video", "raw", "gif", "screenshot", "book"]
        );
        assert_eq!(texts("kind:vi"), ["video"]);
        assert_eq!(texts("label:red|b"), ["blue"]);
        assert_eq!(texts("label:red"), Vec::<String>::new(), "it is whole");
        assert_eq!(texts("\"ra"), Vec::<String>::new());
        assert_eq!(texts("xyz"), Vec::<String>::new());
        let take = |line: &str| suggest(line)[0].take(line);
        assert_eq!(take("coast ra"), "coast rating:");
        assert_eq!(take("label:red|b"), "label:red|blue");
        assert_eq!(take("-kind:sc"), "-kind:screenshot");
    }

    #[test]
    fn every_word_has_an_example_that_reads() {
        for w in WORDS {
            assert!(ok(w.example).shows(&pic("/a.jpg").facts()).is_some());
            assert!(w.example.starts_with(&format!("{}:", w.key)));
        }
    }
}
