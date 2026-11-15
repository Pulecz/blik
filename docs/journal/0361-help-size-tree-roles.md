# 0361 - The help at its size from its first frame, the tree's colours as roles (T-321, T-320)

- **Date:** 2026-11-15
- **Commits:** (filled in with each row's commit)
- **Tier:** 2 (each row's done-when ruled at the plan's start, D-325)
- **Decisions:** D-325 (T-321 and T-320 = 0.6.109, the tree's four roles, T-318 after them);
  D-324 (themes complete or refused)
- **Done when:** each row's TASKS line as ruled by D-325

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
After 0.6.108's test the owner saw the help box grow for a moment after it opened (T-321).
T-310's measurement left four of the tree's colours under 7:1 in the high-contrast theme
(T-320). This entry grows by one part per commit.

## T-321, the help at its size from its first frame
- The help is an egui `Modal`: an area that sizes itself to its content and sits at the
  window's centre. egui lays such an area's content out inside the size it had the frame
  before. The help's scroll area took the height that was left, and the "Esc or ? closes"
  line went under it, so every frame the content came out one line taller than the box it
  was laid out in: the box grew a line a frame and moved up half a line to stay centred,
  until the scroll area met its cap (three quarters of the window). It grew only while
  frames were drawn, so a moving mouse made it grow again. The pattern is the help's since
  T-028 (0.6.12).
- The scroll area now has the cap as its smallest height (`min_scrolled_height`), so the
  first pass already lays it out at its final height; a list shorter than the cap still
  shrinks to fit.
- egui's `Grid` learns its column widths from the frame before, and its first pass is a
  narrow measuring one; the first shown frame was 77 px off the centre. The help now lays
  its rows out itself: the key column's width is measured from the key texts before
  anything is drawn, each row is the keys, space up to that width, the phrase and its id.
  The scroll bar's room is decided from the number of lines, not from whether the last
  frame overflowed (a first pass without the bar's 6 px opened the box 3 px off centre).
- One box per mode (viewer, grid, with or without mpv's keys): a reopen in another mode
  starts at its own size, not the other mode's.
- The content itself is static: egui is immediate mode, so every widget is rebuilt from code
  each time a frame is drawn; nothing in the help loads.
- `--verbose` says each of an opening's first 12 shown frames, `blik: help frame N WxH at
  x,y`; chrome-test checks every frame the same box on the first opening, a reopen and the
  grid's help (52/52 in 17.8 s, under its 23 s budget).

Measured (the kit's headless rig, the release build): before the fix the box grew 24 px a
frame, 448 -> 584 px in 7 frames at 1280x720 and 448 -> 1124 px over about 28 frames at
3440x1440, and a reopen went on growing from where it stopped; 12 distinct boxes in the 12
frames of an opening. After it: 24 of 24 frame lines one box per case, viewer and grid, at
both sizes, from frame 1. The help shot at 1280x720 is pixel-equal to 0.6.108's settled one;
at 3440x1440 0.6.108's shot caught its box part-grown (top at y=257 in both "before" sets),
the fix's opens at the full height (top at y=147), read in
`~/tmp/blik_test/t321-help/index.html`.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Immediate mode (egui):** the app does not keep a dialog object that is drawn when it
  changes; each frame it calls the code that says "a heading, a scroll area, these rows", and
  egui lays it out and paints it. Sizes a container needs before its content exists come
  from the frame before, so a layout that depends on itself settles over frames unless the
  sizes are known up front.
- **A sizing pass:** the first frame of a new egui area is laid out but not painted, to learn
  its size; it only helps when that pass already lays the content out at its final size.

## Key files walked
- `crates/blik/src/main.rs` `show_help`: the help's lines built first, the key column measured
  (`Painter::layout_no_wrap`), the scroll area's `min_scrolled_height` and bar visibility, the
  per-frame `blik: help frame` line.
- `scripts/chrome-test.py`: `help_held`, the three T-321 checks.
- egui 0.37 `containers/area.rs` `content_ui` (`max_rect = state.rect()`),
  `containers/scroll_area.rs` (`min_scrolled_size`, the bar's room), `grid.rs` (the narrow
  first pass).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one row's height is the taller of the body and monospace text heights plus the
  item spacing, so the line count times it says whether the list scrolls. **Would break if:** a
  row wraps or a font change makes rows taller than that; a list just under the cap would then
  scroll with no bar, or show a bar it does not need, and the box could open 3 px off centre
  for a frame.
- **Assumed:** the help's box size changes only with the mode, mpv's keys and the window's
  height. **Would break if:** a rebinding while the help is open changes the key column's
  width; the box then resizes once, as any change does.

## How to verify
- `just chrome-test`: the T-305 and T-321 checks (52 in all).
- `OUT=/tmp/x/a BLIK=target/release/blik python -I scripts/ui-shots.py help`, the same with
  /usr/bin/blik into /tmp/x/b, then `python -I scripts/shots-diff.py /tmp/x/b /tmp/x/a`.
