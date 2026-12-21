# 0463 - a motion that moved no pixel wakes nothing (T-448)

- **Date:** 2026-12-21
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new; T-344 (D-336), T-343, T-447 (D-397); loupe#1 (DESIGN 4681)
- **Done when:** a pointer motion that moves no device pixel keeps no tile outline and sends the
  core no `mouse` at the pixel it was last sent, and a real move still does both (unit tests in
  `video.rs` and `video_tiles.rs`; a rig probe on the bench build). The video suite's own check
  waits on bench_kit (T-487).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Four of the apps in the polish notes (loupe first) ignore pointer motion that did not move the
pointer, so their controls under a still hand stay asleep. blik woke the tiles' focus outline
on any motion event and handed every one to mpv as `mouse X Y`, which wakes uosc's bar. A probe
on the headless rig showed what actually arrives: sway drops a motion to the pixel the pointer is
already on, so exact repeats never reach blik there; a sub-pixel step does (a high-resolution
mouse, a hand resting on it). Such a step woke the outline and sent mpv `mouse` at the very
pixel it had already been sent. Now the outline counts a motion only when its device pixel
changed, and a core that has the pointer hears `mouse` only for a new pixel. A tile's row already
needed 3 points (T-447), and the tiles bar follows the row, so neither changes.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Device pixels, not points:** egui hands blik positions in points (logical units) with
  fractions; the screen draws whole device pixels (points times the scale). Two positions that
  round to the same device pixel are the same place on screen.
- **Two atomics, one decision:** `Video` is shared with mpv's event thread, so the last pixel sent
  lives in an `AtomicU64` (x and y packed into one word) beside the `mouse_in` flag. The decision
  itself is a pure function, `mouse_sends(was_in, last, at)`, tested without a core: after a
  leave the core no longer has the pointer, so the same pixel enters again.
- **A run of events in one frame:** a frame can carry several motions; each is told against the
  one before it, the first against the place the pointer had before the frame.
- **Wayland's wl_fixed:** pointer coordinates travel as fixed-point numbers with 1/256 pixel
  steps, which is why a sub-pixel motion exists at all.

## Key files walked
- `crates/blik/src/video.rs` (`mouse_move`, `mouse_place`, `mouse_sends`),
  `crates/blik/src/video_tiles.rs` (`input_active`, the outline's activity), the probe script
  (session scratchpad, not in the repo), `../bench_kit/bench_kit/vkbd.py` (`VirtualPointer`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no mpv script needs a repeated `mouse` at one pixel to keep something shown. uosc
  hides its bar on a timeout without movement, which is the point. **Would break if:** a script
  read a repeat as a keep-alive; its bar would hide under a still pointer, as mpv's own window
  does without blik.
- **Assumed:** the press path (`mouse_move` before `keydown`) needs no repeat: mpv already has
  that pixel.
- **Left as is:** a step that crosses a pixel's .5 boundary counts as a move (it lands on the next
  device pixel); the screen's cursor moves a pixel too.
- **Not in the suite yet:** `VirtualPointer.move_to` sends whole pixels only and the probe used
  the kit's private `_send`; blik's rule sends the gap to the kit (`bench_kit:handoff
  2026-12-21`), and T-487 adds the check to t369 once the kit has a public call.

## How to verify
`just test` (`a_motion_at_the_last_pixel_sends_no_mouse_until_a_leave`,
`a_motion_that_moved_no_pixel_keeps_no_outline`). The rig probe on the bench build: a quarter
pixel step shows no `blik: tile outline shown` and no `Run command: mouse` in the tile core's
`--log-file`; a 5 px move shows both. No owner step: a hand cannot make a motion that moves no
pixel on purpose.

## GUI KB feedback
- A pointer motion event is not a move: compositors send sub-pixel steps (and some send
  repeats), so anything that wakes on motion (an outline, a bar, an embedded player's `mouse`)
  should compare the device pixel with the last one it acted on.
