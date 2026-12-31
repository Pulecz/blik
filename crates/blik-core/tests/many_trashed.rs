//! T-623: a file put into the trash costs the same however full the trash is. blik listed the whole trash before and after
//! each file to learn which entry was its own: 10,000 files read 100 million names. One test in its own binary: where the
//! trash lies is the process's.
#![cfg(target_os = "linux")]

#[path = "../src/temp_root.rs"]
mod temp_root;

use std::path::{Path, PathBuf};
use std::time::Instant;

use blik_core::fileops::{restore_trashed, trash_with_id, TrashId};

fn put(at: &Path, text: &str) -> PathBuf {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
    at.to_path_buf()
}

#[test]
fn thousands_of_files_are_told_apart_in_a_full_trash() {
    let d = temp_root::temp_root().join("many-trashed");
    std::fs::create_dir(&d).unwrap();
    std::env::set_var("XDG_DATA_HOME", d.join("data"));
    let info = d.join("data/Trash/info");
    let gone = |file: &Path| -> TrashId { trash_with_id(file).unwrap().expect("told apart") };
    let name_of = |id: &TrashId| id.at.file_name().unwrap().to_str().unwrap().to_owned();

    // one name from three folders, the second one's place free again
    let same = ["a", "b", "c"].map(|f| put(&d.join(f).join("x.jpg"), f));
    let ids = same.each_ref().map(|f| gone(f));
    let names = ids.each_ref().map(name_of);
    assert_eq!(
        names,
        ["x.jpg.trashinfo", "x.jpg.2.trashinfo", "x.jpg.3.trashinfo"]
    );
    restore_trashed(&ids[1], &same[1]).unwrap();
    assert_eq!(name_of(&gone(&same[1])), "x.jpg.2.trashinfo");
    for (id, file) in [(&ids[0], &same[0]), (&ids[2], &same[2])] {
        restore_trashed(id, file).unwrap();
        let folder = file.parent().unwrap().file_name().unwrap();
        assert_eq!(
            std::fs::read_to_string(file).unwrap(),
            folder.to_str().unwrap()
        );
    }
    // a file without a note has the first name
    put(&d.join("data/Trash/files/y.jpg"), "whose is it");
    assert_eq!(
        name_of(&gone(&put(&d.join("y.jpg"), "y"))),
        "y.jpg.2.trashinfo"
    );

    let count = 6000;
    let files: Vec<PathBuf> = (0..count)
        .map(|i| put(&d.join(format!("many/{i:05}.jpg")), ""))
        .collect();
    let mut each = Vec::with_capacity(count);
    let ids: Vec<TrashId> = files
        .iter()
        .map(|f| {
            let t = Instant::now();
            let id = gone(f);
            each.push(t.elapsed());
            id
        })
        .collect();
    println!(
        "{count} trashed: {:?}",
        each.iter().sum::<std::time::Duration>()
    );
    assert_eq!(std::fs::read_dir(&info).unwrap().count(), count + 2);
    assert_eq!(
        name_of(&ids[count - 1]),
        format!("{:05}.jpg.trashinfo", count - 1)
    );
    std::fs::remove_dir_all(&d).unwrap();
    // the usual file of the first thousand against that of the last: a slow disk is slow for both
    let usual = |of: &mut [std::time::Duration]| {
        of.sort();
        of[of.len() / 2]
    };
    let (first, last) = (usual(&mut each[..1000]), usual(&mut each[count - 1000..]));
    assert!(
        last < first * 3,
        "{first:?} a file at first, {last:?} at the end"
    );
}
