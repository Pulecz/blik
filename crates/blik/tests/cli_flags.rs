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
