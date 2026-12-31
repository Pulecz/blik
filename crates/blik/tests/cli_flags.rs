//! Command lines `main` refuses before a window is made.

mod common;

use std::path::Path;
use std::process::Command;

/// A self-test without a folder read the first of no paths and panicked.
#[test]
fn a_self_test_without_a_path_is_refused() {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-flags");
    common::remove_tree(&r);
    std::fs::create_dir_all(&r).unwrap();
    let socket = format!("--input-ipc-server={}", r.join("sock").display());
    for test in [
        "--selftest-collage",
        "--selftest",
        "--selftest-thumbs",
        "--selftest-decode",
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_blik"))
            .arg(test)
            .args(cfg!(feature = "ipc").then_some(&socket))
            .env("BLIK_CONFIG_HOME", r.join("config"))
            .env("BLIK_STATE_HOME", r.join("state"))
            .env("XDG_CONFIG_HOME", r.join("xdg-config"))
            .env("XDG_STATE_HOME", r.join("xdg-state"))
            .env("XDG_DATA_HOME", r.join("xdg-data"))
            .output()
            .expect("blik runs");
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{test}: {said}");
        assert!(
            said.contains("needs the folder or the file"),
            "{test}: {said}"
        );
    }
    common::remove_tree(&r);
}

/// `blik *` in a folder somebody else filled: a name that begins with a dash is no flag (T-563, auditer 362b6798).
#[test]
fn a_file_named_like_a_flag_is_never_one() {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-dash-names");
    common::remove_tree(&r);
    std::fs::create_dir_all(r.join("--mpv-config=evil")).unwrap();
    let png = common::png(16, 12);
    for name in ["a.png", "-r", "-x.png"] {
        std::fs::write(r.join(name), &png).unwrap();
    }
    std::fs::write(r.join("--config=evil.toml"), "").unwrap();
    std::fs::write(r.join("undo"), "").unwrap();
    std::fs::write(r.join("undo.log"), "").unwrap();
    let blik = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_blik"))
            .args(args)
            .current_dir(&r)
            .env("BLIK_CONFIG_HOME", r.join("h/config"))
            .env("BLIK_STATE_HOME", r.join("h/state"))
            .env("XDG_CONFIG_HOME", r.join("h/xdg-config"))
            .env("XDG_STATE_HOME", r.join("h/xdg-state"))
            .env("XDG_DATA_HOME", r.join("h/xdg-data"))
            .output()
            .expect("blik runs");
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        (o.status.code(), said)
    };
    // what a shell makes of `*`, for the viewer and for a subcommand
    for args in [
        &["--config=evil.toml", "a.png", "--selftest-collage"][..],
        &["a.png", "--mpv-config=evil", "--selftest-collage"],
        &["check", "-r", "a.png"],
        &["strip", "-o", "out", "-r", "a.png"],
        &["pack", "--cbz", "-o", "out", "-r", "a.png"],
        &["sheet", "-o", "out", "-r", "a.png"],
        &["fixext", "-r", "a.png"],
    ] {
        let (code, said) = blik(args);
        assert_eq!(code, Some(2), "{args:?}: {said}");
        assert!(said.contains("reads as a flag"), "{args:?}: {said}");
    }
    // after `--` they are files, and without one of that name the flag is a flag
    let (code, said) = blik(&["check", "--", "-r", "-x.png"]);
    assert_eq!(code, Some(0), "{said}");
    let (code, said) = blik(&["check", "a.png", "--recursive"]);
    assert_eq!(code, Some(0), "{said}");
    // `blik *` where the first name is a command that changes files with no flag at all
    let (code, said) = blik(&["undo", "undo.log"]);
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains("a file here has that name"), "{said}");
    common::remove_tree(&r);
}

/// auditer 93b7df5f (T-639): a pipe that somebody left in a folder held blik for good. One the user connected is read.
#[cfg(unix)]
#[test]
fn a_list_is_read_from_a_file_or_from_what_the_shell_connects() {
    use std::io::Write;
    use std::process::Stdio;
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-list");
    common::remove_tree(&r);
    std::fs::create_dir_all(&r).unwrap();
    let made = Command::new("mkfifo").arg(r.join("pipe")).status();
    assert!(made.unwrap().success());
    for (list, given, want) in [
        ("pipe", "", "not a regular file"),
        ("/dev/stdin", "#EXTM3U\n\n", "no item in it"),
        ("/dev/stdin", "ftp://h/a.jpg\n", "ftp:// is not opened"),
    ] {
        let mut blik = Command::new(env!("CARGO_BIN_EXE_blik"))
            .arg(format!("--playlist={list}"))
            .current_dir(&r)
            .env("BLIK_CONFIG_HOME", r.join("config"))
            .env("BLIK_STATE_HOME", r.join("state"))
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("blik runs");
        let mut theirs = blik.stdin.take().unwrap();
        // the first one may end before that, without a look at it
        let sent = theirs.write_all(given.as_bytes());
        assert!(sent.is_ok() || list == "pipe", "{list}: {sent:?}");
        drop(theirs);
        let o = blik.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "{list}: {said}");
        assert!(said.contains(want), "{list}: {said}");
    }
    common::remove_tree(&r);
}

/// T-615: a wrong flag gets its error and one line, `--help` one screen, `--help all` every flag.
#[test]
fn a_wrong_flag_says_where_the_help_is_and_no_more() {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-help");
    common::remove_tree(&r);
    std::fs::create_dir_all(&r).unwrap();
    let blik = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_blik"))
            .args(args)
            .current_dir(&r)
            .env("BLIK_CONFIG_HOME", r.join("config"))
            .env("BLIK_STATE_HOME", r.join("state"))
            .output()
            .expect("blik runs");
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        (o.status.code(), text(&o.stdout), text(&o.stderr))
    };
    for args in [&["--gird"][..], &["shrink", "--gird"], &["dupes", "--gird"]] {
        let (code, _, said) = blik(args);
        assert_eq!(code, Some(2), "{args:?}: {said}");
        assert_eq!(said.lines().count(), 2, "{args:?}: {said}");
        assert!(said.contains("--gird") && said.contains("--help"), "{said}");
    }
    let (short, full) = (blik(&["--help"]), blik(&["--help", "all"]));
    assert_eq!((short.0, full.0), (Some(0), Some(0)));
    assert!(short.1.contains("--grid") && !short.1.contains("--tile-into"));
    assert!(full.1.contains("--grid") && full.1.contains("--tile-into"));
    common::remove_tree(&r);
}

/// `blik -r check DIR` looked at DIR alone and ended with 0, whatever lay below it (T-622): what stands before a command is
/// the window's, and a command takes none of it but `--config`.
#[test]
fn a_flag_before_a_command_is_refused_with_where_it_goes() {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-before-command");
    common::remove_tree(&r);
    std::fs::create_dir_all(r.join("in/sub")).unwrap();
    std::fs::write(r.join("in/a.png"), common::png(16, 12)).unwrap();
    std::fs::write(r.join("in/sub/cut.png"), &common::png(16, 12)[..40]).unwrap();
    std::fs::write(r.join("c.toml"), "").unwrap();
    let blik = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_blik"))
            .args(args)
            .current_dir(&r)
            .env("BLIK_CONFIG_HOME", r.join("h/config"))
            .env("BLIK_STATE_HOME", r.join("h/state"))
            .output()
            .expect("blik runs");
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        (o.status.code(), said)
    };
    for (before, named) in [
        (&["-r"][..], "-r"),
        (&["--recursive"], "--recursive"),
        (&["--config", "c.toml", "-v"], "-v"),
        (&["--keys=mpv"], "--keys"),
        (&["--no-gpu"], "--no-gpu"),
    ] {
        for command in [
            "check", "stats", "shrink", "rename", "pack", "undo", "theme", "init",
        ] {
            let args = [before, &[command, "in"]].concat();
            let (code, said) = blik(&args);
            assert_eq!(code, Some(2), "{args:?}: {said}");
            let want = format!("{named} stands before {command}");
            assert!(said.contains(&want), "{args:?}: {said}");
        }
    }
    assert!(!r.join("h").exists(), "nothing was written");
    assert_eq!(blik(&["--config", "c.toml", "check", "in"]).0, Some(0));
    assert_eq!(blik(&["--config=c.toml", "check", "-r", "in"]).0, Some(1));
    common::remove_tree(&r);
}
