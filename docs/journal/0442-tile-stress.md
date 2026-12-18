# 0442 - How many video tiles one window plays smoothly: bench/tile-stress.py (T-417)

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** none new (D-389 raised the tiles to 99); row T-417
- **Done when:** a BENCHMARKS B-n with the table and a verdict per machine and output by a stated rule (no tile
  drops over 1 % of its frames), sent back by handoff

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The media library organizer, 2026-11-29, for the owner ("users can go wild and have 99 tiles, blik should
make a stress test of what is possible"): D-389 let a window take 99 tiles, and nothing said how many play
smoothly. `bench/tile-stress.py` starts one tiles window and then one `--tile-into` helper per tile, each
after the one before answers on its socket, as the controller does. Each tile plays a synthetic 1080p clip of
30 s (a moving test pattern with grain) at its own place, looping. For 4, 9, 12, 16, 25, 36, 49 and 99 tiles,
H.264 and HEVC, it reads over 20 s:
- each tile's dropped and late frames;
- its decoder;
- the window's frame gaps, CPU, memory and the GPU's busy share.

The rule, stated before any run: a count is SMOOTH when no tile drops over 1 % of its frames. A count whose
tiles do not all start within 30 s, or whose window stops answering, ends that codec's ladder.

A tile takes no mpv flags from its helper (blik-core ipc.rs `TileFlags`: headers, the display duration, a
log file, view), so the loop and the start offset go over each tile's socket once its file is in.

Smoke on desktop's headless rig: 4 H.264 tiles SMOOTH, every tile on vaapi, 0.6 s from the first helper to
all playing, the window's tree at 8 % of a core.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A ladder that stops:** the counts run upwards, and the first one that cannot start stops the codec's
  run; a count that starts but drops frames is still measured, since the organizer asked what is possible,
  not only what is smooth.

## Key files walked
- `bench/tile-stress.py` - `one_count` (the window, the helpers, the 20 s window), `clip`, `Screen`.
- `crates/blik/src/tile_into.rs` - what a helper passes on; `crates/blik-core/src/ipc.rs` - `TileFlags`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a headless sway output measures decode and draw cost like a screen. **Would break if:** the
  screen's presentation adds its own limit (a real refresh, a compositor's scan-out); the screen runs are
  asked of bench_kit (D-190: the kit runs it on the fleet's screens).
- **Assumed:** a synthetic clip with grain costs a decoder what a camera clip does. **Would break if:** the
  owner's videos run at higher bitrates; the benchmark row names the clip's bitrate.

## How to verify
`python -I bench/tile-stress.py --rig headless --counts 4 --codecs h264 --secs 5` prints one SMOOTH or NOT
SMOOTH line per count with its numbers.
