# 0024 - v0.4.2 perf core: stamps, memory budget, decode-to-fit, regression preset

- Date: 2026-09-01 (in progress)
- Commits / spikes: (A) stamps c50e37d; (C) `--quick` preset 8579eec; (D) spikes/decode_crates
  8c7f720; (B1) `[perf] cache_mb` + derived radius (this); (B2) fit-size entries - hash added when it lands
- DESIGN refs: sec 5 (STARTUP COST, MEMORY BUDGET, decode-to-fit), O-8, O-13, O-14; ROADMAP v0.4.2

## What + why
After the twelve-viewer BENCHMARKS round the owner asked when to optimize: now, or at v1.0 after every
feature. The answer that was accepted (2026-09-01): optimize the ARCHITECTURE now and the details later.
The cache shape (what one cache entry is, how many there are), the decode path and the startup path are
what v0.5 (tree: `Playlist::replace` + cache resets), v0.9 (compare: two frames live at once) and the RAW
preview (decoder trait) all build on; changing them afterwards means touching each of those twice.
Micro-tuning of wgpu init (PipelineCache, font atlas) stays at v0.8 because O-7 replaces the vendored
eframe and would throw that work away. The owner's own argument - "optimize the core now, then a later
slowdown names the feature that caused it" - only works with a check that runs per FEATURE, so the slice
also ships numbers that need no display (`--verbose` stamps, `--selftest`) and a three-minute bench preset.

Part A (this commit) adds the stamps and changes no behaviour. Every open now prints, under `--verbose`,
how long the toolkit took before blik's own code ran (`t_app_new`), when the first frame was drawn
(`t_first_frame`), and for the first image how long decode, fit-scale and upload each took; every later
image prints its decode / scale / upload. `--selftest` prints `decode_ms` per image and the process RSS.
`bench/bench.py` records the stamps as rows next to the external probe's numbers.

First measured facts from the stamps (headless `--selftest`, release build, this rig):
- g80 JPEG 4592x3448: `decode_ms` 49-82 per image (median ~60); RSS 506-524 MB after ten images.
- pics2 tall PNG 1342x11035: `decode_ms` 23. That REFUTES the BENCHMARKS.md reading "blik's PNG decode
  is ~190 ms, 1.5x a libpng-class decoder": the decode is fast; the 375 ms open goes elsewhere - the
  11035-pixel height exceeds the 8192 GPU texture limit, so the UI thread runs `downscale_to_fit`
  (`image::imageops::resize`, Triangle, journal 0017) on 14.8 MP before the upload. The windowed split
  (`upload_ms`) is measured by the next `--quick` run. Part B moves that work onto the worker.

Part D, the decode-crate spike (spikes/decode_crates, headless, same bytes through each crate):
- The fit SCALER decides the design: `image::imageops::resize` (Triangle) takes 92 ms on a 16 MP frame -
  longer than the decode - while `fast_image_resize` Box takes 17 ms. Decode-to-fit at 92 ms per
  neighbour would have eaten the riffle; at 17 ms it is a fifth of a decode. fast_image_resize is in.
- JPEG: libjpeg-turbo (turbojpeg crate) 43-49 ms vs image's 61-72 on the same bytes, and 36-42 ms at
  DCT scale 1/2 (a 2296x1724 frame that already fits the draw region). A v0.8 backend candidate behind
  the `Decoder` trait; not in this slice. image's `to_rgba8()` alone costs ~8 ms (zune-jpeg can emit
  RGBA directly).
- PNG: `png` 19 ms, image 24, zune-png 25 on the tall screenshot - nothing to gain; zune-png dropped.

Part B1, the memory budget: `[perf] cache_mb` (default 256, range 32..4096) replaces the hard-coded
512 MiB cap, and the prefetch radius is no longer the constant 3: `prefetch_radius(cache_bytes,
frame_bytes)` = how many neighbours a side fit the budget next to the centre, clamped 1..8, where
`frame_bytes` is the CURRENT entry's decoded size once it is ready (the app re-runs `refocus` when a new
image lands, so the radius widens for a screenshot folder and narrows for 16 MP photos). Headless
`--selftest` on the ten 16 MP JPEGs: RSS 506 -> 265 MB (radius 1: centre + one each side = 3 x 63 MB
plus the decode in flight), the browse riffle still ready in 0.0 ms at a 150 ms dwell, scrub unchanged
(one decode each). The full-res cache is the honest limit of a 256 MiB budget: 4 frames. Part B2 makes
the entries fit-size so the same budget holds 13 and the radius returns to 6.

## Concepts explained
- Wall-clock stamps vs profilers: a stamp is `Instant::now()` at a seam plus `elapsed()` later - a few
  nanoseconds, always on, printed only with `--verbose`. It answers "which of the three phases is slow"
  every run, which a profiler answers once on a developer's box. Tuning without a stamp is guessing (the
  PNG "1.5x" reading above was such a guess).
- `Ready` (blik-core `prefetch.rs`): the cache used to hold bare pixels (`Arc<Frames>`); it now holds a
  small struct - the pixels plus how they were made (`decode_ms`, `scale_ms`). `get()` clones it: an
  `Arc` clone is one atomic increment, the floats are copied - still cheap enough to call every frame.
- Worker thread vs UI thread: decode happens on the prefetch worker, so `decode_ms` never blocks a
  frame; the max_tex downscale and the texture upload happen on the UI thread, so `upload_ms` IS a
  frame stall - that is why the tall PNG matters even though its decode is 23 ms.

## Key files walked
- crates/blik-core/src/prefetch.rs - `Ready` - the cache entry: frames + timing; the worker fills it.
- crates/blik/src/main.rs - `App::new` (`t_app_new`), `ui()` (`t_first_frame`), `note_first_paint`
  (the split line), the upload block (`upload_ms`), `run_selftest` (headless numbers).
- bench/bench.py - `read_first_paint` - parses the stamps into `blik_*` metric rows; `--quick` (parse()
  applies the preset, `print_quick_tables` prints open / map / next / RSS + the stamp medians from the
  run's own `-quick.csv`).

## Assumptions + risks (the postmortem ledger)
- Assumed: `t_app_new` is the toolkit-init boundary (eframe creates window + wgpu device before calling
  the app constructor). Would break if: eframe moved surface creation after `App::new` (then the stamp
  undercounts toolkit time). DESIGN bet: O-13 targets "map under 100 ms" - the stamp must measure the
  same thing the harness's window-map probe sees.
- Assumed: printing three lines to stdout costs nothing measurable. Would break if: stdout is a slow
  pipe read by nobody (bench.py reads it non-blocking; a full pipe would block blik). DESIGN bet: D-5b
  0% idle - a blocked println on the UI thread would show as a stall in the harness, not as CPU.
- Assumed: `decode_ms` from the worker is the number a "decode-isolating metric" needs (BENCHMARKS
  "Reading" section). Would break if: the comparison viewers' decode cannot be isolated the same way -
  then the cross-viewer decode claim stays a derived one and only blik's own trend is exact.

## How to verify
- `cargo build --release && ./target/release/blik --selftest bench/scratch/img-g80-jpeg` - each line
  carries `decode_ms=`, the summary carries `rss N MB`.
- Windowed: `./target/release/blik -v <file>` prints `t_app_new=`, `t_first_frame=`, a `first-paint`
  line with `decode_ms= scale_ms= upload_ms=`, then `showing ... decode_ms=` per image.
- `python3 bench/bench.py --quick` (owner's go) adds `blik_t_app_new`, `blik_decode_ms`,
  `blik_upload_ms` rows to the CSV.

## Open questions
- O-13: the split between eframe's window creation and the wgpu adapter request stays inside the vendored
  eframe - not instrumented on purpose (O-7 drops the vendor).
