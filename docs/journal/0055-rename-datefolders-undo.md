# 0055 - `blik rename`, `blik datefolders` and `blik undo`

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-074 (D-066, D-067, D-056, D-019)
- **Tag:** v0.6.8 -> 772969b (owner package test H-15, 2026-10-07)
- **Done when:** both commands print a plan and change nothing without `--apply`; with it
  they move without ever replacing a file, take companions along, log every move; `blik
  undo` reverses the newest log, refuses changed or blocked files, removes the folders it
  made; undated skipped (`--mtime-fallback` opts in); a second run finds nothing to do;
  tests on generated EXIF files + CLI tests.

> Plain English for an owner who does not read Rust fluently.

## What + why
The first two ORGANIZE commands (D-066): unlike shrink / convert they change the sources -
their whole job is to rename or move the photos - so they work in two steps. Without
`--apply` they only print what they would do and the counts. With `--apply` they do it and
write a log of every move; `blik undo` reads the newest log and moves everything back.

`blik rename` names an image by when it was taken - EXIF DateTimeOriginal, else
DateTimeDigitized - keeping the camera's own name at the end: `P1260112.jpg` becomes
`20261007_143205_P1260112.jpg` (owner's choice, D-074: two burst shots in one second never
clash, and the camera number stays findable). `blik datefolders` moves images into
`2026/2026-10-07/` inside the folder you give it, or under `--to ROOT`. Files without a
capture date are skipped and counted; `--mtime-fallback` uses the file's modification time
instead (off by default: copies and downloads have fresh times). Running either command
twice does nothing the second time (already named / already in place). Sidecars (`.xmp`,
`.json`, the RAW of a pair) move with their image and take its new name.

Safety: a target name that is taken - on disk or by another file in the same plan - gets `
(n)`, decided before anything moves, for the image and all its companions together. The move
itself is "create the new name only if it does not exist" (a hard link, then removing the
old name), so a file that appears in the meantime is never replaced. Camera cards (FAT /
exFAT) cannot hard-link; there blik checks and renames, the same small race the cull undo
already accepts. Undo refuses a file that changed since the move (size or modification time)
or whose old name is taken now, names it, and keeps the log so a second `blik undo` can
finish the job; folders the run created are removed once empty.

## Found while testing
The end-to-end run in the scratchpad (rename, then datefolders, then undo twice) caught a
real ordering bug: the two logs were written in the same second, and their names
(`<time>-rename`, `<time>-datefolders`) sorted alphabetically - so `blik undo` picked the
rename log first, whose files had since moved into date folders, and refused all four ("the
file is gone"). Nothing was harmed - refusing is what it should do - but the order was
wrong. Log names now start with a run number (`000002-20261007-132056-datefolders.toml`), so
the newest always sorts last; the test covers the same-second case.

## Concepts explained
- **Hard link + unlink.** A file can have two names; `link(old, new)` adds the second name
  and fails if `new` exists - an atomic "only if free". Removing the old name completes the
  rename.
- **`localtime_r`.** The C library call that turns a timestamp into local calendar time;
  blik uses it (via the `libc` crate) instead of pulling in a date library.

## Key files walked
- `crates/blik-core/src/organize.rs` - `capture_date`, `format`, `plan`, `apply`, `undo`,
  `new_log_path`, `newest_log`.
- `crates/blik-core/src/fileops.rs` - `rename_noclobber`.
- `crates/blik/src/cli.rs` - `run_organize`, `run_undo`; `crates/blik/src/main.rs` dispatch.

## Measured (synthetic, 2026-10-07)
Scratchpad copies dated with exiftool (two at the same second, one in a subfolder, one
undated, one `.xmp`): `rename -r` dry run lists 4 moves and changes nothing; `--apply`
renames 3 images + the sidecar; `datefolders -r --apply` moves them into `2025/2025-01-02/`
and `2026/2026-10-07/`; `blik undo` twice: datefolders first (4 restored, 4 folders
removed), then rename (4 restored); names and sha256 identical to before.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** camera clocks are local time without a zone. **Would break if:** a camera
  writes UTC - names then follow UTC (the OffsetTimeOriginal tag is not read yet). **DESIGN
  bet:** D-074.
- **Assumed:** the log is complete up to a crash (each move is appended and flushed).
  **Would break if:** the machine dies between the rename and the log write - one file is
  renamed without a log line; undo leaves it, the dry-run of a new rename shows it already
  named. **DESIGN bet:** D-066.
- **Assumed:** EXIF dates are in the first part of the file kamadak-exif reads (JPEG, HEIF,
  PNG, WebP, TIFF). **Would break if:** RAW-only folders - RAW files are companions here,
  not images, so they follow their JPEG and are never dated on their own.

## How to verify
- `make test` (organize: dates, pattern, idempotence, clashes, companions, undo + refusals,
  folder cleanup, run order; config `[organize]`; `tests/cli_organize.rs`).
- Owner (H-15, 2026-10-07, a copy of their 10 test photos, aggregate only): `rename` dry
  run listed 10 and changed nothing; `rename --apply` moved 10, `datefolders --apply` moved
  10 into 10 day folders under 2022 / 2023; `blik undo` restored 10 and removed 12 folders,
  the second `blik undo` restored 10; the copy ended with its original names. No packaging
  change since 0.6.7, so no built-package namcap (D-062).
