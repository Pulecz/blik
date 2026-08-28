//! Directory scan: collect image files under a directory (one filesystem), sorted by path.

use std::path::{Path, PathBuf};
use std::str::FromStr;

/// How to order a folder's images before the nav starts. `Name` is the default and needs no per-file stat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    /// By path (byte order) - the default; no stat.
    #[default]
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
            "name" | "path" => Ok(SortKey::Name),
            "mtime" | "modified" | "date" => Ok(SortKey::MTime),
            "size" => Ok(SortKey::Size),
            other => Err(format!("unknown sort '{other}' (name | mtime | size)")),
        }
    }
}

/// Sort `paths` in place by `key`, reversed if `reverse`. `Name` uses path order (no stat); `MTime`/`Size`
/// stat each file once (cached), unreadable entries sorting first. The sort is stable, so ties keep the
/// incoming order (path order, as `scan_dir` returns).
pub fn sort_paths(paths: &mut [PathBuf], key: SortKey, reverse: bool) {
    match key {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_key_parse() {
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
