//! Cull orchestration: trash / permanent-delete / move / copy over the mutable `Playlist`, plus single-level
//! undo. It acts on the "marked-if-any-else-current" target set (`Playlist::action_targets`) so a single
//! keystroke culls one image or a whole marked batch through the exact same path. It sequences `fileops`
//! (the filesystem primitives) with `Playlist` mutation (auto-advance + auto-unmark) and holds NO toolkit
//! types: the egui bin, `--selftest-cull`, and any future CLI/TUI front-end drive this same code. (It moved
//! from the bin into blik-core in v0.4.1 so it is unit-tested with the rest of the core.) The front-end
//! turns the returned [`Outcome`] into repaints, cache invalidation, and a status line.
//!
//! Safety model (DESIGN R-8): Delete = trash (recoverable, undoable); permanent delete records no undo;
//! move is reversible (move the file back); copy's undo deletes the made copy. Undo NEVER desyncs the list
//! from the disk: an entry whose restore fails is not re-inserted (no phantom entries) and stays in the undo
//! record so `u` retries it; an op that changed nothing leaves the previous undo record intact; and the
//! cursor keeps the SAME image current through a batch cull (only culling the current image advances).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::fileops::{CompanionRule, DirListing, Miss, TrashId};
use crate::written::{Now, Written};
use crate::{fileops, Item, ItemId, Playlist};

/// One trashed item, enough to restore it: its ORIGINAL list index and the `Item` (whose source is the
/// original path the file is restored to), plus the companion files trashed with it (original paths).
/// Each carries the id of the trash item it became (`fileops::trash_with_id`), so undo restores it
/// directly - `None` (not identifiable) falls back to the slow whole-trash listing of `untrash`.
pub struct TrashEntry {
    pub idx: usize,
    pub item: Item,
    pub trash_id: Option<TrashId>,
    pub companions: Vec<(PathBuf, Option<TrashId>)>,
    /// Where its folder really was ([`home_of`]).
    pub home: Option<PathBuf>,
}

/// The folder of `item`. Where it really is gets noted before the file goes (`os::noting`), and undo puts nothing into
/// another one that has its name now (T-588).
fn home_of(item: &Item) -> Option<&Path> {
    item.source.path()?.parent()
}

fn at_home(path: &Path, home: Option<&Path>) -> Result<(), String> {
    crate::os::still_at(path.parent().unwrap_or(path), home)
}

/// Put a trashed file back: by its recorded trash id when there is one (no listing), else by path.
fn restore_from_trash(original: &Path, id: Option<&TrashId>) -> Result<(), Miss> {
    match id {
        Some(id) => Ok(fileops::restore_trashed(id, original)?),
        None => fileops::untrash(original),
    }
}

/// Size and time of a file as blik left it. Not known of one that nobody could ask right after.
type Mark = Option<crate::edit_undo::Stamp>;

/// Refuses to take back `dest` when it is not as the move left it: another file, or somebody's work by now (D-529).
fn as_moved(dest: &Path, mark: &Mark) -> Result<(), String> {
    let now = crate::edit_undo::Stamp::at(dest).ok();
    if now.is_some() && now == *mark {
        return Ok(());
    }
    Err(format!("changed since the move, stays: {}", dest.display()))
}

/// One moved item: its original list index, the `Item` (original source), where the file now lives,
/// and each companion as `(where it now lives, where it came from)`, all with their mark.
pub struct MoveEntry {
    pub idx: usize,
    pub item: Item,
    pub dest: PathBuf,
    mark: Mark,
    companions: Vec<(PathBuf, PathBuf, Mark)>,
    /// Where its folder really was ([`home_of`]).
    pub home: Option<PathBuf>,
}

/// One cull op, for undo (the app keeps a history of them, D-061). Permanent delete records nothing (not
/// undoable). Each variant holds the whole batch (one item for a plain riffle-cull, many when marks drove
/// it). After a partial undo it holds only the entries that still need restoring.
pub enum CullOp {
    Trashed(Vec<TrashEntry>),
    Moved(Vec<MoveEntry>),
    /// The copies made, each as it was written (undo deletes only an unchanged copy -
    /// T-030 audit F5), plus where they came from and went, so a redo can copy again.
    Copied {
        made: Vec<Written>,
        sources: Vec<ItemId>,
        dir: PathBuf,
    },
}

/// What a successful undo can redo (D-061): the same op again on the restored items, by id - only
/// while those items are in the list (a redo never reaches into another folder's list).
pub enum CullRedo {
    Trash(Vec<ItemId>),
    Send {
        ids: Vec<ItemId>,
        dir: PathBuf,
        copy: bool,
    },
}

/// The result of a cull action: a human status line; whether the CURRENT image changed (the front-end then
/// resets the view + re-centers prefetch, else only re-centers); and the ids whose bytes on disk changed
/// identity (an undo restored them), so the front-end forgets any cached decode - or cached failure - for
/// them.
#[derive(Debug)]
pub struct Outcome {
    pub status: String,
    pub changed: bool,
    pub invalidated_ids: Vec<ItemId>,
}

impl Outcome {
    fn stay(status: impl Into<String>) -> Self {
        Outcome {
            status: status.into(),
            changed: false,
            invalidated_ids: Vec::new(),
        }
    }
    /// `changed` = the current id differs from `before`, so a batch that never touched the current image
    /// does not reset the view the user is looking at.
    fn changed_since(before: Option<ItemId>, pl: &Playlist, status: impl Into<String>) -> Self {
        Outcome {
            status: status.into(),
            changed: pl.current_id() != before,
            invalidated_ids: Vec::new(),
        }
    }
}

/// The directory bound to target `slot` (1..=9), if any.
fn target_dir(targets: &[Option<PathBuf>; 9], slot: u8) -> Option<PathBuf> {
    let idx = (slot as usize).checked_sub(1)?;
    targets.get(idx).cloned().flatten()
}

/// One planned item: its original list index, the `Item`, its path, and the companion files that travel
/// with it (found by [`with_theirs`], none when `[cull] companions` is off).
struct Planned {
    idx: usize,
    item: Item,
    path: PathBuf,
    companions: Vec<PathBuf>,
}

/// Snapshot each target id that is a file source, BEFORE any mutation - so undo can restore exact
/// positions. Skips non-file sources (future URL/bytes variants). Asks no disk: this runs on the window's thread.
fn plan(pl: &Playlist, ids: &[ItemId]) -> Vec<Planned> {
    pl.those(ids)
        .into_iter()
        .filter_map(|(idx, item)| {
            Some(Planned {
                idx,
                path: item.source.path()?.to_path_buf(),
                item: item.clone(),
                companions: Vec::new(),
            })
        })
        .collect()
}

/// The planned items with their companions, asked for before the first file moves. Lists each source folder ONCE (a batch
/// of N images from one folder = one readdir) and attaches every companion (`fileops::companions`), to the first of the
/// images that share it (`a.jpg`, `a.png`, `a.cr2`).
fn with_theirs(mut planned: Vec<Planned>, rule: &CompanionRule) -> Vec<Planned> {
    if rule.is_off() {
        return planned;
    }
    let mut listings: HashMap<PathBuf, DirListing> = HashMap::new();
    let mut taken: HashSet<PathBuf> = HashSet::new();
    for p in &mut planned {
        let dir = p.path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let listing = listings
            .entry(dir)
            .or_insert_with_key(|dir| DirListing::read(dir));
        p.companions = fileops::companions(&p.path, listing, rule);
        p.companions.retain(|c| taken.insert(c.clone()));
    }
    planned
}

/// Apply `op` to each companion of one image (after the image's own op succeeded), returning what
/// succeeded and the first failure. A companion failure never fails the image: the image is where the
/// user sent it; the status line reports the stragglers.
fn with_companions<C, T>(
    companions: impl IntoIterator<Item = C>,
    mut op: impl FnMut(C) -> Result<T, String>,
    errors: &mut usize,
    first_error: &mut Option<String>,
) -> Vec<T> {
    let mut done = Vec::new();
    for c in companions {
        match op(c) {
            Ok(v) => done.push(v),
            Err(e) => {
                *errors += 1;
                first_error.get_or_insert(e);
            }
        }
    }
    done
}

/// A status line: the file name for a single item, else a count; ` +N companions` when sidecars
/// travelled; a failure note carrying the FIRST error (so the user learns why, not just that); and a
/// hint. When nothing succeeded there is no undo hint - the undo record still belongs to the previous op.
fn status(
    verb: &str,
    first_label: Option<&str>,
    n: usize,
    companions: usize,
    errors: usize,
    first_error: Option<&str>,
    hint: &str,
) -> String {
    let failure = match (errors, first_error) {
        (0, _) => String::new(),
        (_, Some(e)) => format!(" ({errors} failed: {e})"),
        (_, None) => format!(" ({errors} failed)"),
    };
    if n == 0 {
        return format!("nothing {verb}{failure}");
    }
    let subject = match (n, first_label) {
        (1, Some(l)) => l.to_string(),
        _ => format!("{n} images"),
    };
    let extra = match companions {
        0 => String::new(),
        1 => " +1 companion".to_string(),
        k => format!(" +{k} companions"),
    };
    format!("{verb} {subject}{extra}{failure}  ({hint})")
}

/// A cull op planned against the list, its file work not done yet (T-049, D-107). [`CullJob::run`]
/// does the file work and touches no list, so the front-end runs it on a worker: a move to another
/// drive is a full copy, and the window must not wait for it. [`apply`] then lands the result in the
/// list. The one-call functions below ([`trash_ids`], [`send_to_dir`], [`undo_op`], [`redo`]) are
/// plan + run + apply in a row.
pub struct CullJob(Work);

enum Work {
    Trash {
        planned: Vec<Planned>,
        rule: CompanionRule,
        permanent: bool,
    },
    Send {
        planned: Vec<Planned>,
        rule: CompanionRule,
        dir: PathBuf,
        copy: bool,
        hint: String,
    },
    UndoTrash {
        entries: Vec<TrashEntry>,
        reinsert: bool,
    },
    UndoMove {
        entries: Vec<MoveEntry>,
        reinsert: bool,
    },
    UndoCopy {
        made: Vec<Written>,
        sources: Vec<ItemId>,
        dir: PathBuf,
        reinsert: bool,
    },
}

/// What a [`CullJob`] did on disk, waiting for [`apply`].
pub struct CullDone(Done);

impl CullDone {
    /// The folders whose files it changed, each once.
    pub fn folders(&self) -> Vec<PathBuf> {
        let (mut out, mut seen): (Vec<PathBuf>, HashSet<PathBuf>) = Default::default();
        let mut add = |dir: Option<&Path>| {
            if let Some(d) = dir.filter(|d| !seen.contains(*d)) {
                seen.insert(d.to_path_buf());
                out.push(d.to_path_buf());
            }
        };
        let home = |item: &Item| {
            item.source
                .path()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        };
        match &self.0 {
            Done::Trash { entries, .. } => {
                entries.iter().for_each(|e| add(home(&e.item).as_deref()));
            }
            Done::Moved { entries, .. } => entries.iter().for_each(|e| {
                add(home(&e.item).as_deref());
                add(e.dest.parent());
            }),
            Done::Copied { made, .. } => made.iter().for_each(|w| add(w.path().parent())),
            Done::UndoTrash { restored, .. } => {
                restored
                    .iter()
                    .for_each(|(e, _)| add(home(&e.item).as_deref()));
            }
            Done::UndoMove { restored, .. } => restored.iter().for_each(|(e, _)| {
                add(home(&e.item).as_deref());
                add(e.dest.parent());
            }),
            Done::UndoCopy { dir, .. } => add(Some(dir)),
        }
        out
    }
}

/// The first label (a single image is named in the status line), the companions that went along,
/// and the failures with the first error.
#[derive(Default)]
struct Tally {
    first_label: Option<String>,
    companions: usize,
    errors: usize,
    first_error: Option<String>,
    /// Copied pictures that are links: what they lead to was copied (D-529).
    links: usize,
    /// Companions that are links: left out of a copy, for what they lead to is nothing of this folder.
    left_links: usize,
}

impl Tally {
    /// What a copy says of the links in it, behind its hint. One picture alone was meant as it is.
    fn link_words(&self, images: usize) -> String {
        let mut s = String::new();
        match self.links {
            0 => {}
            _ if images == 1 => {}
            1 => s.push_str("; 1 of them a link: what it leads to was copied"),
            n => s = format!("; {n} of them links: what they lead to was copied"),
        }
        match self.left_links {
            0 => {}
            1 => s.push_str("; one companion is a link: left out"),
            n => s.push_str(&format!("; {n} companions are links: left out")),
        }
        s
    }

    fn fail(&mut self, e: String) {
        self.errors += 1;
        self.first_error.get_or_insert(e);
    }
}

enum Done {
    Trash {
        entries: Vec<TrashEntry>,
        permanent: bool,
        tally: Tally,
    },
    Moved {
        entries: Vec<MoveEntry>,
        hint: String,
        tally: Tally,
    },
    Copied {
        made: Vec<Written>,
        images: usize,
        sources: Vec<ItemId>,
        dir: PathBuf,
        hint: String,
        tally: Tally,
    },
    UndoTrash {
        restored: Vec<(TrashEntry, Result<(), Miss>)>,
        reinsert: bool,
        companions: Tally,
    },
    UndoMove {
        restored: Vec<(MoveEntry, Result<(), Miss>)>,
        dir: Option<PathBuf>,
        reinsert: bool,
        companions: Tally,
    },
    UndoCopy {
        text: String,
        failed: Vec<Written>,
        sources: Vec<ItemId>,
        dir: PathBuf,
        redo: bool,
    },
}

impl CullJob {
    /// How many images it acts on (the progress count; companions travel with their image).
    pub fn len(&self) -> usize {
        match &self.0 {
            Work::Trash { planned, .. } | Work::Send { planned, .. } => planned.len(),
            Work::UndoTrash { entries, .. } => entries.len(),
            Work::UndoMove { entries, .. } => entries.len(),
            Work::UndoCopy { made, .. } => made.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The status-line verb while it runs: "moving 12/50 ...".
    pub fn verb(&self) -> &'static str {
        match &self.0 {
            Work::Trash {
                permanent: true, ..
            } => "deleting",
            Work::Trash { .. } => "trashing",
            Work::Send { copy: true, .. } => "copying",
            Work::Send { .. } => "moving",
            Work::UndoTrash { .. } | Work::UndoMove { .. } | Work::UndoCopy { .. } => "undoing",
        }
    }

    /// The file work, with no list in reach. `tick` runs after each image.
    pub fn run(self, tick: &dyn Fn()) -> CullDone {
        CullDone(match self.0 {
            Work::Trash {
                planned,
                rule,
                permanent,
            } => run_trash(
                with_theirs(planned, &rule),
                permanent,
                fileops::AT_ONCE,
                tick,
            ),
            Work::Send {
                planned,
                rule,
                dir,
                copy,
                hint,
            } => {
                let planned = with_theirs(planned, &rule);
                match copy {
                    true => run_copy(planned, dir, hint, tick),
                    false => run_move(planned, dir, hint, tick),
                }
            }
            Work::UndoTrash { entries, reinsert } => run_untrash(entries, reinsert, tick),
            Work::UndoMove { entries, reinsert } => run_move_back(entries, reinsert, tick),
            Work::UndoCopy {
                made,
                sources,
                dir,
                reinsert,
            } => run_uncopy(made, sources, dir, reinsert, tick),
        })
    }
}

/// Trash (or, if `permanent`, permanently delete) the target set, removing each from the list. Culling the
/// current image lets the next slide in (auto-advance); culling marked images elsewhere keeps the current
/// one. Permanent delete is NOT recorded for undo. An op that deleted nothing leaves the previous undo
/// record untouched. With `companions`, an image's sidecars (`fileops::companions`) go with it.
pub fn trash_targets(
    pl: &mut Playlist,
    undo: &mut Option<CullOp>,
    permanent: bool,
    companions: &CompanionRule,
) -> Outcome {
    let ids = pl.action_targets();
    trash_ids(pl, undo, &ids, permanent, companions)
}

/// [`trash_targets`] on an explicit id set (a redo trashes exactly the items an undo brought back).
pub fn trash_ids(
    pl: &mut Playlist,
    undo: &mut Option<CullOp>,
    ids: &[ItemId],
    permanent: bool,
    companions: &CompanionRule,
) -> Outcome {
    match plan_trash(pl, ids, permanent, companions) {
        Ok(job) => apply(pl, undo, job.run(&|| {})).0,
        Err(o) => o,
    }
}

/// The planning half of [`trash_ids`]: `Err` is the outcome when there is nothing to do.
pub fn plan_trash(
    pl: &Playlist,
    ids: &[ItemId],
    permanent: bool,
    companions: &CompanionRule,
) -> Result<CullJob, Outcome> {
    if ids.is_empty() {
        return Err(Outcome::stay("no image"));
    }
    let planned = plan(pl, ids);
    if planned.is_empty() {
        return Err(Outcome::stay("cannot delete: not a file source"));
    }
    Ok(CullJob(Work::Trash {
        planned,
        rule: companions.clone(),
        permanent,
    }))
}

/// `at_once` pictures go in one call, then the companions of those that went.
fn run_trash(planned: Vec<Planned>, permanent: bool, at_once: usize, tick: &dyn Fn()) -> Done {
    let mut entries = Vec::new();
    let mut tally = Tally::default();
    // Ok(Some(id)): trashed and identified; Ok(None): permanently deleted, or trashed unidentified.
    let delete = |paths: Vec<&Path>| -> Vec<Result<Option<TrashId>, String>> {
        if permanent {
            let gone = |p: &&Path| fileops::permanent_delete(p).map(|()| None);
            paths.iter().map(gone).collect()
        } else {
            fileops::trash_all(&paths)
        }
    };
    tally.first_label = planned.first().map(|p| p.item.source.label());
    let mut planned = planned.into_iter();
    loop {
        let some: Vec<Planned> = planned.by_ref().take(at_once).collect();
        if some.is_empty() {
            break;
        }
        // before the first of them goes (`os::noting`)
        let homes: Vec<_> = some
            .iter()
            .map(|p| home_of(&p.item).and_then(crate::os::real_place))
            .collect();
        let gone = delete(some.iter().map(|p| p.path.as_path()).collect());
        let theirs = some.iter().zip(&gone).filter(|(_, gone)| gone.is_ok());
        let theirs = theirs.flat_map(|(p, _)| p.companions.iter().map(PathBuf::as_path));
        let mut theirs = delete(theirs.collect()).into_iter();
        for ((plan, home), gone) in some.into_iter().zip(homes).zip(gone) {
            match gone {
                Ok(trash_id) => {
                    let gone = with_companions(
                        plan.companions.into_iter().zip(theirs.by_ref()),
                        |(c, gone)| gone.map(|id| (c, id)),
                        &mut tally.errors,
                        &mut tally.first_error,
                    );
                    tally.companions += gone.len();
                    entries.push(TrashEntry {
                        home,
                        idx: plan.idx,
                        item: plan.item,
                        trash_id,
                        companions: gone,
                    });
                }
                Err(e) => tally.fail(e),
            }
            tick();
        }
    }
    Done::Trash {
        entries,
        permanent,
        tally,
    }
}

/// Move (or, if `copy`, copy) the target set into `slot`. Move removes each from the list (the current one
/// auto-advances); copy leaves them in place + keeps the marks (so a selection can be copied into several
/// bins). An op that moved / copied nothing leaves the previous undo record untouched.
pub fn send_targets(
    pl: &mut Playlist,
    targets: &[Option<PathBuf>; 9],
    undo: &mut Option<CullOp>,
    slot: u8,
    copy: bool,
    companions: &CompanionRule,
) -> Outcome {
    match plan_targets(pl, &pl.action_targets(), targets, slot, copy, companions) {
        Ok(job) => apply(pl, undo, job.run(&|| {})).0,
        Err(o) => o,
    }
}

/// The planning half of [`send_targets`]: the slot's folder resolved, `ids` planned (the viewer passes
/// [`Playlist::action_targets`]; the compare view only its active picture, D-136).
pub fn plan_targets(
    pl: &Playlist,
    ids: &[ItemId],
    targets: &[Option<PathBuf>; 9],
    slot: u8,
    copy: bool,
    companions: &CompanionRule,
) -> Result<CullJob, Outcome> {
    let Some(dir) = target_dir(targets, slot) else {
        return Err(Outcome::stay(format!(
            "no folder for key {slot} yet (set one in the settings or in the folder tree)"
        )));
    };
    plan_send(
        pl,
        ids,
        &dir,
        copy,
        &format!("folder {slot}, u to undo"),
        companions,
    )
}

/// Move (or copy) an explicit id set into `dir` - the shared body of the digit keys (`send_targets`
/// resolves the slot) and the tree's drag-and-drop (v0.5: the dropped ids, the row's folder). `hint`
/// ends the status line. Semantics as [`send_targets`]; with `companions`, sidecars travel too.
pub fn send_to_dir(
    pl: &mut Playlist,
    undo: &mut Option<CullOp>,
    ids: &[ItemId],
    dir: &Path,
    copy: bool,
    hint: &str,
    companions: &CompanionRule,
) -> Outcome {
    match plan_send(pl, ids, dir, copy, hint, companions) {
        Ok(job) => apply(pl, undo, job.run(&|| {})).0,
        Err(o) => o,
    }
}

/// The planning half of [`send_to_dir`].
pub fn plan_send(
    pl: &Playlist,
    ids: &[ItemId],
    dir: &Path,
    copy: bool,
    hint: &str,
    companions: &CompanionRule,
) -> Result<CullJob, Outcome> {
    if ids.is_empty() {
        return Err(Outcome::stay("no image"));
    }
    let planned = plan(pl, ids);
    if planned.is_empty() {
        return Err(Outcome::stay("cannot move: not a file source"));
    }
    Ok(CullJob(Work::Send {
        planned,
        rule: companions.clone(),
        dir: dir.to_path_buf(),
        copy,
        hint: hint.to_string(),
    }))
}

fn run_copy(mut planned: Vec<Planned>, dir: PathBuf, hint: String, tick: &dyn Fn()) -> Done {
    let mut made = Vec::new();
    let mut tally = Tally::default();
    let mut images = 0;
    let stamped = |made: PathBuf, of: &Path| {
        let fail = |e| format!("stat {}: {e}", made.display());
        Written::copy(made.clone(), of).map_err(fail)
    };
    for plan in &mut planned {
        if tally.first_label.is_none() {
            tally.first_label = Some(plan.item.source.label());
        }
        let all = plan.companions.len();
        plan.companions.retain(|c| !c.is_symlink());
        tally.left_links += all - plan.companions.len();
        let copied = fileops::copy_into(&plan.path, &plan.companions, &dir)
            .and_then(|(dest, rest)| Ok((stamped(dest, &plan.path)?, rest)));
        match copied {
            Ok((m, rest)) => {
                images += 1;
                tally.links += usize::from(plan.path.is_symlink());
                made.push(m);
                let copies = with_companions(
                    plan.companions.iter().zip(rest),
                    |(c, to)| match fileops::copy_companion(c, &to)? {
                        true => stamped(to, c).map(Some),
                        false => Ok(None),
                    },
                    &mut tally.errors,
                    &mut tally.first_error,
                );
                tally.left_links += copies.iter().filter(|c| c.is_none()).count();
                let before = made.len();
                made.extend(copies.into_iter().flatten());
                tally.companions += made.len() - before;
            }
            Err(e) => tally.fail(e),
        }
        tick();
    }
    Done::Copied {
        made,
        images,
        sources: planned.iter().map(|p| p.item.id).collect(),
        dir,
        hint,
        tally,
    }
}

fn run_move(planned: Vec<Planned>, dir: PathBuf, hint: String, tick: &dyn Fn()) -> Done {
    let mut entries = Vec::new();
    let mut tally = Tally::default();
    for plan in planned {
        if tally.first_label.is_none() {
            tally.first_label = Some(plan.item.source.label());
        }
        let go = || fileops::move_into(&plan.path, &plan.companions, &dir);
        let (home, gone) = crate::os::noting(home_of(&plan.item), go);
        match gone {
            Ok((dest, rest)) => {
                let moved = with_companions(
                    plan.companions.into_iter().zip(rest),
                    |(c, to)| {
                        fileops::rename_noclobber(&c, &to)?;
                        let mark = crate::edit_undo::Stamp::at(&to).ok();
                        Ok((to, c, mark))
                    },
                    &mut tally.errors,
                    &mut tally.first_error,
                );
                tally.companions += moved.len();
                entries.push(MoveEntry {
                    home,
                    mark: crate::edit_undo::Stamp::at(&dest).ok(),
                    idx: plan.idx,
                    item: plan.item,
                    dest,
                    companions: moved,
                });
            }
            Err(e) => tally.fail(e),
        }
        tick();
    }
    Done::Moved {
        entries,
        hint,
        tally,
    }
}

/// An undo-record entry: its original list index and the item to put back.
trait Restorable {
    fn idx(&self) -> usize;
    fn into_item(self) -> Item;
}

impl Restorable for TrashEntry {
    fn idx(&self) -> usize {
        self.idx
    }
    fn into_item(self) -> Item {
        self.item
    }
}

impl Restorable for MoveEntry {
    fn idx(&self) -> usize {
        self.idx
    }
    fn into_item(self) -> Item {
        self.item
    }
}

/// What a batch restore did: the ids put back (the front-end forgets their cached decodes), the entries that FAILED
/// (kept for a retry), how many are lost, and the first error. The cursor went to the lowest landing index, so an undo
/// shows the restored image.
struct Restored<E> {
    ids: Vec<ItemId>,
    failed: Vec<E>,
    lost: usize,
    first_error: Option<String>,
}

/// The file half of a batch restore: each entry's restore tried in ASCENDING original-index order (the
/// order [`reinsert_batch`] puts them back in).
fn restore_files<E: Restorable>(
    mut entries: Vec<E>,
    mut restore: impl FnMut(&E) -> Result<(), Miss>,
    tick: &dyn Fn(),
) -> Vec<(E, Result<(), Miss>)> {
    entries.sort_by_key(|e| e.idx());
    entries
        .into_iter()
        .map(|e| {
            let r = restore(&e);
            tick();
            (e, r)
        })
        .collect()
}

/// The list half: put each restored entry back so it lands where it was. An entry whose filesystem
/// restore failed is NOT re-inserted (the list must never name a file that is not there) and is
/// returned for a retry. The failed entries below a restored one are absent from the list, so its landing
/// index is its original index minus their count - that keeps the relative order exact across a partial
/// undo and its later retries.
fn reinsert_batch<E: Restorable>(
    pl: &mut Playlist,
    results: Vec<(E, Result<(), Miss>)>,
    reinsert: bool,
) -> Restored<E> {
    let mut out = Restored {
        ids: Vec::new(),
        failed: Vec::new(),
        lost: 0,
        first_error: None,
    };
    let mut back = Vec::new();
    for (entry, result) in results {
        match result {
            Ok(()) if !reinsert => {
                // Detached (the folder changed since): the file is back on disk; this list is
                // another folder's, so it is left alone.
                out.ids.push(entry.into_item().id);
            }
            Ok(()) => {
                let idx = entry.idx().saturating_sub(out.failed.len() + out.lost);
                let item = entry.into_item();
                out.ids.push(item.id);
                back.push((idx, item));
            }
            Err(miss) => {
                out.first_error.get_or_insert(miss.why);
                if miss.lost {
                    out.lost += 1;
                } else {
                    out.failed.push(entry);
                }
            }
        }
    }
    if let Some(lowest_landing) = pl.insert_all(back) {
        pl.go(lowest_landing);
    }
    out
}

/// `undo: moved 3 back` / `undo: moved 2 back, 1 failed (u retries): <first error>` (without the hint when all of them are
/// lost); a companion that
/// did not come back is noted (the image did, so the entry is done - a retry would refuse the occupied
/// original).
fn undo_status(
    verb: &str,
    tail: &str,
    done: usize,
    total: usize,
    lost: usize,
    first_error: Option<&str>,
    companions: &Tally,
) -> String {
    let failed = total.saturating_sub(done);
    let mut text = if failed == 0 {
        format!("undo: {verb} {done} {tail}")
    } else {
        let hint = if lost < failed { " (u retries)" } else { "" };
        format!(
            "undo: {verb} {done} {tail}, {failed} failed{hint}: {}",
            first_error.unwrap_or("unknown error")
        )
    };
    if companions.errors > 0 {
        text.push_str(&format!(
            "; {} companion file{} not restored: {}",
            companions.errors,
            if companions.errors == 1 { "" } else { "s" },
            companions.first_error.as_deref().unwrap_or("unknown error")
        ));
    }
    text
}

/// Reverse the cull op in `undo`. Entries whose restore fails stay in the record, so pressing `u` again
/// retries just those; the list only ever gains entries whose file is really back.
pub fn undo_last(pl: &mut Playlist, undo: &mut Option<CullOp>) -> Outcome {
    undo_op(pl, undo, true).0
}

/// [`undo_last`] with the history's two extras (D-061): `reinsert = false` for an op recorded before a
/// folder switch (files go back on disk, the list is not touched), and the [`CullRedo`] that would
/// repeat what was undone (`None` when nothing came back, or detached).
pub fn undo_op(
    pl: &mut Playlist,
    undo: &mut Option<CullOp>,
    reinsert: bool,
) -> (Outcome, Option<CullRedo>) {
    match plan_undo(undo, reinsert) {
        Ok(job) => apply(pl, undo, job.run(&|| {})),
        Err(o) => (o, None),
    }
}

/// The planning half of [`undo_op`]: takes the op out of `undo` ([`apply`] puts back what failed).
pub fn plan_undo(undo: &mut Option<CullOp>, reinsert: bool) -> Result<CullJob, Outcome> {
    let Some(op) = undo.take() else {
        return Err(Outcome::stay("nothing to undo"));
    };
    Ok(CullJob(match op {
        CullOp::Trashed(entries) => Work::UndoTrash { entries, reinsert },
        CullOp::Moved(entries) => Work::UndoMove { entries, reinsert },
        CullOp::Copied { made, sources, dir } => Work::UndoCopy {
            made,
            sources,
            dir,
            reinsert,
        },
    }))
}

fn run_untrash(entries: Vec<TrashEntry>, reinsert: bool, tick: &dyn Fn()) -> Done {
    let mut companions = Tally::default();
    let restored = restore_files(
        entries,
        |e| match e.item.source.path() {
            Some(p) => {
                if let Some(why) = e.trash_id.as_ref().and_then(|id| id.check(p).err()) {
                    return Err(Miss { why, lost: true });
                }
                at_home(p, e.home.as_deref())?;
                restore_from_trash(p, e.trash_id.as_ref())?;
                for (orig, id) in &e.companions {
                    if let Err(err) = restore_from_trash(orig, id.as_ref()) {
                        companions.fail(err.why);
                    }
                }
                Ok(())
            }
            None => Err("not a file source".to_string().into()),
        },
        tick,
    );
    Done::UndoTrash {
        restored,
        reinsert,
        companions,
    }
}

fn run_move_back(entries: Vec<MoveEntry>, reinsert: bool, tick: &dyn Fn()) -> Done {
    let dir = entries
        .first()
        .and_then(|e| e.dest.parent())
        .map(Path::to_path_buf);
    let mut companions = Tally::default();
    let restored = restore_files(
        entries,
        |e| match e.item.source.path() {
            Some(p) => {
                if !fileops::occupied(&e.dest) {
                    let why = format!("not there any more: {}", e.dest.display());
                    return Err(Miss { why, lost: true });
                }
                as_moved(&e.dest, &e.mark).map_err(|why| Miss { why, lost: true })?;
                at_home(p, e.home.as_deref())?;
                fileops::move_back(&e.dest, p)?;
                for (dest, orig, mark) in &e.companions {
                    let back = as_moved(dest, mark).and_then(|()| fileops::move_back(dest, orig));
                    if let Err(why) = back {
                        companions.fail(why);
                    }
                }
                Ok(())
            }
            None => Err("not a file source".to_string().into()),
        },
        tick,
    );
    Done::UndoMove {
        restored,
        dir,
        reinsert,
        companions,
    }
}

fn run_uncopy(
    made: Vec<Written>,
    sources: Vec<ItemId>,
    dir: PathBuf,
    reinsert: bool,
    tick: &dyn Fn(),
) -> Done {
    let total = made.len();
    let mut failed = Vec::new();
    let mut kept = 0;
    let mut first_error: Option<String> = None;
    for copy in made {
        let path = copy.path();
        // A copy already gone (deleted by hand meanwhile) counts as undone.
        if fileops::occupied(path) {
            // A copy changed since (retouched in the bin) may be someone's work now: kept, and
            // not retried - the permanent delete is only for the bytes blik wrote.
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let why = match copy.now() {
                Now::AsWritten => match fileops::permanent_delete(path) {
                    Ok(()) => None,
                    Err(e) => {
                        failed.push(copy.clone());
                        Some(e)
                    }
                },
                Now::Changed => {
                    kept += 1;
                    Some(format!("{name} changed since the copy - kept"))
                }
                Now::Unknown(why) => {
                    kept += 1;
                    Some(format!(
                        "{name} kept, it may have changed since the copy: {why}"
                    ))
                }
            };
            first_error = first_error.or(why);
        }
        tick();
    }
    let text = undo_status(
        "removed",
        "copies",
        total - failed.len() - kept,
        total,
        kept,
        first_error.as_deref(),
        &Tally::default(),
    );
    Done::UndoCopy {
        text,
        redo: reinsert && failed.len() + kept < total,
        failed,
        sources,
        dir,
    }
}

/// Land a [`CullJob`]'s result in the list: the items it moved or trashed leave it (by id, so the
/// cursor having moved meanwhile does not matter), an undo puts back what came back, `undo` gets the
/// new record (or what an undo could not restore), and the redo an undo makes possible is returned.
pub fn apply(
    pl: &mut Playlist,
    undo: &mut Option<CullOp>,
    done: CullDone,
) -> (Outcome, Option<CullRedo>) {
    let before = pl.current_id();
    // they leave with their marks
    let remove = |pl: &mut Playlist, gone: HashSet<ItemId>| {
        if !gone.is_empty() {
            pl.set_aside(&gone);
        }
    };
    match done.0 {
        Done::Trash {
            entries,
            permanent,
            tally,
        } => {
            remove(pl, entries.iter().map(|e| e.item.id).collect());
            let (verb, hint) = if permanent {
                ("deleted", "permanent, no undo")
            } else {
                ("trashed", "u to undo")
            };
            let text = status(
                verb,
                tally.first_label.as_deref(),
                entries.len(),
                tally.companions,
                tally.errors,
                tally.first_error.as_deref(),
                hint,
            );
            if !entries.is_empty() {
                *undo = if permanent {
                    None
                } else {
                    Some(CullOp::Trashed(entries))
                };
            }
            (Outcome::changed_since(before, pl, text), None)
        }
        Done::Moved {
            entries,
            hint,
            tally,
        } => {
            remove(pl, entries.iter().map(|e| e.item.id).collect());
            let text = status(
                "moved",
                tally.first_label.as_deref(),
                entries.len(),
                tally.companions,
                tally.errors,
                tally.first_error.as_deref(),
                &hint,
            );
            if !entries.is_empty() {
                *undo = Some(CullOp::Moved(entries));
            }
            (Outcome::changed_since(before, pl, text), None)
        }
        Done::Copied {
            made,
            images,
            sources,
            dir,
            hint,
            tally,
        } => {
            let text = status(
                "copied",
                tally.first_label.as_deref(),
                images,
                tally.companions,
                tally.errors,
                tally.first_error.as_deref(),
                &(hint + &tally.link_words(images)),
            );
            if !made.is_empty() {
                *undo = Some(CullOp::Copied { made, sources, dir });
            }
            (Outcome::stay(text), None)
        }
        Done::UndoTrash {
            restored,
            reinsert,
            companions,
        } => {
            let total = restored.len();
            let restored = reinsert_batch(pl, restored, reinsert);
            let text = undo_status(
                "restored",
                "from trash",
                restored.ids.len(),
                total,
                restored.lost,
                restored.first_error.as_deref(),
                &companions,
            );
            if !restored.failed.is_empty() {
                *undo = Some(CullOp::Trashed(restored.failed));
            }
            let redo = (reinsert && !restored.ids.is_empty())
                .then(|| CullRedo::Trash(restored.ids.clone()));
            let mut outcome = Outcome::changed_since(before, pl, text);
            outcome.invalidated_ids = restored.ids;
            (outcome, redo)
        }
        Done::UndoMove {
            restored,
            dir,
            reinsert,
            companions,
        } => {
            let total = restored.len();
            let restored = reinsert_batch(pl, restored, reinsert);
            let text = undo_status(
                "moved",
                "back",
                restored.ids.len(),
                total,
                restored.lost,
                restored.first_error.as_deref(),
                &companions,
            );
            if !restored.failed.is_empty() {
                *undo = Some(CullOp::Moved(restored.failed));
            }
            let redo = match dir {
                Some(dir) if reinsert && !restored.ids.is_empty() => Some(CullRedo::Send {
                    ids: restored.ids.clone(),
                    dir,
                    copy: false,
                }),
                _ => None,
            };
            let mut outcome = Outcome::changed_since(before, pl, text);
            outcome.invalidated_ids = restored.ids;
            (outcome, redo)
        }
        Done::UndoCopy {
            text,
            failed,
            sources,
            dir,
            redo,
        } => {
            if !failed.is_empty() {
                *undo = Some(CullOp::Copied {
                    made: failed,
                    sources: sources.clone(),
                    dir: dir.clone(),
                });
            }
            let redo = redo.then_some(CullRedo::Send {
                ids: sources,
                dir,
                copy: true,
            });
            (Outcome::stay(text), redo)
        }
    }
}

/// Repeat an undone cull op (D-061): trash / move / copy the same items again, by id. Items no longer in
/// the list are skipped ("no image" when none are left). The new op lands in `undo` like any other.
pub fn redo(
    pl: &mut Playlist,
    undo: &mut Option<CullOp>,
    r: &CullRedo,
    companions: &CompanionRule,
) -> Outcome {
    match plan_redo(pl, r, companions) {
        Ok(job) => apply(pl, undo, job.run(&|| {})).0,
        Err(o) => o,
    }
}

/// The planning half of [`redo`].
pub fn plan_redo(
    pl: &Playlist,
    r: &CullRedo,
    companions: &CompanionRule,
) -> Result<CullJob, Outcome> {
    match r {
        CullRedo::Trash(ids) => plan_trash(pl, ids, false, companions),
        CullRedo::Send { ids, dir, copy } => {
            plan_send(pl, ids, dir, *copy, "redo, u to undo", companions)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;
    use std::ffi::OsString;
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn everything() -> CompanionRule {
        CompanionRule::builtin()
    }

    /// D-529: what lies at the target now can be another file, or somebody's work. It stays; the rest comes back.
    #[test]
    fn undo_of_a_move_leaves_what_was_changed_since() {
        let (inbox, bin, mut pl, targets) = setup(2, 0);
        for i in 0..2 {
            std::fs::write(inbox.join(format!("img_{i}.xmp")), b"stars").unwrap();
        }
        let ids: Vec<_> = pl.items().iter().map(|it| it.id).collect();
        let mut undo = None;
        let dir = targets[0].clone().unwrap();
        send_to_dir(&mut pl, &mut undo, &ids, &dir, false, "", &everything());
        std::fs::write(bin.join("img_0.png"), b"retouched").unwrap();
        std::fs::write(bin.join("img_1.xmp"), b"more stars").unwrap();
        let out = undo_last(&mut pl, &mut undo);
        let said = &out.status;
        assert!(
            said.contains("moved 1 back, 1 failed: changed since the move"),
            "{said}"
        );
        assert!(
            said.contains("1 companion file not restored: changed since"),
            "{said}"
        );
        assert!(undo.is_none(), "nothing to try again");
        assert_eq!(std::fs::read(bin.join("img_0.png")).unwrap(), b"retouched");
        assert_eq!(std::fs::read(bin.join("img_1.xmp")).unwrap(), b"more stars");
        assert!(!inbox.join("img_0.png").exists() && inbox.join("img_1.png").exists());
        assert_eq!(pl.len(), 1);
        for d in [inbox, bin] {
            crate::testutil::remove_tree(&d);
        }
    }

    /// D-529: a copy takes no companion that is a link, and says how many of many pictures are links.
    #[cfg(unix)]
    #[test]
    fn a_copy_counts_the_links_in_it() {
        let (inbox, bin, _, _) = setup(1, 0);
        let away = scratch();
        std::fs::write(away.join("notes"), b"private").unwrap();
        std::fs::write(away.join("p.png"), b"p").unwrap();
        std::os::unix::fs::symlink(away.join("notes"), inbox.join("img_0.txt")).unwrap();
        std::os::unix::fs::symlink(away.join("p.png"), inbox.join("l.png")).unwrap();
        std::fs::write(inbox.join("l.xmp"), b"stars").unwrap();
        let files = ["img_0.png", "l.png"].map(|n| Source::File(inbox.join(n)));
        let mut pl = Playlist::new(files, 0);
        let ids: Vec<_> = pl.items().iter().map(|it| it.id).collect();
        let mut copy = |ids: &[ItemId], to: &str| {
            std::fs::create_dir(bin.join(to)).unwrap();
            let dir = bin.join(to);
            send_to_dir(
                &mut pl,
                &mut None,
                ids,
                &dir,
                true,
                "u to undo",
                &everything(),
            )
            .status
        };
        assert_eq!(
            copy(&ids, "all"),
            "copied 2 images +1 companion  (u to undo; 1 of them a link: what it leads to was copied; one companion is a \
             link: left out)"
        );
        assert!(!bin.join("all/img_0.txt").exists());
        assert_eq!(std::fs::read(bin.join("all/l.png")).unwrap(), b"p");
        assert_eq!(
            copy(&ids[1..], "one"),
            "copied l.png +1 companion  (u to undo)"
        );
        for d in [inbox, bin, away] {
            crate::testutil::remove_tree(&d);
        }
    }

    /// A unique empty scratch dir under the system temp dir. Removed by the test.
    fn scratch() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = crate::testutil::temp_root().join(format!("cull-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An inbox of `n` files `img_0.png ..` as a playlist with the cursor at `start`, plus a bin in slot 1.
    fn setup(n: usize, start: usize) -> (PathBuf, PathBuf, Playlist, [Option<PathBuf>; 9]) {
        let inbox = scratch();
        let bin = scratch();
        let files: Vec<PathBuf> = (0..n).map(|i| inbox.join(format!("img_{i}.png"))).collect();
        for f in &files {
            std::fs::write(f, b"x").unwrap();
        }
        let pl = Playlist::new(files.into_iter().map(Source::File), start);
        let mut targets: [Option<PathBuf>; 9] = std::array::from_fn(|_| None);
        targets[0] = Some(bin.clone());
        (inbox, bin, pl, targets)
    }

    fn ids(pl: &Playlist) -> Vec<ItemId> {
        pl.items().iter().map(|it| it.id).collect()
    }

    fn cleanup(dirs: &[&Path]) {
        for d in dirs {
            crate::testutil::remove_tree(d);
        }
    }

    #[test]
    fn a_run_names_the_folders_it_changed() {
        let rule = CompanionRule::builtin();
        let (inbox, bin, mut pl, _) = setup(3, 0);
        let both = vec![inbox.clone(), bin.clone()];
        let mut slot = None;
        let marked: Vec<ItemId> = ids(&pl)[..2].to_vec();
        let run = |job: Result<CullJob, Outcome>| match job {
            Ok(j) => j.run(&|| {}),
            Err(o) => panic!("{}", o.status),
        };
        let done = run(plan_send(&pl, &marked, &bin, false, "", &rule));
        assert_eq!(done.folders(), both);
        apply(&mut pl, &mut slot, done);
        let done = run(plan_undo(&mut slot, true));
        assert_eq!(done.folders(), both);
        apply(&mut pl, &mut slot, done);
        let done = run(plan_send(&pl, &marked, &bin, true, "", &rule));
        let one = std::slice::from_ref(&bin);
        assert_eq!(done.folders(), one, "a copy leaves its folder as it was");
        apply(&mut pl, &mut slot, done);
        assert_eq!(run(plan_undo(&mut slot, true)).folders(), one);
        cleanup(&[&inbox, &bin]);
    }

    /// T-588: the folder a picture came from became a link, and undo put the picture where the link leads.
    #[cfg(unix)]
    #[test]
    fn undo_puts_nothing_into_another_folder_of_the_same_name() {
        let (inbox, bin, mut pl, targets) = setup(2, 0);
        let away = scratch();
        let mut slot = None;
        let rule = CompanionRule::none();
        send_targets(&mut pl, &targets, &mut slot, 1, false, &rule);
        let aside = inbox.with_extension("aside");
        std::fs::rename(&inbox, &aside).unwrap();
        std::os::unix::fs::symlink(&away, &inbox).unwrap();
        let said = undo_last(&mut pl, &mut slot).status;
        assert!(said.contains("leads to another folder"), "{said}");
        // out of the trash the same, before the trash is looked at
        let Some(CullOp::Moved(moved)) = &slot else {
            panic!("the record stays for another try")
        };
        let trashed = TrashEntry {
            idx: 0,
            item: moved[0].item.clone(),
            trash_id: None,
            companions: Vec::new(),
            home: moved[0].home.clone(),
        };
        let mut other = Some(CullOp::Trashed(vec![trashed]));
        let said = undo_last(&mut pl, &mut other).status;
        assert!(said.contains("leads to another folder"), "{said}");
        // auditer 651d90c5 (T-591): nobody knows where it was, so it goes nowhere
        if let Some(CullOp::Trashed(of)) = &mut other {
            of[0].home = None;
        }
        let said = undo_last(&mut pl, &mut other).status;
        assert!(said.contains("nobody noted"), "{said}");
        assert_eq!(std::fs::read_dir(&away).unwrap().count(), 0);
        assert!(bin.join("img_0.png").exists());
        std::fs::remove_file(&inbox).unwrap();
        std::fs::rename(&aside, &inbox).unwrap();
        undo_last(&mut pl, &mut slot);
        assert!(slot.is_none() && inbox.join("img_0.png").exists());
        cleanup(&[&inbox, &bin, &away]);
    }

    /// A file that no trash knows, as after a yes to Windows' "delete it for good?": its entry stood before every older step.
    #[test]
    fn what_is_in_no_trash_leaves_the_history() {
        let (inbox, bin, mut pl, _) = setup(2, 0);
        let gone = inbox.join("img_0.png");
        std::fs::remove_file(&gone).unwrap();
        let entry = TrashEntry {
            idx: 0,
            item: pl.items()[0].clone(),
            trash_id: None,
            companions: Vec::new(),
            home: crate::os::real_place(&inbox),
        };
        let mut slot = Some(CullOp::Trashed(vec![entry]));
        let said = undo_last(&mut pl, &mut slot).status;
        assert!(slot.is_none(), "{said}");
        assert!(
            said.contains("1 failed: ") && !said.contains("retries"),
            "{said}"
        );
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn history_style_undo_redo_of_two_moves_and_a_copy() {
        use crate::history::{Action, History, Redo};
        let rule = CompanionRule::builtin();
        let (inbox, bin, mut pl, targets) = setup(4, 0);
        let mut h = History::new(100, 0);
        let mut slot = None;
        // Two accidental moves (img_0, then img_1 slides in and goes too) and a copy of img_2.
        for _ in 0..2 {
            send_targets(&mut pl, &targets, &mut slot, 1, false, &rule);
            h.push(Action::Cull(slot.take().unwrap()));
        }
        send_targets(&mut pl, &targets, &mut slot, 1, true, &rule);
        h.push(Action::Cull(slot.take().unwrap()));
        assert_eq!(ids(&pl), vec![2, 3]);
        assert!(bin.join("img_2.png").exists());
        // Three undos walk back newest first: the copy is removed, then both moves come back.
        while let Some((Action::Cull(op), attached)) = h.pop_undo() {
            let mut slot = Some(op);
            let (_, redo) = undo_op(&mut pl, &mut slot, attached);
            assert!(slot.is_none());
            h.push_redo(Redo::Cull(redo.unwrap()));
        }
        assert_eq!(ids(&pl), vec![0, 1, 2, 3]);
        assert!(!bin.join("img_2.png").exists());
        assert!(inbox.join("img_0.png").exists() && inbox.join("img_1.png").exists());
        // Redo the newest undo (the first move, img_0): it goes to the same bin again.
        let Some(Redo::Cull(r)) = h.pop_redo() else {
            panic!("redo")
        };
        let o = redo(&mut pl, &mut slot, &r, &rule);
        assert!(o.status.contains("moved img_0.png"), "{}", o.status);
        assert!(bin.join("img_0.png").exists());
        assert!(matches!(slot, Some(CullOp::Moved(_))));
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn detached_undo_restores_the_file_but_leaves_the_list_alone() {
        let rule = CompanionRule::builtin();
        let (inbox, bin, mut pl, targets) = setup(3, 0);
        let mut slot = None;
        send_targets(&mut pl, &targets, &mut slot, 1, false, &rule);
        // The user opened another folder: a fresh list.
        let other = scratch();
        std::fs::write(other.join("x.png"), b"x").unwrap();
        pl.replace(std::iter::once(Source::File(other.join("x.png"))), 0);
        let (o, redo) = undo_op(&mut pl, &mut slot, false);
        assert_eq!(o.status, "undo: moved 1 back");
        assert!(inbox.join("img_0.png").exists(), "the file is back on disk");
        assert_eq!(pl.items().len(), 1, "the other folder's list is untouched");
        assert!(redo.is_none(), "no redo across a folder switch");
        cleanup(&[&inbox, &bin, &other]);
    }

    #[test]
    fn move_undo_round_trip_restores_position_and_cursor() {
        let (inbox, bin, mut pl, targets) = setup(4, 1);
        let mut undo = None;
        let o = send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            false,
            &CompanionRule::builtin(),
        );
        assert!(o.changed, "culling the current image advances");
        assert_eq!(ids(&pl), vec![0, 2, 3]);
        assert_eq!(pl.current_id(), Some(2), "the next image slid in");
        assert!(bin.join("img_1.png").exists());
        assert!(matches!(undo, Some(CullOp::Moved(_))));

        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        assert!(o.changed);
        assert_eq!(o.invalidated_ids, vec![1]);
        assert_eq!(ids(&pl), vec![0, 1, 2, 3]);
        assert_eq!(pl.current_id(), Some(1), "undo shows the restored image");
        assert!(inbox.join("img_1.png").exists());
        assert!(!bin.join("img_1.png").exists());
        assert!(undo.is_none());
        cleanup(&[&inbox, &bin]);
    }

    /// A RAW alone in its folder is a list item (T-053): a cull moves it with its own sidecars
    /// and its second RAW of the same stem, and u brings them all back.
    #[test]
    fn a_lone_raw_moves_with_its_sidecars_and_comes_back_on_undo() {
        let inbox = scratch();
        let bin = scratch();
        for f in ["s.NEF", "s.xmp", "s.NEF.xmp", "s.dng", "t.jpg"] {
            std::fs::write(inbox.join(f), b"x").unwrap();
        }
        let mut files = vec![
            inbox.join("s.NEF"),
            inbox.join("s.dng"),
            inbox.join("t.jpg"),
        ];
        crate::scan::drop_paired_raws(&mut files);
        assert_eq!(
            files,
            [inbox.join("s.NEF"), inbox.join("t.jpg")],
            "one item per stem"
        );
        let mut pl = Playlist::new(files.into_iter().map(Source::File), 0);
        let mut undo = None;
        let o = send_to_dir(
            &mut pl,
            &mut undo,
            &[0],
            &bin,
            false,
            "u to undo",
            &CompanionRule::builtin(),
        );
        assert_eq!(o.status, "moved s.NEF +3 companions  (u to undo)");
        for f in ["s.NEF", "s.xmp", "s.NEF.xmp", "s.dng"] {
            assert!(
                bin.join(f).exists() && !inbox.join(f).exists(),
                "{f} travelled"
            );
        }
        assert!(inbox.join("t.jpg").exists());
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        for f in ["s.NEF", "s.xmp", "s.NEF.xmp", "s.dng"] {
            assert!(
                inbox.join(f).exists() && !bin.join(f).exists(),
                "{f} came back"
            );
        }
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn companions_travel_on_move_and_copy_and_come_back_on_undo() {
        let inbox = scratch();
        let bin = scratch();
        for f in [
            "a.jpg",
            "a.xmp",
            "a.jpg.xmp",
            "a.cr2",
            "a.txt",
            "a.png",
            "b.jpg",
            "b.xmp",
        ] {
            std::fs::write(inbox.join(f), b"x").unwrap();
        }
        let mut pl = Playlist::new(
            ["a.jpg", "a.png", "b.jpg"]
                .iter()
                .map(|f| Source::File(inbox.join(f))),
            0,
        );
        let mut undo = None;
        let o = send_to_dir(
            &mut pl,
            &mut undo,
            &[0],
            &bin,
            false,
            "u to undo",
            &CompanionRule::builtin(),
        );
        assert_eq!(o.status, "moved a.jpg +4 companions  (u to undo)");
        for f in ["a.jpg", "a.xmp", "a.jpg.xmp", "a.cr2", "a.txt"] {
            assert!(bin.join(f).exists(), "{f} travelled");
            assert!(!inbox.join(f).exists());
        }
        assert!(inbox.join("a.png").exists() && inbox.join("b.jpg").exists());
        assert!(inbox.join("b.xmp").exists());
        assert_eq!(ids(&pl), vec![1, 2]);
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        for f in ["a.jpg", "a.xmp", "a.jpg.xmp", "a.cr2", "a.txt"] {
            assert!(inbox.join(f).exists(), "{f} came back");
            assert!(!bin.join(f).exists());
        }
        // copy: the companions are copied and the undo deletes every copy
        let o = send_to_dir(
            &mut pl,
            &mut undo,
            &[0],
            &bin,
            true,
            "u to undo",
            &CompanionRule::builtin(),
        );
        assert_eq!(o.status, "copied a.jpg +4 companions  (u to undo)");
        assert!(bin.join("a.cr2").exists());
        undo_last(&mut pl, &mut undo);
        assert!(!bin.join("a.cr2").exists() && !bin.join("a.jpg").exists());
        assert!(inbox.join("a.cr2").exists());
        // companions off: only the image moves
        let o = send_to_dir(
            &mut pl,
            &mut undo,
            &[0],
            &bin,
            false,
            "u to undo",
            &CompanionRule::none(),
        );
        assert_eq!(o.status, "moved a.jpg  (u to undo)");
        assert!(inbox.join("a.xmp").exists());
        undo_last(&mut pl, &mut undo);
        // permanent delete takes the companions along (no undo)
        let mut pl2 = Playlist::new(std::iter::once(Source::File(inbox.join("b.jpg"))), 0);
        let o = trash_targets(&mut pl2, &mut undo, true, &CompanionRule::builtin());
        assert_eq!(o.status, "deleted b.jpg +1 companion  (permanent, no undo)");
        assert!(!inbox.join("b.jpg").exists() && !inbox.join("b.xmp").exists());
        cleanup(&[&inbox, &bin]);
    }

    /// T-621: the picture was renamed for the one that had its name there, its RAW and its sidecars were not, and joined
    /// that other picture. A name that is not UTF-8 is a name too.
    #[test]
    fn a_name_that_is_taken_there_renames_the_picture_and_its_companions_alike() {
        let stems = [
            OsString::from("IMG_1"),
            #[cfg(target_os = "linux")]
            std::os::unix::ffi::OsStringExt::from_vec(b"IMG\xff".to_vec()),
        ];
        let rests = [".JPG", ".CR2", ".xmp", ".JPG.xmp"];
        for (stem, copy, there) in stems
            .iter()
            .flat_map(|s| [false, true].map(|c| (s, c)))
            .flat_map(|(s, c)| [".JPG", ".CR2", ".JPG.xmp"].map(|t| (s, c, t)))
        {
            let (inbox, bin) = (scratch(), scratch());
            let at = |dir: &Path, n: &str, rest: &str| {
                let mut name = stem.clone();
                name.push(n);
                name.push(rest);
                dir.join(name)
            };
            for rest in rests {
                std::fs::write(at(&inbox, "", rest), rest).unwrap();
            }
            std::fs::write(at(&bin, "", there), "another picture's").unwrap();
            let mut pl = Playlist::new([Source::File(at(&inbox, "", ".JPG"))], 0);
            let mut undo = None;
            let rule = CompanionRule::builtin();
            let o = send_to_dir(&mut pl, &mut undo, &[0], &bin, copy, "", &rule);
            assert!(o.status.contains("+3 companions"), "{}", o.status);
            for rest in rests {
                let read = std::fs::read(at(&bin, " (1)", rest));
                assert_eq!(
                    read.ok().as_deref(),
                    Some(rest.as_bytes()),
                    "{there} {rest}"
                );
            }
            assert_eq!(std::fs::read_dir(&bin).unwrap().count(), 5);
            undo_last(&mut pl, &mut undo);
            assert_eq!(std::fs::read_dir(&bin).unwrap().count(), 1);
            for rest in rests {
                assert!(at(&inbox, "", rest).exists(), "{rest} is back");
            }
            cleanup(&[&inbox, &bin]);
        }
    }

    /// Two pictures of one name and one RAW: it goes along once, and nobody is told that something failed.
    #[test]
    fn two_pictures_that_share_a_raw_take_it_along_once() {
        for permanent in [None, Some(true)] {
            let (inbox, bin) = (scratch(), scratch());
            for n in ["a.jpg", "a.png", "a.cr2"] {
                std::fs::write(inbox.join(n), n).unwrap();
            }
            let both = ["a.jpg", "a.png"].map(|n| Source::File(inbox.join(n)));
            let mut pl = Playlist::new(both, 0);
            let mut undo = None;
            let rule = CompanionRule::builtin();
            let o = match permanent {
                Some(p) => trash_ids(&mut pl, &mut undo, &[0, 1], p, &rule),
                None => send_to_dir(&mut pl, &mut undo, &[0, 1], &bin, false, "", &rule),
            };
            assert!(o.status.contains("2 images +1 companion"), "{}", o.status);
            assert!(!o.status.contains("failed"), "{}", o.status);
            if permanent.is_none() {
                for n in ["a.jpg", "a.png", "a.cr2"] {
                    assert_eq!(std::fs::read(bin.join(n)).unwrap(), n.as_bytes());
                }
            }
            cleanup(&[&inbox, &bin]);
        }
    }

    #[test]
    fn send_to_dir_moves_an_explicit_id_set_and_undoes() {
        let (inbox, bin, mut pl, _) = setup(4, 0);
        let drop_bin = scratch();
        let mut undo = None;
        // a drop of ids 2 + 3 while the cursor sits on 0: the current image is untouched
        let o = send_to_dir(
            &mut pl,
            &mut undo,
            &[2, 3],
            &drop_bin,
            false,
            "u to undo",
            &CompanionRule::builtin(),
        );
        assert_eq!(o.status, "moved 2 images  (u to undo)");
        assert!(!o.changed);
        assert_eq!(ids(&pl), vec![0, 1]);
        assert!(drop_bin.join("img_2.png").exists() && drop_bin.join("img_3.png").exists());
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 2 back");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3]);
        // a copy leaves the list alone
        let o = send_to_dir(
            &mut pl,
            &mut undo,
            &[1],
            &drop_bin,
            true,
            "u to undo",
            &CompanionRule::builtin(),
        );
        assert_eq!(o.status, "copied img_1.png  (u to undo)");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3]);
        assert!(drop_bin.join("img_1.png").exists() && inbox.join("img_1.png").exists());
        assert_eq!(
            send_to_dir(
                &mut pl,
                &mut undo,
                &[],
                &drop_bin,
                false,
                "",
                &CompanionRule::builtin()
            )
            .status,
            "no image"
        );
        cleanup(&[&inbox, &bin, &drop_bin]);
    }

    #[test]
    fn batch_move_before_cursor_keeps_current_and_undo_lands_on_lowest() {
        let (inbox, bin, mut pl, targets) = setup(5, 3); // cursor on id 3
        pl.mark_toggle(0);
        pl.mark_toggle(1);
        let mut undo = None;
        let o = send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            false,
            &CompanionRule::builtin(),
        );
        assert!(!o.changed, "the current image was not touched");
        assert_eq!(ids(&pl), vec![2, 3, 4]);
        assert_eq!(pl.current_id(), Some(3));
        assert_eq!(pl.cursor(), 1);
        assert_eq!(pl.marked_count(), 0, "auto-unmarked");

        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 2 back");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3, 4]);
        assert_eq!(pl.cursor(), 0, "cursor lands on the lowest restored item");
        assert!(o.changed);
        assert_eq!(o.invalidated_ids, vec![0, 1]);
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn undo_keeps_failed_entries_for_retry() {
        let (inbox, bin, mut pl, targets) = setup(3, 0);
        let mut undo = None;
        send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            false,
            &CompanionRule::builtin(),
        );
        assert_eq!(ids(&pl), vec![1, 2]);
        // Something else appears at the original path.
        std::fs::write(inbox.join("img_0.png"), b"occupant").unwrap();

        let o = undo_last(&mut pl, &mut undo);
        assert!(
            o.status
                .starts_with("undo: moved 0 back, 1 failed (u retries):"),
            "{}",
            o.status
        );
        assert!(!o.changed);
        assert!(o.invalidated_ids.is_empty());
        assert_eq!(
            ids(&pl),
            vec![1, 2],
            "no phantom entry for the unrestored file"
        );
        assert_eq!(
            std::fs::read(inbox.join("img_0.png")).unwrap(),
            b"occupant",
            "the occupant was not clobbered"
        );
        assert!(
            bin.join("img_0.png").exists(),
            "the moved file stays in the bin"
        );
        assert!(
            matches!(&undo, Some(CullOp::Moved(entries)) if entries.len() == 1),
            "the failed entry is kept for a retry"
        );

        std::fs::remove_file(inbox.join("img_0.png")).unwrap();
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        assert_eq!(ids(&pl), vec![0, 1, 2]);
        assert_eq!(pl.current_id(), Some(0));
        assert!(undo.is_none());
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn undo_partial_failure_preserves_relative_order() {
        let (inbox, bin, mut pl, targets) = setup(6, 0);
        for id in [2, 3, 4] {
            pl.mark_toggle(id);
        }
        let mut undo = None;
        send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            false,
            &CompanionRule::builtin(),
        );
        assert_eq!(ids(&pl), vec![0, 1, 5]);
        std::fs::write(inbox.join("img_2.png"), b"occupant").unwrap();

        let o = undo_last(&mut pl, &mut undo);
        assert!(o.status.contains("moved 2 back, 1 failed"), "{}", o.status);
        assert_eq!(
            ids(&pl),
            vec![0, 1, 3, 4, 5],
            "3 and 4 land in order, below 5"
        );
        assert_eq!(pl.cursor(), 2, "on the lowest restored (id 3)");
        assert_eq!(o.invalidated_ids, vec![3, 4]);

        std::fs::remove_file(inbox.join("img_2.png")).unwrap();
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3, 4, 5], "the retry lands exactly");
        assert_eq!(pl.current_id(), Some(2));
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn failed_op_keeps_previous_undo_record() {
        let (inbox, bin, mut pl, targets) = setup(3, 0);
        let mut undo = None;
        send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            false,
            &CompanionRule::builtin(),
        ); // id 0 -> bin, undoable
        assert_eq!(pl.current_id(), Some(1));
        // The current file vanishes behind blik's back; the next move can do nothing.
        std::fs::remove_file(inbox.join("img_1.png")).unwrap();
        let o = send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            false,
            &CompanionRule::builtin(),
        );
        assert!(
            o.status.starts_with("nothing moved (1 failed: "),
            "{}",
            o.status
        );
        assert!(!o.changed);
        assert_eq!(ids(&pl), vec![1, 2], "a failed move removes nothing");
        assert!(
            matches!(&undo, Some(CullOp::Moved(entries)) if entries.len() == 1 && entries[0].item.id == 0),
            "the previous undo record survived the failed op"
        );
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        assert_eq!(ids(&pl), vec![0, 1, 2]);
        // Same rule for permanent delete: deleting nothing does not clear the (now empty) undo slot.
        send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            false,
            &CompanionRule::builtin(),
        ); // id 0 -> bin again
        assert!(undo.is_some());
        pl.go(0); // current = id 1, whose file is gone
        let o = trash_targets(&mut pl, &mut undo, true, &CompanionRule::builtin());
        assert!(
            o.status.starts_with("nothing deleted (1 failed: "),
            "{}",
            o.status
        );
        assert!(
            undo.is_some(),
            "a no-op permanent delete keeps the undo record"
        );
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn copy_undo_treats_missing_copy_as_done() {
        let (inbox, bin, mut pl, targets) = setup(2, 0);
        let mut undo = None;
        let o = send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            true,
            &CompanionRule::builtin(),
        );
        assert!(!o.changed);
        assert_eq!(ids(&pl), vec![0, 1], "copy leaves the list alone");
        assert!(bin.join("img_0.png").exists());
        std::fs::remove_file(bin.join("img_0.png")).unwrap(); // deleted by hand meanwhile
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: removed 1 copies");
        assert!(undo.is_none());
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn copy_undo_keeps_a_copy_changed_since() {
        // T-030 audit F5: the undo of a copy deleted the copy PERMANENTLY even after it was
        // retouched in the bin; now only bytes blik wrote are deleted.
        let (inbox, bin, mut pl, targets) = setup(2, 0);
        let mut undo = None;
        send_targets(
            &mut pl,
            &targets,
            &mut undo,
            1,
            true,
            &CompanionRule::builtin(),
        );
        let copy = bin.join("img_0.png");
        std::fs::write(&copy, b"my retouch, longer than the copy was").unwrap();
        let o = undo_last(&mut pl, &mut undo);
        assert!(
            o.status.contains("changed since the copy - kept"),
            "{}",
            o.status
        );
        assert_eq!(
            std::fs::read(&copy).unwrap(),
            b"my retouch, longer than the copy was"
        );
        assert!(undo.is_none(), "a kept copy is not retried");
        cleanup(&[&inbox, &bin]);
    }

    /// auditer ad53e85c (T-645) and d3a417fe (T-649): a program that saves as many bytes and sets the old time again, on a disk
    /// that keeps two times and on one that keeps one.
    #[test]
    fn copy_undo_keeps_a_copy_saved_under_its_old_time() {
        for disk in ["", crate::testutil::CARD] {
            let (inbox, bin, mut pl, mut targets) = setup(2, 0);
            let dir = bin.join(disk);
            targets[0] = Some(dir.clone());
            std::fs::write(inbox.join("img_0.xmp"), b"stars").unwrap();
            let mut undo = None;
            let rule = CompanionRule::builtin();
            send_targets(&mut pl, &targets, &mut undo, 1, true, &rule);
            let copy = dir.join("img_0.png");
            let work = crate::testutil::save_under_the_old_time(&copy);
            let o = undo_last(&mut pl, &mut undo);
            assert!(
                o.status.contains("changed since the copy - kept"),
                "{}",
                o.status
            );
            assert_eq!(std::fs::read(&copy).unwrap(), work);
            assert!(!dir.join("img_0.xmp").exists(), "nobody touched that one");
            cleanup(&[&inbox, &bin]);
        }
    }

    /// Where no time tells and the original is gone, the copy may be the last one: it stays, and the undo says why.
    #[test]
    fn copy_undo_on_a_card_keeps_what_it_cannot_compare() {
        let (inbox, bin, mut pl, mut targets) = setup(1, 0);
        let dir = bin.join(crate::testutil::CARD);
        targets[0] = Some(dir.clone());
        let mut undo = None;
        let rule = CompanionRule::builtin();
        send_targets(&mut pl, &targets, &mut undo, 1, true, &rule);
        std::fs::remove_file(inbox.join("img_0.png")).unwrap();
        let o = undo_last(&mut pl, &mut undo);
        assert!(o.status.contains("may have changed"), "{}", o.status);
        assert!(dir.join("img_0.png").exists());
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn status_line_shapes() {
        assert_eq!(
            status("moved", Some("a.png"), 1, 0, 0, None, "folder 1, u to undo"),
            "moved a.png  (folder 1, u to undo)"
        );
        assert_eq!(
            status("moved", Some("a.png"), 1, 2, 0, None, "folder 1, u to undo"),
            "moved a.png +2 companions  (folder 1, u to undo)"
        );
        assert_eq!(
            status(
                "moved",
                Some("a.png"),
                3,
                0,
                1,
                Some("boom"),
                "folder 1, u to undo"
            ),
            "moved 3 images (1 failed: boom)  (folder 1, u to undo)"
        );
        assert_eq!(
            status(
                "moved",
                Some("a.png"),
                0,
                0,
                1,
                Some("boom"),
                "folder 1, u to undo"
            ),
            "nothing moved (1 failed: boom)"
        );
        let (none, mut busy) = (Tally::default(), Tally::default());
        busy.fail("busy".to_string());
        assert_eq!(
            undo_status("moved", "back", 2, 2, 0, None, &none),
            "undo: moved 2 back"
        );
        assert_eq!(
            undo_status("restored", "from trash", 1, 3, 1, Some("gone"), &none),
            "undo: restored 1 from trash, 2 failed (u retries): gone"
        );
        assert_eq!(
            undo_status("restored", "from trash", 1, 3, 2, Some("gone"), &none),
            "undo: restored 1 from trash, 2 failed: gone"
        );
        assert_eq!(
            undo_status("moved", "back", 1, 1, 0, None, &busy),
            "undo: moved 1 back; 1 companion file not restored: busy"
        );
    }

    #[test]
    fn a_job_runs_on_another_thread_while_the_user_riffles() {
        // T-049: plan on the UI thread, run on a worker, the cursor moves meanwhile, then apply
        let (inbox, bin, mut pl, targets) = setup(5, 1);
        let mut undo = None;
        let job = plan_targets(
            &pl,
            &pl.action_targets(),
            &targets,
            1,
            false,
            &CompanionRule::builtin(),
        )
        .unwrap();
        assert_eq!((job.len(), job.verb()), (1, "moving"));
        let worker = std::thread::spawn(move || job.run(&|| {}));
        pl.go(3); // riffled on while the move ran
        let done = worker.join().unwrap();
        assert!(
            !inbox.join("img_1.png").exists(),
            "the file moved before apply"
        );
        assert_eq!(ids(&pl), vec![0, 1, 2, 3, 4], "the list waits for apply");
        let (o, _) = apply(&mut pl, &mut undo, done);
        assert_eq!(o.status, "moved img_1.png  (folder 1, u to undo)");
        assert_eq!(
            ids(&pl),
            vec![0, 2, 3, 4],
            "removed by id, not by the old cursor"
        );
        assert_eq!(
            pl.current_id(),
            Some(3),
            "the image the user went to stays current"
        );
        assert!(!o.changed);
        // the undo the same way: back at its old place, with the cursor on it
        let job = plan_undo(&mut undo, true).unwrap();
        assert!(undo.is_none(), "taken out while it runs");
        let done = std::thread::spawn(move || job.run(&|| {})).join().unwrap();
        pl.go(0);
        let (o, redo) = apply(&mut pl, &mut undo, done);
        assert_eq!(o.status, "undo: moved 1 back");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3, 4]);
        assert_eq!(pl.current_id(), Some(1));
        assert!(inbox.join("img_1.png").exists() && !bin.join("img_1.png").exists());
        assert!(matches!(redo, Some(CullRedo::Send { copy: false, .. })));
        cleanup(&[&inbox, &bin]);
    }

    /// However many go in one call: a picture that stays keeps its companions, and each takes its own along.
    #[test]
    fn many_at_once_leave_with_their_own_companions() {
        for at_once in [1, 3, 100] {
            let (inbox, bin, pl, _) = setup(7, 0);
            for n in [0, 2, 3, 5] {
                std::fs::write(inbox.join(format!("img_{n}.xmp")), b"x").unwrap();
            }
            std::fs::write(inbox.join("img_5.txt"), b"x").unwrap();
            let ids: Vec<ItemId> = (0..7).collect();
            let planned = with_theirs(plan(&pl, &ids), &CompanionRule::builtin());
            // this one cannot go: a folder took its place
            std::fs::remove_file(inbox.join("img_2.png")).unwrap();
            std::fs::create_dir(inbox.join("img_2.png")).unwrap();
            let ticks = std::cell::Cell::new(0);
            let done = run_trash(planned, true, at_once, &|| ticks.set(ticks.get() + 1));
            let Done::Trash { entries, tally, .. } = done else {
                unreachable!()
            };
            assert_eq!(ticks.get(), 7);
            assert_eq!((tally.errors, tally.companions), (1, 4), "{at_once}");
            assert_eq!(tally.first_label.as_deref(), Some("img_0.png"));
            let went = |e: &TrashEntry| (e.idx, e.companions.len(), e.home.is_some());
            let went: Vec<_> = entries.iter().map(went).collect();
            let theirs = [(0, 1), (1, 0), (3, 1), (4, 0), (5, 2), (6, 0)];
            assert_eq!(went, theirs.map(|(idx, n)| (idx, n, true)), "{at_once}");
            for e in &entries {
                let stem = format!("img_{}.", e.idx);
                let own = |c: &PathBuf| c.file_name().unwrap().to_string_lossy().starts_with(&stem);
                assert!(e.companions.iter().all(|(c, _)| own(c)));
            }
            let left = std::fs::read_dir(&inbox).unwrap().count();
            assert_eq!(left, 2, "img_2 and its companion stay");
            cleanup(&[&inbox, &bin]);
        }
    }

    #[test]
    fn a_job_ticks_once_per_image_and_counts_trash_and_copy_verbs() {
        let (inbox, bin, mut pl, _) = setup(3, 0);
        for id in [0, 1, 2] {
            pl.mark_toggle(id);
        }
        let ticks = std::cell::Cell::new(0);
        let job = plan_send(
            &pl,
            &pl.action_targets(),
            &bin,
            true,
            "u",
            &CompanionRule::builtin(),
        )
        .unwrap();
        assert_eq!(job.verb(), "copying");
        let mut undo = None;
        let (o, _) = apply(&mut pl, &mut undo, job.run(&|| ticks.set(ticks.get() + 1)));
        assert_eq!(ticks.get(), 3);
        assert_eq!(o.status, "copied 3 images  (u)");
        let job = plan_trash(&pl, &[0], true, &CompanionRule::builtin()).unwrap();
        assert_eq!(job.verb(), "deleting");
        assert!(plan_trash(&pl, &[], false, &CompanionRule::builtin()).is_err());
        assert!(plan_undo(&mut None, true).is_err());
        cleanup(&[&inbox, &bin]);
    }
}
