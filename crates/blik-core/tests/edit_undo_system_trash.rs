//! Edit undo through the REAL XDG trash (the `trash` crate), never the owner's: XDG_DATA_HOME points
//! into cargo's per-target scratch dir, and the edited file lives beside it on the same filesystem,
//! so the crate uses that home trash. One test in its own binary, so setting the variable races
//! nothing.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use blik_core::edit_undo::{undo, EditUndo, SystemTrash, UndoMode, UndoPolicy};
use blik_core::{write_crop_undoable, CropRect};

#[test]
fn crop_undo_round_trips_through_the_system_trash() {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("edit-undo-system-trash");
    let _ = std::fs::remove_dir_all(&root);
    let data_home = root.join("xdg-data");
    std::fs::create_dir_all(&data_home).unwrap();
    std::env::set_var("XDG_DATA_HOME", &data_home);

    let dir = root.join("photos");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("shot.png");
    image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8, y as u8, 7]))
        .save(&path)
        .unwrap();
    let original = std::fs::read(&path).unwrap();
    let rect = CropRect {
        x: 4,
        y: 4,
        w: 8,
        h: 8,
    };
    let policy = UndoPolicy::new(UndoMode::Trash, 1);

    // Two crops of the same path in a row: the second record must point at ITS original (the first
    // crop's output), not at whichever trash item for the path is newest.
    let (_, first) = write_crop_undoable(&path, rect, 0, policy, &SystemTrash).unwrap();
    let after_first = std::fs::read(&path).unwrap();
    let (_, second) = write_crop_undoable(&path, rect, 0, policy, &SystemTrash).unwrap();
    let second = second.unwrap();
    match &second {
        EditUndo::Trash { trash_id, .. } => {
            assert!(
                trash_id.starts_with(data_home.to_str().unwrap()),
                "{trash_id}"
            )
        }
        other => panic!("expected a trash record, got {other:?}"),
    }
    undo(&second, &SystemTrash, false).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), after_first);
    assert!(first.is_some());

    // The test trash now holds the first crop's original and the undone edit; the second original left.
    let files = std::fs::read_dir(data_home.join("Trash/files"))
        .unwrap()
        .count();
    assert_eq!(
        files, 2,
        "first original + the undone edit; the restored one left the trash"
    );
    assert_ne!(std::fs::read(&path).unwrap(), original);
    let _ = std::fs::remove_dir_all(&root);
}
