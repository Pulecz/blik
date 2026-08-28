//! Pure folder-tree model for the S6 spike. THROWAWAY (patterns get lifted, code does not).
//!
//! - LAZY: a directory's children are read (one `read_dir`) the first time it is expanded, never before,
//!   never recursively. That laziness is what makes symlink loops and `/proc` safe: nothing ever walks.
//! - Stable keys: the expand set and the cursor are PATHS, never row indices (rows are rebuilt on every
//!   expand / collapse / hidden toggle).
//! - Mount boundaries come from /proc/self/mountinfo, read ONCE - so flagging an "other filesystem" child
//!   costs no stat per entry (a stat storm is exactly the R-3 NAS trap).
//! - Nav is a pure function of (rows, tree) so the keyboard contract is unit-tested without a window.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// One directory entry as the tree shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub path: PathBuf,
    pub name: String,
    /// The entry is a symlink that resolves to a directory. Shown with a `~` suffix; followed only when
    /// the user expands it explicitly.
    pub symlink: bool,
    /// The entry is a mount point: another filesystem starts here. Never auto-descended, never counted.
    pub other_fs: bool,
    /// Dot-directory; hidden unless `show_hidden`.
    pub hidden: bool,
}

/// What one `read_dir` produced for a directory.
#[derive(Clone, Debug)]
pub enum Children {
    Loaded(Vec<Node>),
    Failed(String),
}

/// A row of the flattened, virtualized tree view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    Dir {
        symlink: bool,
        other_fs: bool,
        expanded: bool,
    },
    Unreadable(String),
}

#[derive(Clone, Debug)]
pub struct Row {
    /// Unique widget/cursor key. A directory's key is its path; an "(unreadable)" row's key is the parent
    /// path plus a NUL-separated tag (NUL cannot occur in a path, so it never collides).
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
}

/// The lazy tree.
pub struct Tree {
    pub root: PathBuf,
    /// Mount points (from /proc/self/mountinfo); a child that IS a mount point is `other_fs`.
    pub mounts: HashSet<PathBuf>,
    pub expanded: HashSet<PathBuf>,
    pub children: HashMap<PathBuf, Children>,
    pub show_hidden: bool,
    /// Row key of the cursor (a path for a directory row).
    pub cursor: Option<String>,
}

/// A keyboard intent against the tree. Applied by [`Tree::apply`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    PageUp(usize),
    PageDown(usize),
    Home,
    End,
    /// Right / `l`: expand a collapsed directory, else step to its first child.
    ExpandOrChild,
    /// Left / `h`: collapse an expanded directory, else step to its parent.
    CollapseOrParent,
    /// Toggle expansion of the cursor directory (double-click / caret click).
    Toggle,
}

/// What a nav did, so the UI knows whether to rebuild rows and what to scroll to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavEffect {
    /// The expand set changed: rows must be rebuilt.
    pub dirty: bool,
    /// A directory was read from disk during this call (for timing / DIAG).
    pub loaded: Option<PathBuf>,
}

pub fn key_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn unreadable_key(parent: &Path) -> String {
    format!("{}\u{0}unreadable", parent.to_string_lossy())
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

    /// Read `dir`'s children if they were never read. Returns true when a read happened now.
    pub fn ensure_loaded(&mut self, dir: &Path) -> bool {
        if self.children.contains_key(dir) {
            return false;
        }
        let ch = read_children(dir, &self.mounts);
        self.children.insert(dir.to_path_buf(), ch);
        true
    }

    pub fn is_expanded(&self, dir: &Path) -> bool {
        self.expanded.contains(dir)
    }

    /// Expand `dir` (loading it on first expand). Returns whether a disk read happened.
    pub fn expand(&mut self, dir: &Path) -> bool {
        let read = self.ensure_loaded(dir);
        self.expanded.insert(dir.to_path_buf());
        read
    }

    pub fn collapse(&mut self, dir: &Path) {
        self.expanded.remove(dir);
    }

    /// Expand every ancestor of `target` (root first) so `target`'s row exists, and put the cursor on it.
    /// Depth-N reveal = N synchronous `read_dir`s. Returns how many directories were read.
    pub fn reveal(&mut self, target: &Path) -> usize {
        let mut reads = 0;
        let mut ancestors: Vec<&Path> = target.ancestors().collect();
        ancestors.reverse(); // root first
        for a in ancestors {
            if !a.starts_with(&self.root) {
                continue;
            }
            if a == target {
                break;
            }
            if self.expand(a) {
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

    /// Flatten the expanded part of the tree into rows (root row first). Cheap relative to painting; the
    /// UI calls it only when something changed (`rows_dirty`), not per frame.
    pub fn flatten(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        let root_name = self.root.to_string_lossy().into_owned();
        rows.push(Row {
            key: key_of(&self.root),
            path: self.root.clone(),
            name: root_name,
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
                for n in nodes {
                    if n.hidden && !self.show_hidden {
                        continue;
                    }
                    let expanded = self.expanded.contains(&n.path);
                    rows.push(Row {
                        key: key_of(&n.path),
                        path: n.path.clone(),
                        name: n.name.clone(),
                        depth,
                        kind: RowKind::Dir {
                            symlink: n.symlink,
                            other_fs: n.other_fs,
                            expanded,
                        },
                    });
                    if expanded {
                        self.walk(&n.path, depth + 1, rows);
                    }
                }
            }
            Some(Children::Failed(e)) => rows.push(Row {
                key: unreadable_key(dir),
                path: dir.to_path_buf(),
                name: format!("(unreadable: {e})"),
                depth,
                kind: RowKind::Unreadable(e.clone()),
            }),
            None => {} // expanded but never loaded: cannot happen via expand(); show nothing
        }
    }

    /// Apply one keyboard intent. Pure over `rows` (the current flattened view) + `self`.
    pub fn apply(&mut self, nav: Nav, rows: &[Row]) -> NavEffect {
        let mut eff = NavEffect::default();
        if rows.is_empty() {
            return eff;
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
                    return eff;
                };
                let row = &rows[i];
                if !row.is_dir() {
                    return eff;
                }
                if !row.expanded() {
                    if self.expand(&row.path) {
                        eff.loaded = Some(row.path.clone());
                    }
                    eff.dirty = true;
                } else if i < last && rows[i + 1].depth > row.depth {
                    set(self, i + 1);
                }
            }
            Nav::CollapseOrParent => {
                let Some(i) = cur else {
                    set(self, 0);
                    return eff;
                };
                let row = &rows[i];
                if row.is_dir() && row.expanded() {
                    self.collapse(&row.path);
                    eff.dirty = true;
                } else if row.depth > 0 {
                    let want = row.depth - 1;
                    if let Some(p) = (0..i).rev().find(|&j| rows[j].depth == want) {
                        set(self, p);
                    }
                }
            }
            Nav::Toggle => {
                let Some(i) = cur else {
                    return eff;
                };
                let row = &rows[i];
                if !row.is_dir() {
                    return eff;
                }
                if row.expanded() {
                    self.collapse(&row.path);
                } else if self.expand(&row.path) {
                    eff.loaded = Some(row.path.clone());
                }
                eff.dirty = true;
            }
        }
        eff
    }
}

/// One `read_dir`: directories only (d_type, no stat), symlink-to-dir marked (one stat for the symlink
/// itself), mount points flagged from `mounts`, natural-sorted. Errors become `Children::Failed`.
pub fn read_children(dir: &Path, mounts: &HashSet<PathBuf>) -> Children {
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) => return Children::Failed(short_io_error(&e)),
    };
    let mut nodes = Vec::new();
    for entry in rd.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        let path = entry.path();
        let symlink = ft.is_symlink();
        let is_dir = if symlink {
            std::fs::metadata(&path)
                .map(|m| m.is_dir())
                .unwrap_or(false)
        } else {
            ft.is_dir()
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

/// Image files (by extension) directly in `dir`, natural-sorted. The spike's "content" list.
pub fn list_images(dir: &Path) -> Vec<String> {
    const IMG_EXTS: &[&str] = &[
        "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "svg", "svgz", "heic", "heif",
        "hif", "avif",
    ];
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<String> = rd
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            Path::new(n)
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| IMG_EXTS.contains(&s.to_ascii_lowercase().as_str()))
                .unwrap_or(false)
        })
        .collect();
    v.sort_by(|a, b| natural_cmp(a, b));
    v
}

fn short_io_error(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "permission denied".into(),
        std::io::ErrorKind::NotFound => "not found".into(),
        _ => e.to_string(),
    }
}

/// Mount points from /proc/self/mountinfo (field 5; octal escapes such as `\040` decoded). Empty on any
/// failure - the tree then simply shows no `[fs]` markers.
pub fn mount_points() -> HashSet<PathBuf> {
    let Ok(text) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return HashSet::new();
    };
    text.lines()
        .filter_map(|l| l.split(' ').nth(4))
        .map(|f| PathBuf::from(unescape_mount(f)))
        .collect()
}

fn unescape_mount(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() {
            if let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 4]).unwrap_or("x"), 8)
            {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Natural, case-insensitive ordering: digit runs compare by numeric value (`img2 < img10`), letters
/// ASCII-case-folded (`a < B < c`), raw string as the final tie-break so the order is total.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let (mut i, mut j) = (0, 0);
    while i < ab.len() && j < bb.len() {
        let (ca, cb) = (ab[i], bb[j]);
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let si = i;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let na = trim_zeros(&ab[si..i]);
            let nb = trim_zeros(&bb[sj..j]);
            let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if o != Ordering::Equal {
                return o;
            }
        } else {
            let o = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
            if o != Ordering::Equal {
                return o;
            }
            i += 1;
            j += 1;
        }
    }
    (ab.len() - i).cmp(&(bb.len() - j)).then_with(|| a.cmp(b))
}

fn trim_zeros(d: &[u8]) -> &[u8] {
    let n = d.iter().take_while(|&&c| c == b'0').count();
    if n == d.len() {
        &d[d.len() - 1..]
    } else {
        &d[n..]
    }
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

    /// A fake filesystem: /a, /b (with /b/x, /b/y), /.dot, and /b/y unreadable. No disk IO happens because
    /// every path the tests touch is pre-populated in `children`.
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
    fn natural_sort_orders_numbers_by_value_and_ignores_case() {
        let mut v = vec!["img10", "img2", "IMG3", "img1", "a01", "a1", "b", "A"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["A", "a01", "a1", "b", "img1", "img2", "IMG3", "img10"]);
        assert_eq!(
            natural_cmp("x01", "x1"),
            Ordering::Less,
            "tie-break is total"
        );
        assert_eq!(natural_cmp("abc", "abcd"), Ordering::Less);
        assert_eq!(natural_cmp("0", "00"), Ordering::Less);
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
        assert_ne!(rows[5].key, rows[4].key);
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
        t.apply(Nav::Down, &rows);
        t.apply(Nav::Down, &rows);
        t.apply(Nav::Down, &rows);
        assert_eq!(t.cursor_index(&rows), Some(2), "clamped at the end");
        t.apply(Nav::PageUp(100), &rows);
        assert_eq!(t.cursor_index(&rows), Some(0));
    }

    #[test]
    fn right_expands_then_walks_into_the_first_child() {
        let mut t = fake();
        t.expand(Path::new("/"));
        let mut rows = t.flatten();
        t.cursor = Some(key_of(Path::new("/b")));
        let eff = t.apply(Nav::ExpandOrChild, &rows);
        assert!(eff.dirty, "expanding changes the rows");
        assert_eq!(eff.loaded, None, "already cached: no disk read");
        rows = t.flatten();
        assert_eq!(
            t.cursor_dir(&rows),
            Some(PathBuf::from("/b")),
            "cursor stays put"
        );
        let eff = t.apply(Nav::ExpandOrChild, &rows);
        assert!(!eff.dirty);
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
        let eff = t.apply(Nav::CollapseOrParent, &rows);
        assert!(!eff.dirty, "y is not expanded: move to the parent instead");
        assert_eq!(t.cursor_dir(&rows), Some(PathBuf::from("/b")));
        let eff = t.apply(Nav::CollapseOrParent, &rows);
        assert!(eff.dirty, "b was expanded: collapse it");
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
    }

    #[test]
    fn mount_points_parse_and_unescape() {
        assert_eq!(unescape_mount("/mnt/my\\040nas"), "/mnt/my nas");
        assert_eq!(unescape_mount("/plain"), "/plain");
        let m = mount_points();
        assert!(m.contains(Path::new("/")), "root is always a mount point");
    }

    #[test]
    fn read_children_lists_dirs_only_sorted_and_flags_mounts() {
        let base = std::env::temp_dir().join(format!("blik-tree-spike-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("dir10")).unwrap();
        std::fs::create_dir_all(base.join("dir2")).unwrap();
        std::fs::create_dir_all(base.join(".hidden")).unwrap();
        std::fs::write(base.join("file.jpg"), b"").unwrap();
        let mut mounts = HashSet::new();
        mounts.insert(base.join("dir10"));
        let ch = read_children(&base, &mounts);
        let Children::Loaded(nodes) = ch else {
            panic!("expected a listing")
        };
        let names: Vec<&str> = nodes.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, [".hidden", "dir2", "dir10"]);
        assert!(nodes[2].other_fs);
        assert!(nodes[0].hidden);
        assert!(matches!(
            read_children(&base.join("nope"), &mounts),
            Children::Failed(_)
        ));
        assert_eq!(list_images(&base), ["file.jpg"]);
        let _ = std::fs::remove_dir_all(&base);
    }
}
