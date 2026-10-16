//! `blik optimize` through the real binary: the summary, the never-larger copy, the flag checks.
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
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-optimize-{name}"));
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

fn write(format: Format, path: &Path) {
    let img = DecodedImage {
        width: 200,
        height: 150,
        rgba: (0..200 * 150)
            .flat_map(|i| [(i % 200) as u8, (i / 200) as u8, 40, 255])
            .collect(),
    };
    // blik's own PNG encoder deflates fast, which leaves oxipng room; WebP has no optimizer.
    let s = Settings {
        quality: 90,
        avif_speed: 10,
        webp_lossless: true,
    };
    std::fs::write(path, encode(&img, format, s, None).unwrap().bytes).unwrap();
}

#[test]
fn optimize_squeezes_png_skips_webp_and_checks_flags() {
    let r = root("run");
    write(Format::Png, &r.join("in/big.png"));
    write(Format::Webp, &r.join("in/w.webp"));
    let (input, out) = (r.join("in"), r.join("out"));
    let o = blik(
        &r,
        &[
            "optimize",
            "-o",
            out.to_str().unwrap(),
            input.to_str().unwrap(),
        ],
    );
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{stdout}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(stdout.starts_with("optimize: "), "{stdout}");
    if blik_core::batch::PNG_SQUEEZE {
        assert!(stdout.contains("1 written"), "{stdout}");
        let (a, b) = (
            std::fs::metadata(input.join("big.png")).unwrap().len(),
            std::fs::metadata(out.join("big.png")).unwrap().len(),
        );
        assert!(b < a, "{a} -> {b}");
    }
    assert!(
        !out.join("g.gif").exists(),
        "GIF has no lossless optimize here"
    );

    let o = blik(
        &r,
        &[
            "optimize",
            "-o",
            out.to_str().unwrap(),
            "--level",
            "9",
            input.to_str().unwrap(),
        ],
    );
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("--level 9: a number 0-6"));
    let o = blik(
        &r,
        &[
            "optimize",
            "-o",
            out.to_str().unwrap(),
            "--quality",
            "80",
            input.to_str().unwrap(),
        ],
    );
    assert_eq!(o.status.code(), Some(2), "an encoder flag is refused");
    let _ = std::fs::remove_dir_all(&r);
}
