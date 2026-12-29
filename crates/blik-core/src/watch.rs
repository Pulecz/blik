//! The list follows its folder (T-326, D-349, DESIGN 38): an inotify watch on the open folder, and
//! on its subfolders when the list is recursive, through libc (no crate, the plan's R9).
//!
//! A thread reads the kernel's events and sends them in batches ([`Change`]): it waits until the
//! folder has been quiet for [`QUIET`], or [`MOST`] after the batch's first event, so a burst of
//! 500 copies is one or a few batches, not 500 list edits. [`apply`] then puts a batch into the
//! playlist on the window thread: a new picture joins in its sort place, a file that went away
//! leaves (its mark with it), a rename inside the folder keeps the item and its mark. The shown
//! picture never moves.
//!
//! A file joins when it is written and closed (`IN_CLOSE_WRITE`) or moved in (`IN_MOVED_TO`),
//! never at its creation, so a copy still being written is not decoded half-way. A hard link or a
//! symlink made in the folder sends only `IN_CREATE` and is not seen until the folder is opened
//! again (the scan does not list symlinks either).
//!
//! A folder on a mount whose changes made elsewhere send no events (sshfs and every other FUSE
//! mount, NFS, SMB, 9p, Ceph, AFS) is not watched at all; [`FolderWatch::start`] says so
//! ([`Unwatched::Mount`]), and the window's plate shows it (R9).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::playlist::{Item, Playlist};
use crate::scan::{self, SortKey};
use crate::source::Source;
use crate::ItemId;

#[cfg(target_os = "macos")]
mod fsevents;
#[cfg(all(unix, not(target_os = "macos")))]
mod inotify;
#[cfg(any(windows, target_os = "macos", test))]
mod news;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "macos")]
pub use fsevents::FolderWatch;
#[cfg(all(unix, not(target_os = "macos")))]
pub use inotify::{fs_type, FolderWatch};
#[cfg(windows)]
pub use windows::FolderWatch;

/// A batch is sent once the folder was quiet this long.
pub const QUIET: Duration = Duration::from_millis(100);
/// ... or this long after its first event, however busy the folder is.
pub const MOST: Duration = Duration::from_millis(500);

/// Whether the scan would see a file or a folder at `path`: itself, never through a link, and no FIFO or device
/// (T-569). A link that leads to a picture joins no list, as it does when the folder is opened.
pub fn there(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.is_file() || m.is_dir())
        && named_so(path)
}

/// Whether what lies at `path` has that very name. macOS' disks find `A.jpg` under `a.jpg` too.
#[cfg(target_os = "macos")]
fn named_so(path: &Path) -> bool {
    path.canonicalize()
        .map_or(true, |real| real.file_name() == path.file_name())
}

#[cfg(not(target_os = "macos"))]
fn named_so(_path: &Path) -> bool {
    true
}

/// Why a folder is not watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unwatched {
    /// A mount whose changes made elsewhere send no inotify events.
    Mount(&'static str),
    /// The system's inotify limits (`fs.inotify.max_user_watches`, `max_user_instances`).
    Limit,
    /// Any other error, with its text.
    Error(String),
}

impl Unwatched {
    /// The plate's words: `not watched: an sshfs or other FUSE mount`.
    pub fn plate(&self) -> String {
        match self {
            Unwatched::Mount(kind) => format!("not watched: {kind}"),
            Unwatched::Limit => "not watched: the system's inotify limit is reached".to_string(),
            Unwatched::Error(e) => format!("not watched: {e}"),
        }
    }
}

/// The file systems whose changes made on another machine (or by the FUSE server itself) send no
/// inotify events here, by `statfs`'s `f_type` (linux/magic.h).
pub fn eventless_mount(f_type: u32) -> Option<&'static str> {
    match f_type {
        0x6573_5546 => Some("an sshfs or other FUSE mount"),
        0x6969 => Some("an NFS mount"),
        0x517b | 0xfe53_4d42 | 0xff53_4d42 => Some("an SMB mount"),
        0x0102_1997 => Some("a 9p mount"),
        0x00c3_6400 => Some("a Ceph mount"),
        0x5346_414f => Some("an AFS mount"),
        _ => None,
    }
}

/// One batch of the folder's changes.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Change {
    /// Files of a listed kind that were written and closed or moved in, in event order.
    pub appeared: Vec<PathBuf>,
    /// Paths that went away: files, and (recursive lists) folders, whose files all leave.
    pub vanished: Vec<PathBuf>,
    /// Renames inside the watched folders, `(from, to)`, where either name is of a listed kind.
    pub renamed: Vec<(PathBuf, PathBuf)>,
    /// The kernel's queue overflowed: events were lost, the list needs a rescan.
    pub overflow: bool,
    /// The watched folder itself was deleted or moved away, or its disk was taken out.
    pub root_gone: bool,
    /// The watch stopped (a subfolder's watch hit the limit): the list no longer follows.
    pub stopped: Option<Unwatched>,
}

impl Change {
    /// The folders a file came into or left, each once.
    pub fn folders(&self) -> HashSet<&Path> {
        let renamed = self.renamed.iter().flat_map(|(a, b)| [a, b]);
        let all = self.appeared.iter().chain(&self.vanished).chain(renamed);
        all.filter_map(|p| p.parent()).collect()
    }

    /// Nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.appeared.is_empty()
            && self.vanished.is_empty()
            && self.renamed.is_empty()
            && !self.overflow
            && !self.root_gone
            && self.stopped.is_none()
    }

    /// The batch against the folder as it is when the list takes it. A batch can hold a file's
    /// leaving and its coming back: a cull and its quick undo, or a rename, its undo and its redo,
    /// whose events waited together for blik's own file work to end (plugin-test FD / RN on 0.6.118).
    /// Taken in event order, the leaving would win, and the list would lose a file that is on disk.
    /// So the list ends as the folder is: a vanished path that exists again is dropped, an appeared
    /// one gone again too; a rename whose new name is gone again is dropped, its old name vanished
    /// if that is gone as well; a rename whose old name is back is the new name appearing.
    pub fn settle(&mut self, exists: impl Fn(&Path) -> bool) {
        let mut renamed = Vec::with_capacity(self.renamed.len());
        for (from, to) in std::mem::take(&mut self.renamed) {
            match (exists(&from), exists(&to)) {
                (false, true) => renamed.push((from, to)),
                (true, true) => self.appeared.push(to),
                (false, false) => self.vanished.push(from),
                (true, false) => {}
            }
        }
        self.renamed = renamed;
        self.vanished.retain(|p| !exists(p));
        self.appeared.retain(|p| exists(p));
    }

    /// Every path written the list's way (T-361): the watch names absolute paths, a list started
    /// on `watch/c.jpg` holds `watch/a.jpg`, and the list, the filter and the rescan look paths up
    /// by their exact spelling.
    pub fn respell(&mut self, spelling: &Spelling) {
        if spelling.0.is_empty() {
            return;
        }
        for p in self.appeared.iter_mut().chain(self.vanished.iter_mut()) {
            *p = spelling.spell(p);
        }
        for (from, to) in &mut self.renamed {
            *from = spelling.spell(from);
            *to = spelling.spell(to);
        }
    }
}

/// The list's own spelling of its folders, keyed by their absolute form (T-361). Only folders
/// written otherwise are kept, so a list of absolute paths has none and costs nothing.
#[derive(Debug, Default)]
pub struct Spelling(HashMap<PathBuf, PathBuf>);

impl Spelling {
    /// From the list's paths: each parent folder as written. `std::path::absolute` works on the
    /// words alone (no disk read, a symlink stays a symlink); a bare `c.jpg`'s folder is the cwd.
    pub fn of<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Self {
        let dirs: HashSet<&Path> = paths.into_iter().filter_map(Path::parent).collect();
        let mut map = HashMap::new();
        for d in dirs {
            let abs = if d.as_os_str().is_empty() {
                std::env::current_dir()
            } else {
                std::path::absolute(d)
            };
            if let Ok(abs) = abs {
                if abs != d {
                    map.insert(abs, d.to_path_buf());
                }
            }
        }
        Self(map)
    }

    /// `p` the list's way: its nearest folder the list writes otherwise, with the rest after it;
    /// a path under no such folder stays as it is.
    pub fn spell(&self, p: &Path) -> PathBuf {
        for a in p.ancestors() {
            if let Some(d) = self.0.get(a) {
                return match p.strip_prefix(a) {
                    Ok(rest) if !rest.as_os_str().is_empty() => d.join(rest),
                    _ => d.clone(),
                };
            }
        }
        p.to_path_buf()
    }
}

/// What [`apply`] did to the list.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// New items, in the order they joined.
    pub joined: Vec<ItemId>,
    /// Items that left (their files went away, or a picture took a RAW as its companion).
    pub left: Vec<ItemId>,
    /// Items whose file was renamed in place.
    pub renamed: Vec<ItemId>,
    /// Appeared files not joined because `join` was false (a filter is on); they join later.
    pub held: Vec<PathBuf>,
}

/// The list's order for a path that joins: `key` as the scan sorts, `reverse` flipping it.
pub fn sort_cmp(a: &Path, b: &Path, key: SortKey, reverse: bool) -> Ordering {
    let o = match key {
        SortKey::Natural => scan::natural_path_cmp(a, b),
        SortKey::Name => a.cmp(b),
        SortKey::MTime => {
            let t = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            t(a).cmp(&t(b))
        }
        SortKey::Size => {
            let s = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
            s(a).cmp(&s(b))
        }
    };
    if reverse {
        o.reverse()
    } else {
        o
    }
}

/// Put `change` into `list`: leavers first, then renames, then the new pictures, each in its sort
/// place (after the equal ones). The shown picture stays shown while it stays; when it leaves,
/// the next one takes its place. A RAW whose folder holds a picture of its stem does not join (it
/// is that picture's companion, D-056), and a listed RAW leaves when such a picture joins.
/// `join = false` holds the new pictures back (returned in `held`).
pub fn apply(
    list: &mut Playlist,
    change: &Change,
    key: SortKey,
    reverse: bool,
    join: bool,
) -> Applied {
    let mut done = Applied::default();
    let by_path = |list: &Playlist| -> HashMap<PathBuf, ItemId> {
        list.items()
            .iter()
            .filter_map(|it| it.source.path().map(|p| (p.to_path_buf(), it.id)))
            .collect()
    };
    let mut at = by_path(list);
    let mut leave: HashSet<ItemId> = HashSet::new();
    for v in &change.vanished {
        if let Some(id) = at.get(v) {
            leave.insert(*id);
        } else if !scan::is_listed(v) {
            // a folder: every picture under it
            leave.extend(
                at.iter()
                    .filter(|(p, _)| p.starts_with(v))
                    .map(|(_, id)| *id),
            );
        }
    }
    let mut appeared: Vec<PathBuf> = change.appeared.clone();
    for (from, to) in &change.renamed {
        match at.get(from).copied() {
            Some(id) if scan::is_listed(to) => {
                if let Some(other) = at.get(to).copied().filter(|o| *o != id) {
                    leave.insert(other); // the rename replaced another listed file
                }
                list.set_file(id, to.clone());
                at.remove(from);
                at.insert(to.clone(), id);
                done.renamed.push(id);
            }
            Some(id) => {
                leave.insert(id); // renamed to a kind the list does not hold
            }
            None if scan::is_listed(to) => appeared.push(to.clone()),
            None => {}
        }
    }
    let stem_key = |p: &Path| {
        (
            p.parent().map(Path::to_path_buf),
            p.file_stem().map(|s| s.to_os_string()),
        )
    };
    let mut fresh: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<&Path> = HashSet::new();
    for p in &appeared {
        if !at.contains_key(p) && seen.insert(p.as_path()) {
            fresh.push(p.clone());
        }
    }
    // RAW pairs (D-056): the picture shows, the RAW travels with it
    let pictures: HashSet<_> = at
        .keys()
        .chain(fresh.iter())
        .filter(|p| !crate::raw::is_raw_path(p))
        .map(|p| stem_key(p))
        .collect();
    // and of several RAWs of one picture the first shows, as in a scan (T-575)
    fresh.sort_by(|a, b| scan::natural_path_cmp(a, b));
    let mut raws: HashSet<_> = at
        .iter()
        .filter(|(p, id)| crate::raw::is_raw_path(p) && !leave.contains(*id))
        .map(|(p, _)| stem_key(p))
        .collect();
    fresh.retain(|p| {
        let key = stem_key(p);
        !crate::raw::is_raw_path(p) || (!pictures.contains(&key) && raws.insert(key))
    });
    let fresh_keys: HashSet<_> = fresh
        .iter()
        .filter(|p| !crate::raw::is_raw_path(p))
        .map(|p| stem_key(p))
        .collect();
    if join && !fresh_keys.is_empty() {
        for (p, id) in &at {
            if crate::raw::is_raw_path(p) && fresh_keys.contains(&stem_key(p)) {
                leave.insert(*id);
            }
        }
    }
    if !leave.is_empty() {
        let gone = list.set_aside(&leave);
        done.left = gone.into_iter().map(|(it, _)| it.id).collect();
    }
    if !join {
        done.held = fresh;
        return done;
    }
    for p in fresh {
        let idx = list
            .items()
            .partition_point(|it: &Item| match it.source.path() {
                Some(q) => sort_cmp(q, &p, key, reverse) != Ordering::Greater,
                None => true,
            });
        done.joined.push(list.insert_fresh(idx, Source::File(p)));
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn scratch(name: &str) -> crate::testutil::Scratch {
        crate::testutil::Scratch::new("watch", name)
    }

    pub(super) fn touch(p: &Path) {
        std::fs::write(p, b"x").unwrap();
    }

    pub(super) fn list_of(dir: &Path, names: &[&str]) -> Playlist {
        Playlist::new(names.iter().map(|n| Source::File(dir.join(n))), 0)
    }

    pub(super) fn names(list: &Playlist) -> Vec<String> {
        list.items()
            .iter()
            .map(|it| {
                it.source
                    .path()
                    .unwrap()
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    #[test]
    fn the_shown_picture_stays_while_others_join_and_leave() {
        let d = PathBuf::from("/p");
        let mut list = list_of(&d, &["b.jpg", "d.jpg", "f.jpg"]);
        list.go(1); // d.jpg
        let shown = list.current_id();
        let b = list.items()[0].id;
        list.mark_toggle(b);
        let c = Change {
            appeared: vec![d.join("a.jpg"), d.join("e.jpg"), d.join("a.jpg")],
            vanished: vec![d.join("b.jpg"), d.join("zz.jpg")],
            ..Change::default()
        };
        let a = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["a.jpg", "d.jpg", "e.jpg", "f.jpg"]);
        assert_eq!(list.current_id(), shown);
        assert_eq!(a.joined.len(), 2, "a.jpg once");
        assert_eq!(a.left, vec![b]);
        assert_eq!(list.marked_count(), 0, "the mark left with its picture");
        // the shown picture leaving: the next one takes its place
        let c = Change {
            vanished: vec![d.join("d.jpg")],
            ..Change::default()
        };
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(
            list.current().unwrap().source.path(),
            Some(d.join("e.jpg").as_path())
        );
        // reversed order: the new picture goes in the reversed place
        let mut rev = list_of(&d, &["c.jpg", "a.jpg"]);
        let c = Change {
            appeared: vec![d.join("b.jpg")],
            ..Change::default()
        };
        apply(&mut rev, &c, SortKey::Natural, true, true);
        assert_eq!(names(&rev), ["c.jpg", "b.jpg", "a.jpg"]);
    }

    #[test]
    fn a_file_that_left_and_came_back_in_one_batch_stays_listed() {
        // plugin-test FD on 0.6.118: 1 moved c.jpg out, u moved it back, and both events reached
        // the list in one batch; in event order c.jpg left a list it is still on disk for
        let d = PathBuf::from("/p");
        let on_disk = ["a.jpg", "c.jpg", "e.jpg", "n.jpg"].map(|n| d.join(n));
        let exists = |p: &Path| on_disk.iter().any(|q| q == p);
        let mut list = list_of(&d, &["a.jpg", "c.jpg", "e.jpg"]);
        let mut c = Change {
            vanished: vec![d.join("c.jpg"), d.join("e.jpg"), d.join("gone.jpg")],
            appeared: vec![d.join("c.jpg"), d.join("n.jpg"), d.join("brief.jpg")],
            ..Change::default()
        };
        c.settle(exists);
        assert_eq!(
            c.vanished,
            vec![d.join("gone.jpg")],
            "e.jpg is back on disk"
        );
        assert_eq!(c.appeared, vec![d.join("c.jpg"), d.join("n.jpg")]);
        let done = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["a.jpg", "c.jpg", "e.jpg", "n.jpg"]);
        assert!(done.left.is_empty());
        // without the settle, the same batch loses c.jpg and e.jpg
        let mut raw = list_of(&d, &["a.jpg", "c.jpg", "e.jpg"]);
        let c = Change {
            vanished: vec![d.join("c.jpg"), d.join("e.jpg")],
            appeared: vec![d.join("c.jpg")],
            ..Change::default()
        };
        apply(&mut raw, &c, SortKey::Natural, false, true);
        assert_eq!(names(&raw), ["a.jpg"]);
    }

    #[test]
    fn a_list_written_relative_follows_the_watch_s_absolute_paths() {
        // T-361, h164 step 13: `blik --grid watch/c.jpg` lists watch/a.jpg; the watch names the
        // same file /cwd/watch/a.jpg, and the lookup by spelling never met it
        let rel = Path::new("watch");
        let abs = std::env::current_dir().unwrap().join(rel);
        let batch = Change {
            vanished: vec![abs.join("a.jpg")],
            appeared: vec![abs.join("b.jpg")],
            ..Change::default()
        };
        let mut raw = list_of(rel, &["a.jpg", "c.jpg", "e.jpg"]);
        let done = apply(&mut raw, &batch, SortKey::Natural, false, true);
        assert!(done.left.is_empty(), "0.6.120's signature: joined 1 left 0");
        assert_eq!(done.joined.len(), 1);
        let mut list = list_of(rel, &["a.jpg", "c.jpg", "e.jpg"]);
        let mut c = batch.clone();
        let paths: Vec<PathBuf> = list
            .items()
            .iter()
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        c.respell(&Spelling::of(paths.iter().map(PathBuf::as_path)));
        assert_eq!(
            c.appeared,
            vec![rel.join("b.jpg")],
            "written the list's way"
        );
        let done = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(done.left.len(), 1);
        let spelled: Vec<_> = list
            .items()
            .iter()
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        assert_eq!(spelled, ["b.jpg", "c.jpg", "e.jpg"].map(|n| rel.join(n)));
    }

    #[test]
    fn a_spelling_keeps_dot_bare_and_subfolder_forms_and_skips_absolute_lists() {
        let cwd = std::env::current_dir().unwrap();
        let s = Spelling::of([Path::new("./w/c.jpg"), Path::new("x.jpg")]);
        assert_eq!(s.spell(&cwd.join("w/b.jpg")), PathBuf::from("./w/b.jpg"));
        assert_eq!(
            s.spell(&cwd.join("w/sub/d.jpg")),
            PathBuf::from("./w/sub/d.jpg")
        );
        assert_eq!(s.spell(&cwd.join("y.jpg")), PathBuf::from("y.jpg"));
        assert_eq!(
            s.spell(Path::new("/elsewhere/z.jpg")),
            PathBuf::from("/elsewhere/z.jpg")
        );
        let none = Spelling::of([Path::new("/p/a.jpg")]);
        assert!(
            none.0.is_empty(),
            "an absolute list keeps nothing to respell"
        );
    }

    #[test]
    fn a_rename_undone_and_redone_in_one_batch_ends_as_the_folder_is() {
        // plugin-test RN on 0.6.118: F2's rename, u, U, their events in one batch
        let d = PathBuf::from("/p");
        let on_disk = ["new.jpg", "b.jpg", "x.jpg", "y.jpg"].map(|n| d.join(n));
        let exists = |p: &Path| on_disk.iter().any(|q| q == p);
        let mut list = list_of(&d, &["b.jpg", "new.jpg", "s.jpg", "x.jpg"]);
        let shown = list.items()[1].id;
        let mut c = Change {
            renamed: vec![
                (d.join("p1.jpg"), d.join("new.jpg")),
                (d.join("new.jpg"), d.join("p1.jpg")),
                (d.join("p1.jpg"), d.join("new.jpg")),
                // s.jpg -> t.jpg, then t.jpg deleted: s.jpg left
                (d.join("s.jpg"), d.join("t.jpg")),
                // x.jpg -> w.jpg, then copied back: w.jpg is gone, x.jpg stays
                (d.join("x.jpg"), d.join("w.jpg")),
                // b.jpg -> y.jpg with b.jpg back: y.jpg is new
                (d.join("b.jpg"), d.join("y.jpg")),
            ],
            ..Change::default()
        };
        c.settle(exists);
        assert_eq!(
            c.renamed,
            vec![
                (d.join("p1.jpg"), d.join("new.jpg")),
                (d.join("p1.jpg"), d.join("new.jpg"))
            ]
        );
        assert_eq!(c.vanished, vec![d.join("s.jpg")]);
        assert_eq!(c.appeared, vec![d.join("y.jpg")]);
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["b.jpg", "new.jpg", "x.jpg", "y.jpg"]);
        assert!(list.items().iter().any(|it| it.id == shown));
    }

    #[test]
    fn a_rename_keeps_the_item_and_its_mark() {
        let d = PathBuf::from("/p");
        let mut list = list_of(&d, &["a.jpg", "b.jpg"]);
        let a_id = list.items()[0].id;
        list.mark_toggle(a_id);
        let c = Change {
            renamed: vec![
                (d.join("a.jpg"), d.join("z.jpg")),
                (d.join("b.jpg"), d.join("b.txt")),
            ],
            ..Change::default()
        };
        let done = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["z.jpg"]);
        assert_eq!(done.renamed, vec![a_id]);
        assert!(list.is_marked(a_id));
        assert_eq!(done.left.len(), 1, "renamed to a text file: it left");
    }

    #[test]
    fn a_filter_holds_the_new_pictures_and_raws_pair_with_their_pictures() {
        let d = PathBuf::from("/p");
        let mut list = list_of(&d, &["a.jpg", "b.cr2"]);
        let c = Change {
            appeared: vec![d.join("c.jpg")],
            vanished: vec![d.join("a.jpg")],
            ..Change::default()
        };
        let done = apply(&mut list, &c, SortKey::Natural, false, false);
        assert_eq!(done.held, vec![d.join("c.jpg")]);
        assert_eq!(
            names(&list),
            ["b.cr2"],
            "a leaver leaves under a filter too"
        );
        // a RAW beside its picture is the picture's companion; a picture that joins takes the RAW
        let c = Change {
            appeared: vec![d.join("b.jpg"), d.join("e.cr2"), d.join("e.jpg")],
            ..Change::default()
        };
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["b.jpg", "e.jpg"]);
        // T-575: of two RAWs of one picture the first by name shows, as in a scan, whichever came first
        let c = Change {
            appeared: vec![d.join("f.dng"), d.join("f.cr2"), d.join("e.dng")],
            ..Change::default()
        };
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["b.jpg", "e.jpg", "f.cr2"]);
        let c = Change {
            appeared: vec![d.join("f.arw")],
            ..Change::default()
        };
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["b.jpg", "e.jpg", "f.cr2"]);
        // the one that shows leaves, another comes in the same moment
        let c = Change {
            appeared: vec![d.join("f.nef")],
            vanished: vec![d.join("f.cr2")],
            ..Change::default()
        };
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["b.jpg", "e.jpg", "f.nef"]);
    }

    #[test]
    fn the_eventless_mounts_are_named() {
        assert_eq!(
            eventless_mount(0x6573_5546),
            Some("an sshfs or other FUSE mount")
        );
        assert_eq!(eventless_mount(0x6969), Some("an NFS mount"));
        assert_eq!(eventless_mount(0xff53_4d42), Some("an SMB mount"));
        assert_eq!(eventless_mount(0xef53), None, "ext4 sends its events");
        assert_eq!(eventless_mount(0x9123_683e), None, "btrfs sends its events");
        // the temp folder is a local file system here
        #[cfg(target_os = "linux")]
        {
            let t = fs_type(&std::env::temp_dir()).unwrap();
            assert_eq!(eventless_mount(t), None, "{t:#x}");
        }
        assert_eq!(
            Unwatched::Mount("an NFS mount").plate(),
            "not watched: an NFS mount"
        );
    }
}
