//! Directory scan: collect image files under a directory (one filesystem), sorted by path; the sort
//! orders (natural = the default, name, mtime, size) and the natural comparator the folder tree shares.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// How to order a folder's images before the nav starts. `Natural` is the default (v0.5; DESIGN sec 5
/// "natural sort as a named default mode") and, like `Name`, needs no per-file stat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    /// By file name, numeric-aware and case-insensitive (`img2` before `img10`) - the default; no stat.
    #[default]
    Natural,
    /// By path (plain byte order: `img10` before `img2`, `B` before `a`); no stat.
    Name,
    /// By last-modified time. STATS every file - avoid on huge / network dirs (the R-3 stat-storm lesson).
    MTime,
    /// By file size in bytes. STATS every file.
    Size,
}

impl FromStr for SortKey {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "natural" => Ok(SortKey::Natural),
            "name" | "path" => Ok(SortKey::Name),
            "mtime" | "modified" | "date" => Ok(SortKey::MTime),
            "size" => Ok(SortKey::Size),
            other => Err(format!(
                "unknown sort '{other}' (natural | name | mtime | size)"
            )),
        }
    }
}

/// Sort `paths` in place by `key`, reversed if `reverse`. `Natural` compares FILE NAMES with
/// [`natural_cmp`] (a scanned folder shares one parent, so the name is the whole difference; an explicit
/// multi-folder list falls back to the full path as the tie-break); `Name` uses path order; neither
/// stats. `MTime`/`Size` stat each file once (cached), unreadable entries sorting first. The sort is
/// stable, so ties keep the incoming order (path order, as `scan_dir` returns).
pub fn sort_paths(paths: &mut [PathBuf], key: SortKey, reverse: bool) {
    match key {
        SortKey::Natural => paths.sort_by(|a, b| natural_path_cmp(a, b)),
        SortKey::Name => paths.sort(),
        SortKey::MTime => {
            paths.sort_by_cached_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        }
        SortKey::Size => paths.sort_by_cached_key(|p| std::fs::metadata(p).map(|m| m.len()).ok()),
    }
    if reverse {
        paths.reverse();
    }
}

/// Extensions the v0.1 scan treats as images - what the `image`-crate backend decodes. HEIF/AVIF/SVG land
/// with S3-lite (v0.1.x), extending this list alongside their decoder backends.
pub const IMG_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "svg", "svgz", "heic", "heif",
    "hif", "avif", "jxl",
];

/// Whether `p` has an image extension (case-insensitive).
pub fn is_image(p: &Path) -> bool {
    has_ext(p, IMG_EXTS)
}

/// Extensions a list takes as videos when the viewer plays them through libmpv (T-116, D-180); the
/// second line is the older containers mpv's desktop file claims, plus DVD's VOB (T-155, D-208), and
/// mpv's EDL, ranges of other videos played as one (T-157, D-211; checked by `edl::check` first).
pub const VIDEO_EXTS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "wmv", "flv", "mpg", "mpeg", "ts", "mts", "m2ts",
    "3gp", "ogv", "rm", "rmvb", "asf", "divx", "vob", "ogm", "dv", "mxf", "edl",
];

/// Whether `p` has a video extension (case-insensitive).
pub fn is_video(p: &Path) -> bool {
    has_ext(p, VIDEO_EXTS)
}

fn has_ext(p: &Path, exts: &[&str]) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| exts.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Whether scans list videos too: the GUI turns it on at start when it can play them (the `video`
/// build feature, `[plugins] video`); the CLI's batch commands never do, so they stay pictures only.
static LIST_VIDEOS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Let every later scan list videos beside the pictures (the GUI, once, at start).
pub fn set_list_videos(on: bool) {
    LIST_VIDEOS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether scans list comic books too (T-182, D-237): the GUI turns it on at start in a build with
/// `comics`; the CLI's batch commands never do, so they never meet a book.
static LIST_BOOKS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Let every later scan list comic books beside the pictures (the GUI, once, at start).
pub fn set_list_books(on: bool) {
    LIST_BOOKS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether scans list camera RAWs that have no same-named picture (T-053, D-286): the GUI turns it
/// on at start; the CLI's batch commands never do, so their folders stay what they were.
static LIST_RAWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Let every later scan list a RAW without a same-named picture (the GUI, once, at start).
pub fn set_list_raws(on: bool) {
    LIST_RAWS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether a scan lists `p`: a picture, a video once [`set_list_videos`] is on, a comic book once
/// [`set_list_books`] is on, a camera RAW once [`set_list_raws`] is on (a RAW beside a same-named
/// picture is then dropped by [`drop_paired_raws`]: it stays that picture's companion, D-056).
pub fn is_listed(p: &Path) -> bool {
    // what macOS keeps of a file on a card that has no place for it: `._a.jpg` beside `a.jpg`
    let beside = |n: &std::ffi::OsStr| n.as_encoded_bytes().starts_with(b"._");
    if cfg!(target_os = "macos") && p.file_name().is_some_and(beside) {
        return false;
    }
    is_image(p)
        || (LIST_VIDEOS.load(std::sync::atomic::Ordering::Relaxed) && is_video(p))
        || (LIST_BOOKS.load(std::sync::atomic::Ordering::Relaxed)
            && crate::archive::is_book_name(p))
        || (LIST_RAWS.load(std::sync::atomic::Ordering::Relaxed) && crate::raw::is_raw_path(p))
}

/// Drop from a scan's `files` each RAW whose folder holds a listed file of the same stem that is
/// no RAW (the RAW+JPEG pair shows once, by its JPEG, the RAW its companion, D-056), and each RAW
/// after the first of one stem (`a.cr2` beside `a.dng`: the second travels with the first as its
/// companion). Without this a cull of one item would pull another item off the disk.
pub fn drop_paired_raws(files: &mut Vec<PathBuf>) {
    let key = |p: &Path| {
        (
            p.parent().map(Path::to_path_buf),
            p.file_stem().map(|s| s.to_os_string()),
        )
    };
    let pictures: std::collections::HashSet<_> = files
        .iter()
        .filter(|p| !crate::raw::is_raw_path(p))
        .map(|p| key(p))
        .collect();
    let mut raws_seen = std::collections::HashSet::new();
    files.retain(|p| {
        if !crate::raw::is_raw_path(p) {
            return true;
        }
        let k = key(p);
        !pictures.contains(&k) && raws_seen.insert(k)
    });
}

/// List image files in `root` - the immediate directory only (non-recursive), staying on ONE filesystem
/// (per CLAUDE.md - never cross into network mounts), in natural order. Unreadable entries are skipped.
pub fn scan_dir(root: &Path) -> Vec<PathBuf> {
    scan_dir_with(root, false)
}

/// List image files in `root`; with `recursive` (v0.5.1: `-r` / `[view] recursive` / the tree's
/// shift+Enter) every subfolder too, dot-directories PRUNED (`.git`, `.cache`, `.thumbnails` are never
/// walked), always on ONE filesystem. Natural order by path: a folder's own images first, then each
/// subfolder in turn ([`natural_path_cmp`]). Unreadable entries are skipped. Synchronous: readdir-fast
/// (153k entries in 1-2 s measured), but a huge subtree does block the caller.
pub fn scan_dir_with(root: &Path, recursive: bool) -> Vec<PathBuf> {
    let files = image_walk(root, recursive, &GO_ON).collect();
    in_order(files)
}

/// [`scan_dir_with`] for a worker (T-626): `None` once `root` holds more than `limit` images (H-63, D-148: File > Open
/// folder's guard; 0 = no limit), at the first one past it, and at the next entry of any kind once `stop` is set.
pub fn scan_dir_within(
    root: &Path,
    recursive: bool,
    limit: usize,
    stop: &AtomicBool,
) -> Option<Vec<PathBuf>> {
    let most = if limit == 0 { usize::MAX } else { limit };
    let walk = image_walk(root, recursive, stop);
    let files: Vec<PathBuf> = walk.take(most.saturating_add(1)).collect();
    (files.len() <= most && !stop.load(Relaxed)).then(|| in_order(files))
}

fn in_order(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    files.sort_by(|a, b| natural_path_cmp(a, b));
    drop_paired_raws(&mut files);
    files
}

/// Never set: the walk of a scan nobody stops.
static GO_ON: AtomicBool = AtomicBool::new(false);

/// The images under `root`, unsorted, until `stop`: one filesystem, dot-directories below the root pruned.
fn image_walk<'a>(
    root: &Path,
    recursive: bool,
    stop: &'a AtomicBool,
) -> impl Iterator<Item = PathBuf> + 'a {
    let mut walk = walkdir::WalkDir::new(root).same_file_system(true);
    if !recursive {
        walk = walk.max_depth(1);
    }
    walk.into_iter()
        .filter_entry(|e| {
            // prune dot-directories below the root (the root itself may be `.` or a dot-dir by name)
            e.depth() == 0
                || !e.file_type().is_dir()
                || !e.file_name().to_string_lossy().starts_with('.')
        })
        .take_while(|_| !stop.load(Relaxed))
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_listed(e.path()))
        .map(walkdir::DirEntry::into_path)
}

/// Natural order over PATHS: parents compared component by component with [`natural_cmp`]; a parent that
/// is a prefix of the other sorts first (a folder's own images come before its subfolders' images);
/// equal parents fall back to the natural order of the file names. Flat folders sort exactly as by name.
pub fn natural_path_cmp(a: &Path, b: &Path) -> Ordering {
    let name = |p: &Path| {
        p.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let parent = |p: &Path| -> Vec<String> {
        p.parent()
            .map(|d| {
                d.components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    };
    let (pa, pb) = (parent(a), parent(b));
    for (x, y) in pa.iter().zip(pb.iter()) {
        let o = natural_cmp(x, y);
        if o != Ordering::Equal {
            return o;
        }
    }
    pa.len()
        .cmp(&pb.len())
        .then_with(|| natural_cmp(&name(a), &name(b)))
        .then_with(|| a.cmp(b))
}

/// Natural, case-insensitive ordering: a run of ASCII digits compares by numeric value (`img2` < `img10`,
/// leading zeros ignored), every other byte by its ASCII-folded value (`a` < `B` < `c`), and the raw
/// strings break the remaining ties (`x01` vs `x1`), so the order is TOTAL - a sort never sees two
/// distinct names as equal. Non-ASCII bytes compare as bytes (no locale collation: blik's scan is a plain
/// in-memory comparator, RESEARCH_Loupe.md). Shared by the playlist sort and the folder tree.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < ab.len() && j < bb.len() {
        let (ca, cb) = (ab[i], bb[j]);
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let start_a = i;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            let start_b = j;
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let na = strip_leading_zeros(&ab[start_a..i]);
            let nb = strip_leading_zeros(&bb[start_b..j]);
            // Same length = same magnitude, then the digits themselves decide.
            let by_value = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if by_value != Ordering::Equal {
                return by_value;
            }
        } else {
            let folded = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
            if folded != Ordering::Equal {
                return folded;
            }
            i += 1;
            j += 1;
        }
    }
    // The shorter remainder sorts first; identical-under-folding names fall back to the raw bytes.
    (ab.len() - i).cmp(&(bb.len() - j)).then_with(|| a.cmp(b))
}

/// A digit run without its leading zeros; an all-zero run keeps one zero so it still has a value.
fn strip_leading_zeros(digits: &[u8]) -> &[u8] {
    let zeros = digits.iter().take_while(|&&c| c == b'0').count();
    if zeros == digits.len() {
        &digits[digits.len() - 1..]
    } else {
        &digits[zeros..]
    }
}

/// An image set file (T-022's `SET.toml` shape: `files = [...]`, names relative to the file's folder;
/// T-065, D-133): its pictures in the listed order. `None` when `path` is not a `.toml` file; an error
/// when it is one without a readable `files` list, or when a name leads out of the set's own folder (D-467).
/// Listed files that are missing are kept: the viewer says so on the canvas, as for any unreadable file.
pub fn image_set(path: &Path) -> Option<Result<Vec<PathBuf>, String>> {
    let is_toml = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("toml"));
    if !is_toml || !path.is_file() {
        return None;
    }
    let read = || -> Result<Vec<PathBuf>, String> {
        let text = crate::os::read_text(path).map_err(|e| e.to_string())?;
        let table: toml::Table = toml::from_str(&text).map_err(|e| e.to_string())?;
        let files = table
            .get("files")
            .and_then(|v| v.as_array())
            .ok_or("no `files = [...]` list")?;
        let dir = path.parent().unwrap_or(Path::new("."));
        let names: Vec<&str> = files.iter().filter_map(|v| v.as_str()).collect();
        let out = below(dir, &names)?;
        if out.is_empty() {
            return Err("its `files` list is empty".to_string());
        }
        Ok(out)
    };
    Some(read().map_err(|e| format!("image set {}: {e}", path.display())))
}

/// The files `names` of the folder `dir` and below. A set comes with a stranger's folder: a name that leads out of it, by
/// its words or through a link, is an error.
fn below(dir: &Path, names: &[&str]) -> Result<Vec<PathBuf>, String> {
    use std::path::Component;
    let mut links: std::collections::HashMap<&Path, bool> = std::collections::HashMap::new();
    let mut whole = None;
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let outside = || {
            let name = crate::units::value(name);
            format!("it names a file outside its folder: {name}")
        };
        let rel = Path::new(*name);
        let plain = |c| matches!(c, Component::Normal(_) | Component::CurDir);
        if !rel.components().all(plain) || crate::os::elsewhere(rel.as_os_str(), dir) {
            return Err(outside());
        }
        let path = dir.join(rel);
        let above = rel.parent().unwrap_or(Path::new(""));
        let folder_links = above.ancestors().any(|a| {
            !a.as_os_str().is_empty() && *links.entry(a).or_insert_with(|| dir.join(a).is_symlink())
        });
        if folder_links || path.is_symlink() {
            let dir = if dir.as_os_str().is_empty() {
                Path::new(".")
            } else {
                dir
            };
            let whole = whole.get_or_insert_with(|| dir.canonicalize().ok());
            let real = path.canonicalize().ok();
            if !real
                .zip(whole.as_ref())
                .is_some_and(|(p, dir)| p.starts_with(dir))
            {
                return Err(outside());
            }
        }
        out.push(path);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_raw_shows_alone_and_stays_a_pictures_companion_beside_one() {
        use std::path::PathBuf;
        let mut files: Vec<PathBuf> = [
            "d/a.CR2",
            "d/a.jpg",
            "d/b.NEF",
            "d/c.cr2",
            "d/c.dng",
            "e/a.CR2",
            "d/b.xmp.txt",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        super::drop_paired_raws(&mut files);
        let names: Vec<_> = files
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        // a.CR2 beside a.jpg goes (its companion); b.NEF alone stays; of c.cr2 / c.dng only the
        // first; e/a.CR2 is another folder's, alone there
        assert_eq!(
            names,
            ["d/a.jpg", "d/b.NEF", "d/c.cr2", "e/a.CR2", "d/b.xmp.txt"]
        );
    }

    #[test]
    fn videos_are_listed_only_once_the_gui_turns_them_on() {
        use std::path::Path;
        assert!(super::is_video(Path::new("a/clip.MKV")));
        assert!(super::is_video(Path::new("clip.mp4")));
        assert!(!super::is_video(Path::new("photo.jpg")));
        // T-155: RealMedia and the other older containers mpv plays
        for name in [
            "a.rmvb", "a.RM", "a.asf", "a.divx", "a.vob", "a.ogm", "a.dv", "a.mxf",
        ] {
            assert!(super::is_video(Path::new(name)), "{name}");
        }
        assert!(!super::is_image(Path::new("clip.webm")));
        // the CLI's default: pictures only
        assert!(!super::is_listed(Path::new("clip.mp4")));
        assert!(super::is_listed(Path::new("photo.jpg")));
        super::set_list_videos(true);
        let on = super::is_listed(Path::new("clip.mp4"));
        super::set_list_videos(false);
        assert!(on);
        assert!(!super::is_listed(Path::new("clip.mp4")));
    }

    #[test]
    fn books_are_listed_only_once_the_gui_says_so() {
        // the CLI's default: no books (the batch tools never meet one)
        assert!(!super::is_listed(Path::new("vol1.cbz")));
        super::set_list_books(true);
        let on = super::is_listed(Path::new("vol1.cbz")) && super::is_listed(Path::new("v.CBR"));
        super::set_list_books(false);
        assert!(on);
        assert!(!super::is_listed(Path::new("vol1.cbz")));
    }

    #[test]
    fn an_image_set_lists_its_files_relative_to_itself() {
        let d = std::env::temp_dir().join(format!("blik-set-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let set = d.join("SET.toml");
        std::fs::write(
            &set,
            "first = \"b.jpg\"\nfiles = [\"b.jpg\", \"sub/a.png\"]\n",
        )
        .unwrap();
        let got = super::image_set(&set).unwrap().unwrap();
        assert_eq!(got, vec![d.join("b.jpg"), d.join("sub/a.png")]);
        std::fs::write(&set, "files = []\n").unwrap();
        assert!(super::image_set(&set).unwrap().is_err());
        std::fs::write(&set, "count = 3\n").unwrap();
        assert!(super::image_set(&set)
            .unwrap()
            .unwrap_err()
            .contains("files"));
        assert!(super::image_set(&d.join("a.jpg")).is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// auditer f09a7208, fe1b31cc, 7bb096a7: a set in a stranger's folder listed any file of the computer.
    #[cfg(unix)]
    #[test]
    fn an_image_set_stays_in_its_folder() {
        let d = crate::testutil::Scratch::new("scan-t", "set");
        for dir in ["set/sub", "out"] {
            std::fs::create_dir_all(d.join(dir)).unwrap();
        }
        for f in ["set/a.jpg", "set/sub/b.jpg", "out/c.jpg"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let link = |to: &str, name: &str| {
            std::os::unix::fs::symlink(d.join(to), d.join(name)).unwrap();
        };
        link("out", "set/way");
        link("out/c.jpg", "set/c.jpg");
        link("set/a.jpg", "set/same.jpg");
        link("set", "set2");
        let ask = |set: &str, name: &str| {
            let toml = d.join(set).join("S.toml");
            std::fs::write(&toml, format!("files = [\"a.jpg\", {name:?}]\n")).unwrap();
            image_set(&toml).unwrap()
        };
        for name in ["same.jpg", "sub/b.jpg", "./gone.jpg"] {
            assert_eq!(ask("set", name).unwrap()[1], d.join("set").join(name));
            assert!(
                ask("set2", name).is_ok(),
                "the set's own folder may be a link"
            );
        }
        let whole = d.join("out/c.jpg");
        for name in [
            "../out/c.jpg",
            "sub/../../out/c.jpg",
            "way/c.jpg",
            "c.jpg",
            whole.to_str().unwrap(),
        ] {
            let said = ask("set", name).unwrap_err();
            assert!(said.contains("outside its folder"), "{name}: {said}");
        }
    }

    use super::*;

    #[test]
    fn natural_cmp_orders_numbers_by_value_and_folds_case() {
        let mut v = vec!["img10", "img2", "IMG3", "img1", "a01", "a1", "b", "A"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["A", "a01", "a1", "b", "img1", "img2", "IMG3", "img10"]);
        assert_eq!(
            natural_cmp("x01", "x1"),
            Ordering::Less,
            "the tie-break is total"
        );
        assert_eq!(natural_cmp("abc", "abcd"), Ordering::Less);
        assert_eq!(natural_cmp("0", "00"), Ordering::Less);
        assert_eq!(natural_cmp("a", "a"), Ordering::Equal);
        assert_eq!(
            natural_cmp("DSC_0100.jpg", "DSC_0099.jpg"),
            Ordering::Greater
        );
    }

    #[test]
    fn sort_paths_natural_is_the_default_and_uses_file_names() {
        assert_eq!(SortKey::default(), SortKey::Natural);
        let mut v = vec![
            PathBuf::from("/d/img10.png"),
            PathBuf::from("/d/img2.png"),
            PathBuf::from("/d/Img1.png"),
        ];
        sort_paths(&mut v, SortKey::default(), false);
        assert_eq!(
            v,
            vec![
                PathBuf::from("/d/Img1.png"),
                PathBuf::from("/d/img2.png"),
                PathBuf::from("/d/img10.png")
            ]
        );
        sort_paths(&mut v, SortKey::Name, false);
        assert_eq!(
            v[0],
            PathBuf::from("/d/Img1.png"),
            "byte order: uppercase first"
        );
        assert_eq!(
            v[1],
            PathBuf::from("/d/img10.png"),
            "byte order: img10 before img2"
        );
    }

    #[test]
    fn scan_recursive_prunes_dot_dirs_and_orders_folder_files_first() {
        let dir = std::env::temp_dir().join(format!("blik_scan_rec_{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        for d in ["b", "a/sub10", "a/sub2", ".git"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in [
            "img10.jpg",
            "img2.jpg",
            "notes.txt",
            "a/z.png",
            "a/sub10/x.png",
            "a/sub2/y.png",
            "b/w.gif",
            ".git/logo.png",
        ] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let flat = scan_dir(&dir);
        assert_eq!(flat, vec![dir.join("img2.jpg"), dir.join("img10.jpg")]);
        let deep: Vec<String> = scan_dir_with(&dir, true)
            .iter()
            .map(|p| p.strip_prefix(&dir).unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            deep,
            [
                "img2.jpg",
                "img10.jpg",
                "a/z.png",
                "a/sub2/y.png",
                "a/sub10/x.png",
                "b/w.gif"
            ],
            "own files first, subfolders natural, .git pruned"
        );
        // H-63's guard counts the same walk: 6 images deep (the .git one pruned), 2 flat.
        let stop = AtomicBool::new(false);
        let within = |deep, limit| scan_dir_within(&dir, deep, limit, &stop);
        assert!(within(true, 5).is_none() && within(false, 1).is_none());
        assert_eq!(within(false, 2), Some(flat));
        for limit in [0, 6] {
            assert_eq!(within(true, limit), Some(scan_dir_with(&dir, true)));
        }
        stop.store(true, Relaxed);
        assert_eq!(within(true, 0), None, "stopped");
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn sort_key_parse() {
        assert_eq!("natural".parse::<SortKey>().unwrap(), SortKey::Natural);
        assert_eq!("name".parse::<SortKey>().unwrap(), SortKey::Name);
        assert_eq!("MTime".parse::<SortKey>().unwrap(), SortKey::MTime);
        assert_eq!("size".parse::<SortKey>().unwrap(), SortKey::Size);
        assert!("bogus".parse::<SortKey>().is_err());
    }

    #[test]
    fn sort_paths_name_and_reverse() {
        let mut v = vec![
            PathBuf::from("b.png"),
            PathBuf::from("a.png"),
            PathBuf::from("c.png"),
        ];
        sort_paths(&mut v, SortKey::Name, false);
        assert_eq!(v[0], PathBuf::from("a.png"));
        assert_eq!(v[2], PathBuf::from("c.png"));
        sort_paths(&mut v, SortKey::Name, true);
        assert_eq!(v[0], PathBuf::from("c.png"));
        assert_eq!(v[2], PathBuf::from("a.png"));
    }

    #[test]
    fn sort_paths_by_size_stats_files() {
        let dir = std::env::temp_dir().join(format!("blik_sort_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.png");
        let small = dir.join("small.png");
        std::fs::write(&big, vec![0u8; 100]).unwrap();
        std::fs::write(&small, vec![0u8; 10]).unwrap();
        let mut v = vec![big.clone(), small.clone()];
        sort_paths(&mut v, SortKey::Size, false);
        assert_eq!(v, vec![small.clone(), big.clone()], "ascending by size");
        sort_paths(&mut v, SortKey::Size, true);
        assert_eq!(v, vec![big, small], "reversed = descending");
        crate::testutil::remove_tree(&dir);
    }
}
