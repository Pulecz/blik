# 0026 - v0.5 extras: natural sort as the default, recent folders, companion files

- Date: 2026-09-01 (living entry: companions are the last v0.5 slice)
- Commits / spikes: natural sort 4003f3e; recent folders d564aa5; companion files (this
  commit)
- DESIGN refs: sec 5 "Natural sort", "Recent dirs", "COMPANION files"; ROADMAP v0.5 / v0.8

## What + why
Three items the owner pulled into v0.5 on 2026-09-01 while planning the tree build:
- NATURAL SORT becomes the default `[view] sort` (`img2` before `img10`, case-insensitive).
  The tree needs the comparator for folder names anyway, so it is one function
  (`scan::natural_cmp`) for both; `"name"` keeps the old byte order for anyone who wants it.
- RECENT FOLDERS: every folder blik opens (the start folder, a tree load, a picker choice)
  goes to the front of `$XDG_STATE_HOME/blik/recent.toml`, capped at `[tree] recent` (20; 0
  turns the memory off and the file is never written - the side-effect toggle). `r` in the
  tree / ctrl+r in the viewer and grid open a picker; a folder that no longer exists is dim
  and skipped.
- COMPANION FILES travel with an image on move / copy / trash / permanent delete and come
  back on undo: a file with the same stem and a sidecar / RAW extension (`shot.xmp`,
  `shot.txt`, `shot.cr2` ...) or `<full name>.xmp` (`shot.jpg.xmp`). None of those
  extensions is a viewable image, so a companion can never itself be a list item - moving
  one image never pulls another list entry off the disk behind the list's back. A cull op
  lists each source folder ONCE (a batch of N images = one readdir per folder, never a stat
  per file). A companion that fails to move is reported in the status line but never fails
  the image; on undo a companion that does not come back is reported the same way (the image
  did come back, so the entry is done - a retry would refuse the occupied original). `[cull]
  companions = false` moves the image alone.

## Concepts explained (Rust / Wayland / GPU / terminal)
- A comparator is a plain function `(&str, &str) -> Ordering`; `sort_by` calls it for each
  comparison. `natural_cmp` walks both names byte by byte and, when both sides are at a
  digit run, compares the runs by numeric value (shorter run = smaller number, then digit by
  digit) instead of by character.
- The state files are written through a temp file + `rename`: rename is atomic on the same
  filesystem, so a crash mid-write leaves either the old file or the new one, never a torn
  one.
- The picker is an `egui::Modal` whose keys the app handles itself (from the raw events,
  like every other key) so j/k/Enter/Esc feel like the rest of blik; a click on a row opens
  it too.

- `impl FnMut` vs `impl Fn`: `restore_batch` now takes an `FnMut` closure because restoring
  an entry's companions counts failures into variables the closure captures mutably.

## Key files walked
- crates/blik-core/src/scan.rs - `natural_cmp`, `SortKey::Natural` (the `Default`),
  `sort_paths`.
- crates/blik-core/src/recent.rs - `load` / `push` (dedupe, cap, atomic write).
- crates/blik/src/tree.rs - `RecentPicker`, `Panel::open_recent` / `recent_key` /
  `remember`, `show_recent`; main.rs - `App::open_folder` (load + reveal + remember).
- crates/blik-core/src/fileops.rs - `COMPANION_EXTS`, `DirListing`, `companions`.
- crates/blik-core/src/cull.rs - `Planned` (+ companions), `with_companions`, the
  `companions` field on `TrashEntry` / `MoveEntry`, `restore_companions`, the `companions:
  bool` parameter on every op.

## Assumptions + risks (the postmortem ledger)
- Assumed: natural order by FILE NAME is what a scanned folder wants. Would break if: two
  files in one folder differ only in case and digits with leading zeros (`a01` vs `a1`): the
  raw-string tie-break makes the order total but arbitrary-looking. DESIGN bet: `"name"`
  (byte order) remains one config line away.
- Assumed: writing recent.toml on every folder open is cheap and welcome. Would break if: a
  user runs blik on a read-only $HOME (the write fails: one status line, blik carries on) or
  objects to the file. DESIGN bet: `[tree] recent = 0` never writes it; README names the
  file.
- Assumed: the companion extension list is the right net. Would break if: a workflow keeps
  sidecars blik does not know (`.pp3`, `.aae`, `.json`) - they stay behind. DESIGN bet: the
  list is a constant in `fileops.rs`; a config list is one step away if asked for.
- Assumed: same-stem + companion extension never names a file the user meant to keep apart.
  Would break if: `notes.txt` sits beside `notes.jpg` by coincidence - it travels with the
  image (undo brings it back; `[cull] companions = false` exists). DESIGN bet: this is what
  every culler does.
- Assumed: 20 remembered folders is enough. Would break if: a workflow hops between more;
  the cap is configurable up to 100.

## How to verify
- `make test`: natural_cmp / sort_paths / config "natural" tests; recent push dedupe + cap +
  roundtrip
  + broken file + `max = 0`.
- GUI (end-of-run pass): ctrl+r shows the picker with the start folder first; Enter re-opens
  a folder.

## Open questions (optional)
- Pinning recent folders (nomacs) - post-1.0 nicety, not planned.
