//! Cull trash -> undo through the REAL XDG trash (the `trash` crate), never the owner's: XDG_DATA_HOME
//! points into cargo's per-target scratch dir, the images live beside it on the same filesystem.
//! One test in its own binary, so setting the variable races nothing.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use blik_core::cull::{trash_targets, undo_last};
use blik_core::fileops::CompanionRule;
use blik_core::{Playlist, Source};

#[test]
fn trash_then_one_undo_brings_image_and_json_sidecar_back_fast() {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cull-undo-system-trash");
    let _ = std::fs::remove_dir_all(&root);
    let data_home = root.join("xdg-data");
    std::fs::create_dir_all(&data_home).unwrap();
    std::env::set_var("XDG_DATA_HOME", &data_home);
    let dir = root.join("photos");
    std::fs::create_dir_all(&dir).unwrap();
    let img = dir.join("image-1245.jpeg");
    let side = dir.join("image-1245.jpeg.json");
    std::fs::write(&img, b"jpeg").unwrap();
    std::fs::write(&side, b"{}").unwrap();
    std::fs::write(dir.join("other.jpeg"), b"jpeg").unwrap();

    let mut pl = Playlist::new(
        [img.clone(), dir.join("other.jpeg")]
            .into_iter()
            .map(Source::File),
        0,
    );
    let mut undo = None;
    let o = trash_targets(&mut pl, &mut undo, false, &CompanionRule::builtin());
    assert!(o.status.contains("trashed"), "{}", o.status);
    assert!(!img.exists() && !side.exists());

    let t = std::time::Instant::now();
    let o = undo_last(&mut pl, &mut undo);
    let took = t.elapsed();
    eprintln!("undo_last took {took:?}: {}", o.status);
    assert!(
        img.exists() && side.exists(),
        "one undo restores both: {}",
        o.status
    );
    assert!(undo.is_none(), "nothing left to retry");
    assert_eq!(pl.items().len(), 2);

    // Redo trashes the same image (and its sidecar) again; a second undo brings both back again.
    let (_, redo) = {
        let mut slot = None;
        trash_targets(&mut pl, &mut slot, false, &CompanionRule::builtin());
        blik_core::cull::undo_op(&mut pl, &mut slot, true)
    };
    let mut slot = None;
    let o = blik_core::cull::redo(
        &mut pl,
        &mut slot,
        &redo.unwrap(),
        &CompanionRule::builtin(),
    );
    assert!(!img.exists() && !side.exists(), "redo: {}", o.status);
    undo_last(&mut pl, &mut slot);
    assert!(img.exists() && side.exists());
    let _ = std::fs::remove_dir_all(&root);
}
