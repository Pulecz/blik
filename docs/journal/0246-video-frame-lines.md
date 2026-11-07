# 0246 - blik's own video frame times per run (T-184, the lines)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-190 (the fleet's video bench is blik's script, bench_kit runs it)
- **Done when (TASKS T-184):** video-bench.py keeps blik's own per-frame times of each run beside
  the CSV (counts and times only, as the riffle's lines; blik's `--verbose` lines NEW where it
  prints none), bench_kit reruns B-55 on laptop, the stall is placed (blik's window thread, the
  upload, libmpv's decode or vo) and a fix row opens if it is blik's. This entry is the first
  part; the rerun is B-61, asked of the kit.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
On laptop blik drops 11-12 frames of an AV1 clip in about one run of three, mpv none (B-54,
B-55). The bench only counted the drops; nothing said when in the run they fell or what blik was
doing then. Now `blik --verbose` prints a line for each video frame it draws, with the time and
how long libmpv's render call took, and with T-187's line for each egui frame beside it. A new
`--frame-lines` switch of video-bench.py starts blik with `--verbose` and keeps, per blik run,
those lines inside the 12 s play window as numbers in `<csv>.frames.jsonl`, with the run's longest
gap between two video frames and where it began. A gap of about 0.2 s at the time of the drops
says blik drew nothing then; whether the egui frames went on (blik's loop alive, libmpv late) or
stopped too (blik's window thread stalled) places the stall.

The switch is off by default: the lines cost blik a write per frame, so a run with them is not
compared with one without.

## Concepts explained (Python)
- **Reading after the window.** blik's output is read by a thread of the bench as it comes. The
  record is cut from it after the seeks that follow the play window, so the window's last lines
  have arrived; only lines whose time falls inside the window are kept.

## Key files walked
- `crates/blik/src/video.rs` - `Video::frame`, the `vframe` line around `mpv_render_context_render`.
- `bench/video-bench.py` - `frame_record`, `--frame-lines`, `--selftest-frame-lines`.
- `scripts/video-test.py` - the `keys` part's vframe check; `justfile` - `bench-test` runs the self-test.

## Measured
- `PARTS=keys just video-test` 43/43: 59 vframe lines in one second of a playing clip, each with
  unix_ms and render_ms (0.20 ms for the first).
- `python -I bench/video-bench.py --selftest-frame-lines` 4/4; `just bench-test` passes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a frame blik does not draw shows as a gap in the vframe lines. **Would break if:**
  libmpv dropped frames inside a render call that still ran on time (a decode drop); then the
  gaps stay small and the drops come from libmpv's decode, which is itself a placement.
- **Assumed:** a write per frame to a pipe does not cause the stall it measures. **Would break
  if:** the bench's reader thread fell behind and the pipe filled; at 60 lines a second against a
  64 KiB pipe it would take minutes of no reading.

## How to verify
- `python -I bench/video-bench.py --selftest-frame-lines`.
- `PARTS=keys just video-test` (the T-184 check).
- B-61 on laptop (the kit's).
