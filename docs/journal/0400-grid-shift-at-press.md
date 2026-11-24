# 0400 - The grid's shift+click reads shift at the press (T-360)

- **Date:** 2026-11-24
- **Commits:** see the git log for T-360 (the code with this entry; `test(chrome)` before it)
- **Tier:** 2
- **Decisions:** D-355
- **Done when:** the order placed from blik's side (a `--verbose` line of the modifiers blik's
  click saw), the check waits on that line or the cause is fixed; chrome-test passes 10 runs in a
  row on testpc

> Plain English for an owner who does not read Rust fluently.

## What + why
chrome-test's "in the grid shift+click on c marks a .. c" failed 2 times in about 10 runs on
testpc. The kit held shift down, blik drew a frame with shift held, then the kit clicked. blik
still took a plain click. The owner's own shift+click worked (h164).

The grid decided "shift or not" from the modifiers held on the frame the click was reported.
egui reports a click when the button goes UP. The kit's keyboard and pointer are two separate
Wayland clients, and its `held("shift")` lets shift go right after the click. So sway can deliver
"shift up" before "button up". On that frame shift is already released, and the click reads as a
plain one.

The fix (D-355) reads shift when the button goes DOWN, the moment a person means. Each frame the
grid looks for a primary-button press among egui's input events and keeps the modifiers that
press carried. A click is a range when shift was held at the press, or is held at the release, as
before. `--verbose` prints `blik: grid click shift at press X at release Y` for each click, and
chrome-test's FAIL detail shows that line.

## Concepts explained
- **egui's input events:** each frame egui hands the app the raw events since the last frame.
  `Event::PointerButton { pressed: true, modifiers, .. }` is the button going down, with the keys
  held at that moment. `Response::clicked()` comes later, on the release frame, and
  `i.modifiers` is the keys held NOW.
- **Two Wayland clients:** the bench kit's virtual keyboard and virtual pointer reach sway on two
  separate connections. sway orders events within one connection, not across the two.

## Key files walked
- `crates/blik/src/grid.rs` - `primary_press_mods`: the last primary press of a frame's events
  and its modifiers. Two unit tests: a shift released before the release still counts; only a
  primary press counts, the last press wins. The click arm ORs the press's shift with the
  release's.
- `crates/blik/src/main.rs` - `App::grid_press_mods`: the press's modifiers, kept across frames,
  since press and release usually fall on different frames.
- `scripts/chrome-test.py` - the FAIL detail carries blik's click line.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the failures were shift released before the button's release, NOT shift
  arriving after the press. **Would break if:** a FAIL comes back with `at press false at release
  false`. The verbose line shows which; then the cause is the press racing shift's ModifiersChanged
  in winit, and the check would need to wait on blik's own modifiers. **DESIGN bet:** D-355.
- **Assumed:** a person never means a plain click when shift was down at the press.
  **Would break if:** someone presses with shift, lets shift go before the release and wants a
  plain click; blik makes a range then. The other order (a press, then shift before the release)
  still makes a range, through the release's shift (the OR).

## How to verify
- `just test`: grid.rs's `press_tests`.
- 10 runs in a row on testpc with the dev binary:
  `sh scripts/fleet-installed-test.sh "$PWD/target/release/blik" testpc "chrome"`, looped by a
  scratch script: 10 of 10 runs PASS, 114 of 114 checks each, the shift+click check PASS in all
  ten (2026-11-24 12:34 - 12:44, about 1 minute a run). Before the fix: 2 FAILs in about 10.
- The cause is assumed, not pinned: those ten runs printed blik's click line only on a FAIL. Eight
  more runs printed it as a lowercase `note:`, which the fleet's output does not pass on
  (suite-lanes.py shows `NOTE ` lines only; fixed in b541840). The three runs on 0.6.122's package
  printed `NOTE  T-360 ['blik: grid click shift at press true at release true']`, all three: shift
  was still down at the release, so the race did not come up in them. If a later run prints `at
  press true at release false` the assumed cause is seen; `at press false` would break it (the
  ledger above).
