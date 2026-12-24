//! The words of a command line, told apart into flags and names (T-563, D-462).
//!
//! `blik *` in a stranger's folder hands blik names somebody else chose. One that begins with `-` must not become a flag:
//! a name that stands in the folder is refused with a way out, and after `--` every word is a name.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// One word of a command line.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Word {
    /// `--name`, `-n`, or `--name=value` with its value apart.
    Flag(String, Option<OsString>),
    /// A file, a folder or an address. `-` is one too: what a flag's own rule makes of it is that flag's affair.
    Name(OsString),
}

/// The words not read yet.
pub(crate) struct Words {
    rest: std::vec::IntoIter<OsString>,
    names_only: bool,
}

impl Words {
    pub(crate) fn new(words: Vec<OsString>) -> Words {
        Words {
            rest: words.into_iter(),
            names_only: false,
        }
    }

    /// The next word, or why the line cannot be read. Nothing after the last.
    pub(crate) fn next(&mut self) -> Result<Option<Word>, String> {
        loop {
            let Some(word) = self.rest.next() else {
                return Ok(None);
            };
            if self.names_only || !begins_like_a_flag(&word) {
                return Ok(Some(Word::Name(word)));
            }
            if word == "--" && !stands_here(&word) {
                self.names_only = true;
                continue;
            }
            if stands_here(&word) {
                let name = word.to_string_lossy();
                return Err(format!(
                    "'{name}' reads as a flag, and a file here has that name: put -- before the names \
                     (blik -- *), or ./ before this one"
                ));
            }
            return flag(&word).map(Some);
        }
    }

    /// The value of a flag spelled in two words.
    pub(crate) fn value(&mut self) -> Option<OsString> {
        self.rest.next()
    }

    /// The value of `flag`, as text.
    pub(crate) fn text(&mut self, flag: &str) -> Result<String, String> {
        let value = self
            .value()
            .ok_or_else(|| format!("{flag} needs a value"))?;
        text(flag, value)
    }

    /// The next flag of a command that knows no `--name=value`; the names before it go to `names`.
    pub(crate) fn flag_after(
        &mut self,
        names: &mut Vec<PathBuf>,
    ) -> Result<Option<String>, String> {
        while let Some(word) = self.next()? {
            match word {
                Word::Name(n) => names.push(PathBuf::from(n)),
                Word::Flag(flag, None) => return Ok(Some(flag)),
                Word::Flag(flag, Some(v)) => return Err(unknown(&flag, Some(&v))),
            }
        }
        Ok(None)
    }

    /// Everything not read yet as it stands, for a command that tells its one word apart itself.
    pub(crate) fn rest_as_text(&mut self) -> Vec<String> {
        let text = |w: OsString| w.to_string_lossy().into_owned();
        self.rest.by_ref().map(text).collect()
    }

    /// Whether `--` was read.
    pub(crate) fn names_only(&self) -> bool {
        self.names_only
    }
}

/// `value` as text, or a refusal that names the flag.
pub(crate) fn text(flag: &str, value: OsString) -> Result<String, String> {
    value
        .into_string()
        .map_err(|v| format!("{flag}: {} is not UTF-8", v.to_string_lossy()))
}

fn begins_like_a_flag(word: &OsStr) -> bool {
    let bytes = blik_core::os::bytes(word);
    bytes.len() > 1 && bytes[0] == b'-'
}

/// The shell's `*` gives names of this folder only, and each of them stands in it.
pub(crate) fn stands_here(word: &OsStr) -> bool {
    Path::new(word).symlink_metadata().is_ok()
}

fn flag(word: &OsStr) -> Result<Word, String> {
    let bytes = blik_core::os::bytes(word);
    let equals = bytes.iter().position(|b| *b == b'=');
    let (name, value) = match equals.filter(|_| bytes.starts_with(b"--")) {
        Some(at) => (&bytes[..at], Some(&bytes[at + 1..])),
        None => (bytes, None),
    };
    let unknown = || format!("unknown flag '{}'", word.to_string_lossy());
    let name = std::str::from_utf8(name).map_err(|_| unknown())?;
    let value = match value {
        Some(v) => Some(blik_core::os::name_of(v.to_vec()).ok_or_else(unknown)?),
        None => None,
    };
    Ok(Word::Flag(name.to_string(), value))
}

/// The refusal of a flag nobody knows, as it was typed.
pub(crate) fn unknown(name: &str, value: Option<&OsStr>) -> String {
    match value {
        Some(v) => format!("unknown flag '{name}={}'", v.to_string_lossy()),
        None => format!("unknown flag '{name}'"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &[&str]) -> Result<Vec<Word>, String> {
        let mut w = Words::new(words.iter().map(OsString::from).collect());
        let mut out = Vec::new();
        while let Some(word) = w.next()? {
            out.push(word);
        }
        Ok(out)
    }

    fn flag(name: &str, value: Option<&str>) -> Word {
        Word::Flag(name.into(), value.map(OsString::from))
    }

    fn name(n: &str) -> Word {
        Word::Name(n.into())
    }

    #[test]
    fn flags_stand_anywhere_and_end_at_two_dashes() {
        assert_eq!(
            read(&["a.jpg", "--grid", "--keys=mpv=1", "-", "-r"]).unwrap(),
            [
                name("a.jpg"),
                flag("--grid", None),
                flag("--keys", Some("mpv=1")),
                name("-"),
                flag("-r", None),
            ]
        );
        assert_eq!(
            read(&["-v", "--", "--grid", "--", "-r"]).unwrap(),
            [flag("-v", None), name("--grid"), name("--"), name("-r")]
        );
        // a single dash takes no value
        assert_eq!(read(&["-o=x"]).unwrap(), [flag("-o=x", None)]);
    }

    #[cfg(unix)]
    #[test]
    fn a_name_of_any_bytes_is_a_name() {
        use std::os::unix::ffi::OsStringExt;
        let odd = OsString::from_vec(b"/p/\xff.jpg".to_vec());
        let mut w = Words::new(vec![
            odd.clone(),
            OsString::from_vec(b"--config=/p/\xff".to_vec()),
        ]);
        assert_eq!(w.next().unwrap(), Some(Word::Name(odd)));
        let value = OsString::from_vec(b"/p/\xff".to_vec());
        assert_eq!(
            w.next().unwrap(),
            Some(Word::Flag("--config".into(), Some(value)))
        );
        let mut w = Words::new(vec![OsString::from_vec(b"--\xff".to_vec())]);
        assert!(w.next().unwrap_err().contains("unknown flag"));
    }
}
