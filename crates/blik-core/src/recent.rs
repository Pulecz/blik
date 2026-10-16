//! Recently opened folders (v0.5, owner's choice 2026-09-01; DESIGN sec 5 "Recent dirs"). A small TOML
//! list in the state dir, most recent first, written whenever a folder is opened - unless `[tree]
//! recent = 0`, which turns the memory off and never writes the file (the side-effect toggle blik's
//! defaults philosophy asks for). Config-free otherwise: nothing here reads the config file.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::path::{Path, PathBuf};

use crate::config::state_dir;

/// `<state dir>/recent.toml`.
pub fn recent_file() -> Option<PathBuf> {
    state_dir().map(|d| d.join("recent.toml"))
}

/// The remembered folders, most recent first. Missing or unreadable file = empty list (never an error:
/// a viewer must open).
pub fn load() -> Vec<PathBuf> {
    recent_file().map(|f| load_from(&f)).unwrap_or_default()
}

/// Put `dir` at the front of the list (deduplicated), cap it at `max`, write it back. `max == 0` =
/// remember nothing and touch no file. Returns the new list; a write failure is reported, the list is
/// still returned so the session's picker works.
pub fn push(dir: &Path, max: usize) -> Result<Vec<PathBuf>, String> {
    if max == 0 {
        return Ok(Vec::new());
    }
    let file = recent_file().ok_or("no state directory (HOME unset?)")?;
    push_in(&file, dir, max)
}

fn load_from(file: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let Ok(table) = toml::from_str::<toml::Table>(&text) else {
        return Vec::new();
    };
    table
        .get("dirs")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(PathBuf::from))
                .collect()
        })
        .unwrap_or_default()
}

fn push_in(file: &Path, dir: &Path, max: usize) -> Result<Vec<PathBuf>, String> {
    let mut dirs = load_from(file);
    dirs.retain(|d| d != dir);
    dirs.insert(0, dir.to_path_buf());
    dirs.truncate(max);
    save_to(file, &dirs)?;
    Ok(dirs)
}

fn save_to(file: &Path, dirs: &[PathBuf]) -> Result<(), String> {
    let list: Vec<toml::Value> = dirs
        .iter()
        .map(|d| toml::Value::String(d.to_string_lossy().into_owned()))
        .collect();
    let mut root = toml::Table::new();
    root.insert("dirs".to_string(), toml::Value::Array(list));
    let body = format!(
        "# blik recently opened folders, most recent first ([tree] recent = 0 stops this file).\n{}",
        toml::to_string(&root).map_err(|e| e.to_string())?
    );
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let tmp = file.with_extension("toml.tmp");
    std::fs::write(&tmp, body).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("rename to {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_dedupes_fronts_caps_and_roundtrips() {
        let dir = std::env::temp_dir().join(format!("blik-recent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("recent.toml");
        assert!(load_from(&file).is_empty(), "missing file = empty");
        push_in(&file, Path::new("/a"), 3).unwrap();
        push_in(&file, Path::new("/b"), 3).unwrap();
        push_in(&file, Path::new("/a"), 3).unwrap();
        assert_eq!(
            load_from(&file),
            vec![PathBuf::from("/a"), PathBuf::from("/b")],
            "re-opening moves to the front without a duplicate"
        );
        push_in(&file, Path::new("/c"), 3).unwrap();
        let dirs = push_in(&file, Path::new("/d with space"), 3).unwrap();
        assert_eq!(
            dirs,
            vec![
                PathBuf::from("/d with space"),
                PathBuf::from("/c"),
                PathBuf::from("/a")
            ],
            "capped at max, oldest dropped"
        );
        assert_eq!(load_from(&file), dirs);
        assert!(!dir.join("recent.toml.tmp").exists());
        std::fs::write(&file, "dirs = [\n").unwrap();
        assert!(load_from(&file).is_empty(), "a broken file reads as empty");
        assert_eq!(push(Path::new("/x"), 0).unwrap(), Vec::<PathBuf>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
