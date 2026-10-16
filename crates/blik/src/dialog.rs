//! File > Open..., Open folder... and Save a copy as... (T-079, D-145, DESIGN 18): the in-app picker
//! (egui-file-dialog), keyboard first (`/` types a path, `~` goes home, Enter, Esc). While it is up it
//! owns the keyboard. A save copies the picture's bytes unchanged, never over a file (D-019), on a
//! worker thread (D-107); `u` trashes the copy.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use blik_core::history::Action;
use blik_core::input::Command;
use blik_core::save::{self, Saved};
use blik_core::source::Source;
use eframe::egui;
use egui_file_dialog::{DialogState, FileDialog};

use crate::App;

pub(crate) enum Purpose {
    Open,
    OpenFolder,
    Save(Source),
}

pub(crate) struct Dialog {
    picker: FileDialog,
    purpose: Purpose,
    /// D-149: open the picker's path line on its first frame (keyboard first).
    path_line_pending: bool,
}

/// A save on its way to the disk: the worker's answer.
pub(crate) type SaveRx = mpsc::Receiver<Result<Saved, String>>;

/// Pictures, else home: where a URL picture's copy goes first.
fn pictures_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"));
    let pictures = home.join("Pictures");
    if pictures.is_dir() {
        pictures
    } else {
        home
    }
}

/// The picker joins a typed name onto its folder, `~` and all: `~/Desktop/x.jpg` typed in the name
/// field arrives as `<folder>/~/Desktop/x.jpg`. A `~` component means home from there on (an absolute
/// typed path replaces the folder by itself).
fn expand_home(p: &Path) -> PathBuf {
    let parts: Vec<_> = p.components().collect();
    match parts.iter().rposition(|c| c.as_os_str() == "~") {
        Some(i) => {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/"));
            parts[i + 1..].iter().fold(home, |acc, c| acc.join(c))
        }
        None => p.to_path_buf(),
    }
}

/// Open folder's refusal (D-148, D-150): plain, no apology (the owner, H-64).
fn refusal(dir: &Path, limit: usize, recursive: bool) -> String {
    format!(
        "cannot open: {} holds more than {limit} pictures{} - pick a smaller folder or raise \
         [advanced] open_folder_limit (0 = no limit)",
        dir.display(),
        if recursive {
            " with its subfolders"
        } else {
            ""
        }
    )
}

fn parent_of(p: &Path) -> Option<PathBuf> {
    p.parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map(Path::to_path_buf)
}

impl App {
    /// ctrl+o / ctrl+shift+o / ctrl+s: the picker for that purpose.
    pub(crate) fn open_dialog(&mut self, cmd: Command) {
        if self.dialog.is_some() {
            return;
        }
        let shown = self.playlist.current().map(|it| it.source.clone());
        let shown_dir = shown.as_ref().and_then(|s| s.path()).and_then(parent_of);
        let (purpose, dir, name, title) = match cmd {
            Command::OpenFile => (
                Purpose::Open,
                self.last_open_dir
                    .clone()
                    .or(shown_dir)
                    .unwrap_or_else(pictures_dir),
                None,
                "Open a picture",
            ),
            Command::OpenFolder => (
                Purpose::OpenFolder,
                self.last_open_dir
                    .clone()
                    .or(shown_dir)
                    .unwrap_or_else(pictures_dir),
                None,
                "Open a folder",
            ),
            _ => {
                let Some(source) = shown else {
                    self.alert("nothing to save - no picture is shown");
                    return;
                };
                let dir = self
                    .last_save_dir
                    .clone()
                    .or(shown_dir)
                    .unwrap_or_else(pictures_dir);
                let name = save::default_name(&source.label());
                (Purpose::Save(source), dir, Some(name), "Save a copy as")
            }
        };
        let mut picker = FileDialog::new()
            .id(egui::Id::new("blik_file_dialog"))
            .title(title)
            .initial_directory(dir.clone())
            .allow_file_overwrite(false)
            .default_size([760.0, 480.0])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]);
        if let Some(n) = &name {
            picker = picker.default_file_name(n);
        }
        match purpose {
            Purpose::Open => picker.pick_file(),
            Purpose::OpenFolder => picker.pick_directory(),
            Purpose::Save(_) => picker.save_file(),
        }
        if self.verbose {
            println!("blik: dialog {} in {}", cmd.name(), dir.display());
        }
        let path_line_pending =
            self.picker_path_line && matches!(purpose, Purpose::Open | Purpose::OpenFolder);
        self.dialog = Some(Dialog {
            picker,
            purpose,
            path_line_pending,
        });
    }

    /// The picker for this frame; a pick or a cancel closes it.
    pub(crate) fn show_dialog(&mut self, ctx: &egui::Context) {
        let Some(d) = self.dialog.as_mut() else {
            return;
        };
        if std::mem::take(&mut d.path_line_pending) {
            // egui-file-dialog 0.15 keeps `open_path_edit` private; its own `/` binding opens the path
            // line with the cursor in it, so the picker gets that key once, on its first frame.
            ctx.input_mut(|i| {
                i.events.push(egui::Event::Key {
                    key: egui::Key::Slash,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            });
            if self.verbose {
                println!("blik: dialog path line ready");
            }
        }
        d.picker.update(ctx);
        let picked = match d.picker.state() {
            DialogState::Open => return,
            DialogState::Picked(p) => Some(p.clone()),
            _ => None,
        };
        let Some(d) = self.dialog.take() else {
            return;
        };
        let Some(path) = picked.map(|p| expand_home(&p)) else {
            if self.verbose {
                println!("blik: dialog cancelled");
            }
            return;
        };
        if self.verbose {
            println!("blik: dialog picked {}", path.display());
        }
        match d.purpose {
            Purpose::Open => {
                self.last_open_dir = parent_of(&path);
                self.open_dropped(vec![path]);
            }
            Purpose::OpenFolder => {
                self.last_open_dir = Some(path.clone());
                let recursive = self.open_folder_recursive;
                let limit = self.open_folder_limit;
                if !path.is_dir() {
                    self.alert(format!("not a folder: {}", path.display()));
                } else if limit > 0 && blik_core::scan::more_images_than(&path, recursive, limit) {
                    // D-148: a slip onto home or a whole disk must not load 100,000 pictures.
                    if self.verbose {
                        println!(
                            "blik: open_folder refused: {} holds over {limit} images",
                            path.display()
                        );
                    }
                    self.alert(refusal(&path, limit, recursive));
                } else {
                    // D-146: with its subfolders unless `[view] open_folder_recursive = false`.
                    self.open_folder(path, recursive);
                }
            }
            Purpose::Save(source) => self.start_save(source, path, ctx),
        }
    }

    /// The copy, off the window thread: the bytes (a URL fetched again), the name's extension from
    /// them when it has none, then create_new.
    fn start_save(&mut self, source: Source, dest: PathBuf, ctx: &egui::Context) {
        if blik_core::fileops::occupied(&dest) {
            // D-019: never over a file. The picker comes back in that folder for another name.
            let name = dest
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            self.last_save_dir = parent_of(&dest);
            self.open_dialog(Command::SaveCopy);
            self.alert(format!("{name} exists - pick another name"));
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = source
                .read_bytes()
                .map_err(|e| format!("{}: {e}", source.label()))
                .and_then(|bytes| {
                    let dest = save::with_extension(&dest, &bytes);
                    save::write_new(&dest, &bytes)
                });
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.save_rx = Some(rx);
        self.status = Some("saving a copy ...".to_string());
    }

    /// The worker's answer: the copy joins the undo history.
    pub(crate) fn poll_save(&mut self) {
        let Some(rx) = &self.save_rx else {
            return;
        };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("the save worker stopped".to_string()),
        };
        self.save_rx = None;
        match r {
            Ok(saved) => {
                if self.verbose {
                    println!("blik: saved {}", saved.path.display());
                }
                self.last_save_dir = parent_of(&saved.path);
                let msg = format!("saved a copy: {} - u undoes", saved.path.display());
                let note = self.history.push(Action::Saved(saved));
                self.status = Some(match note {
                    Some(n) => format!("{msg}  ({n})"),
                    None => msg,
                });
            }
            Err(e) => {
                if self.verbose {
                    println!("blik: save failed: {e}");
                }
                self.alert(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refusal_is_plain() {
        let r = refusal(Path::new("/home/user"), 20000, true);
        assert!(r.starts_with(
            "cannot open: /home/user holds more than 20000 pictures with its subfolders"
        ));
        assert!(r.contains("[advanced] open_folder_limit (0 = no limit)"));
        assert!(!r.to_lowercase().contains("sorry"), "{r}");
        assert!(!refusal(Path::new("/a"), 5, false).contains("subfolders"));
    }

    #[test]
    fn a_tilde_in_the_picked_path_means_home() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()));
        assert_eq!(
            expand_home(Path::new("/pics/~/Desktop/x.jpg")),
            home.join("Desktop/x.jpg")
        );
        assert_eq!(
            expand_home(Path::new("/pics/x.jpg")),
            PathBuf::from("/pics/x.jpg")
        );
        assert_eq!(expand_home(Path::new("/a/~")), home);
    }
}
