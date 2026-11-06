# 0225 - HEAD's later next picture is the glow renderer, not a release (T-168, B-52)

- **Date:** 2026-11-06
- **Commits:** (this commit)
- **Tier:** 2 (a measurement with a finding)
- **Decisions:** D-179 (glow is the default of a build with `video`, vulkan of one without),
  bench_kit:D-040 (headless numbers stand in for blik's timers, never screen times)
- **Done when (TASKS T-168):** a rerun of HEAD confirms the group, the tags between 0.6.39
  and 0.6.54 bisected headless name the release, then a fix or the reason it stays.

> Plain English for an owner who does not read Rust fluently.

## What + why
Journal 0222 (B-45) found HEAD's next picture one probe sample later than 0.6.37's and
0.6.39's on the headless rig (25.9 ms against 22.2 / 21.7, 10 of 11 runs in the upper group)
and called it a change between 0.6.39 and 0.6.55. Before bisecting, the three builds'
feature lists were compared (each run's manifest records them): the two old builds had no
`video` feature (it came with 0.6.43), and HEAD was `just bench-build`, which has it. A
build with `video` starts on the glow renderer, one without on vulkan (D-179). So B-45
compared two renderers, not two releases. This entry measures HEAD both ways.

## Measured (B-52; desktop headless, 11 runs each: run 0 and 10 warm)
Two release builds of HEAD (7e649ce) that differ only in `video`: `cargo build --release -p
blik --no-default-features --features turbo,avif-out,heif,libwebp,png-squeeze,jxl,ipc,http,
chrome-icons,wasm` (vulkan) and the same plus `video` (glow), each run with
`BLIK_BIN=<build> python -I bench/bench.py --rig headless --viewers blik --set public-camera
--next --runs 10`. load1 1.66 and 1.30 at the starts. CSVs
`bench/results/2026-11-06-desktop-public-camera-headless-t168-{novideo,video}.csv`.

The key to the next picture on screen, each run in ms:
- HEAD without `video` (vulkan): 22.2 17.1 28.5 27.9 29.8 22.1 17.2 29.5 20.4 22.7 22.1
  (median 22.2; 4 of 11 above 23.5 ms)
- HEAD with `video` (glow): 21.4 20.5 27.3 27.0 27.0 29.3 27.1 12.1 27.4 23.1 29.3 (median
  27.0; 7 of 11 above 23.5 ms)
- B-45 for comparison: 0.6.37 22.2 (4 of 11), 0.6.39 21.7 (4 of 11), HEAD with `video` 25.9
  (10 of 11).

- **The renderer, not a release:** HEAD on vulkan lands where 0.6.37 and 0.6.39 do (median
  22.2, 4 of 11 in the upper group); HEAD on glow is one probe sample later, as in B-45. No
  bisect is needed: on one renderer the end points agree, so no step is left to find.
- **Why it stays:** D-179 made glow the default of a `video` build because videos play only
  on glow; T-117 measured the cost then (the next picture +11 % by the median, journal 0170)
  and the owner accepted it. Someone who never opens a video can set `[perf] renderer =
  "vulkan"` (or a build without `video` starts there).
- **Memory:** `next_vmhwm` 325 MB on vulkan, 313 on glow. Journal 0222 read 331 / 293 / 269
  MB as "falling with each release"; today's HEAD on glow gives 313 where yesterday's gave
  269 on nearly the same code, so the spread between days is larger than those steps (why is
  not measured). That sentence does not hold either.

## Concepts explained
- **A feature flag changes more than features.** blik's cargo features decide what goes into
  the binary; `video` also decides which GPU path draws the window (glow for OpenGL, vulkan
  through wgpu), because libmpv can draw only into an OpenGL context. Two builds of the same
  code can therefore time differently for a reason that has nothing to do with the code.

## Key files walked
- `justfile` - `bench-build` (the features with `video`).
- `bench/results/*-t110-*.manifest.json` - `tested.version` lists each build's features.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two builds that differ only in `video` differ only in the renderer for a
  picture. **Would break if:** `video` code runs on a picture's path (it does not start
  libmpv before the first video, D-214).
- **Assumed:** 11 runs per build tell the groups apart. **Would break if:** a rerun on
  vulkan puts most runs in the upper group; 0.6.37, 0.6.39 and HEAD on vulkan agree at 4 of
  11.

## How to verify
- The two builds and runs above; count the runs above 23.5 ms in each CSV's `next_t_image`
  rows.
