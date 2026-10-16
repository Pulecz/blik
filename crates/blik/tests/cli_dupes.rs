//! `blik dupes` through the real binary: exact and near groups, `--json`, `-r`, usage errors.
//! Config and state homes point into cargo's per-target scratch dir, never the owner's.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use blik_core::encode::{encode, Format, Settings};
use blik_core::DecodedImage;

fn root(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-dupes-{name}"));
    let _ = std::fs::remove_dir_all(&r);
    std::fs::create_dir_all(r.join("in/sub")).unwrap();
    r
}

fn blik(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_blik"))
        .args(args)
        .env("BLIK_CONFIG_HOME", root.join("config"))
        .env("BLIK_STATE_HOME", root.join("state"))
        .env("XDG_CONFIG_HOME", root.join("xdg-config"))
        .env("XDG_STATE_HOME", root.join("xdg-state"))
        .env("XDG_DATA_HOME", root.join("xdg-data"))
        .output()
        .expect("blik runs")
}

/// A 320x240 picture: a gradient whose direction depends on `flip`, with a bright disc.
fn picture(flip: bool) -> DecodedImage {
    let (w, h) = (320u32, 240u32);
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let u = if flip { w - 1 - x } else { x };
            let disc = (x as i32 - 100).pow(2) + (y as i32 - 120).pow(2) < 2500;
            let v = if disc { 250 } else { (u * 255 / w) as u8 };
            rgba.extend([v, (y * 255 / h) as u8, 90, 255]);
        }
    }
    DecodedImage {
        width: w,
        height: h,
        rgba,
    }
}

fn write(img: &DecodedImage, format: Format, path: &Path) {
    let s = Settings {
        quality: 88,
        avif_speed: 10,
        webp_lossless: true,
    };
    std::fs::write(path, encode(img, format, s, None).unwrap().bytes).unwrap();
}

fn set(r: &Path) {
    let a = picture(false);
    write(&a, Format::Jpeg, &r.join("in/a.jpg"));
    std::fs::copy(r.join("in/a.jpg"), r.join("in/sub/a again.jpg")).unwrap();
    write(
        &blik_core::downscale_to_fit(&a, 160),
        Format::Png,
        &r.join("in/a small.png"),
    );
    write(&picture(true), Format::Jpeg, &r.join("in/other.jpg"));
}

#[test]
fn groups_exact_and_near_copies_and_reports_a_summary() {
    let r = root("plain");
    set(&r);
    let dir = r.join("in");
    let o = blik(&r, &["dupes", "-r", dir.to_str().unwrap()]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(out.contains("exact (2 files, "), "{out}");
    assert!(
        out.contains("a again.jpg") && out.contains("a small.png"),
        "{out}"
    );
    assert!(out.contains("near (2 files, distance up to "), "{out}");
    assert!(
        !out.contains("other.jpg"),
        "a different picture is no duplicate: {out}"
    );
    let last = out.lines().last().unwrap();
    assert!(
        last.starts_with("dupes: 4 files, 1 exact group (1 extra copy,"),
        "{last}"
    );
    assert!(last.contains("1 near group (2 files)"), "{last}");

    // Without -r the copy in sub/ is not seen.
    let o = blik(&r, &["dupes", dir.to_str().unwrap()]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(!out.contains("exact ("), "{out}");
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn json_lines_on_stdout_summary_on_stderr() {
    let r = root("json");
    set(&r);
    let o = blik(
        &r,
        &["dupes", "-r", "--json", r.join("in").to_str().unwrap()],
    );
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(
        lines[0].starts_with(r#"{"kind":"exact","files":[{"path":"/"#),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].starts_with(r#"{"kind":"near","max_distance":"#),
        "{}",
        lines[1]
    );
    assert!(lines[1].contains(r#""dhash":""#), "{}", lines[1]);
    assert!(String::from_utf8_lossy(&o.stderr).starts_with("dupes: 4 files"));
    let _ = std::fs::remove_dir_all(&r);
}

fn blik_stdin(root: &Path, args: &[&str], stdin: &[u8]) -> Output {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_blik"))
        .args(args)
        .env("BLIK_CONFIG_HOME", root.join("config"))
        .env("BLIK_STATE_HOME", root.join("state"))
        .env("XDG_CONFIG_HOME", root.join("xdg-config"))
        .env("XDG_STATE_HOME", root.join("xdg-state"))
        .env("XDG_DATA_HOME", root.join("xdg-data"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("blik runs");
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn files_from_stdin_lines_and_nul() {
    let r = root("from");
    set(&r);
    let (a, b) = (r.join("in/a.jpg"), r.join("in/sub/a again.jpg"));
    let lines = format!("{}\n{}\n", a.display(), b.display());
    let o = blik_stdin(&r, &["dupes", "--files-from", "-"], lines.as_bytes());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("exact (2 files, "),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let nul = format!("{}\0{}\0", a.display(), b.display());
    let o = blik_stdin(&r, &["dupes", "-0", "--files-from", "-"], nul.as_bytes());
    assert!(String::from_utf8_lossy(&o.stdout).contains("exact (2 files, "));
    let o = blik(&r, &["dupes", "-0", r.join("in").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "-0 without --files-from");
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn bad_threshold_is_a_usage_error() {
    let r = root("usage");
    let o = blik(
        &r,
        &["dupes", "--threshold", "40", r.join("in").to_str().unwrap()],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("--threshold 40: a number 0-32"));
    let _ = std::fs::remove_dir_all(&r);
}
