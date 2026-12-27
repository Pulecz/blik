//! The folder tree model (DESIGN sec 5 "Folder TREE side panel"; spike S6 PASS, journal 0022/0025).
//! Toolkit-free: the egui panel paints the rows this module hands it and feeds keyboard intents back.
//!
//! - LAZY: a directory's children are read (one `read_dir`) the first time it is expanded - never before
//!   and never recursively. Laziness is what makes symlink loops, `/proc` and a 153k-entry NAS folder safe:
//!   nothing ever walks. Contrast S5 (SUPERSEDED): a recursive scan-and-watch is exactly the R-3 trap.
//! - STABLE KEYS: the expand set and the cursor are PATHS (in a place, T-515), never row indices. Rows are rebuilt on every
//!   expand / collapse / hidden toggle, so a "cursor = row 37" would point at a different folder afterwards.
//! - NO STAT PER ENTRY: `read_dir` + `file_type()` (d_type) classifies plain directories; only a symlink
//!   costs one `metadata` (to learn whether it points at a directory). Mount boundaries come from ONE read
//!   of `/proc/self/mountinfo`, so flagging an `[fs]` child costs nothing per row.
//! - PURE NAV: [`Tree::apply`] is a function of (rows, tree) -> effect, unit-tested without a window.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::places::{Kind, Place};
use crate::scan::natural_cmp;

/// One directory entry as the tree shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub path: PathBuf,
    pub name: String,
    /// A symlink that resolves to a directory. Shown marked; followed only when the user expands it.
    pub symlink: bool,
    /// A mount point: another filesystem starts here. Never auto-descended, never counted.
    pub other_fs: bool,
    /// A dot-directory, on Windows one with the hidden attribute too; hidden unless [`Tree::show_hidden`].
    pub hidden: bool,
}

/// What one `read_dir` produced for a directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Children {
    Loaded(Vec<Node>),
    /// The read failed (permission denied, gone); shown as one error row under the directory.
    Failed(String),
}

/// What a flattened row stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    Dir {
        symlink: bool,
        other_fs: bool,
        expanded: bool,
    },
    /// The "(unreadable: ...)" row under a directory whose read failed.
    Unreadable(String),
}

/// `[tree] start` (D-420): what the first rows are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Start {
    /// The place that holds the open folder, open, and every other place as one row below it.
    #[default]
    Places,
    /// The whole tree from `/`.
    Root,
    /// Only the folders beside the open one.
    Folder,
}

/// A row of the flattened, virtualized tree view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Unique widget / cursor key: the place and the directory's path; for an unreadable row the parent's
    /// key plus a tag. The parts are NUL-separated (NUL cannot occur in a path).
    pub key: String,
    /// The directory this row refers to (the parent, for an unreadable row).
    pub path: PathBuf,
    pub name: String,
    pub depth: u16,
    pub kind: RowKind,
    /// The place it lies in, an index into the tree's own list.
    pub place: usize,
    /// The row is a place itself (under [`Start::Places`]).
    pub top: Option<Kind>,
}

impl Row {
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, RowKind::Dir { .. })
    }
    pub fn expanded(&self) -> bool {
        matches!(self.kind, RowKind::Dir { expanded: true, .. })
    }
    pub fn other_fs(&self) -> bool {
        matches!(self.kind, RowKind::Dir { other_fs: true, .. })
    }
}

/// A keyboard intent against the tree, applied by [`Tree::apply`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    /// Page moves carry the visible row count (the model does not know the panel height).
    PageUp(usize),
    PageDown(usize),
    /// The first row of the cursor's place; from there the first row of all.
    Home,
    End,
    /// Right / `l`: expand a collapsed directory, else step to its first child.
    ExpandOrChild,
    /// Left / `h`: collapse an expanded directory, else step to its parent.
    CollapseOrParent,
    /// Toggle expansion of the cursor directory (space, caret click, double-click).
    Toggle,
}

/// What a nav did, so the panel knows whether to rebuild rows and whether a disk read happened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavEffect {
    /// What the rows show changed: they must be rebuilt (`flatten`).
    pub dirty: bool,
    /// A directory was read from disk during this call (for `--verbose` timing).
    pub loaded: Option<PathBuf>,
}

/// `path` as a text no other path has (T-575): two names that are no UTF-8 can read the same once what is lost in them is
/// replaced. No path holds a NUL.
fn key_of(path: &Path) -> std::borrow::Cow<'_, str> {
    match path.to_str() {
        Some(s) => s.into(),
        None => {
            let bytes = path.as_os_str().as_encoded_bytes();
            let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            format!("\u{0}{hex}").into()
        }
    }
}

fn unreadable_key(parent_key: &str) -> String {
    format!("{parent_key}\u{0}unreadable")
}

/// The lazy tree: which directories are expanded, what each read produced, where the cursor is.
///
/// One folder can have two rows: the pictures folder is a place and lies in home too. So what is open and
/// where the cursor is are kept by place AND path; what a folder holds is kept by path alone.
#[derive(Clone, Debug)]
pub struct Tree {
    start: Start,
    /// In the order they are listed; the one that holds the open folder is drawn first.
    places: Vec<Place>,
    held: Option<PathBuf>,
    /// [`Start::Folder`]: the folder whose folders are the rows.
    at: PathBuf,
    /// Mount points (from `/proc/self/mountinfo`); a child that IS a mount point is `other_fs`.
    mounts: HashSet<PathBuf>,
    expanded: HashSet<String>,
    children: HashMap<PathBuf, Children>,
    pub show_hidden: bool,
    /// Row key of the cursor (a directory's, or an unreadable row's tag key).
    pub cursor: Option<String>,
}

impl Tree {
    /// `places` are shown under [`Start::Places`] only; the other two know the computer's root alone.
    pub fn new(start: Start, places: Vec<Place>, mounts: HashSet<PathBuf>) -> Self {
        let mut tree = Tree {
            start,
            places: Vec::new(),
            held: None,
            at: PathBuf::from("/"),
            mounts: HashSet::new(),
            expanded: HashSet::new(),
            children: HashMap::new(),
            show_hidden: false,
            cursor: None,
        };
        tree.set_places(places, mounts);
        tree
    }

    /// The places and the mounts as they are now (a stick was plugged in). What is open stays open.
    pub fn set_places(&mut self, places: Vec<Place>, mounts: HashSet<PathBuf>) {
        self.places = match self.start {
            Start::Places => places,
            Start::Root | Start::Folder => crate::places::computer()
                .into_iter()
                .map(|p| Place {
                    name: p.path.display().to_string(),
                    ..p
                })
                .collect(),
        };
        if !self
            .places
            .iter()
            .any(|p| Some(&p.path) == self.held.as_ref())
        {
            self.held = None;
        }
        if mounts != self.mounts {
            for read in self.children.values_mut() {
                if let Children::Loaded(nodes) = read {
                    for node in nodes {
                        node.other_fs = mounts.contains(&node.path);
                    }
                }
            }
            self.mounts = mounts;
        }
    }

    pub fn start(&self) -> Start {
        self.start
    }

    pub fn mounts(&self) -> &HashSet<PathBuf> {
        &self.mounts
    }

    /// [`Start::Folder`]: the folder whose folders are listed.
    pub fn at(&self) -> &Path {
        &self.at
    }

    /// The row key of `dir` in a place.
    pub fn key(&self, place: usize, dir: &Path) -> String {
        let place = &self.places[place].path;
        format!("{}\u{0}{}", key_of(place), key_of(dir))
    }

    /// Read `dir`'s children if they were never read. Returns true when a read happened now.
    fn ensure_loaded(&mut self, dir: &Path) -> bool {
        if self.children.contains_key(dir) {
            return false;
        }
        let read = read_children(dir, &self.mounts);
        self.children.insert(dir.to_path_buf(), read);
        true
    }

    /// Forget what `dir` holds so the next expand / flatten re-reads it (after a "new folder", or a
    /// cull moved files around). What is expanded is untouched: descendants keep their state by path.
    pub fn invalidate(&mut self, dir: &Path) {
        self.children.remove(dir);
        let listed = self.start == Start::Folder && self.at == dir;
        if listed || (0..self.places.len()).any(|p| self.is_expanded(p, dir)) {
            self.ensure_loaded(dir);
        }
    }

    /// Whether `dir` holds folders that would show, when that is known.
    pub fn has_folders(&self, dir: &Path) -> Option<bool> {
        match self.children.get(dir)? {
            Children::Loaded(nodes) => Some(nodes.iter().any(|n| self.shows(n))),
            Children::Failed(_) => None,
        }
    }

    fn shows(&self, node: &Node) -> bool {
        self.show_hidden || !node.hidden
    }

    pub fn is_expanded(&self, place: usize, dir: &Path) -> bool {
        self.expanded.contains(&self.key(place, dir))
    }

    /// Expand `dir` (reading it on first expand). Returns whether a disk read happened.
    pub fn expand(&mut self, place: usize, dir: &Path) -> bool {
        let read = self.ensure_loaded(dir);
        let key = self.key(place, dir);
        self.expanded.insert(key);
        read
    }

    pub fn collapse(&mut self, place: usize, dir: &Path) {
        let key = self.key(place, dir);
        self.expanded.remove(&key);
    }

    /// The order the places are drawn in: the held one first.
    fn order(&self) -> Vec<usize> {
        let held = |i: &usize| Some(&self.places[*i].path) == self.held.as_ref();
        let (mut first, rest): (Vec<usize>, Vec<usize>) = (0..self.places.len()).partition(held);
        first.extend(rest);
        first
    }

    /// `dir`'s folders in place `p`, from the place's own down to the one that lists it; none for a place
    /// that does not hold it. The place itself stands for its own row.
    fn way_to(&self, p: usize, dir: &Path) -> Vec<PathBuf> {
        let top = &self.places[p].path;
        let mut way: Vec<PathBuf> = dir
            .ancestors()
            .filter(|a| a.starts_with(top) && (*a != dir || *a == top))
            .map(Path::to_path_buf)
            .collect();
        way.reverse();
        way
    }

    /// Bring `target`'s row up and put the cursor on it. A row that is there already stays where it is, so
    /// nothing moves under the pointer that clicked it; else the smallest place that holds it comes first,
    /// open down to it, and the others close to one row. A depth-N reveal is N synchronous `read_dir`s
    /// (under 1 ms on a local disk, 39 ms cold over sshfs in the spike). Returns how many were read.
    pub fn reveal(&mut self, target: &Path) -> usize {
        if self.start == Start::Folder {
            self.at = target.parent().unwrap_or(target).to_path_buf();
            self.cursor = target.parent().map(|_| self.key(0, target));
            return usize::from(self.ensure_loaded(&self.at.clone()));
        }
        let there = self.held.is_some().then(|| {
            let mut order = self.order();
            // the cursor's own place first: the click came from there
            let on = |p: &usize| self.cursor.as_ref() == Some(&self.key(*p, target));
            order.sort_by_key(|p| !on(p));
            order.into_iter().find(|&p| {
                let way = self.way_to(p, target);
                !way.is_empty() && way.iter().all(|d| self.is_expanded(p, d))
            })
        });
        if let Some(p) = there.flatten() {
            self.cursor = Some(self.key(p, target));
            return 0;
        }
        let holds = |p: &usize| target.starts_with(&self.places[*p].path);
        let depth = |p: &usize| self.places[*p].path.components().count();
        let Some(p) = (0..self.places.len()).filter(holds).max_by_key(depth) else {
            self.cursor = None;
            return 0;
        };
        self.held = Some(self.places[p].path.clone());
        for other in (0..self.places.len()).filter(|o| *o != p) {
            let top = self.places[other].path.clone();
            self.collapse(other, &top);
        }
        self.reveal_in(p, target)
    }

    /// The same in a place that is known (a folder made under one of its rows).
    pub fn reveal_in(&mut self, place: usize, target: &Path) -> usize {
        if self.start == Start::Folder {
            return self.reveal(target);
        }
        let mut reads = 0;
        for dir in self.way_to(place, target) {
            reads += usize::from(self.expand(place, &dir));
        }
        self.cursor = Some(self.key(place, target));
        reads
    }

    /// The directory under the cursor, if the cursor is on a directory row.
    pub fn cursor_dir(&self, rows: &[Row]) -> Option<PathBuf> {
        let row = &rows[self.cursor_index(rows)?];
        row.is_dir().then(|| row.path.clone())
    }

    pub fn cursor_index(&self, rows: &[Row]) -> Option<usize> {
        let key = self.cursor.as_ref()?;
        rows.iter().position(|r| &r.key == key)
    }

    /// Flatten the expanded part of the tree into rows (the first place's own row first). Cheap next to
    /// painting (2 ms at 10k rows in the spike); the panel calls it only when something changed, never per
    /// frame.
    pub fn flatten(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.start == Start::Folder {
            self.walk(0, &self.at, 0, &mut rows);
            return rows;
        }
        for p in self.order() {
            let place = &self.places[p];
            let expanded = self.is_expanded(p, &place.path);
            rows.push(Row {
                key: self.key(p, &place.path),
                path: place.path.clone(),
                name: place.name.clone(),
                depth: 0,
                kind: RowKind::Dir {
                    symlink: false,
                    other_fs: place.kind != Kind::Computer && self.mounts.contains(&place.path),
                    expanded,
                },
                place: p,
                top: (self.start == Start::Places).then_some(place.kind),
            });
            if expanded {
                self.walk(p, &place.path, 1, &mut rows);
            }
        }
        rows
    }

    fn walk(&self, place: usize, dir: &Path, depth: u16, rows: &mut Vec<Row>) {
        match self.children.get(dir) {
            Some(Children::Loaded(nodes)) => {
                for node in nodes.iter().filter(|n| self.shows(n)) {
                    let expanded =
                        self.start != Start::Folder && self.is_expanded(place, &node.path);
                    rows.push(Row {
                        key: self.key(place, &node.path),
                        path: node.path.clone(),
                        name: node.name.clone(),
                        depth,
                        kind: RowKind::Dir {
                            symlink: node.symlink,
                            other_fs: node.other_fs,
                            expanded,
                        },
                        place,
                        top: None,
                    });
                    if expanded {
                        self.walk(place, &node.path, depth + 1, rows);
                    }
                }
            }
            Some(Children::Failed(error)) => rows.push(Row {
                key: unreadable_key(&self.key(place, dir)),
                path: dir.to_path_buf(),
                name: format!("(unreadable: {error})"),
                depth,
                kind: RowKind::Unreadable(error.clone()),
                place,
                top: None,
            }),
            // Expanded but never loaded cannot happen through `expand`; show nothing rather than guess.
            None => {}
        }
    }

    /// Open or close a folder's branch; under [`Start::Folder`] its folders become the rows.
    pub fn toggle(&mut self, row: &Row) -> NavEffect {
        let mut effect = NavEffect::default();
        if !row.is_dir() {
            return effect;
        }
        if self.start == Start::Folder {
            return self.enter(row);
        }
        if row.expanded() {
            self.collapse(row.place, &row.path);
        } else if self.expand(row.place, &row.path) {
            effect.loaded = Some(row.path.clone());
        }
        effect.dirty = true;
        effect
    }

    /// [`Start::Folder`]: `row`'s folders are the rows, the cursor on the first; nothing when it has none.
    fn enter(&mut self, row: &Row) -> NavEffect {
        let read = self.ensure_loaded(&row.path);
        let loaded = read.then(|| row.path.clone());
        if self.has_folders(&row.path) == Some(false) {
            return NavEffect {
                dirty: false,
                loaded,
            };
        }
        self.at = row.path.clone();
        self.cursor = self.flatten().first().map(|r| r.key.clone());
        NavEffect {
            dirty: true,
            loaded,
        }
    }

    /// [`Start::Folder`]: the folders one level up, the cursor on the one left.
    pub fn up(&mut self) -> NavEffect {
        let mut effect = NavEffect::default();
        if self.start != Start::Folder {
            return effect;
        }
        if let Some(parent) = self.at.parent().map(Path::to_path_buf) {
            self.cursor = Some(self.key(0, &self.at.clone()));
            effect.loaded = self.ensure_loaded(&parent).then(|| parent.clone());
            self.at = parent;
            effect.dirty = true;
        }
        effect
    }

    /// Apply one keyboard intent. Pure over `rows` (the current flattened view) and `self`.
    pub fn apply(&mut self, nav: Nav, rows: &[Row]) -> NavEffect {
        let mut effect = NavEffect::default();
        if rows.is_empty() {
            // the way up stays open where nothing is listed (every folder there starts with a dot)
            return match nav {
                Nav::CollapseOrParent => self.up(),
                _ => effect,
            };
        }
        let last = rows.len() - 1;
        let cur = self.cursor_index(rows);
        let set = |tree: &mut Tree, i: usize| tree.cursor = Some(rows[i.min(last)].key.clone());
        match nav {
            Nav::Down => set(self, cur.map(|i| i + 1).unwrap_or(0)),
            Nav::Up => set(self, cur.map(|i| i.saturating_sub(1)).unwrap_or(last)),
            Nav::PageDown(n) => set(self, cur.map(|i| i + n.max(1)).unwrap_or(0)),
            Nav::PageUp(n) => set(
                self,
                cur.map(|i| i.saturating_sub(n.max(1))).unwrap_or(last),
            ),
            Nav::Home => {
                let first = cur.and_then(|i| rows.iter().position(|r| r.place == rows[i].place));
                set(self, first.filter(|f| Some(*f) != cur).unwrap_or(0));
            }
            Nav::End => set(self, last),
            Nav::ExpandOrChild => {
                let Some(i) = cur else {
                    set(self, 0);
                    return effect;
                };
                let row = &rows[i];
                if !row.is_dir() {
                    return effect;
                }
                if !row.expanded() {
                    return self.toggle(row);
                }
                if i < last && rows[i + 1].depth > row.depth {
                    set(self, i + 1);
                }
            }
            Nav::CollapseOrParent => {
                if self.start == Start::Folder {
                    return self.up();
                }
                let Some(i) = cur else {
                    set(self, 0);
                    return effect;
                };
                let row = &rows[i];
                if row.is_dir() && row.expanded() {
                    self.collapse(row.place, &row.path);
                    effect.dirty = true;
                } else if row.depth > 0 {
                    let want = row.depth - 1;
                    if let Some(parent) = (0..i).rev().find(|&j| rows[j].depth == want) {
                        set(self, parent);
                    }
                }
            }
            Nav::Toggle => {
                if let Some(i) = cur {
                    return self.toggle(&rows[i]);
                }
            }
        }
        effect
    }
}

/// One `read_dir`: directories only (by d_type, no stat), a symlink-to-directory marked (one `metadata`
/// for the symlink itself), mount points flagged from `mounts`, natural-sorted. A failed read becomes
/// `Children::Failed`; an entry whose type cannot be read is skipped.
pub fn read_children(dir: &Path, mounts: &HashSet<PathBuf>) -> Children {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return Children::Failed(short_io_error(&e)),
    };
    let mut nodes = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        let symlink = file_type.is_symlink();
        let is_dir = if symlink {
            std::fs::metadata(&path)
                .map(|m| m.is_dir())
                .unwrap_or(false)
        } else {
            file_type.is_dir()
        };
        if !is_dir {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let hidden = crate::os::hidden(&entry, &name);
        let other_fs = mounts.contains(&path);
        nodes.push(Node {
            path,
            name,
            symlink,
            other_fs,
            hidden,
        });
    }
    nodes.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Children::Loaded(nodes)
}

fn short_io_error(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "permission denied".into(),
        std::io::ErrorKind::NotFound => "not found".into(),
        _ => e.to_string(),
    }
}

/// Mount points from `/proc/self/mountinfo` (field 5, octal escapes such as `\040` decoded). Empty on
/// any failure - the tree then simply shows no `[fs]` markers and descends on request like any folder.
#[cfg(not(target_os = "macos"))]
pub fn mount_points() -> HashSet<PathBuf> {
    let Ok(text) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return HashSet::new();
    };
    parse_mountinfo(&text)
}

/// Mount points as macOS lists them.
#[cfg(target_os = "macos")]
pub fn mount_points() -> HashSet<PathBuf> {
    crate::os::mounts().into_iter().collect()
}

#[cfg(any(not(target_os = "macos"), test))]
fn parse_mountinfo(text: &str) -> HashSet<PathBuf> {
    text.lines()
        .filter_map(|line| line.split(' ').nth(4))
        .map(|field| PathBuf::from(unescape_mount(field)))
        .collect()
}

#[cfg(any(not(target_os = "macos"), test))]
/// mountinfo escapes space, tab, newline and backslash as `\ooo` octal.
fn unescape_mount(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            let octal = std::str::from_utf8(&bytes[i + 1..i + 4]).unwrap_or("x");
            if let Ok(value) = u8::from_str_radix(octal, 8) {
                out.push(value);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(p: &str) -> Node {
        let path = PathBuf::from(p);
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        Node {
            hidden: name.starts_with('.'),
            path,
            name,
            symlink: false,
            other_fs: false,
        }
    }

    /// One tree from `root`.
    fn rooted(root: &str, mounts: HashSet<PathBuf>) -> Tree {
        let mut t = Tree::new(Start::Root, Vec::new(), mounts);
        t.places = vec![place(root, root, Kind::Computer)];
        t
    }

    fn place(name: &str, path: &str, kind: Kind) -> Place {
        Place {
            name: name.into(),
            path: path.into(),
            kind,
        }
    }

    /// A fake filesystem: /a, /b (with /b/x, /b/y), /.dot, and /b/y unreadable. No disk IO happens
    /// because every path the tests touch is pre-populated in `children`.
    fn fake() -> Tree {
        let mut t = rooted("/", HashSet::new());
        t.children.insert(
            PathBuf::from("/"),
            Children::Loaded(vec![node("/a"), node("/b"), node("/.dot")]),
        );
        t.children
            .insert(PathBuf::from("/a"), Children::Loaded(vec![]));
        t.children.insert(
            PathBuf::from("/b"),
            Children::Loaded(vec![node("/b/x"), node("/b/y")]),
        );
        t.children
            .insert(PathBuf::from("/b/x"), Children::Loaded(vec![]));
        t.children.insert(
            PathBuf::from("/b/y"),
            Children::Failed("permission denied".into()),
        );
        t
    }

    fn names(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| format!("{}{}", " ".repeat(r.depth as usize), r.name))
            .collect()
    }

    #[test]
    fn flatten_shows_only_expanded_and_hides_dotdirs_by_default() {
        let mut t = fake();
        assert_eq!(names(&t.flatten()), ["/"]);
        t.expand(0, Path::new("/"));
        assert_eq!(names(&t.flatten()), ["/", " a", " b"]);
        t.show_hidden = true;
        assert_eq!(names(&t.flatten()), ["/", " a", " b", " .dot"]);
        t.show_hidden = false;
        t.expand(0, Path::new("/b"));
        assert_eq!(names(&t.flatten()), ["/", " a", " b", "  x", "  y"]);
    }

    #[test]
    fn unreadable_dir_shows_one_error_row_under_it() {
        let mut t = fake();
        t.expand(0, Path::new("/"));
        t.expand(0, Path::new("/b"));
        t.expand(0, Path::new("/b/y"));
        let rows = t.flatten();
        assert_eq!(
            names(&rows),
            [
                "/",
                " a",
                " b",
                "  x",
                "  y",
                "   (unreadable: permission denied)"
            ]
        );
        assert!(!rows[5].is_dir());
        assert_ne!(rows[5].key, rows[4].key, "the error row has its own key");
    }

    #[test]
    fn down_up_clamp_and_start_from_nothing() {
        let mut t = fake();
        t.expand(0, Path::new("/"));
        let rows = t.flatten();
        assert_eq!(t.apply(Nav::Up, &rows), NavEffect::default());
        assert_eq!(
            t.cursor_index(&rows),
            Some(2),
            "Up with no cursor lands on the last row"
        );
        t.cursor = None;
        t.apply(Nav::Down, &rows);
        assert_eq!(t.cursor_index(&rows), Some(0));
        for _ in 0..3 {
            t.apply(Nav::Down, &rows);
        }
        assert_eq!(t.cursor_index(&rows), Some(2), "clamped at the end");
        t.apply(Nav::PageUp(100), &rows);
        assert_eq!(t.cursor_index(&rows), Some(0));
        t.apply(Nav::End, &rows);
        assert_eq!(t.cursor_index(&rows), Some(2));
        t.apply(Nav::Home, &rows);
        assert_eq!(t.cursor_index(&rows), Some(0));
    }

    #[test]
    fn right_expands_then_walks_into_the_first_child() {
        let mut t = fake();
        t.expand(0, Path::new("/"));
        let mut rows = t.flatten();
        t.cursor = Some(t.key(0, Path::new("/b")));
        let effect = t.apply(Nav::ExpandOrChild, &rows);
        assert!(effect.dirty, "expanding changes the rows");
        assert_eq!(effect.loaded, None, "already cached: no disk read");
        rows = t.flatten();
        assert_eq!(
            t.cursor_dir(&rows),
            Some(PathBuf::from("/b")),
            "cursor stays put"
        );
        let effect = t.apply(Nav::ExpandOrChild, &rows);
        assert!(!effect.dirty);
        assert_eq!(t.cursor_dir(&rows), Some(PathBuf::from("/b/x")));
        // an expanded leaf: Right does nothing
        t.apply(Nav::ExpandOrChild, &rows);
        rows = t.flatten();
        t.apply(Nav::ExpandOrChild, &rows);
        assert_eq!(t.cursor_dir(&rows), Some(PathBuf::from("/b/x")));
    }

    #[test]
    fn left_collapses_then_walks_to_the_parent() {
        let mut t = fake();
        t.expand(0, Path::new("/"));
        t.expand(0, Path::new("/b"));
        let mut rows = t.flatten();
        t.cursor = Some(t.key(0, Path::new("/b/y")));
        let effect = t.apply(Nav::CollapseOrParent, &rows);
        assert!(
            !effect.dirty,
            "y is not expanded: move to the parent instead"
        );
        assert_eq!(t.cursor_dir(&rows), Some(PathBuf::from("/b")));
        let effect = t.apply(Nav::CollapseOrParent, &rows);
        assert!(effect.dirty, "b was expanded: collapse it");
        rows = t.flatten();
        assert_eq!(names(&rows), ["/", " a", " b"]);
        assert_eq!(
            t.cursor_dir(&rows),
            Some(PathBuf::from("/b")),
            "cursor survives the rebuild"
        );
        t.apply(Nav::CollapseOrParent, &rows);
        assert_eq!(t.cursor_dir(&rows), Some(PathBuf::from("/")));
    }

    #[test]
    fn toggle_flips_expansion_and_ignores_error_rows() {
        let mut t = fake();
        t.expand(0, Path::new("/"));
        let rows = t.flatten();
        t.cursor = Some(t.key(0, Path::new("/b")));
        assert!(t.apply(Nav::Toggle, &rows).dirty);
        assert!(t.is_expanded(0, Path::new("/b")));
        let rows = t.flatten();
        assert!(t.apply(Nav::Toggle, &rows).dirty);
        assert!(!t.is_expanded(0, Path::new("/b")));
        t.expand(0, Path::new("/b"));
        t.expand(0, Path::new("/b/y"));
        let rows = t.flatten();
        t.cursor = Some(rows[5].key.clone());
        assert_eq!(t.apply(Nav::Toggle, &rows), NavEffect::default());
        assert_eq!(t.cursor_dir(&rows), None, "an error row is not a directory");
    }

    #[test]
    fn reveal_expands_every_ancestor_and_points_at_the_target() {
        let mut t = fake();
        let reads = t.reveal(Path::new("/b/x"));
        assert_eq!(reads, 0, "fake fs is pre-populated: no disk reads");
        let rows = t.flatten();
        assert_eq!(names(&rows), ["/", " a", " b", "  x", "  y"]);
        assert_eq!(t.cursor_dir(&rows), Some(PathBuf::from("/b/x")));
        assert!(
            !t.is_expanded(0, Path::new("/b/x")),
            "the target itself stays collapsed"
        );
        let mut outside = rooted("/b", HashSet::new());
        outside
            .children
            .insert(PathBuf::from("/b"), Children::Loaded(vec![node("/b/x")]));
        outside.reveal(Path::new("/a"));
        assert!(
            outside.expanded.is_empty(),
            "a target outside the root expands nothing"
        );
    }

    /// Home, the pictures in it, a disk, the computer; every folder the tests touch is there.
    fn with_places(start: Start) -> Tree {
        let places = vec![
            place("Home", "/h", Kind::Home),
            place("Pictures", "/h/pics", Kind::Pictures),
            place("nas", "/m/nas", Kind::Disk),
            place("Computer", "/", Kind::Computer),
        ];
        let mut t = Tree::new(start, places, HashSet::from([PathBuf::from("/m/nas")]));
        let read = |t: &mut Tree, dir: &str, kids: &[&str]| {
            let kids = kids.iter().map(|k| node(k)).collect();
            t.children.insert(dir.into(), Children::Loaded(kids));
        };
        read(&mut t, "/", &["/h", "/m"]);
        read(&mut t, "/h", &["/h/docs", "/h/pics"]);
        read(&mut t, "/h/pics", &["/h/pics/2025", "/h/pics/2026"]);
        read(
            &mut t,
            "/h/pics/2026",
            &["/h/pics/2026/a", "/h/pics/2026/b"],
        );
        read(&mut t, "/h/pics/2026/a", &[]);
        read(&mut t, "/m", &["/m/nas"]);
        read(&mut t, "/m/nas", &["/m/nas/x"]);
        read(&mut t, "/m/nas/x", &[]);
        t
    }

    fn cursor(t: &Tree) -> (String, u16) {
        let rows = t.flatten();
        let row = &rows[t.cursor_index(&rows).expect("the cursor is on a row")];
        (row.path.to_string_lossy().into_owned(), row.depth)
    }

    #[test]
    fn places_open_the_smallest_one_that_holds_the_folder() {
        let mut t = with_places(Start::Places);
        t.reveal(Path::new("/h/pics/2026/a"));
        let want = [
            "Pictures", " 2025", " 2026", "  a", "  b", "Home", "nas", "Computer",
        ];
        assert_eq!(names(&t.flatten()), want);
        assert_eq!(cursor(&t), ("/h/pics/2026/a".into(), 2));
        let rows = t.flatten();
        assert_eq!(rows[0].top, Some(Kind::Pictures));
        assert_eq!(rows[1].top, None);
        assert!(rows[6].other_fs() && !rows[7].other_fs());
        // a disk's folder: its place comes first, the pictures close to one row
        t.reveal(Path::new("/m/nas/x"));
        let want = ["nas", " x", "Home", "Pictures", "Computer"];
        assert_eq!(names(&t.flatten()), want);
        // outside every other place: the computer's
        t.reveal(Path::new("/m"));
        let want = ["Computer", " h", " m", "Home", "Pictures", "nas"];
        assert_eq!(names(&t.flatten()), want);
        assert_eq!(cursor(&t), ("/m".into(), 1));
        // a place itself is open, its folders under it
        t.reveal(Path::new("/h/pics"));
        assert_eq!(
            names(&t.flatten()),
            ["Pictures", " 2025", " 2026", "  a", "  b", "Home", "nas", "Computer"]
        );
    }

    #[test]
    fn a_folder_opened_from_its_row_moves_no_row() {
        let mut t = with_places(Start::Places);
        t.reveal(Path::new("/h/pics/2026/a"));
        // home is opened below; the pictures are in it once more
        t.expand(0, Path::new("/h"));
        let before = t.flatten();
        let row = before.iter().find(|r| r.path == Path::new("/h/docs"));
        t.cursor = Some(row.unwrap().key.clone());
        t.reveal(Path::new("/h/docs"));
        assert_eq!(t.flatten(), before);
        assert_eq!(cursor(&t), ("/h/docs".into(), 1));
        // the pictures' second row was clicked: the cursor stays on that one, not on the place's
        let second = before
            .iter()
            .rposition(|r| r.path == Path::new("/h/pics"))
            .unwrap();
        t.cursor = Some(before[second].key.clone());
        t.reveal(Path::new("/h/pics"));
        assert_ne!(t.cursor, Some(before[0].key.clone()));
        // each row has a key of its own
        let rows = t.flatten();
        let keys: HashSet<&str> = rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys.len(), rows.len());
    }

    #[test]
    fn a_folder_open_in_one_place_is_closed_in_the_other() {
        let mut t = with_places(Start::Places);
        t.reveal(Path::new("/h/pics/2026/a"));
        t.expand(0, Path::new("/h"));
        assert_eq!(
            names(&t.flatten())[5..],
            ["Home", " docs", " pics", "nas", "Computer"]
        );
    }

    #[test]
    fn home_goes_to_the_places_first_row_then_to_the_top() {
        let mut t = with_places(Start::Places);
        t.reveal(Path::new("/h/pics/2026/a"));
        t.expand(2, Path::new("/m/nas"));
        let rows = t.flatten();
        t.cursor = Some(t.key(2, Path::new("/m/nas/x")));
        t.apply(Nav::Home, &rows);
        assert_eq!(cursor(&t), ("/m/nas".into(), 0));
        t.apply(Nav::Home, &rows);
        assert_eq!(cursor(&t), ("/h/pics".into(), 0));
        t.apply(Nav::Home, &rows);
        assert_eq!(cursor(&t), ("/h/pics".into(), 0));
    }

    #[test]
    fn folder_shows_the_neighbours_and_walks_in_and_out() {
        let mut t = with_places(Start::Folder);
        t.reveal(Path::new("/h/pics/2026/b"));
        assert_eq!(names(&t.flatten()), ["a", "b"]);
        assert_eq!(t.at(), Path::new("/h/pics/2026"));
        assert_eq!(cursor(&t), ("/h/pics/2026/b".into(), 0));
        // out: the folder left is under the cursor
        let rows = t.flatten();
        assert!(t.apply(Nav::CollapseOrParent, &rows).dirty);
        assert_eq!(names(&t.flatten()), ["2025", "2026"]);
        assert_eq!(cursor(&t), ("/h/pics/2026".into(), 0));
        // in again, on the first
        let rows = t.flatten();
        assert!(t.apply(Nav::ExpandOrChild, &rows).dirty);
        assert_eq!(cursor(&t), ("/h/pics/2026/a".into(), 0));
        // a folder without folders stays a row
        let rows = t.flatten();
        assert!(!t.apply(Nav::Toggle, &rows).dirty);
        assert_eq!(names(&t.flatten()), ["a", "b"]);
        // the root has no row of its own and nothing above it
        t.reveal(Path::new("/"));
        assert_eq!(names(&t.flatten()), ["h", "m"]);
        assert_eq!(t.cursor, None);
        assert!(!t.up().dirty);
    }

    #[test]
    fn root_is_one_tree_from_the_top() {
        let mut t = with_places(Start::Root);
        t.reveal(Path::new("/h/pics/2025"));
        assert_eq!(
            names(&t.flatten()),
            ["/", " h", "  docs", "  pics", "   2025", "   2026", " m"]
        );
        assert_eq!(t.flatten()[0].top, None);
    }

    #[test]
    fn a_new_disk_comes_in_and_what_is_open_stays() {
        let mut t = with_places(Start::Places);
        t.reveal(Path::new("/h/pics/2026/a"));
        let mut places = t.places.clone();
        places.insert(2, place("CARD", "/h/pics/2025", Kind::Disk));
        let mut mounts = t.mounts.clone();
        mounts.insert("/h/pics/2025".into());
        t.set_places(places, mounts);
        let rows = t.flatten();
        assert_eq!(
            names(&rows),
            ["Pictures", " 2025", " 2026", "  a", "  b", "Home", "CARD", "nas", "Computer"]
        );
        assert!(rows[1].other_fs(), "the folder is a disk now");
    }

    #[test]
    fn invalidate_rereads_an_expanded_dir_and_keeps_descendant_state() {
        let mut t = fake();
        t.expand(0, Path::new("/"));
        t.expand(0, Path::new("/b"));
        t.expand(0, Path::new("/b/x"));
        // simulate a "new folder" under /b by swapping in what the next read would return
        t.children.remove(Path::new("/b"));
        assert!(!t.children.contains_key(Path::new("/b")));
        t.children.insert(
            PathBuf::from("/b"),
            Children::Loaded(vec![node("/b/new"), node("/b/x"), node("/b/y")]),
        );
        let rows = t.flatten();
        assert_eq!(names(&rows), ["/", " a", " b", "  new", "  x", "  y"]);
        assert!(
            t.is_expanded(0, Path::new("/b/x")),
            "descendant state is by path"
        );
    }

    #[test]
    fn mountinfo_parses_and_unescapes() {
        assert_eq!(unescape_mount("/mnt/my\\040nas"), "/mnt/my nas");
        assert_eq!(unescape_mount("/plain"), "/plain");
        assert_eq!(
            unescape_mount("/end\\"),
            "/end\\",
            "a trailing backslash is kept"
        );
        let text = "22 1 0:21 / / rw shared:1 - ext4 /dev/root rw\n\
                    40 22 0:35 / /mnt/my\\040nas rw - fuse.sshfs x rw\n\
                    short line\n";
        let mounts = parse_mountinfo(text);
        assert!(mounts.contains(Path::new("/")));
        assert!(mounts.contains(Path::new("/mnt/my nas")));
        assert_eq!(mounts.len(), 2);
        assert!(
            mount_points().contains(Path::new("/")),
            "the live table always has the root"
        );
    }

    #[test]
    fn read_children_lists_dirs_only_sorted_and_flags_mounts_and_hidden() {
        let base = std::env::temp_dir().join(format!("blik-tree-{}", std::process::id()));
        crate::testutil::remove_tree(&base);
        std::fs::create_dir_all(base.join("dir10")).unwrap();
        std::fs::create_dir_all(base.join("dir2")).unwrap();
        std::fs::create_dir_all(base.join(".hidden")).unwrap();
        std::fs::write(base.join("file.jpg"), b"").unwrap();
        let mut mounts = HashSet::new();
        mounts.insert(base.join("dir10"));
        let Children::Loaded(nodes) = read_children(&base, &mounts) else {
            panic!("expected a listing")
        };
        let names: Vec<&str> = nodes.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(
            names,
            [".hidden", "dir2", "dir10"],
            "natural order, files skipped"
        );
        assert!(nodes[2].other_fs);
        assert!(nodes[0].hidden);
        assert!(matches!(
            read_children(&base.join("nope"), &mounts),
            Children::Failed(_)
        ));
        let mut t = rooted(&base.to_string_lossy(), mounts);
        assert!(t.expand(0, &base), "first expand reads the disk");
        assert!(!t.expand(0, &base), "second expand is cached");
        let rows = t.flatten();
        assert_eq!(rows.len(), 3, "root + two visible dirs (hidden off)");
        assert!(rows[2].other_fs());
        crate::testutil::remove_tree(&base);
    }

    /// T-575: two folders whose names are no UTF-8 are two rows, though they read the same.
    #[cfg(unix)]
    #[test]
    fn folders_that_read_the_same_have_keys_of_their_own() {
        use std::os::unix::ffi::OsStrExt;
        let dir = |b: &[u8]| PathBuf::from(std::ffi::OsStr::from_bytes(b));
        let mut t = fake();
        let (one, two) = (dir(b"/b/\xe8"), dir(b"/b/\xe9"));
        assert_eq!(one.to_string_lossy(), two.to_string_lossy());
        assert_ne!(t.key(0, &one), t.key(0, &two));
        t.children.insert(one.clone(), Children::Loaded(vec![]));
        t.expand(0, &one);
        assert!(t.is_expanded(0, &one) && !t.is_expanded(0, &two));
    }
}
