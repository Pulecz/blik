# 0359 - `?` in words and the grid's cell size (T-305, T-307), 0.6.107 (untagged; ships in 0.6.108, TAGGED)

- **Date:** 2026-11-15
- **Commits:** f412daa T-305; (this) T-307
- **Tier:** 2 (each row's done-when ruled at the plan's start, D-324)
- **Decisions:** D-324 (this batch: two releases, the id dimmed after the phrase, the grid's
  keys, wheel and tiers); D-270 (the M rows after the S rows)
- **Done when:** each row's TASKS line as amended by D-324

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-272's audit (DESIGN 35.1) found `?` listing config ids where words would do (F4) and the
grid's cell at 160 px on every screen (F6). This entry grows by one part per row.

## T-305, `?` in words
- Each command now has a short phrase ("next picture", "two-page spreads on / off") and its
  config id follows it in dim grey, since rebinding a key in the config still needs the id
  (D-324). The phrase lives beside the id in blik-core's `Command::phrase()`, a `match` with
  no catch-all arm: a new command that says nothing fails the build, as `group()` already
  did.
- A unit test reads every command the config can name out of the config parser's own source
  (so no hand-kept list can fall behind) and checks each phrase: not empty, plain ASCII, at
  most 48 bytes, and not the same as another command's in its group.
- The groups used to be one table each, so the key column started at a different x in each
  group. Now one table holds every group (the group's name as a row of its own), so the keys
  line up from top to bottom.
- The scroll bar: egui's default bar floats and is invisible until the pointer is over it,
  so at 1280x720 nothing said the list goes on (F4's open point). The help's scroll area
  takes egui's `thin` style, whose bar shows at rest.
- `--verbose` says the layout once per opening, from a frame egui keeps (an area's first
  frame only measures): `blik: help 90 rows, key column at x=409, scroll bar shown` at
  1280x720. chrome-test checks one x and the bar (42/42, 35 launches in 15.8 s).

Measured: the help shot at 1280x720 shows the key column at one x, each phrase with its id,
and the bar at the right edge.

## T-307, the grid's cell size
- `[grid] cell = 160` sets the cell's side at start (96 .. 512; out of range warns with the
  section and key and keeps 160). In the grid `+` / `=` make the cells larger and `-`
  smaller, x1.25 a step, for the session; ctrl+wheel and a touchpad pinch do the same. The
  plain wheel still scrolls rows. At either end of the range a key says "cells at their
  largest, 512 px" on the status line and nothing moves.
- Steps count from the configured size (160 x 1.25^k, rounded), so three steps up and three
  down land on 160 again: 160, 200, 250, 313, 391, 488, 512 up, 128, 102, 96 down.
- What stays in place: a wheel step keeps the cell under the pointer under the pointer; a
  key step keeps the cursor's cell top where it was and scrolls it into view if the larger
  cells pushed it out. At the list's top the top row stays whole.
- ctrl+wheel: egui turns one notch into a zoom factor of exp(40 / 200) = 1.22, spread over a
  few frames. blik adds up the logarithms and takes a step per notch's worth (half a notch
  starts it), so a notch is one step and a pinch steps as it goes; a rest left over is
  dropped after half a second.
- Thumbnails come in two tiers, 256 and 512 px on the long side: 256 up to a 256 px cell
  (the cell's side times the screen's scale), 512 above. The pool keys a thumbnail by item
  and tier, so a step inside a tier decodes nothing, and going back to a tier finds its
  thumbnails still kept (unless the 256 MiB cap pushed them out). A cell keeps its other
  tier's picture until its own tier's is in, so a tier change never shows grey squares. The
  window's width never enters the key: a resize changes the columns only.
- The disk cache (`[perf] thumb_cache`, off by default) writes the 512 tier into the
  freedesktop spec's `x-large` folder beside the 256 tier's `large`.
- A video's grid frame and its keyframe slideshow are made at the tier too.
- `--verbose` says `blik: grid cell 200 px, tier 256, by key, anchor cell 0 at y=0 -> 0,
  drawn in 0.3 ms` per change and `blik: grid settled, cell 200 px, tier 256, 136 cells on
  screen, thumbnails decoded 252` once every cell on screen shows its tier's thumbnail and
  the pool has nothing left to decode.
- chrome-test opens 1000 files (hard links to four pictures), steps 160 -> 200 -> 250 ->
  313 -> 250 by key and 250 -> 313 -> 250 by ctrl+wheel, and checks: no decode inside a
  tier,
  the 512 tier decoded at 313, nothing decoded going back to 250, the wheel's anchor cell at
  the same y, and each key step drawn within its box's budget, that box's first measurement
  x1.5 (a box's numbers are its own, as the suites' budgets): desktop 0.3 / 0.1 / 1.7 ms,
  budget 2.6; testpc 0.2 / 0.1 / 3.7 ms, budget 5.6. The slow step is the one back to 256,
  which uploads that tier's textures. A box with no budget FAILs the check until its first
  run is recorded. The suite took 18.2 s alone on desktop and 18 s on testpc, so both chrome
  budgets go 19 -> 23 s.

Measured: the grid shots at 3440x1440 and 1280x720 at cells 160, 200 and 313; at 313 the
512 tier's thumbnails are sharp, and the status line says `cells 313 px`.

The owner's test on the 0.6.108 package (H-151, h151 run-2, CHECK ok): the help in words with
its ids dimmed and one key column, = three times and - once (3 steps up, 3 down), ctrl+wheel
15 steps with the picture under the pointer kept, 2 grids settled at the 512 tier; answers y.
The owner's note on the help: the box grows for a moment after it opens (T-321).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`include_str!` in a test:** the compiler pastes a file's text into the program, so the
  test can read the parser's `"name" => Command::X` arms as data. If someone adds a command
  to the parser, the test sees it without being told.

## Key files walked
- `crates/blik-core/src/input.rs`: `Command::phrase`, the test
  `every_command_has_its_own_phrase_in_its_group`.
- `crates/blik/src/main.rs`: `show_help`, the `help_said` field.
- `scripts/chrome-test.py`: the T-305 case, the T-307 case.
- `crates/blik/src/grid.rs`: `Zoom` (the session's cell), `anchor_at` / `anchored_offset`,
  `say_zoom`, `say_settled`.
- `crates/blik-core/src/thumbs.rs`: `TIERS`, `tier_for`, the `(item, tier)` key, `idle`.
- `crates/blik-core/src/thumb_cache.rs`: `bucket`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a phrase of at most 48 bytes fits beside its id in the help at 1280x720.
  **Would break if:** a long phrase and a long id run past the modal's width; the modal
  grows to its content, and the shot shows the widest rows fit.
- **Assumed:** the rows keep the key table's order (by key). **Would break if:** the owner
  wants them by meaning; that is a new ruling, not this row.
- **Assumed:** the tier follows the cell times the screen's scale, so at scale 2 the default
  160 cell takes the 512 tier (4x a thumbnail's memory, sharper). **Would break if:** a
  HiDPI screen's grid runs short of the 256 MiB cap; the cap keeps about 256 thumbnails at
  512, more than a window of cells.
- **Assumed:** egui's ctrl+wheel factor stays exp(40 / 200) a notch (egui 0.37's
  `line_scroll_speed` and `scroll_zoom_speed`). **Would break if:** an egui update changes
  them; a notch would then take two steps or none, and chrome-test's wheel checks fail.
- **Assumed:** the collage's video stills keep the 256 tier. **Would break if:** a large
  collage cell wants sharper stills; that is a new row.

## How to verify
- `cargo test -p blik-core --lib input::tests::every_command`
- `just chrome-test` (the T-305 and T-307 cases); `python -I scripts/ui-shots.py help grid
  grid-200 grid-313`
- `cargo test -p blik zoom_tests`; `cargo test -p blik-core --lib thumbs`
