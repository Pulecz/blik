//! Clipboard copy (T-008, D-041, D-081): the bytes are piped into a configured command - by default
//! `wl-copy`, on macOS its own tools - run directly from its argv, never through a shell. ctrl+c copies the current file's own
//! bytes with its MIME type (`wl-copy --type image/jpeg`), ctrl+shift+c its path as text. On Windows no command is
//! built in: blik puts the picture's pixels, or the text, on the clipboard itself (D-514).

use std::io::Write;
use std::process::Stdio;
use std::sync::mpsc;

/// Built-in `[clipboard] image_command`; `{mime}` becomes the file's MIME type. Empty on Windows: no program needed.
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_IMAGE_COMMAND: &[&str] = match cfg!(windows) {
    true => &[],
    false => &["wl-copy", "--type", "{mime}"],
};
/// Built-in `[clipboard] text_command`, empty on Windows.
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_TEXT_COMMAND: &[&str] = match cfg!(windows) {
    true => &[],
    false => &["wl-copy"],
};

/// Built-in `[clipboard] image_command`; `{mime}` becomes the file's MIME type. macOS' `pbcopy` takes text alone, so its own
/// script runner puts the bytes on the pasteboard.
#[cfg(target_os = "macos")]
pub const DEFAULT_IMAGE_COMMAND: &[&str] = &[
    "/usr/bin/osascript",
    "-l",
    "JavaScript",
    "-e",
    "ObjC.import('AppKit'); \
     const bytes = $.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile; \
     const kind = $.NSClassFromString('UTType').typeWithMIMEType('{mime}').identifier; \
     const board = $.NSPasteboard.generalPasteboard; board.clearContents; \
     if (!board.setDataForType(bytes, kind)) throw new Error('the pasteboard refused it');",
];
/// Built-in `[clipboard] text_command`. Without a locale `pbcopy` takes UTF-8 for something else.
#[cfg(target_os = "macos")]
pub const DEFAULT_TEXT_COMMAND: &[&str] = &["/usr/bin/env", "LC_CTYPE=UTF-8", "/usr/bin/pbcopy"];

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

/// The pixels of the picture in `bytes` as they are shown, upright, an animation's first: what other programs take from
/// the clipboard of Windows, which holds no JPEG.
pub fn pixels(path: &std::path::Path, bytes: &[u8]) -> Result<crate::DecodedImage, String> {
    let ext = path.extension().and_then(|e| e.to_str());
    let ext = ext.map(str::to_ascii_lowercase);
    crate::decode::decode_first(ext.as_deref(), bytes).map_err(|e| e.to_string())
}

/// Start `argv` with `bytes` on its stdin. A command that cannot start (not installed) is an error
/// right away; how it ended arrives on the returned channel, from a helper thread, so a slow tool
/// never blocks the window. Output goes nowhere: `wl-copy` keeps a forked child serving the
/// clipboard, and a pipe it inherited would never close.
pub fn copy(argv: &[String], bytes: Vec<u8>) -> Result<mpsc::Receiver<Result<(), String>>, String> {
    let (program, args) = argv.split_first().ok_or("the clipboard command is empty")?;
    let mut child = crate::os::tool(program)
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
        crate::besteffort::send(&tx, result);
    });
    Ok(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The script itself, on a pasteboard of its own: the user's stays as it is.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_script_puts_a_picture_on_a_pasteboard() {
        use std::io::Write;
        let mut argv = argv(
            &DEFAULT_IMAGE_COMMAND
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            "image/png",
        );
        let script = argv.pop().unwrap();
        let own = script.replace("generalPasteboard", "pasteboardWithUniqueName");
        assert_ne!(own, script);
        argv.push(format!(
            "{own} board.dataForType(kind).length + ' ' + ObjC.unwrap(kind)"
        ));
        let mut child = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"12345").unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "5 public.png");
    }

    fn strings(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn argv_fills_the_mime_and_mime_follows_the_bytes() {
        assert_eq!(
            argv(&strings(&["wl-copy", "--type", "{mime}"]), "image/png"),
            ["wl-copy", "--type", "image/png"]
        );
        let ours = argv(&strings(DEFAULT_IMAGE_COMMAND), "image/png").concat();
        assert!(ours.contains("image/png") && !ours.contains("{mime}"));
        assert_eq!(
            argv(&strings(DEFAULT_TEXT_COMMAND), "x"),
            DEFAULT_TEXT_COMMAND
        );
        assert_eq!(mime_of(&[0xFF, 0xD8, 0xFF, 0xE0]), "image/jpeg");
        assert_eq!(mime_of(b"\x89PNG\r\n\x1a\n...."), "image/png");
        assert_eq!(mime_of(b"\0\0\0\x1cftypavif...."), "image/avif");
        assert_eq!(mime_of(b"hello"), "application/octet-stream");
    }

    #[test]
    fn the_pixels_are_the_picture_upright() {
        // stored 32x24, lying on its side
        let mut jpeg = include_bytes!("../testdata/jxl-rot6.jpg").to_vec();
        let shown = pixels(std::path::Path::new("a.JPG"), &jpeg).unwrap();
        assert_eq!((shown.width, shown.height), (24, 32));
        assert_eq!(shown.rgba.len(), shown.expected_len());
        jpeg.truncate(20);
        assert!(pixels(std::path::Path::new("a.jpg"), &jpeg).is_err());
    }

    #[test]
    fn copy_reports_success_failure_and_a_missing_tool() {
        let wait = |r: mpsc::Receiver<Result<(), String>>| {
            r.recv_timeout(crate::testutil::PATIENCE).unwrap()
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
