//! A menu that a controller opens on a tile (T-552, DESIGN 49): its lines from a file, what the typed
//! words leave of them, the marked one, and the answer. The front end draws it.

/// The most lines of one menu.
pub const MOST: usize = 5000;
/// The most bytes of a line's KEY.
pub const KEY_MOST: usize = 64;
/// The most characters of a line's TEXT, of its NOTE and of the TITLE.
pub const TEXT_MOST: usize = 200;
pub const NOTE_MOST: usize = 20;
pub const TITLE_MOST: usize = 80;
/// The largest file: every line at its longest, four bytes a character.
pub const FILE_MOST: u64 = (MOST * (KEY_MOST + 4 * (TEXT_MOST + NOTE_MOST) + 4)) as u64;

/// One line: an entry, or with an empty `key` a heading over the entries after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub text: String,
    /// Grey at the right.
    pub note: String,
    /// `text` in lower case, what the typed words are looked for in.
    low: String,
}

impl Entry {
    pub fn is_heading(&self) -> bool {
        self.key.is_empty()
    }
}

/// An open menu.
#[derive(Debug, Clone)]
pub struct Menu {
    pub id: String,
    pub title: String,
    entries: Vec<Entry>,
    /// The lines that show, as indices into `entries`.
    shown: Vec<usize>,
    /// The entries among them, as indices into `shown`, and which of these is marked.
    picks: Vec<usize>,
    on: usize,
}

impl Menu {
    /// `text` is the file's: one `KEY<TAB>TEXT<TAB>NOTE` a line, the NOTE and its tab may be missing. An
    /// error names the line.
    pub fn parse(id: &str, title: &str, text: &str) -> Result<Menu, String> {
        if title.is_empty()
            || title.chars().count() > TITLE_MOST
            || title.chars().any(char::is_control)
        {
            return Err(format!(
                "a title is 1 .. {TITLE_MOST} characters on one line"
            ));
        }
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut entries = Vec::new();
        for (i, line) in text.lines().enumerate() {
            if i == MOST {
                return Err(format!("more than {MOST} lines"));
            }
            entries.push(entry(line).map_err(|e| format!("line {}: {e}", i + 1))?);
        }
        if entries.iter().all(Entry::is_heading) {
            return Err("no line to pick".to_string());
        }
        let mut menu = Menu {
            id: id.to_string(),
            title: title.to_string(),
            entries,
            shown: Vec::new(),
            picks: Vec::new(),
            on: 0,
        };
        menu.find("");
        Ok(menu)
    }

    /// Only the entries with every word of `query` in their TEXT, in the file's order, each heading while
    /// one of its entries shows; the first entry is marked.
    pub fn find(&mut self, query: &str) {
        let query = query.to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        self.shown.clear();
        self.picks.clear();
        self.on = 0;
        let mut heading = None;
        for (i, e) in self.entries.iter().enumerate() {
            if e.is_heading() {
                heading = Some(i);
            } else if words.iter().all(|w| e.low.contains(w)) {
                self.shown.extend(heading.take());
                self.picks.push(self.shown.len());
                self.shown.push(i);
            }
        }
    }

    /// The mark `by` entries on, or back; it stops at the first and the last.
    pub fn step(&mut self, by: isize) {
        let last = self.picks.len().saturating_sub(1);
        self.on = self.on.saturating_add_signed(by).min(last);
    }

    /// The lines that show, top to bottom.
    pub fn lines(&self) -> impl Iterator<Item = &Entry> {
        self.shown.iter().map(|i| &self.entries[*i])
    }

    /// The marked line's place among `lines`; None when nothing shows.
    pub fn marked(&self) -> Option<usize> {
        self.picks.get(self.on).copied()
    }

    /// The first entry is marked (or nothing shows).
    pub fn at_first(&self) -> bool {
        self.on == 0
    }

    /// The KEY of line `at` of `lines`; None for a heading.
    pub fn key(&self, at: usize) -> Option<&str> {
        let e = &self.entries[*self.shown.get(at)?];
        (!e.is_heading()).then_some(e.key.as_str())
    }

    /// How many lines there are, the headings too, whatever the search leaves.
    pub fn whole(&self) -> usize {
        self.entries.len()
    }

    /// How many entries show, and how many there are.
    pub fn count(&self) -> (usize, usize) {
        let all = self.entries.iter().filter(|e| !e.is_heading()).count();
        (self.picks.len(), all)
    }

    /// The words of the `client-message` event that ends it: `NAME menu ID KEY`, KEY empty without a pick.
    /// NAME is the ID up to its first dash, the word a controller's IDs and messages begin with.
    pub fn answer(&self, key: &str) -> Vec<String> {
        let name = self.id.split('-').next().unwrap_or_default();
        vec![name.into(), "menu".into(), self.id.clone(), key.into()]
    }
}

fn entry(line: &str) -> Result<Entry, String> {
    let fields: Vec<&str> = line.split('\t').collect();
    let (key, text, note) = match fields[..] {
        [key, text] => (key, text, ""),
        [key, text, note] => (key, text, note),
        _ => {
            return Err(format!(
                "KEY, TEXT and NOTE with a tab between, got {} fields",
                fields.len()
            ))
        }
    };
    if key.len() > KEY_MOST || !key.chars().all(|c| c == ' ' || c.is_ascii_graphic()) {
        return Err(format!(
            "a KEY is 1 .. {KEY_MOST} ASCII characters, or empty for a heading"
        ));
    }
    let fits = |s: &str, most: usize| s.chars().count() <= most && !s.chars().any(char::is_control);
    if text.trim().is_empty() || !fits(text, TEXT_MOST) {
        return Err(format!("a TEXT is 1 .. {TEXT_MOST} characters"));
    }
    if !fits(note, NOTE_MOST) {
        return Err(format!("a NOTE is up to {NOTE_MOST} characters"));
    }
    Ok(Entry {
        key: key.to_string(),
        text: text.to_string(),
        note: note.to_string(),
        low: text.to_lowercase(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str =
        "\tOn this file\n7\tRed Car\t12\n9\tBlue car\t340\n\tAll\n3\tHarbour\n7\tred boat\t1\n";

    fn texts(m: &Menu) -> Vec<&str> {
        m.lines().map(|e| e.text.as_str()).collect()
    }

    #[test]
    fn the_typed_words_leave_the_lines_that_have_them_all() {
        let mut m = Menu::parse("ctl-tag", "Tags", FILE).expect("a menu");
        assert_eq!(m.count(), (4, 4));
        assert_eq!(
            texts(&m),
            [
                "On this file",
                "Red Car",
                "Blue car",
                "All",
                "Harbour",
                "red boat"
            ]
        );
        // the first entry is marked, never a heading
        assert_eq!(m.marked(), Some(1));
        m.step(2);
        assert_eq!(m.marked(), Some(4));
        m.find("RED");
        assert_eq!(texts(&m), ["On this file", "Red Car", "All", "red boat"]);
        assert_eq!(m.marked(), Some(1));
        // the words in any order, a heading without an entry gone
        m.find("car  re");
        assert_eq!(texts(&m), ["On this file", "Red Car"]);
        assert_eq!((m.key(0), m.key(1), m.key(2)), (None, Some("7"), None));
        m.find("no such");
        assert_eq!((m.count(), m.marked()), ((0, 4), None));
        m.step(1);
        assert_eq!(m.marked(), None);
        m.find("");
        assert_eq!(m.count(), (4, 4));
    }

    #[test]
    fn the_mark_steps_over_headings_and_stops_at_the_ends() {
        let mut m = Menu::parse("ctl-tag", "Tags", FILE).expect("a menu");
        let mut at = Vec::new();
        for by in [-1, 1, 1, 1, 1, -100, 100, -1] {
            m.step(by);
            at.push(m.marked().expect("an entry"));
        }
        assert_eq!(at, [1, 2, 4, 5, 5, 1, 5, 4]);
    }

    #[test]
    fn the_answer_begins_with_the_controllers_own_word() {
        let m = Menu::parse("ctl-tag-key", "Tags", "7\tRed\n").expect("a menu");
        assert_eq!(m.answer("7"), ["ctl", "menu", "ctl-tag-key", "7"]);
        assert_eq!(m.answer(""), ["ctl", "menu", "ctl-tag-key", ""]);
        let m = Menu::parse("tags", "Tags", "7\tRed\n").expect("a menu");
        assert_eq!(m.answer("7"), ["tags", "menu", "tags", "7"]);
    }

    #[test]
    fn a_wrong_file_is_refused_with_its_line() {
        let no = |text: &str| Menu::parse("a", "T", text).expect_err("refused");
        assert_eq!(no(""), "no line to pick");
        assert_eq!(no("\tonly a heading\n"), "no line to pick");
        assert_eq!(
            no("1\tone\nplain\n"),
            "line 2: KEY, TEXT and NOTE with a tab between, got 1 fields"
        );
        assert_eq!(
            no("1\ta\tb\tc"),
            "line 1: KEY, TEXT and NOTE with a tab between, got 4 fields"
        );
        let key = "a KEY is 1 .. 64 ASCII characters, or empty for a heading";
        assert_eq!(
            no(&format!("{}\tone", "k".repeat(65))),
            format!("line 1: {key}")
        );
        assert_eq!(no("\u{e9}\tone"), format!("line 1: {key}"));
        assert_eq!(no("1\t \t2"), "line 1: a TEXT is 1 .. 200 characters");
        assert_eq!(
            no(&format!("1\t{}", "x".repeat(201))),
            "line 1: a TEXT is 1 .. 200 characters"
        );
        assert_eq!(
            no(&format!("1\tx\t{}", "9".repeat(21))),
            "line 1: a NOTE is up to 20 characters"
        );
        let most = "1\tx\n".repeat(MOST);
        assert!(Menu::parse("a", "T", &most).is_ok());
        assert_eq!(no(&(most + "1\tx\n")), "more than 5000 lines");
        assert_eq!(
            Menu::parse("a", "", "1\tx").expect_err("refused"),
            "a title is 1 .. 80 characters on one line"
        );
        // 200 characters are not 200 bytes
        assert!(Menu::parse("a", "T", &format!("1\t{}", "\u{e9}".repeat(200))).is_ok());
    }
}
