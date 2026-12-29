//! Undo for on-disk edits (DESIGN sec 5 "Undo for destructive edits", D-048, D-053).
//!
//! Before an edit's new bytes replace the file, the original goes somewhere it can come back from -
//! the store `[edit] undo` names:
//! - `trash` (default): the original moves to the XDG trash (a rename on the same filesystem, no
//!   copy) and the new bytes take its place. Undo sends the EDITED file to the trash too (undo never
//!   deletes) and restores the trash item recorded at edit time - by its id, not "the newest item
//!   for this path", which after the first step would be the edited file. A refused trash refuses
//!   the edit: the file stays as it was.
//! - `memory`: the original bytes stay in RAM until the next edit or quit, capped by `[edit]
//!   undo_memory_mb`; a bigger file refuses the edit (no silent edit-without-undo).
//! - `off`: no store, no undo.
//!
//! A lossless rotate / flip keeps its original the same way (D-108): turning the file back gave the
//! same picture but not the same bytes. Records of the old inverse kind (persisted by 0.6.22 and
//! older) still undo by turning back.
//!
//! One record at a time (single-level, shared with cull undo in the app). Trash and inverse records
//! persist in `<state dir>/edit-undo.toml`, so `u` still works after a restart; every undo first
//! checks the file is still the one the edit wrote (size + mtime) and refuses otherwise.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::edit::Orient;
use crate::fileops::TrashId;

/// Built-in `[edit] undo_memory_mb`.
pub const DEFAULT_UNDO_MEMORY_MB: usize = 512;

/// Where a destructive edit keeps the original (`[edit] undo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoMode {
    Trash,
    Memory,
    Off,
}

impl FromStr for UndoMode {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "trash" => Ok(UndoMode::Trash),
            "memory" => Ok(UndoMode::Memory),
            "off" => Ok(UndoMode::Off),
            other => Err(format!("undo '{other}' is not one of trash | memory | off")),
        }
    }
}

/// The `[edit] undo` + `[edit] undo_memory_mb` pair an edit runs under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UndoPolicy {
    pub mode: UndoMode,
    pub memory_cap_bytes: u64,
}

impl UndoPolicy {
    /// No store, no record (the plain write-back of v0.6.0; what the non-undo entry points use).
    pub const OFF: UndoPolicy = UndoPolicy {
        mode: UndoMode::Off,
        memory_cap_bytes: 0,
    };

    pub fn new(mode: UndoMode, memory_mb: usize) -> UndoPolicy {
        UndoPolicy {
            mode,
            memory_cap_bytes: memory_mb as u64 * 1024 * 1024,
        }
    }
}

/// Size + mtime of a file: how undo tells "still the file the edit wrote" from "changed since".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub len: u64,
    pub mtime_s: i64,
    pub mtime_ns: u32,
}

impl Stamp {
    pub fn of(path: &Path) -> Result<Stamp, String> {
        let meta = std::fs::metadata(path).map_err(|e| format!("stat {}: {e}", path.display()))?;
        let mtime = filetime::FileTime::from_last_modification_time(&meta);
        Ok(Stamp {
            len: meta.len(),
            mtime_s: mtime.unix_seconds(),
            mtime_ns: mtime.nanoseconds(),
        })
    }

    fn set_mtime(&self, path: &Path) {
        // Best-effort, like the edit path: a filesystem that cannot set times still has the bytes.
        #[expect(
            let_underscore_drop,
            reason = "best-effort: a filesystem without settable times keeps the bytes"
        )]
        let _ = filetime::set_file_mtime(
            path,
            filetime::FileTime::from_unix_time(self.mtime_s, self.mtime_ns),
        );
    }
}

/// One undoable edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditUndo {
    /// The original is the trash item `trash_id`.
    Trash {
        path: PathBuf,
        trash_id: TrashId,
        edited: Stamp,
    },
    /// The original bytes and mtime, in RAM (never persisted).
    Memory {
        path: PathBuf,
        original: Vec<u8>,
        original_stamp: Stamp,
        edited: Stamp,
    },
    /// A lossless rotate / flip: undo applies the inverse of `extra` (the view rotation + op the
    /// edit baked in on top of upright).
    Inverse {
        path: PathBuf,
        extra: Orient,
        keep_mtime: bool,
        edited: Stamp,
    },
}

impl EditUndo {
    pub fn path(&self) -> &Path {
        match self {
            EditUndo::Trash { path, .. }
            | EditUndo::Memory { path, .. }
            | EditUndo::Inverse { path, .. } => path,
        }
    }

    /// Whether the file is still exactly what the edit wrote and the other version is still there (an undo can still work).
    pub fn still_matches(&self) -> bool {
        let kept = match self {
            EditUndo::Trash { trash_id, .. } => trash_id.holds(),
            EditUndo::Memory { .. } | EditUndo::Inverse { .. } => true,
        };
        kept && Stamp::of(self.path()).ok() == Some(self.edited())
    }

    fn edited(&self) -> Stamp {
        match self {
            EditUndo::Trash { edited, .. }
            | EditUndo::Memory { edited, .. }
            | EditUndo::Inverse { edited, .. } => *edited,
        }
    }
}

/// The trash operations edit undo needs. The real one is [`SystemTrash`]; unit tests use a folder.
pub trait TrashBin {
    /// Move `path` to the trash; return the id of the item it became.
    fn trash(&self, path: &Path) -> Result<TrashId, String>;
    /// Put the item `id` back at `original`, where it came from (refuses an occupied original).
    fn restore(&self, id: &TrashId, original: &Path) -> Result<(), String>;
}

/// The XDG trash, through the `trash` crate (the same trash cull uses, `fileops::trash`).
pub struct SystemTrash;

impl TrashBin for SystemTrash {
    fn trash(&self, path: &Path) -> Result<TrashId, String> {
        match crate::fileops::trash_with_id(path)? {
            Some(id) => Ok(id),
            None => {
                // Trashed, but the item cannot be told apart: put the original back (slow, rare) so
                // the edit can be refused with the file where it was.
                let back = crate::fileops::untrash(path);
                Err(format!(
                    "trash {}: cannot tell which trash item it became{}",
                    path.display(),
                    if back.is_ok() {
                        ""
                    } else {
                        " - the original is in the trash"
                    }
                ))
            }
        }
    }

    fn restore(&self, id: &TrashId, original: &Path) -> Result<(), String> {
        crate::fileops::restore_trashed(id, original)
    }
}

/// A trash that refuses everything: for the plain (no-undo) entry points, which never reach it.
pub struct NoTrash;

impl TrashBin for NoTrash {
    fn trash(&self, path: &Path) -> Result<TrashId, String> {
        Err(format!("trash {}: not used without undo", path.display()))
    }
    fn restore(&self, _: &TrashId, _: &Path) -> Result<(), String> {
        Err("nothing to restore".into())
    }
}

/// Where an edit's bytes go: the undo policy, the trash, and the record the write leaves behind.
pub(crate) struct Sink<'a> {
    policy: UndoPolicy,
    bin: &'a dyn TrashBin,
    pub(crate) record: Option<EditUndo>,
}

impl<'a> Sink<'a> {
    pub(crate) fn new(policy: UndoPolicy, bin: &'a dyn TrashBin) -> Sink<'a> {
        Sink {
            policy,
            bin,
            record: None,
        }
    }

    /// Replace `path` with `bytes` (atomically: tmp beside it + rename), keeping the original where
    /// the policy says. Every failure leaves the file as it was and removes the tmp. A lossless
    /// rotate / flip keeps its original too (D-108): turning the file back gives the same picture
    /// but not the same bytes, so undo restores the original instead. Behind a link the file it leads to is the one that
    /// changes ([`real_file`]); the record names the link.
    pub(crate) fn commit(
        &mut self,
        path: &Path,
        bytes: &[u8],
        keep_mtime: bool,
    ) -> Result<(), String> {
        let done = self.commit_inner(path, bytes, keep_mtime);
        // a kept mtime would let the cached thumbnail pass for the new picture (T-015, D-112)
        forget_thumbs(path);
        done
    }

    fn commit_inner(&mut self, name: &Path, bytes: &[u8], keep_mtime: bool) -> Result<(), String> {
        self.record = None;
        let path = &real_file(name);
        match self.policy.mode {
            UndoMode::Off => overwrite_atomic(path, bytes, keep_mtime),
            UndoMode::Memory => {
                let original_stamp = Stamp::of(path)?;
                if original_stamp.len > self.policy.memory_cap_bytes {
                    return Err(format!(
                        "{} MiB is over [edit] undo_memory_mb = {} - file kept as is (raise the cap, \
                         or [edit] undo = \"trash\")",
                        original_stamp.len.div_ceil(1024 * 1024),
                        self.policy.memory_cap_bytes / (1024 * 1024)
                    ));
                }
                let original = crate::os::read_file(path)
                    .map_err(|e| format!("read {}: {e}", path.display()))?;
                overwrite_atomic(path, bytes, keep_mtime)?;
                self.record = Some(EditUndo::Memory {
                    path: absolute(name),
                    original,
                    original_stamp,
                    edited: Stamp::of(path)?,
                });
                Ok(())
            }
            UndoMode::Trash => {
                let original_stamp = Stamp::of(path)?;
                let tmp = write_tmp(path, bytes)?;
                let id = match self.bin.trash(path) {
                    Ok(id) => id,
                    Err(e) => {
                        crate::besteffort::remove_file(&tmp);
                        return Err(format!(
                            "{e} - file kept as is (no trash here: set [edit] undo = \"memory\" \
                             or \"off\")"
                        ));
                    }
                };
                if let Err(e) = std::fs::rename(&tmp, path) {
                    crate::besteffort::remove_file(&tmp);
                    let back = self.bin.restore(&id, path);
                    return Err(match back {
                        Ok(()) => format!("rename to {}: {e} - original restored", path.display()),
                        Err(b) => format!(
                            "rename to {}: {e}; restoring the original failed ({b}) - it is in \
                             the trash",
                            path.display()
                        ),
                    });
                }
                if keep_mtime {
                    original_stamp.set_mtime(path);
                }
                self.record = Some(EditUndo::Trash {
                    path: absolute(name),
                    trash_id: id,
                    edited: Stamp::of(path)?,
                });
                Ok(())
            }
        }
    }
}

/// The file an edit of `path` changes: the one it leads to when `path` is a link (D-517). The edited picture took the link's
/// place before, and the file stayed as it was (T-621).
fn real_file(path: &Path) -> PathBuf {
    let link = path.symlink_metadata().is_ok_and(|m| m.is_symlink());
    let real = link.then(|| path.canonicalize().ok()).flatten();
    real.unwrap_or_else(|| path.to_path_buf())
}

/// What a write to `path` adds to its message when that is a link: which file changed (D-517). Else nothing.
pub(crate) fn link_words(path: &Path) -> String {
    let real = real_file(path);
    if real == path {
        return String::new();
    }
    let dir = real.parent().unwrap_or(&real).display();
    format!("; it is a link: the file in {dir} changed")
}

fn forget_thumbs(path: &Path) {
    crate::thumb_cache::forget(path);
    let real = real_file(path);
    if real != path {
        crate::thumb_cache::forget(&real);
    }
}

/// The record keeps an absolute path: it is persisted and read back by a later process, maybe started
/// in another directory (and the trash stores absolute originals).
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The edited bytes beside the original as `<name>.blik-tmp`, created new and synced to disk before
/// the rename puts them in the original's place (T-030 audit F4). Without the sync a power cut right
/// after the rename can leave an EMPTY file where the photo was on filesystems without ext4's
/// rename heuristic (exFAT camera cards), and with undo "memory" / "off" there is no other copy. A
/// leftover tmp of that name (a crash mid-edit) is refused, never overwritten. It has the original's rights.
fn write_tmp(path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".blik-tmp");
    let tmp = path.with_file_name(tmp_name);
    let mut open = std::fs::OpenOptions::new();
    let f = match crate::os::private(open.write(true).create_new(true)).open(&tmp) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(format!(
                "{} exists (left by an earlier crash?) - remove it, then edit again",
                tmp.display()
            ))
        }
        Err(e) => return Err(format!("create {}: {e}", tmp.display())),
    };
    let rights = || crate::os::give_rights(&std::fs::metadata(path)?, &f);
    if let Err(e) = rights()
        .and_then(|()| (&f).write_all(bytes))
        .and_then(|()| crate::os::sync(&f))
    {
        drop(f);
        crate::besteffort::remove_file(&tmp);
        return Err(format!("write {}: {e}", tmp.display()));
    }
    Ok(tmp)
}

/// Overwrite `path` atomically with `bytes`: write `<name>.blik-tmp` beside it, rename over, and
/// restore the pre-write mtime when `keep_mtime`. The tmp file is removed on any failure.
pub(crate) fn overwrite_atomic(path: &Path, bytes: &[u8], keep_mtime: bool) -> Result<(), String> {
    let before = Stamp::of(path)?;
    let tmp = write_tmp(path, bytes)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        crate::besteffort::remove_file(&tmp);
        return Err(format!("rename to {}: {e}", path.display()));
    }
    if keep_mtime {
        before.set_mtime(path);
    }
    Ok(())
}

/// Undo `rec` - or, with `redo`, apply a record this function returned earlier. Refuses unless the file
/// is still exactly what the last step left (size + mtime); then swaps in the other version (trash /
/// memory) or turns the file (inverse). Returns the status message and the REVERSE record: after an
/// undo it is the redo, after a redo the undo again (D-061) - the same three shapes serve both ways.
pub fn undo(rec: &EditUndo, bin: &dyn TrashBin, redo: bool) -> Result<(String, EditUndo), String> {
    let done = undo_inner(rec, bin, redo);
    forget_thumbs(rec.path());
    done
}

fn undo_inner(
    rec: &EditUndo,
    bin: &dyn TrashBin,
    redo: bool,
) -> Result<(String, EditUndo), String> {
    let (verb, back, other) = if redo {
        ("redo", "edited", "original")
    } else {
        ("undo", "original", "edited")
    };
    let path = rec.path();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let now = Stamp::of(path).map_err(|_| format!("{verb}: {name} is gone - nothing restored"))?;
    if now != rec.edited() {
        return Err(format!(
            "{verb}: {name} changed since the edit - refused, file kept as is"
        ));
    }
    match rec {
        EditUndo::Trash { trash_id, .. } => {
            // before anything moves: an emptied trash gave its place to another file, or to none (T-621)
            if !trash_id.holds() {
                return Err(format!(
                    "{verb}: the {back} {name} is not in the trash any more - file kept as is"
                ));
            }
            let real = &real_file(path);
            let current_id = bin
                .trash(real)
                .map_err(|e| format!("{verb}: {e} - file kept as is"))?;
            bin.restore(trash_id, real)
                .map_err(|e| match bin.restore(&current_id, real) {
                    Ok(()) => format!("{verb}: {e} - file kept as is"),
                    Err(_) => format!(
                        "{verb}: {e}; the {other} {name} is in the trash too - restore it from there"
                    ),
                })?;
            let reverse = EditUndo::Trash {
                path: path.to_path_buf(),
                trash_id: current_id,
                edited: Stamp::of(path)?,
            };
            Ok((
                format!(
                    "{verb}: {back} {name} back from the trash (the {other} one is in the trash)"
                ),
                reverse,
            ))
        }
        EditUndo::Memory {
            original,
            original_stamp,
            ..
        } => {
            let current = crate::os::read_file(path)
                .map_err(|e| format!("{verb}: read {}: {e}", path.display()))?;
            let real = &real_file(path);
            overwrite_atomic(real, original, false)?;
            original_stamp.set_mtime(real);
            let reverse = EditUndo::Memory {
                path: path.to_path_buf(),
                original: current,
                original_stamp: now,
                edited: Stamp::of(path)?,
            };
            Ok((format!("{verb}: {back} {name} restored"), reverse))
        }
        EditUndo::Inverse {
            extra, keep_mtime, ..
        } => {
            crate::edit::write_inverse(path, *extra, *keep_mtime)?;
            let reverse = EditUndo::Inverse {
                path: path.to_path_buf(),
                extra: extra.inverse(),
                keep_mtime: *keep_mtime,
                edited: Stamp::of(path)?,
            };
            Ok((format!("{verb}: {name} turned on disk (lossless)"), reverse))
        }
    }
}

/// Undo (or redo) a bulk write (T-046): every record, newest first. Returns the status line, the
/// reverse records (for the other direction) and the records that failed while their file is
/// still exactly as the edit left it (worth keeping for a retry).
pub fn undo_all(
    recs: &[EditUndo],
    bin: &dyn TrashBin,
    redo: bool,
    progress: &dyn Fn(),
) -> (String, Vec<EditUndo>, Vec<EditUndo>) {
    let (mut reverses, mut retry, mut errors) = (Vec::new(), Vec::new(), Vec::new());
    for rec in recs.iter().rev() {
        match undo(rec, bin, redo) {
            Ok((_, reverse)) => reverses.push(reverse),
            Err(e) => {
                if rec.still_matches() {
                    retry.push(rec.clone());
                }
                errors.push(e);
            }
        }
        progress();
    }
    // Keep the original order, so a redo walks the files as the first run did.
    reverses.reverse();
    retry.reverse();
    let verb = if redo { "redo" } else { "undo" };
    let mut msg = format!("{verb}: {} of {} files back", reverses.len(), recs.len());
    if let Some(first) = errors.first() {
        msg.push_str(&format!(" ({} failed: {first})", errors.len()));
    }
    (msg, reverses, retry)
}

/// Bytes a record holds in RAM (memory mode); 0 for the others. The history caps their sum (D-061).
pub fn memory_bytes(rec: &EditUndo) -> u64 {
    match rec {
        EditUndo::Memory { original, .. } => original.len() as u64,
        _ => 0,
    }
}

// --- the persisted record -------------------------------------------------------------------------

/// `<state dir>/edit-undo.toml`.
pub fn record_file() -> Option<PathBuf> {
    crate::config::state_dir().map(|d| d.join("edit-undo.toml"))
}

/// Remember `rec` across restarts (trash + inverse records; a memory record cannot outlive the
/// process, so it clears the file instead - an older record must not come back after it, nor after
/// one that could not be written, T-594).
pub fn save(rec: &EditUndo) -> Result<(), String> {
    let file = record_file().ok_or("no state directory (HOME unset?)")?;
    save_to(&file, rec)
}

/// Forget the persisted record (used, superseded by a cull op, or memory-mode).
pub fn clear() {
    if let Some(file) = record_file() {
        crate::besteffort::remove_file(&file);
    }
}

/// The persisted record, if any and readable. A damaged file is ignored (never an error: a viewer
/// must open).
pub fn load() -> Option<EditUndo> {
    load_from(&record_file()?)
}

fn save_to(file: &Path, rec: &EditUndo) -> Result<(), String> {
    let saved = write_record(file, rec);
    if saved.is_err() {
        crate::besteffort::remove_file(file);
    }
    saved
}

fn write_record(file: &Path, rec: &EditUndo) -> Result<(), String> {
    let mut t = toml::Table::new();
    let path_str = rec
        .path()
        .to_str()
        .ok_or("a non-UTF-8 path is not persisted (undo works until quit)")?;
    t.insert("path".into(), path_str.into());
    let edited = rec.edited();
    t.insert("len".into(), toml::Value::Integer(edited.len as i64));
    t.insert("mtime_s".into(), toml::Value::Integer(edited.mtime_s));
    t.insert(
        "mtime_ns".into(),
        toml::Value::Integer(edited.mtime_ns as i64),
    );
    match rec {
        EditUndo::Trash { trash_id, .. } => {
            t.insert("kind".into(), "trash".into());
            let at = trash_id
                .at
                .to_str()
                .ok_or("the trash's path is not UTF-8")?;
            t.insert("trash_id".into(), at.into());
            t.insert("trash_mark".into(), trash_id.mark.as_str().into());
        }
        EditUndo::Inverse {
            extra, keep_mtime, ..
        } => {
            t.insert("kind".into(), "inverse".into());
            t.insert("flip".into(), extra.flip.into());
            t.insert(
                "quarters".into(),
                toml::Value::Integer(extra.quarters as i64),
            );
            t.insert("keep_mtime".into(), (*keep_mtime).into());
        }
        EditUndo::Memory { .. } => {
            crate::besteffort::remove_file(file);
            return Ok(());
        }
    }
    let body = format!(
        "# blik: the last on-disk edit, so `u` can undo it after a restart (cleared when used).\n{}",
        toml::to_string(&t).map_err(|e| e.to_string())?
    );
    crate::os::replace_private(file, &body)
}

fn load_from(file: &Path) -> Option<EditUndo> {
    let text = crate::os::read_text(file).ok()?;
    let t = toml::from_str::<toml::Table>(&text).ok()?;
    let int = |k: &str| t.get(k).and_then(|v| v.as_integer());
    let path = PathBuf::from(t.get("path")?.as_str()?);
    let edited = Stamp {
        len: u64::try_from(int("len")?).ok()?,
        mtime_s: int("mtime_s")?,
        mtime_ns: u32::try_from(int("mtime_ns")?).ok()?,
    };
    match t.get("kind")?.as_str()? {
        "trash" => Some(EditUndo::Trash {
            path,
            trash_id: TrashId {
                at: t.get("trash_id")?.as_str()?.into(),
                mark: t.get("trash_mark")?.as_str()?.to_string(),
            },
            edited,
        }),
        "inverse" => Some(EditUndo::Inverse {
            path,
            extra: Orient {
                flip: t.get("flip")?.as_bool()?,
                quarters: u8::try_from(int("quarters")?).ok()? % 4,
            },
            keep_mtime: t.get("keep_mtime")?.as_bool()?,
            edited,
        }),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A trash in a plain folder: `trash` moves the file in under a fresh id, `restore` moves it back
    /// and refuses an occupied original (the real crate's RestoreCollision).
    pub(crate) struct FolderTrash {
        dir: PathBuf,
        items: RefCell<Vec<TrashId>>,
        pub(crate) refuse: bool,
    }

    impl FolderTrash {
        pub(crate) fn new(dir: &Path) -> FolderTrash {
            for part in ["files", "info"] {
                std::fs::create_dir_all(dir.join(part)).unwrap();
            }
            FolderTrash {
                dir: dir.to_path_buf(),
                items: RefCell::new(Vec::new()),
                refuse: false,
            }
        }

        pub(crate) fn len(&self) -> usize {
            self.items.borrow().len()
        }
    }

    impl TrashBin for FolderTrash {
        fn trash(&self, path: &Path) -> Result<TrashId, String> {
            if self.refuse {
                return Err(format!(
                    "trash {}: no trash on this filesystem",
                    path.display()
                ));
            }
            let name = format!("item{}", self.items.borrow().len());
            let file = self.dir.join("files").join(&name);
            let note = self.dir.join("info").join(format!("{name}.trashinfo"));
            std::fs::write(&note, path.display().to_string()).map_err(|e| e.to_string())?;
            std::fs::rename(path, &file).map_err(|e| e.to_string())?;
            // the entry is the note on Linux, the file elsewhere
            let at = if cfg!(any(windows, target_os = "macos")) {
                file
            } else {
                note
            };
            let id = TrashId::of(at).ok_or("no item")?;
            self.items.borrow_mut().push(id.clone());
            Ok(id)
        }

        fn restore(&self, id: &TrashId, orig: &Path) -> Result<(), String> {
            let nth = self.items.borrow().iter().position(|i| i == id);
            let nth = nth.ok_or("not in the trash")?;
            let file = self.dir.join("files").join(format!("item{nth}"));
            crate::fileops::rename_noclobber(&file, orig)
        }
    }

    pub(crate) fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-edit-undo-{name}-{}", std::process::id()));
        crate::testutil::remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn old_mtime(path: &Path) {
        filetime::set_file_mtime(path, filetime::FileTime::from_unix_time(1_600_000_000, 0))
            .unwrap();
    }

    #[test]
    fn undo_mode_parses() {
        assert_eq!("Trash".parse::<UndoMode>(), Ok(UndoMode::Trash));
        assert_eq!(" memory ".parse::<UndoMode>(), Ok(UndoMode::Memory));
        assert_eq!("off".parse::<UndoMode>(), Ok(UndoMode::Off));
        assert!("bin".parse::<UndoMode>().is_err());
    }

    #[test]
    fn trash_round_trip_restores_bytes_and_mtime_and_trashes_the_edit() {
        let d = scratch("trash");
        let f = d.join("a.jpg");
        std::fs::write(&f, b"original").unwrap();
        old_mtime(&f);
        let before = Stamp::of(&f).unwrap();
        let bin = FolderTrash::new(&d.join("bin"));
        let mut sink = Sink::new(UndoPolicy::new(UndoMode::Trash, 1), &bin);
        sink.commit(&f, b"cropped", false).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"cropped");
        let rec = sink.record.take().unwrap();
        assert!(matches!(rec, EditUndo::Trash { .. }));
        undo(&rec, &bin, false).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"original");
        assert_eq!(Stamp::of(&f).unwrap(), before);
        assert_eq!(
            bin.len(),
            2,
            "the edited version went to the trash, nothing deleted"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn undo_redo_undo_swaps_versions_both_stores() {
        for mode in [UndoMode::Trash, UndoMode::Memory] {
            let d = scratch(&format!("redo-{mode:?}"));
            let f = d.join("a.jpg");
            std::fs::write(&f, b"original").unwrap();
            old_mtime(&f);
            let original = Stamp::of(&f).unwrap();
            let bin = FolderTrash::new(&d.join("bin"));
            let mut sink = Sink::new(UndoPolicy::new(mode, 1), &bin);
            sink.commit(&f, b"cropped", false).unwrap();
            let edited = Stamp::of(&f).unwrap();
            let rec = sink.record.take().unwrap();
            let (msg, redo) = undo(&rec, &bin, false).unwrap();
            assert!(msg.starts_with("undo:"), "{msg}");
            assert_eq!(std::fs::read(&f).unwrap(), b"original");
            assert_eq!(Stamp::of(&f).unwrap(), original);
            let (msg, again) = undo(&redo, &bin, true).unwrap();
            assert!(msg.starts_with("redo:"), "{msg}");
            assert_eq!(std::fs::read(&f).unwrap(), b"cropped");
            assert_eq!(
                Stamp::of(&f).unwrap(),
                edited,
                "{mode:?}: the edited mtime comes back too"
            );
            undo(&again, &bin, false).unwrap();
            assert_eq!(std::fs::read(&f).unwrap(), b"original");
            assert_eq!(Stamp::of(&f).unwrap(), original);
            std::fs::remove_dir_all(&d).unwrap();
        }
    }

    #[test]
    fn refused_trash_refuses_the_edit_and_leaves_the_file() {
        let d = scratch("refuse");
        let f = d.join("a.png");
        std::fs::write(&f, b"original").unwrap();
        let mut bin = FolderTrash::new(&d.join("bin"));
        bin.refuse = true;
        let mut sink = Sink::new(UndoPolicy::new(UndoMode::Trash, 1), &bin);
        let err = sink.commit(&f, b"cropped", false).unwrap_err();
        assert!(
            err.contains("file kept as is") && err.contains("[edit] undo"),
            "{err}"
        );
        assert_eq!(std::fs::read(&f).unwrap(), b"original");
        assert!(!d.join("a.png.blik-tmp").exists());
        assert!(sink.record.is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn memory_round_trip_and_cap() {
        let d = scratch("memory");
        let f = d.join("a.jpg");
        std::fs::write(&f, b"original").unwrap();
        old_mtime(&f);
        let before = Stamp::of(&f).unwrap();
        let bin = FolderTrash::new(&d.join("bin"));
        let mut sink = Sink::new(UndoPolicy::new(UndoMode::Memory, 1), &bin);
        sink.commit(&f, b"cropped", false).unwrap();
        let rec = sink.record.take().unwrap();
        undo(&rec, &bin, false).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"original");
        assert_eq!(Stamp::of(&f).unwrap(), before);
        assert_eq!(bin.len(), 0, "memory mode never touches the trash");

        // Over the cap: refused, file untouched.
        let big = d.join("big.jpg");
        std::fs::write(&big, vec![0u8; 2 * 1024 * 1024]).unwrap();
        let err = sink.commit(&big, b"cropped", false).unwrap_err();
        assert!(
            err.contains("undo_memory_mb = 1") && err.contains("kept as is"),
            "{err}"
        );
        assert_eq!(std::fs::metadata(&big).unwrap().len(), 2 * 1024 * 1024);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn off_writes_without_a_record() {
        let d = scratch("off");
        let f = d.join("a.jpg");
        std::fs::write(&f, b"original").unwrap();
        let bin = FolderTrash::new(&d.join("bin"));
        let mut sink = Sink::new(UndoPolicy::OFF, &bin);
        sink.commit(&f, b"cropped", false).unwrap();
        assert!(sink.record.is_none());
        assert_eq!(std::fs::read(&f).unwrap(), b"cropped");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn changed_or_occupied_file_refuses_undo() {
        let d = scratch("changed");
        let f = d.join("a.jpg");
        std::fs::write(&f, b"original").unwrap();
        let bin = FolderTrash::new(&d.join("bin"));
        let mut sink = Sink::new(UndoPolicy::new(UndoMode::Trash, 1), &bin);
        sink.commit(&f, b"cropped", false).unwrap();
        let rec = sink.record.take().unwrap();
        // Something else now sits at the path (another tool wrote it): D-019, never overwrite it.
        std::fs::write(&f, b"someone else's file").unwrap();
        let err = undo(&rec, &bin, false).unwrap_err();
        assert!(err.contains("changed since the edit"), "{err}");
        assert_eq!(std::fs::read(&f).unwrap(), b"someone else's file");
        // Gone entirely: refused too, nothing restored.
        std::fs::remove_file(&f).unwrap();
        assert!(undo(&rec, &bin, false).unwrap_err().contains("is gone"));
        assert!(!f.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn record_survives_a_reload_and_memory_clears_it() {
        let d = scratch("persist");
        let file = d.join("state/edit-undo.toml");
        let edited = Stamp {
            len: 7,
            mtime_s: 1_700_000_000,
            mtime_ns: 123,
        };
        let trash = EditUndo::Trash {
            path: d.join("a b.jpg"),
            trash_id: TrashId {
                at: "/home/user/.local/share/Trash/info/a b.jpg.trashinfo".into(),
                mark: "81:1700000000.000000005 7:1700000000.000000123".into(),
            },
            edited,
        };
        save_to(&file, &trash).unwrap();
        assert_eq!(load_from(&file), Some(trash));
        let inverse = EditUndo::Inverse {
            path: d.join("c.png"),
            extra: Orient {
                flip: true,
                quarters: 3,
            },
            keep_mtime: true,
            edited,
        };
        save_to(&file, &inverse).unwrap();
        assert_eq!(load_from(&file), Some(inverse));
        let memory = EditUndo::Memory {
            path: d.join("c.png"),
            original: vec![1, 2],
            original_stamp: edited,
            edited,
        };
        save_to(&file, &memory).unwrap();
        assert_eq!(load_from(&file), None, "a memory record is never persisted");
        std::fs::write(&file, "kind = 'trash'\n").unwrap();
        assert_eq!(load_from(&file), None, "a damaged record is ignored");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// T-594: an edit that cannot be written down left the one before it in the file, and `u` undid that after a restart.
    #[cfg(unix)]
    #[test]
    fn an_edit_that_cannot_be_kept_takes_the_older_record_with_it() {
        use std::os::unix::ffi::OsStrExt;
        let d = scratch("persist-bytes");
        let file = d.join("state/edit-undo.toml");
        let of = |name: &[u8]| EditUndo::Trash {
            path: d.join(std::ffi::OsStr::from_bytes(name)),
            trash_id: TrashId {
                at: "/trash/info/a.jpg.trashinfo".into(),
                mark: "1:2.3".into(),
            },
            edited: Stamp {
                len: 7,
                mtime_s: 1_700_000_000,
                mtime_ns: 123,
            },
        };
        save_to(&file, &of(b"a.jpg")).unwrap();
        assert!(load_from(&file).is_some());
        assert!(save_to(&file, &of(b"\xff.jpg")).is_err());
        assert_eq!(load_from(&file), None);
        crate::testutil::remove_tree(&d);
    }

    /// auditer 41588a94: a private photo was open to all after an edit.
    #[cfg(unix)]
    #[test]
    fn an_edited_file_keeps_its_rights() {
        use crate::testutil::{file_with_mode, mode_of};
        let d = scratch("rights");
        for (name, mode) in [
            ("closed.jpg", 0o600),
            ("open.jpg", 0o664),
            ("odd.jpg", 0o4755),
        ] {
            let f = d.join(name);
            file_with_mode(&f, mode, b"original");
            overwrite_atomic(&f, b"edited", false).unwrap();
            assert_eq!(std::fs::read(&f).unwrap(), b"edited");
            assert_eq!(mode_of(&f), mode & 0o777, "{name}");
        }
        crate::testutil::remove_tree(&d);
    }

    /// T-621 (D-517): an edit through a link put a plain file in the link's place, and the picture it led to stayed as it was.
    #[cfg(unix)]
    #[test]
    fn an_edit_through_a_link_changes_the_file_behind_it() {
        for mode in [UndoMode::Trash, UndoMode::Memory, UndoMode::Off] {
            let d = scratch(&format!("link-{mode:?}"));
            let (real, link) = (d.join("real.jpg"), d.join("link.jpg"));
            std::fs::write(&real, b"original").unwrap();
            std::os::unix::fs::symlink("real.jpg", &link).unwrap();
            let bin = FolderTrash::new(&d.join("bin"));
            let mut sink = Sink::new(UndoPolicy::new(mode, 1), &bin);
            sink.commit(&link, b"edited", false).unwrap();
            let led = |what: &[u8]| {
                assert!(link.symlink_metadata().unwrap().is_symlink(), "{mode:?}");
                assert_eq!(std::fs::read(&real).unwrap(), what, "{mode:?}");
            };
            led(b"edited");
            if let Some(rec) = sink.record.take() {
                let (_, redo) = undo(&rec, &bin, false).unwrap();
                led(b"original");
                undo(&redo, &bin, true).unwrap();
                led(b"edited");
            }
            crate::testutil::remove_tree(&d);
        }
    }

    #[test]
    fn a_leftover_tmp_is_refused_and_kept() {
        let d = scratch("leftover");
        let f = d.join("p.jpg");
        std::fs::write(&f, b"original").unwrap();
        std::fs::write(d.join("p.jpg.blik-tmp"), b"someone's").unwrap();
        let e = overwrite_atomic(&f, b"edited", false).unwrap_err();
        assert!(e.contains("exists"), "{e}");
        assert_eq!(std::fs::read(&f).unwrap(), b"original");
        assert_eq!(
            std::fs::read(d.join("p.jpg.blik-tmp")).unwrap(),
            b"someone's"
        );
        crate::testutil::remove_tree(&d);
    }
}
