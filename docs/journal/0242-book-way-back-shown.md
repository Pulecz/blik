# 0242 - The way back from a comic book shown (T-189)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-239 (the opened book's line and the Go menu row name the key back); D-237,
  D-150; DESIGN 26.1
- **Done when (TASKS T-189, ruled 2026-11-07, "Line + Go menu (Recommended)"):** (1) a book opened
  (Enter, Open, `blik BOOK.cbz`) says "NAME: N pages - alt+Up goes back" (the live key; no clause
  when nothing is bound); (2) the Go menu has "Leave the comic book" with its key, greyed outside a
  book; (3) tests: blik-core unit (the Go row, its label, its default key), ipc-test (the line); (4)
  the owner's look (H-104).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
H-103's note: "missing tooltip for alt+up". Once a book was open, nothing on screen said how to get
out of it: the key that leaves a book (`leave_book`, alt+Up) sat in no menu and on no button, and
the line on opening said only "a2.cbz: 3 pages". Now that line reads "a2.cbz: 3 pages - alt+up
goes back", for a book opened by Enter, by Open (ctrl+o) and from the command line, and the Go
menu (F10, or the menu bar in the menus and full modes) ends with "Leave the comic book" and alt+up
beside it, as every menu row shows its key. Outside a book that row is greyed, the way an unset
target's row is, so a click on it cannot answer "not inside a comic book". A book of one page says
"1 page".

The key is written as the menus write it (`alt+up`), because it is read from the same table: a
user who binds `leave_book` to another key sees that key in both places, and with nothing bound
the line drops its clause instead of naming a key that does nothing.

## Concepts explained (Rust)
- **One place for the line.** The three ways a book opens (Enter, Open, the command line's start)
  call one method, `book_opened`, which builds the line from a plain function
  (`opened_book_line`). A plain function takes values and returns a string, so a unit test checks
  it without a window; the method only adds where the key comes from and the `--verbose` print.
- **The registry and the front-end.** The menus are a list in blik-core (`GO`), which knows no
  window; blik's front-end draws each row and decides whether it is enabled
  (`entry_label`). So the core says "Leave the comic book belongs in Go", and the front-end says
  "greyed while no book is open" (`book_return` is empty).

## Key files walked
- `crates/blik-core/src/chrome.rs` - `GO`, `Command::label`, the test
  `the_go_menu_shows_the_way_out_of_a_book_with_its_key`.
- `crates/blik/src/chrome.rs` - `entry_label` (the greyed row).
- `crates/blik/src/main.rs` - `book_opened`, `opened_book_line`, `open_book`, the command line's
  start; the test `an_opened_book_names_its_pages_and_the_key_back`.
- `scripts/ipc-test.py` - the `book:` and `shelf:` checks of the line.

## Measured
- `just test` 521 passed (2 new), `just test-minimal` 442; clippy zero warnings with the package
  features and with `--no-default-features`; `just fmt-check`.
- `just ipc-test` 218/218 on the headless rig (2 new: `blik book.cbz` prints "blik: book opened
  book.cbz: 3 pages - alt+up goes back"; Enter on a2.cbz in its folder prints the same for a2.cbz);
  `just chrome-test` 34/34 (the menu bar's five menus unchanged).
- The release 0.6.67 (D-228): `just test-package` 1042 passed; on the packaged binary (sha256
  1118fefd...) `just installed-test` chrome 33/33, dialog 31/31, video 223/223 in 277 s (D-231's
  limit 300 s), and `just ipc-test` 218/218.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the `--verbose` line is printed where the status is set, and H-103 showed that a
  status line set when a book is shown reaches the screen. **Would break if:** another line
  replaced it in the same frame; the headless check reads the print, not the pixels (H-102's
  lesson), so the owner's look (H-104) is the check on screen.
- **Assumed:** a greyed menu row is the clearer answer outside a book than a row that answers
  "not inside a comic book" (the option as picked said the latter; the plan of 2026-11-07, which
  the owner approved, greys it).
- **Assumed:** a build without `comics` (the minimal one) opens no book, so it draws no Leave the
  comic book row; the registry keeps the row for every build, the front-end skips it.
- **Not covered:** a headless check that the row is greyed (the menus are drawn only when opened;
  no check opens the Go menu). H-104 looks at it.

## How to verify
- `cargo test -p blik-core chrome` and `cargo test -p blik opened_book`.
- `just ipc-test` (the `book:` and `shelf:` T-189 checks).
- On a screen: the owner's H-104 (h104.sh).

## The owner's package test (H-104, 2026-11-07)
- The installed package 0.6.67-1: `blik --version` CHECK ok, `comics` in the build; /usr/bin/blik
  sha256 1118fefd... is the binary the installed-test ran on (D-228).
- On screen, the H-103 folder again: on a-photo.jpg the Go menu's last row "Leave the comic book"
  had alt+up beside it and was greyed: yes; the line "b-book.cbz: 5 pages - alt+up goes back" was
  seen when the book opened: yes; inside the book the row was active and a click on it brought the
  folder back on b-book.cbz: yes. The book unchanged (CHECK ok). Notes: none.
- The owner: "h104 done". Tagged v0.6.67.
