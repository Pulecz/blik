# 0222 - The next picture's one-frame step, looked for headless (T-110, B-45)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2 (a measurement with a finding)
- **Decisions:** D-162 (T-081 big JPEGs), bench_kit:D-040 (headless numbers stand in for blik's
  timers, never screen times)
- **Done when:** blik's own timers (key -> showing) headless on 0.6.37 against 0.6.39 locate the
  frame, then a fix or the reason it stays, and a DP-1 chunk on the owner's go.

> Plain English for an owner who does not read Rust fluently.

## What + why
bench_kit's DP-1 run after T-081 (journal 0151) saw blik's next picture on camera photos land
one 175 Hz frame later in 0.6.39 than in 0.6.37 (24.0 -> 30.4 ms, p 0.015). This entry asks
whether the headless rig shows the same step, where blik's timers can be read beside it.

Both old releases were rebuilt from their tags with their own bench-build features
(`git archive`, `cargo build --release -p blik --no-default-features --features
turbo,avif-out,heif,libwebp,png-squeeze,jxl,ipc,http`, 0.6.39 plus `wasm`), and run through
today's bench.py: `BLIK_BIN=<build> python -I bench/bench.py --rig headless --viewers blik --set
public-camera --next --runs 10`.

## Measured (B-45; desktop headless, 11 runs each: run 0 and 10 warm)
The key to the next picture on screen, each run in ms:
- 0.6.37: 22.0 22.2 21.9 22.7 20.8 21.3 26.1 26.7 28.2 26.0 20.9 (median 22.2)
- 0.6.39: 22.3 21.5 17.5 17.9 25.8 26.1 25.8 27.3 17.7 21.5 21.7 (median 21.7)
- HEAD (0.6.55 + T-166, T-092): 18.0 26.1 25.7 26.0 26.5 24.8 25.4 26.2 25.8 26.8 25.9 (median
  25.9)

The values fall into groups about 4-5 ms apart: the probe takes a sample every ~5 ms, so a
picture is seen at the first sample after it lands. 0.6.37 and 0.6.39 each have 4 of 11 runs in
the upper group; HEAD has 10 of 11.

- **The DP-1 step does not show headless:** 0.6.37 and 0.6.39 are the same here. Why is
  UNVERIFIED: headless sway paces its output by a software timer, not DP-1's vblank, so a frame
  late against DP-1's 175 Hz vblank need not be late here. Locating it needs the DP-1 chunk (the
  owner's go) or blik's frame timestamps on DP-1; the old builds print no `landed` stamps to
  compare.
- **HEAD is one probe sample later than both** (25.9 vs 21.7-22.2 ms, 10 of 11 runs in the upper
  group). Not T-110's frame, a new one between 0.6.39 and 0.6.55: its own row, T-168 (S): bisect
  the tags headless. B-42 (journal 0216) measured the same 27 ms on HEAD's camera next; T-165's
  read-ahead wake is one candidate, the egui / eframe update (T-017) another. SUPERSEDED by
  journal 0225 (B-52): HEAD had `video` and so drew on glow (D-179), the old builds on vulkan;
  HEAD on vulkan lands with them, no release moved it.
- Memory over the next (`next_vmhwm`): 331 / 293 / 269 MB, falling with each release (T-050's
  thumbnails, T-143's single buffer). SUPERSEDED by journal 0225: the same code gave 313 MB a day
  later, so the spread between days is larger than these steps.

## Key files walked
- `bench/bench.py` - `BLIK_BIN` (unchanged); the builds live in the session's scratch.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** today's bench.py measures the old builds as it measures HEAD. **Would break if:**
  an old build lacks a line bench.py waits for; the 0.6.37 and 0.6.39 runs gave every row.
- **Assumed:** 11 runs per build tell a group shift from chance. **Would break if:** a rerun of
  HEAD puts half its runs in the lower group; T-168 starts with that rerun.

## How to verify
- The commands above; the CSVs `bench/results/2026-11-05-desktop-public-camera-headless-t110-
  {v0.6.37,v0.6.39,head}.csv`.
