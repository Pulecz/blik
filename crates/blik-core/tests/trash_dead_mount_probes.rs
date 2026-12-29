//! T-162: which trash calls reach every mount. Each probe is `#[ignore]`d, so `just test` skips
//! them; `scripts/dead-mount-test.py` runs each in its own process, with a FUSE mount that never
//! answers present and XDG_DATA_HOME / BLIK_PROBE_DIR in its scratch dir (one filesystem, so the
//! home trash is the file's trash), and reports which ones hang.
#![cfg(not(target_os = "macos"))]

use std::path::PathBuf;

/// A fresh file in the probe dir the script names.
fn probe_file(name: &str) -> PathBuf {
    let dir = PathBuf::from(std::env::var_os("BLIK_PROBE_DIR").expect("BLIK_PROBE_DIR"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, b"probe").unwrap();
    path
}

#[test]
#[ignore = "scripts/dead-mount-test.py runs it"]
fn crate_trash_folders() {
    #[expect(
        let_underscore_drop,
        reason = "the probe checks that the call returns, not what it returns"
    )]
    let _ = trash::os_limited::trash_folders();
}

#[test]
#[ignore = "scripts/dead-mount-test.py runs it"]
fn crate_list() {
    #[expect(
        let_underscore_drop,
        reason = "the probe checks that the call returns, not what it returns"
    )]
    let _ = trash::os_limited::list();
}

#[test]
#[ignore = "scripts/dead-mount-test.py runs it"]
fn crate_delete() {
    trash::delete(probe_file("crate-delete.txt")).unwrap();
}

#[test]
#[ignore = "scripts/dead-mount-test.py runs it"]
fn blik_trash_and_restore() {
    let path = probe_file("blik-restore.txt");
    let id = blik_core::fileops::trash_with_id(&path)
        .unwrap()
        .expect("the trash item is told apart");
    assert!(!path.exists());
    blik_core::fileops::restore_trashed(&id, &path).unwrap();
    assert!(path.exists());
}

#[test]
#[ignore = "scripts/dead-mount-test.py runs it"]
fn blik_untrash() {
    let path = probe_file("blik-untrash.txt");
    blik_core::fileops::trash(&path).unwrap();
    blik_core::fileops::untrash(&path).unwrap();
    assert!(path.exists());
}
