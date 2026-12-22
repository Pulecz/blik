//! File > Open..., Open folder... and Save a copy as... (T-079, D-145, DESIGN 18): the in-app picker
//! (egui-file-dialog), keyboard first (`/` types a path, `~` goes home, Enter, Esc). While it is up it
//! owns the keyboard. A save copies the picture's bytes unchanged, never over a file (D-019), on a
//! worker thread (D-107); `u` trashes the copy.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

use blik_core::history::Action;
use blik_core::input::Command;
use blik_core::save::{self, Saved};
use blik_core::source::Source;
use eframe::egui;
use egui_file_dialog::{
    DialogState, Disks, FileDialog, FileSystem, Metadata, NativeFileSystem, UserDirectories,
};

use crate::dialog_preview::{Pool, Preview, LEAST_WINDOW, WIDTH};
use crate::App;

pub(crate) enum Purpose {
    Open,
    OpenFolder,
    Save(Source),
    /// Move (or `copy`) the pictures of the right-click menu into the picked folder (T-507).
    Send {
        copy: bool,
        ids: Vec<blik_core::ItemId>,
    },
    /// An audio or a subtitle file for the video (T-496).
    #[cfg(feature = "video")]
    Track(crate::strip_lists::TrackKind),
}

pub(crate) struct Dialog {
    picker: FileDialog,
    purpose: Purpose,
    /// The highlighted picture at the right, for `Purpose::Open` in a window wide enough (T-510).
    preview: Option<Preview>,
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

/// T-312: the system's file system as the picker's own, with no disks. egui-file-dialog reads its
/// disk list (sysinfo: a `statvfs` per mount, which waits on a dead network mount, T-162) at every
/// refresh, shown or not; blik's side list does not show it, so it is never read.
struct NoDisks;

impl FileSystem for NoDisks {
    fn metadata(&self, path: &Path) -> io::Result<Metadata> {
        NativeFileSystem.metadata(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        NativeFileSystem.is_dir(path)
    }
    fn is_file(&self, path: &Path) -> bool {
        NativeFileSystem.is_file(path)
    }
    fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        NativeFileSystem.read_dir(path)
    }
    fn get_disks(&self, _canonicalize_paths: bool) -> Disks {
        Disks::new_empty()
    }
    fn is_path_hidden(&self, path: &Path) -> bool {
        NativeFileSystem.is_path_hidden(path)
    }
    fn create_dir(&self, path: &Path) -> io::Result<()> {
        NativeFileSystem.create_dir(path)
    }
    fn user_dirs(&self, canonicalize_paths: bool) -> Option<UserDirectories> {
        NativeFileSystem.user_dirs(canonicalize_paths)
    }
    fn current_dir(&self) -> io::Result<PathBuf> {
        NativeFileSystem.current_dir()
    }
    fn load_text_file_preview(&self, path: &Path, max_chars: usize) -> io::Result<String> {
        NativeFileSystem.load_text_file_preview(path, max_chars)
    }
}

/// `/proc/self/mounts`' mount point field: a space, a tab, a line break and a backslash come as
/// `\040`, `\011`, `\012` and `\134`.
fn unescape_mount(field: &str) -> String {
    field
        .replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

/// The folders mounted where a user mounts them (T-312): under /mnt, /media, /run/media, or in
/// `home` outside a hidden folder (an sshfs at ~/nas); never the system's own mounts. From the
/// mount table's text, so no mount is touched (a dead one would hang a `stat`).
fn mounted_folders(mounts: &str, home: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = mounts
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(|f| PathBuf::from(unescape_mount(f)))
        .filter(|p| {
            let under = |root: &str| p.starts_with(root) && p != Path::new(root);
            let in_home = p.strip_prefix(home).is_ok_and(|rest| {
                rest.components().next().is_some()
                    && !rest
                        .components()
                        .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
            });
            under("/mnt") || under("/media") || under("/run/media") || in_home
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The side rows' icons (T-521), from the font and in the style of the list's own: a house, a picture, a
/// disk, a folder. The picker draws a row as one text, so the icon is the start of it.
const HOME_ICON: char = '\u{1F3E0}';
const PICTURES_ICON: char = '\u{1F5BC}';
const DISK_ICON: char = '\u{1F5B4}';
const FOLDER_ICON: char = '\u{1F5C0}';

/// The widest a side row's text gets, in points: the picker's side list takes 250 at most, about 16 of them empty
/// at each end.
const SIDE_TEXT: f32 = 216.0;

/// The icon of the side list's row for `path`.
fn side_icon(path: &Path, home: &Path, pictures: Option<&Path>, mounts: &[PathBuf]) -> char {
    if path == home {
        HOME_ICON
    } else if pictures == Some(path) {
        PICTURES_ICON
    } else if mounts.iter().any(|m| m == path) {
        DISK_ICON
    } else {
        FOLDER_ICON
    }
}

/// The picker's side list (T-312): home, the pictures folder when there is one, the mounted folders,
/// each by its last path part (with its parent's when two share one).
fn side_folders(
    home: &Path,
    pictures: Option<PathBuf>,
    mounts: &[PathBuf],
) -> Vec<(String, PathBuf)> {
    let mut out = vec![("Home".to_string(), home.to_path_buf())];
    if let Some(p) = pictures {
        out.push(("Pictures".to_string(), p));
    }
    out.extend(named(mounts));
    out
}

/// The side list's recent folders (T-510): the last three but `here`, where the dialog opens. They are not
/// looked at, as nothing in this list is: a dead mount would hold the window.
fn side_recent(recent: &[PathBuf], here: &Path) -> Vec<(String, PathBuf)> {
    let other = recent.iter().filter(|d| *d != here).take(3);
    named(&other.cloned().collect::<Vec<_>>())
}

/// Each folder by its last path part, with its parent's when two share one.
fn named(folders: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let last = |p: &Path| {
        p.file_name().map_or_else(
            || p.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    };
    for m in folders {
        let name = last(m);
        let shared = folders.iter().filter(|o| last(o) == name).count() > 1;
        let name = match (shared, m.parent()) {
            (true, Some(parent)) => format!("{}/{name}", last(parent)),
            _ => name,
        };
        out.push((name, m.clone()));
    }
    out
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
    pub(crate) fn open_dialog(&mut self, cmd: Command, ctx: &egui::Context) {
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
        if self.verbose {
            println!("blik: dialog {} in {}", cmd.name(), dir.display());
        }
        self.put_up_dialog(purpose, dir, name, title, ctx);
    }

    /// The right-click menu's "Choose a folder...": where the marked pictures go, else the one it is on.
    pub(crate) fn open_send_dialog(&mut self, copy: bool, ctx: &egui::Context) {
        let ids = self.cull_ids();
        if self.dialog.is_some() || ids.is_empty() || !self.cull_gate() {
            return;
        }
        let shown = self.playlist.current().and_then(|it| it.source.path());
        let dir = self
            .last_send_dir
            .clone()
            .or(shown.and_then(parent_of))
            .unwrap_or_else(pictures_dir);
        let title = match (copy, ids.len()) {
            (true, 1) => "Copy to a folder".to_string(),
            (true, n) => format!("Copy {n} pictures to a folder"),
            (false, 1) => "Move to a folder".to_string(),
            (false, n) => format!("Move {n} pictures to a folder"),
        };
        if self.verbose {
            println!("blik: dialog '{title}' in {}", dir.display());
        }
        self.put_up_dialog(Purpose::Send { copy, ids }, dir, None, &title, ctx);
    }

    /// The picker for a file with an audio or a subtitle track, in the video's folder.
    #[cfg(feature = "video")]
    pub(crate) fn open_track_dialog(
        &mut self,
        kind: crate::strip_lists::TrackKind,
        ctx: &egui::Context,
    ) {
        let shown = self.playlist.current().and_then(|it| it.source.path());
        let dir = shown.and_then(parent_of).unwrap_or_else(pictures_dir);
        let title = kind.dialog().0;
        if self.verbose {
            println!("blik: dialog '{title}' in {}", dir.display());
        }
        self.put_up_dialog(Purpose::Track(kind), dir, None, title, ctx);
    }

    fn put_up_dialog(
        &mut self,
        purpose: Purpose,
        dir: PathBuf,
        name: Option<String>,
        title: &str,
        ctx: &egui::Context,
    ) {
        // T-312: the side list is blik's "Folders"; its paths are not canonicalized (a stat, which
        // waits on a dead mount), the dialog's own paths are, as before
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let pictures = Some(pictures_dir()).filter(|p| *p != home);
        let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        let mounts = mounted_folders(&mounts, &home);
        let folders = side_folders(&home, pictures.clone(), &mounts);
        if self.verbose {
            let names: Vec<&str> = folders.iter().map(|(n, _)| n.as_str()).collect();
            println!("blik: dialog folders: {}", names.join(", "));
        }
        let recent = if self.tree.recent_max == 0 {
            Vec::new()
        } else {
            // `blik pictures` shows a folder by its relative path; the recent ones are absolute
            let here = std::path::absolute(&dir).unwrap_or_else(|_| dir.clone());
            side_recent(&blik_core::recent::load(), &here)
        };
        if self.verbose && !recent.is_empty() {
            let names: Vec<&str> = recent.iter().map(|(n, _)| n.as_str()).collect();
            println!("blik: dialog recent: {}", names.join(", "));
        }
        let wide = self.window_w >= LEAST_WINDOW;
        let preview = (wide && matches!(purpose, Purpose::Open)).then(Preview::default);
        // egui keeps a window's size by its id: one for each of the two widths
        let (id, size) = match preview {
            Some(_) => ("blik_file_dialog_preview", [760.0 + WIDTH, 520.0]),
            None => ("blik_file_dialog", [760.0, 480.0]),
        };
        let mut picker = FileDialog::with_file_system(Arc::new(NoDisks))
            .id(self.ui_id(id))
            .title(title)
            .initial_directory(dir.clone())
            .allow_file_overwrite(false)
            .default_size(size)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show_places(false)
            .show_devices(false)
            .show_removable_devices(false)
            .canonicalize_paths(false);
        let font = egui::TextStyle::Button.resolve(&ctx.global_style());
        let width = |s: &str| {
            let laid = |f: &mut egui::epaint::text::FontsView<'_>| {
                f.layout_no_wrap(s.into(), font.clone(), egui::Color32::WHITE)
            };
            ctx.fonts_mut(laid).size().x
        };
        for (heading, list) in [("Recent", &recent), ("Folders", &folders)] {
            if !list.is_empty() {
                picker = picker.add_quick_access(heading, |s| {
                    for (name, path) in list {
                        let icon = side_icon(path, &home, pictures.as_deref(), &mounts);
                        let room = SIDE_TEXT - width(&format!("{icon}  "));
                        let name = crate::fit::fit_middle(name, room, &width);
                        s.add_path(&format!("{icon}  {name}"), path.clone());
                    }
                });
            }
        }
        picker = picker.canonicalize_paths(true);
        if preview.is_some() {
            picker.set_right_panel_width(WIDTH);
        }
        if let Some(n) = &name {
            picker = picker.default_file_name(n);
        }
        match purpose {
            Purpose::Open => picker.pick_file(),
            Purpose::OpenFolder | Purpose::Send { .. } => picker.pick_directory(),
            Purpose::Save(_) => picker.save_file(),
            #[cfg(feature = "video")]
            Purpose::Track(kind) => {
                let (_, name, endings) = kind.dialog();
                picker = picker
                    .add_file_filter_extensions(name, endings)
                    .default_file_filter(name);
                picker.pick_file();
            }
        }
        let path_line_pending = self.picker_path_line && !matches!(purpose, Purpose::Save(_));
        self.dialog = Some(Dialog {
            picker,
            purpose,
            preview,
            path_line_pending,
        });
    }

    /// The dialog goes, and what its preview held.
    pub(crate) fn close_dialog(&mut self) -> Option<Dialog> {
        if let Some(pool) = &self.preview_pool {
            pool.rest();
        }
        self.dialog.take()
    }

    /// The workers of the preview, started by the first dialog that has one.
    fn start_preview_pool(&mut self, ctx: &egui::Context) {
        let wake = ctx.clone();
        let thumbs = blik_core::thumbs::Thumbnailer::new(
            move || wake.request_repaint(),
            2, // a slow file holds one of them
            self.thumb_cache,
        );
        #[cfg(feature = "video")]
        if self.videos_on {
            let verbose = self.verbose;
            thumbs.set_video(Arc::new(move |p: &Path, px: u32| {
                crate::video::grid_frame(p, px, verbose)
            }));
        }
        self.preview_pool = Some(Pool::new(thumbs));
    }

    /// The picker for this frame; a pick or a cancel closes it.
    pub(crate) fn show_dialog(&mut self, ctx: &egui::Context) {
        self.window_w = ctx.content_rect().width();
        if self.preview_pool.is_none() && self.dialog.as_ref().is_some_and(|d| d.preview.is_some())
        {
            self.start_preview_pool(ctx);
        }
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
        // T-521: the side list takes the width of its longest row, up to the picker's 250 points, instead of
        // breaking an icon and a disk's name over two lines; the picker has no setting for either
        let wrap = ctx.global_style().wrap_mode;
        ctx.global_style_mut(|s| s.wrap_mode = Some(egui::TextWrapMode::Extend));
        match (&mut d.preview, &mut self.preview_pool) {
            (Some(preview), Some(pool)) => {
                let (palette, verbose) = (&self.palette, self.verbose);
                d.picker.update_with_right_panel_ui(ctx, &mut |ui, picker| {
                    ui.style_mut().wrap_mode = wrap;
                    let entry = picker.selected_entry().filter(|e| e.is_file());
                    preview.show(ui, entry.map(|e| e.as_path()), pool, palette, verbose);
                });
            }
            _ => {
                d.picker.update(ctx);
            }
        }
        ctx.global_style_mut(|s| s.wrap_mode = wrap);
        let picked = match d.picker.state() {
            DialogState::Open => return,
            DialogState::Picked(p) => Some(p.clone()),
            _ => None,
        };
        let Some(d) = self.close_dialog() else {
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
            Purpose::Send { copy, ids } => {
                if path.is_dir() {
                    self.last_send_dir = Some(path.clone());
                    let hint = if copy {
                        "copied, u to undo"
                    } else {
                        "moved, u to undo"
                    };
                    self.send_to(&path, &ids, copy, hint, ctx);
                } else {
                    self.alert(format!("not a folder: {}", path.display()));
                }
            }
            #[cfg(feature = "video")]
            Purpose::Track(kind) => self.load_track(kind, &path),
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
            self.open_dialog(Command::SaveCopy, ctx);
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
            blik_core::besteffort::send(&tx, r);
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
    use super::{mounted_folders, side_folders, side_icon};
    use super::{DISK_ICON, FOLDER_ICON, HOME_ICON, PICTURES_ICON};
    use eframe::egui;
    use std::path::{Path, PathBuf};

    const MOUNTS: &str = "\
/dev/nvme0n1p2 / ext4 rw,relatime 0 0
proc /proc proc rw 0 0
tmpfs /run/user/1000 tmpfs rw 0 0
portal /run/user/1000/doc fuse.portal rw 0 0
/dev/nvme0n1p1 /boot vfat rw 0 0
user@nas:/photos /home/user/nas fuse.sshfs rw 0 0
gvfsd-fuse /home/user/.cache/gvfs fuse.gvfsd-fuse rw 0 0
/dev/sdb1 /run/media/u/CARD\\040A vfat rw 0 0
/dev/sdc1 /mnt/backup/photos ext4 rw 0 0
/dev/sdd1 /media/old/photos ext4 rw 0 0
/dev/sdc1 /mnt/backup/photos ext4 rw 0 0
";

    /// T-521: each kind of side row has its own icon, and the fonts hold it (egui draws a missing one as a box).
    #[test]
    fn a_side_row_has_the_icon_of_its_kind() {
        let home = Path::new("/home/user");
        let pictures = Path::new("/home/user/Pictures");
        let mounts = mounted_folders(MOUNTS, home);
        let icons = ["/home/user", "/home/user/Pictures", "/home/user/nas", "/p/holiday"]
            .map(|p| side_icon(Path::new(p), home, Some(pictures), &mounts));
        assert_eq!(icons, [HOME_ICON, PICTURES_ICON, DISK_ICON, FOLDER_ICON]);
        let ctx = egui::Context::default();
        // one pass loads the fonts; its texture upload has no renderer here
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let font = egui::FontId::proportional(14.0);
        for c in icons {
            assert!(
                ctx.fonts_mut(|f| f.has_glyph(&font, c)),
                "no glyph for {c:?}"
            );
        }
    }

    #[test]
    fn only_the_users_mounts_none_of_the_systems() {
        let got = mounted_folders(MOUNTS, Path::new("/home/user"));
        let want: Vec<PathBuf> = [
            "/home/user/nas",
            "/media/old/photos",
            "/mnt/backup/photos",
            "/run/media/u/CARD A",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn the_side_list_names_each_by_its_last_part() {
        let mounts = mounted_folders(MOUNTS, Path::new("/home/user"));
        let got = side_folders(
            Path::new("/home/user"),
            Some(PathBuf::from("/home/user/Pictures")),
            &mounts,
        );
        let names: Vec<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "Home",
                "Pictures",
                "nas",
                "old/photos",
                "backup/photos",
                "CARD A"
            ]
        );
        // no pictures folder: home and the mounts
        let dirs = ["/p/2026/a", "/p/2025/a", "/p/here", "/p/b", "/p/c"].map(PathBuf::from);
        let names: Vec<String> = side_recent(&dirs, Path::new("/p/here"))
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(
            names,
            ["2026/a", "2025/a", "b"],
            "three, not the one it opens in"
        );
        let got = side_folders(Path::new("/home/user"), None, &[]);
        assert_eq!(got, [("Home".to_string(), PathBuf::from("/home/user"))]);
    }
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
