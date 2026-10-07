//! `blik sheet` through the real binary: pages, the summary, the flag checks.
//! Config and state homes point into cargo's per-target scratch dir, never the owner's.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use blik_core::encode::{encode, Format, Settings};
use blik_core::DecodedImage;

fn root(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-sheet-{name}"));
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
fn sheets_page_and_check_their_flags() {
    let r = root("run");
    for i in 0..5 {
        page(&r.join(format!("Book/p{i}.png")), Format::Png);
    }
    let (book, out) = (r.join("Book"), r.join("out"));
    let o = blik(
        &r,
        &[
            "sheet",
            "--cols",
            "2",
            "--rows",
            "1",
            "--size",
            "64",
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
        stdout.starts_with("sheet: 3 sheets written (5 photos), 0 failed"),
        "{stdout}"
    );
    assert!(out.join("Book-sheet-01.jpg").is_file() && out.join("Book-sheet-03.jpg").is_file());
    for (args, msg) in [
        (vec!["sheet", "Book"], "-o DIR is required"),
        (
            vec!["sheet", "-o", "x", "--cols", "0", "Book"],
            "--cols 0: a number 1-20",
        ),
    ] {
        let o = blik(&r, &args);
        assert_eq!(o.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&o.stderr).contains(msg), "{msg}");
    }
    let _ = std::fs::remove_dir_all(&r);
}
