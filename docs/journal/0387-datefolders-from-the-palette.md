# 0387 - datefolders on the marked files from the palette (T-338)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-345 (as built), D-331 (the palette's scope), D-074, D-281
- **Done when:** the command with a config id; the count line and a second Enter before it
  moves; u undoes it; unit tests and a headless case on generated files with set EXIF dates.

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik datefolders` moves photos into folders by their capture date, `2026/2026-10-07/` by
default (`[organize] folder_pattern`). Until now only the command line had it. The palette
now has `datefolders_marked` ("move into date folders"). It works on the marked pictures,
or the shown one when none is marked. It plans first and shows a count line on the plate:

`datefolders 2 (+1 companions) into 2 folders: 2026/2026-10-07 ...  Enter moves, Esc cancels`

Nothing moves until a second Enter: the palette's own Enter only chose the row. Any other
key drops the plan. A held Enter's repeats never count, only a fresh press. After the move
the list shows the same pictures from their new folders. u puts them back and U moves them
again, as with F2's rename. The undo log is the command line's kind, so `blik undo` in a
terminal also takes back a move made in the GUI.

The case against: a mass move started from a line of text. The count line names how many
files and folders, and the second Enter is the guard.

## Concepts explained
- **One flow for two organize commands.** F2's rename (T-227) already did plan on a worker,
  wait for Enter, move on a worker, keep an undo record. blik-core's organize code is the
  same for rename and datefolders; only the "kind" differs. So the GUI's run now carries the
  kind's name, and the plate's words, the undo log's name and the history entry follow it.
  The history keeps the kind next to the moves, so u on a datefolders run says
  "datefolders undone: 3 back", not "rename undone".
- **Where the folders go.** Each file's date folder is made under that file's own folder, as
  `blik datefolders` without `--to` does. A file with no capture date is skipped and counted
  ("1 skipped (no capture date 1)"). The GUI never falls back to the file's time, as F2
  does not.

## Key files walked
- `crates/blik-core/src/organize.rs`: `datefolders_line` (the count line), its test;
  `skipped_line`'s wording per kind.
- `crates/blik-core/src/history.rs`: `Action::Renamed` and `Redo::Renamed` carry the kind.
- `crates/blik-core/src/input.rs`, `palette.rs`: `DateFoldersMarked`, beside `RenameMarked`
  in every table.
- `crates/blik/src/rename.rs`: the run over a kind; `datefolders_marked`.
- `scripts/plugin-test.py`: `datefolders_cases` (DF).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the plate's count line is enough of a guard. **Would break if:** a user types
  the palette's Enter twice by habit; then the files move, and u takes them back. **DESIGN
  bet:** D-345.
- **Assumed:** a file's own folder is the right base. **Would break if:** the marked files
  come from several folders (a recursive open); then each gets its date tree under its own
  folder, as the CLI does without `--to`. **DESIGN bet:** D-074, D-345.

## How to verify
- `just test` (722; organize's `datefolders_line_counts_the_images_and_the_folders`),
  `just test-minimal` (581), both clippy runs and `just fmt-check` clean.
- `CASES=list python -I scripts/plugin-test.py`: 78 of 78, DF's 8 among them. Three JPEGs
  with set EXIF dates (p1 with a sidecar) and a PNG without one. m on p1 and p3, then `:`,
  `date folders`, Enter. The plan line reads `p1.jpg -> 2026/2026-10-07/p1.jpg`. The count
  line reads 2 images, 1 companion, 2 folders, and the files have not moved. Esc drops it.
  Again with a second Enter: p1, its sidecar and p3 are in their date folders, and p3 shows
  from `2026/2026-10-08/`. u: every file is back.
