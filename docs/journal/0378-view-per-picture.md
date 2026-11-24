# 0378 - each picture's view kept for the session (T-333)

- **Date:** 2026-11-24
- **Commits:** this entry's commit
- **Tier:** 2
- **Decisions:** D-341 (R3: off by default, `[view] remember = "session"` turns it on),
  D-136, D-177
- **Done when:** the default ruled; unit tests for the restore and for a file that changed
  on disk (its state dropped); a headless check: zoom picture 1, next, prev, the zoom is back.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Checking focus on a few pictures means zooming into the same spot on each, then riffling
between them. Until now each return started fitted. With `[view] remember = "session"`, the
viewer keeps the zoom, pan, scale mode and view rotation of every picture it leaves, and gives
them back when it returns. It is off by default, as ruled: a picture that is "still zoomed" on
return surprises anyone who did not ask for it.
- **Memory only.** Nothing is written; the views go when blik quits. A stored per-picture
  state (O-5's database) stays post-1.0.
- **A changed file starts fitted.** The view is kept with the file's size and modification
  time. If either differs on return (the picture was edited, or alt+r turned it on disk), the
  old pan and rotation would point at different pixels, so the picture opens fitted and its
  entry goes.
- **What keeps its own view.** The compare view already keeps one view across pictures
  (D-136), and a tall strip opens at its top (D-177); neither is kept or given back. A
  picture left at fit keeps nothing, so f (fit) also forgets a picture.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Keep on leave, recall on arrive.** The viewer remembers which file its current view
  belongs to. When the picture changes, it first files the view under that file, then resets,
  then looks the new file up. The first picture of a start never "changes", so it claims its
  view at its first frame.
- **`derive(PartialEq)` on floats.** Comparing a view with the default one compares the zoom
  and the pan as numbers; a view moved and moved back to exactly the start counts as unchanged,
  which is what a user means.

## Key files walked
- `crates/blik-core/src/view.rs` - `ViewMemory`: `keep`, `recall`, two tests (a view given
  back, a changed or moved file dropped).
- `crates/blik/src/main.rs` - `keep_view`, `recall_view` in `on_current_changed`; a
  `--verbose` line with the picture's drawn centre and size, said when it changes.
- `scripts/chrome-test.py` - the view case: on, off, and a file rewritten meanwhile.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one file status read per picture change is cheap. **Would break if:** a slow
  mount makes each riffle step wait on the network; it is paid only with `remember` on.
  **DESIGN bet:** D-341.
- **Assumed:** a file rewritten within the same second to the same size is rare. **Would
  break if:** a tool rewrites a picture in place with no size change inside the mtime's
  resolution; the old view would come back on the new pixels. **DESIGN bet:** D-341.

## How to verify
- `cargo test -p blik-core --lib view::tests::memory`.
- A release build, then `python -I scripts/chrome-test.py`: 60/60 PASS, among them "remember
  = session: picture 1 zoomed ... drawn at its zoom again", "remember off (the default): back at
  picture 1 it is fitted" and "a picture rewritten meanwhile opens fitted".
