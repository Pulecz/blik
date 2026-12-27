//! What Windows and macOS tell of a folder, made into batches for the list (T-544). No call to the system is made here but
//! looking at a path, so this part is tested on Linux too.
//!
//! Windows says "added" when a copy begins and "modified" while it goes on, never that it ended. So a new file waits here until
//! nobody writes it any more; it is looked at again at each event and each [`LOOK`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{Change, Unwatched, MOST, QUIET};
use crate::scan;

/// A folder itself, not a link to one (a junction): the scan enters none.
fn a_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

/// How often a file that is still being written is looked at.
const LOOK: Duration = Duration::from_millis(250);

/// winnt.h's FILE_ACTION_*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Added,
    Removed,
    Modified,
    RenamedFrom,
    RenamedTo,
}

/// The events of a buffer that Windows filled: each has how far the next one is (0: none), what happened, the length of the
/// name in bytes, and the name below the folder in UTF-16.
#[cfg(any(windows, test))]
pub fn events(raw: &[u8]) -> Vec<(What, String)> {
    let word = |at: usize| {
        let b = raw.get(at..at + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let mut out = Vec::new();
    let mut at = 0usize;
    while let (Some(next), Some(what), Some(len)) = (word(at), word(at + 4), word(at + 8)) {
        let Some(name) = raw.get(at + 12..at + 12 + len as usize) else {
            break;
        };
        let units: Vec<u16> = name
            .chunks(2)
            .filter(|c| c.len() == 2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let what = match what {
            1 => Some(What::Added),
            2 => Some(What::Removed),
            3 => Some(What::Modified),
            4 => Some(What::RenamedFrom),
            5 => Some(What::RenamedTo),
            _ => None,
        };
        out.extend(what.map(|w| (w, String::from_utf16_lossy(&units))));
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    out
}

/// The batch being gathered. The last word on each path wins, as on Linux.
pub struct News {
    root: PathBuf,
    recursive: bool,
    /// true: it appeared, and is told once it is written; false: it went away.
    last: HashMap<PathBuf, bool>,
    order: Vec<PathBuf>,
    renamed: Vec<(PathBuf, PathBuf)>,
    from: Option<PathBuf>,
    overflow: bool,
    root_gone: bool,
    stopped: Option<Unwatched>,
    first: Option<Instant>,
    latest: Option<Instant>,
    /// Files still being written are looked at again then.
    look: Option<Instant>,
}

impl News {
    pub fn new(root: PathBuf, recursive: bool) -> News {
        News {
            root,
            recursive,
            last: HashMap::new(),
            order: Vec::new(),
            renamed: Vec::new(),
            from: None,
            overflow: false,
            root_gone: false,
            stopped: None,
            first: None,
            latest: None,
            look: None,
        }
    }

    fn note(&mut self, path: PathBuf, appeared: bool) {
        if self.last.insert(path.clone(), appeared).is_none() {
            self.order.push(path);
        }
    }

    /// A folder came with its pictures: the list walks it as its scan does.
    fn note_folder(&mut self, dir: &Path) {
        let shown = |e: &walkdir::DirEntry| {
            e.depth() == 0
                || !e.file_type().is_dir()
                || !e.file_name().to_string_lossy().starts_with('.')
        };
        let walk = walkdir::WalkDir::new(dir)
            .same_file_system(true)
            .into_iter()
            .filter_entry(shown);
        for e in walk.filter_map(Result::ok) {
            if e.file_type().is_file() && scan::is_listed(e.path()) {
                self.note(e.into_path(), true);
            }
        }
    }

    /// One event of Windows': `name` is the path below the watched folder.
    #[cfg(any(windows, test))]
    pub fn take(&mut self, what: What, name: &str, now: Instant) {
        self.first.get_or_insert(now);
        self.latest = Some(now);
        let below: Vec<&str> = name.split(['\\', '/']).collect();
        // the name may come from the server of a network folder: one that is no name below the folder is none
        if below
            .iter()
            .any(|p| matches!(*p, "" | "." | "..") || p.contains([':', '\0']))
            || crate::os::leads_elsewhere(name, "")
        {
            return;
        }
        self.take_below(what, &below.iter().collect::<PathBuf>(), now);
    }

    /// One event about `below`, a path below the watched folder.
    pub fn take_below(&mut self, what: What, below: &Path, now: Instant) {
        self.first.get_or_insert(now);
        self.latest = Some(now);
        let hidden = |p: &Path| p.iter().any(|part| part.to_string_lossy().starts_with('.'));
        if below.parent().is_some_and(hidden) {
            return; // the scan leaves dot-folders out
        }
        let path = self.root.join(below);
        let listed = scan::is_listed(&path);
        let is_dir = || self.recursive && !hidden(below) && a_folder(&path);
        match what {
            What::Added if listed && !a_folder(&path) => self.note(path, true),
            What::Added if is_dir() => self.note_folder(&path),
            // a file already in the list is no news to it; one that waits is looked at again
            What::Modified if listed && !a_folder(&path) => self.note(path, true),
            // Windows does not say what a thing that is gone was: with subfolders it may have been one
            What::Removed if listed || self.recursive => self.note(path, false),
            What::RenamedFrom => self.from = Some(path),
            What::RenamedTo => match self.from.take() {
                Some(from) if self.recursive && a_folder(&path) => {
                    self.note(from, false);
                    if !hidden(below) {
                        self.note_folder(&path);
                    }
                }
                Some(from) if listed || scan::is_listed(&from) => self.renamed.push((from, path)),
                None if listed => self.note(path, true),
                _ => {}
            },
            What::Added | What::Modified | What::Removed => {}
        }
    }

    pub fn overflow(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.latest = Some(now);
        self.overflow = true;
    }

    /// The watched folder itself is gone.
    #[cfg(target_os = "macos")]
    pub fn gone(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.latest = Some(now);
        self.root_gone = true;
    }

    /// The watch ended: the folder is gone, or the system stopped telling, for the reason `why`.
    #[cfg(any(windows, test))]
    pub fn lost(&mut self, why: std::io::Error) {
        self.root_gone = !self.root.is_dir();
        self.stopped = (!self.root_gone).then(|| Unwatched::Error(why.to_string()));
    }

    /// How long to wait before the batch is due; `None`: nothing to tell.
    pub fn due_in(&self, now: Instant) -> Option<Duration> {
        let batch = self
            .first
            .zip(self.latest)
            .map(|(first, latest)| (latest + QUIET).min(first + MOST));
        let at = match (batch, self.look) {
            (Some(a), Some(b)) => a.min(b),
            (a, b) => a.or(b)?,
        };
        Some(at.saturating_duration_since(now))
    }

    pub fn is_due(&self, now: Instant) -> bool {
        self.due_in(now) == Some(Duration::ZERO)
    }

    /// What there is to tell now. Files that `written` says are not whole yet stay for a later batch.
    pub fn batch(&mut self, now: Instant, written: impl Fn(&Path) -> bool) -> Change {
        let mut change = Change {
            renamed: std::mem::take(&mut self.renamed),
            overflow: std::mem::take(&mut self.overflow),
            root_gone: std::mem::take(&mut self.root_gone),
            stopped: self.stopped.take(),
            ..Change::default()
        };
        if let Some(from) = self.from.take() {
            self.note(from, false); // its new name is outside
        }
        for path in std::mem::take(&mut self.order) {
            match self.last.get(&path) {
                Some(true) if path.exists() && !written(&path) => {
                    self.order.push(path);
                    continue;
                }
                Some(true) => change.appeared.push(path.clone()),
                Some(false) => change.vanished.push(path.clone()),
                None => {}
            }
            self.last.remove(&path);
        }
        (self.first, self.latest) = (None, None);
        self.look = (!self.order.is_empty()).then(|| now + LOOK);
        change
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(list: &[(u32, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, (what, name)) in list.iter().enumerate() {
            let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let whole = (12 + name.len()).next_multiple_of(4);
            let next = if i + 1 == list.len() { 0 } else { whole };
            out.extend((next as u32).to_le_bytes());
            out.extend(what.to_le_bytes());
            out.extend((name.len() as u32).to_le_bytes());
            out.extend(&name);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        out
    }

    #[test]
    fn events_are_read_to_the_last_one() {
        let b = raw(&[(1, "a.png"), (4, "\u{17e}lu\u{165}.jpg"), (5, "sub\\b.jpg")]);
        let want = [
            (What::Added, "a.png".to_string()),
            (What::RenamedFrom, "\u{17e}lu\u{165}.jpg".into()),
            (What::RenamedTo, "sub\\b.jpg".into()),
        ];
        assert_eq!(events(&b), want);
        assert_eq!(
            events(&b[..b.len() - 8]).len(),
            2,
            "a cut buffer ends the list"
        );
        assert!(events(&[]).is_empty());
    }

    #[test]
    fn a_copy_is_told_once_it_is_whole() {
        let d = crate::testutil::Scratch::new("watch-t", "news");
        std::fs::write(d.join("a.png"), b"x").unwrap();
        let mut n = News::new(d.to_path_buf(), false);
        let t = Instant::now();
        n.take(What::Added, "a.png", t);
        assert_eq!(n.due_in(t), Some(QUIET));
        n.take(What::Modified, "a.png", t + QUIET);
        assert!(!n.is_due(t + QUIET) && n.is_due(t + QUIET * 2));
        assert!(n.batch(t, |_| false).is_empty(), "still being written");
        assert_eq!(n.due_in(t), Some(LOOK), "looked at again without an event");
        assert_eq!(n.batch(t + LOOK, |_| true).appeared, [d.join("a.png")]);
        assert_eq!(n.due_in(t), None);
    }

    #[test]
    fn a_rename_keeps_its_file_and_a_move_out_is_gone() {
        let d = crate::testutil::Scratch::new("watch-t", "rename");
        let mut n = News::new(d.to_path_buf(), false);
        let t = Instant::now();
        for (what, name) in [
            (What::RenamedFrom, "a.png"),
            (What::RenamedTo, "b.png"),
            (What::Removed, "c.png"),
            (What::Removed, "notes.txt"),
            (What::Added, "notes.txt"),
            (What::RenamedFrom, "d.png"),
        ] {
            n.take(what, name, t);
        }
        let c = n.batch(t, |_| true);
        assert_eq!(c.renamed, [(d.join("a.png"), d.join("b.png"))]);
        assert_eq!(c.vanished, [d.join("c.png"), d.join("d.png")]);
        assert!(c.appeared.is_empty());
    }

    #[test]
    fn a_folder_brings_and_takes_its_pictures_only_in_a_recursive_list() {
        let d = crate::testutil::Scratch::new("watch-t", "below");
        std::fs::create_dir_all(d.join("in/.dot")).unwrap();
        for f in ["in/a.png", "in/notes.txt", "in/.dot/b.png"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let t = Instant::now();
        let mut n = News::new(d.to_path_buf(), true);
        n.take(What::Added, "in", t);
        n.take(What::Added, "in\\.dot\\b.png", t);
        n.take(What::Removed, "old", t);
        let c = n.batch(t, |_| true);
        assert_eq!(
            (c.appeared, c.vanished),
            (vec![d.join("in/a.png")], vec![d.join("old")])
        );
        let mut flat = News::new(d.to_path_buf(), false);
        flat.take(What::Added, "in", t);
        flat.take(What::Removed, "old", t);
        assert!(flat.batch(t, |_| true).is_empty());
    }

    #[test]
    fn a_full_buffer_asks_for_a_new_look_at_the_folder() {
        let mut n = News::new(PathBuf::from("/nowhere"), false);
        let t = Instant::now();
        n.overflow(t);
        assert!(n.batch(t, |_| true).overflow);
        n.lost(std::io::Error::other("gone"));
        assert!(n.batch(t, |_| true).root_gone);
        let d = crate::testutil::Scratch::new("watch-t", "lost");
        let mut n = News::new(d.to_path_buf(), false);
        n.lost(std::io::Error::other("no more"));
        let told = n.batch(t, |_| true);
        let why = Some(Unwatched::Error("no more".into()));
        assert_eq!((told.root_gone, told.stopped), (false, why));
    }

    /// auditer f8beb376, 98dde60d: the server of a network folder tells the names.
    #[cfg(unix)]
    #[test]
    fn a_name_that_leads_elsewhere_is_no_news() {
        let d = crate::testutil::Scratch::new("watch-t", "names");
        for dir in ["in", "out"] {
            std::fs::create_dir_all(d.join(dir)).unwrap();
        }
        std::fs::write(d.join("out/a.png"), b"x").unwrap();
        std::os::unix::fs::symlink(d.join("out"), d.join("in/way")).unwrap();
        let mut n = News::new(d.join("in"), true);
        let t = Instant::now();
        for name in [
            "..\\out\\a.png",
            "../out/a.png",
            "C:\\a.png",
            "\\a.png",
            "way",
            "in//a.png",
            // auditer 68a78195 (T-581): the names of Windows' devices, in any folder
            "nul.png",
            "in\\COM1.png",
        ] {
            n.take(What::Added, name, t);
        }
        assert!(n.batch(t, |_| true).is_empty());
    }
}
