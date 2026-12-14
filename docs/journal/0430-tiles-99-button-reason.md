# 0430 - A tiles window takes up to 99 tiles; a refused button says why

- **Date:** 2026-12-14
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** D-389, D-390
- **Done when:** (T-416) the 10th, 11th and 12th `--tile-into` helpers join a window of 9 and stay
  up, the 100th is refused by `tiles::room`, `--version` names `tiles-most-99`; (T-419) a refused
  `button_add` replies `invalid parameter: <reason>`, `--version` names `button-add-reason`, and the
  controller's refusals of 2026-12-07 are placed or their cause is a row of its own (T-431)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The media library organizer's handoff of 2026-12-09 asked three things.

**Up to 99 tiles (T-416, D-389).** With its count at 12 on the owner's 3440x1440, 9 tiles opened
in one blik window and the rest in a second. The owner, walking it: "I don't want that". blik
capped a window at 9 (`tiles::MOST`), the controller's old grid template's most. The cap is now 99,
the controller's own range. The clip screens keep their 9 under a constant of their own
(`clip_screens::MOST`), since nobody asked for a compare of more clips. No resource picks 99: how
many tiles stay smooth is a measure (T-417, the controller's stress test), never a refusal.

**A word to see it by (D-389).** `tiles-most-99` in `--version`'s features line. A build-time
assert ties the word to the number, so a changed cap cannot ship under the old word.

**Why buttons were refused (T-419, D-390).** The controller's log line showed its first button
taken and every later one refused, with only "invalid parameter". blik had the reason but printed
it only under `--verbose`. The reply now carries it: `invalid parameter: button_add: icon 'U+0041'
is not a Phosphor code point U+E000 .. U+F8FF`. mpv's word comes first, so the controller's prefix
match still holds; other socket errors stay bare.

The refusal itself is not reproduced. From the code, one path refuses every button after the
first of a burst: the icon font's first load. `load_icons` queued the font and answered false, so
the first button skipped the glyph check. Its second call in the same pass answered true while
egui had not yet bound the font, and egui 0.37's `has_glyph` answers false for an unbound family.
`load_icons` now answers true only from the pass after the font was queued, as its own doc line
already said. But on 0.6.133, twelve lines in one write were all taken, both in an empty window
and with a tile playing: egui binds a queued font at once while no text has been laid out yet that
pass, which held in both. So the cause of the controller's refusals stays open (T-431). The next
refusal names its reason in the controller's own log.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A const block with an assert:** `const TILES_MOST_WORD: bool = { assert!(MOST == 99); true };`
  runs at compile time, so a changed `MOST` fails the build at that line.
- **egui's passes:** a frame can run more than one pass; `cumulative_pass_nr` counts them, and a
  font added in one pass is bound from the start of the next.

## Key files walked
- `crates/blik-core/src/tiles.rs` - `MOST`, `room` (the refusal at 100) and their tests.
- `crates/blik-core/src/clip_screens.rs` - its own `MOST` of 9.
- `crates/blik/src/chrome.rs` - `load_icons` by pass number.
- `crates/blik/src/video_tiles/ctl.rs` - the reason in the reply.
- `crates/blik/src/main.rs` - the two feature words.
- `scripts/video-test.py` - `logfile` opens 12 tiles in one window; `tileburst` sends the
  controller's twelve lines in one write (an empty window, then a tile playing) and reads a
  refusal's reason; `bench/mpv_ipc.py` `Ipc.burst` writes them at once.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a window with dozens of tiles is the controller's call; blik refuses only the
  100th. **Would break if:** a count the machine cannot carry freezes the window or runs out the
  GPU's memory; T-417 measures where. **DESIGN bet:** D-389.
- **Assumed:** controllers match the error's prefix, not the whole string. **Would break if:** one
  compares `== "invalid parameter"`; blik's own suites did, and were changed. **DESIGN bet:** D-390.
- **Assumed:** the controller's refusals came from one of `button_add`'s checks. **Would break
  if:** they came from somewhere else; the reason in the reply tells. **DESIGN bet:** D-390.

## How to verify
`PARTS=logfile,tileburst,tilectl just video-test`: 12 tiles in one window, the burst taken, each
refusal with its reason. `just test`: `a_window_takes_up_to_99_tiles_and_refuses_the_100th`, and
the outline test over 1 .. 99 tiles in every layout.

## Open questions (optional)
T-431: the controller's refusals of 2026-12-07. T-417 / T-418: the controller's two measures.
