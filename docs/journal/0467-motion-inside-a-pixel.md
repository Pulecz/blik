# 0467 - the click bench reads the strip; the suite sends a motion that moves no pixel (T-487)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-394 and D-396 (the click bench), D-403 (the strip); bench_kit:D-138
- **Done when:** `bench/tile-ui.py --quick --uis blik` measures 3 clicks on the headless rig;
  t369 passes with its new check on a bench build and on the next package, the video suite still
  under its 309 s.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Two test tools, no change in blik. (1) bench_kit's rerun of the click bench (B-101) stopped
before its first click: `bench/tile-ui.py` read the pause button's place from the tile's top row,
and since 0.6.142 pause is on the strip along the tile's bottom. It now reads both lines, each
with its own "hidden" line. T-476 waits on that rerun. (2) T-448 made a pointer motion that moves
no pixel wake nothing, and its only proof was a probe that reached into bench_kit's private
calls. bench_kit 0.4.1 has a public one, so the video suite checks it from now on.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Sub-pixel motion:** Wayland sends pointer places in 1/256 of a pixel. A hand resting on a
  mouse can send steps that stay inside one pixel; sway drops only a motion that goes nowhere at
  all. `nudge(0.25, 0)` is such a step.
- **Proving that nothing happened:** a check that waits and then sees nothing also passes when
  the motion never arrived. This one counts 5 window frames after the motion, and then sends a
  5 px move that must wake all three (the outline, the strip, mpv's `mouse`), so the same lines
  are shown to be readable.

## Key files walked
- `bench/tile-ui.py` (`tile_button`, `said_around`, `selftest`), `scripts/video-test.py`
  (`t369_part`: `start` takes more `[video]` lines and a core log; `main` asks for bench_kit
  0.4.1).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the clip plays on while the check runs, so the window keeps drawing frames.
  **Would break if:** a tile's frames stopped passing through the window's own drawing.
- **Assumed:** a 1 s outline (`tile_outline_secs = 1`) changes nothing else t369 reads.

## How to verify
`python -I bench/tile-ui.py --selftest`; `PARTS=t369` of the video suite on testpc
(`FORCE_FLEET=1 VIDEO=1 SUITES=video PARTS=t369 sh scripts/installed-test.sh /usr/bin/blik`).
