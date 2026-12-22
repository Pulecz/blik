//! Recently opened folders (v0.5, owner's choice 2026-09-01; DESIGN sec 5 "Recent dirs"). A small TOML
//! list in the state dir, most recent first, written whenever a folder is opened - unless `[tree]
//! recent = 0`, which turns the memory off and never writes the file (the side-effect toggle blik's
//! defaults philosophy asks for). Config-free otherwise: nothing here reads the config file.

use std::path::{Path, PathBuf};

use crate::config::state_dir;

/// Where a folder is, for the dim words after its name (D-427): the folders above it, from the disk's own
/// name for one mounted under /mnt, /media or /run/media, from `home` for one in it.
pub fn place(dir: &Path, home: &Path) -> String {
    let Some(above) = dir.parent() else {
        return String::new();
    };
    let names = |p: &Path| -> Vec<String> {
        p.components()
            .filter(|c| matches!(c, std::path::Component::Normal(_)))
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    if let Ok(rest) = above.strip_prefix(home) {
        let mut out = vec!["home".to_string()];
        out.extend(names(rest));
        return out.join(" / ");
    }
    let all = names(above);
    let skip = match all.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run", "media", _, _, ..] => 3,
        ["mnt" | "media", _, ..] => 1,
        _ => 0,
    };
    if all.is_empty() {
        "/".to_string()
    } else {
        all[skip..].join(" / ")
    }
}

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
    fn a_folder_s_place_starts_at_its_disk_or_at_home() {
        let of = |p: &str| place(Path::new(p), Path::new("/home/user"));
        assert_eq!(of("/mnt/nas/Pictures/2026/Coast"), "nas / Pictures / 2026");
        assert_eq!(of("/run/media/u/CARD/DCIM/100_PANA"), "CARD / DCIM");
        assert_eq!(of("/media/old/scans"), "old");
        assert_eq!(of("/home/user/Pictures/2024"), "home / Pictures");
        assert_eq!(of("/home/user/Pictures"), "home");
        assert_eq!(of("/srv/photos/x"), "srv / photos");
        // the disk itself, and what stands in the root
        assert_eq!(of("/mnt/nas"), "mnt");
        assert_eq!(of("/data"), "/");
        assert_eq!(of("/"), "");
    }

    #[test]
    fn push_dedupes_fronts_caps_and_roundtrips() {
        let dir = std::env::temp_dir().join(format!("blik-recent-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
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
        crate::testutil::remove_tree(&dir);
    }
}
