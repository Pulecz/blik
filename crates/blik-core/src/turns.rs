//! A list that says how a picture is shown (T-553, DESIGN 48): the line `#BLIK-VIEW turn=90 mirror=1` before an item,
//! and what becomes of that turn when a write puts it into the file.

use std::collections::HashMap;
use std::path::Path;

use crate::edit::Orient;
use crate::playlist::ItemId;

/// The comment that turns the next item; every other `#` line is a comment.
pub const WORD: &str = "#BLIK-VIEW";

/// One item of a list file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListLine {
    /// A path or a URL, as it stands in the file.
    pub target: String,
    pub turn: Orient,
}

/// The items of a list file (`loadlist`, `--playlist`): one per line, blank lines and `#` comments (`#EXTM3U`)
/// skipped. A `#BLIK-VIEW` that blik does not understand is an error: the picture would be shown wrong. So is an
/// address blik does not open, or a place that is not the user's own (T-565); `folder` is the list's.
pub fn list_lines(text: &str, folder: &Path) -> Result<Vec<ListLine>, String> {
    let mut out = Vec::new();
    let mut turn = Orient::IDENTITY;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        let mut words = line.split_whitespace();
        if words.next() == Some(WORD) {
            turn = view(words).map_err(|e| format!("line {}: {WORD} {e}", n + 1))?;
        } else if !line.is_empty() && !line.starts_with('#') {
            crate::source::may_name(line, folder).map_err(|e| format!("line {}: {e}", n + 1))?;
            out.push(ListLine {
                target: line.to_string(),
                turn: std::mem::replace(&mut turn, Orient::IDENTITY),
            });
        }
    }
    Ok(out)
}

/// The words after `#BLIK-VIEW`: mirrored first, then turned clockwise, as [`Orient`] has it.
fn view<'a>(words: impl Iterator<Item = &'a str>) -> Result<Orient, String> {
    let mut turn = Orient::IDENTITY;
    for word in words {
        match word.split_once('=') {
            Some(("turn", v)) => {
                turn.quarters = match v {
                    "0" => 0,
                    "90" => 1,
                    "180" => 2,
                    "270" => 3,
                    _ => return Err(format!("turn={v}: 0, 90, 180 or 270")),
                }
            }
            Some(("mirror", v)) => {
                turn.flip = match v {
                    "0" => false,
                    "1" => true,
                    _ => return Err(format!("mirror={v}: 0 or 1")),
                }
            }
            _ => return Err(format!("{word}: turn= and mirror= only")),
        }
    }
    Ok(turn)
}

/// The turns that writes to disk took over. A write puts what is seen into the file, so the item loses its turn;
/// undoing the write gives it back, doing it again takes it once more. Undo and redo run last in, first out, so
/// each item's own stack is enough.
#[derive(Debug, Default)]
pub struct Turns {
    before: HashMap<ItemId, Vec<Orient>>,
    after: HashMap<ItemId, Vec<Orient>>,
}

impl Turns {
    /// `id`, shown with `turn`, was written. It is shown as its file is from now on.
    pub fn written(&mut self, id: ItemId, turn: Orient) {
        self.after.remove(&id);
        self.before.entry(id).or_default().push(turn);
    }

    /// A write of `id` came undone while it was shown with `now`: the turn it had before the write. `None` when the
    /// write is older than the list.
    pub fn undone(&mut self, id: ItemId, now: Orient) -> Option<Orient> {
        let back = self.before.get_mut(&id)?.pop()?;
        self.after.entry(id).or_default().push(now);
        Some(back)
    }

    /// The write of `id` was done again.
    pub fn redone(&mut self, id: ItemId, now: Orient) -> Option<Orient> {
        let then = self.after.get_mut(&id)?.pop()?;
        self.before.entry(id).or_default().push(now);
        Some(then)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Result<Vec<ListLine>, String> {
        list_lines(text, Path::new("/p"))
    }

    /// auditer 046d7642, 52de2305: every scheme but http and https became a file's name, and libmpv opened it.
    #[test]
    fn an_address_blik_does_not_open_is_an_error() {
        for bad in [
            "smb://h/a.mp4",
            "edl://%5%a.mkv",
            "av://v4l2:/dev/video0",
            "file:///etc/x",
            "FTP://h/a",
        ] {
            let why = lines(&format!("a.jpg\n{bad}")).unwrap_err();
            assert!(why.starts_with("line 2: ") && why.contains("http"), "{why}");
        }
        assert_eq!(
            lines("x:/a.jpg\n./x://a.jpg\nHTTPS://h/a\na b://c.jpg")
                .unwrap()
                .len(),
            4
        );
    }

    fn turned(flip: bool, quarters: u8) -> Orient {
        Orient { flip, quarters }
    }

    #[test]
    fn a_view_line_is_for_the_next_item_only() {
        let text = "#EXTM3U\n\n#BLIK-VIEW turn=90 mirror=1\n# a note\n  /p/a b.jpg  \nhttp://h/blob/1\n#BLIK-VIEW turn=270\n/p/c.jpg\n#BLIK-VIEW mirror=1\n";
        let got = lines(text).unwrap();
        let want = [
            ("/p/a b.jpg", turned(true, 1)),
            ("http://h/blob/1", Orient::IDENTITY),
            ("/p/c.jpg", turned(false, 3)),
        ];
        let got: Vec<_> = got.iter().map(|l| (l.target.as_str(), l.turn)).collect();
        assert_eq!(got, want);
        // an item's own line, the later one counts whole
        let two = lines("#BLIK-VIEW turn=90 mirror=1\n#BLIK-VIEW turn=180\na.jpg").unwrap();
        assert_eq!(two[0].turn, turned(false, 2));
        assert_eq!(
            lines("#BLIK-VIEW\na.jpg").unwrap()[0].turn,
            turned(false, 0)
        );
    }

    #[test]
    fn a_view_line_with_a_mistake_names_it() {
        for (line, says) in [
            (
                "#BLIK-VIEW turn=45",
                "line 2: #BLIK-VIEW turn=45: 0, 90, 180 or 270",
            ),
            (
                "#BLIK-VIEW mirror=yes",
                "line 2: #BLIK-VIEW mirror=yes: 0 or 1",
            ),
            (
                "#BLIK-VIEW zoom=2",
                "line 2: #BLIK-VIEW zoom=2: turn= and mirror= only",
            ),
            (
                "#BLIK-VIEW 90",
                "line 2: #BLIK-VIEW 90: turn= and mirror= only",
            ),
        ] {
            assert_eq!(lines(&format!("a.jpg\n{line}\nb.jpg")).unwrap_err(), says);
        }
        // another word that begins the same is a comment
        assert_eq!(lines("#BLIK-VIEWS turn=45\nb.jpg").unwrap().len(), 1);
    }

    #[test]
    fn a_write_takes_the_turn_and_undo_gives_it_back() {
        let (t, none) = (turned(true, 1), Orient::IDENTITY);
        let mut turns = Turns::default();
        turns.written(7, t);
        turns.written(7, none);
        assert_eq!(
            turns.undone(7, none),
            Some(none),
            "the second write took over nothing"
        );
        assert_eq!(turns.undone(7, none), Some(t));
        assert_eq!(turns.undone(7, t), None, "an older write than the list");
        assert_eq!(turns.redone(7, t), Some(none));
        assert_eq!(turns.undone(7, none), Some(t));
        turns.written(7, t);
        assert_eq!(turns.redone(7, none), None, "a new write ends the redo");
        assert_eq!(turns.undone(8, none), None);
    }
}
