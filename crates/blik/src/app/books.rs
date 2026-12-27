//! Comic books and archives opened as a folder of pages, and the way back out.

use super::args::absolute_dir;
use crate::{file_name_of, App};
use blik_core::{Command, Mode, Source};
use std::path::{Path, PathBuf};

/// Where alt+Up goes from inside a comic book (T-182, D-237): the folder list the book was opened
/// from (recursive as it was) and the book itself, for the cursor.
pub(crate) struct BookReturn {
    pub(crate) dir: PathBuf,
    pub(crate) recursive: bool,
    pub(crate) book: PathBuf,
}

/// How long the window waits for a book before it goes on without it.
const BOOK_AT_ONCE: std::time::Duration = std::time::Duration::from_millis(150);

/// A book's pages, and whether it reads right to left (or why its ComicInfo.xml was not read).
type BookPages = (Vec<Source>, Result<bool, String>);

/// A book whose pages are being listed.
pub(crate) type BookOpening = (
    PathBuf,
    std::sync::mpsc::Receiver<Result<BookPages, String>>,
);

impl App {
    /// Open a comic book from a folder's list, the Open dialog or the start (T-182, D-237): its pages
    /// replace the list, the mode stays. alt+Up goes back to the list the book sat in (recursive as it
    /// was), else to the book's own folder. A book blik cannot read leaves the list as it was.
    pub(crate) fn open_book(&mut self, book: PathBuf) {
        if self.disk_busy() {
            return;
        }
        let book = std::path::absolute(&book).unwrap_or(book);
        // read on a thread (T-566): a solid archive is unpacked to list it, which held the window for 40 s. A book
        // that answers at once opens in this frame, as before.
        let (tx, rx) = std::sync::mpsc::channel();
        let (of, wake) = (book.clone(), self.wake_ctx.clone());
        let spawned = std::thread::Builder::new()
            .name("blik-book".into())
            .spawn(move || {
                if tx.send(book_sources(&of)).is_ok() {
                    wake.request_repaint();
                }
            });
        if let Err(e) = spawned {
            self.alert(format!("{}: {e}", file_name_of(&book)));
            return;
        }
        match rx.recv_timeout(BOOK_AT_ONCE) {
            Ok(got) => self.book_read(book, got),
            Err(_) => {
                self.status = Some(format!("opening {} ...", file_name_of(&book)));
                self.book_opening = Some((book, rx));
            }
        }
    }

    /// Each frame: the book being opened, once its thread has read it. Another list in between drops it.
    pub(crate) fn poll_book(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some((book, rx)) = &self.book_opening else {
            return;
        };
        let got = match rx.try_recv() {
            Ok(got) => got,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the reading stopped (its thread ended)".into()),
        };
        let book = book.clone();
        self.book_opening = None;
        if !self.disk_busy() {
            self.book_read(book, got);
        }
    }

    fn book_read(&mut self, book: PathBuf, got: Result<BookPages, String>) {
        let (pages, order) = match got {
            Ok(got) => got,
            Err(e) => {
                if self.verbose {
                    println!("blik: open_book refused: {e}");
                }
                self.alert(e);
                return;
            }
        };
        let parent = book
            .parent()
            .map(absolute_dir)
            .unwrap_or_else(|| absolute_dir(Path::new(".")));
        let listed = self
            .playlist
            .items()
            .iter()
            .any(|it| it.source.path() == Some(book.as_path()));
        let back = if listed && self.book_return.is_none() {
            BookReturn {
                dir: self.cur_dir.clone(),
                recursive: self.cur_recursive,
                book: book.clone(),
            }
        } else {
            BookReturn {
                dir: parent.clone(),
                recursive: false,
                book: book.clone(),
            }
        };
        // The folder at the book first, so a quit inside the book resumes at it (T-012).
        self.note_session();
        let n = pages.len();
        self.playlist.replace(pages, 0);
        self.forget_list();
        self.book_return = Some(back);
        if self.verbose {
            println!("blik: open_book {} ({n} pages)", book.display());
        }
        self.book_opened(&book, n, order);
        self.cur_dir = parent;
        self.cur_recursive = false;
        self.on_current_changed();
    }

    /// The line when a book opens (T-189, D-239): its pages and the key back to its folder.
    pub(crate) fn book_opened(&mut self, book: &Path, n: usize, order: Result<bool, String>) {
        // T-181 (D-242): the book's own reading order; a damaged ComicInfo.xml reads left to right
        self.rtl = match order {
            Ok(rtl) => rtl,
            Err(why) => {
                if self.verbose {
                    println!("blik: book ComicInfo.xml: {why}; left to right");
                }
                false
            }
        };
        let key = self.keys.of(Mode::Viewer, Command::LeaveBook);
        let key = (!key.is_empty()).then_some(key);
        let line = opened_book_line(&file_name_of(book), n, self.rtl, key);
        if self.verbose {
            println!("blik: book opened {line}");
        }
        self.status = Some(line);
    }

    /// alt+Up (T-182, D-237): leave the book for its folder's list, the cursor on the book.
    pub(crate) fn leave_book(&mut self) {
        if self.disk_busy() {
            return;
        }
        let Some(back) = self.book_return.take() else {
            if self.verbose {
                println!("blik: leave_book: not inside a comic book");
            }
            self.alert("not inside a comic book");
            return;
        };
        self.load_dir(back.dir, back.recursive);
        let at = self
            .playlist
            .items()
            .iter()
            .position(|it| it.source.path() == Some(back.book.as_path()));
        match at {
            Some(i) => {
                self.playlist.go(i);
                self.on_current_changed();
                if self.verbose {
                    println!(
                        "blik: leave_book at {} ({}/{})",
                        back.book.display(),
                        i + 1,
                        self.playlist.len()
                    );
                }
            }
            None => self.alert(format!(
                "{} is no longer in {}",
                file_name_of(&back.book),
                self.cur_dir.display()
            )),
        }
    }

    /// The current item when it is a comic book in a folder's list and the plain viewer or grid shows it
    /// (T-182): Enter opens it there. The compare view, the collage and the tiles keep Enter's own use.
    pub(crate) fn book_under_cursor(&self) -> Option<PathBuf> {
        if self.compare.is_some() || self.collage.is_some() || self.tiles_on() {
            return None;
        }
        self.playlist
            .current()
            .filter(|it| it.source.is_book())
            .and_then(|it| it.source.path())
            .map(Path::to_path_buf)
    }
}

/// `dir` made absolute (a relative CLI path resolved against the current directory), for the tree to
/// reveal and the title to name. `std::path::absolute` does not touch the disk; a path that cannot be
/// made absolute is used as given.
/// A comic book's line in the viewer (T-182, D-237): its name, its page count once the cover was read.
pub(crate) fn book_line(book: &Path) -> String {
    let name = file_name_of(book);
    match blik_core::archive::page_count(book) {
        Some(1) => format!("{name}: a comic book, 1 page - Enter opens it"),
        Some(n) => format!("{name}: a comic book, {n} pages - Enter opens it"),
        None => format!("{name}: a comic book - Enter opens it"),
    }
}

/// An opened book's line (T-189, D-239): "NAME: N pages - KEY goes back", KEY the viewer's key for
/// `leave_book` (a rebind included); no clause when nothing is bound to it.
fn opened_book_line(name: &str, n: usize, rtl: bool, back: Option<&str>) -> String {
    let pages = if n == 1 {
        "1 page".to_string()
    } else {
        format!("{n} pages")
    };
    // T-181 (D-242): a manga book says so
    let pages = if rtl {
        format!("{pages}, right to left")
    } else {
        pages
    };
    match back {
        Some(key) => format!("{name}: {pages} - {key} goes back"),
        None => format!("{name}: {pages}"),
    }
}

/// A comic book's pages as sources, in natural order (T-086, T-182), and its reading order from its
/// ComicInfo.xml (T-181, D-242: Ok(right to left), or why the file was not read): blik's own words
/// for a book it cannot read, or one with no pictures.
pub(crate) fn book_sources(book: &Path) -> Result<BookPages, String> {
    let b = blik_core::archive::book(book)?;
    if b.pages.is_empty() {
        return Err(format!("no pictures in {}", book.display()));
    }
    let order = b
        .comicinfo
        .as_deref()
        .map_or(Ok(false), blik_core::archive::comicinfo_right_to_left);
    let shared = std::sync::Arc::new(book.to_path_buf());
    let pages = b
        .pages
        .into_iter()
        .map(|p| Source::Archive {
            book: std::sync::Arc::clone(&shared),
            entry: p.entry,
            name: p.name.into(),
        })
        .collect();
    Ok((pages, order))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::frame::key_texts;
    use blik_core::Keymap;

    #[test]
    fn an_opened_book_names_its_pages_and_the_key_back() {
        let keys = key_texts(&Keymap::defaults(), Mode::Viewer);
        let back = keys.get("leave_book").map(String::as_str);
        assert_eq!(back, Some("alt+up"));
        assert_eq!(
            opened_book_line("a2.cbz", 3, false, back),
            "a2.cbz: 3 pages - alt+up goes back"
        );
        assert_eq!(
            opened_book_line("one.cbz", 1, false, back),
            "one.cbz: 1 page - alt+up goes back"
        );
        // nothing bound to leave_book: no key named
        assert_eq!(
            opened_book_line("a2.cbz", 3, false, None),
            "a2.cbz: 3 pages"
        );
        // a manga book (T-181, D-242)
        assert_eq!(
            opened_book_line("m.cbz", 24, true, back),
            "m.cbz: 24 pages, right to left - alt+up goes back"
        );
    }
}
