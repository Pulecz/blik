//! The places blik offers to start from (T-312, D-420): home, the pictures folder, the user's mounted disks and
//! the computer's root. The Open dialog's side list and the folder tree show the same ones.
//!
//! None of them is looked at here but the pictures folder, and that one only when it is no mount point: a
//! `stat` on a dead network mount waits for minutes. The mounts come from the kernel's table.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What a place is: its icon and its word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Home,
    Pictures,
    Disk,
    Computer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
}

/// The user's home, `/` when there is none.
pub fn home() -> PathBuf {
    crate::os::home()
        .filter(|h| h.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// `home`'s Pictures folder when there is one.
pub fn pictures(home: &Path, mounts: &HashSet<PathBuf>) -> Option<PathBuf> {
    let dir = home.join("Pictures");
    (mounts.contains(&dir) || dir.is_dir()).then_some(dir)
}

/// The folders mounted where a user mounts them (T-312): under /mnt, /media, /run/media, on macOS /Volumes, or in
/// `home` outside a hidden folder (an sshfs at ~/nas); never the system's own mounts.
pub fn disks(mounts: &HashSet<PathBuf>, home: &Path) -> Vec<PathBuf> {
    let under = |p: &Path, root: &str| p.starts_with(root) && p != Path::new(root);
    let in_home = |p: &Path| {
        p.strip_prefix(home).is_ok_and(|rest| {
            rest.components().next().is_some()
                && !rest
                    .components()
                    .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
        })
    };
    let mut out: Vec<PathBuf> = mounts
        .iter()
        .filter(|p| {
            let of_users = ["/mnt", "/media", "/run/media", "/Volumes"];
            of_users.iter().any(|root| under(p, root)) || in_home(p)
        })
        .cloned()
        .collect();
    out.sort();
    out
}

/// Each folder by its last path part, with its parent's when two share one.
pub fn named(folders: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let last = |p: &Path| {
        p.file_name().map_or_else(
            || p.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    };
    folders
        .iter()
        .map(|m| {
            let name = last(m);
            let shared = folders.iter().filter(|o| last(o) == name).count() > 1;
            let name = match (shared, m.parent()) {
                (true, Some(parent)) => format!("{}/{name}", last(parent)),
                _ => name,
            };
            (name, m.clone())
        })
        .collect()
}

/// Every place, each folder once: home, the pictures, the disks, the computer.
pub fn list(home: &Path, pictures: Option<&Path>, mounts: &HashSet<PathBuf>) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    let mut add = |name: String, path: PathBuf, kind: Kind| {
        if !out.iter().any(|p| p.path == path) {
            out.push(Place { name, path, kind });
        }
    };
    if home != Path::new("/") {
        add("Home".into(), home.to_path_buf(), Kind::Home);
    }
    if let Some(p) = pictures {
        add("Pictures".into(), p.to_path_buf(), Kind::Pictures);
    }
    for (name, path) in named(&disks(mounts, home)) {
        add(name, path, Kind::Disk);
    }
    for p in computer() {
        add(p.name, p.path, p.kind);
    }
    out
}

/// The computer from its top: `/`, on Windows each drive.
#[cfg(unix)]
pub fn computer() -> Vec<Place> {
    vec![Place {
        name: "Computer".into(),
        path: "/".into(),
        kind: Kind::Computer,
    }]
}

/// The computer from its top: `/`, on Windows each drive.
#[cfg(windows)]
pub fn computer() -> Vec<Place> {
    let drive = |path: PathBuf| Place {
        name: path.display().to_string(),
        path,
        kind: Kind::Computer,
    };
    crate::os::drives().into_iter().map(drive).collect()
}

/// This user's places now.
pub fn system(mounts: &HashSet<PathBuf>) -> Vec<Place> {
    let home = home();
    let pictures = pictures(&home, mounts);
    list(&home, pictures.as_deref(), mounts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mounts() -> HashSet<PathBuf> {
        [
            "/",
            "/proc",
            "/run/user/1000",
            "/run/user/1000/doc",
            "/boot",
            "/mnt",
            "/home/user/nas",
            "/home/user/.cache/gvfs",
            "/run/media/u/CARD A",
            "/mnt/backup/photos",
            "/media/old/photos",
        ]
        .iter()
        .map(PathBuf::from)
        .collect()
    }

    #[test]
    fn only_the_users_mounts_none_of_the_systems() {
        let want = [
            "/home/user/nas",
            "/media/old/photos",
            "/mnt/backup/photos",
            "/run/media/u/CARD A",
        ]
        .map(PathBuf::from);
        assert_eq!(disks(&mounts(), Path::new("/home/user")), want);
    }

    #[test]
    fn a_place_has_its_last_part_as_name() {
        let home = Path::new("/home/user");
        let got = list(home, Some(Path::new("/home/user/Pictures")), &mounts());
        let names: Vec<(&str, Kind)> = got.iter().map(|p| (p.name.as_str(), p.kind)).collect();
        assert_eq!(
            names,
            [
                ("Home", Kind::Home),
                ("Pictures", Kind::Pictures),
                ("nas", Kind::Disk),
                ("old/photos", Kind::Disk),
                ("backup/photos", Kind::Disk),
                ("CARD A", Kind::Disk),
                ("Computer", Kind::Computer),
            ]
        );
    }

    #[test]
    fn a_folder_is_one_place_only() {
        // the pictures on a disk of their own; no home at all
        let mut m = mounts();
        m.insert(PathBuf::from("/home/user/Pictures"));
        let home = Path::new("/home/user");
        let got = list(home, pictures(home, &m).as_deref(), &m);
        let there: Vec<Kind> = got
            .iter()
            .filter(|p| p.path == Path::new("/home/user/Pictures"))
            .map(|p| p.kind)
            .collect();
        assert_eq!(there, [Kind::Pictures]);
        let got = list(Path::new("/"), None, &HashSet::new());
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].kind, Kind::Computer);
    }
}
