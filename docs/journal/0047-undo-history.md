# 0047 - Undo history and redo: `u` walks back, `U` comes forward (T-029)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-061 (supersedes "single-level" in D-018 / D-048)
- **Tag:** v0.6.4 (1cdb542, after the owner's package test: `u` and shift+u work)
- **Done when:** history, cull and edit redo tests; the real-trash test with redo; GUI proof
  (owner's go); ships as 0.6.4.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, on 0.6.3: "undo works only once, move two images by accident and undo only works
on last one?". blik kept exactly one undo record - a ruling from v0.2 (D-018), not a
technical limit. Now every trash, move, copy and on-disk edit of the session goes on one
history (100 deep by default, `[undo] depth`): `u` takes back the newest, then the one
before, and so on. `U` (shift+u) redoes what undo brought back, until you do something new.

Three details the owner ruled:
- The history survives opening another folder: undo still puts the files back on disk, but
  they do not appear in the new folder's list (the status line says "back on disk - not in
  this folder"), and redo starts over there.
- An undo of a batch that only partly worked stays on top, so `u` again retries the rest -
  as before.
- "memory" edit undo keeps whole files in RAM; with a history that could pile up, so
  `undo_memory_mb` is now the budget for all of them together and the oldest go first.

How redo works without storing more: an edit undo already swaps two versions of the file
(original and edited, one of them in the trash or in RAM), so undoing hands back a record of
the same shape pointing the other way - running it again is the redo, and running that is
the undo again. For a cull op, redo repeats the op on the same images (trash them again,
move or copy them to the same folder).

## A slowdown found on the way
The trash ids from 0.6.3 asked the `trash` library for the list of trash folders twice per
file; that call checks every mounted drive and costs 5-30 ms here, so Delete on an image
with a `.json` took 80-400 ms and a 50-image batch could take seconds. The folder list is
now asked once and kept (looked up again only when a file lands in a trash blik did not know
of - the first delete on a new drive); Delete of an image + sidecar measures ~20 ms, most of
it the library's own move.

## Key files walked
- `crates/blik-core/src/history.rs` (NEW) - `History`, `Action`, `Redo`.
- `crates/blik-core/src/cull.rs` - `undo_op` (reinsert flag + redo), `redo`, `trash_ids`,
  `CullOp::Copied` now remembers its sources.
- `crates/blik-core/src/edit_undo.rs` - `undo(rec, bin, redo)` returns the reverse record.
- `crates/blik-core/src/fileops.rs` - cached trash folders.
- `crates/blik/src/main.rs` - `undo`, `redo`, `apply_outcome` feeds the history;
  `crates/blik-core/src/input.rs` - `Command::Redo` on shift+u.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** redo by item id is enough within one folder. **Would break if:** the folder
  is re-scanned (sort change, F5) while redo entries wait - ids change and redo says "no
  image"; harmless, nothing moves. **DESIGN bet:** D-061.
- **Assumed:** the trash-folder list does not change behind blik's back. **Would break if:**
  a drive's `.Trash-<uid>` is deleted while blik runs - the info scan finds nothing there,
  the rescan runs, the id comes back `None`, undo falls back to the slow search. **DESIGN
  bet:** D-053.

## How to verify
- `make test`: `history::tests::*`,
  `cull::tests::history_style_undo_redo_of_two_moves_and_a_copy`,
  `detached_undo_restores_the_file_but_leaves_the_list_alone`,
  `edit_undo::tests::undo_redo_undo_swaps_versions_both_stores`, the two real-trash tests.
- GUI (owner's go): trash three images one by one, `u u u` -> all three back in order, `U`
  -> the first one trashed again.

## GUI proof (2026-10-07, owner's go)
Release build, fullscreen DP-1, focus guard before every key, scratch config / state /
`XDG_DATA_HOME`, five generated images. Delete three times -> two files left, three in the
scratch trash; `u u u` -> all five back, trash empty; `U` -> img_0 trashed again (status
"trashed img_0.jpg  (u to undo)"). Screenshots read, then deleted with the scratch folder.
