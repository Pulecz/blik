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

/// Which file has a name, whatever the name is. On Unix its number, which a folder's listing says without a look at the
/// file; on Windows its size and time, which that listing says there. A card with FAT may give a file another number later:
/// its files are then not known again, and [`Change::settle`] does without.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileId([u64; 2]);

impl FileId {
    fn of(path: &Path) -> Option<FileId> {
        Some(Self::from_meta(&path.symlink_metadata().ok()?))
    }

    #[cfg(unix)]
    fn from_meta(m: &std::fs::Metadata) -> FileId {
        FileId([std::os::unix::fs::MetadataExt::ino(m), 0])
    }

    #[cfg(windows)]
    fn from_meta(m: &std::fs::Metadata) -> FileId {
        use std::os::windows::fs::MetadataExt;
        FileId([m.file_size(), m.last_write_time()])
    }

    #[cfg(unix)]
    fn listed(e: &std::fs::DirEntry) -> Option<FileId> {
        Some(FileId([std::os::unix::fs::DirEntryExt::ino(e), 0]))
    }

    #[cfg(windows)]
    fn listed(e: &std::fs::DirEntry) -> Option<FileId> {
        Some(Self::from_meta(&e.metadata().ok()?))
    }
}

/// Which folder has a name: the same name is another folder once a disk was taken out and its mount folder stayed (T-624).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderId {
    /// The disk and the place on it; a place is given again once its folder is gone, so when it was made counts too.
    #[cfg(unix)]
    at: (u64, u64),
    made: Option<std::time::SystemTime>,
}

impl FolderId {
    /// None when there is no folder, or none that answers.
    pub fn of(path: &Path) -> Option<FolderId> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(path).ok().filter(|m| m.is_dir())?;
        Some(FolderId {
            #[cfg(unix)]
            at: (m.dev(), m.ino()),
            made: m.created().ok(),
        })
    }
}

/// `map` is about files by their names, and these have got others, from the first to the second: all at once, so of two
/// that were swapped each has the other's (T-624).
pub fn names_follow<V>(map: &mut HashMap<PathBuf, V>, moves: &[(&Path, &Path)]) {
    let kept: Vec<Option<V>> = moves.iter().map(|(from, _)| map.remove(*from)).collect();
    for (_, to) in moves {
        map.remove(*to);
    }
    for ((_, to), v) in moves.iter().zip(kept) {
        if let Some(v) = v {
            map.insert(to.to_path_buf(), v);
        }
    }
}

/// The file each picture of the list had when the list last knew. A rename says two names; only the file tells whether the
/// list has taken it already, as with blik's own, or not (T-621).
#[derive(Debug, Default)]
pub struct Files(HashMap<ItemId, FileId>);

impl Files {
    /// The files of `folders`, by the path a list that writes the folders so has for them. One listing each.
    pub fn read(folders: &HashSet<PathBuf>) -> HashMap<PathBuf, FileId> {
        let mut out = HashMap::new();
        for dir in folders {
            let listed = if dir.as_os_str().is_empty() {
                std::fs::read_dir(".")
            } else {
                std::fs::read_dir(dir)
            };
            for e in listed.into_iter().flatten().flatten() {
                if let Some(id) = FileId::listed(&e) {
                    out.insert(dir.join(e.file_name()), id);
                }
            }
        }
        out
    }

    /// The folders of `items`, for [`Self::read`].
    pub fn folders<'a>(items: impl Iterator<Item = &'a Item>) -> HashSet<PathBuf> {
        let dirs: HashSet<&Path> = items.filter_map(|it| it.source.path()?.parent()).collect();
        dirs.into_iter().map(Path::to_path_buf).collect()
    }

    /// What [`Self::read`] found, for the list's `items`.
    pub fn learn<'a>(
        &mut self,
        items: impl Iterator<Item = &'a Item>,
        read: &HashMap<PathBuf, FileId>,
    ) {
        for it in items {
            if let Some(id) = it.source.path().and_then(|p| read.get(p)) {
                self.0.insert(it.id, *id);
            }
        }
    }

    /// [`Change::settle`] with these files: `items` are the list's, hidden ones too.
    pub fn settle<'a>(&self, items: impl Iterator<Item = &'a Item>, change: &mut Change) {
        let at: HashMap<&Path, ItemId> = if change.renamed.is_empty() {
            HashMap::new()
        } else {
            items
                .filter_map(|it| Some((it.source.path()?, it.id)))
                .collect()
        };
        change.settle(there, |from, to| {
            let had = at.get(from).and_then(|id| self.0.get(id));
            had.is_some_and(|had| FileId::of(to) == Some(*had))
        });
    }

    /// After [`apply`]: the pictures `change` touched have the files they have now.
    pub fn touched<'a>(&mut self, items: impl Iterator<Item = &'a Item>, change: &Change) {
        let new = change.renamed.iter().map(|(_, to)| to);
        let paths: HashSet<&Path> = new.chain(&change.appeared).map(PathBuf::as_path).collect();
        if paths.is_empty() {
            return;
        }
        for it in items {
            let path = it.source.path().filter(|p| paths.contains(p));
            if let Some(id) = path.and_then(FileId::of) {
                self.0.insert(it.id, id);
            }
        }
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
    /// The folder's files as they are `now` against those the list holds, `known`, after events were lost.
    pub fn rescan(known: &[&Path], now: &[PathBuf]) -> Change {
        let had: HashSet<&Path> = known.iter().copied().collect();
        let has: HashSet<&Path> = now.iter().map(PathBuf::as_path).collect();
        let new = now.iter().filter(|p| !had.contains(p.as_path()));
        let gone = known.iter().filter(|p| !has.contains(*p));
        Change {
            appeared: new.cloned().collect(),
            vanished: gone.map(|p| p.to_path_buf()).collect(),
            ..Change::default()
        }
    }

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
    /// if that is gone as well.
    ///
    /// A rename whose old name is there again has two readings. Another program moved names up or swapped them, and the
    /// file has the new name: the picture and its mark go with it. Or blik did it itself and the list knows: then the old
    /// name is another picture's. `moved(old, new)` says whether the list's picture at `old` is the file at `new`; if not,
    /// the new name is one that appeared.
    pub fn settle(&mut self, exists: impl Fn(&Path) -> bool, moved: impl Fn(&Path, &Path) -> bool) {
        let mut renamed = Vec::with_capacity(self.renamed.len());
        for (from, to) in last_names(std::mem::take(&mut self.renamed)) {
            match (exists(&from), exists(&to)) {
                (false, true) => renamed.push((from, to)),
                (true, true) if moved(&from, &to) => renamed.push((from, to)),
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

/// Each rename with the last name its file got in the batch: `a` to `b`, then `b` to `c`, is `a` to `c` and `b` to `c`, since
/// a list knows the file by either. One that ends where it began is none.
fn last_names(renamed: Vec<(PathBuf, PathBuf)>) -> Vec<(PathBuf, PathBuf)> {
    // backwards: what a file that has this name now is called at the end
    let mut later: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut out = Vec::with_capacity(renamed.len());
    for (from, to) in renamed.into_iter().rev() {
        let last = later.remove(&to).unwrap_or(to);
        later.insert(from.clone(), last.clone());
        if from != last {
            out.push((from, last));
        }
    }
    out.reverse();
    out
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

/// What a sort by time or size asks the disk about a file: nothing for a sort by name.
#[derive(Clone, Copy, Default)]
struct Facts {
    time: Option<std::time::SystemTime>,
    size: Option<u64>,
}

impl Facts {
    fn of(p: &Path, key: SortKey) -> Facts {
        let asked = match key {
            SortKey::Natural | SortKey::Name => None,
            SortKey::MTime | SortKey::Size => std::fs::metadata(p).ok(),
        };
        Facts {
            time: asked.as_ref().and_then(|m| m.modified().ok()),
            size: asked.map(|m| m.len()),
        }
    }
}

/// The list's order for a path that joins: `key` as the scan sorts, `reverse` flipping it.
fn sort_cmp(a: (&Path, &Facts), b: (&Path, &Facts), key: SortKey, reverse: bool) -> Ordering {
    let o = match key {
        SortKey::Natural => scan::natural_path_cmp(a.0, b.0),
        SortKey::Name => a.0.cmp(b.0),
        SortKey::MTime => a.1.time.cmp(&b.1.time),
        SortKey::Size => a.1.size.cmp(&b.1.size),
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
    let mut folders: HashSet<&Path> = HashSet::new();
    for v in &change.vanished {
        if let Some(id) = at.get(v) {
            leave.insert(*id);
        } else if !scan::is_listed(v) {
            folders.insert(v);
        }
    }
    if !folders.is_empty() {
        let under = |p: &Path| p.ancestors().any(|a| folders.contains(a));
        leave.extend(at.iter().filter(|(p, _)| under(p)).map(|(_, id)| *id));
    }
    let mut appeared: Vec<PathBuf> = change.appeared.clone();
    // all at once: of two names that were swapped, each is the other's new one
    let mut moves: Vec<(ItemId, &PathBuf)> = Vec::new();
    for (from, to) in &change.renamed {
        match at.remove(from) {
            Some(id) => moves.push((id, to)),
            None if scan::is_listed(to) => appeared.push(to.clone()),
            None => {}
        }
    }
    let mut placed: HashSet<&Path> = HashSet::new();
    let mut files: HashMap<ItemId, PathBuf> = HashMap::new();
    for (id, to) in moves {
        if !scan::is_listed(to) || !placed.insert(to) {
            leave.insert(id); // a kind the list does not hold, or a name another one has now
            continue;
        }
        if let Some(other) = at.insert(to.clone(), id) {
            leave.insert(other); // the rename replaced another listed file
        }
        files.insert(id, to.clone());
        done.renamed.push(id);
    }
    if !files.is_empty() {
        list.set_files(files);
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
    if !fresh.is_empty() {
        done.joined = list.insert_fresh_all(places(list, fresh, key, reverse));
    }
    done
}

/// Where each of `fresh` joins `list`: before the first item that comes after it by `key`; ordered by that place, and
/// by `key` where several share one. A file's time and size are asked for once.
fn places(
    list: &Playlist,
    fresh: Vec<PathBuf>,
    key: SortKey,
    reverse: bool,
) -> Vec<(usize, Source)> {
    let items = list.items();
    let mut asked: HashMap<usize, Option<Facts>> = HashMap::new();
    let mut all: Vec<(usize, Facts, PathBuf)> = Vec::with_capacity(fresh.len());
    for p in fresh {
        let own = Facts::of(&p, key);
        // by hand: `partition_point` keeps no answer of the files it asked about
        let (mut lo, mut hi) = (0, items.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let path = items[mid].source.path();
            let theirs = asked
                .entry(mid)
                .or_insert_with(|| path.map(|q| Facts::of(q, key)));
            let before = match (path, theirs) {
                (Some(q), Some(theirs)) => {
                    sort_cmp((q, theirs), (&p, &own), key, reverse) != Ordering::Greater
                }
                _ => true,
            };
            if before {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        all.push((lo, own, p));
    }
    all.sort_by(|(i, a, p), (j, b, q)| {
        i.cmp(j)
            .then_with(|| sort_cmp((p, a), (q, b), key, reverse))
    });
    all.into_iter()
        .map(|(i, _, p)| (i, Source::File(p)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-624: what is known of a file by its name goes with it, of two that were swapped too.
    #[test]
    fn names_follow_their_files() {
        let p = Path::new;
        let mut map: HashMap<PathBuf, u8> = [("a", 1), ("b", 2), ("c", 3), ("d", 4)]
            .map(|(n, v)| (n.into(), v))
            .into();
        // a and b swapped, c over d's old name, one nobody knows over e
        let moves = [("a", "b"), ("b", "a"), ("c", "d"), ("x", "e")].map(|(a, b)| (p(a), p(b)));
        names_follow(&mut map, &moves);
        let mut left: Vec<(PathBuf, u8)> = map.into_iter().collect();
        left.sort();
        assert_eq!(
            left,
            [("a", 2), ("b", 1), ("d", 3)].map(|(n, v)| (n.into(), v))
        );
    }

    /// What a folder holds against what the list has, once events were lost.
    #[test]
    fn a_rescan_tells_what_came_and_what_went() {
        let p = Path::new;
        let change = Change::rescan(&[p("a"), p("b")], &["b".into(), "c".into()]);
        assert_eq!(change.appeared, [PathBuf::from("c")]);
        assert_eq!(change.vanished, [PathBuf::from("a")]);
        assert!(change.renamed.is_empty() && !change.root_gone && !change.overflow);
    }

    /// T-624: a mount folder that stays when its disk goes has the same name and is another folder.
    #[test]
    fn a_folder_is_told_from_another_of_its_name() {
        let d = crate::testutil::Scratch::new("watch", "folder-id");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::create_dir(&a).unwrap();
        let was = FolderId::of(&a);
        assert!(was.is_some());
        std::fs::write(a.join("x"), b"").unwrap();
        assert_eq!(FolderId::of(&a), was, "whatever is in it");
        std::fs::rename(&a, &b).unwrap();
        assert_eq!(FolderId::of(&a), None);
        assert_eq!(FolderId::of(&b), was);
        std::fs::create_dir(&a).unwrap();
        assert_ne!(FolderId::of(&a), was);
        assert_eq!(FolderId::of(&b.join("x")), None, "a file is none");
    }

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
        c.settle(exists, |_, _| false);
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
        c.settle(exists, |_, _| false);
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

    /// T-621: names moved up by one, or swapped, by another program. The mark stays with its picture, in one batch, in
    /// several, and when blik itself did it and its list knows already.
    #[test]
    fn a_mark_stays_with_its_picture_when_names_move_up_or_swap() {
        let swap = [("2.jpg", "t.jpg"), ("3.jpg", "2.jpg"), ("t.jpg", "3.jpg")];
        let up = [("3.jpg", "4.jpg"), ("2.jpg", "3.jpg"), ("1.jpg", "2.jpg")];
        for (steps, moved) in [(swap, "2.jpg"), (up, "4.jpg")] {
            for (batch, by_blik) in [(3, false), (1, false), (3, true)] {
                let d = scratch("shift");
                for n in ["1.jpg", "2.jpg", "3.jpg"] {
                    std::fs::write(d.join(n), n).unwrap();
                }
                let mut list = list_of(&d, &["1.jpg", "2.jpg", "3.jpg"]);
                let mut held = held_by(&list);
                let marked = list.items()[2].id;
                list.mark_toggle(marked);
                for (from, to) in steps {
                    std::fs::rename(d.join(from), d.join(to)).unwrap();
                    if by_blik {
                        let at =
                            |p: &Path| list.items().iter().find(|i| i.source.path() == Some(p));
                        if let Some(id) = at(&d.join(from)).map(|i| i.id) {
                            list.set_files(HashMap::from([(id, d.join(to))]));
                        }
                    }
                }
                for part in steps.chunks(batch) {
                    let mut c = Change {
                        renamed: part.iter().map(|(a, b)| (d.join(a), d.join(b))).collect(),
                        ..Change::default()
                    };
                    take(&mut list, &mut c, &mut held);
                }
                let case = format!("{steps:?} by {batch}, blik {by_blik}");
                let at = list.items().iter().find(|i| i.id == marked);
                let at = at.and_then(|i| i.source.path()).unwrap();
                assert_eq!(at, d.join(moved), "{case}");
                assert_eq!(std::fs::read(at).unwrap(), b"3.jpg", "{case}");
                assert!(list.is_marked(marked) && list.marked_count() == 1, "{case}");
                assert_eq!(list.items().len(), 3, "{case}");
            }
        }
    }

    fn held_by(list: &Playlist) -> Files {
        let mut files = Files::default();
        let read = Files::read(&Files::folders(list.items().iter()));
        files.learn(list.items().iter(), &read);
        files
    }

    fn take(list: &mut Playlist, c: &mut Change, held: &mut Files) {
        held.settle(list.items().iter(), c);
        apply(list, c, SortKey::Natural, false, true);
        held.touched(list.items().iter(), c);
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
            let t = fs_type(crate::testutil::temp_root()).unwrap();
            assert_eq!(eventless_mount(t), None, "{t:#x}");
        }
        assert_eq!(
            Unwatched::Mount("an NFS mount").plate(),
            "not watched: an NFS mount"
        );
    }
}
