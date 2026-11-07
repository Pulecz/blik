# 0238 - Comic books in a folder's list (T-182)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-237 (books in a folder's list, Enter / alt+Up, the cull keys on the book
  file); D-236, D-157; DESIGN 26.1
- **Done when (TASKS T-182, ruled 2026-11-07, "Item with cover (Recommended)", "Enter opens,
  alt+Up back (Recommended)", "Act on the book file (Recommended)", "Split in two
  (Recommended)"):** (1) with `comics`, a GUI folder list holds books in natural order beside the
  pictures, the batch CLI tools never see them; (2) a book's grid thumbnail and viewer picture are
  its first page, read off the window thread, the viewer's status line names the book and its
  page count; (3) Enter on a book (viewer or grid) opens it, the mode kept; alt+Up returns to the
  book's folder with the cursor on the book (also after `blik BOOK.cbz`), outside a book it says
  so; (4) the cull keys, Delete and undo act on the book file, rotate / flip / crop / shrink /
  convert / copy image refuse a book with a line; (5) Open (ctrl+o) on a book opens it like
  Enter; (6) tests: blik-core unit tests, ipc-test, dialog-test; (7) the owner's look (H-102).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A folder with comic books in it now shows each book in its list, beside the pictures, in the
same natural order (`a2.cbz` before `a10.jpg`). A book is shown by its first page: a thumbnail
in the grid, the picture in the viewer, with the line "a2.cbz: a comic book, 3 pages - Enter
opens it". Enter opens the book: its pages replace the list, in the viewer or the grid, whichever
was up. alt+Up leaves the book: the folder comes back with the cursor on the book, so Right and
Enter read the next one. alt+Up outside a book says "not inside a comic book". Open (ctrl+o) on
a book opens it the same way; alt+Up from there loads the book's own folder, as after
`blik BOOK.cbz`.

In the folder's list a book is a file like a picture: armed 1-9 move it to a target, Delete
trashes it, u brings it back. That is the point of the owner's "Act on the book file": a comics
folder can be sorted in blik without a file manager. What would treat it as a picture refuses
with "a2.cbz is a comic book, not a picture": the rotate and flip write-backs, crop, shrink,
convert, the video tools, copy image and save a copy. Those would get the cover's bytes and
write them over, or as, the book. Pages inside a book stay view-only (T-086).

The batch tools (`blik check`, `shrink`, `convert`, `pack`, ...) list folders with the same code
and never see a book: the switch that lets books into a list is flipped by the window's start
only, after those tools have run and exited, as videos are (D-180).

## Concepts explained (Rust)
- **A process-wide switch.** `scan::set_list_books` sets an `AtomicBool`, a true / false that
  any thread may read without a lock. The folder scan asks it per file. A plain `static bool`
  could not be changed after the start; a lock would be heavier than one flag needs.
- **A cover with no new code path.** The read-ahead, the grid's thumbnail workers and the viewer
  all ask a `Source` for its bytes. A `Source::File` whose name is a book answers with its first
  page's bytes (`archive::cover`), so all three show a book with no change of their own, off the
  window thread as before. The decoder looks at the bytes, not at `.cbz`, so it reads the JPEG
  or PNG inside. The page count is kept beside the book's path and modification time while the
  cover is read, which is how the status line knows it without opening the book again.
- **One command, two meanings.** Enter is bound to the grid toggle. blik asks, when the command
  comes, whether the item under the cursor is a book (and no compare view, collage or tiles is
  up); a book opens, anything else toggles the grid. The key tables did not change, so a user who
  rebinds the grid toggle moves "open a book" with it.
- **The way back (`BookReturn`).** Opening a book stores where it came from: the folder list it
  sat in (recursive as it was) when it was in the list, else its own folder. Every other new list
  (a folder, the dialog's several files, a socket's loadlist) forgets it, through one helper
  (`forget_list`) that also drops the caches keyed on the old list's ids.

## Key files walked
- `crates/blik-core/src/scan.rs` - `set_list_books`, `is_listed`.
- `crates/blik-core/src/archive.rs` - `cover`, `page_count`.
- `crates/blik-core/src/source.rs` - the cover read for a book, `is_book`.
- `crates/blik-core/src/input.rs`, `default-config.toml` - `leave_book` on alt+Up in the viewer
  and the grid.
- `crates/blik/src/main.rs` - `open_book`, `leave_book`, `forget_list`, `book_sources`,
  `book_line`, the refusal for books, Enter on a book, Open on a book, the start's switch.
- `scripts/ipc-test.py` (`shelf:`), `scripts/dialog-test.py` (Open on a book).

## Measured
- `just test` 519 passed (2 new: books listed only once the switch is on; a book's cover is its
  first page's bytes and its count is kept); `just test-minimal` 440; clippy zero warnings with the
  package features and with `--no-default-features`; `just fmt-check`.
- `just ipc-test` 208/208 on the headless rig (the release build), 25 of them the `shelf:` checks:
  a folder of 2 pictures, a `.cbz` and a zip named `.cbr` lists 4 in natural order; the `.cbz`
  shown by its cover with the line "a2.cbz: a comic book, 3 pages - Enter opens it"; Enter opens
  it (3 pages, `BOOK:p1.jpg`) without the grid; alt+Up back, the cursor on it; Enter on a picture
  still toggles the grid; in the grid Enter opens the `.cbr` and alt+Up lands on it, the grid
  kept; alt+Up outside a book says so; alt+r refused with the line; armed `1` moves the book
  into target 1 (the list holds 3), `u` brings it back, its sha256 unchanged.
- `just dialog-test` 31/31: Open with a `.cbz` path opens the book (2 pages, `1.png` first),
  alt+Up loads its folder with the cursor on the book.
- The release 0.6.65 (D-228): `just test-package` 1038 passed; on the packaged binary (sha256
  df5dbb97...) `just installed-test` chrome 33/33, dialog 31/31, video 223/223 in 276 s (D-231's
  limit 300 s), and `just ipc-test` 208/208.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a book's cover read costs one listing plus one page read (1-5 ms a book in zip,
  tar, rar and ordinary 7z, bag's S5), so a grid of books fills about as fast as a grid of
  JPEGs. **Would break if:** a folder of solid LZMA1 7z books (D-236's slow case) is shown; page
  1 is the cheap end of such a book, so the cover stays fast, only late pages are slow.
  **DESIGN bet:** DESIGN 26.1.
- **Assumed:** the page count kept per path and modification time stays right. **Would break
  if:** a book is rewritten within the file system's time resolution; the line would show the
  old count until the next cover read, no page is affected.
- **Risk:** in the viewer on a book, Enter opens it, so the grid is reached by moving off the
  book first (Enter's two meanings, the owner's choice in D-237). In `--keys=mpv` the grid keys
  (Shift+Enter, F8) are the ones that open a book (DESIGN 26.1).
- **Risk:** a book marked among pictures for a bulk rotate or an export fails there as a file
  those tools cannot read (the refusal looks at the current item only; a written limit).
- **Not covered:** books in the folder tree (not chosen, D-237); the next / previous book from
  inside one (alt+Up, Right, Enter); real rar books in a folder (the rar fixtures are read whole
  by the unit tests, the folder checks use zip books).

## How to verify
- `cargo test -p blik-core --features comics` (the list switch, the cover and its count).
- `just ipc-test` (the `shelf:` checks) and `just dialog-test` (Open on a book).
- On a screen: the owner's H-102 (h102.sh).

## The owner's package test (H-102, 2026-11-07)
- The installed package 0.6.65-1: `blik --version` CHECK ok, comics in the build; /usr/bin/blik
  sha256 df5dbb97... is the binary the installed-test ran on (D-228).
- On screen, a folder of 3 CC0 photos, a 5-page .cbz and a 3-page zip named .cbr: the grid showed
  both books by their first page: yes; Enter opened each book, in the grid and in the viewer: yes;
  alt+Up went back with the cursor on the book each time: yes; c then 1 moved d-book.cbr away and u
  brought it back: yes (CHECK ok: back in shelf/, target/ empty, sha256 unchanged).
- **The line "d-book.cbr: a comic book, 3 pages - Enter opens it": no, not seen.** The headless
  check had read only blik's `--verbose` stdout line, which says the line was set, not that it was
  on screen; the line fades after 5 s. Which of the two hid it is checked on the rig's screen in
  T-183.
- The owner's note: "It's not clear from thumbnail that it's a book, the thumbnail overview doesn't
  have names". Ruled the same day (T-183): a plate with a book icon and the page count on a
  book's grid cell and on its cover in the viewer.
- The owner: "h102 done". Tagged v0.6.65, as 0.6.60 was with H-97's unseen line (T-177): nothing
  in 0.6.65 is worse than 0.6.64, and the mark comes in 0.6.66.
