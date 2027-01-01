//! What leaves the picture for elsewhere: converted copies, the video tools, the clipboard, other programs.

use super::folder::Watch;
#[cfg(feature = "video")]
use super::quit::QUIT_WAITS_FOR_VIDEO;
use crate::list_box::{Line, ListBox};
use crate::{cli, mtime_of, style, App};
#[cfg(feature = "video")]
use crate::{file_name_of, video};
use blik_core::history::Action;
use blik_core::{batch, units, Command, ItemId, Mode, Source};
#[cfg(feature = "video")]
use blik_core::{Key, KeyChord};
use eframe::egui;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// What goes to the clipboard: a file's bytes, or words with the line that says so.
pub(crate) enum Copied {
    File(PathBuf),
    Words { text: String, done: String },
}

/// Onto the clipboard of Windows, which needs no program for it (D-514). A picture goes there as its pixels: that is what
/// other programs take from it.
#[cfg(windows)]
fn to_windows(what: Copied) -> Result<String, String> {
    let failed = |e: arboard::Error| format!("the clipboard of Windows: {e}");
    let board = || arboard::Clipboard::new().map_err(failed);
    match what {
        Copied::Words { text, done } => board()?.set_text(text).map_err(failed).map(|()| done),
        Copied::File(path) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let bytes = blik_core::os::read_file(&path).map_err(|e| format!("read {name}: {e}"))?;
            let p = blik_core::clipboard::pixels(&path, &bytes)
                .map_err(|e| format!("copy {name}: {e}"))?;
            let done = format!(
                "copied {name} ({} x {}) to the clipboard",
                p.width, p.height
            );
            let picture = arboard::ImageData {
                width: p.width as usize,
                height: p.height as usize,
                bytes: p.rgba.into(),
            };
            board()?.set_image(picture).map_err(failed).map(|()| done)
        }
    }
}

/// The shift+alt+s size prompt's state (T-042).
pub(crate) struct ShrinkPrompt {
    pub(crate) text: String,
    pub(crate) first_frame: bool,
    /// Why the last Enter was refused, shown under the field.
    pub(crate) error: Option<String>,
}

/// A GUI export on its worker thread (alt+s / alt+x, D-070): the UI polls `rx` every frame.
pub(crate) struct ExportRun {
    rx: std::sync::mpsc::Receiver<ExportMsg>,
    op: &'static str,
    total: usize,
    done: usize,
    /// A redo run: its history entry must keep the rest of the redo chain.
    redo: bool,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ExportRun {
    /// It begins no other picture.
    pub(crate) fn end(&self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// A video tool on its worker thread (alt+x on a video, D-197): ffmpeg, or the contact sheet.
/// Progress comes back as it goes (T-133, D-200), the result once.
#[cfg(feature = "video")]
pub(crate) struct VideoToolRun {
    rx: std::sync::mpsc::Receiver<VideoToolMsg>,
    tool: blik_core::videotools::Tool,
    dest: PathBuf,
    /// How far it is, 0..1, once the worker has said; with the status line it was written into,
    /// so the bar shows only under that line.
    pub(crate) progress: Option<(f32, String)>,
}

#[cfg(feature = "video")]
enum VideoToolMsg {
    /// The share done, 0..1: ffmpeg's output time over the whole, or the sheet's frames.
    Progress(f32),
    /// The end: a note for the status line, or why it failed.
    Done(Result<String, String>),
}

enum ExportMsg {
    /// One image finished (any outcome).
    Progress,
    /// The run is over: its counts and the files it made, for the history.
    Finished(Box<(batch::Summary, batch::Export)>),
}

/// What a program waits for, on a worker: its copy of the picture (T-356), and which one it is, for the default app (D-531).
pub(crate) struct PngCopyRun {
    rx: std::sync::mpsc::Receiver<Result<Ready, String>>,
    entry: blik_core::open_with::Entry,
    original: ItemId,
    /// The original of a PNG, for the way back at the program's exit (T-362); a copy as it is stays.
    back: Option<PathBuf>,
}

/// The file for the program, a new one or the picture itself, and the program, or why there is none.
struct Ready {
    file: PathBuf,
    program: Result<blik_core::open_with::Entry, String>,
}

/// A `copy = "png"` edit handed to its program (T-362, D-356): at the program's exit a saved PNG goes
/// back to the original's format on a worker, an unsaved one is deleted.
pub(crate) struct PngBack {
    /// Hears once when the program has exited.
    exit: std::sync::mpsc::Receiver<()>,
    /// The entry's name, for the alerts.
    name: String,
    png: PathBuf,
    /// The PNG's list item.
    png_id: ItemId,
    original: PathBuf,
    /// The PNG before its program started.
    was: Option<std::fs::Metadata>,
    /// The way back's worker, once the program exited after a save.
    pub(crate) job: Option<std::sync::mpsc::Receiver<Result<blik_core::open_with::Back, String>>>,
}

impl App {
    /// ctrl+c / ctrl+shift+c (T-008, D-081): pipe the shown file (or its path) into the clipboard
    /// command; how it ended lands in the status line once the helper thread reports.
    pub(crate) fn copy_to_clipboard(&mut self, image: bool, ctx: &egui::Context) {
        let Some(path) = self
            .playlist
            .current()
            .and_then(|it| it.source.path())
            .map(Path::to_path_buf)
        else {
            self.alert("nothing to copy".to_string());
            return;
        };
        if image {
            self.copy_out(Copied::File(path), ctx);
        } else {
            match path_words(&path) {
                Ok(text) => {
                    let done = format!("copied the path {text}");
                    self.copy_out(Copied::Words { text, done }, ctx);
                }
                Err(why) => self.alert(why),
            }
        }
    }

    /// Pipe a file or words into the clipboard command, on its helper thread. The read runs there too
    /// (T-049): a big file on a slow card must not stall the window.
    pub(crate) fn copy_out(&mut self, what: Copied, ctx: &egui::Context) {
        let template = match &what {
            Copied::File(_) => self.clipboard_image.clone(),
            Copied::Words { .. } => self.clipboard_text.clone(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let copy = || -> Result<String, String> {
                #[cfg(windows)]
                if template.is_empty() {
                    return to_windows(what);
                }
                let (argv, bytes, done) = match what {
                    Copied::File(path) => {
                        let bytes = blik_core::os::read_file(&path)
                            .map_err(|e| format!("read {}: {e}", path.display()))?;
                        let mime = blik_core::clipboard::mime_of(&bytes);
                        let done = format!(
                            "copied {} ({mime}, {}) to the clipboard",
                            path.file_name().unwrap_or_default().to_string_lossy(),
                            units::bytes(bytes.len() as u64)
                        );
                        (blik_core::clipboard::argv(&template, mime), bytes, done)
                    }
                    Copied::Words { text, done } => (template, text.into_bytes(), done),
                };
                match blik_core::clipboard::copy(&argv, bytes)?.recv() {
                    Ok(result) => result.map(|()| done),
                    Err(_) => Err("the clipboard helper stopped".to_string()),
                }
            };
            blik_core::besteffort::send(&tx, copy());
            wake.request_repaint();
        });
        self.clipboard_rx = Some(rx);
        self.status = Some("copying to the clipboard ...".to_string());
    }
}

impl App {
    /// alt+s / alt+x: export the marked images (else the shown one) into `[batch] export_dir`.
    pub(crate) fn start_export(
        &mut self,
        op: batch::Op,
        to: Option<blik_core::encode::Format>,
        webp_lossless: bool,
        ctx: &egui::Context,
    ) {
        if self.disk_busy() {
            return;
        }
        if self.export.is_some() {
            self.alert("an export is still running".to_string());
            return;
        }
        let paths: Vec<PathBuf> = self
            .playlist
            .action_targets()
            .into_iter()
            .filter_map(|id| {
                self.playlist
                    .items()
                    .iter()
                    .find(|it| it.id == id)
                    .and_then(|it| it.source.path().map(Path::to_path_buf))
            })
            .collect();
        if paths.is_empty() {
            self.alert("nothing to export".to_string());
            return;
        }
        let job = batch::gui_job(op, to, webp_lossless, &self.batch_cfg);
        let items = batch::gui_items(&paths, &self.batch_cfg.export_dir);
        self.run_export(job, items, false, ctx);
    }

    /// T-337: a fix verb's confirm line for the marked (else the shown) pictures: what it makes, how
    /// many files, where the copies go and that u deletes them; a fresh Enter runs it.
    pub(crate) fn confirm_fix(&mut self, cmd: Command) {
        let name = match cmd {
            Command::OptimizeMarked => "optimize",
            Command::StripMarked => "strip",
            Command::OrientMarked => "orient",
            _ => "recompress",
        };
        let Some(op) = batch::gui_fix_op(name) else {
            return;
        };
        if self.disk_busy() {
            return;
        }
        if self.export.is_some() {
            self.alert("an export is still running".to_string());
            return;
        }
        if let batch::Op::Recompress { restore } = op {
            if let Err(e) = blik_core::recompress::ready(restore) {
                self.alert(format!("{}: {e}", cmd.name()));
                return;
            }
        }
        let paths = self.playlist.files_of(&self.playlist.action_targets());
        if paths.is_empty() {
            self.alert(format!(
                "{}: nothing to do (it reads files on disk)",
                cmd.name()
            ));
            return;
        }
        let items = batch::gui_items(&paths, &self.batch_cfg.export_dir);
        let first = items[0].dest_dir.clone();
        let dest = if items.iter().all(|i| i.dest_dir == first) {
            first.display().to_string()
        } else {
            "each picture's export folder".to_string()
        };
        let line = batch::confirm_line(&op, paths.len(), &dest);
        if self.verbose {
            println!("blik: {name} confirm {line}");
        }
        self.status = Some(line.clone());
        self.fix_confirm = Some((op, line));
    }

    /// A key while a fix verb's confirm line waits: Enter runs it, anything else drops it.
    pub(crate) fn fix_key(&mut self, enter: bool, ctx: &egui::Context) {
        let Some((op, _)) = self.fix_confirm.take() else {
            return;
        };
        if enter {
            self.start_export(op, None, false, ctx);
        } else {
            self.status = Some("export cancelled".to_string());
            if self.verbose {
                println!("blik: {} cancelled", op.name());
            }
        }
    }

    /// Start `job` over `items` on a worker thread; progress and the result come back through a
    /// channel that [`Self::poll_export`] drains each frame.
    pub(crate) fn run_export(
        &mut self,
        job: batch::Job,
        items: Vec<batch::Item>,
        redo: bool,
        ctx: &egui::Context,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        let op = job.op.name();
        let total = items.len();
        let ctx = ctx.clone();
        let stop = std::sync::Arc::default();
        let stopped = std::sync::Arc::clone(&stop);
        std::thread::spawn(move || {
            let made = std::sync::Mutex::new(Vec::new());
            let summary = batch::run_until(&stopped, &job, &items, &|_, outcome| {
                let dest = match outcome {
                    batch::Outcome::Written { dest, .. } | batch::Outcome::Copied { dest, .. } => {
                        Some(dest)
                    }
                    _ => None,
                };
                if let Some(dest) = dest {
                    if let Ok(stamp) = blik_core::edit_undo::Stamp::of(dest) {
                        made.lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .push((dest.clone(), stamp));
                    }
                }
                blik_core::besteffort::send(&tx, ExportMsg::Progress);
                ctx.request_repaint();
            });
            let made = made.into_inner().unwrap_or_else(|p| p.into_inner());
            blik_core::besteffort::send(
                &tx,
                ExportMsg::Finished(Box::new((summary, batch::Export { made, job, items }))),
            );
            ctx.request_repaint();
        });
        let rotated = self.mode == Mode::Viewer && self.view.rotation_quarters != 0;
        self.status = Some(format!(
            "exporting 0/{total} ...{}",
            if rotated {
                "  (the rotation on screen is not applied - alt+r rotates the file)"
            } else {
                ""
            }
        ));
        self.export = Some(ExportRun {
            rx,
            op,
            total,
            done: 0,
            redo,
            stop,
        });
    }

    /// Drain the export worker's messages: progress into the status line; at the end, the summary
    /// and one history entry for the files it made.
    pub(crate) fn poll_export(&mut self) {
        let Some(mut run) = self.export.take() else {
            return;
        };
        loop {
            match run.rx.try_recv() {
                Ok(ExportMsg::Progress) => {
                    run.done += 1;
                    let then = if self.quit_after_work {
                        "  then blik closes"
                    } else {
                        ""
                    };
                    let status = format!("exporting {}/{} ...{then}", run.done, run.total);
                    self.status = Some(status);
                }
                Ok(ExportMsg::Finished(done)) => {
                    let (summary, export) = *done;
                    let mut status = summary.line("export");
                    if let Some((first, _)) = export.made.first() {
                        if let Some(dir) = first.parent() {
                            status = format!("{status}  -> {}  (u to undo)", dir.display());
                        }
                    }
                    if self.verbose {
                        println!("blik: export done {}", summary.line(run.op));
                    }
                    if !export.made.is_empty() {
                        let note = if run.redo {
                            self.history.push_keep_redo(Action::Export(export))
                        } else {
                            self.history.push(Action::Export(export))
                        };
                        if let Some(n) = note {
                            status = format!("{status}  ({n})");
                        }
                    }
                    self.status = Some(status);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert("export: the worker stopped");
                    return;
                }
            }
        }
        self.export = Some(run);
    }

    /// alt+x on a video: the video tools chooser (D-197); one tool runs at a time.
    pub(crate) fn open_video_tools(&mut self) {
        #[cfg(feature = "video")]
        {
            let shown = self.video_shown();
            if shown.is_none() {
                self.alert("video tools: no video shown".to_string());
            } else if shown.is_some_and(|p| blik_core::edl::is_edl(&p)) {
                // the tools read one file with ffmpeg; an EDL is ranges of others (T-157)
                if self.verbose {
                    println!("blik: video tools refused: {}", blik_core::edl::NOT_A_FILE);
                }
                self.alert(format!("video tools: {}", blik_core::edl::NOT_A_FILE));
            } else if self.video_tool.is_some() {
                self.alert("a video tool is still running".to_string());
            } else {
                if self.verbose {
                    println!("blik: video tools chooser up");
                }
                self.video_chooser = true;
                self.alert(blik_core::videotools::CHOOSER_HINT.to_string());
            }
        }
        #[cfg(not(feature = "video"))]
        self.alert("video tools: this blik is built without videos".to_string());
    }

    /// Whether the video tools chooser owns the keyboard.
    pub(crate) fn video_chooser_up(&self) -> bool {
        #[cfg(feature = "video")]
        return self.video_chooser;
        #[cfg(not(feature = "video"))]
        false
    }

    /// A key while the video tools chooser is up: a tool's key starts it, Esc cancels, the rest
    /// is ignored.
    #[cfg(feature = "video")]
    pub(crate) fn video_chooser_key(&mut self, chord: &KeyChord, ctx: &egui::Context) {
        match chord.key {
            Key::Esc => self.cancel_video_chooser(),
            Key::Char(c) if !chord.mods.ctrl && !chord.mods.alt && !chord.mods.super_ => {
                if let Some(tool) = blik_core::videotools::chooser_pick(c, chord.mods.shift) {
                    self.video_chooser = false;
                    self.start_video_tool(tool, ctx);
                }
            }
            _ => {}
        }
    }

    /// A number property of the playing video (mpv's `ab-loop-a` reads "no" while unset).
    #[cfg(feature = "video")]
    fn video_number(&self, name: &str) -> Option<f64> {
        self.video
            .as_ref()
            .and_then(|v| v.get(name))
            .and_then(|s| s.trim().parse::<f64>().ok())
    }

    /// Start `tool` on the shown video, on a worker thread: the A-B points and the rotation come
    /// from libmpv, the name beside the video is checked first (D-019, D-197).
    #[cfg(feature = "video")]
    fn start_video_tool(&mut self, tool: blik_core::videotools::Tool, ctx: &egui::Context) {
        use blik_core::videotools::{self, Range, Tool};
        let name = tool.name();
        let Some(src) = self.video_shown() else {
            self.alert(format!("{name}: no video shown"));
            return;
        };
        let range = if tool.needs_ab() {
            match Range::from_points(
                self.video_number("ab-loop-a"),
                self.video_number("ab-loop-b"),
            ) {
                Ok(r) => Some(r),
                Err(e) => {
                    if self.verbose {
                        println!("blik: video tool {name} refused: {e}");
                    }
                    self.alert(format!("{name}: {e}"));
                    return;
                }
            }
        } else {
            None
        };
        // the file's own flag (mpv's `video-params/rotate` adds a `video-rotate` from mpv.conf)
        let now = self
            .video_number("current-tracks/video/demux-rotation")
            .map_or(0, |r| r.rem_euclid(360.0) as u32);
        let rotation = videotools::turned(now, tool);
        let dest = match videotools::output(&src, tool, range) {
            Ok(d) => d,
            Err(e) => {
                if self.verbose {
                    println!("blik: video tool {name} refused: {e}");
                }
                self.alert(format!("{name}: {e}"));
                return;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let (theme, quality, verbose) =
            (self.sheet_theme, self.batch_cfg.jpeg_quality, self.verbose);
        let webp_quality = self.batch_cfg.webp_quality;
        let duration = self.video_number("duration");
        let out = dest.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // once a frame from the sheet; ffmpeg's share is thinned below
            let progress = |f: f64| {
                blik_core::besteffort::send(&tx, VideoToolMsg::Progress(f.clamp(0.0, 1.0) as f32));
                ctx.request_repaint();
            };
            let r = if tool == Tool::Sheet {
                let mut frame = |done: usize, of: usize| progress(done as f64 / of.max(1) as f64);
                video::write_sheet(&src, &out, None, theme, quality, verbose, &mut frame).map(
                    |(_, empty)| match empty {
                        0 => String::new(),
                        n => format!("  ({n} frames did not come: empty cells)"),
                    },
                )
            } else {
                (|| -> Result<String, String> {
                    videotools::tool_available()?;
                    // ffprobe finds the keyframe the copy starts on (it reads the packets)
                    let from = match (tool, range) {
                        (Tool::CutFast, Some(r)) => Some(videotools::fast_cut_start(&src, r.a)?),
                        _ => None,
                    };
                    let args =
                        videotools::argv(&src, &out, tool, range, rotation, webp_quality, from)?;
                    let whole = videotools::expected_secs(tool, range, from, duration);
                    let mut share = videotools::Progress::new(tool, whole);
                    // WebP and GIF report every frame: a new whole percent, at most every 150 ms
                    let mut last: Option<(u32, Instant)> = None;
                    videotools::run(&args, &src, &out, &mut |line| {
                        let Some(f) = share.line(line) else {
                            return;
                        };
                        let pct = (f * 100.0).floor() as u32;
                        let due = last.is_none_or(|(p, at)| {
                            pct != p && (pct == 100 || at.elapsed() >= Duration::from_millis(150))
                        });
                        if due {
                            last = Some((pct, Instant::now()));
                            progress(f);
                        }
                    })?;
                    Ok(match tool {
                        Tool::Remux => "  (video and audio only: subtitles not copied)".to_string(),
                        _ => String::new(),
                    })
                })()
            };
            blik_core::besteffort::send(&tx, VideoToolMsg::Done(r));
            ctx.request_repaint();
        });
        if self.verbose {
            println!("blik: video tool {name} -> {}", dest.display());
        }
        self.status = Some(format!("{name} -> {} ...", file_name_of(&dest)));
        self.video_tool = Some(VideoToolRun {
            rx,
            tool,
            dest,
            progress: None,
        });
    }

    /// The video tool's result: the made file goes into the history, so `u` trashes it (as Save
    /// a copy, D-145).
    #[cfg(feature = "video")]
    pub(crate) fn poll_video_tool(&mut self) {
        let Some(mut run) = self.video_tool.take() else {
            return;
        };
        let name = run.tool.name();
        let r = loop {
            match run.rx.try_recv() {
                Ok(VideoToolMsg::Progress(f)) => {
                    let pct = (f * 100.0).floor() as u32;
                    if self.verbose {
                        println!("blik: video tool {name} at {pct} %");
                    }
                    // the percent padded, so the plate and its bar keep their width
                    let mut line = format!("{name} -> {}  {pct:>3} % ...", file_name_of(&run.dest));
                    if self.quit_after_work {
                        // said again on every line, which takes the place of the one before
                        line = format!("{line}  ({QUIT_WAITS_FOR_VIDEO})");
                    }
                    self.status = Some(line.clone());
                    run.progress = Some((f, line));
                }
                Ok(VideoToolMsg::Done(r)) => break r,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.video_tool = Some(run);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    break Err("the worker stopped".to_string());
                }
            }
        };
        let made = r.and_then(|note| Ok((note, blik_core::save::Saved::new(run.dest.clone())?)));
        match made {
            Ok((note, saved)) => {
                if self.verbose {
                    println!("blik: video tool {name} made {}", run.dest.display());
                }
                let msg = format!("{name} -> {}{note}  (u to undo)", file_name_of(&run.dest));
                let pushed = self.history.push(Action::Saved(saved));
                self.status = Some(match pushed {
                    Some(n) => format!("{msg}  ({n})"),
                    None => msg,
                });
            }
            Err(e) => {
                if self.verbose {
                    println!("blik: video tool {name} failed: {e}");
                }
                self.alert(format!("{name}: {e}"));
            }
        }
    }

    /// The alt+x chooser on a video: the file, its A-B points and the keys.
    #[cfg(feature = "video")]
    pub(crate) fn show_video_chooser(&mut self, ctx: &egui::Context) {
        if !self.video_chooser {
            return;
        }
        let file = self
            .video_shown()
            .map(|p| file_name_of(&p))
            .unwrap_or_default();
        let ab = match (
            self.video_number("ab-loop-a"),
            self.video_number("ab-loop-b"),
        ) {
            (Some(a), Some(b)) => format!("A-B: {a:.1} s - {b:.1} s (c C w g use it)"),
            _ => format!("A-B not set: {}", blik_core::videotools::NEED_AB),
        };
        let modal = style::modal(ctx, self.ui_id("video_chooser"), |ui| {
            ui.heading(format!("Video tools: {file}"));
            ui.label(ab);
            ui.label(blik_core::videotools::CHOOSER_HINT);
        });
        if modal.should_close() {
            self.cancel_video_chooser();
        }
    }

    #[cfg(feature = "video")]
    fn cancel_video_chooser(&mut self) {
        if self.verbose {
            println!("blik: video tools cancelled");
        }
        self.video_chooser = false;
        self.status = Some("video tools cancelled".to_string());
    }

    /// The alt+x format chooser (keys handled with the other modals in `ui`).
    /// The shift+alt+s prompt: one text field prefilled with `[batch] shrink_size`; Enter shrinks to
    /// the typed size (N = long edge, WxH = fit inside), a bad value keeps the prompt open with the
    /// reason under it, Esc (or a click outside) cancels.
    pub(crate) fn show_shrink_prompt(&mut self, ctx: &egui::Context) {
        let Some(mut prompt) = self.shrink_prompt.take() else {
            return;
        };
        let n = self.playlist.action_targets().len();
        let mut done = false;
        let mut submit = false;
        let modal = style::modal(ctx, self.ui_id("shrink_prompt"), |ui| {
            ui.heading(format!(
                "Export {n} resized cop{}",
                if n == 1 { "y" } else { "ies" }
            ));
            ui.label("Long edge in pixels (2048), or fit inside W x H (1920x1080):");
            let out = egui::TextEdit::singleline(&mut prompt.text)
                .desired_width(240.0)
                .show(ui);
            if prompt.first_frame {
                out.response.request_focus();
                prompt.first_frame = false;
            }
            if out.response.lost_focus() {
                submit = ui.input(|i| i.key_pressed(egui::Key::Enter));
                done = !submit;
            }
            if let Some(e) = &prompt.error {
                ui.colored_label(style::PROMPT_ERROR, e);
            }
            ui.label("Enter = export   Esc = cancel");
        });
        if modal.should_close() {
            done = true;
        }
        if submit {
            match cli::dims(prompt.text.trim(), "size") {
                Ok(size) => {
                    let op = batch::Op::Shrink {
                        size,
                        fill: None,
                        max_bytes: None,
                    };
                    self.start_export(op, None, false, ctx);
                    done = true;
                }
                Err(e) => {
                    prompt.error = Some(e);
                    prompt.first_frame = true;
                }
            }
        } else if done {
            self.status = Some("export cancelled".to_string());
        }
        if !done {
            self.shrink_prompt = Some(prompt);
        }
        ctx.request_repaint();
    }

    /// Hand the shown image to `entry` (T-021, D-089): the file itself, or with `copy = true` a
    /// `<stem> (edit).<ext>` beside it that joins the list and is shown; `copy = "png"` makes
    /// `<stem> (edit).png` on a worker first (T-356, D-354). Then watch it for a save.
    pub(crate) fn open_with_entry(
        &mut self,
        entry: &blik_core::open_with::Entry,
        ctx: &egui::Context,
    ) {
        use blik_core::open_with::EditCopy;
        if self.disk_busy() {
            return;
        }
        if self.png_copy.is_some() {
            self.alert("still opening the last one ... - wait for it".to_string());
            return;
        }
        let Some(item) = self.playlist.current() else {
            return;
        };
        let cur_id = item.id;
        let Some(path) = item.source.path().map(Path::to_path_buf) else {
            self.alert("open with needs a file on disk".to_string());
            return;
        };
        type Make = fn(&Path) -> Result<PathBuf, String>;
        let (make, what): (Make, _) = match entry.copy {
            EditCopy::Same => (blik_core::fileops::copy_for_edit, "copy"),
            EditCopy::Png => (blik_core::open_with::png_copy_for_edit, "PNG copy"),
            EditCopy::Off if entry.is_default_app() => (|p| Ok(p.to_path_buf()), ""),
            EditCopy::Off => {
                self.hand_to(entry, cur_id, path, None);
                return;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        let back = (entry.copy == EditCopy::Png).then(|| path.clone());
        let asked = entry.clone();
        std::thread::spawn(move || {
            let ready = make(&path).map(|file| Ready {
                program: blik_core::open_with::settle(&asked, &file),
                file,
            });
            blik_core::besteffort::send(&tx, ready);
            ctx.request_repaint();
        });
        if !what.is_empty() {
            self.status = Some(format!("{}: making a {what} ...", entry.name));
            if self.verbose {
                println!(
                    "blik: open_with {} started for {}",
                    what.to_lowercase(),
                    entry.name
                );
            }
        }
        self.png_copy = Some(PngCopyRun {
            rx,
            entry: entry.clone(),
            original: cur_id,
            back,
        });
    }

    /// The copy's worker is done (T-356): the copy joins the list right after its original and
    /// is shown, then the program starts on it.
    pub(crate) fn poll_png_copy(&mut self) {
        let Some(run) = &self.png_copy else {
            return;
        };
        let made = match run.rx.try_recv() {
            Ok(made) => made,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("the worker stopped without an answer".to_string())
            }
        };
        let Some(run) = self.png_copy.take() else {
            return;
        };
        let what = if run.back.is_some() {
            "PNG copy"
        } else {
            "copy"
        };
        let copied = run.entry.copy != blik_core::open_with::EditCopy::Off;
        match made {
            Ok(Ready { file, program }) => {
                let mut id = run.original;
                if copied {
                    let at = self
                        .playlist
                        .index_of(run.original)
                        .map_or(self.playlist.cursor() + 1, |i| i + 1);
                    id = self.playlist.insert_new(at, Source::File(file.clone()));
                    self.on_current_changed();
                    if self.verbose {
                        let name = file.file_name().unwrap_or_default().to_string_lossy();
                        println!("blik: open_with {} {name}", what.to_lowercase());
                    }
                }
                match program {
                    Ok(program) => self.hand_to(&program, id, file, run.back),
                    Err(e) => self.alert(format!("{}: {e}", run.entry.name)),
                }
            }
            Err(e) if copied => self.alert(format!("{}: no {what}: {e}", run.entry.name)),
            Err(e) => self.alert(format!("{}: {e}", run.entry.name)),
        }
    }

    /// Start `entry` on `target` (list item `id`) and watch the file for a save. `back`: the
    /// original of a `copy = "png"` edit, which the edit goes back to at the program's exit (T-362).
    fn hand_to(
        &mut self,
        entry: &blik_core::open_with::Entry,
        id: ItemId,
        target: PathBuf,
        back: Option<PathBuf>,
    ) {
        // before the start: a program may save at once
        let was = target.symlink_metadata().ok();
        match entry.start_on(&target) {
            Ok(exit) => {
                let name = target.file_name().unwrap_or_default().to_string_lossy();
                self.status = Some(format!(
                    "opened {name} in {} - blik reloads it when it is saved",
                    entry.name
                ));
                if let Some(original) = back {
                    self.png_backs.push(PngBack {
                        exit,
                        name: entry.name.clone(),
                        png: target.clone(),
                        png_id: id,
                        original,
                        was,
                        job: None,
                    });
                }
                self.watch = Some(Watch {
                    id,
                    mtime: mtime_of(&target),
                    path: target,
                    next_check: Instant::now() + Duration::from_millis(500),
                });
            }
            Err(e) => self.alert(format!("{}: {e}", entry.name)),
        }
    }

    /// The PNG edits' programs (T-362, D-356): at a program's exit a saved PNG goes back to the
    /// original's format on a worker, then takes the PNG's place in the list; an unsaved PNG is
    /// deleted and leaves the list. A PNG already gone (moved or deleted by hand) is left alone.
    /// Keeps a 500 ms repaint tick while a program is open.
    pub(crate) fn poll_png_backs(&mut self, ctx: &egui::Context) {
        if self.png_backs.is_empty() {
            return;
        }
        let mut i = 0;
        while i < self.png_backs.len() {
            let b = &mut self.png_backs[i];
            if let Some(job) = &b.job {
                let res = match job.try_recv() {
                    Ok(res) => res,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        i += 1;
                        continue;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        Err("the worker stopped without an answer".to_string())
                    }
                };
                let b = self.png_backs.remove(i);
                self.png_back_done(&b, res);
                continue;
            }
            match b.exit.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    i += 1;
                    continue;
                }
                Ok(()) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            }
            if !b.png.exists() {
                self.png_backs.remove(i);
                continue;
            }
            let left = blik_core::open_with::after_close(&b.png, b.was.as_ref());
            if matches!(left, Ok(blik_core::open_with::Closed::Saved)) {
                let (tx, rx) = std::sync::mpsc::channel();
                let (png, original) = (b.png.clone(), b.original.clone());
                let q = blik_core::open_with::BackQuality {
                    jpeg: self.jpeg_fallback_quality,
                    webp: self.batch_cfg.webp_quality,
                    avif: self.batch_cfg.avif_quality,
                    avif_speed: self.batch_cfg.avif_speed,
                };
                let wake = ctx.clone();
                std::thread::spawn(move || {
                    let res = blik_core::open_with::back_from_png(&png, &original, q);
                    blik_core::besteffort::send(&tx, res);
                    wake.request_repaint();
                });
                b.job = Some(rx);
                i += 1;
                continue;
            }
            // closed without a save: the copy goes, blik can make it again from the original
            let b = self.png_backs.remove(i);
            let name = b.png.file_name().unwrap_or_default().to_string_lossy();
            match left {
                Ok(blik_core::open_with::Closed::Stays) => {
                    if self.verbose {
                        println!("blik: open_with png stays {name}");
                    }
                    self.alert(format!(
                        "{}: {name} stays: it was changed, though its time is the old one",
                        b.name
                    ));
                }
                Ok(_) => {
                    self.list_swap_file(b.png_id, None);
                    if self.verbose {
                        println!("blik: open_with png removed {name}");
                    }
                    self.status =
                        Some(format!("{}: closed without a save, {name} deleted", b.name));
                }
                Err(e) => self.alert(format!("{}: {name} not deleted: {e}", b.name)),
            }
        }
        if self.png_backs.iter().any(|b| b.job.is_none()) {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    /// A way back's worker answered (T-362).
    fn png_back_done(&mut self, b: &PngBack, res: Result<blik_core::open_with::Back, String>) {
        use blik_core::open_with::Back;
        match res {
            Ok(Back::Written(new)) => {
                let name = new
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                self.list_swap_file(b.png_id, Some(new));
                if self.verbose {
                    println!("blik: open_with back {name}");
                }
                let png = b.png.file_name().unwrap_or_default().to_string_lossy();
                self.status = Some(format!("{}: {name} written, {png} deleted", b.name));
            }
            Ok(Back::Kept) => {}
            Err(e) => self.alert(format!("{}: {e}", b.name)),
        }
    }

    /// List item `id` (a file blik made) goes; `new` takes its place when given, and is shown when
    /// `id` was (T-362).
    fn list_swap_file(&mut self, id: ItemId, new: Option<PathBuf>) {
        let Some(at) = self.playlist.index_of(id) else {
            return;
        };
        let shown = self.playlist.current_id() == Some(id);
        self.playlist.remove(at);
        self.drop_decoded(&HashSet::from([id]));
        if let Some(new) = new {
            if shown {
                self.playlist.insert_new(at, Source::File(new));
            } else {
                self.playlist.insert_fresh(at, Source::File(new));
            }
        }
        if shown {
            self.on_current_changed();
        } else {
            self.refocus();
        }
    }

    /// The "Open with..." chooser: the entries with their keys; a click works too.
    pub(crate) fn show_open_menu(&mut self, ctx: &egui::Context) {
        let Some(entries) = &self.open_menu else {
            return;
        };
        let lines: Vec<Line> = entries
            .iter()
            .enumerate()
            .map_while(|(i, e)| {
                use blik_core::open_with::EditCopy;
                Some(Line {
                    key: blik_core::open_with::pick_key(i)?.to_string(),
                    name: e.name.clone(),
                    words: match e.copy {
                        EditCopy::Off => "",
                        EditCopy::Same => "on a copy",
                        EditCopy::Png => "on a PNG copy",
                    }
                    .to_string(),
                    ..Line::default()
                })
            })
            .collect();
        let list = ListBox {
            id: self.ui_id("open_with_menu"),
            title: "Open with...",
            lines: &lines,
            on: usize::MAX,
            names_w: None,
            below: "A click or its key opens it, Esc closes",
            width: 360.0,
        };
        let (picked, close) = list.show(ctx, &self.palette, self.verbose);
        if let Some(i) = picked {
            self.pick_open_with(i, ctx);
        } else if close {
            self.open_menu = None;
        }
    }

    pub(crate) fn pick_open_with(&mut self, i: usize, ctx: &egui::Context) {
        if let Some(entry) = self.open_menu.take().and_then(|m| m.get(i).cloned()) {
            self.open_with_entry(&entry, ctx);
        }
    }

    /// alt+x (CONV-A, D-427): a line per format, by click, its letter, or the arrows and Enter; below them
    /// where the copies go.
    pub(crate) fn show_convert_chooser(&mut self, ctx: &egui::Context) {
        let Some(on) = self.convert_chooser else {
            return;
        };
        let lines: Vec<Line> = blik_core::encode::CHOICES
            .iter()
            .map(|c| {
                let off =
                    c.format == blik_core::encode::Format::Avif && !blik_core::encode::AVIF_OUT;
                Line {
                    key: c.key.to_string(),
                    name: c.name.to_string(),
                    words: c.words.to_string(),
                    right: if off { "not in this build" } else { "" }.to_string(),
                    off,
                }
            })
            .collect();
        let n = self.playlist.action_targets().len();
        let (s, beside) = if n == 1 { ("", "it") } else { ("s", "them") };
        let to = self.batch_cfg.export_dir.trim();
        let to = match (to, to.starts_with(['/', '~'])) {
            ("", _) => format!("export/, beside {beside}"),
            (to, true) => to.to_string(),
            (to, false) => format!("{}/, beside {beside}", to.trim_end_matches('/')),
        };
        let list = ListBox {
            id: self.ui_id("convert_chooser"),
            title: "Convert to",
            lines: &lines,
            on,
            names_w: Some(120.0),
            below: &format!("{n} picture{s} into {to}"),
            width: 360.0,
        };
        let (picked, close) = list.show(ctx, &self.palette, self.verbose);
        if let Some(i) = picked {
            self.pick_format(i, ctx);
        } else if close {
            self.convert_chooser = None;
            self.status = Some("convert cancelled".to_string());
        }
    }

    /// The convert chooser's line `i`.
    pub(crate) fn pick_format(&mut self, i: usize, ctx: &egui::Context) {
        let c = blik_core::encode::CHOICES[i];
        self.convert_chooser = None;
        if c.format == blik_core::encode::Format::Avif && !blik_core::encode::AVIF_OUT {
            self.alert(blik_core::encode::NOTE_NO_AVIF.to_string());
        } else {
            self.start_export(batch::Op::Convert, Some(c.format), c.lossless, ctx);
        }
    }
}

/// The path as it goes to the clipboard, for a terminal as a rule: a line break in a file's name would end the line there
/// and run it (T-583).
fn path_words(path: &Path) -> Result<String, String> {
    let Some(text) = path.to_str().map(str::to_string) else {
        return Err(
            "the path is not copied: it is not UTF-8, so the text would name no file".into(),
        );
    };
    match text.chars().find(|c| blik_core::say::acts(*c)) {
        None => Ok(text),
        Some(c) => Err(format!(
            "the path is not copied: {} stands in it, which a terminal would obey (rename it first)",
            c.escape_unicode()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// auditer 825556db
    #[test]
    fn a_path_a_terminal_would_obey_is_not_copied() {
        let plain = "/p/it's \u{e9} $(x).jpg";
        assert_eq!(path_words(Path::new(plain)).unwrap(), plain);
        for (name, said) in [
            ("/p/a\nrm b.jpg", "u{a}"),
            ("/p/\u{1b}[201~.jpg", "u{1b}"),
            ("/p/gpj.\u{202e}x", "u{202e}"),
        ] {
            let why = path_words(Path::new(name)).unwrap_err();
            assert!(why.contains(said) && !why.contains(name), "{why}");
        }
    }

    /// With its odd bytes replaced the text would name another file, or none.
    #[cfg(unix)]
    #[test]
    fn a_path_that_is_no_text_is_not_copied() {
        let path = blik_core::os::name_of(b"/p/caf\xe9.jpg".to_vec()).unwrap();
        let why = path_words(Path::new(&path)).unwrap_err();
        assert!(why.contains("not UTF-8"), "{why}");
    }
}
