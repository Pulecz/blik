//! blik spike - CULL shape. THROWAWAY. Proves the v0.2 cull data-model + file-ops before app code.
//!
//! Answers (the risks the owner asked to de-risk):
//! 1. A MUTABLE playlist with STABLE IDs works for nav + prefetch. Removing/moving an item mutates a live
//!    list; the prefetch cache is keyed by stable id (NOT position), so a removal in the middle never
//!    mis-keys decoded pixels. (The v0.1 Prefetcher is frozen Arc<[Source]> + index-keyed - cull can't use
//!    it; this is the rework.)
//! 2. The mutable-list + id-keyed prefetch keeps the reactive ~0%-idle bet (D-010). Measure with measure.sh.
//! 3. Trash + single-level UNDO round-trips (XDG trash via the `trash` crate; undo restores from trash).
//!    Shift+Delete = permanent (no undo).
//! 4. Move-to-target with the safety DESIGN omits: rename-on-collision + cross-filesystem EXDEV copy+delete.
//! 5. Marks / multi-select: act on the marked set if any, else the current image; auto-unmark-on-delete.
//!
//! SAFETY: destructive. Refuses to run unless the target dir holds a `.blik-cull-sandbox` sentinel. Use
//! gen_cull_sandbox.sh - NEVER point this at real photos.
//!
//! Keys: arrows/hjkl riffle; m mark; c clear marks; Delete trash; Shift+Delete permanent; 1..9 move to
//! target N; u undo; q/Esc quit. app_id BlikCullSpike. MEASURE --release.

use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const PREFETCH_RADIUS: usize = 3;
const SENTINEL: &str = ".blik-cull-sandbox";

// ---------------------------------------------------------------------------------------------------
// Mutable playlist with stable IDs
// ---------------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Item {
    id: u64,
    path: PathBuf,
}

struct Playlist {
    items: Vec<Item>,
    cursor: usize,
}

impl Playlist {
    fn new(paths: Vec<PathBuf>) -> Self {
        let items = paths
            .into_iter()
            .enumerate()
            .map(|(i, path)| Item { id: i as u64, path })
            .collect();
        Playlist { items, cursor: 0 }
    }
    fn len(&self) -> usize {
        self.items.len()
    }
    fn current(&self) -> Option<&Item> {
        self.items.get(self.cursor)
    }
    fn go(&mut self, i: usize) {
        if !self.items.is_empty() {
            self.cursor = i.min(self.items.len() - 1);
        }
    }
    fn next(&mut self) {
        self.go(self.cursor + 1);
    }
    fn prev(&mut self) {
        self.go(self.cursor.saturating_sub(1));
    }
    fn first(&mut self) {
        self.go(0);
    }
    fn last(&mut self) {
        self.go(self.items.len().saturating_sub(1));
    }
    /// Remove at index; cursor stays put (the next item slides into it = AUTO-ADVANCE), clamped.
    fn remove_at(&mut self, idx: usize) -> Item {
        let it = self.items.remove(idx);
        if self.cursor >= self.items.len() {
            self.cursor = self.items.len().saturating_sub(1);
        }
        it
    }
    /// Re-insert (undo). Cursor lands on the restored item.
    fn insert_at(&mut self, idx: usize, item: Item) {
        let idx = idx.min(self.items.len());
        self.items.insert(idx, item);
        self.cursor = idx;
    }
    /// The window of ids to prefetch around the cursor (nearest-first).
    fn window_ids(&self, radius: usize) -> Vec<u64> {
        let mut ids = Vec::new();
        if let Some(cur) = self.items.get(self.cursor) {
            ids.push(cur.id);
        }
        for d in 1..=radius {
            if let Some(it) = self.items.get(self.cursor + d) {
                ids.push(it.id);
            }
            if d <= self.cursor {
                if let Some(it) = self.items.get(self.cursor - d) {
                    ids.push(it.id);
                }
            }
        }
        ids
    }
}

// ---------------------------------------------------------------------------------------------------
// File ops (destructive) + single-level undo
// ---------------------------------------------------------------------------------------------------

/// A recorded, reversible operation (single-level undo; a batch bundles several).
enum LastOp {
    Trashed { item: Item, at: usize },
    Moved { item: Item, at: usize, to: PathBuf },
    Batch(Vec<LastOp>),
    // permanent delete is intentionally NOT recorded (not reversible)
}

fn trash_file(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("trash: {e}"))
}

/// Undo a trash: restore the most-recently-trashed item whose original path matches.
fn untrash(original: &Path) -> Result<(), String> {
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

fn permanent_delete(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| format!("remove: {e}"))
}

/// Pick a non-colliding destination in `dir` for `name`: foo.png -> foo (1).png -> foo (2).png ...
fn unique_dest(dir: &Path, name: &OsStr) -> PathBuf {
    let dest = dir.join(name);
    if !dest.exists() {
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
        if !dest.exists() {
            return dest;
        }
    }
    unreachable!()
}

/// Move `from` into `dir`. Collision -> rename; cross-filesystem (EXDEV) -> copy+delete. Returns the dest.
fn move_into(from: &Path, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir: {e}"))?;
    let name = from.file_name().ok_or_else(|| "no filename".to_string())?;
    let dest = unique_dest(dir, name);
    match std::fs::rename(from, &dest) {
        Ok(()) => Ok(dest),
        // EXDEV = 18 on Linux: rename can't cross filesystems -> copy then delete the source.
        Err(e) if e.raw_os_error() == Some(18) => {
            std::fs::copy(from, &dest).map_err(|e| format!("copy: {e}"))?;
            std::fs::remove_file(from).map_err(|e| format!("rm after copy: {e}"))?;
            Ok(dest)
        }
        Err(e) => Err(format!("rename: {e}")),
    }
}

// ---------------------------------------------------------------------------------------------------
// Prefetch: id-keyed cache over the MUTABLE list (the rework the spike proves)
// ---------------------------------------------------------------------------------------------------

/// The focus window + a generation counter. The worker blocks until `gen` changes (a real window move),
/// so an idle viewer does NOT spin. (First cut re-scanned `ids` every loop -> 100% idle CPU; spike finding.)
#[derive(Default)]
struct WantState {
    gen: u64,
    ids: Vec<u64>,
}

struct Shared {
    paths: Mutex<HashMap<u64, PathBuf>>, // id -> live path (move updates it; trash/delete removes it)
    cache: Mutex<HashMap<u64, Arc<egui::ColorImage>>>,
    want: Mutex<WantState>, // ids to prefetch (nearest-first) + a change generation
    cv: Condvar,
    stop: AtomicBool,
    ctx: egui::Context,
}

struct Prefetch {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Prefetch {
    fn new(items: &[Item], ctx: egui::Context) -> Self {
        let paths = items.iter().map(|it| (it.id, it.path.clone())).collect();
        let shared = Arc::new(Shared {
            paths: Mutex::new(paths),
            cache: Mutex::new(HashMap::new()),
            want: Mutex::new(WantState::default()),
            cv: Condvar::new(),
            stop: AtomicBool::new(false),
            ctx,
        });
        let sh = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("blik-cull-prefetch".into())
            .spawn(move || worker_loop(sh))
            .expect("spawn prefetch");
        Prefetch {
            shared,
            worker: Some(worker),
        }
    }

    /// Set the focus window. If it is UNCHANGED, do nothing and do NOT wake the worker (the App calls this
    /// every frame; waking on an unchanged window is what made the worker spin). On a real change, bump the
    /// generation, evict cache entries outside the new window, and wake the worker once.
    fn set_want(&self, ids: Vec<u64>) {
        {
            let mut w = self.shared.want.lock().unwrap();
            if w.ids == ids {
                return;
            }
            w.ids = ids.clone();
            w.gen = w.gen.wrapping_add(1);
        }
        let keep: HashSet<u64> = ids.into_iter().collect();
        self.shared
            .cache
            .lock()
            .unwrap()
            .retain(|id, _| keep.contains(id));
        self.shared.cv.notify_all();
    }
    fn get(&self, id: u64) -> Option<Arc<egui::ColorImage>> {
        self.shared.cache.lock().unwrap().get(&id).cloned()
    }
    /// Item left the list (trash / permanent): drop its path + any cached pixels.
    fn forget(&self, id: u64) {
        self.shared.paths.lock().unwrap().remove(&id);
        self.shared.cache.lock().unwrap().remove(&id);
    }
    /// Item's path changed (move): update so a later re-decode reads the new location.
    fn repath(&self, id: u64, path: PathBuf) {
        self.shared.paths.lock().unwrap().insert(id, path);
    }
}

impl Drop for Prefetch {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.cv.notify_all();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

fn worker_loop(sh: Arc<Shared>) {
    let mut seen: u64 = 0;
    loop {
        let want = {
            let mut w = sh.want.lock().unwrap();
            // Block until the window generation changes (or stop). NOT `while ids.is_empty()` - a non-empty
            // unchanged window must still block, else the worker re-scans it forever at 100% CPU.
            while w.gen == seen && !sh.stop.load(Ordering::Relaxed) {
                w = sh.cv.wait(w).unwrap();
            }
            if sh.stop.load(Ordering::Relaxed) {
                return;
            }
            seen = w.gen;
            w.ids.clone()
        };
        for id in want {
            if sh.stop.load(Ordering::Relaxed) {
                return;
            }
            if sh.cache.lock().unwrap().contains_key(&id) {
                continue;
            }
            let path = match sh.paths.lock().unwrap().get(&id) {
                Some(p) => p.clone(),
                None => continue, // culled out from under us
            };
            if let Some(ci) = decode(&path) {
                sh.cache.lock().unwrap().insert(id, Arc::new(ci));
                sh.ctx.request_repaint(); // reactive wake
            }
        }
    }
}

fn decode(path: &Path) -> Option<egui::ColorImage> {
    let img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?
        .to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [w, h],
        img.as_raw(),
    ))
}

// ---------------------------------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------------------------------

enum Cmd {
    Prev,
    Next,
    First,
    Last,
    MarkToggle,
    MarkClear,
    Trash,
    Permanent,
    MoveTo(usize),
    Undo,
    Quit,
}

struct App {
    pl: Playlist,
    prefetch: Prefetch,
    marks: HashSet<u64>,
    targets: Vec<PathBuf>, // 1..9
    last_op: Option<LastOp>,
    tex: Option<(u64, egui::TextureHandle)>,
    status: String,
    frames: u32,
    last_diag: Instant,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, pl: Playlist, sandbox: PathBuf) -> Self {
        let prefetch = Prefetch::new(&pl.items, cc.egui_ctx.clone());
        let targets = (1..=9)
            .map(|n| sandbox.join(format!("target_{n}")))
            .collect();
        App {
            pl,
            prefetch,
            marks: HashSet::new(),
            targets,
            last_op: None,
            tex: None,
            status: "ready".into(),
            frames: 0,
            last_diag: Instant::now(),
        }
    }

    /// The set to act on: the marked items (by index, ascending) if any, else the current one.
    fn target_set(&self) -> Vec<usize> {
        if self.marks.is_empty() {
            self.pl
                .current()
                .map(|_| vec![self.pl.cursor])
                .unwrap_or_default()
        } else {
            let mut idxs: Vec<usize> = self
                .pl
                .items
                .iter()
                .enumerate()
                .filter(|(_, it)| self.marks.contains(&it.id))
                .map(|(i, _)| i)
                .collect();
            idxs.sort_unstable();
            idxs
        }
    }

    fn do_cmd(&mut self, cmd: Cmd, ctx: &egui::Context) {
        match cmd {
            Cmd::Prev => self.pl.prev(),
            Cmd::Next => self.pl.next(),
            Cmd::First => self.pl.first(),
            Cmd::Last => self.pl.last(),
            Cmd::MarkToggle => {
                if let Some(id) = self.pl.current().map(|it| it.id) {
                    if !self.marks.remove(&id) {
                        self.marks.insert(id);
                    }
                    self.status = format!("{} marked", self.marks.len());
                }
            }
            Cmd::MarkClear => {
                self.marks.clear();
                self.status = "marks cleared".into();
            }
            Cmd::Trash => self.destructive(false),
            Cmd::Permanent => self.destructive(true),
            Cmd::MoveTo(n) => self.move_targets(n),
            Cmd::Undo => self.undo(),
            Cmd::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Trash (undoable) or permanent-delete (not) the target set. High index -> low so removals are stable.
    fn destructive(&mut self, permanent: bool) {
        let mut idxs = self.target_set();
        idxs.sort_unstable_by(|a, b| b.cmp(a)); // descending
        let mut undo_batch = Vec::new();
        for idx in idxs {
            let path = self.pl.items[idx].path.clone();
            let id = self.pl.items[idx].id;
            let res = if permanent {
                permanent_delete(&path)
            } else {
                trash_file(&path)
            };
            match res {
                Ok(()) => {
                    println!(
                        "CULL {} {}",
                        if permanent { "permanent" } else { "trash" },
                        path.display()
                    );
                    let item = self.pl.remove_at(idx);
                    self.marks.remove(&id); // auto-unmark-on-delete
                    self.prefetch.forget(id);
                    if !permanent {
                        undo_batch.push(LastOp::Trashed { item, at: idx });
                    }
                }
                Err(e) => {
                    self.status = format!("FAILED {e}");
                    eprintln!("cull: {e}");
                }
            }
        }
        if !undo_batch.is_empty() {
            self.last_op = Some(if undo_batch.len() == 1 {
                undo_batch.pop().unwrap()
            } else {
                LastOp::Batch(undo_batch)
            });
            self.status = format!("trashed {} (u to undo)", self.undo_count());
        } else if permanent {
            self.last_op = None; // permanent is not undoable
            self.status = "permanently deleted".into();
        }
    }

    fn move_targets(&mut self, n: usize) {
        let dir = match self.targets.get(n - 1) {
            Some(d) => d.clone(),
            None => return,
        };
        let mut idxs = self.target_set();
        idxs.sort_unstable_by(|a, b| b.cmp(a));
        let mut undo_batch = Vec::new();
        for idx in idxs {
            let from = self.pl.items[idx].path.clone();
            let id = self.pl.items[idx].id;
            match move_into(&from, &dir) {
                Ok(to) => {
                    println!("CULL move {} -> {}", from.display(), to.display());
                    let mut item = self.pl.remove_at(idx);
                    item.path = from.clone(); // remember the ORIGINAL path for undo
                    self.marks.remove(&id);
                    self.prefetch.forget(id);
                    undo_batch.push(LastOp::Moved { item, at: idx, to });
                }
                Err(e) => {
                    self.status = format!("FAILED {e}");
                    eprintln!("cull: {e}");
                }
            }
        }
        if !undo_batch.is_empty() {
            self.last_op = Some(if undo_batch.len() == 1 {
                undo_batch.pop().unwrap()
            } else {
                LastOp::Batch(undo_batch)
            });
            self.status = format!("moved {} to target_{n} (u to undo)", self.undo_count());
        }
    }

    fn undo_count(&self) -> usize {
        match &self.last_op {
            Some(LastOp::Batch(v)) => v.len(),
            Some(_) => 1,
            None => 0,
        }
    }

    fn undo(&mut self) {
        let op = match self.last_op.take() {
            Some(op) => op,
            None => {
                self.status = "nothing to undo".into();
                return;
            }
        };
        self.apply_undo(op);
        self.status = "undone".into();
    }

    fn apply_undo(&mut self, op: LastOp) {
        match op {
            LastOp::Batch(v) => {
                // reverse order so re-inserts land at ascending indices correctly
                for op in v.into_iter().rev() {
                    self.apply_undo(op);
                }
            }
            LastOp::Trashed { item, at } => match untrash(&item.path) {
                Ok(()) => {
                    println!("UNDO trash {}", item.path.display());
                    self.prefetch.repath(item.id, item.path.clone());
                    self.pl.insert_at(at, item);
                }
                Err(e) => {
                    self.status = format!("UNDO FAILED {e}");
                    eprintln!("cull: undo {e}");
                }
            },
            LastOp::Moved { item, at, to } => {
                // move it back to its original path
                match std::fs::rename(&to, &item.path) {
                    Ok(()) => {
                        println!("UNDO move {} -> {}", to.display(), item.path.display());
                        self.prefetch.repath(item.id, item.path.clone());
                        self.pl.insert_at(at, item);
                    }
                    Err(e) => {
                        self.status = format!("UNDO FAILED rename: {e}");
                        eprintln!("cull: undo {e}");
                    }
                }
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // ----- input -> commands -----
        let mut cmds: Vec<Cmd> = Vec::new();
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = ev
                {
                    let cmd = match key {
                        egui::Key::ArrowLeft | egui::Key::ArrowUp | egui::Key::H | egui::Key::K => {
                            Some(Cmd::Prev)
                        }
                        egui::Key::ArrowRight
                        | egui::Key::ArrowDown
                        | egui::Key::L
                        | egui::Key::J => Some(Cmd::Next),
                        egui::Key::Home => Some(Cmd::First),
                        egui::Key::End => Some(Cmd::Last),
                        egui::Key::M => Some(Cmd::MarkToggle),
                        egui::Key::C => Some(Cmd::MarkClear),
                        egui::Key::Delete | egui::Key::Backspace => Some(if modifiers.shift {
                            Cmd::Permanent
                        } else {
                            Cmd::Trash
                        }),
                        egui::Key::U => Some(Cmd::Undo),
                        egui::Key::Q | egui::Key::Escape => Some(Cmd::Quit),
                        egui::Key::Num1 => Some(Cmd::MoveTo(1)),
                        egui::Key::Num2 => Some(Cmd::MoveTo(2)),
                        egui::Key::Num3 => Some(Cmd::MoveTo(3)),
                        egui::Key::Num4 => Some(Cmd::MoveTo(4)),
                        egui::Key::Num5 => Some(Cmd::MoveTo(5)),
                        egui::Key::Num6 => Some(Cmd::MoveTo(6)),
                        egui::Key::Num7 => Some(Cmd::MoveTo(7)),
                        egui::Key::Num8 => Some(Cmd::MoveTo(8)),
                        egui::Key::Num9 => Some(Cmd::MoveTo(9)),
                        _ => None,
                    };
                    if let Some(c) = cmd {
                        cmds.push(c);
                    }
                }
            }
        });
        for c in cmds {
            self.do_cmd(c, &ctx);
        }

        // ----- drive the prefetch window (by id, over the live list) -----
        self.prefetch.set_want(self.pl.window_ids(PREFETCH_RADIUS));

        // ----- current texture (id-keyed; reload only when the current id changes) -----
        let cur_id = self.pl.current().map(|it| it.id);
        if let Some(id) = cur_id {
            if self.tex.as_ref().map(|(tid, _)| *tid) != Some(id) {
                if let Some(ci) = self.prefetch.get(id) {
                    let tex = ctx.load_texture("cur", (*ci).clone(), egui::TextureOptions::LINEAR);
                    self.tex = Some((id, tex));
                }
            }
        } else {
            self.tex = None;
        }

        // ----- draw -----
        let rect = ui.max_rect();
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(0x1a, 0x1a, 0x1e));
        if let Some((tid, tex)) = &self.tex {
            if Some(*tid) == cur_id {
                let ts = tex.size_vec2();
                let fit = (rect.width() / ts.x).min(rect.height() / ts.y).min(4.0);
                let disp = ts * fit;
                let r = egui::Rect::from_center_size(rect.center(), disp);
                painter.image(
                    tex.id(),
                    r,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        } else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                if self.pl.len() == 0 {
                    "empty"
                } else {
                    "decoding..."
                },
                egui::FontId::proportional(24.0),
                egui::Color32::GRAY,
            );
        }

        // ----- HUD -----
        let marked = if self.marks.is_empty() {
            String::new()
        } else {
            format!("  marks={}", self.marks.len())
        };
        let hud = format!(
            "{}/{}{}   undo={}   {}",
            (self.pl.cursor + 1).min(self.pl.len()),
            self.pl.len(),
            marked,
            self.undo_count(),
            self.status,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 26.0)),
            0.0,
            egui::Color32::from_black_alpha(180),
        );
        painter.text(
            rect.min + egui::vec2(8.0, 5.0),
            egui::Align2::LEFT_TOP,
            &hud,
            egui::FontId::monospace(14.0),
            egui::Color32::from_gray(230),
        );

        // ----- DIAG (once/sec while frames are produced) -----
        self.frames += 1;
        let since = self.last_diag.elapsed();
        if since >= Duration::from_secs(1) {
            let cache = self.prefetch.shared.cache.lock().unwrap().len();
            eprintln!(
                "DIAG fps={:.0} len={} marks={} cache={} cursor={}",
                self.frames as f64 / since.as_secs_f64(),
                self.pl.len(),
                self.marks.len(),
                cache,
                self.pl.cursor,
            );
            self.frames = 0;
            self.last_diag = Instant::now();
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------------------------------

const IMG_EXTS: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff"];

fn scan(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .max_depth(1)
        .same_file_system(true)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|s| IMG_EXTS.contains(&s.to_ascii_lowercase().as_str()))
                .unwrap_or(false)
        })
        .collect();
    v.sort();
    v
}

/// Headless deterministic check of the destructive fileops + mutable-list + undo (no GUI, no key
/// injection). Runs against the sandbox and exits 0 (PASS) / 1 (FAIL).
fn run_selftest(dir: &Path) -> ! {
    let paths = scan(dir);
    let mut pl = Playlist::new(paths);
    let n0 = pl.len();
    let mut pass = true;
    let mut check = |cond: bool, msg: &str| {
        println!("{} {}", if cond { "PASS" } else { "FAIL" }, msg);
        if !cond {
            pass = false;
        }
    };

    // 1. trash current -> gone from disk + list; undo restores it at its old index.
    let it0 = pl.current().expect("nonempty").clone();
    trash_file(&it0.path).expect("trash");
    check(!it0.path.exists(), "trash removed the file from disk");
    let removed = pl.remove_at(pl.cursor);
    check(pl.len() == n0 - 1, "playlist shrank after trash");
    untrash(&removed.path).expect("untrash");
    check(
        removed.path.exists(),
        "undo restored the file from XDG trash",
    );
    let old_id = removed.id;
    pl.insert_at(0, removed);
    check(
        pl.len() == n0 && pl.items[0].id == old_id,
        "playlist restored (same id) after undo",
    );

    // 2. move with a seeded name collision (target_1 already holds img_001.png).
    let target1 = dir.join("target_1");
    let src = dir.join("img_001.png");
    check(src.exists(), "img_001 present before move");
    let dest = move_into(&src, &target1).expect("move");
    check(!src.exists(), "move removed the source");
    check(
        dest.file_name() == Some(OsStr::new("img_001 (1).png")),
        "collision renamed to 'img_001 (1).png'",
    );
    std::fs::rename(&dest, &src).expect("rename back"); // undo move
    check(src.exists() && !dest.exists(), "move undone (renamed back)");

    // 3. permanent delete (not undoable).
    let victim = dir.join("img_002.png");
    check(victim.exists(), "img_002 present before permanent delete");
    permanent_delete(&victim).expect("permanent");
    check(!victim.exists(), "permanent delete removed the file");

    // 4. batch (marks/multi-select): trash 3, then undo all 3. Mirrors App::destructive's high->low loop
    //    and the reverse-order batch undo.
    let batch: Vec<PathBuf> = ["img_010.png", "img_011.png", "img_012.png"]
        .iter()
        .map(|f| dir.join(f))
        .collect();
    for p in &batch {
        trash_file(p).expect("batch trash");
    }
    check(
        batch.iter().all(|p| !p.exists()),
        "batch trashed all 3 marked files",
    );
    for p in batch.iter().rev() {
        untrash(p).expect("batch untrash");
    }
    check(
        batch.iter().all(|p| p.exists()),
        "batch undo restored all 3",
    );

    println!("SELFTEST {}", if pass { "PASS" } else { "FAIL" });
    std::process::exit(if pass { 0 } else { 1 });
}

fn main() -> eframe::Result<()> {
    let mut dir: Option<PathBuf> = None;
    let mut selftest = false;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--selftest" => selftest = true,
            _ if !a.starts_with("--") => dir = Some(PathBuf::from(a)),
            _ => {}
        }
    }
    let dir = match dir {
        Some(d) => d,
        None => {
            eprintln!(
                "usage: blik-cull-spike <sandbox-dir> [--selftest]   (must contain {SENTINEL})"
            );
            std::process::exit(2);
        }
    };
    // SAFETY GUARD: never operate on a dir that is not an explicit throwaway sandbox.
    if !dir.join(SENTINEL).exists() {
        eprintln!(
            "refusing: {} has no {} sentinel. Use gen_cull_sandbox.sh; NEVER point this at real photos.",
            dir.display(),
            SENTINEL
        );
        std::process::exit(2);
    }
    if selftest {
        run_selftest(&dir);
    }
    let paths = scan(&dir);
    eprintln!("cull-spike: {} images  app_id=BlikCullSpike", paths.len());
    if paths.is_empty() {
        eprintln!("no images in sandbox");
        std::process::exit(1);
    }
    let pl = Playlist::new(paths);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 750.0])
            .with_app_id("BlikCullSpike")
            .with_title("blik cull spike"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "blik cull spike",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, pl, dir)))),
    )
}
