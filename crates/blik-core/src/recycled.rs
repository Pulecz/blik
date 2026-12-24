//! Which item of the Windows Recycle Bin a deleted file became (T-546), so that undo finds it at once. Each drive keeps
//! `$Recycle.Bin/<user>/`: the file as `$Rxxxxxx.png`, and beside it a note `$Ixxxxxx.png` with its old path. Nothing here
//! asks the system but for folders and files, so it is tested on Linux too.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The bins of the drive that holds `path` (a whole path); those of other users cannot be read and stay empty.
#[cfg(windows)]
pub fn bins(path: &Path) -> Vec<PathBuf> {
    let Some(drive) = path.ancestors().last() else {
        return Vec::new();
    };
    let Ok(users) = std::fs::read_dir(drive.join("$Recycle.Bin")) else {
        return Vec::new();
    };
    users.flatten().map(|e| e.path()).collect()
}

/// The notes in `bins`: names only, none is opened.
pub fn notes(bins: &[PathBuf]) -> HashSet<PathBuf> {
    let all = bins.iter().filter_map(|b| std::fs::read_dir(b).ok());
    all.flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("$I"))
        .map(|e| e.path())
        .collect()
}

/// The deleted file that `path` became: the one note that was not there before and names it. None when that is not sure.
pub fn new_item(
    before: &HashSet<PathBuf>,
    after: &HashSet<PathBuf>,
    path: &Path,
) -> Option<String> {
    let names_it = |n: &&PathBuf| {
        crate::os::read_file(n)
            .ok()
            .and_then(|b| old_path(&b))
            .is_some_and(|p| same_path(Path::new(&p), path))
    };
    let mut new = after.difference(before).filter(names_it);
    let (Some(note), None) = (new.next(), new.next()) else {
        return None;
    };
    let file = note.with_file_name(note.file_name()?.to_str()?.replacen("$I", "$R", 1));
    file.to_str().map(str::to_string)
}

/// The old path in a note: 8 bytes of version, 8 of size, 8 of time; since Windows 10 (version 2) the path's length in
/// letters, then the path in UTF-16 with a zero at its end. Before that the path had 260 letters, padded with zeros.
fn old_path(note: &[u8]) -> Option<String> {
    let text = match note.first()? {
        1 => note.get(24..)?,
        2 => note.get(28..)?,
        _ => return None,
    };
    let units: Vec<u16> = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|u| *u != 0)
        .collect();
    String::from_utf16(&units).ok()
}

/// Whether two paths name one place; Windows does not tell large letters from small ones.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| {
        let p = p.to_string_lossy().to_lowercase().replace('/', "\\");
        p.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(p)
    };
    plain(a) == plain(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(version: u8, path: &str) -> Vec<u8> {
        let mut out = vec![version, 0, 0, 0, 0, 0, 0, 0];
        out.extend([7; 16]);
        let units: Vec<u16> = path.encode_utf16().chain([0]).collect();
        if version == 2 {
            out.extend((units.len() as u32).to_le_bytes());
        }
        out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        out
    }

    #[test]
    fn a_note_names_the_old_path() {
        for v in [1, 2] {
            let read = old_path(&note(v, "C:\\p\\\u{17e}.png"));
            assert_eq!(read.as_deref(), Some("C:\\p\\\u{17e}.png"));
        }
        assert_eq!(old_path(&note(3, "x")), None);
        assert_eq!(old_path(&[]), None);
        assert_eq!(old_path(&[2, 0, 0]), None);
    }

    #[test]
    fn the_new_note_that_names_the_file_is_its_item() {
        let d = crate::testutil::Scratch::new("bin-t", "new");
        let bin = [d.join("user"), d.join("other")];
        std::fs::create_dir(&bin[0]).unwrap();
        let put = |n: &str, p: &str| std::fs::write(bin[0].join(n), note(2, p)).unwrap();
        put("$IAAAAAA.png", r"C:\p\a.png");
        std::fs::write(bin[0].join("$RAAAAAA.png"), b"x").unwrap();
        let before = notes(&bin);
        assert_eq!(before.len(), 1);
        put("$IBBBBBB.png", r"C:\p\a.png");
        put("$ICCCCCC.png", r"C:\p\of another program.png");
        let id = new_item(&before, &notes(&bin), Path::new(r"c:\P\a.png")).unwrap();
        assert!(id.ends_with("$RBBBBBB.png"), "{id}");
        let none = new_item(&before, &notes(&bin), Path::new(r"C:\p\b.png"));
        assert_eq!(none, None);
        put("$IDDDDDD.png", r"C:\p\a.png");
        let two = new_item(&before, &notes(&bin), Path::new(r"C:\p\a.png"));
        assert_eq!(two, None, "two: not sure");
    }
}
