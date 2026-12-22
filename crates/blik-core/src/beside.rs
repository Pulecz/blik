//! The next folder beside a folder (T-458, D-413): the first one after it, or before it, in the tree's order
//! that holds a file blik lists. It never climbs to another parent and never goes into a mount (the tree's rule:
//! a shut-off network drive must not hold anything up); how many mounts it passed over comes back with the
//! answer, so "none" can say so. It reads the disk: call it from a thread.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::scan::{is_image, is_video, natural_cmp, scan_dir_with};
use crate::tree::{read_children, Children};

/// What a folder holds, as a list would show it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Holds {
    pub pictures: usize,
    pub videos: usize,
    /// Comic books and whatever else blik lists.
    pub others: usize,
}

impl Holds {
    /// "214 pictures", "1 video", "12 pictures and 3 videos"; with anything else in it "15 files".
    pub fn words(self) -> String {
        let many = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        match (self.pictures, self.videos, self.others) {
            (p, 0, 0) => many(p, "picture"),
            (0, v, 0) => many(v, "video"),
            (p, v, 0) => format!("{} and {}", many(p, "picture"), many(v, "video")),
            (p, v, o) => many(p + v + o, "file"),
        }
    }
}

/// The answer of [`beside`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Beside {
    pub folder: Option<(PathBuf, Holds)>,
    /// Mounts passed over without a look inside.
    pub mounts: usize,
}

/// How to look: forward or back, dot folders too, and each folder with its subfolders (the list's own rule).
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub forward: bool,
    pub hidden: bool,
    pub recursive: bool,
}

/// The nearest folder beside `dir` that holds a file blik lists. `stop` set: the answer is no longer
/// wanted, and it ends at the next folder.
pub fn beside(dir: &Path, look: Look, mounts: &HashSet<PathBuf>, stop: &AtomicBool) -> Beside {
    let mut out = Beside::default();
    let (Some(parent), Some(own)) = (dir.parent(), dir.file_name()) else {
        return out;
    };
    let own = own.to_string_lossy();
    let Children::Loaded(nodes) = read_children(parent, mounts) else {
        return out;
    };
    // the folder's own place; one that is gone by now has the place its name would have
    let place = nodes.iter().position(|n| n.name == own);
    let split = place.unwrap_or_else(|| {
        nodes
            .iter()
            .position(|n| natural_cmp(&n.name, &own).is_gt())
            .unwrap_or(nodes.len())
    });
    let after = split + usize::from(place.is_some());
    let mut order: Vec<_> = if look.forward {
        nodes[after..].iter().collect()
    } else {
        nodes[..split].iter().rev().collect()
    };
    order.retain(|n| look.hidden || !n.hidden);
    for node in order {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if node.other_fs {
            out.mounts += 1;
            continue;
        }
        let files = scan_dir_with(&node.path, look.recursive);
        if files.is_empty() {
            continue;
        }
        let pictures = files.iter().filter(|f| is_image(f)).count();
        let videos = files.iter().filter(|f| is_video(f)).count();
        let others = files.len().saturating_sub(pictures + videos);
        let holds = Holds {
            pictures,
            videos,
            others,
        };
        out.folder = Some((node.path.clone(), holds));
        break;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Scratch;

    /// Folders 1, 2 (empty), 10 with a picture each but 2, `.dot` with one, 3 with a picture one level down.
    fn shelf(name: &str) -> Scratch {
        let d = Scratch::new("beside", name);
        for (dir, files) in [
            ("1", vec!["a.png"]),
            ("2", vec![]),
            ("3/deep", vec!["a.png"]),
            ("10", vec!["a.png", "b.jpg", "notes.txt"]),
            (".dot", vec!["a.png"]),
        ] {
            std::fs::create_dir_all(d.join(dir)).unwrap();
            for f in files {
                std::fs::write(d.join(dir).join(f), b"").unwrap();
            }
        }
        d
    }

    fn ask(from: &Path, forward: bool, hidden: bool, recursive: bool) -> Option<String> {
        let look = Look {
            forward,
            hidden,
            recursive,
        };
        let found = beside(from, look, &HashSet::new(), &AtomicBool::new(false));
        found.folder.map(|(p, h)| {
            format!(
                "{}: {}",
                p.file_name().unwrap().to_string_lossy(),
                h.words()
            )
        })
    }

    #[test]
    fn the_next_folder_with_pictures_in_the_trees_order() {
        let d = shelf("order");
        let next = |from: &str| ask(&d.join(from), true, false, false);
        let prev = |from: &str| ask(&d.join(from), false, false, false);
        // 2 is empty and 3 has its picture a level down: 10 comes next, not "10 before 2"
        assert_eq!(next("1").as_deref(), Some("10: 2 pictures"));
        assert_eq!(next("10"), None);
        assert_eq!(prev("10").as_deref(), Some("1: 1 picture"));
        assert_eq!(prev("1"), None);
        // one that is gone keeps its place
        assert_eq!(next("5").as_deref(), Some("10: 2 pictures"));
        assert_eq!(prev("5").as_deref(), Some("1: 1 picture"));
        // the list's own rule for subfolders, the tree's for dot folders
        assert_eq!(
            ask(&d.join("1"), true, false, true).as_deref(),
            Some("3: 1 picture")
        );
        assert_eq!(
            ask(&d.join("1"), false, true, false).as_deref(),
            Some(".dot: 1 picture")
        );
        assert_eq!(ask(Path::new("/"), true, true, false), None);
    }

    #[test]
    fn a_mount_is_passed_over_and_counted_and_a_stop_ends_it() {
        let d = shelf("mounts");
        let mounts: HashSet<PathBuf> = [d.join("10")].into();
        let look = Look {
            forward: true,
            hidden: false,
            recursive: false,
        };
        let found = beside(&d.join("1"), look, &mounts, &AtomicBool::new(false));
        assert_eq!((found.folder, found.mounts), (None, 1));
        let found = beside(&d.join("1"), look, &HashSet::new(), &AtomicBool::new(true));
        assert_eq!(found, Beside::default());
    }

    #[test]
    fn what_a_folder_holds_in_words() {
        let w = |pictures, videos, others| {
            Holds {
                pictures,
                videos,
                others,
            }
            .words()
        };
        assert_eq!(w(214, 0, 0), "214 pictures");
        assert_eq!(w(0, 1, 0), "1 video");
        assert_eq!(w(12, 3, 0), "12 pictures and 3 videos");
        assert_eq!(w(12, 0, 3), "15 files");
    }
}
