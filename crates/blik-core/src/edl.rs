//! mpv EDL files (T-157, D-211): a list of ranges from other videos that libmpv plays back to back as
//! one video. libmpv never reads such a file itself (T-564, D-463): blik reads it, refuses what it does
//! not know, and hands over a list it wrote on its own, so the two cannot read one line differently.

use std::io::Read;
use std::path::{Path, PathBuf};

/// The first line of every mpv EDL file (mpv's DOCS/edl-mpv.rst).
pub const HEADER: &str = "# mpv EDL v0";

/// The most of an EDL blik reads: a marker session of a few hundred ranges is a few KiB.
pub const MAX_BYTES: u64 = 1024 * 1024;

/// The most blik writes: libmpv reads a million bytes of a list.
const MAX_WRITTEN: usize = 1_000_000;

/// The most files an EDL may name: each is opened to be looked at.
const MAX_FILES: usize = 1000;

/// The most ranges.
const MAX_RANGES: usize = 10_000;

/// The longest time in a list, in seconds (over 30 years).
const MAX_SECS: f64 = 1e9;

/// Why the file tools and `blik sheet` refuse an EDL.
pub const NOT_A_FILE: &str = "an EDL is a list of ranges, not a video file";

/// Whether `p` names an EDL by its extension (case-insensitive).
pub fn is_edl(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("edl"))
}

/// Read `path` and refuse it unless libmpv may play it: Ok, or the reason in a few words.
pub fn check(path: &Path) -> Result<(), String> {
    own_list(path).map(|_| ())
}

/// blik's own copy of the list `path` for libmpv, in a folder only this user can write to. The name stays the
/// list's, since mpv shows it as the title; the folder is one per list, so mpv finds its place in it again.
pub fn own_copy(path: &Path) -> Result<PathBuf, String> {
    use std::hash::{Hash, Hasher};
    let list = own_list(path)?;
    let failed = |e: std::io::Error| format!("EDL: blik's copy of the list: {e}");
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::path::absolute(path).map_err(failed)?.hash(&mut h);
    let dir = crate::os::run_dir().map_err(failed)?;
    let dir = dir.join(format!("edl-{:016x}", h.finish()));
    crate::os::private_dir(&dir).map_err(failed)?;
    let copy = dir.join(path.file_name().unwrap_or("list.edl".as_ref()));
    if crate::os::read_file(&copy).is_ok_and(|held| held == list) {
        return Ok(copy);
    }
    // another blik may play the same list: it sees the old copy or the new one, never half of one
    let new = dir.join(format!(
        ".{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    crate::os::private(
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true),
    )
    .open(&new)
    .and_then(|mut f| std::io::Write::write_all(&mut f, &list))
    .and_then(|()| std::fs::rename(&new, &copy))
    .map_err(failed)?;
    Ok(copy)
}

/// The list blik wrote for the one at `path`.
fn own_list(path: &Path) -> Result<Vec<u8>, String> {
    let mut open = std::fs::OpenOptions::new();
    let f = crate::os::never_waits(open.read(true)).open(path);
    let f = f.map_err(|e| format!("EDL: {e}"))?;
    if !f.metadata().is_ok_and(|m| m.is_file()) {
        return Err("EDL: no regular file".into());
    }
    let mut bytes = Vec::new();
    f.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("EDL: {e}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(format!("EDL over {} KiB", MAX_BYTES / 1024));
    }
    let entries = parse(&bytes)?;
    let folder = std::path::absolute(path).map_err(|e| format!("EDL: {e}"))?;
    let folder = folder.parent().unwrap_or(Path::new(""));
    let mut seen = std::collections::HashSet::new();
    for entry in &entries {
        if let Entry::Range(r) = entry {
            let file = r.at(folder)?;
            if seen.insert(file.clone()) {
                if seen.len() > MAX_FILES {
                    return Err(format!("the EDL names more than {MAX_FILES} files"));
                }
                a_video(&file)?;
            }
        }
    }
    let out = write(&entries, folder)?;
    if out.len() > MAX_WRITTEN {
        return Err("the EDL is too long".into());
    }
    Ok(out)
}

/// The rules of `check` that need no other file.
pub fn check_text(bytes: &[u8]) -> Result<(), String> {
    parse(bytes).map(|_| ())
}

/// One entry of a list as blik understands it.
#[derive(Debug, PartialEq)]
enum Entry<'a> {
    /// `!new_stream`, `!no_clip`, `!no_chapters`: words about the ranges after them.
    About(&'static str),
    Range(Range<'a>),
}

#[derive(Debug, PartialEq)]
struct Range<'a> {
    file: &'a [u8],
    start: Option<f64>,
    length: Option<f64>,
    title: Option<&'a [u8]>,
    /// `timestamps=chapters`: start and length count chapters.
    chapters: bool,
    /// `layout=this`: the tracks are this file's.
    layout: bool,
}

impl Range<'_> {
    /// The file it names, beside the list unless it says where.
    fn at(&self, folder: &Path) -> Result<PathBuf, String> {
        let name = crate::os::name_of(self.file.to_vec()).ok_or("EDL: a name that is no text")?;
        if crate::os::elsewhere(&name, folder) {
            let name = name.to_string_lossy();
            return Err(format!("the EDL names a place on another computer: {name}"));
        }
        Ok(folder.join(name))
    }
}

/// The list in blik's own spelling: whole paths, every text counted, plain numbers.
fn write(entries: &[Entry], folder: &Path) -> Result<Vec<u8>, String> {
    let mut out = format!("{HEADER}\n").into_bytes();
    let counted = |out: &mut Vec<u8>, text: &[u8]| {
        out.extend(format!("%{}%", text.len()).bytes());
        out.extend(text);
    };
    for entry in entries {
        match entry {
            Entry::About(word) => out.extend(format!("!{word}").bytes()),
            Entry::Range(r) => {
                counted(&mut out, crate::os::bytes(r.at(folder)?.as_os_str()));
                for (name, n) in [("start", r.start), ("length", r.length)] {
                    if let Some(n) = n {
                        out.extend(format!(",{name}={n}").bytes());
                    }
                }
                if let Some(title) = r.title {
                    out.extend(b",title=");
                    counted(&mut out, title);
                }
                if r.chapters {
                    out.extend(b",timestamps=chapters");
                }
                if r.layout {
                    out.extend(b",layout=this");
                }
            }
        }
        out.push(b'\n');
    }
    Ok(out)
}

/// A list by mpv's grammar (demux_edl.c `parse_edl`), without what mpv lets pass or only warns of: entries end at
/// a line end or `;`, their parts at `,`, and `%N%` is followed by N bytes taken as they are.
fn parse(bytes: &[u8]) -> Result<Vec<Entry<'_>>, String> {
    let first = bytes.split(|b| *b == b'\n').next().unwrap_or_default();
    if first.strip_suffix(b"\r").unwrap_or(first) != HEADER.as_bytes() {
        return Err(format!(
            "not an mpv EDL (the first line is not \"{HEADER}\")"
        ));
    }
    let mut entries = Vec::new();
    let mut rest = &bytes[first.len()..];
    while let Some((&first, after)) = rest.split_first() {
        match first {
            b'\n' | b';' => rest = after,
            // the line end of a list from Windows, on a line of its own
            b'\r' if after.first().is_none_or(|b| *b == b'\n') => rest = after,
            b'#' => rest = &rest[end_of(rest, b"\n")..],
            b'!' => {
                let (parts, left) = split(after)?;
                rest = left;
                entries.push(Entry::About(about(&parts)?));
            }
            _ => {
                let (parts, left) = split(rest)?;
                rest = left;
                entries.push(Entry::Range(range(&parts)?));
            }
        }
        if entries.len() > MAX_RANGES {
            return Err(format!("the EDL has more than {MAX_RANGES} ranges"));
        }
    }
    Ok(entries)
}

/// Where the first of `stops` is, or the end.
fn end_of(bytes: &[u8], stops: &[u8]) -> usize {
    let at = bytes.iter().position(|b| stops.contains(b));
    at.unwrap_or(bytes.len())
}

type Parts<'a> = Vec<(&'a [u8], &'a [u8])>;

/// One entry's parts, each with its name when it has one, and what follows the entry.
fn split(mut rest: &[u8]) -> Result<(Parts<'_>, &[u8]), String> {
    let mut parts = Vec::new();
    loop {
        let mut name: &[u8] = b"";
        let stop = end_of(rest, b"=,;\n%");
        if stop > 0 && rest.get(stop) == Some(&b'=') {
            name = &rest[..stop];
            rest = &rest[stop + 1..];
        }
        let value = if let Some(counted) = rest.strip_prefix(b"%") {
            let digits = end_of(counted, b"%");
            let from = digits + 1;
            let to = count(&counted[..digits]).and_then(|n| from.checked_add(n));
            let value = to.and_then(|to| counted.get(from..to));
            let value = value.ok_or("the EDL counts wrongly (%N%)")?;
            rest = &counted[from + value.len()..];
            value
        } else {
            let (value, left) = rest.split_at(end_of(rest, b",;\n"));
            rest = left;
            // a list from Windows; mpv itself takes the byte for a part of the value
            match value.strip_suffix(b"\r") {
                Some(cut) if !left.starts_with(b",") => cut,
                _ => value,
            }
        };
        parts.push((name, value));
        match rest.first() {
            Some(b',') => rest = &rest[1..],
            Some(b'\n' | b';') | None => return Ok((parts, rest)),
            Some(b'\r') if rest.get(1).is_none_or(|b| *b == b'\n') => {
                return Ok((parts, &rest[1..]));
            }
            // mpv starts a new entry there
            Some(_) => return Err("the EDL counts wrongly (%N%)".into()),
        }
    }
}

/// The N of `%N%`: digits only. mpv reads `0x10`, ` 16` and `020` as 16 as well.
fn count(digits: &[u8]) -> Option<usize> {
    if !digits.iter().all(u8::is_ascii_digit) || digits.starts_with(b"0") {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// A `!` entry blik knows.
fn about(parts: &Parts) -> Result<&'static str, String> {
    let known = ["new_stream", "no_clip", "no_chapters"];
    let word = match parts[..] {
        [(b"" | b"type", word)] => known.iter().find(|k| k.as_bytes() == word),
        _ => None,
    };
    let said = || String::from_utf8_lossy(parts.first().map_or(b"", |p| p.1)).into_owned();
    word.copied()
        .ok_or_else(|| format!("the EDL has an entry blik does not take: !{}", said()))
}

fn range<'a>(parts: &Parts<'a>) -> Result<Range<'a>, String> {
    let mut held: std::collections::HashMap<&[u8], &'a [u8]> = std::collections::HashMap::new();
    for (i, (name, value)) in parts.iter().enumerate() {
        let name: &[u8] = match (*name, i) {
            (b"", 0) => b"file",
            (b"", 1) => b"start",
            (b"", 2) => b"length",
            (b"", _) => return Err("the EDL has a value without a name".into()),
            (name, _) => name,
        };
        if held.insert(name, value).is_some() {
            let name = String::from_utf8_lossy(name);
            return Err(format!("the EDL says {name} twice in one entry"));
        }
    }
    let number = |value: Option<&[u8]>| {
        let Some(value) = value else { return Ok(None) };
        let n = std::str::from_utf8(value).ok();
        let n = n.and_then(|n| n.trim().parse::<f64>().ok());
        n.filter(|n| (0.0..=MAX_SECS).contains(n))
            .map(Some)
            .ok_or_else(|| {
                format!(
                    "the EDL has a wrong time: {}",
                    String::from_utf8_lossy(value)
                )
            })
    };
    let file = held.remove(&b"file"[..]).filter(|f| !f.is_empty());
    let file = file.ok_or("the EDL has an entry without a file")?;
    if crate::source::scheme(&String::from_utf8_lossy(file)).is_some() {
        return Err("the EDL names a URL or protocol (only local files)".into());
    }
    let out = Range {
        file,
        start: number(held.remove(&b"start"[..]))?,
        length: number(held.remove(&b"length"[..]))?,
        title: held.remove(&b"title"[..]),
        chapters: match held.remove(&b"timestamps"[..]) {
            None | Some(b"seconds") => false,
            Some(b"chapters") => true,
            Some(_) => return Err("the EDL has timestamps blik does not know".into()),
        },
        layout: match held.remove(&b"layout"[..]) {
            None => false,
            Some(b"this") => true,
            Some(_) => return Err("the EDL has a layout blik does not know".into()),
        },
    };
    match held.keys().next() {
        None => Ok(out),
        Some(name) => {
            let name = String::from_utf8_lossy(name);
            Err(format!("the EDL has a part blik does not know: {name}"))
        }
    }
}

/// The names libmpv takes for a list whatever is in the file.
const LISTS: [&str; 13] = [
    "m3u", "m3u8", "pls", "edl", "cue", "mpd", "ffconcat", "txt", "sdp", "xspf", "strm", "url",
    "ini",
];

/// Refuses a file that does not begin as a video or a sound does: libmpv would follow a list anywhere, the network
/// included (auditer 3f382f61). A missing file passes: libmpv says so itself.
fn a_video(file: &Path) -> Result<(), String> {
    let shown = file.file_name().unwrap_or_default().to_string_lossy();
    let of_a_list = |e: &std::ffi::OsStr| LISTS.iter().any(|l| e.eq_ignore_ascii_case(l));
    if file.extension().is_some_and(of_a_list) {
        return Err(format!("the EDL names a list: {shown}"));
    }
    let mut open = std::fs::OpenOptions::new();
    let f = match crate::os::never_waits(open.read(true)).open(file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("EDL: {shown}: {e}")),
    };
    if !f.metadata().is_ok_and(|m| m.is_file()) {
        return Err(format!("the EDL names something that is no file: {shown}"));
    }
    let mut head = Vec::new();
    f.take(1024)
        .read_to_end(&mut head)
        .map_err(|e| format!("EDL: {shown}: {e}"))?;
    if begins_as_media(&head) {
        Ok(())
    } else {
        Err(format!(
            "the EDL names a file that is no video blik knows: {shown}"
        ))
    }
}

/// Whether `head`, a file's first 1024 bytes, is the beginning of a container or a stream of video or sound.
fn begins_as_media(head: &[u8]) -> bool {
    let at = |from: usize, words: &[&[u8]]| {
        let rest = head.get(from..).unwrap_or_default();
        words.iter().any(|w| rest.starts_with(w))
    };
    let holds = |word: &[u8]| head.windows(word.len()).any(|w| w == word);
    // Matroska and WebM say which of the two they are
    if at(0, &[b"\x1A\x45\xDF\xA3"]) {
        return holds(b"matroska") || holds(b"webm");
    }
    // a transport stream has a mark in every packet: 188 bytes, a camera's 192 with the mark at 4
    let marks = |from: usize, step: usize| {
        let mut all = head.iter().skip(from).step_by(step).peekable();
        head.len() > from + 2 * step && all.all(|b| *b == 0x47)
    };
    // MP4 and MOV
    at(
        4,
        &[
            b"ftyp", b"moov", b"mdat", b"free", b"skip", b"wide", b"pnot",
        ],
    ) || (at(0, &[b"RIFF", b"RF64"]) && at(8, &[b"AVI ", b"AVIX", b"AMV ", b"WAVE"]))
        || at(
            0,
            &[
                // MPEG: a program stream, a bare video stream (with the longer mark as well)
                b"\0\0\x01",
                b"\0\0\0\x01",
                // ASF and WMV, WTV
                b"\x30\x26\xB2\x75\x8E\x66\xCF\x11",
                b"\xB7\xD8\x00\x20\x37\x49\xDA\x11",
                b"OggS",
                b"FLV\x01",
                b".RMF",
                b"YUV4MPEG2 ",
                b"nut/multimedia container",
                b"DKIF",
                b"GIF87a",
                b"GIF89a",
                // MXF
                b"\x06\x0E\x2B\x34\x02\x05\x01\x01\x0D\x01\x02",
                // DV
                b"\x1F\x07\x00\x3F",
                b"\x1F\x07\x00\xBF",
                // sound alone
                b"fLaC",
                b"ID3",
                b"\xFF\xFB",
                b"\xFF\xFA",
                b"\xFF\xF3",
                b"\xFF\xF1",
                b"\xFF\xF9",
                b"\x0B\x77",
                b"\x7F\xFE\x80\x01",
                b"wvpk",
                b"caff",
            ],
        )
        || marks(0, 188)
        || marks(4, 192)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_edl_passes() {
        let t = b"# mpv EDL v0\na.mkv,10,5\n../b c/clip.mp4,0,3\n%9%x,y,z.mp4,1,2\n";
        assert_eq!(check_text(t), Ok(()));
        assert_eq!(check_text(b"# mpv EDL v0\r\na.mkv,1,2\r\n"), Ok(()));
    }

    #[test]
    fn no_header_is_refused() {
        assert!(check_text(b"a.mkv,10,5\n")
            .unwrap_err()
            .contains("not an mpv EDL"));
        assert!(check_text(b"").unwrap_err().contains("not an mpv EDL"));
        assert!(check_text(b"# mpv EDL v1\na.mkv\n").is_err());
    }

    #[test]
    fn a_url_or_protocol_is_refused() {
        for t in [
            "# mpv EDL v0\nhttp://h/a.mkv,0,5\n",
            "# mpv EDL v0\na.mkv,0,5\n%15%https://h/x.mp4,0,1\n",
            "# mpv EDL v0\nedl://a.mkv,0,1\n",
            "# mpv EDL v0\nsmb://h/a.mp4,0,1\n",
        ] {
            assert!(check_text(t.as_bytes()).unwrap_err().contains("URL"), "{t}");
        }
    }

    fn list(body: &str) -> Result<String, String> {
        let text = format!("{HEADER}\n{body}");
        let folder = Path::new("/v");
        Ok(String::from_utf8(write(&parse(text.as_bytes())?, folder)?).unwrap())
    }

    /// What libmpv gets is blik's own spelling of what blik understood.
    #[cfg(unix)]
    #[test]
    fn the_list_is_written_again() {
        for (body, want) in [
            ("a.mkv,10,5", "%8%/v/a.mkv,start=10,length=5\n"),
            ("a.mkv", "%8%/v/a.mkv\n"),
            ("/x/a.mkv,0,1.500", "%8%/x/a.mkv,start=0,length=1.5\n"),
            ("%9%x,y;z.mp4,1,2", "%12%/v/x,y;z.mp4,start=1,length=2\n"),
            ("%4%/a=b,file2=x", ""),
            ("length=3,file=b=c.mkv", "%10%/v/b=c.mkv,length=3\n"),
            (
                "a.mkv,title=%3%x,y,timestamps=chapters,layout=this,start=2",
                "%8%/v/a.mkv,start=2,title=%3%x,y,timestamps=chapters,layout=this\n",
            ),
            (
                "# x.m3u\na.mkv;b.mkv\n\n!new_stream\n!no_clip;c.mkv",
                "%8%/v/a.mkv\n%8%/v/b.mkv\n!new_stream\n!no_clip\n%8%/v/c.mkv\n",
            ),
            // a list from Windows
            (
                "a.mkv,1,2\r\n\r\n%5%b.mkv\r\n",
                "%8%/v/a.mkv,start=1,length=2\n%8%/v/b.mkv\n",
            ),
        ] {
            match want {
                "" => assert!(list(body).unwrap_err().contains("file2"), "{body}"),
                _ => assert_eq!(
                    list(body).as_deref(),
                    Ok(&*format!("{HEADER}\n{want}")),
                    "{body}"
                ),
            }
        }
    }

    /// auditer 608cd8db, de444b8f, 8c8784e8: where blik's reading and mpv's parted.
    #[test]
    fn what_mpv_reads_in_its_own_way_is_refused() {
        for body in [
            // a count mpv takes as another number, or none
            "%0x10%a.mkv,http:,//h/a",
            "% 5%a.mkv",
            "%05%a.mkv",
            "%+5%a.mkv",
            "%99%a.mkv",
            "%5a.mkv",
            "%%a.mkv",
            // mpv begins a new entry after a counted text
            "%5%a.mkvhttp,1",
            // mpv takes the first of two, or the last
            "a.mkv,file=b.mkv",
            "a.mkv,1,start=2",
            "file=a.mkv,file=b.mkv",
            "a.mkv,1,2,3",
            "a.mkv,offset=3",
            "a.mkv,nan",
            "a.mkv,1,inf",
            "a.mkv,-5",
            "a.mkv,1e300",
            "a.mkv,x",
            "a.mkv,",
            ",1,2",
            "file=",
            "a.mkv,timestamps=frames",
            "a.mkv,layout=that",
            "!mp4_dash,init=i.mp4\na.mp4",
            "!delay_open,media_type=video",
            "!no_clip,x=1",
            "!",
            "!track_meta,title=x",
        ] {
            assert!(list(body).is_err(), "{body}");
        }
        let many = "a.mkv\n".repeat(MAX_RANGES + 1);
        assert!(list(&many).unwrap_err().contains("10000"));
    }

    /// auditer 3f382f61: a list with a video's name inside an EDL would be followed by libmpv.
    #[test]
    fn an_edl_naming_a_list_is_refused() {
        let d = std::env::temp_dir().join(format!("blik-edl-list-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let edl = d.join("e.edl");
        let named = |name: &str, bytes: &[u8]| {
            std::fs::write(d.join(name.trim_end()), bytes).unwrap();
            std::fs::write(&edl, format!("{HEADER}\nok.mkv,0,1\n{name},0,1\n")).unwrap();
            check(&edl)
        };
        let mkv = b"\x1A\x45\xDF\xA3\x93\x42\x82\x88matroska\x42\x87\x81\x04";
        let mut ts = [0u8; 1024];
        ts.iter_mut().step_by(188).for_each(|b| *b = 0x47);
        for (name, bytes) in [
            ("a.mkv", &mkv[..]),
            ("a.mp4", b"\0\0\0\x20ftypisom\0\0\x02\0isom"),
            ("a.avi", b"RIFF    AVI LIST    "),
            ("a.y4m", b"YUV4MPEG2 W64 H64 F25:1"),
            ("a.ts", &ts),
            ("a.mpg", b"\0\0\x01\xBA\x44\0\x04"),
        ] {
            assert_eq!(named(name, bytes), Ok(()), "{name}");
        }
        for (name, bytes) in [
            ("edl.mkv", &b"# mpv EDL v0\nhttp://h/a\n"[..]),
            ("hls.mkv", b"#EXTM3U\n#EXT-X-VERSION:3\n"),
            ("bom.mkv", b"\xEF\xBB\xBF#EXTM3U\nhttp://h/a\n"),
            ("wide.mkv", b"\xFF\xFE#\0E\0X\0T\0M\x003\0U\0"),
            ("short.mkv", b"#EXTM3U"),
            ("dash.mp4", b"<?xml version=\"1.0\"?><MPD>"),
            ("binary.M3U8", mkv),
            // one byte that is no text let these through (auditer fef56edc, eaf98e45)
            ("byte.mkv", b"#EXTM3U\x01\nhttp://h/a\n"),
            ("ebml.mkv", b"\x1A\x45\xDF\xA3\nc=IN IP4 10.0.0.1\n"),
            ("empty.mkv", b""),
        ] {
            let why = named(name, bytes).unwrap_err();
            assert!(
                why.contains("a list") || why.contains("no video"),
                "{name}: {why}"
            );
        }
        std::fs::create_dir_all(d.join("dir.mkv")).unwrap();
        std::fs::write(&edl, format!("{HEADER}\ndir.mkv\n")).unwrap();
        assert!(check(&edl).unwrap_err().contains("no file"));
        let many: String = (0..=MAX_FILES).map(|i| format!("{i}.mkv\n")).collect();
        std::fs::write(&edl, format!("{HEADER}\n{many}")).unwrap();
        assert!(check(&edl).unwrap_err().contains("1000 files"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_cap_and_a_missing_file() {
        let d = std::env::temp_dir().join(format!("blik-edl-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let big = d.join("big.edl");
        let mut t = format!("{HEADER}\n").into_bytes();
        t.resize(MAX_BYTES as usize + 10, b'#');
        std::fs::write(&big, &t).unwrap();
        assert!(check(&big).unwrap_err().contains("over 1024 KiB"));
        let ok = d.join("ok.EDL");
        std::fs::write(&ok, "# mpv EDL v0\na.mkv,0,1\n").unwrap();
        assert_eq!(check(&ok), Ok(()));
        assert!(is_edl(&ok) && !is_edl(Path::new("a.mkv")));
        assert!(check(&d.join("none.edl")).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
