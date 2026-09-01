//! Directory scan: collect image files under a directory (one filesystem), sorted by path; the sort
//! orders (natural = the default, name, mtime, size) and the natural comparator the folder tree shares.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::str::FromStr;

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
        SortKey::Natural => paths.sort_by(|a, b| {
            let name = |p: &PathBuf| p.file_name().map(|s| s.to_string_lossy().into_owned());
            match (name(a), name(b)) {
                (Some(x), Some(y)) => natural_cmp(&x, &y).then_with(|| a.cmp(b)),
                _ => a.cmp(b),
            }
        }),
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
    "hif", "avif",
];

/// Whether `p` has an image extension (case-insensitive).
pub fn is_image(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMG_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// List image files in `root` - the immediate directory only (non-recursive: `max_depth(1)`), staying on
/// ONE filesystem (per CLAUDE.md - never cross into network mounts), sorted by path for a stable nav order.
/// Unreadable entries are skipped.
pub fn scan_dir(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .same_file_system(true)
        .max_depth(1)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_image(e.path()))
        .map(walkdir::DirEntry::into_path)
        .collect();
    files.sort();
    files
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

#[cfg(test)]
mod tests {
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
        let _ = std::fs::create_dir_all(&dir);
        let big = dir.join("big.png");
        let small = dir.join("small.png");
        std::fs::write(&big, vec![0u8; 100]).unwrap();
        std::fs::write(&small, vec![0u8; 10]).unwrap();
        let mut v = vec![big.clone(), small.clone()];
        sort_paths(&mut v, SortKey::Size, false);
        assert_eq!(v, vec![small.clone(), big.clone()], "ascending by size");
        sort_paths(&mut v, SortKey::Size, true);
        assert_eq!(v, vec![big, small], "reversed = descending");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
