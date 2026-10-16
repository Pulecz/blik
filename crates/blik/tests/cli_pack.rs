//! `blik pack` through the real binary: one archive per folder, the summary, the flag checks.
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
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-pack-{name}"));
    let _ = std::fs::remove_dir_all(&r);
    std::fs::create_dir_all(r.join("Book/ch 2")).unwrap();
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

fn page(path: &Path, format: Format) {
    let img = DecodedImage {
        width: 40,
        height: 30,
        rgba: (0..40 * 30)
            .flat_map(|i| [(i % 40) as u8 * 6, 50, 90, 255])
            .collect(),
    };
    let s = Settings {
        quality: 85,
        avif_speed: 10,
        webp_lossless: true,
    };
    std::fs::write(path, encode(&img, format, s, None).unwrap().bytes).unwrap();
}

#[test]
fn packs_each_folder_and_checks_its_flags() {
    let r = root("run");
    page(&r.join("Book/p2.jpg"), Format::Jpeg);
    page(&r.join("Book/p10.png"), Format::Png);
    page(&r.join("Book/ch 2/a.jpg"), Format::Jpeg);
    let (book, out) = (r.join("Book"), r.join("out"));
    let o = blik(
        &r,
        &[
            "pack",
            "--cbz",
            "-r",
            "-o",
            out.to_str().unwrap(),
            book.to_str().unwrap(),
        ],
    );
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{stdout}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        stdout.starts_with("pack: 2 cbz written (3 pages,"),
        "{stdout}"
    );
    assert!(out.join("Book.cbz").is_file() && out.join("Book/ch 2.cbz").is_file());

    let o = blik(
        &r,
        &[
            "pack",
            "--pdf",
            "-o",
            out.to_str().unwrap(),
            book.to_str().unwrap(),
        ],
    );
    assert!(String::from_utf8_lossy(&o.stdout).contains("1 page decoded"));
    let pdf = std::fs::read(out.join("Book.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));

    for (args, msg) in [
        (
            vec!["pack", "-o", "x", "Book"],
            "--cbz or --pdf is required",
        ),
        (
            vec!["pack", "--cbz", "--pdf", "-o", "x", "Book"],
            "not both",
        ),
        (vec!["pack", "--cbz", "Book"], "-o DIR is required"),
    ] {
        let o = blik(&r, &args);
        assert_eq!(o.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&o.stderr).contains(msg), "{msg}");
    }
    let _ = std::fs::remove_dir_all(&r);
}
