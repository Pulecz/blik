# 0052 - alt+s / alt+x: shrink and convert from the viewer and grid

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-070 (D-067, D-019, D-061)
- **Tag:** v0.6.6 -> 6c5947b (owner package test H-13, 2026-10-07)
- **Done when:** alt+s / alt+x act on the marked-or-shown images in viewer + grid, off the
  UI thread with progress; outputs in the export folder, ` (n)` on clashes, sources
  byte-identical; one history entry per run (`u` deletes unchanged outputs only, `U`
  re-runs); the chooser owns the keyboard; keys rebindable; unit tests + GUI proof.

> Plain English for an owner who does not read Rust fluently.

## What + why
The GUI face of `blik shrink` / `blik convert` (journal 0050). alt+s makes smaller copies
of the marked images (or the shown one); alt+x first asks the format - j jpeg, p png, w
webp, a avif - then makes copies in it. Both write into `[batch] export_dir`, by default an
`export/` subfolder next to the photos, and never touch the originals (D-070). The size is
`[batch] shrink_size` (2048); a typed size prompt and a settings dialog are T-042.

The work runs on its own thread: the status line counts `shrink 1/2 ...` while the window
stays responsive, then shows the summary line and the folder. One run = one history entry:
`u` deletes the copies it made - but only those still exactly as written (same size and
modification time). A copy the owner retouched in the meantime is kept and named; it may be
real work now. `U` runs the export again.

The chooser takes the keyboard like crop mode: only j / p / w / a / Esc do anything, and the
key that picks cannot also fire a command in the same frame (the crop proof caught that
class of bug, journal 0032). The view rotation (`r`) is not applied to exports; the status
line says so when the view is rotated.

## Concepts explained
- **Worker thread + channel.** `std::thread::spawn` runs the export; `std::sync::mpsc` is a
  one-way queue the worker pushes "one more done" and "finished" messages into, and each
  frame the UI takes what is there without waiting (`try_recv`). The worker also asks egui
  to repaint, so progress shows even when no key is pressed.
- **Stamp guard.** At write time each copy's size + mtime is recorded (`edit_undo::Stamp`,
  the same check edit undo uses); undo compares before deleting.

## Key files walked
- `crates/blik-core/src/batch.rs` - `export_dir`, `gui_job`, `gui_items`, `Export`,
  `undo_export`.
- `crates/blik-core/src/history.rs` - `Action::Export`, `Redo::Export`.
- `crates/blik-core/src/encode.rs` - `chooser_format`, `CHOOSER_HINT`.
- `crates/blik-core/src/input.rs` - `Command::Shrink` / `Command::Convert`, alt+s / alt+x.
- `crates/blik/src/main.rs` - `start_export`, `run_export`, `poll_export`,
  `show_convert_chooser`, the chooser's modal keys, the undo / redo arms.

## GUI proof (2026-10-07, owner's go; release build, fullscreen DP-1, focus guard)
Three synthetic 2048x1536 JPEGs in the scratchpad, scratch config / state / data homes:
mark two, alt+s -> `export/` holds a.jpg + b.jpg; alt+x shows "Convert 2 images into the
export folder" with the key line; a -> a.avif + b.avif, status "convert: 2 written ... ->
.../export (u to undo)"; u -> "undo: removed 2 of 2 exported files", the .avif files gone,
the shrunk .jpg files stay; shift+u -> a.avif + b.avif again; alt+x then Esc -> chooser
closed, blik still running and focused (Esc did not quit). Sources' sha256 unchanged.
Screenshots read, then deleted.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** quitting during an export is rare. **Would break if:** blik is closed
  mid-run - the worker dies with the process and the file being written may be left
  partial (create-new + write); the rest is never started. **DESIGN bet:** D-070.
- **Assumed:** an export's extra memory (up to 4 workers, ~130 MB each at 12 MP) is fine on
  top of the viewer's caches. **Would break if:** a small-RAM box marks 50 MP files -
  `[batch] jobs = 1` is the lever. **DESIGN bet:** D-069.
- **Assumed:** size + mtime tell "untouched" from "edited". **Would break if:** a tool
  rewrites a copy with identical size and restores its mtime - undo would delete it; the
  same trade-off edit undo makes (D-053). **DESIGN bet:** D-070.

## How to verify
- `make test` (export_dir forms, export undo keeps an edited file, chooser keys, alt+s /
  alt+x binds); GUI proof above.
- Owner (H-13, 2026-10-07): package test on their own photos - "All works", with more than
  two marked. They also found the WebP export far larger than the JPEG: blik's webp is
  lossless (lossy needs libwebp, T-039) - researched in RESEARCH_batch-uses.md, lossy WebP
  pulled forward as the next slice.
