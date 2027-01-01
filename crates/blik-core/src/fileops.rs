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
//! - No check-then-act window (T-030 audit F3): copies CREATE their destination (never truncate one
//!   that appeared after the check) and moves are a hard link + unlink; only FAT / exFAT, which have
//!   no hard links, keep the small check-then-rename race.
//! - A move never dereferences a symlink: same-device `rename` moves the link itself; across filesystems it
//!   is refused (copying would silently turn the link into a full file). A COPY always follows the link (a
//!   copy of the image into a bin is what was asked for).

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Whether anything sits at `path`: a file, a directory, or a symlink - even a dangling one. (`Path::exists`
/// follows links and reports a dangling one as absent, which would let a rename clobber it.)
pub fn occupied(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// Why a file did not come back. `lost`: it is not where blik put it any more, so no later try can bring it, and its entry in
/// the history goes: kept, it stood before every older step for good (T-621).
#[derive(Debug)]
pub struct Miss {
    pub why: String,
    pub lost: bool,
}

impl From<String> for Miss {
    fn from(why: String) -> Miss {
        Miss { why, lost: false }
    }
}

/// A file in the trash: the place of its entry, and what lay there when blik had put the file in. A name is free again once
/// the trash was emptied, so the place alone can be another file's by now (T-621).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashId {
    /// The entry: a `.trashinfo` file on Linux, the file itself on Windows and macOS.
    pub at: PathBuf,
    /// [`mark_of`] that entry.
    pub mark: String,
}

impl TrashId {
    // macOS says where a file went by itself
    #[cfg(any(test, not(target_os = "macos")))]
    pub(crate) fn of(at: PathBuf) -> Option<TrashId> {
        let mark = mark_of(&at)?;
        Some(TrashId { at, mark })
    }

    /// Whether the trash still holds the very file.
    pub fn holds(&self) -> bool {
        mark_of(&self.at).as_ref() == Some(&self.mark)
    }

    /// [`Self::holds`], or the words for a refusal.
    pub fn check(&self, original: &Path) -> Result<(), String> {
        if self.holds() {
            return Ok(());
        }
        Err(format!("not in the trash any more: {}", original.display()))
    }
}

/// Size and time of the note and of the file beside it. Each delete writes a note of its own, so it tells two files apart
/// that have the same size and time.
#[cfg(all(unix, not(target_os = "macos")))]
fn mark_of(info: &Path) -> Option<String> {
    Some(format!("{} {}", looks(info)?, looks(&trashed_file(info)?)?))
}

#[cfg(windows)]
fn mark_of(file: &Path) -> Option<String> {
    looks(file)
}

/// The file's number; 0 for an empty one, which gets a new number at each rename on a card.
#[cfg(target_os = "macos")]
fn mark_of(file: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = file.symlink_metadata().ok()?;
    Some(if m.len() == 0 { 0 } else { m.ino() }.to_string())
}

/// Size and time of what lies at `path`, never through a link.
#[cfg(not(target_os = "macos"))]
fn looks(path: &Path) -> Option<String> {
    let m = path.symlink_metadata().ok()?;
    let t = filetime::FileTime::from_last_modification_time(&m);
    Some(format!(
        "{}:{}.{:09}",
        m.len(),
        t.unix_seconds(),
        t.nanoseconds()
    ))
}

/// The file a note in the trash belongs to: `info/a.jpg.trashinfo` is that of `files/a.jpg`.
#[cfg(all(unix, not(target_os = "macos")))]
fn trashed_file(info: &Path) -> Option<PathBuf> {
    let trash = info.parent()?.parent()?;
    Some(trash.join("files").join(info.file_stem()?))
}

/// Send `path` to the Trash of macOS or the Recycle Bin (recoverable).
#[cfg(any(windows, target_os = "macos"))]
pub fn trash(path: &Path) -> Result<(), String> {
    trash_with_id(path).map(|_| ())
}

/// Send `path` to the XDG trash (recoverable).
#[cfg(all(unix, not(target_os = "macos")))]
pub fn trash(path: &Path) -> Result<(), String> {
    in_one_call(&[path]).map_err(|e| format!("trash {}: {e}", path.display()))?;
    crate::thumb_cache::forget(path);
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn in_one_call(paths: &[&Path]) -> Result<(), String> {
    // the crate reads the table of the mounted disks and stops at a name that is not UTF-8 (T-622)
    let deleted = std::panic::catch_unwind(|| trash::delete_all(paths).map_err(|e| e.to_string()));
    deleted.unwrap_or_else(|_| Err(no_trash()))
}

/// How many files go to [`trash_all`] at once. The shell of Windows takes 17 ms for a call, whatever is in it, and the bin
/// is listed twice for each (T-630).
pub const AT_ONCE: usize = if cfg!(windows) { 100 } else { 1 };

/// [`trash_with_id`] for each of `paths`, in their order.
#[cfg(not(windows))]
pub fn trash_all(paths: &[&Path]) -> Vec<Result<Option<TrashId>, String>> {
    paths.iter().map(|p| trash_with_id(p)).collect()
}

/// The same in as few calls as the bins allow. Where Windows has no bin, or a file is larger than it, nothing goes: the shell
/// deletes such a file for good, and where the bin is switched off it does not even ask (T-630).
#[cfg(windows)]
pub fn trash_all(paths: &[&Path]) -> Vec<Result<Option<TrashId>, String>> {
    use crate::recycled;
    let mut bins = std::collections::HashMap::new();
    let mut out = Vec::new();
    let mut files = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        out.push(match recycled::File::of(path, &mut bins) {
            Ok(file) => {
                files.push((i, file));
                Ok(None)
            }
            Err(e) => Err(format!("trash {}: {e}", path.display())),
        });
    }
    let sizes = files.iter().map(|(_, f)| (&f.bin, f.size));
    for call in recycled::calls(sizes, AT_ONCE) {
        let some = &files[call];
        let went = recycle(&some.iter().map(|(_, f)| f.at.clone()).collect::<Vec<_>>());
        for ((i, _), went) in some.iter().zip(went) {
            if went.is_ok() {
                crate::thumb_cache::forget(paths[*i]);
            }
            out[*i] = went;
        }
    }
    out
}

/// One call of the shell. When it fails, what is not in the bin is tried again alone, for a reason of its own.
#[cfg(windows)]
fn recycle(files: &[PathBuf]) -> Vec<Result<Option<TrashId>, String>> {
    use crate::recycled::{bins, new_items, notes};
    let before = notes(&bins(files));
    let told = in_one_call(&files.iter().map(PathBuf::as_path).collect::<Vec<_>>());
    // the drive's first deleted file makes its bin
    let items = new_items(&before, &notes(&bins(files)), files);
    let each = files.iter().zip(items);
    each.map(|(file, item)| match (item, &told) {
        (None, Err(e)) if files.len() == 1 => Err(format!("trash {}: {e}", file.display())),
        (None, Err(_)) => recycle(std::slice::from_ref(file)).remove(0),
        (item, _) => Ok(item.and_then(TrashId::of)),
    })
    .collect()
}

/// Why the trash cannot be used at all: the disk whose name stops it, so that somebody can do something about it.
#[cfg(all(unix, not(target_os = "macos")))]
fn no_trash() -> String {
    let table = std::fs::read("/proc/self/mounts").unwrap_or_default();
    let odd = mounted(&table).find(|m| m.to_str().is_none());
    match odd {
        Some(odd) => format!(
            "no trash as long as a disk is mounted at {}: its name is not UTF-8",
            odd.display()
        ),
        // the crate does not get over it
        None => "no trash until blik starts again".into(),
    }
}

#[cfg(windows)]
fn no_trash() -> String {
    "the Recycle Bin cannot be used".into()
}

/// Restore the most-recently-trashed item whose original path is `original` (undo of [`trash`]), for
/// an item [`trash_with_id`] could not tell apart. It reads only the `.trashinfo` files named like the
/// file in the two places its trash can be ([`trash_places`]), never the whole trash: the crate's
/// `list()` stats every mount and waits for good on a dead one (T-162).
#[cfg(all(unix, not(target_os = "macos")))]
pub fn untrash(original: &Path) -> Result<(), Miss> {
    let name = original
        .file_name()
        .ok_or_else(|| format!("untrash {}: no file name", original.display()))?;
    let names_it = notes_of(original);
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for info in info_files_named(&trash_places(original), name) {
        if !names_it(&info) {
            continue;
        }
        // the note itself, not what a link leads to; one from the future was not written by this delete
        let Ok(at) = info.symlink_metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if at > std::time::SystemTime::now() {
            continue;
        }
        if newest.as_ref().is_none_or(|(t, _)| at >= *t) {
            newest = Some((at, info));
        }
    }
    match newest.and_then(|(_, info)| TrashId::of(info)) {
        Some(id) => Ok(restore_trashed(&id, original)?),
        None => {
            let why = format!("not found in trash: {}", original.display());
            Err(Miss { why, lost: true })
        }
    }
}

/// Tells the notes of the file that was at `original` from those of others.
#[cfg(all(unix, not(target_os = "macos")))]
fn notes_of(original: &Path) -> impl Fn(&Path) -> bool + '_ {
    let canonical = canonical_or_parents(original);
    let top = mount_of(original);
    move |info| {
        let text = crate::os::read_text(info).ok();
        let was = text.and_then(|t| trashinfo_path(&t, top.as_deref()));
        was.is_some_and(|was| was == original || Some(&was) == canonical.as_ref())
    }
}

/// The note that the next file called `name` gets in `trash`. The crate counts, `a.jpg`, `a.jpg.2` and so on, and takes
/// the first number that no note and no file has.
#[cfg(all(unix, not(target_os = "macos")))]
fn next_note(trash: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let mut number = 1;
    loop {
        let mut called = name.to_os_string();
        if number > 1 {
            called.push(format!(".{number}"));
        }
        let file = trash.join("files").join(&called);
        called.push(".trashinfo");
        let note = trash.join("info").join(called);
        if !occupied(&note) && !occupied(&file) {
            return note;
        }
        number += 1;
    }
}

/// The original path a `.trashinfo` names (`Path=`, percent-encoded; a relative one is relative to
/// the trash's mount, `top`).
#[cfg(all(unix, not(target_os = "macos")))]
fn trashinfo_path(text: &str, top: Option<&Path>) -> Option<PathBuf> {
    let encoded = text.lines().find_map(|l| l.strip_prefix("Path="))?.trim();
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut it = encoded.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let hex = [it.next()?, it.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            bytes.push(b);
        }
    }
    let path = PathBuf::from(crate::os::name_of(bytes)?);
    if path.is_absolute() {
        Some(path)
    } else {
        top.map(|t| t.join(path))
    }
}

/// The places a file at `path` goes to in the XDG trash spec: the home trash (`$XDG_DATA_HOME/Trash`,
/// else `~/.local/share/Trash`, as the `trash` crate picks it) and, on the file's own mount,
/// `$topdir/.Trash/$uid` and `$topdir/.Trash-$uid` (T-162). Nothing else is looked at: the crate's
/// `trash_folders()` visits every mount point, and a dead network mount (an sshfs whose server went
/// away) made it wait for good, so a Delete or an undo never ended (scripts/dead-mount-test.py). A
/// place that does not exist yet stays in the list; its readers skip it, and the first delete on a new
/// drive creates `.Trash-$uid`, which the read after that delete then finds.
#[cfg(all(unix, not(target_os = "macos")))]
fn trash_places(path: &Path) -> Vec<PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(|d| PathBuf::from(d).join("Trash"))
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local/share/Trash"))
        });
    let mut out: Vec<PathBuf> = home.into_iter().collect();
    if let Some(top) = mount_of(path) {
        // SAFETY: getuid has no preconditions and cannot fail
        let uid = unsafe { libc::getuid() };
        out.extend(drive_trash(&top, uid));
    }
    out
}

/// The trash folders of the drive at `top` that can be the user's (T-575): a drive from elsewhere can bring one that
/// says what it likes. The spec wants `.Trash` to be a folder with the sticky bit and no link; a link in the place of the
/// user's own, or one that is another's, is none either. One that is not there yet stays in.
#[cfg(all(unix, not(target_os = "macos")))]
fn drive_trash(top: &Path, uid: u32) -> Vec<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let shared = top.join(".Trash");
    let sticky = shared
        .symlink_metadata()
        .is_ok_and(|m| m.is_dir() && m.mode() & 0o1000 != 0);
    let users = |dir: &PathBuf| match dir.symlink_metadata() {
        Ok(m) => m.is_dir() && m.uid() == uid,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    };
    let of_all = sticky.then(|| shared.join(uid.to_string()));
    let own = top.join(format!(".Trash-{uid}"));
    of_all.into_iter().chain([own]).filter(users).collect()
}

/// The mount point that holds `path`: the longest one in /proc/self/mounts, read as text, that its
/// canonical path starts with. No mount point is stat-ed (a dead one would hang the call).
#[cfg(all(unix, not(target_os = "macos")))]
fn mount_of(path: &Path) -> Option<PathBuf> {
    let canonical = canonical_or_parents(path)?;
    mounted(&std::fs::read("/proc/self/mounts").ok()?)
        .filter(|m| canonical.starts_with(m))
        .max_by_key(|m| m.as_os_str().len())
}

/// The mount points of the `table` /proc/self/mounts.
#[cfg(all(unix, not(target_os = "macos")))]
fn mounted(table: &[u8]) -> impl Iterator<Item = PathBuf> + '_ {
    table
        .split(|b| *b == b'\n')
        .filter_map(|line| line.split(|b| *b == b' ').nth(1))
        .map(crate::os::mount_field)
}

/// `path` canonicalized, or, while it does not exist (a trashed file), its nearest existing parent
/// canonicalized with the missing names put back.
#[cfg(all(unix, not(target_os = "macos")))]
fn canonical_or_parents(path: &Path) -> Option<PathBuf> {
    let mut missing = Vec::new();
    let mut at = path;
    loop {
        match at.canonicalize() {
            Ok(c) => return Some(missing.iter().rev().fold(c, |acc, n| acc.join(n))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                missing.push(at.file_name()?.to_os_string());
                at = at.parent()?;
            }
            Err(_) => return None,
        }
    }
}

/// macOS lets no program list its Trash, and Windows has another file of that name in its bin, or none when a person let it
/// delete this one for good: what [`trash_with_id`] did not hear cannot be found.
#[cfg(any(windows, target_os = "macos"))]
pub fn untrash(original: &Path) -> Result<(), Miss> {
    let (system, bin) = match cfg!(windows) {
        true => ("Windows", "look into the Recycle Bin"),
        false => ("macOS", "the Finder's Trash has it"),
    };
    let why = format!(
        "{}: {system} did not say where it went - {bin}",
        original.display()
    );
    Err(Miss { why, lost: true })
}

/// The `.trashinfo` files in `folders` whose name could belong to `name` (`name.trashinfo`,
/// `name.2.trashinfo`, ...). One readdir per trash folder, no file read - listing the whole trash
/// through the crate (what [`untrash`] did until T-162) cost 0.7-2 s on a desktop (1,700 items across
/// the mounts' trashes, measured 2026-10-06); this costs milliseconds.
#[cfg(all(unix, not(target_os = "macos")))]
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

/// [`trash`] that also says WHICH trash item `path` became, the id
/// [`restore_trashed`] takes - so undo never has to list the trash. The crate's delete does not
/// return it, and older items may share the name, so the id is the note it had to get ([`next_note`]) if
/// that names this file: never a look through the whole trash, which 10,000 deletes would do 20,000
/// times (T-623). `Ok(None)`: trashed, but the item could not be told apart (undo then falls back to
/// [`untrash`]). `Err`: nothing was trashed.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn trash_with_id(path: &Path) -> Result<Option<TrashId>, String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("trash {}: no file name", path.display()))?;
    let places = trash_places(path);
    let next: Vec<PathBuf> = places.iter().map(|t| next_note(t, name)).collect();
    trash(path)?;
    let names_it = notes_of(path);
    let mut new = next.into_iter().filter(|note| names_it(note));
    Ok(match (new.next(), new.next()) {
        (Some(note), None) => TrashId::of(note),
        _ => None,
    })
}

/// The same on Windows: the id is where the file lies in the Recycle Bin (T-546).
#[cfg(windows)]
pub fn trash_with_id(path: &Path) -> Result<Option<TrashId>, String> {
    trash_all(&[path]).remove(0)
}

/// The same on macOS, whose own call says where the file went.
#[cfg(target_os = "macos")]
pub fn trash_with_id(path: &Path) -> Result<Option<TrashId>, String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let fail = |e: &dyn std::fmt::Display| format!("trash {}: {e}", path.display());
    let whole = std::path::absolute(path).map_err(|e| fail(&e))?;
    let name = whole
        .to_str()
        .ok_or_else(|| fail(&"its name is no UTF-8"))?;
    let mark = mark_of(path).ok_or_else(|| fail(&"it is not there"))?;
    let went = objc2::rc::autoreleasepool(|_| {
        let mut to = None;
        let from = NSURL::fileURLWithPath(&NSString::from_str(name));
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&from, Some(&mut to))
            .map_err(|e| fail(&e.localizedDescription()))?;
        Ok::<_, String>(to.and_then(|to| to.path()).map(|p| p.to_string()))
    })?;
    crate::thumb_cache::forget(path);
    // from another disk it may be a copy with a number of its own
    let went = went.map(|at| TrashId {
        at: at.into(),
        mark,
    });
    Ok(went.filter(TrashId::holds))
}

/// Restore what [`trash_with_id`] calls `id` to `original`, without listing the trash. Refuses an occupied original, and
/// another file than that one.
#[cfg(target_os = "macos")]
pub fn restore_trashed(id: &TrashId, original: &Path) -> Result<(), String> {
    id.check(original)?;
    rename_noclobber(&id.at, original).map_err(|e| format!("restore: {e}"))
}

/// The same on Linux and Windows. Not by the crate: on Linux it makes an empty file at `original` and renames over it, and
/// that empty file stayed there when the trash is on another disk (T-621); on Windows the shell takes 0.14 s a file (T-630).
#[cfg(not(target_os = "macos"))]
pub fn restore_trashed(id: &TrashId, original: &Path) -> Result<(), String> {
    id.check(original)?;
    #[cfg(windows)]
    let (note, file) = (crate::recycled::note_of(&id.at), Some(id.at.clone()));
    #[cfg(not(windows))]
    let (note, file) = (Some(id.at.clone()), trashed_file(&id.at));
    let (Some(note), Some(file)) = (note, file) else {
        return Err("restore: no trash item".into());
    };
    if let Some(dir) = original.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("restore: {}: {e}", dir.display()))?;
    }
    rename_noclobber(&file, original).map_err(|e| format!("restore: {e}"))?;
    crate::besteffort::remove_file(&note);
    Ok(())
}

/// Permanently delete `path` (NOT recoverable - the only such op; gated behind Shift+Delete in the keymap).
pub fn permanent_delete(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| format!("delete {}: {e}", path.display()))?;
    crate::thumb_cache::forget(path);
    Ok(())
}

/// A destination in `dir` for a file named `name` that does not collide: `foo.png`, else `foo (1).png`,
/// `foo (2).png`, ...
pub fn unique_dest(dir: &Path, name: &OsStr) -> PathBuf {
    let name = Path::new(name);
    let stem = name.file_stem().unwrap_or(name.as_os_str());
    let mut one = group_dests(name, &[], dir, stem, &mut Ended::new(), |p| !occupied(p));
    one.pop().unwrap_or_default()
}

/// The numbers at which the searches of one run ended, by the names they began with: the next search for the same names
/// begins behind it. From 1 each time, 10,000 pictures that get one name would take 50 million looks (T-623).
pub type Ended = HashMap<Vec<PathBuf>, usize>;

/// Where `image` and its `companions` go in `dir`, the image first, when its stem there is `stem`: all of them under the
/// first ` (n)` that leaves every name `free`. With a number of its own, or none, a RAW or a sidecar would belong to
/// another picture there (T-621).
pub fn group_dests(
    image: &Path,
    companions: &[PathBuf],
    dir: &Path,
    stem: &OsStr,
    ended: &mut Ended,
    free: impl Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let with = |stem: &OsStr, of: &Path| {
        let mut name = stem.to_os_string();
        if let Some(ext) = of.extension() {
            name.push(".");
            name.push(ext);
        }
        name
    };
    let numbered = |n: usize| {
        let mut stem = stem.to_os_string();
        if n > 0 {
            stem.push(format!(" ({n})"));
        }
        let name = with(&stem, image);
        let mut dests = vec![dir.join(&name)];
        dests.extend(companions.iter().map(|c| {
            // shot.jpg.xmp goes by the whole name, shot.xmp by the stem
            let whole = c.file_stem() == image.file_name();
            dir.join(with(if whole { &name } else { &stem }, c))
        }));
        dests
    };
    let next = ended.entry(numbered(0)).or_default();
    loop {
        let dests = numbered(*next);
        *next += 1;
        if dests.iter().all(|d| free(d)) {
            return dests;
        }
    }
}

/// Why a no-clobber step did not happen: the name is taken (a caller may pick the next one), or
/// anything else.
enum NoClobber {
    Taken,
    Failed(String),
}

/// Copy `from` to `dest`, CREATING `dest` (never truncating one that appeared since the caller's
/// check - T-030 audit F3: `std::fs::copy` would). The permissions travel (never setuid), the data is synced before
/// success. If the copy fails part-way (ENOSPC, EIO, a network drop) the partial `dest` is removed -
/// safe now, because this call created it - so a truncated image never lingers under a plausible name.
fn copy_new(from: &Path, dest: &Path) -> Result<(), NoClobber> {
    let src = crate::os::open_file(from).map_err(|e| not_copied(from, dest, &e))?;
    copy_opened(from, &src, dest, None)
}

fn not_copied(from: &Path, dest: &Path, e: &std::io::Error) -> NoClobber {
    NoClobber::Failed(format!(
        "copy {} -> {}: {e}",
        from.display(),
        dest.display()
    ))
}

/// The rest of [`copy_new`], once `from` was opened as `src`. `time`: when the copy says it was last changed. It is set on the
/// open file: by then its name may lead to another one (T-644).
fn copy_opened(
    from: &Path,
    mut src: &std::fs::File,
    dest: &Path,
    time: Option<filetime::FileTime>,
) -> Result<(), NoClobber> {
    let fail = |e: std::io::Error| not_copied(from, dest, &e);
    // its user's alone until it has the source's rights
    let mut open = std::fs::OpenOptions::new();
    let mut dst = match crate::os::private(open.write(true).create_new(true)).open(dest) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(NoClobber::Taken),
        Err(e) => return Err(fail(e)),
    };
    let copied = std::io::copy(&mut src, &mut dst)
        .and_then(|_| match src.metadata() {
            Ok(m) => crate::os::give_rights(&m, &dst),
            Err(e) => Err(e),
        })
        .and_then(|_| crate::os::sync(&dst));
    if let Err(e) = copied {
        drop(dst);
        crate::besteffort::remove_file(dest);
        return Err(fail(e));
    }
    if time.is_some() {
        #[expect(
            let_underscore_drop,
            reason = "best-effort: the copy has the bytes where the filesystem sets no times"
        )]
        let _ = filetime::set_file_handle_times(&dst, None, time);
    }
    Ok(())
}

/// The cross-filesystem move (`rename` returned EXDEV): copy, then remove the source. A symlink source is
/// REFUSED rather than silently dereferenced (a same-device rename moves the link; copying would turn it
/// into a full file and lose the link). A failed copy leaves nothing at `dest`; a failed source removal
/// KEEPS `dest` (a duplicate is recoverable, a deletion is not) and reports the error. So does a source that is another file by
/// then or was written to: what was copied is not what lies there (T-643).
fn copy_then_remove(from: &Path, dest: &Path) -> Result<(), NoClobber> {
    copy_then_remove_after(from, dest, || ())
}

/// [`copy_then_remove`]; `copied` runs between the two, for the tests.
fn copy_then_remove_after(
    from: &Path,
    dest: &Path,
    copied: impl FnOnce(),
) -> Result<(), NoClobber> {
    // opened first and asked then: a look at the name before could see another one than the copy
    let src = crate::os::open_no_link(from);
    if src.as_ref().is_err_and(crate::os::is_link) {
        return Err(NoClobber::Failed(format!(
            "move {}: a symlink cannot be moved across filesystems",
            from.display()
        )));
    }
    let fail = |e: std::io::Error| not_copied(from, dest, &e);
    let src = src.map_err(fail)?;
    let was = src.metadata().map_err(fail)?;
    let time = filetime::FileTime::from_last_modification_time(&was);
    copy_opened(from, &src, dest, Some(time))?;
    copied();
    if !crate::os::unchanged(from, &was) {
        return Err(NoClobber::Failed(format!(
            "{} was changed by another program while it was moved: it stays, and {} is a copy from before",
            from.display(),
            dest.display()
        )));
    }
    drop(src);
    std::fs::remove_file(from)
        .map_err(|e| NoClobber::Failed(format!("rm after copy {}: {e}", from.display())))
}

/// `step` takes `from` into `dir` (made when it is not there) under the first name that is free for it and its
/// `companions`; returns where it is now, and the companions' places in their order, for the caller to fill.
fn into_dir(
    from: &Path,
    companions: &[PathBuf],
    dir: &Path,
    step: fn(&Path, &Path) -> Result<(), NoClobber>,
) -> Result<(PathBuf, Vec<PathBuf>), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let (Some(_), Some(stem)) = (from.file_name(), from.file_stem()) else {
        return Err(format!("no file name: {}", from.display()));
    };
    loop {
        let mut rest = group_dests(from, companions, dir, stem, &mut Ended::new(), |p| {
            !occupied(p)
        });
        let dest = rest.remove(0);
        match step(from, &dest) {
            Ok(()) => return Ok((dest, rest)),
            // the name was free a moment ago; something took it - the next one
            Err(NoClobber::Taken) => continue,
            Err(NoClobber::Failed(e)) => return Err(e),
        }
    }
}

/// Move `from` into directory `dir`, returning where it is now and where its `companions` belong ([`group_dests`]; each by
/// [`rename_noclobber`]). Renames on name collision; on a cross-filesystem move (rename returns EXDEV) falls back to
/// copy + delete (see [`copy_then_remove`]).
pub fn move_into(
    from: &Path,
    companions: &[PathBuf],
    dir: &Path,
) -> Result<(PathBuf, Vec<PathBuf>), String> {
    into_dir(from, companions, dir, move_noclobber)
}

/// Copy `from` into directory `dir`, returning what [`move_into`] does (the companions by [`copy_companion`]). Renames on
/// name collision; a failed copy leaves no partial file. Unlike [`move_into`] the source is LEFT in place - cull "copy" tags
/// an image into a bin without removing it from the inbox. Undo of a copy is deleting the made copy (see
/// [`permanent_delete`]).
pub fn copy_into(
    from: &Path,
    companions: &[PathBuf],
    dir: &Path,
) -> Result<(PathBuf, Vec<PathBuf>), String> {
    into_dir(from, companions, dir, copy_new)
}

/// Copy the companion `from` to the exact path `to`, never over anything. A link is left out, and that is `false`: what it leads
/// to is nothing of its folder (D-529).
pub fn copy_companion(from: &Path, to: &Path) -> Result<bool, String> {
    let src = crate::os::open_no_link(from);
    if src.as_ref().is_err_and(crate::os::is_link) {
        return Ok(false);
    }
    let copied = src
        .map_err(|e| not_copied(from, to, &e))
        .and_then(|src| copy_opened(from, &src, to, None));
    said(copied, to).map(|()| true)
}

/// [`copy_new`] under the first free name in `dir`, retried when a racing file takes it.
fn copy_retrying(from: &Path, dir: &Path, name: &OsStr) -> Result<PathBuf, String> {
    loop {
        let dest = unique_dest(dir, name);
        match copy_new(from, &dest) {
            Ok(()) => return Ok(dest),
            Err(NoClobber::Taken) => continue,
            Err(NoClobber::Failed(e)) => return Err(e),
        }
    }
}

/// Write `bytes` as a NEW file under the first free form of `name` in `dir` (D-019: never over a
/// file, the next `(1)`, `(2)` name when a racing file takes it), synced before success; a failed
/// write removes the partial file this call created (T-356). It gets the rights of the files `from` it was made of.
pub fn write_new_retrying(
    dir: &Path,
    name: &OsStr,
    bytes: &[u8],
    from: &[impl AsRef<Path>],
) -> Result<PathBuf, String> {
    use std::io::Write;
    loop {
        let dest = unique_dest(dir, name);
        let mut f = match crate::os::create_like(&dest, from) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", dest.display())),
        };
        if let Err(e) = f.write_all(bytes).and_then(|()| crate::os::sync(&f)) {
            drop(f);
            crate::besteffort::remove_file(&dest);
            return Err(format!("{}: {e}", dest.display()));
        }
        return Ok(dest);
    }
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
        .ok_or_else(|| format!("no file name: {}", from.display()))?;
    let mut name = stem.to_os_string();
    name.push(" (edit)");
    if let Some(ext) = from.extension() {
        name.push(".");
        name.push(ext);
    }
    copy_retrying(from, dir, &name)
}

/// Move `from` back to the exact path `to` (undo of a move). REFUSES if anything now occupies `to`: an undo
/// must never overwrite a file that appeared meanwhile (the trash crate's restore refuses the same way), and
/// a renamed restore would desync the list, whose item still names the original path. The caller keeps the
/// entry retryable: move the occupant away and undo again.
pub fn move_back(from: &Path, to: &Path) -> Result<(), String> {
    if occupied(to) {
        return Err(format!(
            "move back -> {}: destination exists (move it away, then undo again)",
            to.display()
        ));
    }
    move_noclobber(from, to).map_err(|e| match e {
        NoClobber::Taken => format!(
            "move back -> {}: destination exists (move it away, then undo again)",
            to.display()
        ),
        NoClobber::Failed(m) => format!("move back -> {}: {m}", to.display()),
    })
}

/// Rename `from` to the exact path `to`, NEVER replacing anything at `to` (the organize commands,
/// D-074). On one filesystem a hard link + unlink makes "create only if absent" atomic - no window in
/// which a file appearing at `to` could be clobbered. Filesystems without hard links (FAT / exFAT camera
/// cards) fall back to check-then-rename, the same small race [`move_back`] accepts. Across filesystems:
/// copy (create-new) + remove, as a cross-device move. `to`'s folder must exist.
pub fn rename_noclobber(from: &Path, to: &Path) -> Result<(), String> {
    said(move_noclobber(from, to), to)
}

fn said(done: Result<(), NoClobber>, to: &Path) -> Result<(), String> {
    done.map_err(|e| match e {
        NoClobber::Taken => format!("{}: the name is taken - nothing replaced", to.display()),
        NoClobber::Failed(m) => m,
    })
}

/// The one move every path above uses (T-030 audit F3: `move_into` / `move_back` used a plain
/// `rename`, which replaces a file that appeared after the check). On Linux the kernel does it
/// ([`rename_if_free`]). Else a hard link + unlink is "create only if absent" in one step; across
/// filesystems [`copy_then_remove`] (create-new copy, mtime kept); without hard links check-then-rename,
/// the small race accepted there.
fn move_noclobber(from: &Path, to: &Path) -> Result<(), NoClobber> {
    move_noclobber_inner(from, to)?;
    // the cached thumbnails are keyed by path: drop both (T-015, D-112)
    crate::thumb_cache::forget(from);
    crate::thumb_cache::forget(to);
    Ok(())
}

/// The kernel's own "rename unless the name is taken", in one step, on FAT and exFAT too (T-575).
#[cfg(target_os = "linux")]
fn rename_if_free(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let from = std::ffi::CString::new(from.as_os_str().as_bytes())?;
    let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both paths are NUL-terminated and live through the call, which keeps neither
    let r = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    match r {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// The same on macOS.
#[cfg(target_os = "macos")]
fn rename_if_free(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let from = std::ffi::CString::new(from.as_os_str().as_bytes())?;
    let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both paths are NUL-terminated and live through the call, which keeps neither
    match unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

fn move_noclobber_inner(from: &Path, to: &Path) -> Result<(), NoClobber> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    match rename_if_free(from, to) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(NoClobber::Taken),
        // this file system or kernel does not know it, or it is another one: the ways below say more
        Err(_) => {}
    }
    match std::fs::hard_link(from, to) {
        Ok(()) => {
            if let Err(e) = std::fs::remove_file(from) {
                // Two names for one file now: take the new one back, so the source stays as it was.
                crate::besteffort::remove_file(to);
                return Err(NoClobber::Failed(format!("rename {}: {e}", from.display())));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(NoClobber::Taken),
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => copy_then_remove(from, to),
        Err(_) => {
            // No hard links here (FAT / exFAT): check, then rename.
            if occupied(to) {
                return Err(NoClobber::Taken);
            }
            std::fs::rename(from, to)
                .map_err(|e| NoClobber::Failed(format!("rename {}: {e}", from.display())))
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
    /// Where in `names` the files of a stem are: a picture looks at its own only, never at the whole folder (T-623).
    by_stem: HashMap<OsString, Vec<usize>>,
}

impl DirListing {
    /// The file names of the folder, as listed.
    pub fn names(&self) -> &[OsString] {
        &self.names
    }

    /// List `dir` once (file names only, no stat). An unreadable folder lists as empty: no companions.
    pub fn read(dir: &Path) -> Self {
        let names: Vec<OsString> = std::fs::read_dir(dir)
            .map(|rd| rd.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default();
        let mut by_stem: HashMap<OsString, Vec<usize>> = HashMap::with_capacity(names.len());
        for (i, name) in names.iter().enumerate() {
            let stem = Path::new(name).file_stem().unwrap_or(name);
            by_stem.entry(stem.to_os_string()).or_default().push(i);
        }
        DirListing {
            dir: dir.to_path_buf(),
            names,
            by_stem,
        }
    }

    /// The files whose name without the extension is `stem`.
    fn of_stem(&self, stem: &OsStr) -> impl Iterator<Item = &OsString> {
        let places = self.by_stem.get(stem).into_iter().flatten();
        places.map(|&i| &self.names[i])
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
    let mut out = Vec::new();
    for name in listing.of_stem(stem).filter(|n| *n != image_name) {
        let ext = Path::new(name).extension().and_then(|e| e.to_str());
        if ext.is_some_and(|e| rule.has(&e.to_ascii_lowercase())) {
            out.push(listing.dir.join(name));
        }
    }
    // `shot.jpg.xmp`: what is before its extension is the picture's whole name
    for name in listing.of_stem(image_name).filter(|_| stem != image_name) {
        let ext = Path::new(name).extension().and_then(|e| e.to_str());
        if ext.is_some_and(|e| FULL_NAME_EXTS.contains(&e) && rule.has(e)) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A unique empty scratch dir under the system temp dir (no tempfile crate). Removed by the caller.
    fn scratch() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = crate::testutil::temp_root().join(format!("fileops-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(p: &Path) {
        std::fs::write(p, b"x").unwrap();
    }

    #[test]
    fn write_new_retrying_never_writes_over_a_file() {
        let d = scratch();
        let name = OsStr::new("a (edit).png");
        std::fs::write(d.join("a (edit).png"), b"old").unwrap();
        let p = write_new_retrying(&d, name, b"new", &[&d]).unwrap();
        assert_eq!(p, d.join("a (edit) (1).png"));
        assert_eq!(std::fs::read(d.join("a (edit).png")).unwrap(), b"old");
        assert_eq!(std::fs::read(&p).unwrap(), b"new");
        let e = write_new_retrying(&d.join("gone"), name, b"x", &[&d]).unwrap_err();
        assert!(e.contains("gone"), "{e}");
        crate::testutil::remove_tree(&d);
    }

    /// A move or a delete drops the file's cached thumbnail (T-015, D-112; the test binary's cache
    /// root is a scratch folder, `thumb_cache::root`).
    #[test]
    fn a_move_and_a_delete_forget_the_cached_thumbnail() {
        use crate::thumb_cache::{load, store, Stamp};
        let _cache = crate::testutil::CacheUser::new();
        let d = scratch();
        let img = crate::DecodedImage {
            width: 1,
            height: 1,
            rgba: vec![1, 2, 3, 255],
        };
        let a = d.join("a.jpg");
        touch(&a);
        let stamp = Stamp::of(&a).unwrap();
        store(&a, stamp, &img, 256).unwrap();
        store(&a, stamp, &img, 512).unwrap();
        assert!(load(&a, stamp, 256).is_some());
        let moved = move_into(&a, &[], &d.join("sub")).unwrap().0;
        assert!(
            load(&a, stamp, 256).is_none() && load(&a, stamp, 512).is_none(),
            "the old path's entries are gone, both tiers"
        );

        store(&moved, stamp, &img, 256).unwrap();
        permanent_delete(&moved).unwrap();
        assert!(
            load(&moved, stamp, 256).is_none(),
            "a deleted file keeps no thumbnail"
        );
        crate::testutil::remove_tree(&d);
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
        crate::testutil::remove_tree(&d);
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
        crate::testutil::remove_tree(&d);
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
        crate::testutil::remove_tree(&d);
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
        let landed = move_into(&f, &[], &dst).unwrap().0;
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
        let made = copy_into(&f, &[], &dst).unwrap().0;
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
        let landed = move_into(&f, &[], &dst).unwrap().0;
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
        let landed = move_into(&f, &[], &dst).unwrap().0;
        std::os::unix::fs::symlink(src.join("nowhere"), &f).unwrap();
        assert!(move_back(&landed, &f).is_err());
        assert!(f.symlink_metadata().unwrap().file_type().is_symlink());
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    /// auditer 1669994a (T-642): the name of a companion can become a link after it was looked at, so the open file decides.
    #[cfg(unix)]
    #[test]
    fn a_companion_that_is_a_link_is_never_copied() {
        let d = crate::testutil::Scratch::new("fileops", "companion");
        std::fs::write(d.join("private"), b"private").unwrap();
        std::fs::write(d.join("own.xmp"), b"stars").unwrap();
        for (to, link) in [
            ("private", "a.xmp"),
            ("nothing", "b.xmp"),
            ("c.xmp", "c.xmp"),
        ] {
            std::os::unix::fs::symlink(d.join(to), d.join(link)).unwrap();
            let made = d.join("made.xmp");
            assert_eq!(copy_companion(&d.join(link), &made), Ok(false), "{link}");
            assert!(!occupied(&made), "{link}");
        }
        let made = d.join("made.xmp");
        assert_eq!(copy_companion(&d.join("own.xmp"), &made), Ok(true));
        assert_eq!(std::fs::read(&made).unwrap(), b"stars");
        assert!(
            copy_companion(&d.join("own.xmp"), &made).is_err(),
            "never over a file"
        );
        crate::testutil::fifo(&d.join("pipe.xmp"));
        let (tx, rx) = std::sync::mpsc::channel();
        let (pipe, to) = (d.join("pipe.xmp"), d.join("pipe"));
        std::thread::spawn(move || tx.send(copy_companion(&pipe, &to)));
        let said = rx
            .recv_timeout(crate::testutil::PATIENCE)
            .expect("a pipe is not waited for");
        assert!(said.is_err_and(|e| e.contains("not a regular file")));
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
        let Err(NoClobber::Failed(err)) = copy_then_remove(&link, &dst.join("link.png")) else {
            panic!("refused")
        };
        assert!(err.contains("symlink"), "{err}");
        assert!(link.symlink_metadata().is_ok(), "link intact");
        assert!(!dst.join("link.png").exists(), "nothing landed in the bin");
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    /// auditer 4610017f (T-643): a program that saves the file while it is copied keeps what it saved.
    #[test]
    fn a_move_to_another_disk_deletes_only_what_it_copied() {
        let (src, dst) = (scratch(), scratch());
        let from = src.join("a.png");
        let old = || {
            std::fs::write(&from, b"old one").unwrap();
            filetime::set_file_mtime(&from, filetime::FileTime::from_unix_time(1_700_000_000, 0))
                .unwrap();
        };
        let beside = src.join("new");
        let saves: [(&str, &dyn Fn()); 4] = [
            ("written into", &|| {
                std::fs::write(&from, b"new one").unwrap()
            }),
            ("longer, its time set back", &|| {
                let was = std::fs::metadata(&from).unwrap();
                std::fs::write(&from, b"the new one").unwrap();
                let was = filetime::FileTime::from_last_modification_time(&was);
                filetime::set_file_mtime(&from, was).unwrap();
            }),
            ("replaced", &|| {
                std::fs::write(&beside, b"new one").unwrap();
                std::fs::rename(&beside, &from).unwrap();
            }),
            ("gone", &|| std::fs::remove_file(&from).unwrap()),
        ];
        for (i, (how, save)) in saves.iter().enumerate() {
            old();
            let to = dst.join(format!("{i}.png"));
            let Err(NoClobber::Failed(e)) = copy_then_remove_after(&from, &to, save) else {
                panic!("{how}: moved");
            };
            assert!(e.contains("it stays"), "{how}: {e}");
            assert_eq!(std::fs::read(&to).unwrap(), b"old one", "{how}");
            let left = std::fs::read(&from).unwrap_or_default();
            let want: &[u8] = [b"new one" as &[u8], b"the new one", b"new one", b""][i];
            assert_eq!(left, want, "{how}");
        }
        // one that was only read is moved, with its time
        old();
        let to = dst.join("moved.png");
        let read = || drop(std::fs::read(&from).unwrap());
        assert!(copy_then_remove_after(&from, &to, read).is_ok());
        assert!(!from.exists());
        let time =
            filetime::FileTime::from_last_modification_time(&std::fs::metadata(&to).unwrap());
        assert_eq!(time.unix_seconds(), 1_700_000_000);
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn copy_new_removes_partial_dest_on_read_failure() {
        // /proc/self/mem is a regular file whose read fails (EIO) after std has already created `dest`.
        let source = Path::new("/proc/self/mem");
        if !source.exists() {
            return;
        }
        let dst = scratch();
        let dest = dst.join("partial.png");
        let res = copy_new(source, &dest);
        assert!(
            matches!(res, Err(NoClobber::Failed(_))),
            "reading /proc/self/mem must fail"
        );
        assert!(!occupied(&dest), "the partial dest was removed");
        std::fs::remove_dir_all(&dst).unwrap();
    }

    /// auditer 2fd99e97: a copy of a setuid file ran as this user for everybody.
    #[cfg(unix)]
    #[test]
    fn a_copy_keeps_the_rights_and_never_setuid() {
        use crate::testutil::{file_with_mode, mode_of};
        let d = scratch();
        for (name, mode) in [
            ("closed.png", 0o600),
            ("shared.png", 0o664),
            ("suid.png", 0o6755),
        ] {
            file_with_mode(&d.join(name), mode, b"x");
            let to = d.join(format!("copy of {name}"));
            assert!(copy_new(&d.join(name), &to).is_ok());
            assert_eq!(mode_of(&to), mode & 0o777, "{name}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn copy_and_move_never_replace_a_file_that_appeared() {
        // T-030 audit F3: a destination that exists by the time the copy / move runs (it appeared
        // after unique_dest looked) is left exactly as it was.
        let d = scratch();
        let (src, there) = (d.join("a.png"), d.join("taken.png"));
        std::fs::write(&src, b"new").unwrap();
        std::fs::write(&there, b"precious").unwrap();
        assert!(matches!(copy_new(&src, &there), Err(NoClobber::Taken)));
        assert!(matches!(
            move_noclobber(&src, &there),
            Err(NoClobber::Taken)
        ));
        assert_eq!(std::fs::read(&there).unwrap(), b"precious");
        assert_eq!(std::fs::read(&src).unwrap(), b"new", "the source stays");
        let e = move_back(&src, &there).unwrap_err();
        assert!(e.contains("destination exists"), "{e}");
        // and a free name still works, keeping the bytes
        let moved = move_into(&src, &[], &d.join("bin")).unwrap().0;
        assert_eq!(std::fs::read(&moved).unwrap(), b"new");
        assert!(!occupied(&src));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// T-162: the trash places come from the mount table as text and the file's own path.
    #[cfg(target_os = "linux")]
    #[test]
    fn trash_places_read_the_mount_table_and_the_trashinfo_without_a_stat() {
        assert_eq!(
            crate::os::mount_field(br"/mnt/my\040disk\134x\011y"),
            PathBuf::from("/mnt/my disk\\x\ty")
        );
        assert_eq!(crate::os::mount_field(br"/a\04"), PathBuf::from(r"/a\04"));
        let info =
            "[Trash Info]\nPath=/home/user/My%20Photos/a%25b.jpg\nDeletionDate=2026-11-03T05:00:00\n";
        assert_eq!(
            trashinfo_path(info, None),
            Some(PathBuf::from("/home/user/My Photos/a%b.jpg"))
        );
        assert_eq!(
            trashinfo_path("Path=photos/a.jpg\n", Some(Path::new("/media/d"))),
            Some(PathBuf::from("/media/d/photos/a.jpg"))
        );
        assert_eq!(trashinfo_path("Path=/a%2", None), None);
        // a path that does not exist keeps its missing names on its nearest existing parent
        let gone = crate::testutil::temp_root().join("blik-t162-gone/x/y.jpg");
        let base = crate::testutil::temp_root().canonicalize().unwrap();
        assert_eq!(
            canonical_or_parents(&gone),
            Some(base.join("blik-t162-gone/x/y.jpg"))
        );
        // the root mount holds everything; the file's own mount is a prefix of its path
        let top = mount_of(&gone).unwrap();
        assert!(base.starts_with(&top), "{top:?}");
        let places = trash_places(&gone);
        assert!(places.iter().any(|p| p.ends_with("Trash")), "{places:?}");
        assert!(
            places.iter().any(|p| p
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(".Trash-"))),
            "{places:?}"
        );
    }

    /// T-575: the kernel's rename never replaces, not even a link that leads nowhere.
    #[cfg(unix)]
    #[test]
    fn rename_if_free_takes_only_a_free_name() {
        let d = crate::testutil::Scratch::new("fileops", "free");
        let (a, b, link) = (d.join("a"), d.join("b"), d.join("link"));
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        std::os::unix::fs::symlink(d.join("nowhere"), &link).unwrap();
        for taken in [&b, &link] {
            let e = rename_if_free(&a, taken).unwrap_err();
            assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        }
        rename_if_free(&a, &d.join("c")).unwrap();
        assert_eq!(
            (std::fs::read(d.join("c")).unwrap(), a.exists()),
            (b"a".to_vec(), false)
        );
        assert_eq!(std::fs::read(&b).unwrap(), b"b");
    }

    /// T-575: a drive from elsewhere can bring a trash that is none.
    /// T-621: a trash on another disk. The crate's way back left an empty file where the photo was, and the photo in the
    /// trash; the next undo found the place taken.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_comes_back_from_a_trash_on_another_disk() {
        let d = crate::testutil::Scratch::new("fileops", "far-trash");
        let trash = PathBuf::from(format!("/dev/shm/blik-far-trash-{}", std::process::id()));
        for part in ["files", "info"] {
            std::fs::create_dir_all(trash.join(part)).unwrap();
        }
        std::fs::write(trash.join("files/a.jpg"), b"photo").unwrap();
        let info = trash.join("info/a.jpg.trashinfo");
        std::fs::write(&info, b"[Trash Info]").unwrap();
        let id = TrashId::of(info.clone()).unwrap();
        let back = d.join("folder/a.jpg");
        let done = restore_trashed(&id, &back);
        let left = info.exists() || trash.join("files/a.jpg").exists();
        crate::testutil::remove_tree(&trash);
        done.unwrap();
        assert_eq!(std::fs::read(&back).unwrap(), b"photo");
        assert!(!left, "nothing stays in the trash");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_drive_s_trash_is_the_user_s_own() {
        use std::os::unix::fs::{symlink, DirBuilderExt};
        // SAFETY: getuid has no preconditions and cannot fail
        let me = unsafe { libc::getuid() };
        let d = crate::testutil::Scratch::new("fileops", "drive");
        let own = |top: &Path| top.join(format!(".Trash-{me}"));
        let all = |top: &Path| top.join(".Trash").join(me.to_string());
        let folder = |p: PathBuf, mode: u32| {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(mode)
                .create(p)
                .unwrap();
        };
        // nothing there yet: the first delete makes it
        assert_eq!(drive_trash(&d.join("new"), me), [own(&d.join("new"))]);
        // the shared one counts with its sticky bit alone
        folder(d.join("sticky/.Trash"), 0o1700);
        assert_eq!(
            drive_trash(&d.join("sticky"), me),
            [all(&d.join("sticky")), own(&d.join("sticky"))]
        );
        folder(d.join("plain/.Trash"), 0o700);
        assert_eq!(drive_trash(&d.join("plain"), me), [own(&d.join("plain"))]);
        // a link, or another's
        folder(d.join("link"), 0o700);
        symlink(d.join("sticky/.Trash"), d.join("link/.Trash")).unwrap();
        symlink(d.join("plain"), own(&d.join("link"))).unwrap();
        assert!(drive_trash(&d.join("link"), me).is_empty());
        folder(d.join("other").join(format!(".Trash-{}", me + 1)), 0o700);
        assert!(drive_trash(&d.join("other"), me + 1).is_empty());
    }
}
