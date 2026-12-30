//! F2, rename from the GUI (T-227, D-281, DESIGN 28): the marked (else the shown) pictures by
//! `[organize] rename_pattern`. A worker plans (`organize::plan_with`, which reads EXIF and lists the
//! folders), the plan waits on the status line for Enter (any other key drops it), a worker carries
//! it out (`organize::apply`, its undo log beside `blik rename`'s), and u / U undo and redo it.
//! `datefolders_marked` (T-338) is the same run with `blik datefolders`' kind: the files move into
//! `[organize] folder_pattern` folders under their own, its count line waits for Enter.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use eframe::egui;

use blik_core::history::{Action, Redo};
use blik_core::organize::{self, Move, Plan};

use crate::{style, App};

/// Where F2's rename (or a datefolders run) stands; the `&str` is the organize kind's name.
pub(crate) enum RenameRun {
    /// A worker plans it.
    Planning(Receiver<Plan>, &'static str),
    /// The plan waits on the status line for Enter.
    Ready(Plan, Waits, &'static str),
    /// A worker moves the files (an apply, a redo or an undo).
    Working(Receiver<Done>),
}

/// What stands at the bottom left while the plan waits.
#[derive(Clone)]
pub(crate) enum Waits {
    /// A datefolders run: the status line.
    Line(String),
    /// F2: the old name over the new one, the keys beside them (NAME-A, D-427).
    Names(organize::RenameWords),
}

/// The organize kinds the GUI runs: `blik rename` and `blik datefolders` (T-338).
pub(crate) const RENAME: &str = "rename";
pub(crate) const DATEFOLDERS: &str = "datefolders";

/// The kind as the window names it; `blik datefolders` and the log keep their word.
fn shown(kind: &'static str) -> &'static str {
    match kind {
        DATEFOLDERS => "move into date folders",
        _ => kind,
    }
}

/// A kind's words on the plate: (doing, done), "renaming" / "renamed N files".
fn words(kind: &str) -> (&'static str, &'static str) {
    if kind == DATEFOLDERS {
        (
            "moving into date folders",
            "moved {} files into date folders",
        )
    } else {
        ("renaming", "renamed {} files")
    }
}

/// What a worker finished.
pub(crate) enum Done {
    Applied {
        plan: Plan,
        log: PathBuf,
        result: Result<organize::Applied, String>,
        redo: bool,
        kind: &'static str,
    },
    Undone {
        log: PathBuf,
        moves: Vec<Move>,
        result: Result<organize::Undone, String>,
        /// Which of `moves` are back.
        back: Vec<bool>,
        attached: bool,
        kind: &'static str,
    },
}

impl App {
    /// F2: plan the rename of the marked (else the shown) pictures on a worker.
    pub(crate) fn rename_marked(&mut self, ctx: &egui::Context) {
        self.organize_marked(RENAME, ctx);
    }

    /// `datefolders_marked` (T-338): plan `blik datefolders` on the marked (else the shown) pictures.
    pub(crate) fn datefolders_marked(&mut self, ctx: &egui::Context) {
        self.organize_marked(DATEFOLDERS, ctx);
    }

    /// Plan an organize run of `kind` on the marked (else the shown) pictures on a worker.
    fn organize_marked(&mut self, kind_name: &'static str, ctx: &egui::Context) {
        if self.rename.is_some() {
            self.alert(format!(
                "{}: still busy with the last one",
                shown(kind_name)
            ));
            return;
        }
        if self.disk_busy() || self.batch_busy() {
            return;
        }
        let targets = self.playlist.action_targets();
        let paths = self.playlist.files_of(&targets);
        if paths.is_empty() {
            self.alert(if kind_name == DATEFOLDERS {
                "move into date folders: nothing to move (it moves files on disk)"
            } else {
                "rename: nothing to rename (it renames files on disk)"
            });
            return;
        }
        let kind = if kind_name == DATEFOLDERS {
            organize::Kind::DateFolders {
                pattern: self.folder_pattern.clone(),
                root: None,
            }
        } else {
            organize::Kind::Rename {
                pattern: self.rename_pattern.clone(),
            }
        };
        let wants_genre = match &kind {
            organize::Kind::Rename { pattern } => organize::wants_genre(pattern),
            _ => false,
        };
        if wants_genre && !self.genre_on {
            self.alert("rename: {genre} in [organize] rename_pattern needs the genre plugin, which is off ([plugins] wasm, genre)");
            return;
        }
        let rule = self.companions.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-rename".into())
            .spawn(move || {
                let inputs: Vec<organize::Input> = paths
                    .into_iter()
                    .map(|path| {
                        let base = path.parent().unwrap_or(Path::new("/")).to_path_buf();
                        organize::Input { path, base }
                    })
                    .collect();
                let plan = plan_on_worker(&inputs, &kind, &rule, wants_genre);
                if tx.send(plan).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => {
                self.status = Some(format!(
                    "{}: planning {} ...",
                    shown(kind_name),
                    targets.len()
                ));
                self.rename = Some(RenameRun::Planning(rx, kind_name));
            }
            Err(e) => self.alert(format!("{}: cannot start: {e}", shown(kind_name))),
        }
    }

    /// The plan waits for Enter: the key loop gives it every key.
    pub(crate) fn rename_waits(&self) -> bool {
        matches!(self.rename, Some(RenameRun::Ready(..)))
    }

    /// A key while the plan waits: Enter carries it out, anything else drops it.
    pub(crate) fn rename_key(&mut self, enter: bool, ctx: &egui::Context) {
        let Some(RenameRun::Ready(plan, _, kind)) = self.rename.take() else {
            return;
        };
        if !enter {
            self.status = Some(format!("{} cancelled", shown(kind)));
            if self.verbose {
                println!("blik: {kind} cancelled");
            }
            return;
        }
        self.rename_apply(plan, false, kind, ctx);
    }

    /// Carry out `plan` on a worker with a new undo log named for `kind`, as the CLI's are.
    fn rename_apply(&mut self, plan: Plan, redo: bool, kind: &'static str, ctx: &egui::Context) {
        let Some(dir) = organize::log_dir() else {
            self.alert(format!(
                "{}: no state folder for the undo log (set XDG_STATE_HOME or HOME)",
                shown(kind)
            ));
            return;
        };
        let log = organize::new_log_path(&dir, kind);
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-rename".into())
            .spawn(move || {
                let result = organize::apply(&plan, &log, kind);
                let done = Done::Applied {
                    plan,
                    log,
                    result,
                    redo,
                    kind,
                };
                if tx.send(done).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => {
                self.status = Some(format!("{} ...", words(kind).0));
                self.rename = Some(RenameRun::Working(rx));
            }
            Err(e) => self.alert(format!("{}: cannot start: {e}", shown(kind))),
        }
    }

    /// u on a rename or a datefolders run: reverse its log on a worker.
    pub(crate) fn rename_undo(
        &mut self,
        log: PathBuf,
        moves: Vec<Move>,
        kind: &'static str,
        attached: bool,
        ctx: &egui::Context,
    ) {
        if self.rename.is_some() {
            self.history
                .push_back_failed(Action::Renamed { log, moves, kind }, attached);
            self.alert(format!("{}: still busy with the last one", shown(kind)));
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-rename".into())
            .spawn(move || {
                let result = organize::undo(&log);
                let back = |m: &Move| m.from.exists() && !m.to.exists();
                let done = Done::Undone {
                    back: moves.iter().map(back).collect(),
                    log,
                    moves,
                    result,
                    attached,
                    kind,
                };
                if tx.send(done).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => {
                self.status = Some(format!("undoing the {} ...", shown(kind)));
                self.rename = Some(RenameRun::Working(rx));
            }
            Err(e) => self.alert(format!("{}: cannot start the undo: {e}", shown(kind))),
        }
    }

    /// U on an undone rename or datefolders run: the same moves again, with a new log.
    pub(crate) fn rename_redo(
        &mut self,
        moves: Vec<Move>,
        kind: &'static str,
        ctx: &egui::Context,
    ) {
        if self.rename.is_some() {
            self.history.push_redo(Redo::Renamed(moves, kind));
            self.alert(format!("{}: still busy with the last one", shown(kind)));
            return;
        }
        self.rename_apply(organize::plan_of(moves), true, kind, ctx);
    }

    /// Each frame: the plan or the moves when a worker ends; the plan's line stays on the status line
    /// while it waits.
    pub(crate) fn poll_rename(&mut self) {
        match self.rename.take() {
            None => {}
            Some(RenameRun::Ready(plan, waits, kind)) => {
                self.status = match &waits {
                    Waits::Line(line) => Some(line.clone()),
                    Waits::Names(_) => None,
                };
                self.rename = Some(RenameRun::Ready(plan, waits, kind));
            }
            Some(RenameRun::Planning(rx, kind)) => match rx.try_recv() {
                Ok(plan) => self.rename_planned(plan, kind),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.rename = Some(RenameRun::Planning(rx, kind));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert(format!("{}: the plan stopped", shown(kind)));
                }
            },
            Some(RenameRun::Working(rx)) => match rx.try_recv() {
                Ok(done) => self.rename_done(done),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.rename = Some(RenameRun::Working(rx));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert("rename: the worker stopped");
                }
            },
        }
    }

    /// F2's plan at the bottom left of `area` while it waits; whether it drew.
    pub(crate) fn draw_rename(&self, painter: &egui::Painter, area: egui::Rect) -> bool {
        let Some(RenameRun::Ready(_, Waits::Names(w), _)) = &self.rename else {
            return false;
        };
        let p = &self.palette;
        let (ink, dim) = (style::text(p), style::dim_text(p));
        let keys =
            |t: &str, ink| painter.layout_no_wrap(t.to_string(), style::prop(style::BODY), ink);
        let leaves = if w.rest.is_empty() {
            "Esc leaves".to_string()
        } else {
            format!("Esc leaves   {}", w.rest)
        };
        let right = [keys(&w.enter, ink), keys(&leaves, dim)];
        let right_w = right[0].size().x.max(right[1].size().x);
        // the names give way to the keys, which a long name once pushed out of the window
        let room = (area.width() - 2.0 * style::MARGIN - 24.0 - 24.0 - right_w).max(80.0);
        let name = |parts: &[(&str, egui::Color32)]| {
            let mut job = egui::text::LayoutJob::default();
            for (t, ink) in parts {
                job.append(
                    t,
                    0.0,
                    egui::TextFormat::simple(style::mono(style::BODY), *ink),
                );
            }
            job.wrap = egui::text::TextWrapping::truncate_at_width(room);
            painter.layout_job(job)
        };
        let accent = crate::color(p.accent);
        let new: Vec<(&str, egui::Color32)> = w
            .new
            .iter()
            .map(|(t, lit)| (t.as_str(), if *lit { accent } else { ink }))
            .collect();
        let left = [name(&[(&w.old, dim)]), name(&new)];
        let left_w = left[0].size().x.max(left[1].size().x);
        let line_h = left[0].size().y.max(right[0].size().y) + 4.0;
        let size = egui::vec2(left_w + 24.0 + right_w + 24.0, 2.0 * line_h + 12.0);
        let at = area.left_bottom() + egui::vec2(style::MARGIN, -style::MARGIN);
        let plate = egui::Align2::LEFT_BOTTOM.anchor_size(at, size);
        painter.rect_filled(plate, 5.0, style::plate(p));
        for (x, pair) in [(12.0, left), (12.0 + left_w + 24.0, right)] {
            for (i, galley) in pair.into_iter().enumerate() {
                let y = 6.0 + (i as f32 + 0.5) * line_h - galley.size().y / 2.0;
                painter.galley(plate.min + egui::vec2(x, y), galley, ink);
            }
        }
        true
    }

    fn rename_planned(&mut self, plan: Plan, kind: &'static str) {
        if let Some(e) = &plan.genre_error {
            self.alert(format!(
                "rename: the genre plugin gave no word for {} pictures (skipped): {e}",
                plan.no_genre
            ));
        }
        let waits = if kind == DATEFOLDERS {
            organize::datefolders_line(&plan).map(Waits::Line)
        } else {
            organize::rename_words(&plan).map(Waits::Names)
        };
        let Some(waits) = waits else {
            let skipped = organize::skipped_line(&plan);
            let what = if kind == DATEFOLDERS {
                "move into date folders: nothing to move"
            } else {
                "rename: nothing to rename"
            };
            let line = if skipped.is_empty() {
                what.to_string()
            } else {
                format!("{what}, {skipped}")
            };
            if self.verbose {
                println!("blik: {line}");
            }
            self.status = Some(line);
            return;
        };
        if self.verbose {
            let companions = plan.moves.iter().filter(|m| m.companion).count();
            let first = plan.moves.iter().find(|m| !m.companion);
            println!(
                "blik: {kind} plan {} images {companions} companions{}",
                plan.images,
                first.map_or(String::new(), |m| format!(
                    ": {} -> {}",
                    file_name(&m.from),
                    // datefolders: the folders the pattern made under the file's own
                    m.from
                        .parent()
                        .and_then(|d| m.to.strip_prefix(d).ok())
                        .map_or_else(|| file_name(&m.to), |r| r.display().to_string())
                ))
            );
            match &waits {
                Waits::Line(line) => println!("blik: {kind} line {line}"),
                Waits::Names(w) => {
                    let new: Vec<String> = w
                        .new
                        .iter()
                        .map(|(t, lit)| if *lit { format!("[{t}]") } else { t.clone() })
                        .collect();
                    println!(
                        "blik: {kind} line {} | {} | {} | {}",
                        w.old,
                        new.concat(),
                        w.enter,
                        w.rest
                    );
                }
            }
        }
        self.rename = Some(RenameRun::Ready(plan, waits, kind));
        self.poll_rename();
    }

    fn rename_done(&mut self, done: Done) {
        match done {
            Done::Applied {
                plan,
                log,
                result,
                redo,
                kind,
            } => match result {
                Ok(applied) => {
                    let failed: std::collections::HashSet<&Path> =
                        applied.failed.iter().map(|(p, _)| p.as_path()).collect();
                    let moved: Vec<Move> = plan
                        .moves
                        .into_iter()
                        .filter(|m| !failed.contains(m.from.as_path()))
                        .collect();
                    let pictures = moved.iter().filter(|m| !m.companion);
                    self.follow_renames(pictures.map(|m| (m.from.as_path(), m.to.as_path())));
                    self.tree_follows(&moved);
                    if self.verbose {
                        println!(
                            "blik: {kind} applied {} moved {} failed",
                            applied.moved,
                            applied.failed.len()
                        );
                    }
                    let mut line = words(kind).1.replace("{}", &applied.moved.to_string());
                    if let Some((p, e)) = applied.failed.first() {
                        line = format!(
                            "{line}, {} failed ({}: {e})",
                            applied.failed.len(),
                            file_name(p)
                        );
                    }
                    if applied.moved > 0 {
                        let action = Action::Renamed {
                            log,
                            moves: moved,
                            kind,
                        };
                        let note = if redo {
                            self.history.push_keep_redo(action)
                        } else {
                            self.history.push(action)
                        };
                        line = format!("{line}  (u to undo)");
                        if let Some(n) = note {
                            line = format!("{line}  ({n})");
                        }
                    }
                    if applied.failed.is_empty() {
                        self.status = Some(line);
                    } else {
                        self.alert(line);
                    }
                }
                Err(e) => self.alert(format!("{}: {e}", shown(kind))),
            },
            Done::Undone {
                log,
                moves,
                result,
                back,
                attached,
                kind,
            } => match result {
                Ok(undone) => {
                    let back = moves
                        .iter()
                        .zip(back)
                        .filter(|(m, back)| *back && !m.companion);
                    self.follow_renames(back.map(|(m, _)| (m.to.as_path(), m.from.as_path())));
                    self.tree_follows(&moves);
                    if self.verbose {
                        println!(
                            "blik: {kind} undone {} restored {} refused",
                            undone.restored,
                            undone.refused.len()
                        );
                    }
                    if undone.complete {
                        self.history.push_redo(Redo::Renamed(moves, kind));
                        self.status =
                            Some(format!("{} undone: {} back", shown(kind), undone.restored));
                    } else {
                        let why = undone
                            .refused
                            .first()
                            .map_or(String::new(), |(p, e)| format!(" ({}: {e})", file_name(p)));
                        self.history
                            .push_back_failed(Action::Renamed { log, moves, kind }, attached);
                        self.alert(format!(
                            "{} undone in part: {} back, {} refused{why}; u tries again",
                            shown(kind),
                            undone.restored,
                            undone.refused.len()
                        ));
                    }
                }
                Err(e) => {
                    self.history
                        .push_back_failed(Action::Renamed { log, moves, kind }, attached);
                    self.alert(format!("{} undo: {e}", shown(kind)));
                }
            },
        }
    }

    /// The tree after files went from folder to folder: their numbers, and the folders made for them.
    fn tree_follows(&mut self, moves: &[Move]) {
        let mut dirs = std::collections::HashSet::new();
        for m in moves.iter().filter(|m| m.from.parent() != m.to.parent()) {
            dirs.extend([m.from.parent(), m.to.parent()].into_iter().flatten());
        }
        let above: std::collections::HashSet<&Path> =
            dirs.iter().filter_map(|d| d.parent()).collect();
        for dir in above {
            self.tree.refresh_dir(dir);
        }
        for dir in dirs {
            self.tree.recount(dir);
        }
    }

    /// The list's pictures at each `from` are at its `to` now: their sources follow, their caches forget them.
    fn follow_renames<'a>(&mut self, moves: impl Iterator<Item = (&'a Path, &'a Path)>) {
        let moves: Vec<(&Path, &Path)> = moves.collect();
        self.names_follow(&moves);
        let to: HashMap<&Path, &Path> = moves.into_iter().collect();
        let found = self.playlist.with_files(to.keys().copied());
        let files = found.iter().map(|(from, id)| (*id, to[from].to_path_buf()));
        self.playlist.set_files(files.collect());
        self.after_disk_edits(&found.into_iter().map(|(_, id)| id).collect());
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(
        || p.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The plan, with the genre plugin when the pattern names `{genre}` (T-094).
fn plan_on_worker(
    inputs: &[organize::Input],
    kind: &organize::Kind,
    rule: &blik_core::fileops::CompanionRule,
    wants_genre: bool,
) -> Plan {
    #[cfg(feature = "wasm")]
    if wants_genre {
        let runtime = blik_core::plugin::Runtime::new();
        let genre = |fields: &str| -> Result<String, String> {
            match &runtime {
                Ok(rt) => rt.genre(fields).map(|o| o.value).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            }
        };
        return organize::plan_with(inputs, kind, false, rule, Some(&genre));
    }
    let _ = wants_genre;
    organize::plan_with(inputs, kind, false, rule, None)
}
