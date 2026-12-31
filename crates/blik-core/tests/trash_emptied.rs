//! T-621: a place in the trash is free again once the trash was emptied, and the next file of that name takes it. Undo
//! gives back only the very file blik put there, and moves nothing before it knows. The REAL XDG trash, never the
//! owner's: XDG_DATA_HOME points into cargo's per-target scratch dir. One test in its own binary, so setting the
//! variable races nothing; macOS has only the user's own Trash.
#![cfg(not(target_os = "macos"))]

mod common;

use std::path::Path;

use blik_core::cull::{send_to_dir, trash_targets, undo_last};
use blik_core::edit_undo::{undo, EditUndo, SystemTrash, UndoMode, UndoPolicy};
use blik_core::fileops::CompanionRule;
use blik_core::{write_crop_undoable, CropRect, Playlist, Source};

fn crop(path: &Path) -> EditUndo {
    let rect = CropRect {
        x: 1,
        y: 1,
        w: 8,
        h: 8,
    };
    let policy = UndoPolicy::new(UndoMode::Trash, 1);
    let (_, rec) = write_crop_undoable(path, rect, 0, policy, &SystemTrash, &[]).unwrap();
    rec.unwrap()
}

#[test]
fn undo_gives_back_only_the_file_blik_put_into_the_trash() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("trash-emptied");
    common::remove_tree(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::env::set_var("XDG_DATA_HOME", root.join("xdg-data"));
    let trash = root.join("xdg-data/Trash");
    let (dir, other) = (root.join("photos"), root.join("other"));
    let path = dir.join("shot.png");
    // a photo of its own for each case, the trash emptied before
    let mut emptied = 0;
    let mut fresh = || {
        if trash.exists() {
            emptied += 1;
            std::fs::rename(&trash, root.join(format!("emptied-{emptied}"))).unwrap();
        }
        for d in [&dir, &other] {
            common::remove_tree(d);
            std::fs::create_dir_all(d).unwrap();
        }
        image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8, y as u8, 7]))
            .save(&path)
            .unwrap();
    };
    let empty = |n: u8| std::fs::rename(&trash, root.join(format!("gone-{n}"))).unwrap();
    let refused = |rec: &EditUndo| {
        let before = std::fs::read(&path).unwrap();
        let e = undo(rec, &SystemTrash, false).unwrap_err();
        assert!(e.contains("not in the trash"), "{e}");
        assert_eq!(
            std::fs::read(&path).unwrap(),
            before,
            "the photo stays as it is"
        );
    };
    // another file with the photo's name goes into the trash, by any program
    let another = || {
        std::fs::write(other.join("shot.png"), b"another photo").unwrap();
        trash::delete(other.join("shot.png")).unwrap();
    };

    fresh();
    let rec = crop(&path);
    empty(1);
    refused(&rec);

    fresh();
    crop(&path);
    let rec = crop(&path);
    empty(2);
    refused(&rec);

    fresh();
    let rec = crop(&path);
    empty(3);
    another();
    refused(&rec);
    assert!(
        trash.join("files/shot.png").exists(),
        "the other stays there"
    );

    // the undo of a delete: nothing comes back, and the older steps can be undone again
    fresh();
    let mut pl = Playlist::new([Source::File(path.clone())], 0);
    let rule = CompanionRule::builtin();
    let mut op = None;
    trash_targets(&mut pl, &mut op, false, &rule);
    empty(4);
    another();
    let o = undo_last(&mut pl, &mut op);
    assert!(o.status.contains("not in the trash"), "{}", o.status);
    assert!(!o.status.contains("retries"), "{}", o.status);
    assert!(!path.exists() && op.is_none() && pl.is_empty());

    // the same for a moved file that somebody deleted since
    fresh();
    let mut pl = Playlist::new([Source::File(path.clone())], 0);
    send_to_dir(&mut pl, &mut op, &[0], &other, false, "", &rule);
    std::fs::remove_file(other.join("shot.png")).unwrap();
    let o = undo_last(&mut pl, &mut op);
    assert!(!o.status.contains("retries"), "{}", o.status);
    assert!(op.is_none(), "{}", o.status);

    // a name that is not UTF-8 went into the trash, and nothing could be told apart there
    #[cfg(target_os = "linux")]
    {
        fresh();
        let odd: std::ffi::OsString =
            std::os::unix::ffi::OsStringExt::from_vec(b"\xff.png".to_vec());
        let odd = dir.join(odd);
        std::fs::rename(&path, &odd).unwrap();
        let original = std::fs::read(&odd).unwrap();
        let rec = crop(&odd);
        undo(&rec, &SystemTrash, false).unwrap();
        assert_eq!(std::fs::read(&odd).unwrap(), original);
    }
    common::remove_tree(&root);
}
