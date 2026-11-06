# 0237 - Comic archives on the command line (T-086)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-157 (libarchive behind `comics`), D-235 (libarchive's rar test files in the
  repo), D-236 (each page read by reopening the book); DESIGN 26
- **Done when (TASKS T-086, agreed 2026-11-06, "Split, T-086 first (Recommended)"):** (1) a
  cargo feature `comics` in the package, the system libarchive through blik's own small FFI;
  (2) `blik BOOK.cbz` (.cbr / .cbt / .cb7, the format from the content) opens the book's
  pictures in natural order, in the viewer and as thumbnails in the grid; (3) a page is
  view-only like a URL picture, no page written to disk; (4) an encrypted or damaged book is
  refused in blik's own words; (5) tests in `just test` (bsdtar-made books, libarchive's
  rar4 / rar5 files); (6) a headless open over the socket (count, names, next); (7) the
  owner's look at a CC0 book on screen (H-101).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
`blik BOOK.cbz` now opens a comic book: blik lists the pictures inside it, in the order a
person reads the names (`p2` before `p10`), and shows them one page at a time; Enter shows them
as thumbnails in the grid. `.cbr`, `.cbt` and `.cb7` work the same, and what is inside decides
how it is read, not the name: two of your six `.cbr` books were zips inside (bag's H-9), and
they open. Nothing is unpacked to disk: each page is read from the book into memory when it is
shown or read ahead. A page is view-only, like a picture over http: the cull keys and Delete
say "a page inside a comic archive is view-only", rotate / crop / the file tools refuse too.
An encrypted book is refused at the start with "the comic archive is encrypted (blik opens no
password-protected books)"; a damaged one with "blik cannot read this comic archive (damaged,
or a format libarchive does not read; libarchive: ...)". A book among other files is refused
(one book at a time). Books in the folder tree, Open and a folder's list are T-182; spreads
T-180; manga T-181.

How it reads (DESIGN 26, D-236): at the start, one pass over the book's table of contents
makes the page list; each page read opens the book again and reads forward to that page, so
the read-ahead's workers never share a reader. That costs 1-5 ms a page in zip, tar, rar and
ordinary 7z (bag's S5); a "solid" 7z made with the older LZMA method is slow late in the book
(page 100 about 4.4 s), a written limit none of your books hits.

## Concepts explained (Rust / C libraries)
- **dlopen instead of linking.** A C library named at link time is loaded, with everything it
  needs, before `main` on every start. libarchive brings 12 more libraries (libcrypto,
  libxml2, ICU, ...), about 1.3 ms per start, timed by opening it in a fresh process (1.2 to
  1.7 ms over five runs). blik opens it at the first book instead, as it does libmpv (D-214),
  and looks up the 14 functions it calls. The package still depends on libarchive; namcap
  will call it "not needed", because the linker no longer names it.
- **The C locale.** A Rust program never calls `setlocale`, so C libraries inside it run in
  the "C" locale, plain ASCII. libarchive then cannot convert a 7z's names outside ASCII and
  drops them: the page vanishes from the list, with only a warning. The Rust KB has this
  lesson from ds; blik switches the reading thread alone to C.UTF-8 (`uselocale`) for the
  length of each book read, so the rest of the process (libmpv's threads) is untouched. The
  test of a 7z page named `strana-` plus a c with a caron fails without it (probed: the list
  came back empty) and passes with it.
- **A `Source` without a path.** Every picture blik shows comes from a `Source`: a file, a
  URL, and now a page (`Source::Archive`: the book, the entry's number and its name). A
  page has no file path, which is exactly what the file operations check before they act,
  and what the on-disk thumbnail cache keys on, so pages never reach that cache.

## Key files walked
- `crates/blik-core/src/archive.rs` - the FFI (`Lib`, opened once), `Utf8Ctype` (the thread's
  locale), `Reader` (one open book, freed on drop), `pages` / `read_page`, the refusal words,
  `is_book_name` / `is_page_name` / `sort_pages`; tests on bsdtar-made books and the fixtures.
- `crates/blik-core/src/source.rs` - `Source::Archive`, `is_page`.
- `crates/blik/src/main.rs` - the start's book branch, the view-only gate in the command
  dispatch, the usage line, `--version`'s `comics`.
- `crates/blik-core/tests/fixtures/libarchive/` - libarchive's 12 test files, COPYING, README.
- `scripts/ipc-test.py` - the `book:` checks.

## Measured
- `just test` 517 passed (6 new: books by bsdtar in six forms, the 7z name, rar4 / rar5 read
  whole, seven encrypted books refused, damaged and one multi-volume part refused);
  `just test-minimal` 439; clippy zero warnings both ways.
- `just ipc-test` 183/183 on the headless rig (the packaged 0.6.64 binary, 22 s), 22 of them
  the book's: 3 pages from 3 pictures and a ComicInfo.xml, the paths `BOOK:p1.jpg`,
  `BOOK:p2.jpg`, `BOOK:p10.jpg` in that order, next shows page 2, Right / Left move a page,
  `1` and Delete refused with the line, Enter's grid draws all three
  thumbnails (each colour on screen), the book's sha256 unchanged after; a junk `.cbz` and a
  book with no picture refused at the start (exit 1), a book with another file (exit 2).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libarchive names encryption in its text whenever an encrypted header stops the
  listing (rar4, rar5, 7z all do, bag's S5 and the tests). **Would break if:** a new libarchive
  rewords it; that book would then be called damaged, not encrypted, still refused.
  **DESIGN bet:** DESIGN 26.
- **Assumed:** an entry's number and name stay fixed while blik shows the book. **Would break
  if:** the book is rewritten under blik; the read checks the name and says "the comic archive
  changed since it was opened" instead of showing a wrong page.
- **Assumed:** `libarchive.so.13` is the soname (libarchive 3.x). **Would break if:** libarchive
  4 changes it; the first book then says "cannot load libarchive.so.13 (the libarchive
  package)".
- **Risk:** a solid LZMA1 7z reads slowly late in the book (D-236); not one of the owner's
  books (H-9), so not optimised.
- **Not covered:** real rar books (the owner's four rar4 books were read by bag's S5, H-9, not by
  this build); a book of thousands of pages (the listing is one pass over headers, untimed).

## How to verify
- `cargo test -p blik-core --features comics archive` (6 tests).
- `just ipc-test` (the `book:` checks).
- The release's `just installed-test` on the packaged binary: chrome 33/33, dialog 29/29,
  video 223/223 in 279 s (D-231's limit is 300 s).
- On a screen: the owner's H-101 (h101.sh): a CC0 book made by the script, pages, the grid, a
  refused cull key.

## The owner's package test (H-101, 2026-11-07)
- The installed package 0.6.64-1: `blik --version` CHECK ok, comics in the build; /usr/bin/blik
  sha256 8f9c3d76... is the binary the installed-test ran on (D-228).
- On screen, a 10-page CC0 book: pages in order page-1 .. page-10, each a photo: yes; 1 and
  Delete showed the view-only line, the page staying: yes; the grid's ten thumbnails: yes; the
  same zip named .cbr opened on page 1: yes. The book unchanged and nothing new beside it (CHECK
  ok). Notes: none. The owner: "H101 done". Tagged v0.6.64.

## Rust KB feedback
- os-services.md, "A C library in a Rust binary runs in the C locale": confirmed in a second
  repo (blik, libarchive through dlopen): a 7z page named outside ASCII vanished from the
  listing with the guard off, came back with it on. A variant the lesson could name: where the
  library is only called from known code paths, `newlocale(LC_CTYPE_MASK, "C.UTF-8", null)`
  once plus `uselocale` around each use (restored on drop) fixes it per thread, with no
  process-wide setlocale and no first-statement-of-main constraint; libarchive honours the
  thread's locale (its conversions use the C library's per-thread state).
