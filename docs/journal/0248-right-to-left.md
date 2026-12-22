# 0248 - A manga book reads right to left (T-181)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-234 (right to left from ComicInfo.xml, a session key), D-242 (alt+b, which keys
  trade, the damaged file); DESIGN 26.2
- **Done when (TASKS T-181, agreed 2026-11-07):** (1) ComicInfo.xml Manga = Yes / YesAndRightToLeft
  opens right to left: Left = next, Right = previous, a spread's pages swapped; next / prev
  elsewhere (Page Down, the socket) keep their direction; the opening line says "right to left";
  (2) `alt+b` (`reading_order`) flips the reading order for the session, nothing stored; (3) unit
  tests of the ComicInfo read (Yes, YesAndRightToLeft, No, missing, damaged), ipc-test on a manga
  book; (4) the owner's look (H-105).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Manga is read from right to left: the next page is to the left, and in a two-page spread the first
page sits on the right. A book says so in its ComicInfo.xml (`<Manga>Yes</Manga>` or
`YesAndRightToLeft`), the file comic tools write inside the archive. blik now reads that file in the
same pass that lists the pages (one more small entry, under 64 KiB), and such a book opens right to
left: its line says "N pages, right to left", Left goes to the next page and Right back, and a pair
shows its first page on the right. Only the arrow keys trade: Page Down, a click and the socket's
playlist-next keep meaning next, so the media library organizer and a mouse user are not turned
round. `alt+b` flips the order for the list on screen, for a book without the file or a folder of
manga pages; a new list starts again from its own ComicInfo.xml, so nothing is remembered (D-234).

A ComicInfo.xml that is cut short, names another value or is not text reads as no file at all:
the book reads left to right and `--verbose` says why.

## Concepts explained (Rust)
- **No XML library.** blik reads one element with no attributes or children, so a plain search for
  `<Manga>` and `</Manga>` inside a document that opens and closes `<ComicInfo>` is enough, and no
  new dependency (with its own D-row and audit) comes in. The function takes bytes and returns
  Ok(right to left or not) or Err(why), so each case is a unit test.
- **The same pass.** libarchive reads an archive forward. The page list is made by walking every
  header once; the ComicInfo.xml's bytes are read when the walk passes it, so a book costs no
  second opening.

## Key files walked
- `crates/blik-core/src/archive.rs` - `book`, `Book`, `is_comicinfo_name`,
  `comicinfo_right_to_left`, the tests.
- `crates/blik/src/main.rs` - `book_sources`, `book_opened`, `opened_book_line`, the arrow keys'
  swap in the command loop, the pair's sides; `crates/blik/src/spreads.rs` - `reading_order`.
- `crates/blik-core/src/input.rs` - `reading_order` on `alt+b`; `chrome.rs` - View > Pages.
- `scripts/ipc-test.py` - the `manga:` checks.

## Measured
- `just test` 532 passed (the ComicInfo read: Yes, YesAndRightToLeft, " yes ", No, Unknown, no
  element, `<ComicInfo/>`, cut short, an unclosed Manga, another value, not UTF-8, not ComicInfo;
  where the file may sit; a book read in one pass with its ComicInfo.xml in a folder), `just
  test-minimal` 451; clippy zero warnings both ways (the first version sliced strings by index,
  which the repository's lints refuse; it uses `split_once` now).
- `just ipc-test` 266/266 (17 `manga:` checks): the opening line "manga.cbz: 5 pages, right to
  left - alt+up goes back"; Left -> page 2, Right -> page 1; the socket's playlist-next still goes
  on; with spreads, page 2 is drawn on the right of page 3; `alt+b` then Right goes on; a damaged
  ComicInfo.xml prints its reason and the book opens left to right.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ComicInfo.xml sits at the archive's top level or in its one folder, as comic tools
  write it. **Would break if:** a tool nests it deeper; the book then reads left to right and
  `alt+b` is the way.
- **Assumed:** the `Manga` element is written without attributes or a namespace prefix, as the
  ComicInfo schema has it. **Would break if:** a writer adds `<Manga xml:lang="..">`; blik then
  finds no `<Manga>` and reads left to right (the safe side).
- **Not covered:** a right-to-left book's grid (it stays in reading order left to right, as every
  grid in blik); the slideshow's direction (it follows next, as the socket does).

## How to verify
- `cargo test -p blik-core --features comics comicinfo`.
- `just ipc-test` (the `manga:` checks).
- On a screen: the owner's H-105.

## The owner's package test (H-105, 2026-11-07)
- The same package and script as journal 0247's H-105. On screen, manga.cbz (5 cards, ComicInfo.xml
  Manga = YesAndRightToLeft): the line "manga.cbz: 5 pages, right to left - alt+up goes back": yes;
  Left went to page 2, Right back to page 1: yes; after b and Left, pages 2 and 3 together with 2 on
  the right: yes; after alt+b (its line "reading order: left to right") Right went on to page 4:
  yes. Notes: none.
- The owner: "h105 done". Tagged v0.6.68.
