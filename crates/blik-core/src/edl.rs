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
    check_text(&bytes)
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
    Ok(())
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
