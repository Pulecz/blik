//! mpv EDL files (T-157, D-211): a list of ranges from other videos that libmpv plays back to back as
//! one video. blik reads the file before libmpv does and refuses what it must not open: a file that is
//! no EDL, and one naming a URL or a nested protocol (libmpv would open it itself, a network path no
//! decision covers).

use std::io::Read;
use std::path::Path;

/// The first line of every mpv EDL file (mpv's DOCS/edl-mpv.rst).
pub const HEADER: &str = "# mpv EDL v0";

/// The most of an EDL blik reads: a marker session of a few hundred ranges is a few KiB.
pub const MAX_BYTES: u64 = 1024 * 1024;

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
    let f = std::fs::File::open(path).map_err(|e| format!("EDL: {e}"))?;
    let mut bytes = Vec::new();
    f.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("EDL: {e}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(format!("EDL over {} KiB", MAX_BYTES / 1024));
    }
    check_text(&bytes)?;
    let folder = path.parent().unwrap_or(Path::new(""));
    for name in files_of(&bytes)? {
        // a line end of two bytes leaves one on the name
        for name in [name, name.trim_ascii()] {
            let name = crate::os::name_of(name.to_vec()).ok_or("EDL: a name that is no text")?;
            no_list(&folder.join(name))?;
        }
    }
    Ok(())
}

/// The most files an EDL may name: each is opened to be looked at.
const MAX_FILES: usize = 1000;

/// The files an EDL names, by mpv's own grammar: entries end at a line end or `;`, their parts at `,`,
/// and `%N%` is followed by N bytes taken as they are. A `!` entry is about the entries after it.
fn files_of(bytes: &[u8]) -> Result<Vec<&[u8]>, String> {
    let mut files: Vec<&[u8]> = Vec::new();
    let mut rest = bytes;
    while let Some((&first, after)) = rest.split_first() {
        match first {
            b'\n' | b';' => rest = after,
            b'#' => rest = &rest[end_of(rest, b"\n")..],
            _ => {
                let about = first == b'!';
                let (parts, left) = entry(if about { after } else { rest })?;
                rest = left;
                if about {
                    if parts.first().is_some_and(|(_, v)| *v == b"mp4_dash") {
                        return Err("the EDL describes a stream in pieces (mp4_dash)".into());
                    }
                    continue;
                }
                let named = parts.iter().find(|(name, _)| *name == b"file");
                let Some((_, file)) = named.or(parts.first()) else {
                    continue;
                };
                if !files.contains(file) {
                    files.push(file);
                }
                if files.len() > MAX_FILES {
                    return Err(format!("the EDL names more than {MAX_FILES} files"));
                }
            }
        }
    }
    Ok(files)
}

/// Where the first of `stops` is, or the end.
fn end_of(bytes: &[u8], stops: &[u8]) -> usize {
    let at = bytes.iter().position(|b| stops.contains(b));
    at.unwrap_or(bytes.len())
}

type Parts<'a> = Vec<(&'a [u8], &'a [u8])>;

/// One entry's parts, each with its name when it has one, and what follows the entry.
fn entry(mut rest: &[u8]) -> Result<(Parts<'_>, &[u8]), String> {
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
            let n = std::str::from_utf8(&counted[..digits]).ok();
            let n = n.and_then(|n| n.trim().parse::<usize>().ok());
            let from = digits + 1;
            let to = n.and_then(|n| from.checked_add(n));
            let value = to.and_then(|to| counted.get(from..to));
            let value = value.ok_or("the EDL counts past its end (%N%)")?;
            rest = &counted[from + value.len()..];
            value
        } else {
            let (value, left) = rest.split_at(end_of(rest, b",;\n"));
            rest = left;
            value
        };
        parts.push((name, value));
        match rest.strip_prefix(b",") {
            Some(left) => rest = left,
            None => return Ok((parts, rest)),
        }
    }
}

/// The names libmpv takes for a list whatever is in the file.
const LISTS: [&str; 13] = [
    "m3u", "m3u8", "pls", "edl", "cue", "mpd", "ffconcat", "txt", "sdp", "xspf", "strm", "url",
    "ini",
];

/// Refuses a file that is itself a list: libmpv would follow it anywhere, the network included
/// (auditer 3f382f61). Every list libmpv knows is text, and no video starts with sixteen characters of
/// text but the two named here. A missing file passes: libmpv says so itself.
fn no_list(file: &Path) -> Result<(), String> {
    let shown = file.file_name().unwrap_or_default().to_string_lossy();
    let of_a_list = |e: &std::ffi::OsStr| LISTS.iter().any(|l| e.eq_ignore_ascii_case(l));
    if file.extension().is_some_and(of_a_list) {
        return Err(format!("the EDL names a list: {shown}"));
    }
    let Ok(meta) = std::fs::metadata(file) else {
        return Ok(());
    };
    // a pipe would hold the open for ever
    if !meta.is_file() {
        return Err(format!("the EDL names something that is no file: {shown}"));
    }
    let mut head = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(19).read_to_end(&mut head))
        .map_err(|e| format!("EDL: {shown}: {e}"))?;
    if starts_as_text(&head) {
        return Err(format!("the EDL names a list: {shown}"));
    }
    Ok(())
}

fn starts_as_text(head: &[u8]) -> bool {
    if head.starts_with(&[0xFF, 0xFE]) || head.starts_with(&[0xFE, 0xFF]) {
        return true; // UTF-16
    }
    if head.starts_with(b"RIFF") || head.starts_with(b"YUV4MPEG2") {
        return false;
    }
    let head = head.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(head);
    let head = head.get(..16).unwrap_or(head);
    head.iter()
        .all(|b| !b.is_ascii_control() || b.is_ascii_whitespace())
}

/// The rules of `check` on the file's bytes.
pub fn check_text(bytes: &[u8]) -> Result<(), String> {
    let first = bytes.split(|b| *b == b'\n').next().unwrap_or_default();
    let first = first.strip_suffix(b"\r").unwrap_or(first);
    if first != HEADER.as_bytes() {
        return Err(format!(
            "not an mpv EDL (the first line is not \"{HEADER}\")"
        ));
    }
    // A protocol anywhere (http://, edl://, file://, the %N% escaped form included: its bytes are
    // there too); a local name with "://" in it is refused with them, a price paid for one rule.
    if bytes.windows(3).any(|w| w == b"://") {
        return Err("the EDL names a URL or protocol (only local files)".into());
    }
    files_of(bytes).map(|_| ())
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
            "# mpv EDL v0\na.mkv,0,5\n%14%https://h/x.mp4,0,1\n",
            "# mpv EDL v0\nedl://a.mkv,0,1\n",
            "# mpv EDL v0\n!mp4_dash,init=http://h/i\n",
        ] {
            assert!(check_text(t.as_bytes()).unwrap_err().contains("URL"), "{t}");
        }
    }

    #[test]
    fn the_files_are_read_as_mpv_reads_them() {
        let t = b"# mpv EDL v0\n# x.m3u\na.mkv,10,5;%9%x,y;z.mp4,1,2\n!new_stream\nfile=b=c.mkv,length=3\n\n!no_clip;start=1,file=%3%d\ne\na.mkv";
        let names: Vec<String> = files_of(t)
            .unwrap()
            .into_iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect();
        assert_eq!(names, ["a.mkv", "x,y;z.mp4", "b=c.mkv", "d\ne"]);
        assert!(files_of(b"%99%a.mkv").is_err());
        assert!(files_of(b"!mp4_dash,init=i.mp4\na.mp4").is_err());
        let many: String = (0..1001).map(|i| format!("{i}.mkv\n")).collect();
        assert!(files_of(many.as_bytes()).unwrap_err().contains("1000"));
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
        let mkv = b"\x1A\x45\xDF\xA3\x01\x00\x00\x00\x00\x00\x00\x23\x42\x86\x81\x01";
        for (name, bytes) in [
            ("a.mkv", &mkv[..]),
            ("a.mp4", b"\0\0\0\x20ftypisom\0\0\x02\0isom"),
            ("a.avi", b"RIFF    AVI LIST    "),
            ("a.y4m", b"YUV4MPEG2 W64 H64 F25:1"),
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
            ("line.mkv\r", b"#EXTM3U"),
        ] {
            assert!(named(name, bytes).unwrap_err().contains("a list"), "{name}");
        }
        std::fs::create_dir_all(d.join("dir.mkv")).unwrap();
        std::fs::write(&edl, format!("{HEADER}\ndir.mkv\n")).unwrap();
        assert!(check(&edl).unwrap_err().contains("no file"));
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
