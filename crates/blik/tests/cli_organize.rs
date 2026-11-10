//! `blik rename` / `blik datefolders` / `blik undo` through the real binary: the dry run changes
//! nothing, --apply moves and logs into the scratch state dir, undo puts everything back. Config,
//! state and data homes point into cargo's per-target scratch dir, never the owner's.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use blik_core::encode::{encode, Format, Meta, Settings};
use blik_core::DecodedImage;

fn root(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-organize-{name}"));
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

/// A JPEG whose EXIF says DateTimeOriginal = `date`.
fn dated(path: &Path, date: &str) {
    let mut t = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
    for v in [1u16, 0x8769, 4] {
        t.extend_from_slice(&v.to_le_bytes());
    }
    for v in [1u32, 26, 0] {
        t.extend_from_slice(&v.to_le_bytes());
    }
    for v in [1u16, 0x9003, 2] {
        t.extend_from_slice(&v.to_le_bytes());
    }
    for v in [20u32, 44, 0] {
        t.extend_from_slice(&v.to_le_bytes());
    }
    t.extend_from_slice(date.as_bytes());
    t.push(0);
    let img = DecodedImage {
        width: 8,
        height: 8,
        rgba: vec![99; 8 * 8 * 4],
    };
    let meta = Meta {
        exif: Some(t),
        ..Meta::default()
    };
    let s = Settings {
        quality: 80,
        avif_speed: 10,
        webp_lossless: false,
    };
    std::fs::write(
        path,
        encode(&img, Format::Jpeg, s, Some(&meta)).unwrap().bytes,
    )
    .unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn rename_dry_run_apply_and_undo() {
    let r = root("rename");
    let input = r.join("in");
    dated(&input.join("P1.jpg"), "2026:10:07 14:32:05");
    std::fs::write(input.join("P1.xmp"), b"sidecar").unwrap();
    let before = names(&input);
    let dir = input.to_str().unwrap();

    let o = blik(&r, &["rename", dir]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains("20261007_143205_P1.jpg"), "{out}");
    assert!(out.contains("dry run, nothing changed"), "{out}");
    assert_eq!(names(&input), before, "a dry run changes nothing");

    let o = blik(&r, &["rename", "--apply", dir]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(text(&o.stdout).contains("undo log"), "{}", text(&o.stdout));
    assert_eq!(
        names(&input),
        ["20261007_143205_P1.jpg", "20261007_143205_P1.xmp"]
    );

    let o = blik(&r, &["undo"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(
        text(&o.stdout).contains("2 restored"),
        "{}",
        text(&o.stdout)
    );
    assert_eq!(names(&input), before);
    let o = blik(&r, &["undo"]);
    assert!(
        text(&o.stdout).contains("nothing to undo"),
        "{}",
        text(&o.stdout)
    );
}

#[test]
fn datefolders_apply_and_undo() {
    let r = root("folders");
    let input = r.join("in");
    dated(&input.join("a.jpg"), "2026:10:07 14:32:05");
    let dir = input.to_str().unwrap();
    let o = blik(&r, &["datefolders", "--apply", dir]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(input.join("2026/2026-10-07/a.jpg").is_file());
    let o = blik(&r, &["undo"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(names(&input), ["a.jpg"]);
}

#[test]
fn bad_input_is_a_usage_error() {
    let r = root("usage");
    let o = blik(&r, &["rename"]);
    assert_eq!(o.status.code(), Some(2));
    let o = blik(&r, &["datefolders", r.join("nope").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("not found"));
}

#[test]
fn fixext_and_rawsplit_dry_run_apply_and_undo() {
    let r = root("fixext");
    let input = r.join("in");
    dated(&input.join("real.jpg"), "2026:10:07 14:32:05");
    // a JPEG saved as .png, and a RAW+JPEG pair
    std::fs::copy(input.join("real.jpg"), input.join("wrong.png")).unwrap();
    std::fs::write(input.join("real.NEF"), b"raw").unwrap();
    let dir = input.to_str().unwrap();
    let o = blik(&r, &["fixext", dir]);
    let out = text(&o.stdout);
    assert!(
        out.contains("wrong.png -> wrong.jpg") && out.contains("dry run"),
        "{out}"
    );
    assert!(
        out.contains("extension already right 1, unknown format 0"),
        "{out}"
    );
    let o = blik(&r, &["fixext", "--apply", dir]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(input.join("wrong.jpg").is_file());
    let o = blik(&r, &["rawsplit", "--apply", dir]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert!(input.join("RAW/real.NEF").is_file());
    assert!(
        text(&o.stdout).contains("no RAW partner 1"),
        "{}",
        text(&o.stdout)
    );
    // undo both, newest first
    for _ in 0..2 {
        let o = blik(&r, &["undo"]);
        assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    }
    assert_eq!(names(&input), ["real.NEF", "real.jpg", "wrong.png"]);
    let o = blik(&r, &["rawsplit", "--mtime-fallback", dir]);
    assert_eq!(o.status.code(), Some(2), "rename-only flag refused");
}

#[test]
fn rename_tokens_and_genre_on_the_command_line() {
    let r = root("genre");
    let input = r.join("in");
    dated(&input.join("P1.jpg"), "2026:10:07 14:32:05");
    dated(&input.join("P2.jpg"), "2026:10:07 14:32:06");
    let dir = input.to_str().unwrap();
    let conf = r.join("config");
    std::fs::create_dir_all(&conf).unwrap();
    let write = |extra: &str| {
        std::fs::write(
            conf.join("config.toml"),
            format!("[organize]\nrename_pattern = \"%Y%m%d_{{genre}}_{{n}}\"\n{extra}"),
        )
        .unwrap();
    };
    // the genre plugin off: the run is refused before it plans, nothing changes
    write("[plugins]\ngenre = false\n");
    let o = blik(&r, &["rename", "--apply", dir]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    assert!(
        text(&o.stderr).contains("needs the genre plugin, which is off ([plugins] wasm, genre)"),
        "{}",
        text(&o.stderr)
    );
    assert_eq!(names(&input), ["P1.jpg", "P2.jpg"]);
    // on: a date-only EXIF is uncategorized; the dry run names what the apply does
    write("");
    let version = Command::new(env!("CARGO_BIN_EXE_blik"))
        .arg("--version")
        .output()
        .unwrap();
    let want = [
        "20261007_uncategorized_1.jpg",
        "20261007_uncategorized_2.jpg",
    ];
    let o = blik(&r, &["rename", dir]);
    if !text(&version.stdout).contains(" wasm") {
        assert_eq!(o.status.code(), Some(2));
        assert!(
            text(&o.stderr).contains("needs a build with plugins"),
            "{}",
            text(&o.stderr)
        );
        return;
    }
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    for w in want {
        assert!(text(&o.stdout).contains(w), "{}", text(&o.stdout));
    }
    let o = blik(&r, &["rename", "--apply", dir]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(names(&input), want);
    let o = blik(&r, &["rename", dir]);
    assert!(
        text(&o.stdout).contains("already named 2"),
        "{}",
        text(&o.stdout)
    );
}
