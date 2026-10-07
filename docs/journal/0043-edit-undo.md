# 0043 - Edit undo: `u` brings back what a crop or re-encode replaced (T-020)

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-048, D-053
- **Done when:** unit tests for both stores (bytes + mtime round trip), trash refusal (file
  untouched), memory-cap refusal, record survives a reload, changed-file refusal, occupied
  path refused (D-019), inverse rotate undo; GUI proof crop -> `u` (PASS, below).

> Plain English for an owner who does not read Rust fluently.

## What + why
Since v0.6.0 Enter in crop mode wrote the crop straight over the photo, with no way back.
Now every on-disk edit leaves one undo record, and `u` uses it (the same key and the same
single slot as cull undo: whatever you did last is what `u` undoes).

How the original is kept depends on `[edit] undo`:
- `trash` (default): the new bytes are written to a temporary file next to the photo, the
  photo moves to the trash (on the same disk a rename - instant, no copy), and the temporary
  file takes its name. If the trash refuses (some network or USB drives have none), the
  temporary file is deleted and the photo is left exactly as it was - the message names the
  config key. Undo first moves the cropped file to the trash too (undo never deletes), then
  brings back the trash item recorded at edit time.
- `memory`: the original bytes stay in RAM until the next edit or quit, up to
  `undo_memory_mb` (512 by default); a bigger file refuses the edit instead of quietly
  editing without undo.
- `off`: no undo.

A lossless rotate / flip needs no store: its undo turns the file back. Because a rotate also
bakes in the viewer's own rotation and the EXIF orientation, undo turns back exactly what
the edit added, and the result shows what the original showed (with its orientation now
stored in the pixels, tag 1).

The record is written to `~/.local/state/blik/edit-undo.toml`, so `u` still works after a
restart. Before any undo blik checks the file is still exactly what the edit wrote (size and
modified-time); if anything changed it, or it is gone, undo refuses and touches nothing.

## Concepts explained (Rust)
- A trait as a seam: `TrashBin` names the two things undo needs from a trash (put in, take
  back). The app uses `SystemTrash` (the XDG trash through the `trash` crate); the unit
  tests use a plain folder that behaves the same way, so the tests never touch your real
  trash.
- One sink for every write: all edit paths (JPEG and PNG, rotate, crop, the lossy fallback)
  now end in `Sink::commit`, which knows whether the write is destructive or lossless and
  what to keep. Before, each path called its own overwrite; one place is easier to trust.

## Two traps found on the way
- The obvious restore - "bring back the newest trash item for this path" (what cull undo
  does) - picks the wrong file here: after undo trashes the cropped version, IT is the
  newest item for that path. Edit undo records the exact trash item (its `.trashinfo` file)
  instead.
- Asking the `trash` crate for the list of trashed items took 0.7-2.2 s on this machine
  (about 1,700 items across the trashes of every mounted drive), and the first version did
  that twice per crop: the real-trash test ran 14.7 s. Now blik only reads the names in each
  trash folder's `info/` before and after the move (milliseconds; the test runs in 0.04 s)
  and restores without any listing. Cull undo still uses the slow listing
  (`fileops::untrash`) - a separate cleanup.

## Key files walked
- `crates/blik-core/src/edit_undo.rs` (NEW) - `UndoMode`, `UndoPolicy`, `EditUndo`,
  `TrashBin` / `SystemTrash`, `Sink::commit`, `undo`, the persisted record.
- `crates/blik-core/src/edit.rs` - `write_transform_undoable`, `write_crop_undoable`,
  `write_inverse`, `Orient::inverse`; the old entry points are thin wrappers with undo off.
- `crates/blik-core/src/config.rs` + `default-config.toml` - `[edit] undo`,
  `undo_memory_mb`.
- `crates/blik/src/main.rs` - `edit_undo` slot, `record_edit_undo`, `undo_edit`, `u`.
- `crates/blik-core/tests/edit_undo_system_trash.rs` (NEW) - the real trash, isolated in
  cargo's scratch folder through `XDG_DATA_HOME`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the `trash` crate names a trashed file `<name>` or `<name>.N` with an info
  file `<name>[.N].trashinfo` in one of `trash_folders()` (read in its source, 5.2.6).
  **Would break if:** a crate update changes the naming - then blik cannot tell which item
  it made and refuses the edit ("cannot tell which trash item it became"); the real-trash
  test catches it. **DESIGN bet:** D-053.
- **Assumed:** size + mtime are enough to tell "still the edited file". **Would break if:**
  a tool rewrites the file with the same size and restores the mtime - then undo would
  replace that tool's output with the original (it goes to the trash, not lost). **DESIGN
  bet:** D-053.
- **Assumed:** turning back a lossless JPEG rotate is lossless too (the rotated image's
  sides are block-aligned when the forward rotate was). **Would break if:** not - undo
  refuses ("turning back is not lossless here") and leaves the file. **DESIGN bet:** D-048.
  SUPERSEDED 2026-10-08 (D-108, journal 0092): the turn-back gave the same picture but not
  the same bytes; a lossless rotate now keeps its original like a crop.

## How to verify
- `make test`: `edit_undo::tests::*`, `edit::tests::png_*undo*`, `jpeg_*undo*`,
  `edit_undo_system_trash`.
- GUI (owner's go): crop a copied photo, Enter, `u` -> the original bytes and modified-time
  are back (`cmp` + `stat`); quit and restart between crop and `u` once.

## GUI proof (2026-10-06, owner's go)
Release build, fullscreen on DP-1, focus guard before every synthetic key / pointer action,
scratch config, state and `XDG_DATA_HOME` (so the trash used was a scratch one), a generated
1600x1200 JPEG with an old mtime. alt+c, drag, Enter -> status "cropped to 319x239 on disk
(lossless)  (u to undo)"; `u` -> the file's sha256, size and mtime equal the original's.
Crop again, quit, start blik again, `u` -> status "undo: original photo.jpg back from the
trash (the edited one is in the trash)", sha256 + size + mtime equal the original's; the
scratch trash holds the two edited versions; the record file is gone after use. Screenshots
read, then deleted with the scratch folder.
