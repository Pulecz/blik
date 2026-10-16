//! `blik recompress` through the real binary: JPEG -> JPEG XL -> the identical JPEG, the skips,
//! the flag checks. Config and state homes point into cargo's per-target scratch dir.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]
#![cfg(feature = "jxl")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-recompress-{name}"));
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

/// A fixture of blik-core's testdata (made by cjxl, see decode.rs).
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../blik-core/testdata")
        .join(name)
}

fn ok(o: &Output) -> String {
    let stdout = String::from_utf8_lossy(&o.stdout).into_owned();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{stdout}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    stdout
}

#[test]
fn restore_gives_the_jpeg_back_and_skips_pixel_jxl() {
    let r = root("restore");
    std::fs::copy(fixture("jxl-rot6.jxl"), r.join("in/photo.jxl")).unwrap();
    std::fs::copy(fixture("jxl-lossless.jxl"), r.join("in/pixels.jxl")).unwrap();
    let (input, out) = (r.join("in"), r.join("out"));
    let o = blik(
        &r,
        &[
            "recompress",
            "--restore",
            "-o",
            out.to_str().unwrap(),
            input.to_str().unwrap(),
        ],
    );
    let stdout = ok(&o);
    assert!(
        stdout.starts_with(
            "recompress: 1 written, 0 copied as-is, 1 skipped (JPEG XL without a stored JPEG 1)"
        ),
        "{stdout}"
    );
    assert_eq!(
        std::fs::read(out.join("photo.jpg")).unwrap(),
        std::fs::read(fixture("jxl-rot6.jpg")).unwrap()
    );
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn recompress_round_trip_when_cjxl_is_installed() {
    if blik_core::recompress::tool_available().is_err() {
        eprintln!("SKIP recompress_round_trip_when_cjxl_is_installed: no cjxl");
        return;
    }
    let r = root("round");
    std::fs::copy(fixture("jxl-rot6.jpg"), r.join("in/photo.jpg")).unwrap();
    std::fs::copy(fixture("jxl-src.png"), r.join("in/drawing.png")).unwrap();
    let (input, jxl, back) = (r.join("in"), r.join("jxl"), r.join("back"));
    let stdout = ok(&blik(
        &r,
        &[
            "recompress",
            "-o",
            jxl.to_str().unwrap(),
            input.to_str().unwrap(),
        ],
    ));
    assert!(
        stdout.starts_with("recompress: 1 written, 0 copied as-is, 1 skipped (not a JPEG 1)"),
        "{stdout}"
    );
    assert!(jxl.join("photo.jxl").is_file());
    ok(&blik(
        &r,
        &[
            "recompress",
            "--restore",
            "-o",
            back.to_str().unwrap(),
            jxl.to_str().unwrap(),
        ],
    ));
    assert_eq!(
        std::fs::read(back.join("photo.jpg")).unwrap(),
        std::fs::read(r.join("in/photo.jpg")).unwrap(),
        "byte for byte"
    );
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn recompress_flag_checks() {
    let r = root("flags");
    for (args, msg) in [
        (vec!["recompress", "in"], "-o DIR is required"),
        (
            vec!["recompress", "-o", "x", "--quality", "80", "in"],
            "--quality is a shrink / convert option",
        ),
        (
            vec!["optimize", "-o", "x", "--restore", "in"],
            "unknown flag '--restore'",
        ),
    ] {
        let o = blik(&r, &args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&o.stderr).contains(msg),
            "{msg}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&r);
}
