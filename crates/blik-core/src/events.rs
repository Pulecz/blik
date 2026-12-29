//! blik's event log (T-399, D-380, DESIGN 43): one line per event in `state_dir()/events.log`, built
//! from numbers and fixed words only, so no file name, path, URL, title or hash can reach a line.
//!
//! A line: `2026-11-26T14:32:05 pid=1234 shown ms=152 fmt=jpeg mp=24.2 ahead=1`. Keys are `&'static
//! str` from blik's own code; a value is a number, or a word that is either `&'static str` from blik's
//! code or a source location stripped to its file name (`main.rs:123`, a panic's place). Every word
//! also passes [`word_ok`] before it is written; a line that fails is not written and the log says so
//! once on stderr. `[log] events` turns it on (D-380: on while blik's version major is 0).
//!
//! Each line is one `write` on a file opened with O_APPEND, under [`MAX_LINE`] bytes, so the lines of
//! the several bliks a controller runs at once never interleave. At [`CAP`] bytes the file moves to
//! `events.log.1` (one old file kept). A write that fails says so once and stops the log for this
//! process; blik goes on (DESIGN 43.2).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The size at which the log moves to `events.log.1` (DESIGN 43.2): 2 MB on disk at most.
pub const CAP: u64 = 1 << 20;
/// A line's bytes at most, its newline included (under PIPE_BUF, one write).
pub const MAX_LINE: usize = 511;
/// The `minute` line's period.
pub const MINUTE: Duration = Duration::from_secs(60);

/// A line's value: numbers, or a word from blik's own code.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Int(i64),
    /// Printed with one decimal (ms, megapixels, a CPU share).
    Num(f64),
    Word(&'static str),
    /// A source location's file name and line, its folders dropped (see [`Val::source`]).
    Place(String),
}

impl Val {
    /// A panic's place in blik's code: the file's last component and the line, `main.rs:123`. The
    /// folders are dropped: a dependency's file sits under the user's home (cargo's registry).
    pub fn source(file: &str, line: u32) -> Val {
        let name = file.rsplit(['/', '\\']).next().unwrap_or("");
        Val::Place(format!("{name}:{line}"))
    }
}

/// A word a line may carry: 1 .. 32 bytes of lowercase ASCII letters, digits and `_ . : -`, never a
/// `/`. The digest's guard holds the same rule (scripts/events-digest.py).
pub fn word_ok(w: &str) -> bool {
    !w.is_empty()
        && w.len() <= 32
        && w.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.:-".contains(&b))
}

/// The event names (DESIGN 43.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Start,
    Shown,
    Video,
    VideoEnd,
    Stall,
    Minute,
    Quit,
    Panic,
}

impl Event {
    pub fn name(self) -> &'static str {
        match self {
            Event::Start => "start",
            Event::Shown => "shown",
            Event::Video => "video",
            Event::VideoEnd => "video_end",
            Event::Stall => "stall",
            Event::Minute => "minute",
            Event::Quit => "quit",
            Event::Panic => "panic",
        }
    }
}

/// A local time to the second, `YYYY-MM-DDTHH:MM:SS`.
pub fn stamp(unix_secs: i64) -> String {
    match crate::organize::local_time(unix_secs) {
        Some(d) => format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            d.year, d.month, d.day, d.hour, d.minute, d.second
        ),
        None => "0000-00-00T00:00:00".to_string(),
    }
}

/// One line, its newline included, or None when a word fails [`word_ok`], a number is not finite or
/// the line passes [`MAX_LINE`].
pub fn line(stamp: &str, pid: u32, ev: Event, fields: &[(&'static str, Val)]) -> Option<String> {
    let mut s = format!("{stamp} pid={pid} {}", ev.name());
    for (k, v) in fields {
        if !word_ok(k) {
            return None;
        }
        let v = match v {
            Val::Int(n) => n.to_string(),
            Val::Num(x) if x.is_finite() => format!("{x:.1}"),
            Val::Num(_) => return None,
            Val::Word(w) if word_ok(w) => (*w).to_string(),
            Val::Place(p) if word_ok(p) => p.clone(),
            Val::Word(_) | Val::Place(_) => return None,
        };
        s.push(' ');
        s.push_str(k);
        s.push('=');
        s.push_str(&v);
    }
    s.push('\n');
    (s.len() <= MAX_LINE).then_some(s)
}

struct Log {
    path: PathBuf,
    file: File,
    pid: u32,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);
/// The window's paints since the last `minute` line (`painted`).
static PAINTS: AtomicU64 = AtomicU64::new(0);

/// Start the log at `dir/events.log` when `on` (`[log] events`), with its `minute` thread; a folder
/// or file that cannot be opened is said once on stderr and leaves the log off. Called once, early in
/// `main`.
pub fn open(on: bool, dir: Option<PathBuf>) {
    if !on {
        return;
    }
    let Some(dir) = dir else {
        eprintln!("blik: event log off: no state folder (set XDG_STATE_HOME or HOME)");
        return;
    };
    let path = dir.join("events.log");
    let file = crate::os::private_dir(&dir).and_then(|()| append(&path));
    match file {
        Ok(file) => {
            if let Ok(mut g) = LOG.lock() {
                *g = Some(Log {
                    path,
                    file,
                    pid: std::process::id(),
                });
            }
            if let Err(e) = std::thread::Builder::new()
                .name("blik-events".into())
                .spawn(minutes)
            {
                eprintln!("blik: event log: no minute lines: {e}");
            }
            // a panic's place in blik's code, then the hook before (Rust's message on stderr)
            let before = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                if let Some(at) = info.location() {
                    // try_lock: a panic inside `emit` itself holds the lock
                    if let Ok(mut g) = LOG.try_lock() {
                        write(
                            &mut g,
                            Event::Panic,
                            &[("at", Val::source(at.file(), at.line()))],
                        );
                    }
                }
                before(info);
            }));
        }
        Err(e) => eprintln!("blik: event log off: {}: {e}", path.display()),
    }
}

fn append(path: &Path) -> std::io::Result<File> {
    crate::os::private(OpenOptions::new().create(true).append(true)).open(path)
}

/// Whether the log is on (a hook can skip its own work when it is not).
pub fn on() -> bool {
    LOG.lock().is_ok_and(|g| g.is_some())
}

/// Write one event now. A line that fails [`line`]'s rules is not written (said on stderr); a write
/// that fails stops the log for this process (said once).
pub fn emit(ev: Event, fields: &[(&'static str, Val)]) {
    if let Ok(mut g) = LOG.lock() {
        write(&mut g, ev, fields);
    }
}

fn write(g: &mut Option<Log>, ev: Event, fields: &[(&'static str, Val)]) {
    let Some(log) = g.as_mut() else {
        return;
    };
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let Some(text) = line(&stamp(secs), log.pid, ev, fields) else {
        eprintln!(
            "blik: event log: a {} line broke its own rules, not written",
            ev.name()
        );
        return;
    };
    if let Err(e) = rotate(log).and_then(|()| log.file.write_all(text.as_bytes())) {
        eprintln!("blik: event log off: {}: {e}", log.path.display());
        *g = None;
    }
}

/// Move a full log to `events.log.1` and start a new one. Only the process whose open file is the one
/// at `path` moves it; one that finds another file there (another blik moved it) opens that one.
fn rotate(log: &mut Log) -> std::io::Result<()> {
    let mine = log.file.metadata()?;
    match std::fs::metadata(&log.path) {
        Ok(m) if crate::os::same_file(&m, &mine) => {
            if m.len() >= CAP {
                std::fs::rename(&log.path, log.path.with_extension("log.1"))?;
                log.file = append(&log.path)?;
            }
        }
        // moved by another blik, or deleted: write to the file now at `path`
        _ => log.file = append(&log.path)?,
    }
    Ok(())
}

/// Count one paint of the window (the `minute` line's `paints`).
pub fn painted() {
    PAINTS.fetch_add(1, Ordering::Relaxed);
}

/// The `minute` thread: RSS, CPU and paints once a minute while the log is on.
fn minutes() {
    let ticks = clock_ticks();
    let mut last = (Instant::now(), cpu_ticks());
    loop {
        std::thread::sleep(MINUTE);
        if !on() {
            return;
        }
        let now = (Instant::now(), cpu_ticks());
        let mut fields = vec![("paints", Val::Int(PAINTS.swap(0, Ordering::Relaxed) as i64))];
        if let Some(mb) = rss_mb() {
            fields.push(("rss_mb", Val::Int(mb)));
        }
        if let (Some(a), Some(b)) = (last.1, now.1) {
            let secs = now.0.duration_since(last.0).as_secs_f64().max(0.001);
            fields.push(("cpu", Val::Num((b - a) as f64 / ticks / secs * 100.0)));
        }
        emit(Event::Minute, &fields);
        last = now;
    }
}

/// The process's user + system CPU ticks (`/proc/self/stat` fields 14 and 15, read after the `)` that
/// ends the name, which may hold spaces; read lossily).
#[cfg(not(target_os = "macos"))]
fn cpu_ticks() -> Option<u64> {
    let raw = std::fs::read(Path::new("/proc/self/stat")).ok()?;
    cpu_ticks_of(&String::from_utf8_lossy(&raw))
}

/// The process's user + system CPU ticks, from what `getrusage` says.
#[cfg(target_os = "macos")]
fn cpu_ticks() -> Option<u64> {
    // SAFETY: a struct of plain numbers, for which zeros are a value
    let mut got: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: a live struct, which the call fills
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut got) } != 0 {
        return None;
    }
    let secs = |t: libc::timeval| t.tv_sec as f64 + f64::from(t.tv_usec) / 1e6;
    Some(((secs(got.ru_utime) + secs(got.ru_stime)) * clock_ticks()) as u64)
}

#[cfg(any(not(target_os = "macos"), test))]
fn cpu_ticks_of(stat: &str) -> Option<u64> {
    let rest = stat.get(stat.rfind(')')? + 1..)?;
    let f: Vec<&str> = rest.split_whitespace().collect();
    // after the name: state is field 3, so utime (14) and stime (15) are at 11 and 12 here
    Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
}

/// Never asked on Windows: `cpu_ticks` reads /proc, so it has no answer there.
#[cfg(windows)]
fn clock_ticks() -> f64 {
    100.0
}

#[cfg(unix)]
fn clock_ticks() -> f64 {
    // SAFETY: sysconf has no preconditions
    let t = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if t > 0 {
        t as f64
    } else {
        100.0
    }
}

/// Not known on Windows: the line goes without it.
#[cfg(windows)]
fn rss_mb() -> Option<i64> {
    None
}

/// The memory in MB, as macOS counts it.
#[cfg(target_os = "macos")]
fn rss_mb() -> Option<i64> {
    crate::os::footprint().map(|b| (b >> 20) as i64)
}

/// The resident set in MB (`/proc/self/statm`'s second field, in pages).
#[cfg(all(unix, not(target_os = "macos")))]
fn rss_mb() -> Option<i64> {
    let raw = std::fs::read(Path::new("/proc/self/statm")).ok()?;
    let pages: i64 = String::from_utf8_lossy(&raw)
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    // SAFETY: sysconf has no preconditions
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    Some(pages * page.max(4096) / (1024 * 1024))
}

/// A picture format's word for a `shown` line, from the file's extension (lowercased, matched
/// against blik's own list; anything else is `other`, so no part of a name reaches the log).
pub fn format_word(ext: Option<&str>) -> &'static str {
    let e = ext.unwrap_or("").to_ascii_lowercase();
    match e.as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => "jpeg",
        "png" => "png",
        "webp" => "webp",
        "gif" => "gif",
        "heic" | "heif" => "heif",
        "avif" => "avif",
        "jxl" => "jxl",
        "tif" | "tiff" => "tiff",
        "bmp" => "bmp",
        "svg" | "svgz" => "svg",
        "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" | "pef" | "srw" => "raw",
        "cbz" | "cbr" | "cb7" | "cbt" => "book",
        "" => "none",
        _ => "other",
    }
}

/// A video codec's word for a `video` line, from mpv's `video-format` (matched against blik's own
/// list; anything else is `other`).
pub fn codec_word(fmt: Option<&str>) -> &'static str {
    let f = fmt.unwrap_or("").to_ascii_lowercase();
    match f.as_str() {
        "h264" => "h264",
        "hevc" | "h265" => "hevc",
        "av1" => "av1",
        "vp9" => "vp9",
        "vp8" => "vp8",
        "mpeg2video" => "mpeg2",
        "mpeg4" => "mpeg4",
        "prores" => "prores",
        "mjpeg" => "mjpeg",
        "theora" => "theora",
        "wmv3" | "vc1" => "vc1",
        "rv40" | "rv30" => "rv",
        "" => "none",
        _ => "other",
    }
}

/// A video's height class for a `video` line: the nearest of 480, 720, 1080, 1440, 2160, 4320 at or
/// above it (0 while unknown).
pub fn height_class(h: Option<i64>) -> i64 {
    match h {
        None | Some(..=0) => 0,
        Some(h) => [480, 720, 1080, 1440, 2160, 4320]
            .into_iter()
            .find(|c| h <= *c)
            .unwrap_or(4320),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_holds_numbers_and_fixed_words_only() {
        let l = line(
            "2026-11-26T14:32:05",
            42,
            Event::Shown,
            &[
                ("ms", Val::Num(152.04)),
                ("fmt", Val::Word("jpeg")),
                ("mp", Val::Num(24.2)),
                ("ahead", Val::Int(1)),
            ],
        );
        assert_eq!(
            l.as_deref(),
            Some("2026-11-26T14:32:05 pid=42 shown ms=152.0 fmt=jpeg mp=24.2 ahead=1\n")
        );
        // a word with a folder, a capital letter or a space is refused, the whole line with it
        for bad in ["a/b", "Photo", "my photo", ""] {
            let leaked: &'static str = Box::leak(bad.to_string().into_boxed_str());
            assert_eq!(
                line("t", 1, Event::Shown, &[("fmt", Val::Word(leaked))]),
                None,
                "{bad}"
            );
        }
        assert_eq!(
            line("t", 1, Event::Stall, &[("ms", Val::Num(f64::NAN))]),
            None
        );
        let long: &'static str = Box::leak("x".repeat(32).into_boxed_str());
        let many: Vec<(&'static str, Val)> = (0..20).map(|_| ("k", Val::Word(long))).collect();
        assert_eq!(line("t", 1, Event::Minute, &many), None, "over MAX_LINE");
    }

    #[test]
    fn a_panic_place_keeps_only_its_file_name() {
        assert_eq!(
            Val::source("/home/user/.cargo/registry/src/x/lib.rs", 7),
            Val::Place("lib.rs:7".into())
        );
        assert_eq!(
            Val::source("crates/blik/src/main.rs", 123),
            Val::Place("main.rs:123".into())
        );
        let l = line(
            "t",
            1,
            Event::Panic,
            &[("at", Val::source("crates/blik/src/main.rs", 9))],
        );
        assert_eq!(l.as_deref(), Some("t pid=1 panic at=main.rs:9\n"));
        // a file name outside the word rule (a capital) refuses the line rather than leak it
        assert_eq!(
            line(
                "t",
                1,
                Event::Panic,
                &[("at", Val::source("src/Main.rs", 9))]
            ),
            None
        );
    }

    #[test]
    fn the_words_come_from_blik_s_own_lists() {
        assert_eq!(format_word(Some("JPG")), "jpeg");
        assert_eq!(format_word(Some("holiday-in-rome")), "other");
        assert_eq!(format_word(None), "none");
        assert_eq!(codec_word(Some("hevc")), "hevc");
        assert_eq!(codec_word(Some("something else")), "other");
        assert_eq!(height_class(Some(1080)), 1080);
        assert_eq!(height_class(Some(1081)), 1440);
        assert_eq!(height_class(Some(9000)), 4320);
        assert_eq!(height_class(None), 0);
    }

    #[test]
    fn cpu_ticks_read_past_a_name_with_spaces_and_parens() {
        let stat = "1234 (blik (a) b) S 1 2 3 4 5 6 7 8 9 10 111 222 13 14";
        assert_eq!(cpu_ticks_of(stat), Some(333));
        assert_eq!(cpu_ticks_of("garbage"), None);
    }

    #[test]
    fn the_log_rotates_at_its_cap_and_follows_a_file_another_blik_moved() {
        let dir = std::env::temp_dir().join(format!("blik-events-test-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.log");
        let mut log = Log {
            path: path.clone(),
            file: append(&path).unwrap(),
            pid: 1,
        };
        // under the cap: nothing moves
        log.file.write_all(b"a\n").unwrap();
        rotate(&mut log).unwrap();
        assert!(!dir.join("events.log.1").exists());
        // at the cap: the full file becomes events.log.1, a new one starts
        log.file.write_all(&vec![b'x'; CAP as usize]).unwrap();
        rotate(&mut log).unwrap();
        log.file.write_all(b"b\n").unwrap();
        assert_eq!(
            std::fs::metadata(dir.join("events.log.1")).unwrap().len(),
            CAP + 2
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"b\n");
        // another blik moved it: this one writes to the new file at `path`, it moves nothing
        std::fs::rename(&path, dir.join("moved")).unwrap();
        std::fs::write(&path, b"").unwrap();
        rotate(&mut log).unwrap();
        log.file.write_all(b"c\n").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"c\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
