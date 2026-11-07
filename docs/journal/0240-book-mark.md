# 0240 - A comic book marked on screen: icon + page count (T-183)

- **Date:** 2026-11-07
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-238 (the mark); D-237, D-150 (the plate), D-144 (the icon font), D-186 (a
  video's mark in the grid)
- **Done when (TASKS T-183, ruled 2026-11-07, "Icon + count, both (Recommended)"):** (1) a book's
  grid cell and the viewer's cover carry a dark plate in the bottom-right corner with the book
  glyph and the page count (the word "book" without `chrome-icons`); (2) the icon font loads at
  the first book mark; (3) the 5 s line unchanged; (4) ipc-test pixel checks for the plate (a
  book's grid cell, the viewer's cover, none on a picture) and for the book line on screen within
  5 s; (5) the owner's look (H-103).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
H-102 found two things: in the grid nothing told a book from a picture (a book's thumbnail is just
its cover), and the viewer's line "d-book.cbr: a comic book, 3 pages - Enter opens it" went
unseen. Now every book carries a small dark plate in its cover's bottom-right corner: a book
icon and the page count. It sits on each book's cell in the grid and on the cover in the viewer,
and it does not fade. The line stays as it was.

Why the line went unseen is settled now: the new pixel checks find it on the screen as soon as
the cover lands, and gone 5 s later. It was drawn; it faded before it was read. That is the case
for a mark that stays.

## Concepts explained (Rust / egui)
- **A font that arrives one frame late.** The icon font (Phosphor) is not loaded at the start: it
  joins egui's fonts the first time it is needed, as for the toolbar (D-144), so a start with no
  book pays nothing. egui can draw text in a new font only from the next frame on; drawing it in
  the same frame panics (GUI KB lesson "A font added with `add_font` is live from the next
  pass"). `load_icons` answers "not yet" on its first call, so the first frame draws the word
  "book" and the next one the icon. A build without the `chrome-icons` feature keeps the word.
- **No file access while drawing.** The page count comes from the cover's read (journal 0238),
  but asking for it checks the file's modification time, a disk call. On the owner's sshfs folder
  that could be a network round trip, and the grid draws every visible cell on every frame. So
  the count is asked once, when a book's thumbnail or cover arrives, and kept per list item
  (`book_pages`); drawing only reads that map. A new list forgets it.

## Key files walked
- `crates/blik/src/chrome.rs` - `draw_book_mark` (the plate), the `book` glyph, `load_icons`.
- `crates/blik/src/grid.rs` - `sync_textures` keeps a book's count, `draw_cell` draws the plate.
- `crates/blik/src/main.rs` - `book_pages`, the cover's upload keeps the count, the viewer draws
  the plate once the shown texture is the book's.
- `scripts/ipc-test.py` - `grab`, `colour_boxes`, `corner_counts`, `light_in` and the `shelf:`
  pixel checks.

## Measured
- `just test` 519 passed, `just test-minimal` 440, clippy zero warnings with the package features
  and with `--no-default-features`, `just fmt-check`.
- `just ipc-test` 216/216 on the headless rig (8 new): the book's cover has a dark plate with
  light text in its bottom-right corner; the book line is on screen (bottom left) when the cover
  lands, gone after `blik: status faded`, the mark still there; a1.jpg, a picture of the cover's
  exact red, has no mark; in the grid a1.jpg / a2.cbz / a3.cbr read none / mark / mark.
- One look at rig screenshots of the test's own red fixtures (deleted after): with the bench build
  (no `chrome-icons`) the plate says "book 3"; built with the package's features it shows the
  book icon and "3", on the viewer's cover and on both book cells, none on a1.jpg.

- The release 0.6.66 (D-228): `just test-package` 1038 passed; on the packaged binary (sha256
  5aea4215..., with `chrome-icons`) `just installed-test` chrome 33/33 and video 223/223 in 283 s
  (D-231's limit 300 s); its dialog part was refused at the rig's start by foreign load (2.9 busy
  cores, the bar 1.5) and passed alone, 31/31, once the load fell; `just ipc-test` 216/216, so the
  pixel checks pass with the icon too.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a book's thumbnail comes from its cover's read, which keeps the count. **Would
  break if:** the disk thumbnail cache is on (off by default, D-112) and serves the thumbnail:
  then no cover is read and the plate shows the icon alone until the book is opened or shown
  in the viewer.
- **Assumed:** a plate about 40x20 px in a corner hides nothing that matters on a cover. **Would
  break if:** the owner finds it in the way; the case against was stated with the pick (D-238).
- **Risk:** the pixel checks find the plate by its colours (a dark patch with light pixels on a
  red cover); a chrome change that put another dark plate in that corner would pass them. The
  picture of the same red is the control that catches a plate on every picture.

## How to verify
- `just ipc-test` (the `shelf:` pixel checks).
- On a screen: the owner's H-103 (h103.sh).

## The owner's package test (H-103, 2026-11-07)
- The installed package 0.6.66-1: `blik --version` CHECK ok, `chrome-icons` in the build;
  /usr/bin/blik sha256 5aea4215... is the binary the installed-test ran on (D-228).
- On screen, the H-102 folder again (3 CC0 photos, a 5-page .cbz and a 3-page zip named .cbr):
  the grid showed the plate on both books and none on the photos: yes; d-book.cbr's cover in the
  viewer carried the plate: yes; the line "d-book.cbr: a comic book, 3 pages - Enter opens it" was
  seen before it faded: yes (H-102's miss was the 5 s fade); the plate small enough: yes. Both books
  unchanged (CHECK ok).
- The owner's note: "missing tooltip for alt+up". blik shows the key that leaves a book nowhere:
  `leave_book` is in no menu and not on the toolbar. Ruled the same day (T-189): the opened book's
  line names alt+Up, and the Go menu gets "Leave the comic book" with its key.
- The owner: "H-103 done". Tagged v0.6.66.
