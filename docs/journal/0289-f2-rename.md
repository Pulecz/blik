# 0289 - F2 renames from the GUI

- **Date:** 2026-11-10
- **Commits:** (this) `crates/blik/src/rename.rs`, `history::Action::Renamed` / `Redo::Renamed`,
  `organize::rename_line` / `skipped_line` / `plan_of`, the RN case in `scripts/plugin-test.py`
- **Tier:** 2
- **Decisions:** D-281 (DESIGN 28)
- **Done when:** T-227's row: F2 in both key tables of both key sets; plan and apply on workers through
  `organize::plan_with` / `apply`; companions along, never over a file; the list takes the new names; u
  undoes through `organize::undo`, U renames again; a headless case with EXIF dates: the plan line,
  Enter's names on disk and in the list, u's old names; 0.6.82 FAILs it.

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik rename` (T-094) renamed by `[organize] rename_pattern` from the command line only. The owner
ruled "F2: plan, then Enter": F2 on the marked pictures (or the shown one when none is marked)
works out the new names first and shows the plan on the status line, e.g.
`rename 2 (+1 companions): p1.jpg -> 20261007_143205_p1.jpg ...  Enter renames, Esc cancels`,
with what it skips (a picture without a capture date, one already named so). Enter renames;
Esc, or any other key, drops the plan and nothing moves. The renamed pictures keep their places
in the list under their new names; u puts the old names back, U renames again.

## Concepts explained
- **The same machinery as the command line.** F2 uses `blik rename`'s planner and mover
  unchanged: the companions (an `.xmp`, a RAW twin) travel along, nothing is ever written over an
  existing file (D-019), and each rename writes an undo log in blik's state folder, the same log
  `blik undo` reads, so a GUI rename can also be undone from a terminal later.
- **Off the window thread.** The planner reads each picture's EXIF and lists its folder, and the
  mover renames files; on a slow or network disk either can take seconds, so both run on their
  own thread (D-107) and the window keeps drawing. While a rename moves files, the cull keys wait
  (the disk-busy rule says so on the status line).
- **The plan owns the keys.** While the plan waits, the next key decides: Enter renames, any other
  key drops it. That key does nothing else, so no stray Right or digit acts on a list that is about
  to change names.
- **Undo checks before it moves.** u reverses the log's moves newest first; a file that changed
  since the rename, or whose old name is taken now, is refused and named, never overwritten. A
  partial undo stays on top, so u tries again.

## Key files walked
- `crates/blik/src/rename.rs` - F2, the planning thread, the key, the apply / undo / redo threads,
  the list following the new names.
- `crates/blik-core/src/organize.rs` - `rename_line`, `skipped_line`, `plan_of`, and a test.
- `crates/blik-core/src/history.rs` - `Action::Renamed` (the log and its moves), `Redo::Renamed`.
- `crates/blik/src/main.rs` - the key gate, u / U, the busy rule, a new folder dropping a waiting plan.
- `crates/blik-core/src/input.rs`, `default-config.toml` - `rename_marked` on F2.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** every renamed picture needs a capture date. **Would break if:** the owner wants
  pictures without EXIF renamed by their file date; the command line's `--mtime-fallback` has no
  GUI form, so they are skipped and counted on the plan's line.
- **Assumed:** the file names in the list are the ones on disk when Enter is pressed. **Would break
  if:** another program renames a file between F2 and Enter; that file's move fails and is named,
  the others go on.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test -p blik-core --lib -- rename_line
CASES=list python -I scripts/plugin-test.py
BLIK=/usr/bin/blik CASES=list python -I scripts/plugin-test.py    # 0.6.82: FAILs
```
Results (2026-11-10): RN 10 / 10 PASS: F2 on two marked JPEGs planned `2 images 1 companions:
p1.jpg -> 20261007_143205_p1.jpg`; Esc moved nothing; Enter moved 3 files (two pictures, one
sidecar) and the list showed the new names; u restored 3; U renamed again; F2 on the PNG without
EXIF said `nothing to rename, 1 skipped (no capture date 1)`.
