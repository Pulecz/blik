//! `blik strip` / `blik orient` through the real binary: the summary line, own file names, flag refusals,
//! and untouched sources. Config and state homes point into cargo's per-target scratch dir, never the
//! owner's.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use blik_core::encode::{encode, Format, Meta, Settings};
use blik_core::DecodedImage;

fn root(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-strip-{name}"));
    let _ = std::fs::remove_dir_all(&r);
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

/// A JPEG with an EXIF block whose IFD0 holds Make = "TestCam".
fn jpeg_with_make(path: &Path) {
    let mut t = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
    t.extend_from_slice(&1u16.to_le_bytes());
    t.extend_from_slice(&0x010Fu16.to_le_bytes());
    t.extend_from_slice(&2u16.to_le_bytes());
    t.extend_from_slice(&8u32.to_le_bytes());
    t.extend_from_slice(&26u32.to_le_bytes());
    t.extend_from_slice(&0u32.to_le_bytes());
    t.extend_from_slice(b"TestCam\0");
    let img = DecodedImage {
        width: 32,
        height: 16,
        rgba: vec![120; 32 * 16 * 4],
    };
    let meta = Meta {
        exif: Some(t),
        ..Meta::default()
    };
    let s = Settings {
        quality: 90,
        avif_speed: 10,
        webp_lossless: false,
    };
    let bytes = encode(&img, Format::Jpeg, s, Some(&meta)).unwrap().bytes;
    assert!(bytes.windows(7).any(|w| w == b"TestCam"));
    std::fs::write(path, bytes).unwrap();
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn strip_writes_a_clean_copy_under_the_same_name() {
    let r = root("strip");
    let src = r.join("in/P1.JPG");
    jpeg_with_make(&src);
    let before = std::fs::read(&src).unwrap();
    let out = r.join("out");
    let o = blik(
        &r,
        &["strip", "-o", out.to_str().unwrap(), src.to_str().unwrap()],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).starts_with("strip: 1 written, 0 copied as-is, 0 skipped, 0 failed"),
        "{}",
        text(&o.stdout)
    );
    let written = std::fs::read(out.join("P1.JPG")).unwrap();
    assert!(!written.windows(7).any(|w| w == b"TestCam"));
    assert_eq!(std::fs::read(&src).unwrap(), before, "source untouched");
}

#[test]
fn orient_copies_an_upright_photo() {
    let r = root("orient");
    jpeg_with_make(&r.join("in/a.jpg"));
    let out = r.join("out");
    let o = blik(
        &r,
        &[
            "orient",
            "-o",
            out.to_str().unwrap(),
            r.join("in").to_str().unwrap(),
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains("0 written, 1 copied as-is"),
        "{}",
        text(&o.stdout)
    );
    assert_eq!(
        std::fs::read(out.join("a.jpg")).unwrap(),
        std::fs::read(r.join("in/a.jpg")).unwrap()
    );
}

#[test]
fn encoder_flags_and_foreign_flags_are_refused() {
    let r = root("flags");
    jpeg_with_make(&r.join("in/a.jpg"));
    let input = r.join("in");
    let input = input.to_str().unwrap();
    for (args, msg) in [
        (
            vec!["strip", "-o", "x", "--to", "png", input],
            "--to is a shrink / convert option",
        ),
        (
            vec!["orient", "-o", "x", "--quality", "80", input],
            "--quality is a shrink / convert option",
        ),
        (
            vec!["strip", "-o", "x", "--srgb", input],
            "--srgb is a shrink / convert option",
        ),
        (
            vec!["orient", "-o", "x", "--gps-only", input],
            "unknown flag '--gps-only'",
        ),
        (
            vec!["strip", "-o", "x", "--allow-lossy", input],
            "unknown flag '--allow-lossy'",
        ),
    ] {
        let o = blik(&r, &args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(
            text(&o.stderr).contains(msg),
            "{args:?}: {}",
            text(&o.stderr)
        );
        assert!(
            text(&o.stderr).contains("blik strip  -o DIR"),
            "the strip usage"
        );
    }
    assert!(!r.join("x").exists(), "nothing written");
}
