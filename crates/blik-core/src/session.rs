//! Resume the last session (T-012, D-088). `<state dir>/session.toml` holds where the viewer was:
//! the last folder + file (bare `blik` reopens it) and, per folder, the file the cursor was on
//! (`blik DIR` returns to it), most recent first, capped at `[session] remember`. Files are stored
//! RELATIVE to their folder (a recursive load reaches into subfolders). Written on a folder switch
//! and on quit, never per step. `[session] resume = false` reads and writes nothing.
//! Config-free like `recent.rs`: the caller passes the cap.

use std::path::{Path, PathBuf};

use crate::config::state_dir;
use crate::details::FolderView;

/// `<state dir>/session.toml`.
pub fn session_file() -> Option<PathBuf> {
    state_dir().map(|d| d.join("session.toml"))
}

/// A place in a folder: the folder, the file relative to it, and whether it was loaded with its
/// subfolders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub dir: PathBuf,
    pub file: PathBuf,
    pub recursive: bool,
}

impl Spot {
    /// The spot of `file` (absolute or relative as listed) shown from folder `dir`. A file outside
    /// `dir` (an explicit playlist across folders) is remembered under its own folder.
    pub fn of(dir: &Path, file: &Path, recursive: bool) -> Option<Spot> {
        match file.strip_prefix(dir) {
            Ok(rel) if !rel.as_os_str().is_empty() => Some(Spot {
                dir: dir.to_path_buf(),
                file: rel.to_path_buf(),
                recursive,
            }),
            _ => Some(Spot {
                dir: file.parent()?.to_path_buf(),
                file: PathBuf::from(file.file_name()?),
                recursive: false,
            }),
        }
    }

    /// The absolute path of the remembered file.
    pub fn path(&self) -> PathBuf {
        self.dir.join(&self.file)
    }
}

/// What `session.toml` remembers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    pub last: Option<Spot>,
    /// The view of a folder that was picked last (T-612, D-509).
    pub view: Option<FolderView>,
    /// (folder, file relative to it), most recent first.
    folders: Vec<(PathBuf, PathBuf)>,
}

impl Session {
    /// The remembered file (relative) of folder `dir`.
    pub fn cursor_for(&self, dir: &Path) -> Option<&Path> {
        self.folders
            .iter()
            .find(|(d, _)| d == dir)
            .map(|(_, f)| f.as_path())
    }

    /// Note `spot` as the newest place: it becomes `last`, and its folder moves to the front of
    /// the per-folder list, capped at `cap` folders.
    pub fn remember(&mut self, spot: Spot, cap: usize) {
        self.folders.retain(|(d, _)| *d != spot.dir);
        self.folders
            .insert(0, (spot.dir.clone(), spot.file.clone()));
        self.folders.truncate(cap.max(1));
        self.last = Some(spot);
    }
}

/// The remembered session. Missing or unreadable file = empty (never an error: a viewer must open).
pub fn load() -> Session {
    session_file().map(|f| load_from(&f)).unwrap_or_default()
}

/// Write `session` (atomically: a temp file renamed over the old one).
pub fn save(session: &Session) -> Result<(), String> {
    let file = session_file().ok_or("no state directory (HOME unset?)")?;
    save_to(&file, session)
}

fn path_of(v: Option<&toml::Value>) -> Option<PathBuf> {
    v?.as_str().filter(|s| !s.is_empty()).map(PathBuf::from)
}

fn load_from(file: &Path) -> Session {
    let Ok(text) = crate::os::read_text(file) else {
        return Session::default();
    };
    let Ok(table) = toml::from_str::<toml::Table>(&text) else {
        return Session::default();
    };
    let last = table.get("last").and_then(|v| v.as_table()).and_then(|t| {
        Some(Spot {
            dir: path_of(t.get("dir"))?,
            file: path_of(t.get("file"))?,
            recursive: t
                .get("recursive")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
        })
    });
    let folders = table
        .get("folders")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| {
                    let t = v.as_table()?;
                    Some((path_of(t.get("dir"))?, path_of(t.get("file"))?))
                })
                .collect()
        })
        .unwrap_or_default();
    let view = table.get("view").and_then(|v| v.as_str());
    Session {
        last,
        view: view.and_then(FolderView::from_name),
        folders,
    }
}

fn text(p: &Path) -> toml::Value {
    toml::Value::String(p.to_string_lossy().into_owned())
}

fn save_to(file: &Path, session: &Session) -> Result<(), String> {
    let mut root = toml::Table::new();
    if let Some(view) = session.view {
        root.insert("view".into(), toml::Value::String(view.name().into()));
    }
    if let Some(spot) = &session.last {
        let mut last = toml::Table::new();
        last.insert("dir".into(), text(&spot.dir));
        last.insert("file".into(), text(&spot.file));
        last.insert("recursive".into(), toml::Value::Boolean(spot.recursive));
        root.insert("last".into(), toml::Value::Table(last));
    }
    let folders: Vec<toml::Value> = session
        .folders
        .iter()
        .map(|(d, f)| {
            let mut t = toml::Table::new();
            t.insert("dir".into(), text(d));
            t.insert("file".into(), text(f));
            toml::Value::Table(t)
        })
        .collect();
    root.insert("folders".into(), toml::Value::Array(folders));
    let body = format!(
        "# blik: where you were - bare `blik` reopens [last]; `blik DIR` returns to DIR's file.\n\
         # [session] resume = false stops this file.\n{}",
        toml::to_string(&root).map_err(|e| e.to_string())?
    );
    crate::os::replace_private(file, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(dir: &str, file: &str) -> Spot {
        Spot {
            dir: PathBuf::from(dir),
            file: PathBuf::from(file),
            recursive: false,
        }
    }

    #[test]
    fn remember_fronts_caps_and_roundtrips() {
        let dir = std::env::temp_dir().join(format!("blik-session-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        let file = dir.join("session.toml");
        assert_eq!(load_from(&file), Session::default(), "missing file = empty");

        let mut s = Session::default();
        s.remember(spot("/a", "1.jpg"), 2);
        s.remember(spot("/b", "2.jpg"), 2);
        s.remember(spot("/a", "3.jpg"), 2);
        assert_eq!(s.cursor_for(Path::new("/a")), Some(Path::new("3.jpg")));
        s.remember(spot("/c d", "sub/4.jpg"), 2);
        assert_eq!(
            s.cursor_for(Path::new("/b")),
            None,
            "capped: the oldest folder dropped"
        );
        assert_eq!(s.last, Some(spot("/c d", "sub/4.jpg")));
        s.view = Some(FolderView::Details);

        save_to(&file, &s).unwrap();
        assert_eq!(load_from(&file), s);
        assert!(!dir.join("session.toml.tmp").exists());

        std::fs::write(&file, "[last\n").unwrap();
        assert_eq!(
            load_from(&file),
            Session::default(),
            "a broken file reads as empty"
        );
        std::fs::write(&file, "view = \"wall\"\n").unwrap();
        assert_eq!(load_from(&file).view, None, "a word of a later blik");
        std::fs::write(&file, "[last]\ndir = \"/x\"\n").unwrap();
        assert_eq!(
            load_from(&file).last,
            None,
            "a last without a file is no last"
        );
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn spot_is_relative_to_its_folder_or_falls_back_to_the_files_own() {
        let s = Spot::of(Path::new("/p"), Path::new("/p/sub/x.jpg"), true).unwrap();
        assert_eq!(
            s,
            Spot {
                recursive: true,
                ..spot("/p", "sub/x.jpg")
            }
        );
        assert_eq!(s.path(), PathBuf::from("/p/sub/x.jpg"));
        let s = Spot::of(Path::new("/p"), Path::new("/q/y.jpg"), true).unwrap();
        assert_eq!(s, spot("/q", "y.jpg"), "a playlist file outside the folder");
    }
}
