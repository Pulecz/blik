//! Destructive file operations for cull (DESIGN.md section 5 + R-8). Toolkit-agnostic primitives; the app
//! layer pairs these with the `Playlist` for auto-advance + single-level undo.
//!
//! Safety model (R-8): Delete = XDG TRASH (recoverable) via the `trash` crate; permanent delete is a
//! separate, explicit call. Move handles the two cases DESIGN originally omitted - a name COLLISION in the
//! target (rename to ` (n)`) and a CROSS-FILESYSTEM move (rename returns EXDEV -> copy then delete). All
//! native ops; no shell. Validated in spikes/cull (this is a fresh rewrite, not promoted spike code).
//!
//! Invariants (v0.4.1, each earned by an audit finding):
//! - NOTHING here ever overwrites an existing file. A move/copy INTO a bin renames on collision; a move BACK
//!   (undo) REFUSES an occupied original instead (a renamed restore would desync the list's path).
//! - "Occupied" means anything at the path, including a DANGLING symlink (`Path::exists` says false for
//!   those, and a rename would clobber the link).
//! - A failed cross-filesystem copy leaves NO partial file in the bin.
//! - A move never dereferences a symlink: same-device `rename` moves the link itself; across filesystems it
//!   is refused (copying would silently turn the link into a full file). A COPY always follows the link (a
//!   copy of the image into a bin is what was asked for).

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Whether anything sits at `path`: a file, a directory, or a symlink - even a dangling one. (`Path::exists`
/// follows links and reports a dangling one as absent, which would let a rename clobber it.)
pub fn occupied(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// Send `path` to the XDG trash (recoverable).
pub fn trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("trash {}: {e}", path.display()))
}

/// Restore the most-recently-trashed item whose original path is `original` (undo of [`trash`]).
///
/// Note: this scans the whole trash (`os_limited::list`), which is O(trash size). A caller that trashes and
/// may undo should prefer to keep the specific trash handle; this path-match restore is the simple form.
pub fn untrash(original: &Path) -> Result<(), String> {
    let items = trash::os_limited::list().map_err(|e| format!("trash list: {e}"))?;
    let mut matches: Vec<trash::TrashItem> = items
        .into_iter()
        .filter(|it| it.original_path() == original)
        .collect();
    matches.sort_by_key(|it| it.time_deleted);
    match matches.pop() {
        Some(it) => trash::os_limited::restore_all([it]).map_err(|e| format!("restore: {e}")),
        None => Err(format!("not found in trash: {}", original.display())),
    }
}

/// The trash folders (home trash + mounted drives' `.Trash-<uid>`), asked of the crate once and then
/// cached: the crate's scan visits every mount point and costs 5-30 ms a call here (2026-10-07) - twice
/// per file it would make a 50-image Delete take seconds. A trash that appears later (the first delete
/// on a new drive creates one) is found by the rescan in [`trash_with_id`].
fn trash_folders_cached(rescan: bool) -> Vec<PathBuf> {
    static CACHE: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if rescan || cache.is_none() {
        *cache = trash::os_limited::trash_folders()
            .ok()
            .map(|f| f.into_iter().collect());
    }
    cache.clone().unwrap_or_default()
}

/// The `.trashinfo` files in `folders` whose name could belong to `name` (`name.trashinfo`,
/// `name.2.trashinfo`, ...). One readdir per trash folder, no file read - listing the whole trash
/// through the crate (what [`untrash`] does) costs 0.7-2 s on a desktop (1,700 items across the
/// mounts' trashes, measured 2026-10-06); this costs milliseconds.
fn info_files_named(
    folders: &[PathBuf],
    name: &std::ffi::OsStr,
) -> std::collections::HashSet<PathBuf> {
    let prefix = name.to_string_lossy().into_owned();
    let mut out = std::collections::HashSet::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder.join("info")) else {
            continue;
        };
        for e in entries.flatten() {
            let n = e.file_name();
            let n = n.to_string_lossy();
            if n.starts_with(&prefix) && n.ends_with(".trashinfo") {
                out.insert(e.path());
            }
        }
    }
    out
}

/// [`trash`] that also says WHICH trash item `path` became - its `.trashinfo` path, the id
/// [`restore_trashed`] takes - so undo never has to list the trash. The crate's delete does not
/// return it, and older items may share the name, so the id is the info file that was not there
/// before. `Ok(None)`: trashed, but the item could not be told apart (undo then falls back to
/// [`untrash`]). `Err`: nothing was trashed.
pub fn trash_with_id(path: &Path) -> Result<Option<String>, String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("trash {}: no file name", path.display()))?;
    let folders = trash_folders_cached(false);
    let before = info_files_named(&folders, name);
    trash(path)?;
    let mut after = info_files_named(&folders, name);
    if after.difference(&before).next().is_none() {
        // Not in a known trash: the delete may have created one on a new drive. Look again.
        after = info_files_named(&trash_folders_cached(true), name);
    }
    let mut new = after.difference(&before);
    Ok(match (new.next(), new.next()) {
        (Some(id), None) => id.to_str().map(str::to_string),
        _ => None,
    })
}

/// Restore the trash item `id` (a `.trashinfo` path from [`trash_with_id`]) to `original`, without
/// listing the trash. Refuses an occupied original (the crate's RestoreCollision).
pub fn restore_trashed(id: &str, original: &Path) -> Result<(), String> {
    if !Path::new(id).exists() {
        return Err(format!("not in the trash any more: {}", original.display()));
    }
    let item = trash::TrashItem {
        id: id.into(),
        name: original.file_name().unwrap_or_default().to_os_string(),
        original_parent: original.parent().unwrap_or(Path::new("/")).to_path_buf(),
        time_deleted: 0,
    };
    trash::os_limited::restore_all([item]).map_err(|e| format!("restore: {e}"))
}

/// Permanently delete `path` (NOT recoverable - the only such op; gated behind Shift+Delete in the keymap).
pub fn permanent_delete(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| format!("delete {}: {e}", path.display()))
}

/// A destination in `dir` for a file named `name` that does not collide: `foo.png`, else `foo (1).png`,
/// `foo (2).png`, ...
pub fn unique_dest(dir: &Path, name: &OsStr) -> PathBuf {
    let dest = dir.join(name);
    if !occupied(&dest) {
        return dest;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = p.extension().and_then(|s| s.to_str());
    for n in 1.. {
        let cand = match ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let dest = dir.join(cand);
        if !occupied(&dest) {
            return dest;
        }
    }
    unreachable!("the collision counter is unbounded")
}

/// Copy `from` to the not-yet-occupied `dest`. If the copy fails part-way (ENOSPC, EIO, a network drop) the
/// partial `dest` is removed, so a truncated image never lingers in a bin under a plausible name. Every
/// caller established `dest` was unoccupied first, so the only file this can remove is the partial one it
/// made itself.
fn copy_no_partial(from: &Path, dest: &Path) -> Result<(), String> {
    match std::fs::copy(from, dest) {
        Ok(_) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(dest);
            Err(format!(
                "copy {} -> {}: {e}",
                from.display(),
                dest.display()
            ))
        }
    }
}

/// The cross-filesystem move (`rename` returned EXDEV): copy, then remove the source. A symlink source is
/// REFUSED rather than silently dereferenced (a same-device rename moves the link; copying would turn it
/// into a full file and lose the link). A failed copy leaves nothing at `dest`; a failed source removal
/// KEEPS `dest` (a duplicate is recoverable, a deletion is not) and reports the error.
fn copy_then_remove(from: &Path, dest: &Path) -> Result<(), String> {
    let is_link = from
        .symlink_metadata()
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false);
    if is_link {
        return Err(format!(
            "move {}: a symlink cannot be moved across filesystems",
            from.display()
        ));
    }
    copy_no_partial(from, dest)?;
    std::fs::remove_file(from).map_err(|e| format!("rm after copy {}: {e}", from.display()))
}

/// Move `from` into directory `dir`, returning the final destination path. Renames on name collision; on a
/// cross-filesystem move (rename returns EXDEV) falls back to copy + delete (see [`copy_then_remove`]).
pub fn move_into(from: &Path, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let name = from
        .file_name()
        .ok_or_else(|| format!("no file name: {}", from.display()))?;
    let dest = unique_dest(dir, name);
    match std::fs::rename(from, &dest) {
        Ok(()) => Ok(dest),
        // EXDEV (18 on Linux): rename cannot cross filesystems -> copy then remove the source.
        Err(e) if e.raw_os_error() == Some(EXDEV) => {
            copy_then_remove(from, &dest)?;
            Ok(dest)
        }
        Err(e) => Err(format!(
            "move {} -> {}: {e}",
            from.display(),
            dest.display()
        )),
    }
}

/// Copy `from` into directory `dir`, returning the final destination path. Renames on name collision; a
/// failed copy leaves no partial file. Unlike [`move_into`] the source is LEFT in place - cull "copy" tags
/// an image into a bin without removing it from the inbox. Undo of a copy is deleting the made copy (see
/// [`permanent_delete`]).
pub fn copy_into(from: &Path, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let name = from
        .file_name()
        .ok_or_else(|| format!("no file name: {}", from.display()))?;
    let dest = unique_dest(dir, name);
    copy_no_partial(from, &dest)?;
    Ok(dest)
}

/// Copy `from` beside itself as `<stem> (edit).<ext>` (then `<stem> (edit) (1).<ext>`, ...) for an
/// external editor that must not touch the original (T-021, `[open_with]` entries with `copy =
/// true`). Never replaces a file (D-019); a failed copy leaves no partial file.
pub fn copy_for_edit(from: &Path) -> Result<PathBuf, String> {
    let dir = from
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = from
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("no file name: {}", from.display()))?;
    let name = match from.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{stem} (edit).{ext}"),
        None => format!("{stem} (edit)"),
    };
    let dest = unique_dest(dir, OsStr::new(&name));
    copy_no_partial(from, &dest)?;
    Ok(dest)
}

/// Move `from` back to the exact path `to` (undo of a move). REFUSES if anything now occupies `to`: an undo
/// must never overwrite a file that appeared meanwhile (the trash crate's restore refuses the same way), and
/// a renamed restore would desync the list, whose item still names the original path. The caller keeps the
/// entry retryable: move the occupant away and undo again. (Check-then-rename leaves a tiny race window;
/// `renameat2(RENAME_NOREPLACE)` would close it at the cost of a libc dependency and per-filesystem support -
/// accepted for a single-user desktop tool.)
pub fn move_back(from: &Path, to: &Path) -> Result<(), String> {
    if occupied(to) {
        return Err(format!(
            "move back -> {}: destination exists (move it away, then undo again)",
            to.display()
        ));
    }
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(EXDEV) => copy_then_remove(from, to),
        Err(e) => Err(format!("move back -> {}: {e}", to.display())),
    }
}

/// Rename `from` to the exact path `to`, NEVER replacing anything at `to` (the organize commands,
/// D-074). On one filesystem a hard link + unlink makes "create only if absent" atomic - no window in
/// which a file appearing at `to` could be clobbered. Filesystems without hard links (FAT / exFAT camera
/// cards) fall back to check-then-rename, the same small race [`move_back`] accepts. Across filesystems:
/// copy (create-new) + remove, as a cross-device move. `to`'s folder must exist.
pub fn rename_noclobber(from: &Path, to: &Path) -> Result<(), String> {
    match std::fs::hard_link(from, to) {
        Ok(()) => {
            if let Err(e) = std::fs::remove_file(from) {
                // Two names for one file now: take the new one back, so the source stays as it was.
                let _ = std::fs::remove_file(to);
                return Err(format!("rename {}: {e}", from.display()));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(format!(
            "{}: the name is taken - nothing replaced",
            to.display()
        )),
        Err(e) if e.raw_os_error() == Some(EXDEV) => {
            let is_link = from
                .symlink_metadata()
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            if is_link {
                return Err(format!(
                    "move {}: a symlink cannot be moved across filesystems",
                    from.display()
                ));
            }
            let mut src =
                std::fs::File::open(from).map_err(|e| format!("open {}: {e}", from.display()))?;
            let mut dst = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(to)
                .map_err(|e| format!("create {}: {e}", to.display()))?;
            if let Err(e) = std::io::copy(&mut src, &mut dst).and_then(|_| dst.sync_all()) {
                drop(dst);
                let _ = std::fs::remove_file(to);
                return Err(format!("copy {} -> {}: {e}", from.display(), to.display()));
            }
            if let Ok(meta) = std::fs::metadata(from) {
                let mtime = filetime::FileTime::from_last_modification_time(&meta);
                let _ = filetime::set_file_mtime(to, mtime);
            }
            std::fs::remove_file(from).map_err(|e| format!("rm after copy {}: {e}", from.display()))
        }
        Err(_) => {
            // No hard links here (FAT / exFAT): check, then rename.
            if occupied(to) {
                return Err(format!(
                    "{}: the name is taken - nothing replaced",
                    to.display()
                ));
            }
            std::fs::rename(from, to).map_err(|e| format!("rename {}: {e}", from.display()))
        }
    }
}

/// Extensions of the files that TRAVEL with an image on move / copy / trash / undo (DESIGN sec 5
/// "COMPANION files", v0.5): sidecars and the RAW half of a RAW+JPEG pair. None of these is in
/// `scan::IMG_EXTS`, so a companion can never itself be a playlist item - moving one image never pulls
/// another list entry off the disk behind the list's back.
pub const COMPANION_EXTS: &[&str] = &[
    "xmp", "txt", "json", "cr2", "cr3", "nef", "arw", "dng", "raf", "orf", "rw2", "pef", "srw",
];

/// RAW file extensions (lowercase): the RAW half of a RAW+JPEG pair (`blik rawsplit`, D-085).
pub const RAW_EXTS: &[&str] = &[
    "cr2", "cr3", "nef", "arw", "dng", "raf", "orf", "rw2", "pef", "srw",
];

/// Sidecar kinds that are also matched by the FULL image name (`shot.jpg.xmp`, `shot.jpg.json` - the
/// darktable / digiKam and gallery-dl styles), when they are in the list (D-056).
const FULL_NAME_EXTS: &[&str] = &["xmp", "json"];

/// Which files travel with an image (`[cull] companions` + `[cull] companion_exts`, D-056): the
/// lowercase extensions of same-stem companions; `xmp` / `json` from that list also match by the full
/// image name. Empty = companions off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionRule {
    exts: Vec<String>,
}

impl CompanionRule {
    /// The built-in list ([`COMPANION_EXTS`]).
    pub fn builtin() -> CompanionRule {
        CompanionRule::new(COMPANION_EXTS.iter().map(|e| e.to_string()))
    }

    /// No companions: only the image file moves.
    pub fn none() -> CompanionRule {
        CompanionRule { exts: Vec::new() }
    }

    /// A rule from extensions (case-insensitive, a leading dot ignored). Callers drop image
    /// extensions first (config does, with a warning): a companion must never be a playlist item.
    pub fn new(exts: impl IntoIterator<Item = String>) -> CompanionRule {
        let mut exts: Vec<String> = exts
            .into_iter()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        exts.sort();
        exts.dedup();
        CompanionRule { exts }
    }

    pub fn is_off(&self) -> bool {
        self.exts.is_empty()
    }

    pub(crate) fn has(&self, ext: &str) -> bool {
        self.exts.iter().any(|e| e == ext)
    }
}

/// One `read_dir` of a folder, kept for the length of one cull op so a batch of N images costs ONE
/// listing per source folder, never a stat or readdir per file (the R-3 NAS lesson).
pub struct DirListing {
    pub dir: PathBuf,
    names: Vec<OsString>,
}

impl DirListing {
    /// The file names of the folder, as listed.
    pub fn names(&self) -> &[OsString] {
        &self.names
    }

    /// List `dir` once (file names only, no stat). An unreadable folder lists as empty: no companions.
    pub fn read(dir: &Path) -> Self {
        let names = std::fs::read_dir(dir)
            .map(|rd| rd.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default();
        DirListing {
            dir: dir.to_path_buf(),
            names,
        }
    }
}

/// The companions of `image` inside `listing` (its own folder): every file with the SAME STEM and an
/// extension in `rule` (`shot.xmp`, `shot.json`, `shot.cr2`), plus `<full name>.xmp` /
/// `<full name>.json` (`shot.jpg.xmp`, `shot.jpg.json`) when those are in the rule. Extension match
/// is case-insensitive, the stem exact. Never the image itself, never another image.
pub fn companions(image: &Path, listing: &DirListing, rule: &CompanionRule) -> Vec<PathBuf> {
    let Some(image_name) = image.file_name() else {
        return Vec::new();
    };
    let stem = image.file_stem().unwrap_or(image_name);
    let full_name_sidecars: Vec<std::ffi::OsString> = FULL_NAME_EXTS
        .iter()
        .filter(|e| rule.has(e))
        .map(|e| {
            let mut n = image_name.to_os_string();
            n.push(".");
            n.push(e);
            n
        })
        .collect();
    let mut out = Vec::new();
    for name in &listing.names {
        if name == image_name {
            continue;
        }
        let candidate = Path::new(name);
        let ext_matches = candidate
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| rule.has(&e.to_ascii_lowercase()))
            .unwrap_or(false);
        let same_stem = candidate.file_stem() == Some(stem);
        if (same_stem && ext_matches) || full_name_sidecars.iter().any(|f| f == name) {
            out.push(listing.dir.join(name));
        }
    }
    out.sort();
    out
}

/// Create the folder `name` directly under `parent` (the tree's "New folder", v0.5): one path component
/// only (no `/`, not `.` / `..`, not empty), never over something that exists. Returns the new path.
pub fn make_dir(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." {
        return Err("folder name must not be empty, '.' or '..'".to_string());
    }
    if name.contains('/') || name.contains('\0') {
        return Err("folder name must be a single name (no '/')".to_string());
    }
    let path = parent.join(name);
    if occupied(&path) {
        return Err(format!("{} already exists", path.display()));
    }
    std::fs::create_dir(&path).map_err(|e| format!("mkdir {}: {e}", path.display()))?;
    Ok(path)
}

/// `EXDEV` errno on Linux (cross-device link). blik targets Linux (DESIGN).
const EXDEV: i32 = 18;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A unique empty scratch dir under the system temp dir (no tempfile crate). Removed by the caller.
    fn scratch() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("blik-fileops-{}-{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(p: &Path) {
        std::fs::write(p, b"x").unwrap();
    }

    #[test]
    fn companions_match_same_stem_sidecars_and_full_name_xmp_only() {
        let d = scratch();
        for f in [
            "a.jpg",
            "a.xmp",
            "a.JPG.xmp",
            "a.CR2",
            "a.txt",
            "a.png",
            "ab.xmp",
            "b.jpg",
            "b.xmp",
        ] {
            touch(&d.join(f));
        }
        let listing = DirListing::read(&d);
        let rule = CompanionRule::builtin();
        let got = companions(&d.join("a.jpg"), &listing, &rule);
        let names: Vec<String> = got
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            ["a.CR2", "a.txt", "a.xmp"],
            "a.png is an image, ab.* another stem"
        );
        let got = companions(&d.join("a.JPG"), &listing, &rule);
        let names: Vec<String> = got
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            ["a.CR2", "a.JPG.xmp", "a.txt", "a.xmp"],
            "full-name xmp is exact"
        );
        assert!(companions(&d.join("nope.jpg"), &listing, &rule).is_empty());
        assert!(companions(
            &d.join("b.jpg"),
            &DirListing::read(&d.join("missing")),
            &rule
        )
        .is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn json_sidecars_in_both_name_styles_and_a_custom_list() {
        let d = scratch();
        for f in [
            "image-1245.jpeg",
            "image-1245.json",
            "image-1245.jpeg.json",
            "image-1245.xmp",
            "image-1245.yaml",
            "image-1246.jpeg.json",
        ] {
            touch(&d.join(f));
        }
        let listing = DirListing::read(&d);
        let names = |rule: &CompanionRule| -> Vec<String> {
            companions(&d.join("image-1245.jpeg"), &listing, rule)
                .iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(
            names(&CompanionRule::builtin()),
            ["image-1245.jpeg.json", "image-1245.json", "image-1245.xmp"],
            "both JSON styles by default; another image's sidecar never"
        );
        let custom = CompanionRule::new(["YAML".to_string(), ".json".to_string()]);
        assert_eq!(
            names(&custom),
            ["image-1245.jpeg.json", "image-1245.json", "image-1245.yaml"]
        );
        assert!(names(&CompanionRule::none()).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn make_dir_creates_one_component_and_refuses_bad_names() {
        let d = scratch();
        let made = make_dir(&d, " keep ").unwrap();
        assert_eq!(made, d.join("keep"));
        assert!(made.is_dir());
        assert!(make_dir(&d, "keep").unwrap_err().contains("already exists"));
        for bad in ["", ".", "..", "a/b"] {
            assert!(make_dir(&d, bad).is_err(), "{bad:?} must be refused");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn copy_for_edit_writes_beside_the_original_and_never_replaces() {
        let d = scratch();
        let src = d.join("shot.jpg");
        std::fs::write(&src, b"original").unwrap();
        let a = copy_for_edit(&src).unwrap();
        assert_eq!(a, d.join("shot (edit).jpg"));
        let b = copy_for_edit(&src).unwrap();
        assert_eq!(
            b,
            d.join("shot (edit) (1).jpg"),
            "an existing edit copy is kept"
        );
        assert_eq!(std::fs::read(&a).unwrap(), b"original");
        assert_eq!(std::fs::read(&src).unwrap(), b"original");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unique_dest_renames_on_collision() {
        let d = scratch();
        assert_eq!(unique_dest(&d, OsStr::new("foo.png")), d.join("foo.png"));
        touch(&d.join("foo.png"));
        assert_eq!(
            unique_dest(&d, OsStr::new("foo.png")),
            d.join("foo (1).png")
        );
        touch(&d.join("foo (1).png"));
        assert_eq!(
            unique_dest(&d, OsStr::new("foo.png")),
            d.join("foo (2).png")
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn move_into_moves_and_renames() {
        let src = scratch();
        let dst = scratch();
        let f = src.join("img.png");
        touch(&f);
        // seed a collision in the target
        touch(&dst.join("img.png"));
        let landed = move_into(&f, &dst).unwrap();
        assert_eq!(landed, dst.join("img (1).png"));
        assert!(!f.exists());
        assert!(landed.exists());
        // move back to the original path
        move_back(&landed, &f).unwrap();
        assert!(f.exists() && !landed.exists());
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[test]
    fn copy_into_leaves_source_and_renames_on_collision() {
        let src = scratch();
        let dst = scratch();
        let f = src.join("pic.png");
        touch(&f);
        touch(&dst.join("pic.png")); // force a collision
        let made = copy_into(&f, &dst).unwrap();
        assert_eq!(made, dst.join("pic (1).png"));
        assert!(f.exists(), "copy leaves the source in place");
        assert!(made.exists());
        // undo-of-copy = delete the made copy
        permanent_delete(&made).unwrap();
        assert!(!made.exists());
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[test]
    fn permanent_delete_removes() {
        let d = scratch();
        let f = d.join("gone.png");
        touch(&f);
        permanent_delete(&f).unwrap();
        assert!(!f.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn move_back_refuses_occupied_original() {
        let src = scratch();
        let dst = scratch();
        let f = src.join("img.png");
        std::fs::write(&f, b"original").unwrap();
        let landed = move_into(&f, &dst).unwrap();
        // Something else appears at the original path before the undo.
        std::fs::write(&f, b"occupant").unwrap();
        let err = move_back(&landed, &f).unwrap_err();
        assert!(err.contains("destination exists"), "{err}");
        assert_eq!(
            std::fs::read(&f).unwrap(),
            b"occupant",
            "occupant untouched"
        );
        assert!(
            landed.exists(),
            "the moved file stays in the bin, retryable"
        );
        // Occupant gone -> the retry succeeds.
        std::fs::remove_file(&f).unwrap();
        move_back(&landed, &f).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"original");
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn dangling_symlink_counts_as_occupied() {
        let src = scratch();
        let dst = scratch();
        // unique_dest must step past a dangling link (Path::exists would say "free").
        std::os::unix::fs::symlink(dst.join("nowhere"), dst.join("foo.png")).unwrap();
        assert!(!dst.join("foo.png").exists(), "precondition: dangling");
        assert_eq!(
            unique_dest(&dst, OsStr::new("foo.png")),
            dst.join("foo (1).png")
        );
        // move_back must refuse to clobber a dangling link at the original path.
        let f = src.join("img.png");
        touch(&f);
        let landed = move_into(&f, &dst).unwrap();
        std::os::unix::fs::symlink(src.join("nowhere"), &f).unwrap();
        assert!(move_back(&landed, &f).is_err());
        assert!(f.symlink_metadata().unwrap().file_type().is_symlink());
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn copy_then_remove_refuses_symlink_source() {
        let src = scratch();
        let dst = scratch();
        let target = src.join("real.png");
        touch(&target);
        let link = src.join("link.png");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let err = copy_then_remove(&link, &dst.join("link.png")).unwrap_err();
        assert!(err.contains("symlink"), "{err}");
        assert!(link.symlink_metadata().is_ok(), "link intact");
        assert!(!dst.join("link.png").exists(), "nothing landed in the bin");
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn copy_no_partial_removes_partial_dest_on_read_failure() {
        // /proc/self/mem is a regular file whose read fails (EIO) after std has already created `dest`.
        let source = Path::new("/proc/self/mem");
        if !source.exists() {
            return;
        }
        let dst = scratch();
        let dest = dst.join("partial.png");
        let res = copy_no_partial(source, &dest);
        assert!(res.is_err(), "reading /proc/self/mem must fail");
        assert!(!occupied(&dest), "the partial dest was removed");
        std::fs::remove_dir_all(&dst).unwrap();
    }
}
