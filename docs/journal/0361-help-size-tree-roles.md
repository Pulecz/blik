# 0361 - The help at its size from its first frame, the tree's colours as roles (T-321, T-320)

- **Date:** 2026-11-15
- **Commits:** a57bf1c T-321; 72fa381 T-320; 5cba3df 0.6.109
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

## T-320, the tree's colours as theme roles
- Four tree colours that were fixed in style.rs are palette roles now, named in every theme
  file and settable in `[colors]`: `tree_other_fs` (a folder on another file system, marked
  `[fs]`), `tree_unreadable` (the row an unreadable folder shows when opened), `tree_gone` (a
  recent folder that no longer exists, in the `r` list) and `tree_cursor_idle` (the cursor's
  frame while the tree is not focused). Dark and black keep the old values (130, c85a5a, 110
  and 120 grey); high-contrast sets a0a0a0 for the greys and ff8080 for the unreadable row.
- The high-contrast test measures the three words at 7:1 and the frame at 3:1 on the panel:
  a0a0a0 is 8.0:1 and ff8080 8.6:1 on black.
- ui-shots has two new shots. `tree-states` opens a system picture (Arch's logo under
  /usr/share/pixmaps), so the tree expands only / -> usr -> share -> pixmaps, then goes to
  the top, opens /root (unreadable) and gives the picture the focus: the `[fs]` rows, the
  unreadable row and the idle frame in one shot. `recent-gone` seeds the recent list with a
  folder that was never made and opens it with ctrl+r.
- A user theme written for 0.6.108 is refused until it names the four keys (D-325: a theme
  is complete or refused); the warning names the first missing key.

Measured: with the four states drawn, dark's `tree-states` and `recent-gone` shots are
pixel-equal to 0.6.108's at both sizes; high-contrast's change only in those rows, read side
by side in `~/tmp/blik_test/t320-tree-high-contrast/index.html`. A first `tree-states`
opened a picture under /home and listed the owner's own folders (POSTMORTEM 2026-11-15).

The owner's test on the 0.6.109 package (H-152, h152 run-2, CHECK ok; /usr/bin/blik's sha256
the package's): 2 help openings held one box, none moved, answers y y for the viewer and the
grid. The headless suites (chrome, dialog) on testpc: green, 83 checks in 30 s.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Immediate mode (egui):** the app does not keep a dialog object that is drawn when it
  changes; each frame it calls the code that says "a heading, a scroll area, these rows", and
  egui lays it out and paints it. Sizes a container needs before its content exists come
  from the frame before, so a layout that depends on itself settles over frames unless the
  sizes are known up front.
- **A sizing pass:** the first frame of a new egui area is laid out but not painted, to learn
  its size; it only helps when that pass already lays the content out at its final size.

## GUI KB feedback
- `make citations` in the KB reports 2 unresolved citations that are not blik's: unda's
  `vendor/eframe/UNDA-PATCH.md` (lessons/egui.md:28, research/02-unda-gui.md:48) no longer
  exists in unda.

## Key files walked
- `crates/blik/src/main.rs` `show_help`: the help's lines built first, the key column measured
  (`Painter::layout_no_wrap`), the scroll area's `min_scrolled_height` and bar visibility, the
  per-frame `blik: help frame` line.
- `scripts/chrome-test.py`: `help_held`, the three T-321 checks.
- `crates/blik-core/src/config.rs`: `Palette`'s four tree roles, `COLOR_KEYS` (15), the test
  `high_contrast_inks_reach_seven_to_one_on_their_plates`; `crates/blik-core/themes/*.toml`;
  `crates/blik/src/tree.rs` (the four reads); `scripts/ui-shots.py` (`SYSTEM_PICTURE`,
  `ROOT_ROW`, `tree-states`, `recent-gone`).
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

- **Assumed:** `/root` is unreadable and `/`'s mounts differ from it on the box that takes the
  shots, and Arch's logo is under /usr/share/pixmaps. **Would break if:** another box (or a
  user in root's group) shoots it: the shot then lacks a state, or is left out when the
  picture is missing; the unit test still measures each value.

## How to verify
- `just chrome-test`: the T-305 and T-321 checks (52 in all).
- `OUT=/tmp/x/a BLIK=target/release/blik python -I scripts/ui-shots.py help`, the same with
  /usr/bin/blik into /tmp/x/b, then `python -I scripts/shots-diff.py /tmp/x/b /tmp/x/a`.
