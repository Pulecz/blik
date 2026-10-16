//! Bare `blik` resumes the last session (T-012, D-088). Only the refusals run here - a resume that
//! works opens a window. Config and state homes point into cargo's per-target scratch dir, never the
//! owner's.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root(name: &str) -> PathBuf {
    let r = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-session-{name}"));
    let _ = std::fs::remove_dir_all(&r);
    std::fs::create_dir_all(r.join("state")).unwrap();
    std::fs::create_dir_all(r.join("config")).unwrap();
    r
}

fn blik(root: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_blik"))
        .env("BLIK_CONFIG_HOME", root.join("config"))
        .env("BLIK_STATE_HOME", root.join("state"))
        .env("XDG_CONFIG_HOME", root.join("xdg-config"))
        .env("XDG_STATE_HOME", root.join("xdg-state"))
        .env("XDG_DATA_HOME", root.join("xdg-data"))
        .output()
        .expect("blik runs")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn bare_blik_without_a_session_says_there_is_nothing_to_resume() {
    let r = root("none");
    let o = blik(&r);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        stderr(&o).contains("no earlier session to resume"),
        "{}",
        stderr(&o)
    );
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn bare_blik_names_a_last_folder_that_is_gone() {
    let r = root("gone");
    let gone = r.join("vanished folder");
    std::fs::write(
        r.join("state/session.toml"),
        format!(
            "[last]\ndir = {:?}\nfile = \"a.jpg\"\n",
            gone.display().to_string()
        ),
    )
    .unwrap();
    let o = blik(&r);
    assert_eq!(o.status.code(), Some(2));
    let err = stderr(&o);
    assert!(
        err.contains("is gone") && err.contains("vanished folder"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn bare_blik_with_resume_off_reads_no_session() {
    let r = root("off");
    let dir = r.join("photos");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        r.join("state/session.toml"),
        format!(
            "[last]\ndir = {:?}\nfile = \"a.jpg\"\n",
            dir.display().to_string()
        ),
    )
    .unwrap();
    std::fs::write(r.join("config/config.toml"), "[session]\nresume = false\n").unwrap();
    let o = blik(&r);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        stderr(&o).contains("[session] resume = false"),
        "{}",
        stderr(&o)
    );
    let _ = std::fs::remove_dir_all(&r);
}
