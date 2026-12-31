//! Save a copy as (T-079, D-145, DESIGN 18): the shown picture's bytes, unchanged, at a path the
//! user picks - never replacing a file (D-019) - and its undo / redo through the trash.

use std::path::{Path, PathBuf};

use crate::edit_undo::Stamp;
use crate::fileops;

/// A copy blik wrote: undo trashes it while it is unchanged, redo brings it back from the trash.
#[derive(Debug, Clone)]
pub struct Saved {
    pub path: PathBuf,
    pub stamp: Stamp,
    /// The trash item undo made (`fileops::trash_with_id`), for redo.
    pub trash_id: Option<fileops::TrashId>,
    /// Where its folder really was: a link can have that name later (D-529).
    home: Option<PathBuf>,
}

impl Saved {
    /// The copy that was just written at `path`.
    pub fn new(path: PathBuf) -> Result<Saved, String> {
        Ok(Saved {
            stamp: Stamp::at(&path)?,
            home: path.parent().and_then(crate::os::real_place),
            trash_id: None,
            path,
        })
    }

    fn at_home(&self) -> Result<(), String> {
        let dir = self.path.parent().unwrap_or(&self.path);
        crate::os::still_at(dir, self.home.as_deref())
    }
}

/// The name the picker starts with: the picture's own name, or a URL's last segment. A server chooses the latter, so only the
/// part after the last separator of either system counts, and a name that Windows reads as a drive or a stream, that a
/// terminal obeys, or that is a folder is none (T-574).
pub fn default_name(label: &str) -> String {
    let name = label.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = name.trim();
    let odd = |c: char| crate::say::acts(c) || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|');
    match name {
        "" | "." | ".." => "picture".to_string(),
        n if n.contains(odd) => "picture".to_string(),
        n => n.to_string(),
    }
}

/// `dest` as given when it has an extension; else with the one the bytes say (a controller
/// `/blob/<hash>` URL has none). Unknown bytes leave the name as typed.
pub fn with_extension(dest: &Path, bytes: &[u8]) -> PathBuf {
    if dest.extension().is_some() {
        return dest.to_path_buf();
    }
    match image::guess_format(bytes)
        .ok()
        .and_then(|f| f.extensions_str().first().copied())
    {
        Some(ext) => dest.with_extension(ext),
        None => dest.to_path_buf(),
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Write `bytes` at `dest` only if nothing is there (create_new, D-019), with the rights of the file `from`.
pub fn write_new(dest: &Path, bytes: &[u8], from: Option<&Path>) -> Result<Saved, String> {
    use std::io::Write;
    let mut f = crate::os::create_like(dest, from.as_slice()).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!("{} exists - pick another name", name_of(dest))
        } else {
            format!("{}: {e}", dest.display())
        }
    })?;
    let written = f.write_all(bytes).and_then(|()| crate::os::sync(&f));
    drop(f);
    if let Err(e) = written {
        // the cut file is this call's own; left there, it had the name of a whole one (T-622)
        crate::besteffort::remove_file(dest);
        return Err(format!("{}: {e}", dest.display()));
    }
    Saved::new(dest.to_path_buf())
}

/// Undo a save: the copy to the trash while it is as written; a copy changed since is kept.
pub fn undo(s: &Saved) -> Result<(String, Saved), String> {
    let name = name_of(&s.path);
    if !fileops::occupied(&s.path) {
        return Err(format!("{name} is gone already"));
    }
    s.at_home()?;
    match Stamp::at(&s.path) {
        Ok(now) if now == s.stamp => {
            let id = fileops::trash_with_id(&s.path)?;
            Ok((
                format!("undo: the copy {name} is in the trash (U brings it back)"),
                Saved {
                    trash_id: id,
                    ..s.clone()
                },
            ))
        }
        Ok(_) => Err(format!("{name} changed since it was saved - kept")),
        Err(e) => Err(e),
    }
}

/// Redo a save: the copy back from the trash.
pub fn redo(s: &Saved) -> Result<(String, Saved), String> {
    let name = name_of(&s.path);
    let id = s
        .trash_id
        .as_ref()
        .ok_or_else(|| format!("{name}: not found in the trash"))?;
    s.at_home()?;
    fileops::restore_trashed(id, &s.path)?;
    Ok((
        format!("redo: the copy {name} is back"),
        Saved::new(s.path.clone())?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-save-{name}-{}", std::process::id()));
        crate::testutil::remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_default_name_is_the_picture_s_own_or_a_url_s_last_segment() {
        assert_eq!(default_name("P1260112.JPG"), "P1260112.JPG");
        assert_eq!(default_name("abc123"), "abc123");
        assert_eq!(default_name(""), "picture");
        assert_eq!(default_name("?"), "picture");
    }

    #[test]
    fn a_name_without_an_extension_gets_the_one_the_bytes_say() {
        let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0];
        let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0, 0x10, b'J', b'F', b'I', b'F', 0];
        assert_eq!(
            with_extension(Path::new("/x/abc123"), &png),
            PathBuf::from("/x/abc123.png")
        );
        assert_eq!(
            with_extension(Path::new("/x/abc123"), &jpeg),
            PathBuf::from("/x/abc123.jpg")
        );
        // a typed extension stays, even when the bytes say otherwise; unknown bytes add none
        assert_eq!(
            with_extension(Path::new("/x/a.jpeg"), &png),
            PathBuf::from("/x/a.jpeg")
        );
        assert_eq!(
            with_extension(Path::new("/x/a"), b"hello"),
            PathBuf::from("/x/a")
        );
    }

    /// auditer e43bab34 (T-580): a page out of a private book was open to all.
    #[cfg(unix)]
    #[test]
    fn a_page_is_as_private_as_its_book() {
        let d = scratch("page");
        let book = d.join("b.cbz");
        crate::testutil::file_with_mode(&book, 0o600, b"x");
        let page = crate::Source::Archive {
            book: std::sync::Arc::new(book),
            entry: 0,
            name: "1.png".into(),
        };
        for (name, of) in [("a.png", page.clone()), ("b.png", page.turned(1.into()))] {
            write_new(&d.join(name), b"x", of.made_of()).unwrap();
            assert_eq!(crate::testutil::mode_of(&d.join(name)), 0o600, "{name}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// D-529: a saved copy goes and comes back in the folder it was saved in, not in one that has its name by then.
    #[cfg(unix)]
    #[test]
    fn a_saved_copy_stays_with_its_folder() {
        let d = scratch("home");
        let (dir, other) = (d.join("dir"), d.join("other"));
        for f in [&dir, &other] {
            std::fs::create_dir(f).unwrap();
        }
        let mut saved = write_new(&dir.join("a.png"), b"x", None).unwrap();
        saved.trash_id = Some(fileops::TrashId {
            at: d.join("no.trashinfo"),
            mark: String::new(),
        });
        std::fs::rename(&dir, d.join("away")).unwrap();
        std::os::unix::fs::symlink(&other, &dir).unwrap();
        std::fs::write(other.join("a.png"), b"y").unwrap();
        for said in [undo(&saved).unwrap_err(), redo(&saved).unwrap_err()] {
            assert!(said.contains("leads to another folder now"), "{said}");
        }
        assert_eq!(std::fs::read(other.join("a.png")).unwrap(), b"y");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_save_never_replaces_a_file() {
        let d = scratch("taken");
        let dest = d.join("a.png");
        let saved = write_new(&dest, b"first", None).unwrap();
        assert_eq!(saved.path, dest);
        let err = write_new(&dest, b"second", None).unwrap_err();
        assert!(err.contains("exists - pick another name"), "{err}");
        assert_eq!(std::fs::read(&dest).unwrap(), b"first");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn undo_keeps_a_copy_changed_since() {
        let d = scratch("changed");
        let dest = d.join("a.png");
        let saved = write_new(&dest, b"first", None).unwrap();
        std::fs::write(&dest, b"edited by someone, longer").unwrap();
        let err = undo(&saved).unwrap_err();
        assert!(err.contains("changed since it was saved - kept"), "{err}");
        assert!(dest.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// T-574: a server names its picture as it likes.
    #[test]
    fn a_name_from_a_server_stays_a_name() {
        assert_eq!(default_name("..\\..\\evil.jpg"), "evil.jpg");
        assert_eq!(default_name("C:\\Users\\a.jpg"), "a.jpg");
        assert_eq!(default_name("x/y.png"), "y.png");
        for odd in [
            "..",
            ".",
            "a/..",
            "C:a.jpg",
            "a.jpg:s",
            "a\u{1b}[2J.jpg",
            "a\nb.jpg",
            "x/",
        ] {
            assert_eq!(default_name(odd), "picture", "{odd:?}");
        }
    }
}
