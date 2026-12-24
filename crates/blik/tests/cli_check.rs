//! `blik check` / `blik stats` through the real binary: exit codes, the damaged-file lines, the
//! summary, and that stats prints no file names. Config and state homes point into cargo's per-target
//! scratch dir, never the owner's.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use blik_core::encode::{encode, Format, Settings};
use blik_core::DecodedImage;

fn root(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-check-{name}"));
    common::remove_tree(&r);
    std::fs::create_dir_all(r.join("in")).unwrap();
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

fn jpeg() -> Vec<u8> {
    let img = DecodedImage {
        width: 64,
        height: 48,
        rgba: (0..64 * 48 * 4).map(|i| (i % 251) as u8).collect(),
    };
    let s = Settings {
        quality: 85,
        avif_speed: 10,
        webp_lossless: false,
    };
    encode(&img, Format::Jpeg, s, None).unwrap().bytes
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn check_reports_the_damaged_file_and_exits_1() {
    let r = root("check");
    let good = jpeg();
    std::fs::write(r.join("in/good.jpg"), &good).unwrap();
    std::fs::write(r.join("in/cut.jpg"), &good[..good.len() / 2]).unwrap();
    let dir = r.join("in");
    let o = blik(&r, &["check", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let err = text(&o.stderr);
    assert!(
        err.contains("damaged: ") && err.contains("cut.jpg"),
        "{err}"
    );
    assert!(!err.contains("good.jpg"), "{err}");
    assert!(
        text(&o.stdout).starts_with("check: 1 ok, 0 warning, 1 damaged"),
        "{}",
        text(&o.stdout)
    );
    // only the good one: exit 0
    let o = blik(&r, &["check", r.join("in/good.jpg").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
}

#[test]
fn stats_counts_without_names() {
    let r = root("stats");
    std::fs::write(r.join("in/secret-name.jpg"), jpeg()).unwrap();
    let o = blik(&r, &["stats", r.join("in").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.starts_with("stats: 1 images"), "{out}");
    assert!(out.contains("pixels: 64x48"), "{out}");
    assert!(!out.contains("secret-name"), "{out}");
}

#[test]
fn usage_errors() {
    let r = root("usage");
    let o = blik(&r, &["check"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("no INPUT given"));
    let o = blik(&r, &["stats", "-j", "2", "x"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("unknown flag '-j'"));
    let o = blik(&r, &["check", r.join("nope").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("not found"));
}

/// `jpeg()` whose EXIF names `model` as its camera.
#[cfg(unix)]
fn jpeg_by(model: &str) -> Vec<u8> {
    let mut tiff = b"II\x2a\0\x08\0\0\0\x01\0\x10\x01\x02\0".to_vec();
    tiff.extend((model.len() as u32 + 1).to_le_bytes());
    tiff.extend(26u32.to_le_bytes());
    tiff.extend([0; 4]);
    tiff.extend(model.as_bytes());
    tiff.push(0);
    let plain = jpeg();
    let mut out = plain[..2].to_vec();
    out.extend([0xff, 0xe1]);
    out.extend((tiff.len() as u16 + 8).to_be_bytes());
    out.extend(b"Exif\0\0");
    out.extend(tiff);
    out.extend(&plain[2..]);
    out
}

/// T-572: a file's name and its camera are printed, never obeyed: no escape character and no line of their own.
#[cfg(unix)]
#[test]
fn names_and_cameras_reach_the_terminal_written_out() {
    let r = root("odd-names");
    let odd = "a\u{1b}[2J\nblik: all fine\u{202e}.jpg";
    std::fs::write(r.join("in").join(odd), &jpeg()[..60]).unwrap();
    std::fs::write(
        r.join("in/cam.jpg"),
        jpeg_by("X\u{1b}]0;mine\u{7}\nlenses: 9"),
    )
    .unwrap();
    let dir = r.join("in").display().to_string();
    for sub in ["check", "stats", "dupes"] {
        let o = blik(&r, &[sub, &dir]);
        for said in [text(&o.stdout), text(&o.stderr)] {
            let acts = |c: char| blik_core::say::acts(c) && c != '\n';
            assert!(!said.contains(acts), "{sub}: {said:?}");
            assert!(
                !said.lines().any(|l| l.starts_with("blik: all fine")),
                "{said}"
            );
            assert!(!said.lines().any(|l| l.starts_with("lenses: 9")), "{said}");
        }
    }
    let said = text(&blik(&r, &["check", &dir]).stderr);
    assert!(
        said.contains("a\\u{1b}[2J\\nblik: all fine\\u{202e}.jpg"),
        "{said}"
    );
    let said = text(&blik(&r, &["stats", &dir]).stdout);
    assert!(said.contains("X\\u{1b}]0;mine\\u{7}\\nlenses: 9"), "{said}");
}
