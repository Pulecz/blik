//! A file that blik wrote, and whether it is still what blik wrote: asked before an undo deletes it for good (T-645, T-649).
//!
//! Where a disk keeps two times, that of the writing and that of the last change of any kind, they answer at once: a program can
//! set back only the first. A camera's card, a folder mounted over ssh and Windows show one time, so there the bytes decide.

use std::fs::File;
use std::hash::Hasher;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How much of a file is read at once.
const BLOCK: usize = 256 * 1024;

/// A file as blik left it.
#[derive(Debug, Clone)]
pub struct Written {
    path: PathBuf,
    look: Look,
    bytes: Bytes,
}

/// What tells the file's bytes apart from others, for a disk whose times do not.
#[derive(Debug, Clone)]
enum Bytes {
    /// It is a copy of this file.
    Of(PathBuf),
    /// Their checksum; none where the times tell.
    Sum(Option<u64>),
}

/// What the disk says of a file. Its number is not in it: a folder mounted over ssh gets those from the mount, which may give a
/// file another one later.
#[derive(Debug, Clone, PartialEq)]
struct Look {
    file: bool,
    len: u64,
    written: SystemTime,
    /// The time of its last change of any kind, where the disk is known to keep one.
    changed: Option<(i64, i64)>,
}

/// What became of a [`Written`] file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Now {
    AsWritten,
    Changed,
    /// Why nobody can tell.
    Unknown(String),
}

impl Written {
    /// `path`, which blik just made as a copy of `original`.
    pub fn copy(path: PathBuf, original: &Path) -> io::Result<Written> {
        Ok(Written {
            look: Look::at(&path)?,
            bytes: Bytes::Of(original.to_path_buf()),
            path,
        })
    }

    /// `path`, which blik just made of something else. Where only the bytes can tell a later save, it is read once more, so this
    /// is no call for the window's thread.
    pub fn new(path: PathBuf) -> io::Result<Written> {
        let look = Look::at(&path)?;
        let sum = match look.changed {
            Some(_) => None,
            None => Some(sum_of(&path)?),
        };
        Ok(Written {
            look,
            bytes: Bytes::Sum(sum),
            path,
        })
    }

    /// A file that is nowhere, for a test that only needs its name.
    #[cfg(test)]
    pub fn gone(path: PathBuf) -> Written {
        Written {
            look: Look {
                file: true,
                len: 0,
                written: SystemTime::UNIX_EPOCH,
                changed: None,
            },
            bytes: Bytes::Sum(None),
            path,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// When it was written.
    pub fn time(&self) -> SystemTime {
        self.look.written
    }

    /// Whether it is still what blik wrote. Reads the file where the disk's times do not tell, and its original. Between this and
    /// what the caller does next a moment stays, which no system closes for a name.
    pub fn now(&self) -> Now {
        let look = match Look::at(&self.path) {
            Ok(look) => look,
            Err(e) => return Now::Unknown(e.to_string()),
        };
        if look != self.look {
            return Now::Changed;
        }
        let same = match &self.bytes {
            _ if look.changed.is_some() => return Now::AsWritten,
            Bytes::Of(original) => self.is_copy_of(original),
            Bytes::Sum(Some(sum)) => sum_of(&self.path)
                .map(|now| now == *sum)
                .map_err(|e| e.to_string()),
            Bytes::Sum(None) => Err("nothing is known of its bytes".to_string()),
        };
        if Look::at(&self.path).ok() != Some(look) {
            // saved while it was read
            return Now::Changed;
        }
        match same {
            Ok(true) => Now::AsWritten,
            Ok(false) => Now::Changed,
            Err(why) => Now::Unknown(why),
        }
    }

    /// Whether the original still has the same bytes: then nothing is lost with the copy, whoever wrote it last.
    fn is_copy_of(&self, original: &Path) -> Result<bool, String> {
        let gone = |e: io::Error| format!("its original cannot be read ({e})");
        let (of, was) = crate::os::open_regular(original).map_err(gone)?;
        let copy = crate::os::open_no_link(&self.path).map_err(|e| e.to_string())?;
        let itself = copy
            .metadata()
            .is_ok_and(|m| crate::os::same_file(&m, &was));
        if itself {
            return Err("its original is the same file by now".to_string());
        }
        let same = was.len() == self.look.len && same_bytes(&copy, &of).map_err(gone)?;
        if !same && was.modified().is_ok_and(|t| t > self.look.written) {
            return Err("its original was changed".to_string());
        }
        Ok(same)
    }
}

impl Look {
    fn at(path: &Path) -> io::Result<Look> {
        let m = path.symlink_metadata()?;
        #[cfg(unix)]
        let changed = keeps_two_times(path).then(|| {
            use std::os::unix::fs::MetadataExt;
            (m.ctime(), m.ctime_nsec())
        });
        #[cfg(windows)]
        let changed = None;
        Ok(Look {
            file: m.is_file(),
            len: m.len(),
            written: m.modified()?,
            changed,
        })
    }
}

/// Whether the disk of `path` is known to keep the time of a file's last change beside that of its writing. One that is not known
/// costs only the reading of the file.
#[cfg(unix)]
pub(crate) fn keeps_two_times(path: &Path) -> bool {
    #[cfg(test)]
    if path.iter().any(|part| part == crate::testutil::CARD) {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        // `linux/magic.h`, ZFS' own and bcachefs' own. Nothing that lies on another PC, whose disk may be a card
        const KNOWN: [u32; 8] = [
            0xef53,      // ext2, ext3, ext4
            0x9123_683e, // btrfs
            0x5846_5342, // xfs
            0xf2f5_2010, // f2fs
            0xca45_1a4e, // bcachefs
            0x2fc1_2fc1, // ZFS
            0x0102_1994, // tmpfs
            0x794c_7630, // overlayfs
        ];
        crate::watch::fs_type(path).is_ok_and(|kind| KNOWN.contains(&kind))
    }
    #[cfg(not(target_os = "linux"))]
    false
}

/// Tells two contents of one file apart, within this run of blik.
fn sum_of(path: &Path) -> io::Result<u64> {
    let mut file = crate::os::open_no_link(path)?;
    let mut sum = std::collections::hash_map::DefaultHasher::new();
    let mut block = Vec::with_capacity(BLOCK);
    loop {
        block.clear();
        Read::by_ref(&mut file)
            .take(BLOCK as u64)
            .read_to_end(&mut block)?;
        if block.is_empty() {
            return Ok(sum.finish());
        }
        sum.write(&block);
    }
}

fn same_bytes(a: &File, b: &File) -> io::Result<bool> {
    let mut a = BufReader::with_capacity(BLOCK, a);
    let mut b = BufReader::with_capacity(BLOCK, b);
    loop {
        let (x, y) = (a.fill_buf()?, b.fill_buf()?);
        let n = x.len().min(y.len());
        if n == 0 {
            return Ok(x.len() == y.len());
        }
        if x[..n] != y[..n] {
            return Ok(false);
        }
        a.consume(n);
        b.consume(n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{save_under_the_old_time, Scratch, CARD};

    /// A folder on a disk that keeps two times, and one on a disk that keeps one.
    fn disks(name: &str) -> (Scratch, [PathBuf; 2]) {
        let d = Scratch::new("written", name);
        let card = d.join(CARD);
        std::fs::create_dir(&card).unwrap();
        let both = [d.to_path_buf(), card];
        (d, both)
    }

    /// auditer d3a417fe (T-649): a save of as many bytes under the old time.
    #[test]
    fn a_save_under_the_old_time_is_seen_on_every_disk() {
        let (_d, disks) = disks("old-time");
        for dir in &disks {
            let (original, copy) = (dir.join("a.jpg"), dir.join("b.jpg"));
            let long: Vec<u8> = (0..BLOCK * 2 + 9).map(|n| (n % 251) as u8).collect();
            for bytes in [&b"short"[..], &long] {
                std::fs::write(&original, bytes).unwrap();
                std::fs::write(&copy, bytes).unwrap();
                let both = [
                    Written::copy(copy.clone(), &original).unwrap(),
                    Written::new(copy.clone()).unwrap(),
                ];
                for w in &both {
                    assert_eq!(w.now(), Now::AsWritten, "{w:?}");
                }
                save_under_the_old_time(&copy);
                for w in &both {
                    assert_eq!(w.now(), Now::Changed, "{w:?}");
                }
            }
        }
    }

    /// One byte at the end of a block, in the middle of the next and at the end of the file.
    #[test]
    fn one_other_byte_is_enough() {
        let (_d, [_, card]) = disks("one-byte");
        let (original, copy) = (card.join("a.jpg"), card.join("b.jpg"));
        let bytes = vec![7; BLOCK * 2 + 9];
        std::fs::write(&original, &bytes).unwrap();
        std::fs::write(&copy, &bytes).unwrap();
        let time = filetime::FileTime::from_last_modification_time(&copy.metadata().unwrap());
        let both = [
            Written::copy(copy.clone(), &original).unwrap(),
            Written::new(copy.clone()).unwrap(),
        ];
        for at in [0, BLOCK - 1, BLOCK + 5, bytes.len() - 1] {
            let mut other = bytes.clone();
            other[at] = 8;
            std::fs::write(&copy, &other).unwrap();
            filetime::set_file_mtime(&copy, time).unwrap();
            assert!(both.iter().all(|w| w.now() == Now::Changed), "{at}");
        }
    }

    /// Without its original, or when that is another file by now, a copy on a card may be the last one there is.
    #[test]
    fn a_copy_that_nothing_vouches_for_is_unknown() {
        let (_d, [_, card]) = disks("unknown");
        let (original, copy) = (card.join("a.jpg"), card.join("b.jpg"));
        let unknown = |w: &Written| match w.now() {
            Now::Unknown(why) => why,
            other => panic!("{other:?}"),
        };
        std::fs::write(&original, b"one").unwrap();
        std::fs::write(&copy, b"one").unwrap();
        let w = Written::copy(copy.clone(), &original).unwrap();
        // written later, so nobody knows whose bytes are the old ones
        std::fs::write(&original, b"two").unwrap();
        let later = filetime::FileTime::from_unix_time(4_000_000_000, 0);
        filetime::set_file_mtime(&original, later).unwrap();
        assert!(unknown(&w).contains("was changed"));
        std::fs::remove_file(&original).unwrap();
        assert!(unknown(&w).contains("cannot be read"));
        // a real card has no links
        #[cfg(unix)]
        if std::os::unix::fs::symlink(&copy, &original).is_ok() {
            assert!(unknown(&w).contains("same file"));
        }
        assert_eq!(std::fs::read(&copy).unwrap(), b"one");
    }
}
