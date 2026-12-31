//! What the window's own thread does for many pictures at once grows with the list, not with the list times the
//! pictures (T-623, the audit's entry 15): 10,000 files moved and undone, or renamed, deleted and made by another
//! program.

#[path = "../src/temp_root.rs"]
mod temp_root;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use blik_core::cull::{self, CullOp};
use blik_core::fileops::CompanionRule;
use blik_core::scan::SortKey;
use blik_core::watch::{self, Change};
use blik_core::{Playlist, Source};

/// Ten times what a test build needs on a quiet machine: beside other builds it took four times as long. What was there
/// before needed 7 and 33 seconds.
const LIMIT: Duration = Duration::from_secs(4);

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let d = temp_root::temp_root().join(format!("big-{name}"));
        std::fs::create_dir(&d).unwrap();
        Folder(d)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            eprintln!("{}: {e}", self.0.display());
        }
    }
}

fn timed<T>(what: &str, sum: &mut Duration, work: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = work();
    println!("{what}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    *sum += t.elapsed();
    out
}

fn names(list: &Playlist) -> Vec<PathBuf> {
    let items = list.items().iter();
    items
        .map(|it| it.source.path().unwrap().to_path_buf())
        .collect()
}

fn numbered(dir: &Path, n: usize) -> impl Iterator<Item = PathBuf> + '_ {
    (0..n).map(move |i| dir.join(format!("{i:05}.jpg")))
}

#[test]
fn ten_thousand_marked_are_moved_and_come_back() {
    let (from, to) = (Folder::new("from"), Folder::new("to"));
    for p in numbered(&from.0, 20_000) {
        std::fs::write(p, b"").unwrap();
    }
    std::fs::write(from.0.join("00001.xmp"), b"").unwrap();
    std::fs::write(from.0.join("00003.jpg.xmp"), b"").unwrap();
    let mut list = Playlist::new(numbered(&from.0, 20_000).map(Source::File), 10_001);
    let was = names(&list);
    let odd: Vec<_> = list.items().iter().map(|it| it.id).collect();
    for id in odd.into_iter().filter(|id| id % 2 == 1) {
        list.mark_toggle(id);
    }

    let (mut sum, mut undo) = (Duration::ZERO, None);
    let job = timed("planned", &mut sum, || {
        let rule = CompanionRule::builtin();
        cull::plan_send(&list, &list.action_targets(), &to.0, false, "u", &rule).unwrap()
    });
    let done = job.run(&|| {});
    let (o, _) = timed("landed", &mut sum, || {
        done.folders();
        cull::apply(&mut list, &mut undo, done)
    });
    assert_eq!(o.status, "moved 10000 images +2 companions  (u)");
    assert!(matches!(&undo, Some(CullOp::Moved(e)) if e.len() == 10_000));
    assert_eq!((list.len(), list.marked_count()), (10_000, 0));
    assert_eq!(names(&list)[list.cursor()], was[10_002], "the next one");

    let job = timed("undo planned", &mut sum, || {
        cull::plan_undo(&mut undo, true).ok().unwrap()
    });
    let done = job.run(&|| {});
    let (o, _) = timed("undo landed", &mut sum, || {
        cull::apply(&mut list, &mut undo, done)
    });
    assert_eq!(o.status, "undo: moved 10000 back");
    assert_eq!(names(&list), was);
    assert_eq!(list.cursor(), 1, "the first that came back");
    assert!(sum < LIMIT, "{sum:?}");
}

#[test]
fn another_program_renames_deletes_and_makes_thousands() {
    let dir = Path::new("/no/such/folder");
    let mut list = Playlist::new(numbered(dir, 20_000).map(Source::File), 7);
    let mut sum = Duration::ZERO;
    let mut take = |what: &str, list: &mut Playlist, change: &Change| {
        timed(what, &mut sum, || {
            watch::apply(list, change, SortKey::Natural, false, true)
        })
    };

    let to = |p: &Path| p.with_extension("png");
    let renamed = numbered(dir, 10_000).map(|p| (p.clone(), to(&p))).collect();
    let change = Change {
        renamed,
        ..Change::default()
    };
    assert_eq!(take("renamed", &mut list, &change).renamed.len(), 10_000);
    assert_eq!(names(&list)[9_999], dir.join("09999.png"));

    let change = Change {
        appeared: numbered(dir, 10_000).collect(),
        ..Change::default()
    };
    assert_eq!(take("made", &mut list, &change).joined.len(), 10_000);
    assert_eq!(
        (list.len(), list.cursor()),
        (30_000, 15),
        "7 and 8 before it"
    );
    assert_eq!(names(&list)[4], dir.join("00002.jpg"));

    // folders that go away, each with a picture in it
    let below = |i: usize| dir.join(format!("sub{i:04}"));
    let some = (0..4_000).map(|i| Source::File(below(i).join("a.jpg")));
    let mut many = Playlist::new(numbered(dir, 20_000).map(Source::File).chain(some), 7);
    let change = Change {
        vanished: (0..4_000).map(below).collect(),
        ..Change::default()
    };
    assert_eq!(take("folders gone", &mut many, &change).left.len(), 4_000);
    assert_eq!(many.len(), 20_000);
    assert!(sum < LIMIT, "{sum:?}");
}
