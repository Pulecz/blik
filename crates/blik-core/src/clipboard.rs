//! Clipboard copy (T-008, D-041, D-081): the bytes are piped into a configured command - by default
//! `wl-copy` - run directly from its argv, never through a shell. ctrl+c copies the current file's own
//! bytes with its MIME type (`wl-copy --type image/jpeg`), ctrl+shift+c its path as text.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc;

/// Built-in `[clipboard] image_command`; `{mime}` becomes the file's MIME type.
pub const DEFAULT_IMAGE_COMMAND: [&str; 3] = ["wl-copy", "--type", "{mime}"];
/// Built-in `[clipboard] text_command`.
pub const DEFAULT_TEXT_COMMAND: [&str; 1] = ["wl-copy"];

/// The argv for one copy: every `{mime}` in the template replaced.
pub fn argv(template: &[String], mime: &str) -> Vec<String> {
    template.iter().map(|a| a.replace("{mime}", mime)).collect()
}

/// The MIME type of image bytes, by their signature ([`crate::check::sniff`]).
pub fn mime_of(bytes: &[u8]) -> &'static str {
    use crate::check::Kind;
    match crate::check::sniff(None, bytes) {
        Some(Kind::Jpeg) => "image/jpeg",
        Some(Kind::Png) => "image/png",
        Some(Kind::Webp) => "image/webp",
        Some(Kind::Gif) => "image/gif",
        Some(Kind::Tiff) => "image/tiff",
        Some(Kind::Bmp) => "image/bmp",
        Some(Kind::Heif)
            if bytes
                .get(8..12)
                .is_some_and(|b| b == b"avif" || b == b"avis") =>
        {
            "image/avif"
        }
        Some(Kind::Heif) => "image/heic",
        Some(Kind::Svg) => "image/svg+xml",
        Some(Kind::Jxl) => "image/jxl",
        None => "application/octet-stream",
    }
}

/// Start `argv` with `bytes` on its stdin. A command that cannot start (not installed) is an error
/// right away; how it ended arrives on the returned channel, from a helper thread, so a slow tool
/// never blocks the window. Output goes nowhere: `wl-copy` keeps a forked child serving the
/// clipboard, and a pipe it inherited would never close.
pub fn copy(argv: &[String], bytes: Vec<u8>) -> Result<mpsc::Receiver<Result<(), String>>, String> {
    let (program, args) = argv.split_first().ok_or("the clipboard command is empty")?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot run {program}: {e} (install it or set [clipboard])"))?;
    let mut stdin = child.stdin.take().ok_or("no stdin pipe")?;
    let program = program.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let wrote = stdin.write_all(&bytes);
        drop(stdin);
        let result = match (wrote, child.wait()) {
            (_, Err(e)) => Err(format!("{program}: {e}")),
            (_, Ok(s)) if !s.success() => Err(format!("{program} failed ({s})")),
            (Err(e), Ok(_)) => Err(format!("{program}: writing to it failed: {e}")),
            (Ok(()), Ok(_)) => Ok(()),
        };
        let _ = tx.send(result);
    });
    Ok(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn argv_fills_the_mime_and_mime_follows_the_bytes() {
        assert_eq!(
            argv(&strings(&DEFAULT_IMAGE_COMMAND), "image/png"),
            ["wl-copy", "--type", "image/png"]
        );
        assert_eq!(argv(&strings(&DEFAULT_TEXT_COMMAND), "x"), ["wl-copy"]);
        assert_eq!(mime_of(&[0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg");
        assert_eq!(mime_of(b"\x89PNG\r\n\x1a\n...."), "image/png");
        assert_eq!(mime_of(b"\0\0\0\x1cftypavif...."), "image/avif");
        assert_eq!(mime_of(b"hello"), "application/octet-stream");
    }

    #[test]
    fn copy_reports_success_failure_and_a_missing_tool() {
        let wait = |r: mpsc::Receiver<Result<(), String>>| {
            r.recv_timeout(std::time::Duration::from_secs(10)).unwrap()
        };
        assert_eq!(
            wait(copy(&strings(&["cat"]), b"bytes".to_vec()).unwrap()),
            Ok(())
        );
        let failed = wait(copy(&strings(&["false"]), b"x".to_vec()).unwrap());
        assert!(failed.unwrap_err().contains("false failed"));
        let missing = copy(&strings(&["blik-no-such-tool"]), vec![]).unwrap_err();
        assert!(
            missing.contains("cannot run blik-no-such-tool"),
            "{missing}"
        );
        assert!(copy(&[], vec![]).is_err());
    }
}
