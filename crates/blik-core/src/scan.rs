//! Directory scan: collect image files under a directory (one filesystem), sorted by path.

use std::path::{Path, PathBuf};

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
