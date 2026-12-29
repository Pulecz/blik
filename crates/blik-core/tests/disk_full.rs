//! T-622: a disk that fills up while blik writes a new file. The cut file goes away again: left there, it has the name of a
//! whole one, and the next try says that the name is taken. The kernel's limit on a file's size stands in for the full
//! disk. One test in its own binary: the limit and the variables are the process's.
#![cfg(unix)]

mod common;

use std::path::Path;

use blik_core::{config, fileops, organize, pack, save};

/// No file of this process grows beyond this.
const MOST: libc::rlim_t = 2000;

/// The disk is full as long as this lives. The test's own words go to a file too when a log is kept.
struct Full;

impl Full {
    fn new() -> Self {
        // SAFETY: a signal ignored, a plain call; no other test runs in this process
        unsafe { libc::signal(libc::SIGXFSZ, libc::SIG_IGN) };
        Self::limit(MOST);
        Full
    }

    fn limit(most: libc::rlim_t) {
        let limit = libc::rlimit {
            rlim_cur: most,
            rlim_max: libc::RLIM_INFINITY,
        };
        // SAFETY: a whole struct that lives as long as the call
        assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_FSIZE, &limit) }, 0);
    }
}

impl Drop for Full {
    fn drop(&mut self) {
        Self::limit(libc::RLIM_INFINITY);
    }
}

#[test]
fn a_write_that_fails_leaves_no_cut_file() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("disk-full");
    common::remove_tree(&root);
    let (from, to) = (root.join("from"), root.join("to"));
    std::fs::create_dir_all(&from).unwrap();
    std::fs::create_dir_all(&to).unwrap();
    std::env::set_var("BLIK_CONFIG_HOME", &to);
    std::env::set_var("BLIK_STATE_HOME", root.join("state"));
    let big = vec![7u8; 5 * MOST as usize];
    let source = from.join("a.jpg");
    std::fs::write(&source, &big).unwrap();
    let full = Full::new();
    let archive = pack::Archive {
        name: "pages".into(),
        pages: vec![source.clone()],
    };
    let chrome = blik_core::chrome::Chrome::default();
    let failed = [
        (
            "a copy saved",
            save::write_new(&to.join("b.jpg"), &big, Some(&source)).err(),
        ),
        ("a copy", fileops::copy_into(&source, &[], &to).err()),
        (
            "a new file",
            fileops::write_new_retrying(&to, "c.jpg".as_ref(), &big, &[&source]).err(),
        ),
        (
            "an archive",
            pack::write(pack::Kind::Cbz, &archive, &to).err(),
        ),
        (
            "blik init",
            match config::init() {
                config::InitResult::Failed(why) => Some(why),
                _ => None,
            },
        ),
        ("the first start", config::write_first_run(chrome).err()),
    ];
    for (what, why) in failed {
        assert!(why.is_some(), "{what}: the write failed");
    }
    let names = |dir: &Path| {
        let all = std::fs::read_dir(dir).unwrap();
        let mut all: Vec<_> = all.map(|e| e.unwrap().file_name()).collect();
        all.sort();
        all
    };
    assert!(names(&to).is_empty(), "cut files: {:?}", names(&to));

    // the log of a rename is full after a few files: what it does not hold has not moved, and the rest can be undone
    let many = root.join("many");
    std::fs::create_dir_all(&many).unwrap();
    let moves = (0..30).map(|n| organize::Move {
        from: many.join(format!("{n:02}.jpg")),
        to: many.join(format!("new/{n:02}.jpg")),
        companion: false,
        below: None,
    });
    let plan = organize::plan_of(moves.collect());
    for m in &plan.moves {
        std::fs::write(&m.from, "x").unwrap();
    }
    let before = names(&many);
    let log = root.join("log.toml");
    let done = organize::apply(&plan, &log, "rename").unwrap();
    drop(full);
    assert!((2..20).contains(&done.moved), "{done:?}");
    assert_eq!(done.failed.len(), 1, "{done:?}");
    assert_eq!(names(&many.join("new")).len(), done.moved);
    assert_eq!(names(&many).len(), 30 - done.moved + 1);
    let back = organize::undo(&log).unwrap();
    assert!(back.complete && back.restored == done.moved, "{back:?}");
    assert_eq!(names(&many), before);
    common::remove_tree(&root);
}
