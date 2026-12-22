# 0412 - H-168's two notes: the reorder mode keeps the pointer from every tile's mpv, the close is an X

- **Date:** 2026-11-25
- **Commits:** one per row, under "Commits by row" below
- **Tier:** 2
- **Decisions:** D-368 (a tile's close draws an X, never the trash can); D-359 and D-360 as built
- **Done when:** T-384: in the reorder mode no pointer event reaches any tile's mpv or view (no
  context menu), every core hears its pointer leave at the mode's start, an undo says so on the
  status plate, and video-test's `tilereorder` checks a right click on a view tile, FAILing with
  the fix taken out. T-385: the row's close draws Phosphor's X, a D-nnn says so, the owner sees it.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner ran H-168 on 0.6.125 and passed it, with two notes.

- **The right click in the reorder mode (T-384).** The owner: "right click enables context menu,
  right click doesn't cancel anything even if I right click between the tiles in the tiny gap".
  The logs of those runs showed two things at once. The undo did run every time, in the gaps
  too (`blik: tiles reorder undo 3`). But the same right click also went to the tile's own mpv
  (`blik: video mouse MBTN_RIGHT down` just before it), and mpv 0.42 binds the right click to its
  context menu (D-337), so a menu opened over the tile. The undo itself only dims one number,
  easy to miss with a menu in the way.

  Why the click reached mpv: a view tile (the kind the media library organizer starts for every
  list) is a whole blik view drawn inside its cell. Its video does not use egui's click
  handling. It reads egui's raw list of pointer events for the frame and sends each button and
  move to libmpv, so uosc and the OSC work inside the tile. The reorder mode's own click area,
  made after the view tiles, won egui's click (0.6.125's fix in 0408), but the raw list was
  still there for the view to read.

  Now, while the mode is on, blik takes the pointer out of egui's input just before the view
  tiles draw and puts it back right after: the frame's pointer events (moves, buttons, the wheel,
  pinches, touches), the pointer's state (where it is, which buttons are down) and the scroll.
  The view tiles draw as if no mouse were there; the reorder's click area, made after them, gets
  everything back. Plain tiles never got the pointer in the mode (their forwarding comes after
  the mode's `return`). When the mode starts, every core hears the pointer leave, so uosc's bars
  hide. Each right click now says on the status plate "reorder: place N taken back", or "reorder:
  nothing to take back; Esc cancels" with no pick left (the owner's ruling: an undo, never a
  cancel). The mode's click area now senses drags too, so no view's drag handler is the one
  egui treats as hovered under it.

  The Esc that did not come in the owner's run 1 (its step 8 FAIL) is UNVERIFIED: the log shows
  three tiles closing right after the last pick, which matches choosing items in mpv's context
  menu. With no menu, the suite's Esc check below covers it.
- **The close button (T-385, D-368).** The owner: "why is the last button trash icon, why not just
  'x'? trash seems like the file itself will be deleted". The row's close now draws Phosphor's X
  (U+E4F6, already inside blik's font; egui-phosphor 0.14's table names it `X`). The trash can
  stays only on blik's real delete, the toolbar's.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **egui's input per frame.** Each frame egui gathers what happened (key presses, pointer moves,
  clicks) into one `InputState`. Widgets ask it questions ("was I clicked?"); code can also read
  its raw `events` list. `ctx.input_mut` lets blik change that state for the rest of the frame,
  which is how the pointer is hidden from the code in between.
- **`std::mem::take`.** Moves a value out of a field and leaves the type's empty default behind
  (an empty list, a pointer with no position and no buttons). blik keeps what it took in a small
  struct and moves it back afterwards, so nothing is copied or lost.

## Key files walked
- `crates/blik/src/video_tiles.rs` - `hide_pointer` / `show_pointer` around the view tiles' loop
  in `tiles_content`; `reorder_toggle` (the leave at the mode's start); `reorder_undo` (returns
  the place it freed, for the plate).
- `crates/blik/src/chrome.rs` - `GLYPHS` gains `x`; `video_tiles/buttons.rs` - the close's icon.
- `scripts/video-test.py` - `tilereorder_part`: a right click on the grey view tile, then no
  `blik: video mouse MBTN_...` line anywhere since the mode first came on.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** everything a view tile does with the pointer goes through egui's input state.
  **Would break if:** a view read the pointer from somewhere else (winit directly, or a field
  cached from an earlier frame); grep finds none today. **DESIGN bet:** D-359.
- **Assumed:** the view tiles draw nothing after the loop that needs the pointer. **Would break
  if:** a later change moved a view's input handling after `show_pointer`.
- **Assumed:** egui's private zoom delta (ctrl+wheel) is only read by a view through a hovered
  response, which the mode's click-and-drag area now takes. **Would break if:** a view zoomed on
  ctrl+wheel without a hover check.

## How to verify
- `PARTS=tilereorder VIDEO=1 sh scripts/fleet-installed-test.sh target/release/blik testpc video`:
  the new checks PASS; with `hide_pointer` taken out they FAIL (the right click's
  `video mouse MBTN_RIGHT` lines). Results below.
- The owner's h169 scripts: no context menu, the plate's line, an X on the row.
- `ROUTES=h169 BLIK=target/release/blik python -I scripts/route-replay.py`: h169-reorder.sh's
  route (a pick, a right click on it, a pick, a right click in the gap between two tiles, a right
  click with nothing picked, Esc) and h169-close.sh's (the row's last button on a tile), each
  with a minimal route. A right click with nothing left to take back now prints `blik: tiles
  reorder undo none` under `--verbose` (the plate said so, the log did not), so a count can see
  step 6; the suites' undo waits refuse that line as an undo.

## Results
- testpc (headless, rig preflight ok), `PARTS=tilereorder`, target/release/blik at e1274ae's tree:
  5 / 5 PASS in 12 s. The same part on a build with `hide_pointer` taken out (only that line):
  4 / 5, the T-384 check FAILs with four `blik: video mouse MBTN_LEFT` lines (the picks on the
  view tile reached its mpv). So the check tests the defect, not the new code's shape.
- The first testpc run FAILed the new right-click check on the fix too: it read the grey tile's
  colour after a pick, while the mode dims every tile (e1274ae reads it before alt+o).
- The h169 routes on the dev build (target/release/blik with `undo none`, this PC's headless rig,
  rig preflight ok): 24 / 24 PASS; h168's reorder and buttons routes after their label
  parameter, 42 / 42; `PARTS=tilereorder just video-test` 5 / 5.
- The tile row's close: an X, the button still named `close` in `blik: tile N buttons ...`; the
  owner's look is H-169.
- H-169 on the 0.6.126 package (h169.log, 2026-11-25): h169-reorder.sh run 1, every CHECK ok (the
  mode on 1, picks 7, picks taken back 7, nothing left to take back 1, Esc left the mode 1, clicks
  in the mode that reached a tile's video 0), the plate's line seen: y; h169-close.sh run 1, the
  row's last button closed a tile 1, an X and no trash can: y. v0.6.126 tagged.

## Commits by row
- T-384: c166d8d
- T-385: c52050b
- the check's colour read: e1274ae
- H-169's routes and the `undo none` line: this commit
