//! `blik shrink` / `blik convert` through the real binary: exit codes, the summary line, and that a run
//! opens no window and touches no source. Config and state homes point into cargo's per-target scratch
//! dir, never the owner's.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use blik_core::encode::{encode, Format, Settings};
use blik_core::DecodedImage;

fn root(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-batch-{name}"));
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

fn jpeg(path: &Path, w: u32, h: u32) {
    let rgba = (0..w * h)
        .flat_map(|i| [(i % w) as u8, (i / w) as u8, 77, 255])
        .collect();
    let img = DecodedImage {
        width: w,
        height: h,
        rgba,
    };
    let s = Settings {
        quality: 90,
        avif_speed: 10,
        webp_lossless: false,
    };
    std::fs::write(path, encode(&img, Format::Jpeg, s, None).unwrap().bytes).unwrap();
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn missing_out_dir_is_a_usage_error() {
    let r = root("usage");
    jpeg(&r.join("in/a.jpg"), 32, 32);
    let o = blik(&r, &["shrink", r.join("in").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stderr));
    assert!(text(&o.stderr).contains("-o DIR is required"));
    let o = blik(&r, &["convert", "-o", "x", r.join("in").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("needs --to"));
}

#[test]
fn shrink_writes_copies_and_reports() {
    let r = root("happy");
    jpeg(&r.join("in/big.jpg"), 300, 200);
    jpeg(&r.join("in/small.jpg"), 40, 30);
    let before = std::fs::read(r.join("in/big.jpg")).unwrap();
    let out = r.join("out");
    let o = blik(
        &r,
        &[
            "shrink",
            "-o",
            out.to_str().unwrap(),
            "--size",
            "100",
            r.join("in").to_str().unwrap(),
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let stdout = text(&o.stdout);
    assert!(
        stdout.starts_with("shrink: 1 written, 1 copied as-is, 0 skipped, 0 failed;"),
        "{stdout}"
    );
    assert!(out.join("big.jpg").is_file() && out.join("small.jpg").is_file());
    assert_eq!(std::fs::read(r.join("in/big.jpg")).unwrap(), before);
    assert!(!r.join("config").exists(), "a batch run writes no config");
}

#[test]
fn a_failed_file_makes_exit_1() {
    let r = root("fail");
    jpeg(&r.join("in/good.jpg"), 64, 64);
    std::fs::write(r.join("in/broken.jpg"), b"\xFF\xD8\xFF not really a jpeg").unwrap();
    let out = r.join("out");
    let o = blik(
        &r,
        &[
            "convert",
            "-o",
            out.to_str().unwrap(),
            "--to",
            "png",
            r.join("in").to_str().unwrap(),
        ],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stdout));
    assert!(text(&o.stderr).contains("broken.jpg"));
    assert!(text(&o.stdout).contains("1 written"));
    assert!(out.join("good.png").is_file());
}

// AVIF output is the `avif-out` feature (D-087); the minimal build refuses it.
#[cfg(feature = "avif-out")]
#[test]
fn metadata_losses_are_one_summary_line_and_per_file_only_with_v() {
    use blik_core::encode::Meta;
    let r = root("losses");
    let img = DecodedImage {
        width: 16,
        height: 16,
        rgba: vec![128; 16 * 16 * 4],
    };
    let meta = Meta {
        icc: Some(vec![1, 2, 3]),
        ..Meta::default()
    };
    let s = Settings {
        quality: 90,
        avif_speed: 10,
        webp_lossless: false,
    };
    for name in ["a.jpg", "b.jpg"] {
        let bytes = encode(&img, Format::Jpeg, s, Some(&meta)).unwrap().bytes;
        std::fs::write(r.join("in").join(name), bytes).unwrap();
    }
    let run = |out: &str, verbose: bool| {
        let out = r.join(out);
        let mut args = vec!["convert", "--to", "avif", "-o", out.to_str().unwrap()];
        if verbose {
            args.push("-v");
        }
        let input = r.join("in");
        args.push(input.to_str().unwrap());
        let o = blik(&r, &args);
        assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
        (text(&o.stdout), text(&o.stderr))
    };
    let (stdout, stderr) = run("out", false);
    assert!(stdout.contains("not carried: ICC 2"), "{stdout}");
    assert!(!stderr.contains("not carried into"), "{stderr}");
    let (_, stderr) = run("out-v", true);
    assert_eq!(
        stderr.matches("ICC not carried into").count(),
        2,
        "{stderr}"
    );
}
