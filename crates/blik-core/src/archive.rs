//! Comic archives (T-086, DESIGN 26): a `.cbz` / `.cbr` / `.cbt` / `.cb7` book read through the
//! system libarchive with blik's own small FFI. libarchive is opened with `dlopen` at the first book,
//! not linked: linking it maps a dozen more libraries (libcrypto, libxml2, ICU) on every start, about
//! 1.3 ms, for a feature most starts never use (D-214's way for libmpv; the Rust KB's lesson).
//!
//! The page list is made once in one pass over the headers; every page read opens the book again
//! and reads forward to the page's entry (D-236), so the read-ahead's workers share nothing. Nothing
//! is written to disk. The format comes from the content, never the name (a `.cbr` may be a zip).

use std::path::Path;

/// The names blik takes as a book (any case). The format inside comes from the content.
pub const BOOK_EXTS: &[&str] = &["cbz", "cbr", "cbt", "cb7"];

/// What a book says when blik was built without the `comics` feature.
pub const NOTE_NO_COMICS: &str = "comic archives not compiled in (cargo feature `comics`)";

/// What the cull keys, Delete and the bulk tools say on a page (DESIGN 26).
pub const VIEW_ONLY: &str = "a page inside a comic archive is view-only";

/// A page over this many bytes is refused (DESIGN 26): as large as any picture file, and six are read at a time.
pub const PAGE_MAX_BYTES: u64 = 256 << 20;

/// What a whole book may hold (T-566): entries, bytes of names, bytes unpacked. A solid archive is unpacked from its
/// start to reach a page, so 50 KB of zeros packed well held a core for minutes.
#[cfg(feature = "comics")]
const BOOK_MOST: (u32, usize, u64) = (100_000, 16 << 20, 16 << 30);

/// How long one pass through a book may take (T-586): each page of a solid one unpacks it from its start again.
#[cfg(feature = "comics")]
const BOOK_TIME: std::time::Duration = std::time::Duration::from_secs(60);

/// Whether `p` is named as a book (`.cbz`, `.cbr`, `.cbt`, `.cb7`, any case).
pub fn is_book_name(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| BOOK_EXTS.iter().any(|b| e.eq_ignore_ascii_case(b)))
}

/// One page of a book: its entry number in the archive (counted from 0 over every header) and its
/// name inside the archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub entry: u32,
    pub name: String,
}

/// Whether an entry name inside a book is a page: a picture blik lists, not hidden (no component
/// starting with `.`), not under macOS's `__MACOSX/` resource folder.
pub fn is_page_name(name: &str) -> bool {
    let hidden = name
        .split('/')
        .any(|c| c.starts_with('.') || c == "__MACOSX");
    !hidden && crate::scan::is_image(Path::new(name))
}

/// Whether an entry name is a book's ComicInfo.xml (T-181, DESIGN 26.2): at the archive's top level
/// or inside one folder, any case, not hidden.
pub fn is_comicinfo_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split('/').filter(|c| !c.is_empty()).collect();
    parts.len() <= 2
        && parts
            .iter()
            .all(|c| !c.starts_with('.') && *c != "__MACOSX")
        && parts
            .last()
            .is_some_and(|f| f.eq_ignore_ascii_case("ComicInfo.xml"))
}

/// A ComicInfo.xml over this many bytes is read as missing (DESIGN 26.2).
pub const COMICINFO_MAX_BYTES: u64 = 64 << 10;

/// What a book's ComicInfo.xml says of its reading order (T-181, D-234, D-242): true for right to
/// left (`Manga` `Yes` or `YesAndRightToLeft`, any case), false for `No`, `Unknown`, an empty value
/// or no `Manga` element; Err(why) for a file that is not a whole ComicInfo document or names
/// another value (the book then reads left to right; the viewer prints why under `--verbose`).
/// A plain scan, no XML parser: the one element blik reads has no attributes or children.
pub fn comicinfo_right_to_left(xml: &[u8]) -> Result<bool, String> {
    let text = std::str::from_utf8(xml).map_err(|_| "not UTF-8".to_string())?;
    let Some((_, after_open)) = text.split_once("<ComicInfo") else {
        return Err("not a whole ComicInfo document (no closing </ComicInfo>)".to_string());
    };
    let self_closed = after_open
        .split('>')
        .next()
        .is_some_and(|t| t.ends_with('/'));
    if !self_closed && !text.contains("</ComicInfo>") {
        return Err("not a whole ComicInfo document (no closing </ComicInfo>)".to_string());
    }
    let Some((_, rest)) = text.split_once("<Manga>") else {
        return Ok(false);
    };
    let Some((value, _)) = rest.split_once("</Manga>") else {
        return Err("an unclosed <Manga>".to_string());
    };
    let value = value.trim();
    match value.to_ascii_lowercase().as_str() {
        "yes" | "yesandrighttoleft" => Ok(true),
        "no" | "unknown" | "" => Ok(false),
        _ => Err(format!(
            "Manga = {value:?}, not Yes, YesAndRightToLeft, No or Unknown"
        )),
    }
}

/// A book as it opens: its pages in natural order and what its ComicInfo.xml says of the reading
/// order (None without one, or one over [`COMICINFO_MAX_BYTES`] / unreadable).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Book {
    pub pages: Vec<Page>,
    pub comicinfo: Option<Vec<u8>>,
}

/// Sort pages by blik's natural order on the whole name inside the archive.
pub fn sort_pages(pages: &mut [Page]) {
    pages.sort_by(|a, b| crate::scan::natural_cmp(&a.name, &b.name).then(a.entry.cmp(&b.entry)));
}

#[cfg(feature = "comics")]
pub use imp::{book, pages, read_page};

/// Page counts of the books whose cover was read, by path, with the file's mtime then (T-182: the
/// viewer's status line names a book's page count without opening it on the window thread).
static COUNTS: std::sync::Mutex<
    Option<std::collections::HashMap<std::path::PathBuf, (std::time::SystemTime, usize)>>,
> = std::sync::Mutex::new(None);

fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// A book's cover (T-182, DESIGN 26.1): its first page's bytes, in natural order. Keeps the page
/// count for [`page_count`]. A book with no picture is an error.
pub fn cover(book: &Path) -> std::io::Result<Vec<u8>> {
    let pages = pages(book).map_err(std::io::Error::other)?;
    if let Some(t) = mtime(book) {
        let mut counts = COUNTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        counts
            .get_or_insert_with(Default::default)
            .insert(book.to_path_buf(), (t, pages.len()));
    }
    let first = pages
        .first()
        .ok_or_else(|| std::io::Error::other("no pictures in the comic book"))?;
    read_page(book, first.entry, &first.name)
}

/// The page count of a book whose cover was read, while the file is unchanged; else `None`.
pub fn page_count(book: &Path) -> Option<usize> {
    let t = mtime(book)?;
    let counts = COUNTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    counts
        .as_ref()?
        .get(book)
        .filter(|(seen, _)| *seen == t)
        .map(|(_, n)| *n)
}

/// Without the `comics` feature a book is refused with [`NOTE_NO_COMICS`].
#[cfg(not(feature = "comics"))]
pub fn pages(_book: &Path) -> Result<Vec<Page>, String> {
    Err(NOTE_NO_COMICS.to_string())
}

/// Without the `comics` feature a book is refused with [`NOTE_NO_COMICS`].
#[cfg(not(feature = "comics"))]
pub fn book(_book: &Path) -> Result<Book, String> {
    Err(NOTE_NO_COMICS.to_string())
}

/// Without the `comics` feature no page is read.
#[cfg(not(feature = "comics"))]
pub fn read_page(_book: &Path, _entry: u32, _name: &str) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::other(NOTE_NO_COMICS))
}

#[cfg(feature = "comics")]
mod imp {
    use super::{
        is_comicinfo_name, is_page_name, sort_pages, Book, Page, COMICINFO_MAX_BYTES,
        PAGE_MAX_BYTES,
    };
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::io::{Read, Seek, SeekFrom};
    use std::path::Path;
    use std::sync::OnceLock;

    // archive.h's return codes and archive_entry.h's file type of a regular file.
    const ARCHIVE_EOF: c_int = 1;
    const ARCHIVE_OK: c_int = 0;
    const ARCHIVE_RETRY: c_int = -10;
    const ARCHIVE_WARN: c_int = -20;
    const ARCHIVE_FATAL: c_int = -30;
    const AE_IFREG: u32 = 0o100000;
    /// How much of a book is read at a time, and how much of an entry.
    const BLOCK: usize = 64 * 1024;

    /// The functions blik calls, looked up once at the first book.
    struct Lib {
        read_new: unsafe extern "C" fn() -> *mut c_void,
        /// T-423 (auditer cd5512f452faa831): the five containers a book is, each on its own; no
        /// filter at all. `_filter_all` registered lrzip, grzip and lzop, which libarchive runs as
        /// outside programs fed the book's bytes, and `_format_all` a dozen readers (cab, lha, xar,
        /// iso9660, ...) no book needs.
        support_formats: [unsafe extern "C" fn(*mut c_void) -> c_int; 5],
        support_zip_streamed: unsafe extern "C" fn(*mut c_void) -> c_int,
        set_read: unsafe extern "C" fn(*mut c_void, ReadFn) -> c_int,
        set_skip: unsafe extern "C" fn(*mut c_void, SkipFn) -> c_int,
        set_seek: unsafe extern "C" fn(*mut c_void, SeekFn) -> c_int,
        set_data: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
        open: unsafe extern "C" fn(*mut c_void) -> c_int,
        next_header: unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> c_int,
        read_data: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> isize,
        read_free: unsafe extern "C" fn(*mut c_void) -> c_int,
        error_string: unsafe extern "C" fn(*mut c_void) -> *const c_char,
        entry_pathname_utf8: unsafe extern "C" fn(*mut c_void) -> *const c_char,
        entry_pathname: unsafe extern "C" fn(*mut c_void) -> *const c_char,
        /// Windows: a name libarchive holds in UTF-16, which it turns into UTF-8 only by the user's code page.
        #[cfg(windows)]
        entry_pathname_w: unsafe extern "C" fn(*mut c_void) -> *const u16,
        entry_size: unsafe extern "C" fn(*mut c_void) -> i64,
        entry_size_is_set: unsafe extern "C" fn(*mut c_void) -> c_int,
        entry_filetype: unsafe extern "C" fn(*mut c_void) -> u32,
        entry_is_encrypted: unsafe extern "C" fn(*mut c_void) -> c_int,
    }

    static LIB: OnceLock<Result<Lib, String>> = OnceLock::new();

    fn lib() -> Result<&'static Lib, String> {
        LIB.get_or_init(open_lib).as_ref().map_err(Clone::clone)
    }

    fn open_lib() -> Result<Lib, String> {
        // macOS brings one itself
        #[cfg(target_os = "macos")]
        let h = crate::module::system("/usr/lib/libarchive.2.dylib")
            .map_err(|e| format!("cannot load macOS' libarchive: {e}"))?;
        #[cfg(all(unix, not(target_os = "macos")))]
        let h = crate::module::system("libarchive.so.13")
            .map_err(|e| format!("cannot load libarchive.so.13 (the libarchive package): {e}"))?;
        #[cfg(windows)]
        let h = crate::module::beside("libarchive-13.dll")
            .and_then(|p| crate::module::open(&p))
            .map_err(|e| format!("comic books need the lib folder beside blik.exe: {e}"))?;
        Ok(Lib {
            read_new: sym(h, c"archive_read_new")?,
            support_formats: [
                sym(h, c"archive_read_support_format_zip_seekable")?,
                sym(h, c"archive_read_support_format_rar")?,
                sym(h, c"archive_read_support_format_rar5")?,
                sym(h, c"archive_read_support_format_tar")?,
                sym(h, c"archive_read_support_format_7zip")?,
            ],
            support_zip_streamed: sym(h, c"archive_read_support_format_zip_streamable")?,
            set_read: sym(h, c"archive_read_set_read_callback")?,
            set_skip: sym(h, c"archive_read_set_skip_callback")?,
            set_seek: sym(h, c"archive_read_set_seek_callback")?,
            set_data: sym(h, c"archive_read_set_callback_data")?,
            open: sym(h, c"archive_read_open1")?,
            next_header: sym(h, c"archive_read_next_header")?,
            read_data: sym(h, c"archive_read_data")?,
            read_free: sym(h, c"archive_read_free")?,
            error_string: sym(h, c"archive_error_string")?,
            entry_pathname_utf8: sym(h, c"archive_entry_pathname_utf8")?,
            entry_pathname: sym(h, c"archive_entry_pathname")?,
            #[cfg(windows)]
            entry_pathname_w: sym(h, c"archive_entry_pathname_w")?,
            entry_size: sym(h, c"archive_entry_size")?,
            entry_size_is_set: sym(h, c"archive_entry_size_is_set")?,
            entry_filetype: sym(h, c"archive_entry_filetype")?,
            entry_is_encrypted: sym(h, c"archive_entry_is_encrypted")?,
        })
    }

    /// One libarchive symbol as a function pointer of type `T`.
    fn sym<T: Copy>(h: crate::module::Module, name: &CStr) -> Result<T, String> {
        // SAFETY: T is the function pointer type archive.h / archive_entry.h give this symbol
        unsafe { h.function(name) }.map_err(|e| format!("libarchive: {e}"))
    }

    /// This thread reads in a UTF-8 character type while it is alive (the Rust KB: a Rust binary
    /// runs C libraries in the "C" locale, and libarchive then drops every 7z name and every name of
    /// a UTF-8-flagged zip it cannot convert). Per thread (`uselocale`), so the process's locale and
    /// the other threads (libmpv's) are untouched.
    #[cfg(unix)]
    struct Utf8Ctype {
        old: libc::locale_t,
    }

    #[cfg(unix)]
    impl Utf8Ctype {
        fn set() -> Option<Utf8Ctype> {
            static LOC: OnceLock<usize> = OnceLock::new();
            let loc = *LOC.get_or_init(|| {
                // SAFETY: a NUL-terminated name; a null base makes the other categories "C". Kept
                // for the life of the process (one object, shared read-only by every thread).
                (unsafe {
                    libc::newlocale(
                        libc::LC_CTYPE_MASK,
                        c"C.UTF-8".as_ptr(),
                        std::ptr::null_mut(),
                    )
                }) as usize
            });
            if loc == 0 {
                return None;
            }
            // SAFETY: a live locale object from newlocale (never freed)
            let old = unsafe { libc::uselocale(loc as libc::locale_t) };
            Some(Utf8Ctype { old })
        }
    }

    #[cfg(unix)]
    impl Drop for Utf8Ctype {
        fn drop(&mut self) {
            // SAFETY: the locale this thread had before `set` (LC_GLOBAL_LOCALE or a live object)
            unsafe { libc::uselocale(self.old) };
        }
    }

    /// Windows: names are read as UTF-16 (`wide_name`), so no locale has a say.
    #[cfg(windows)]
    struct Utf8Ctype;

    #[cfg(windows)]
    impl Utf8Ctype {
        fn set() -> Option<Utf8Ctype> {
            None
        }
    }

    type ReadFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut *const c_void) -> isize;
    type SkipFn = unsafe extern "C" fn(*mut c_void, *mut c_void, i64) -> i64;
    type SeekFn = unsafe extern "C" fn(*mut c_void, *mut c_void, i64, c_int) -> i64;

    /// The book as libarchive reads it, through blik (T-586): to step over an entry it may unpack all of it in one call, so
    /// the clock is asked each time it wants more of the file.
    struct Input {
        file: std::fs::File,
        len: u64,
        buf: Vec<u8>,
        until: std::time::Instant,
        late: bool,
    }

    impl Input {
        fn open(book: &Path) -> std::io::Result<Input> {
            let file = crate::os::open_file(book)?;
            Ok(Input {
                len: file.metadata()?.len(),
                file,
                buf: vec![0; BLOCK],
                until: std::time::Instant::now() + super::BOOK_TIME,
                late: false,
            })
        }

        fn read(&mut self) -> Option<&[u8]> {
            self.late |= std::time::Instant::now() > self.until;
            if self.late {
                return None;
            }
            loop {
                match self.file.read(&mut self.buf) {
                    Ok(n) => return self.buf.get(..n),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => return None,
                }
            }
        }

        /// Steps over `n` bytes, never past the end: what is missing there has to be missed.
        fn skip(&mut self, n: u64) -> std::io::Result<u64> {
            let at = self.file.stream_position()?;
            let n = n.min(self.len.saturating_sub(at));
            self.file.seek(SeekFrom::Start(at + n))?;
            Ok(n)
        }
    }

    // SAFETY (all three): libarchive hands back `data` as it was set, the `Input` of the reader it runs for, and runs one
    // callback at a time while the reader itself waits
    unsafe extern "C" fn read_input(
        _: *mut c_void,
        data: *mut c_void,
        out: *mut *const c_void,
    ) -> isize {
        // SAFETY: see above
        let input = unsafe { &mut *data.cast::<Input>() };
        let Some(got) = input.read() else {
            return ARCHIVE_FATAL as isize;
        };
        // SAFETY: libarchive's own out pointer; the buffer stays as it is until the next call
        unsafe { *out = got.as_ptr().cast::<c_void>() };
        got.len() as isize
    }

    unsafe extern "C" fn skip_input(_: *mut c_void, data: *mut c_void, n: i64) -> i64 {
        // SAFETY: see above
        let input = unsafe { &mut *data.cast::<Input>() };
        let skipped = input.skip(u64::try_from(n).unwrap_or(0));
        skipped.map_or(i64::from(ARCHIVE_FATAL), |n| n as i64)
    }

    unsafe extern "C" fn seek_input(
        _: *mut c_void,
        data: *mut c_void,
        to: i64,
        from: c_int,
    ) -> i64 {
        // SAFETY: see above
        let input = unsafe { &mut *data.cast::<Input>() };
        let to = match from {
            0 => SeekFrom::Start(u64::try_from(to).unwrap_or(0)),
            1 => SeekFrom::Current(to),
            _ => SeekFrom::End(to),
        };
        (input.file.seek(to)).map_or(i64::from(ARCHIVE_FATAL), |at| at as i64)
    }

    /// One open reader on a book, freed on drop.
    struct Reader {
        lib: &'static Lib,
        a: *mut c_void,
        /// What `a` reads: a raw pointer, since libarchive keeps one too.
        input: *mut Input,
        _ctype: Option<Utf8Ctype>,
        /// Entries, bytes of names and bytes unpacked so far, held to `most`.
        seen: std::cell::Cell<(u32, usize, u64)>,
        most: (u32, usize, u64),
        /// A zip without the list at its end.
        streamed: bool,
        /// The current entry is read to its end, not stepped over: to find the one after it libarchive unpacks it anyway,
        /// and says nothing of how much that was. Its header may say no size, or a wrong one.
        pass: bool,
    }

    /// What a failed listing was: an encrypted book or anything else.
    enum Fail {
        Encrypted,
        Other(String),
    }

    impl Reader {
        fn open(book: &Path) -> Result<Reader, Fail> {
            let lib = lib().map_err(Fail::Other)?;
            let ctype = Utf8Ctype::set();
            let input = Input::open(book).map_err(|e| Fail::Other(e.to_string()))?;
            let mut r = Reader {
                lib,
                a: std::ptr::null_mut(),
                input: Box::into_raw(Box::new(input)),
                _ctype: ctype,
                seen: std::cell::Cell::new((0, 0, 0)),
                most: super::BOOK_MOST,
                streamed: false,
                pass: false,
            };
            // no format blik knows: perhaps a zip whose end is missing
            if let Err(why) = r.start() {
                r.streamed = true;
                if matches!(why, Fail::Encrypted) || r.late() || r.start().is_err() {
                    return Err(why);
                }
            }
            Ok(r)
        }

        /// A libarchive reader on the book from its first byte. A zip is read by the list at its end, which says how long
        /// every entry is packed, so one that is not wanted is stepped over; `streamed`, by the headers before its entries.
        fn start(&mut self) -> Result<(), Fail> {
            let lib = self.lib;
            // SAFETY: the reader this one had is freed once; `input` is this reader's own, and no libarchive reader is left
            // that would use it
            let a = unsafe {
                if !self.a.is_null() {
                    (lib.read_free)(self.a);
                    self.a = std::ptr::null_mut();
                }
                (*self.input)
                    .file
                    .rewind()
                    .map_err(|e| Fail::Other(e.to_string()))?;
                (lib.read_new)()
            };
            if a.is_null() {
                return Err(Fail::Other("libarchive could not make a reader".into()));
            }
            self.a = a;
            // SAFETY: a live reader; functions with the types of archive.h's callbacks, and `input`, which outlives it
            unsafe {
                if self.streamed {
                    (lib.support_zip_streamed)(a);
                } else {
                    for support in lib.support_formats {
                        support(a);
                    }
                }
                (lib.set_read)(a, read_input);
                (lib.set_skip)(a, skip_input);
                (lib.set_seek)(a, seek_input);
                (lib.set_data)(a, self.input.cast::<c_void>());
                if (lib.open)(a) != ARCHIVE_OK {
                    return Err(self.fail());
                }
            }
            Ok(())
        }

        /// Whether the time for this pass is over, or was when libarchive last asked for more of the book.
        fn late(&self) -> bool {
            // SAFETY: this reader's own, and libarchive does not run now
            let input = unsafe { &mut *self.input };
            input.late |= std::time::Instant::now() > input.until;
            input.late
        }

        /// libarchive's own text for the last failure.
        fn error(&self) -> String {
            // SAFETY: a live reader; the text is NUL-terminated and lives until the next call
            let e = unsafe { (self.lib.error_string)(self.a) };
            if e.is_null() {
                "no reason given".into()
            } else {
                // SAFETY: non-null, NUL-terminated (above)
                unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
            }
        }

        /// The last failure, told apart: libarchive names encryption in each of its texts for an
        /// encrypted header (rar4, rar5, 7z; bag's S5), never for a damaged book.
        fn fail(&self) -> Fail {
            let text = self.error();
            if self.late() {
                Fail::Other(format!(
                    "more than {} seconds of unpacking",
                    super::BOOK_TIME.as_secs()
                ))
            } else if text.to_ascii_lowercase().contains("encrypt") {
                Fail::Encrypted
            } else {
                Fail::Other(text)
            }
        }

        /// The next entry header, `None` at the end. Warnings are not failures (zathura-cb's way: a
        /// name it could not convert is a warning, and that entry has no name).
        fn next(&mut self) -> Result<Option<*mut c_void>, Fail> {
            self.pass_by()?;
            if self.late() {
                return Err(self.fail());
            }
            loop {
                let mut e: *mut c_void = std::ptr::null_mut();
                // SAFETY: a live reader and an out pointer for the entry it owns
                let r = unsafe { (self.lib.next_header)(self.a, &mut e) };
                match r {
                    ARCHIVE_EOF => return Ok(None),
                    ARCHIVE_RETRY => continue,
                    r if r < ARCHIVE_WARN => return Err(self.fail()),
                    _ => {
                        let size = self.size(e).filter(|_| !self.streamed);
                        self.pass = size.is_none();
                        self.count(1, size.unwrap_or(0))?;
                        return Ok(Some(e));
                    }
                }
            }
        }

        fn count(&self, more: u32, unpacked: u64) -> Result<(), Fail> {
            let (entries, names, bytes) = self.seen.get();
            let (entries, bytes) = (entries + more, bytes.saturating_add(unpacked));
            self.seen.set((entries, names, bytes));
            let most = self.most;
            if entries > most.0 || names > most.1 || bytes > most.2 {
                return Err(Fail::Other(format!(
                    "more than {} files, or than {} GB unpacked",
                    most.0,
                    most.2 >> 30
                )));
            }
            Ok(())
        }

        /// Reads the current entry to its end where it has to be (`pass`). One that breaks off, or is not as long as it says,
        /// ends the pass: libarchive would unpack the rest of it in one call, and count nothing.
        fn pass_by(&mut self) -> Result<(), Fail> {
            if !std::mem::take(&mut self.pass) {
                return Ok(());
            }
            let mut buf = vec![0u8; BLOCK];
            loop {
                match self.block(&mut buf) {
                    n if n == ARCHIVE_RETRY as isize => {}
                    n if n == 0 || n == ARCHIVE_WARN as isize => return Ok(()),
                    n if n < 0 => return Err(self.fail()),
                    n => self.count(0, n as u64)?,
                }
            }
        }

        /// The next bytes of the current entry; an error's number once the time is over.
        fn block(&mut self, buf: &mut [u8]) -> isize {
            if self.late() {
                return ARCHIVE_FATAL as isize;
            }
            // SAFETY: a live reader and a buffer of buf.len() writable bytes
            unsafe { (self.lib.read_data)(self.a, buf.as_mut_ptr().cast::<c_void>(), buf.len()) }
        }

        /// The entry's name: UTF-8 when libarchive has it, else its raw bytes made lossy.
        fn name(&self, e: *mut c_void) -> Option<String> {
            let name = self.read_name(e)?;
            let (entries, names, bytes) = self.seen.get();
            self.seen.set((entries, names + name.len(), bytes));
            Some(name)
        }

        fn read_name(&self, e: *mut c_void) -> Option<String> {
            #[cfg(windows)]
            if let Some(name) = self.wide_name(e) {
                return Some(name);
            }
            // SAFETY: a live entry of this reader; the texts are NUL-terminated and owned by it
            unsafe {
                let p = (self.lib.entry_pathname_utf8)(e);
                let p = if p.is_null() {
                    (self.lib.entry_pathname)(e)
                } else {
                    p
                };
                (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
            }
        }

        /// The entry's name from its UTF-16.
        #[cfg(windows)]
        fn wide_name(&self, e: *mut c_void) -> Option<String> {
            // SAFETY: a live entry of this reader; the text ends in a zero and is owned by it
            unsafe {
                let p = (self.lib.entry_pathname_w)(e);
                if p.is_null() {
                    return None;
                }
                let len = (0..).take_while(|i| *p.add(*i) != 0).count();
                Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)))
            }
        }

        fn is_file(&self, e: *mut c_void) -> bool {
            // SAFETY: a live entry of this reader
            unsafe { (self.lib.entry_filetype)(e) == AE_IFREG }
        }

        fn is_encrypted(&self, e: *mut c_void) -> bool {
            // SAFETY: a live entry of this reader
            unsafe { (self.lib.entry_is_encrypted)(e) == 1 }
        }

        fn size(&self, e: *mut c_void) -> Option<u64> {
            // SAFETY: a live entry of this reader
            unsafe {
                ((self.lib.entry_size_is_set)(e) != 0)
                    .then(|| (self.lib.entry_size)(e).max(0) as u64)
            }
        }

        /// The current entry's data, at most `max` bytes.
        fn data(&mut self, max: u64) -> Result<Vec<u8>, String> {
            let mut out = Vec::new();
            let mut buf = vec![0u8; BLOCK];
            loop {
                match self.block(&mut buf) {
                    0 => return Ok(out),
                    n if n == ARCHIVE_RETRY as isize => continue,
                    n if n < 0 => {
                        return Err(match self.fail() {
                            Fail::Other(why) => why,
                            Fail::Encrypted => self.error(),
                        })
                    }
                    n => {
                        out.extend_from_slice(&buf[..n as usize]);
                        if out.len() as u64 > max {
                            return Err(too_big());
                        }
                    }
                }
            }
        }
    }

    impl Drop for Reader {
        fn drop(&mut self) {
            // SAFETY: a reader freed once (null when there is none), then what it read from, made by `Box::into_raw`
            unsafe {
                if !self.a.is_null() {
                    (self.lib.read_free)(self.a);
                }
                drop(Box::from_raw(self.input));
            }
        }
    }

    fn too_big() -> String {
        format!("the page is more than {} MB", PAGE_MAX_BYTES >> 20)
    }

    fn encrypted(book: &Path) -> String {
        format!(
            "{}: the comic archive is encrypted (blik opens no password-protected books)",
            book.display()
        )
    }

    fn damaged(book: &Path, text: &str) -> String {
        format!(
            "{}: blik cannot read this comic archive (damaged, or a format libarchive does not read; \
             libarchive: {text})",
            book.display()
        )
    }

    /// The book's pages in natural order (DESIGN 26), or a refusal in blik's words that names the
    /// book. An encrypted page refuses the whole book.
    pub fn pages(book: &Path) -> Result<Vec<Page>, String> {
        let mut pages = entries_where(book, &is_page_name)?;
        sort_pages(&mut pages);
        Ok(pages)
    }

    /// The book as it opens (T-181): [`pages`], and its first ComicInfo.xml's bytes read in the same
    /// pass (an encrypted, oversized or unreadable one is left out: the book reads left to right).
    pub fn book(path: &Path) -> Result<Book, String> {
        let refuse = |f: Fail| match f {
            Fail::Encrypted => encrypted(path),
            Fail::Other(t) => damaged(path, &t),
        };
        let mut r = Reader::open(path).map_err(refuse)?;
        let (mut pages, mut comicinfo) = (Vec::new(), None);
        let mut entry: u32 = 0;
        while let Some(e) = r.next().map_err(refuse)? {
            if let Some(name) = r.is_file(e).then(|| r.name(e)).flatten() {
                if is_page_name(&name) {
                    if r.is_encrypted(e) {
                        return Err(encrypted(path));
                    }
                    pages.push(Page { entry, name });
                } else if comicinfo.is_none()
                    && is_comicinfo_name(&name)
                    && !r.is_encrypted(e)
                    && r.size(e).is_none_or(|n| n <= COMICINFO_MAX_BYTES)
                {
                    comicinfo = r.data(COMICINFO_MAX_BYTES).ok();
                }
            }
            entry += 1;
        }
        sort_pages(&mut pages);
        Ok(Book { pages, comicinfo })
    }

    /// The regular files whose name `keep` takes, in the archive's own order; an encrypted one
    /// refuses the book.
    pub(super) fn entries_where(
        book: &Path,
        keep: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<Page>, String> {
        let refuse = |f: Fail| match f {
            Fail::Encrypted => encrypted(book),
            Fail::Other(t) => damaged(book, &t),
        };
        let mut r = Reader::open(book).map_err(refuse)?;
        let mut pages = Vec::new();
        let mut entry: u32 = 0;
        while let Some(e) = r.next().map_err(refuse)? {
            let name = r.is_file(e).then(|| r.name(e)).flatten();
            if let Some(name) = name.filter(|n| keep(n)) {
                if r.is_encrypted(e) {
                    return Err(encrypted(book));
                }
                pages.push(Page { entry, name });
            }
            entry += 1;
        }
        Ok(pages)
    }

    /// One page's bytes: the book opened again and read forward to entry `entry`, whose name must
    /// still be `name` (D-236).
    pub fn read_page(book: &Path, entry: u32, name: &str) -> std::io::Result<Vec<u8>> {
        fn err(t: impl Into<String>) -> std::io::Error {
            std::io::Error::other(t.into())
        }
        let text = |f: Fail| match f {
            Fail::Encrypted => "the comic archive is encrypted".to_string(),
            Fail::Other(t) => t,
        };
        let mut r = Reader::open(book).map_err(|f| err(text(f)))?;
        let mut n: u32 = 0;
        while let Some(e) = r.next().map_err(|f| err(text(f)))? {
            if n == entry {
                if r.name(e).as_deref() != Some(name) {
                    return Err(err("the comic archive changed since it was opened"));
                }
                if r.is_encrypted(e) {
                    return Err(err("the page is encrypted"));
                }
                if r.size(e).is_some_and(|s| s > PAGE_MAX_BYTES) {
                    return Err(err(too_big()));
                }
                return r.data(PAGE_MAX_BYTES).map_err(err);
            }
            n += 1;
        }
        Err(err(
            "the comic archive changed since it was opened (the page is gone)",
        ))
    }

    #[cfg(all(test, unix))]
    mod tests {
        use super::*;

        /// auditer 528bf6af (T-579): written into a pipe, a zip's sizes stand behind its entries and in the list at its end;
        /// without that end nobody knows them.
        #[test]
        fn an_entry_that_says_no_size_counts_with_what_came_out_of_it() {
            let d = crate::testutil::Scratch::new("archive", "nosize");
            std::fs::write(d.join("p1.png"), "a page").unwrap();
            std::fs::write(d.join("fill.bin"), vec![0u8; 3 << 20]).unwrap();
            let zip = std::process::Command::new("bsdtar")
                .current_dir(&*d)
                .args(["--format", "zip", "-c", "-f", "-", "fill.bin", "p1.png"])
                .output()
                .expect("bsdtar (the libarchive package) runs")
                .stdout;
            let end = memchr::memmem::find(&zip, b"PK\x01\x02").unwrap();
            let book = d.join("cut.cbz");
            std::fs::write(&book, &zip[..end]).unwrap();
            let mut r = Reader::open(&book).ok().unwrap();
            let first = r.next().ok().flatten().unwrap();
            assert_eq!(r.size(first), None);
            r.most.2 = 2 << 20;
            assert!(matches!(r.next(), Err(Fail::Other(e)) if e.starts_with("more than")));
            let mut r = Reader::open(&book).ok().unwrap();
            assert!(r.next().ok().flatten().is_some());
            let page = r.next().ok().flatten().unwrap();
            assert_eq!(r.name(page).as_deref(), Some("p1.png"));
            assert_eq!(r.seen.get().2, 3 << 20);
            // auditer 0022d301 (T-586): the same with a header that says one byte
            let mut lies = zip[..end].to_vec();
            lies[22..26].copy_from_slice(&1u32.to_le_bytes());
            std::fs::write(&book, &lies).unwrap();
            let mut r = Reader::open(&book).ok().unwrap();
            assert!(r.next().ok().flatten().is_some());
            assert!(r.pass, "read by blik, which counts, and not stepped over");
            r.most.2 = 2 << 20;
            // libarchive 3.8 says it itself, once more came out than the header has
            let why = r.next().err().map(|f| match f {
                Fail::Other(e) => e,
                Fail::Encrypted => "encrypted".to_string(),
            });
            let says = ["more than", "ZIP uncompressed data"];
            assert!(why.is_some_and(|w| says.iter().any(|s| w.starts_with(s))));
            assert!(r.seen.get().2 <= (2 << 20) + BLOCK as u64);
        }

        /// auditer a81de9e0 (T-586): a solid book had a limit in bytes and none in time, and a zip whose list says that an
        /// entry is packed into nothing is unpacked inside one call.
        #[test]
        fn a_pass_through_a_book_ends_when_its_time_is_over() {
            let d = crate::testutil::Scratch::new("archive", "late");
            std::fs::write(d.join("fill.bin"), vec![0u8; 3 << 20]).unwrap();
            std::fs::write(d.join("p1.png"), "a page").unwrap();
            for (name, format) in [("a.cb7", "7zip"), ("a.cbz", "zip"), ("a.cbt", "ustar")] {
                let made = std::process::Command::new("bsdtar")
                    .current_dir(&*d)
                    .args(["--format", format, "-c", "-f", name, "fill.bin", "p1.png"])
                    .status();
                assert!(made.unwrap().success());
                let late = |r: &Reader| {
                    // SAFETY: the reader's own, and libarchive does not run now
                    unsafe { (*r.input).until = std::time::Instant::now() };
                };
                let says = |f: Fail| matches!(f, Fail::Other(e) if e.contains("seconds"));
                let mut r = Reader::open(&d.join(name)).ok().unwrap();
                late(&r);
                assert!(r.next().err().is_some_and(says), "{name}: the first header");
                let mut r = Reader::open(&d.join(name)).ok().unwrap();
                assert!(r.next().ok().flatten().is_some());
                late(&r);
                let e = r.data(PAGE_MAX_BYTES).unwrap_err();
                assert!(e.contains("seconds"), "{name}: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comicinfo_says_right_to_left_only_for_yes_and_yes_and_right_to_left() {
        let doc = |v: &str| {
            format!("<?xml version=\"1.0\"?>\n<ComicInfo>\n  <Manga>{v}</Manga>\n</ComicInfo>\n")
        };
        assert_eq!(comicinfo_right_to_left(doc("Yes").as_bytes()), Ok(true));
        assert_eq!(
            comicinfo_right_to_left(doc("YesAndRightToLeft").as_bytes()),
            Ok(true)
        );
        assert_eq!(comicinfo_right_to_left(doc(" yes ").as_bytes()), Ok(true));
        assert_eq!(comicinfo_right_to_left(doc("No").as_bytes()), Ok(false));
        assert_eq!(
            comicinfo_right_to_left(doc("Unknown").as_bytes()),
            Ok(false)
        );
        // no Manga element, and the self-closed empty document
        assert_eq!(
            comicinfo_right_to_left(b"<ComicInfo><Title>A</Title></ComicInfo>"),
            Ok(false)
        );
        assert_eq!(comicinfo_right_to_left(b"<ComicInfo/>"), Ok(false));
        // damaged: cut short, an unclosed Manga, another value, not UTF-8, not ComicInfo at all
        assert!(comicinfo_right_to_left(b"<ComicInfo><Manga>Yes").is_err());
        assert!(comicinfo_right_to_left(b"<ComicInfo><Manga>Yes</ComicInfo>").is_err());
        assert!(comicinfo_right_to_left(doc("Sometimes").as_bytes()).is_err());
        assert!(comicinfo_right_to_left(b"<ComicInfo>\xff\xfe</ComicInfo>").is_err());
        assert!(comicinfo_right_to_left(b"<html></html>").is_err());
    }

    #[test]
    fn comicinfo_is_found_at_the_top_or_in_one_folder() {
        assert!(is_comicinfo_name("ComicInfo.xml"));
        assert!(is_comicinfo_name("comicinfo.XML"));
        assert!(is_comicinfo_name("Book 1/ComicInfo.xml"));
        assert!(!is_comicinfo_name("a/b/ComicInfo.xml"));
        assert!(!is_comicinfo_name("__MACOSX/ComicInfo.xml"));
        assert!(!is_comicinfo_name(".hidden/ComicInfo.xml"));
        assert!(!is_comicinfo_name("ComicInfo.xml.bak"));
    }

    #[test]
    fn books_are_told_by_name_and_pages_by_picture_name() {
        assert!(is_book_name(Path::new("/b/Vol 1.cbz")));
        assert!(is_book_name(Path::new("x.CBR")));
        assert!(is_book_name(Path::new("x.cbt")));
        assert!(is_book_name(Path::new("x.cb7")));
        assert!(!is_book_name(Path::new("x.zip")));
        assert!(!is_book_name(Path::new("cbz")));
        assert!(is_page_name("001.jpg"));
        assert!(is_page_name("ch1/p02.PNG"));
        assert!(!is_page_name("ComicInfo.xml"));
        assert!(!is_page_name(".cover.jpg"));
        assert!(!is_page_name("__MACOSX/._001.jpg"));
        assert!(!is_page_name("a/.hidden/p.jpg"));
        assert!(!is_page_name("clip.mp4"));
        let mut p: Vec<Page> = ["p10.png", "p2.png", "p1.png", "a/p9.png"]
            .iter()
            .enumerate()
            .map(|(i, n)| Page {
                entry: i as u32,
                name: (*n).to_string(),
            })
            .collect();
        sort_pages(&mut p);
        let names: Vec<&str> = p.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["a/p9.png", "p1.png", "p2.png", "p10.png"]);
    }

    #[cfg(feature = "comics")]
    mod books {
        use super::super::imp::entries_where;
        use super::super::*;
        use crate::source::Source;
        use std::path::PathBuf;
        use std::process::Command;
        use std::sync::Arc;

        /// libarchive's own rar / 7z test files (D-235).
        fn fixture(name: &str) -> PathBuf {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/libarchive")
                .join(name)
        }

        /// A fresh scratch folder for one test (pid + name: parallel tests never collide).
        fn scratch(test: &str) -> PathBuf {
            let d =
                std::env::temp_dir().join(format!("blik_archive_{}_{test}", std::process::id()));
            if d.exists() {
                std::fs::remove_dir_all(&d).unwrap();
            }
            std::fs::create_dir_all(d.join("src/ch")).unwrap();
            d
        }

        /// Pictures of different sizes (so a page is told by its size) plus a ComicInfo.xml.
        fn pictures(d: &Path, names: &[&str]) {
            for (i, n) in names.iter().enumerate() {
                let w = 4 + i as u32;
                image::RgbImage::from_pixel(w, 3, image::Rgb([200, 10, 10]))
                    .save(d.join("src").join(n))
                    .unwrap();
            }
            std::fs::write(d.join("src/ComicInfo.xml"), "<ComicInfo/>").unwrap();
        }

        /// bsdtar (libarchive's own tool) writes `book` from the files in `src`, in that order.
        fn bsdtar(d: &Path, book: &str, opts: &[&str], files: &[&str]) -> PathBuf {
            let out = d.join(book);
            let st = Command::new("bsdtar")
                .env("LC_ALL", "C.UTF-8")
                .current_dir(d.join("src"))
                .arg("-c")
                .arg("-f")
                .arg(&out)
                .args(opts)
                .args(files)
                .status()
                .expect("bsdtar (the libarchive package) runs");
            assert!(st.success(), "bsdtar {book}");
            out
        }

        fn names(pages: &[Page]) -> Vec<&str> {
            pages.iter().map(|p| p.name.as_str()).collect()
        }

        #[test]
        fn a_book_opens_with_its_comicinfo_read_in_the_same_pass() {
            let d = scratch("comicinfo");
            pictures(&d, &["p2.png", "p1.png"]);
            std::fs::write(
                d.join("src/ch/ComicInfo.xml"),
                "<ComicInfo><Manga>YesAndRightToLeft</Manga></ComicInfo>",
            )
            .unwrap();
            let manga = bsdtar(
                &d,
                "manga.cbz",
                &["--format", "zip"],
                &["p2.png", "p1.png", "ch/ComicInfo.xml"],
            );
            let b = book(&manga).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(names(&b.pages), ["p1.png", "p2.png"]);
            let info = b.comicinfo.expect("ch/ComicInfo.xml read");
            assert_eq!(comicinfo_right_to_left(&info), Ok(true));
            // the top-level <ComicInfo/> of `pictures`: read, left to right
            let plain = bsdtar(
                &d,
                "plain.cbz",
                &["--format", "zip"],
                &["p1.png", "ComicInfo.xml"],
            );
            let b = book(&plain).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(comicinfo_right_to_left(&b.comicinfo.unwrap()), Ok(false));
            // none at all
            let none = bsdtar(&d, "none.cbz", &["--format", "zip"], &["p1.png"]);
            assert_eq!(book(&none).unwrap().comicinfo, None);
            std::fs::remove_dir_all(&d).unwrap();
        }

        /// The header of a tar entry that claims `size` bytes (over 8 GB in the binary form).
        fn tar_entry(name: &str, size: u64) -> Vec<u8> {
            let mut h = vec![0u8; 512];
            h[..name.len()].copy_from_slice(name.as_bytes());
            h[100..108].copy_from_slice(b"0000644\0");
            h[124..136].copy_from_slice(&[0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            h[128..136].copy_from_slice(&size.to_be_bytes());
            h[148..156].copy_from_slice(b"        ");
            h[156] = b'0';
            h[257..265].copy_from_slice(b"ustar\x0000");
            let sum: u32 = h.iter().map(|b| u32::from(*b)).sum();
            h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
            h
        }

        /// auditer 506c35e1, c51c9cb1 (T-566): what a book claims is refused before it is unpacked.
        #[test]
        fn a_book_past_its_limits_is_refused_at_the_header() {
            let d = scratch("limits");
            let page = d.join("page.cbt");
            std::fs::write(&page, tar_entry("p1.png", 300 << 20)).unwrap();
            // the rest a hole, which takes no room
            let file = std::fs::OpenOptions::new().write(true).open(&page).unwrap();
            file.set_len((300 << 20) + 2048).unwrap();
            let listed = pages(&page).unwrap();
            let e = read_page(&page, 0, &listed[0].name).unwrap_err();
            assert_eq!(e.to_string(), "the page is more than 256 MB");
            let book_of_zeros = d.join("zeros.cbt");
            std::fs::write(&book_of_zeros, tar_entry("fill.bin", 20 << 30)).unwrap();
            let e = book(&book_of_zeros).unwrap_err();
            assert!(
                e.contains("more than 100000 files, or than 16 GB unpacked"),
                "{e}"
            );
            crate::testutil::remove_tree(&d);
        }

        #[test]
        fn books_written_by_bsdtar_list_their_pictures_in_natural_order_and_read_back() {
            let d = scratch("bsdtar");
            let files = ["p10.png", "p2.png", "p1.png", "ch/p3.png"];
            pictures(&d, &files);
            let mut all: Vec<&str> = files.to_vec();
            all.push("ComicInfo.xml");
            let books = [
                bsdtar(
                    &d,
                    "stored.cbz",
                    &["--format", "zip", "--options", "zip:compression=store"],
                    &all,
                ),
                bsdtar(&d, "deflate.cbz", &["--format", "zip"], &all),
                bsdtar(&d, "plain.cbt", &["--format", "ustar"], &all),
                bsdtar(
                    &d,
                    "lzma2.cb7",
                    &["--format", "7zip", "--options", "7zip:compression=lzma2"],
                    &all,
                ),
                bsdtar(&d, "default.cb7", &["--format", "7zip"], &all),
                // A zip with a .cbr name (2 of the owner's 6 .cbr were): the content decides.
                bsdtar(&d, "zip-inside.cbr", &["--format", "zip"], &all),
            ];
            for book in &books {
                let pages = pages(book).unwrap_or_else(|e| panic!("{e}"));
                assert_eq!(
                    names(&pages),
                    ["ch/p3.png", "p1.png", "p2.png", "p10.png"],
                    "{}",
                    book.display()
                );
                for p in &pages {
                    let want = std::fs::read(d.join("src").join(&p.name)).unwrap();
                    let src = Source::Archive {
                        book: Arc::new(book.clone()),
                        entry: p.entry,
                        name: p.name.as_str().into(),
                    };
                    let got = src.read_bytes().unwrap();
                    assert_eq!(got, want, "{} {}", book.display(), p.name);
                    let img = image::load_from_memory(&got).unwrap();
                    assert_eq!(img.height(), 3);
                    assert_eq!(src.label(), p.name.rsplit('/').next().unwrap());
                    assert_eq!(src.ext().as_deref(), Some("png"));
                    assert!(src.path().is_none() && src.is_page());
                    assert_eq!(src.location(), format!("{}:{}", book.display(), p.name));
                }
                // The entry's name is checked: a book changed under blik reads no wrong page.
                let e = read_page(book, pages[0].entry, "other.png")
                    .unwrap_err()
                    .to_string();
                assert!(e.contains("changed since it was opened"), "{e}");
            }
            std::fs::remove_dir_all(&d).unwrap();
        }

        /// T-423 (auditer cd5512f452faa831): only zip, rar, rar5, tar and 7z open, with no filter: a
        /// cpio archive and a gzip-compressed tar named as books are refused as libarchive's
        /// unrecognised format (the formats and filters `_all` registered are gone).
        #[test]
        fn only_the_five_book_containers_open() {
            let d = scratch("formats");
            pictures(&d, &["p1.png"]);
            for (book, opts) in [
                ("cpio.cbz", &["--format", "cpio"][..]),
                ("gzip.cbt", &["--format", "ustar", "-z"][..]),
            ] {
                let path = bsdtar(&d, book, opts, &["p1.png"]);
                let e = pages(&path).unwrap_err().to_string();
                assert!(e.contains("Unrecognized archive format"), "{book}: {e}");
            }
            std::fs::remove_dir_all(&d).unwrap();
        }

        #[test]
        fn a_books_cover_is_its_first_page_and_its_count_is_kept() {
            let d = scratch("cover");
            let files = ["p10.png", "p2.png", "p1.png"];
            pictures(&d, &files);
            let book = bsdtar(&d, "c.cbz", &["--format", "zip"], &files);
            assert_eq!(page_count(&book), None);
            let want = std::fs::read(d.join("src/p1.png")).unwrap();
            assert_eq!(cover(&book).unwrap(), want);
            assert_eq!(page_count(&book), Some(3));
            // Through the list's source: a book in a folder is a file whose bytes are its cover.
            let src = Source::File(book.clone());
            assert!(src.is_book() && src.path().is_some() && !src.is_page());
            assert_eq!(src.read_bytes().unwrap(), want);
            let empty = bsdtar(&d, "empty.cbz", &["--format", "zip"], &["ComicInfo.xml"]);
            let e = cover(&empty).unwrap_err().to_string();
            assert!(e.contains("no pictures in the comic book"), "{e}");
            assert_eq!(page_count(&empty), Some(0));
            std::fs::remove_dir_all(&d).unwrap();
        }

        #[test]
        fn a_7z_name_outside_ascii_survives_the_c_locale() {
            // The Rust KB: in the "C" locale libarchive drops a 7z's names it cannot convert.
            let d = scratch("utf8");
            let name = "strana-\u{10d}.png";
            pictures(&d, &[name]);
            let book = bsdtar(&d, "utf8.cb7", &["--format", "7zip"], &[name]);
            // macOS' own libarchive takes the letter and its mark apart
            let apart = "strana-c\u{30c}.png";
            let want = if cfg!(target_os = "macos") {
                apart
            } else {
                name
            };
            assert_eq!(names(&pages(&book).unwrap()), [want]);
            std::fs::remove_dir_all(&d).unwrap();
        }

        #[test]
        fn libarchives_rar4_and_rar5_files_read_whole() {
            let any = |_: &str| true;
            for (file, name, size) in [
                ("test_read_format_rar.rar", "testdir/test.txt", 20),
                ("test_read_format_rar5_stored.rar", "helloworld.txt", 29),
                ("test_read_format_rar5_compressed.rar", "test.bin", 1200),
                ("test_read_format_rar5_solid.rar", "test4.bin", 4096),
            ] {
                let book = fixture(file);
                let list = entries_where(&book, &any).unwrap_or_else(|e| panic!("{e}"));
                let p = list.iter().find(|p| p.name == name).expect(name);
                assert_eq!(
                    read_page(&book, p.entry, name).unwrap().len(),
                    size,
                    "{file}"
                );
                // No picture inside: a book of no pages, not a refusal.
                assert!(pages(&book).unwrap().is_empty(), "{file}");
            }
        }

        #[test]
        fn encrypted_books_are_refused_in_blik_words() {
            let any = |_: &str| true;
            for file in [
                "test_read_format_rar_encryption_data.rar",
                "test_read_format_rar_encryption_partially.rar",
                "test_read_format_rar_encryption_header.rar",
                // macOS' own libarchive, 3.7.4, says it of no rar5 page: there each fails when it is read
                #[cfg(not(target_os = "macos"))]
                "test_read_format_rar5_encrypted.rar",
                "test_read_format_rar5_encrypted_filenames.rar",
                "test_read_format_7zip_encryption.7z",
                "test_read_format_7zip_encryption_header.7z",
            ] {
                let e = entries_where(&fixture(file), &any).unwrap_err();
                assert!(
                    e.contains(
                        "the comic archive is encrypted (blik opens no password-protected books)"
                    ),
                    "{file}: {e}"
                );
            }
        }

        #[test]
        fn damaged_and_multi_volume_books_are_refused_in_blik_words() {
            let d = scratch("damaged");
            let junk = d.join("junk.cbz");
            std::fs::write(&junk, b"not an archive at all, only words").unwrap();
            let one_part = fixture("test_read_format_rar5_multiarchive.part01.rar");
            let any = |_: &str| true;
            // macOS' own libarchive, 3.7.4, lists the first part of several: its page fails when it is read
            let refused = if cfg!(target_os = "macos") { 1 } else { 2 };
            for book in [junk.as_path(), one_part.as_path()]
                .into_iter()
                .take(refused)
            {
                let e = entries_where(book, &any).unwrap_err();
                assert!(e.contains("blik cannot read this comic archive"), "{e}");
                assert!(e.contains("libarchive: "), "{e}");
            }
            let e = pages(&d.join("missing.cbz")).unwrap_err();
            assert!(e.contains("blik cannot read this comic archive"), "{e}");
            std::fs::remove_dir_all(&d).unwrap();
        }
    }
}
