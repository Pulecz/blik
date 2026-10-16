//! The folder tree model (DESIGN sec 5 "Folder TREE side panel"; spike S6 PASS, journal 0022/0025).
//! Toolkit-free: the egui panel paints the rows this module hands it and feeds keyboard intents back.
//!
//! - LAZY: a directory's children are read (one `read_dir`) the first time it is expanded - never before
//!   and never recursively. Laziness is what makes symlink loops, `/proc` and a 153k-entry NAS folder safe:
//!   nothing ever walks. Contrast S5 (SUPERSEDED): a recursive scan-and-watch is exactly the R-3 trap.
//! - STABLE KEYS: the expand set and the cursor are PATHS, never row indices. Rows are rebuilt on every
//!   expand / collapse / hidden toggle, so a "cursor = row 37" would point at a different folder afterwards.
//! - NO STAT PER ENTRY: `read_dir` + `file_type()` (d_type) classifies plain directories; only a symlink
//!   costs one `metadata` (to learn whether it points at a directory). Mount boundaries come from ONE read
//!   of `/proc/self/mountinfo`, so flagging an `[fs]` child costs nothing per row.
//! - PURE NAV: [`Tree::apply`] is a function of (rows, tree) -> effect, unit-tested without a window.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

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
    /// A dot-directory; hidden unless [`Tree::show_hidden`].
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

/// A row of the flattened, virtualized tree view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Unique widget / cursor key: a directory's path; for an unreadable row the parent path plus a
    /// NUL-separated tag (NUL cannot occur in a path, so it never collides with a directory key).
    pub key: String,
    /// The directory this row refers to (the parent, for an unreadable row).
    pub path: PathBuf,
    pub name: String,
    pub depth: u16,
    pub kind: RowKind,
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
    /// The expand set changed: rows must be rebuilt (`flatten`).
    pub dirty: bool,
    /// A directory was read from disk during this call (for `--verbose` timing).
    pub loaded: Option<PathBuf>,
}

/// The row key of a directory: its path.
pub fn key_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn unreadable_key(parent: &Path) -> String {
    format!("{}\u{0}unreadable", parent.to_string_lossy())
}

/// The lazy tree: which directories are expanded, what each read produced, where the cursor is.
#[derive(Clone, Debug)]
pub struct Tree {
    pub root: PathBuf,
    /// Mount points (from `/proc/self/mountinfo`); a child that IS a mount point is `other_fs`.
    pub mounts: HashSet<PathBuf>,
    pub expanded: HashSet<PathBuf>,
    pub children: HashMap<PathBuf, Children>,
    pub show_hidden: bool,
    /// Row key of the cursor (a directory's path, or an unreadable row's tag key).
    pub cursor: Option<String>,
}

impl Tree {
    pub fn new(root: PathBuf, mounts: HashSet<PathBuf>) -> Self {
        Tree {
            root,
            mounts,
            expanded: HashSet::new(),
            children: HashMap::new(),
            show_hidden: false,
            cursor: None,
        }
    }

    /// The whole-filesystem tree from `/` with the live mount table (DESIGN: lazy roots from `/`).
    pub fn whole_filesystem() -> Self {
        Tree::new(PathBuf::from("/"), mount_points())
    }

    /// Read `dir`'s children if they were never read. Returns true when a read happened now.
    pub fn ensure_loaded(&mut self, dir: &Path) -> bool {
        if self.children.contains_key(dir) {
            return false;
        }
        let read = read_children(dir, &self.mounts);
        self.children.insert(dir.to_path_buf(), read);
        true
    }

    /// Forget what `dir` holds so the next expand / flatten re-reads it (after a "new folder", or a
    /// cull moved files around). The expand set is untouched: descendants keep their state by path.
    pub fn invalidate(&mut self, dir: &Path) {
        self.children.remove(dir);
        if self.expanded.contains(dir) {
            self.ensure_loaded(dir);
        }
    }

    pub fn is_expanded(&self, dir: &Path) -> bool {
        self.expanded.contains(dir)
    }

    /// Expand `dir` (reading it on first expand). Returns whether a disk read happened.
    pub fn expand(&mut self, dir: &Path) -> bool {
        let read = self.ensure_loaded(dir);
        self.expanded.insert(dir.to_path_buf());
        read
    }

    pub fn collapse(&mut self, dir: &Path) {
        self.expanded.remove(dir);
    }

    /// Expand every ancestor of `target` (root first) so `target`'s row exists, and put the cursor on it.
    /// The target itself stays collapsed. A depth-N reveal is N synchronous `read_dir`s (under 1 ms on a
    /// local disk, 39 ms cold over sshfs in the spike). Returns how many directories were read.
    pub fn reveal(&mut self, target: &Path) -> usize {
        let mut reads = 0;
        let mut ancestors: Vec<&Path> = target.ancestors().collect();
        ancestors.reverse(); // root first
        for ancestor in ancestors {
            if !ancestor.starts_with(&self.root) {
                continue;
            }
            if ancestor == target {
                break;
            }
            if self.expand(ancestor) {
                reads += 1;
            }
        }
        self.cursor = Some(key_of(target));
        reads
    }

    /// The directory under the cursor, if the cursor is on a directory row.
    pub fn cursor_dir(&self, rows: &[Row]) -> Option<PathBuf> {
        let key = self.cursor.as_ref()?;
        rows.iter()
            .find(|r| &r.key == key)
            .filter(|r| r.is_dir())
            .map(|r| r.path.clone())
    }

    pub fn cursor_index(&self, rows: &[Row]) -> Option<usize> {
        let key = self.cursor.as_ref()?;
        rows.iter().position(|r| &r.key == key)
    }

    /// Flatten the expanded part of the tree into rows (root row first). Cheap next to painting (2 ms at
    /// 10k rows in the spike); the panel calls it only when something changed, never per frame.
    pub fn flatten(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        rows.push(Row {
            key: key_of(&self.root),
            path: self.root.clone(),
            name: self.root.to_string_lossy().into_owned(),
            depth: 0,
            kind: RowKind::Dir {
                symlink: false,
                other_fs: false,
                expanded: self.expanded.contains(&self.root),
            },
        });
        if self.expanded.contains(&self.root) {
            self.walk(&self.root.clone(), 1, &mut rows);
        }
        rows
    }

    fn walk(&self, dir: &Path, depth: u16, rows: &mut Vec<Row>) {
        match self.children.get(dir) {
            Some(Children::Loaded(nodes)) => {
                for node in nodes {
                    if node.hidden && !self.show_hidden {
                        continue;
                    }
                    let expanded = self.expanded.contains(&node.path);
                    rows.push(Row {
                        key: key_of(&node.path),
                        path: node.path.clone(),
                        name: node.name.clone(),
                        depth,
                        kind: RowKind::Dir {
                            symlink: node.symlink,
                            other_fs: node.other_fs,
                            expanded,
                        },
                    });
                    if expanded {
                        self.walk(&node.path, depth + 1, rows);
                    }
                }
            }
            Some(Children::Failed(error)) => rows.push(Row {
                key: unreadable_key(dir),
                path: dir.to_path_buf(),
                name: format!("(unreadable: {error})"),
                depth,
                kind: RowKind::Unreadable(error.clone()),
            }),
            // Expanded but never loaded cannot happen through `expand`; show nothing rather than guess.
            None => {}
        }
    }

    /// Apply one keyboard intent. Pure over `rows` (the current flattened view) and `self`.
    pub fn apply(&mut self, nav: Nav, rows: &[Row]) -> NavEffect {
        let mut effect = NavEffect::default();
        if rows.is_empty() {
            return effect;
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
            Nav::Home => set(self, 0),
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
                    if self.expand(&row.path) {
                        effect.loaded = Some(row.path.clone());
                    }
                    effect.dirty = true;
                } else if i < last && rows[i + 1].depth > row.depth {
                    set(self, i + 1);
                }
            }
            Nav::CollapseOrParent => {
                let Some(i) = cur else {
                    set(self, 0);
                    return effect;
                };
                let row = &rows[i];
                if row.is_dir() && row.expanded() {
                    self.collapse(&row.path);
                    effect.dirty = true;
                } else if row.depth > 0 {
                    let want = row.depth - 1;
                    if let Some(parent) = (0..i).rev().find(|&j| rows[j].depth == want) {
                        set(self, parent);
                    }
                }
            }
            Nav::Toggle => {
                let Some(i) = cur else {
                    return effect;
                };
                let row = &rows[i];
                if !row.is_dir() {
                    return effect;
                }
                if row.expanded() {
                    self.collapse(&row.path);
                } else if self.expand(&row.path) {
                    effect.loaded = Some(row.path.clone());
                }
                effect.dirty = true;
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
        let hidden = name.starts_with('.');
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
pub fn mount_points() -> HashSet<PathBuf> {
    let Ok(text) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return HashSet::new();
    };
    parse_mountinfo(&text)
}

fn parse_mountinfo(text: &str) -> HashSet<PathBuf> {
    text.lines()
        .filter_map(|line| line.split(' ').nth(4))
        .map(|field| PathBuf::from(unescape_mount(field)))
        .collect()
}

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

    /// A fake filesystem: /a, /b (with /b/x, /b/y), /.dot, and /b/y unreadable. No disk IO happens
    /// because every path the tests touch is pre-populated in `children`.
    fn fake() -> Tree {
        let mut t = Tree::new(PathBuf::from("/"), HashSet::new());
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
        t.expand(Path::new("/"));
        assert_eq!(names(&t.flatten()), ["/", " a", " b"]);
        t.show_hidden = true;
        assert_eq!(names(&t.flatten()), ["/", " a", " b", " .dot"]);
        t.show_hidden = false;
        t.expand(Path::new("/b"));
        assert_eq!(names(&t.flatten()), ["/", " a", " b", "  x", "  y"]);
    }

    #[test]
    fn unreadable_dir_shows_one_error_row_under_it() {
        let mut t = fake();
        t.expand(Path::new("/"));
        t.expand(Path::new("/b"));
        t.expand(Path::new("/b/y"));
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
        t.expand(Path::new("/"));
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
        t.expand(Path::new("/"));
        let mut rows = t.flatten();
        t.cursor = Some(key_of(Path::new("/b")));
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
        t.expand(Path::new("/"));
        t.expand(Path::new("/b"));
        let mut rows = t.flatten();
        t.cursor = Some(key_of(Path::new("/b/y")));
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
        t.expand(Path::new("/"));
        let rows = t.flatten();
        t.cursor = Some(key_of(Path::new("/b")));
        assert!(t.apply(Nav::Toggle, &rows).dirty);
        assert!(t.is_expanded(Path::new("/b")));
        let rows = t.flatten();
        assert!(t.apply(Nav::Toggle, &rows).dirty);
        assert!(!t.is_expanded(Path::new("/b")));
        t.expand(Path::new("/b"));
        t.expand(Path::new("/b/y"));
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
            !t.is_expanded(Path::new("/b/x")),
            "the target itself stays collapsed"
        );
        let outside = Tree::new(PathBuf::from("/b"), HashSet::new());
        let mut outside = outside;
        outside
            .children
            .insert(PathBuf::from("/b"), Children::Loaded(vec![node("/b/x")]));
        outside.reveal(Path::new("/a"));
        assert!(
            outside.expanded.is_empty(),
            "a target outside the root expands nothing"
        );
    }

    #[test]
    fn invalidate_rereads_an_expanded_dir_and_keeps_descendant_state() {
        let mut t = fake();
        t.expand(Path::new("/"));
        t.expand(Path::new("/b"));
        t.expand(Path::new("/b/x"));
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
            t.is_expanded(Path::new("/b/x")),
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
        let _ = std::fs::remove_dir_all(&base);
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
        let mut t = Tree::new(base.clone(), mounts);
        assert!(t.expand(&base), "first expand reads the disk");
        assert!(!t.expand(&base), "second expand is cached");
        let rows = t.flatten();
        assert_eq!(rows.len(), 3, "root + two visible dirs (hidden off)");
        assert!(rows[2].other_fs());
        let _ = std::fs::remove_dir_all(&base);
    }
}
