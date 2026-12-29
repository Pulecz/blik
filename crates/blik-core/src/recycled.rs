//! Which item of the Windows Recycle Bin a deleted file became (T-546), so that undo finds it at once. Each drive keeps
//! `$Recycle.Bin/<user>/`: the file as `$Rxxxxxx.png`, and beside it a note `$Ixxxxxx.png` with its old path. What a
//! drive's bin takes is asked of the system (`drive`); all else reads folders and files, and is tested on Linux too.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A drive's bin: where the drive begins, and how many bytes it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bin {
    pub drive: PathBuf,
    pub most: u64,
}

/// A file on its way into the bin.
#[cfg(windows)]
pub struct File {
    /// Its name in its real folder, as the shell writes it into the note.
    pub at: PathBuf,
    pub size: u64,
    pub bin: Bin,
}

#[cfg(windows)]
impl File {
    /// `path`, if its drive has a bin that takes it. `bins`: what was asked before, by folder.
    pub fn of(
        path: &Path,
        bins: &mut HashMap<PathBuf, Result<(PathBuf, Bin), String>>,
    ) -> Result<File, String> {
        let whole = std::path::absolute(path).map_err(|e| e.to_string())?;
        let (Some(folder), Some(name)) = (whole.parent(), whole.file_name()) else {
            return Err("no file name".into());
        };
        let ask = || {
            let real = folder.canonicalize().map_err(|e| e.to_string())?;
            let real = without_prefix(&real);
            let bin = drive::bin_of(&real)?;
            Ok((real, bin))
        };
        let (real, bin) = bins
            .entry(folder.to_path_buf())
            .or_insert_with(ask)
            .clone()?;
        let size = whole.symlink_metadata().map_err(|e| e.to_string())?.len();
        if size > bin.most {
            let (drive, mb) = (bin.drive.display(), bin.most >> 20);
            return Err(format!("larger than the Recycle Bin of {drive}, {mb} MB"));
        }
        let at = real.join(name);
        Ok(File { at, size, bin })
    }
}

/// Files as calls of the shell, in their order; of each its drive's bin and its size. A call has files of one drive, `at_once`
/// at most, and together they take half of the bin at most: Windows holds the sum against the bin and asks about "an unknown
/// error" when it does not fit (T-630). A file larger than that goes alone.
#[cfg(any(windows, test))]
pub fn calls<'a>(
    files: impl Iterator<Item = (&'a Bin, u64)>,
    at_once: usize,
) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut open: Option<(&Bin, u64)> = None;
    for (i, (bin, size)) in files.enumerate() {
        match (&mut open, out.last_mut()) {
            (Some((of, sum)), Some(call))
                if *of == bin && call.len() < at_once && *sum + size <= bin.most / 2 =>
            {
                *sum += size;
                call.end = i + 1;
            }
            _ => {
                open = Some((bin, size));
                out.push(i..i + 1);
            }
        }
    }
    out
}

/// A path as people write it: `canonicalize` puts `\\?\` before it, which the shell does not take.
#[cfg(any(windows, test))]
fn without_prefix(p: &Path) -> PathBuf {
    let Some(rest) = p.to_str().and_then(|t| t.strip_prefix(r"\\?\")) else {
        return p.to_path_buf();
    };
    match rest.strip_prefix(r"UNC\") {
        Some(share) => format!(r"\\{share}").into(),
        None if rest.as_bytes().get(1) == Some(&b':') => rest.into(),
        None => p.to_path_buf(),
    }
}

/// What the system and its registry say about a drive.
#[cfg(windows)]
mod drive {
    use super::Bin;
    use crate::link::registry;
    use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
    use std::path::{Path, PathBuf};
    use std::ptr::null_mut;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetVolumePathNameW(path: *const u16, top: *mut u16, letters: u32) -> i32;
        fn GetDriveTypeW(top: *const u16) -> u32;
        fn GetVolumeNameForVolumeMountPointW(top: *const u16, name: *mut u16, letters: u32) -> i32;
        fn GetDiskFreeSpaceExW(
            top: *const u16,
            free: *mut u64,
            all: *mut u64,
            all_free: *mut u64,
        ) -> i32;
    }
    /// A disk that stays. Sticks and shares have no bin.
    const FIXED: u32 = 3;
    const BINS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume";
    const RULES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";

    /// The bin for what lies in `folder`, a real one, or why there is none.
    pub fn bin_of(folder: &Path) -> Result<Bin, String> {
        let wide = |p: &Path| -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() };
        let at = wide(folder);
        let mut top = vec![0u16; at.len().max(64) + 8];
        let mut id = [0u16; 64];
        let mut size = 0u64;
        // SAFETY: the path ends in a zero and the call is told how many letters `top` has
        let found = unsafe { GetVolumePathNameW(at.as_ptr(), top.as_mut_ptr(), top.len() as u32) };
        if found == 0 {
            let e = std::io::Error::last_os_error();
            return Err(format!("Windows does not say on which drive it is: {e}"));
        }
        // SAFETY: `top` ends in a zero, the call wrote it; `id` is as long as the call is told, and what is not wanted of the
        // sizes is null, which the call allows
        let kind = unsafe {
            GetVolumeNameForVolumeMountPointW(top.as_ptr(), id.as_mut_ptr(), id.len() as u32);
            GetDiskFreeSpaceExW(top.as_ptr(), null_mut(), &mut size, null_mut());
            GetDriveTypeW(top.as_ptr())
        };
        let end = top.iter().position(|c| *c == 0).unwrap_or(top.len());
        let drive = PathBuf::from(std::ffi::OsString::from_wide(&top[..end]));
        if kind != FIXED {
            return Err(format!("{} has no Recycle Bin", drive.display()));
        }
        let id = String::from_utf16_lossy(&id);
        let id = id
            .find('{')
            .zip(id.find('}'))
            .map_or("", |(a, b)| &id[a..=b]);
        let key = format!(r"{BINS}\{id}");
        let ruled = [registry::USER, registry::ALL]
            .iter()
            .any(|root| registry::number(*root, RULES, "NoRecycleFiles") == Some(1));
        if ruled || registry::number(registry::USER, &key, "NukeOnDelete") == Some(1) {
            return Err(format!(
                "the Recycle Bin of {} is switched off",
                drive.display()
            ));
        }
        let most = registry::number(registry::USER, &key, "MaxCapacity");
        Ok(Bin {
            most: most.map_or(super::usual(size), |mb| u64::from(mb) << 20),
            drive,
        })
    }
}

/// How much the bin of a drive of `size` bytes takes until the Explorer has written its number: a tenth of the first 40 GiB,
/// a twentieth of the rest.
#[cfg(any(windows, test))]
fn usual(size: u64) -> u64 {
    let first = size.min(40 << 30);
    first / 10 + (size - first) / 20
}

/// The bins of the drives that hold `paths` (whole paths); those of other users cannot be read and stay empty.
#[cfg(windows)]
pub fn bins(paths: &[PathBuf]) -> Vec<PathBuf> {
    let drives: HashSet<&Path> = paths.iter().filter_map(|p| p.ancestors().last()).collect();
    let users = drives
        .iter()
        .filter_map(|d| std::fs::read_dir(d.join("$Recycle.Bin")).ok());
    users.flatten().flatten().map(|e| e.path()).collect()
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

/// The deleted file that each of `paths` became: the one note that was not there before and names it. None when that is not
/// sure, and for a path that comes a second time.
pub fn new_items(
    before: &HashSet<PathBuf>,
    after: &HashSet<PathBuf>,
    paths: &[PathBuf],
) -> Vec<Option<PathBuf>> {
    let mut named: HashMap<String, Vec<&PathBuf>> = HashMap::new();
    for note in after.difference(before) {
        let text = crate::os::read_file(note).ok();
        if let Some(old) = text.and_then(|b| old_path(&b)) {
            named.entry(plain(Path::new(&old))).or_default().push(note);
        }
    }
    let item = |p: &PathBuf| match named.remove(&plain(p))?[..] {
        [note] => beside(note, "$I", "$R"),
        _ => None,
    };
    paths.iter().map(item).collect()
}

/// The note of a deleted file.
#[cfg(any(windows, test))]
pub fn note_of(file: &Path) -> Option<PathBuf> {
    beside(file, "$R", "$I")
}

fn beside(at: &Path, from: &str, to: &str) -> Option<PathBuf> {
    let rest = at.file_name()?.to_str()?.strip_prefix(from)?;
    Some(at.with_file_name(format!("{to}{rest}")))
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

/// A path to compare: Windows does not tell large letters from small ones.
fn plain(p: &Path) -> String {
    let p = p.to_string_lossy().to_lowercase().replace('/', "\\");
    p.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(p)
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

    /// The shell holds a call's files together against the bin (T-630).
    #[test]
    fn a_call_never_fills_more_than_half_of_a_bin() {
        let bin = |drive: &str| Bin {
            drive: drive.into(),
            most: 100,
        };
        let (c, d) = (bin("C:"), bin("D:"));
        let sizes = [20, 30, 1, 60, 10, 90, 100, 49].map(|n| (&c, n));
        let went = calls(sizes.into_iter(), 100);
        assert_eq!(went, [0..2, 2..3, 3..4, 4..5, 5..6, 6..7, 7..8]);
        let small = [(&c, 1), (&c, 1), (&c, 1), (&d, 1), (&c, 1)];
        assert_eq!(calls(small.into_iter(), 100), [0..3, 3..4, 4..5]);
        assert_eq!(calls(small.into_iter(), 2), [0..2, 2..3, 3..4, 4..5]);
        assert!(calls([].into_iter(), 2).is_empty());
    }

    #[test]
    fn a_real_folder_loses_the_prefix_the_shell_does_not_take() {
        let plain = |p: &str| without_prefix(Path::new(p)).to_string_lossy().into_owned();
        assert_eq!(plain(r"\\?\C:\a b"), r"C:\a b");
        assert_eq!(plain(r"\\?\UNC\nas\p"), r"\\nas\p");
        assert_eq!(plain(r"C:\a"), r"C:\a");
        assert_eq!(plain(r"\\?\Volume{1}\a"), r"\\?\Volume{1}\a");
        assert_eq!(usual(100 << 30), (4 << 30) + (3 << 30));
        assert_eq!(usual(0), 0);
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
        put("$IEEEEEE.jpg", r"C:\p\c.jpg");
        let ask = |paths: &[&str]| {
            let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
            let name = |p: PathBuf| p.file_name().unwrap().to_string_lossy().into_owned();
            let items = new_items(&before, &notes(&bin), &paths);
            items.into_iter().map(|i| i.map(name)).collect::<Vec<_>>()
        };
        let (a, c) = (Some("$RBBBBBB.png".into()), Some("$REEEEEE.jpg".into()));
        let asked = [r"C:\p\c.jpg", r"C:\p\b.png", r"c:\P\a.png", r"C:\p\a.png"];
        assert_eq!(ask(&asked), [c, None, a, None], "each in its place, once");
        put("$IDDDDDD.png", r"C:\p\a.png");
        assert_eq!(ask(&[r"C:\p\a.png"]), [None], "two: not sure");
        let note = note_of(&bin[0].join("$RBBBBBB.png"));
        assert_eq!(note, Some(bin[0].join("$IBBBBBB.png")));
        assert_eq!(note_of(Path::new(r"other.png")), None);
    }
}
