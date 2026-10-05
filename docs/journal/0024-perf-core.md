# 0024 - v0.4.2 perf core: stamps, memory budget, decode-to-fit, regression preset

- Date: 2026-09-01 (in progress)
- Commits / spikes: (A) stamps c50e37d; (C) `--quick` preset 8579eec; (D)
  spikes/decode_crates 8c7f720; (B1) `[perf] cache_mb` + derived radius 7a09190; (B2)
  decode-to-fit + want_full (this)
- DESIGN refs: sec 5 (STARTUP COST, MEMORY BUDGET, decode-to-fit), O-8, O-13, O-14; ROADMAP
  v0.4.2

## What + why
After the twelve-viewer BENCHMARKS round the owner asked when to optimize: now, or at v1.0
after every feature. The answer that was accepted (2026-09-01): optimize the ARCHITECTURE
now and the details later. The cache shape (what one cache entry is, how many there are),
the decode path and the startup path are what v0.5 (tree: `Playlist::replace` + cache
resets), v0.9 (compare: two frames live at once) and the RAW preview (decoder trait) all
build on; changing them afterwards means touching each of those twice. Micro-tuning of wgpu
init (PipelineCache, font atlas) stays at v0.8 because O-7 replaces the vendored eframe and
would throw that work away. The owner's own argument - "optimize the core now, then a later
slowdown names the feature that caused it" - only works with a check that runs per FEATURE,
so the slice also ships numbers that need no display (`--verbose` stamps, `--selftest`) and
a three-minute bench preset.

Part A (this commit) adds the stamps and changes no behaviour. Every open now prints, under
`--verbose`, how long the toolkit took before blik's own code ran (`t_app_new`), when the
first frame was drawn (`t_first_frame`), and for the first image how long decode, fit-scale
and upload each took; every later image prints its decode / scale / upload. `--selftest`
prints `decode_ms` per image and the process RSS. `bench/bench.py` records the stamps as
rows next to the external probe's numbers.

First measured facts from the stamps (headless `--selftest`, release build, this rig):
- g80 JPEG 4592x3448: `decode_ms` 49-82 per image (median ~60); RSS 506-524 MB after ten
  images.
- pics2 tall PNG 1342x11035: `decode_ms` 23. That REFUTES the BENCHMARKS.md reading "blik's
  PNG decode is ~190 ms, 1.5x a libpng-class decoder": the decode is fast; the 375 ms open
  goes elsewhere - the 11035-pixel height exceeds the 8192 GPU texture limit, so the UI
  thread runs `downscale_to_fit` (`image::imageops::resize`, Triangle, journal 0017) on 14.8
  MP before the upload. The windowed split (`upload_ms`) is measured by the next `--quick`
  run. Part B moves that work onto the worker.

Part D, the decode-crate spike (spikes/decode_crates, headless, same bytes through each
crate):
- The fit SCALER decides the design: `image::imageops::resize` (Triangle) takes 92 ms on a
  16 MP frame - longer than the decode - while `fast_image_resize` Box takes 17 ms.
  Decode-to-fit at 92 ms per neighbour would have eaten the riffle; at 17 ms it is a fifth
  of a decode. fast_image_resize is in.
- JPEG: libjpeg-turbo (turbojpeg crate) 43-49 ms vs image's 61-72 on the same bytes, and
  36-42 ms at DCT scale 1/2 (a 2296x1724 frame that already fits the draw region). A v0.8
  backend candidate behind the `Decoder` trait; not in this slice. image's `to_rgba8()`
  alone costs ~8 ms (zune-jpeg can emit RGBA directly).
- PNG: `png` 19 ms, image 24, zune-png 25 on the tall screenshot - nothing to gain; zune-png
  dropped.

Part B1, the memory budget: `[perf] cache_mb` (default 256, range 32..4096) replaces the
hard-coded 512 MiB cap, and the prefetch radius is no longer the constant 3:
`prefetch_radius(cache_bytes, frame_bytes)` = how many neighbours a side fit the budget next
to the centre, clamped 1..8, where `frame_bytes` is the CURRENT entry's decoded size once it
is ready (the app re-runs `refocus` when a new image lands, so the radius widens for a
screenshot folder and narrows for 16 MP photos). Headless `--selftest` on the ten 16 MP
JPEGs: RSS 506 -> 265 MB (radius 1: centre + one each side = 3 x 63 MB plus the decode in
flight), the browse riffle still ready in 0.0 ms at a 150 ms dwell, scrub unchanged (one
decode each). The full-res cache is the honest limit of a 256 MiB budget: 4 frames. Part B2
makes the entries fit-size so the same budget holds 13 and the radius returns to 6.

Part B2, decode-to-fit (O-8): the worker now knows the draw region in device pixels and the
GPU texture limit (`Prefetcher::set_limits`, sent every frame, reacts only when a bound
grows). A still image larger than the region is cached as a FIT copy (a 16 MP frame becomes
1886x1416 = 10.7 MB instead of 63) via `fast_image_resize` Box in 6-8 ms on the worker; the
centre goes out at full size first so the open never waits for the scale, then its fit copy
replaces it while the UI keeps the full texture it already uploaded. When the view draws
more device pixels than the copy holds (1:1, or zoom past fit) the app calls `want_full(id)`
once; the worker decodes that id at full size ahead of the window and the app re-uploads
when it lands (about one decode of latency, shown from the fit copy meanwhile). Animated
images are never scaled. The GPU max-dimension clamp (the tall PNG's 11035 > 8192) runs on
the worker now, not the UI thread. Headless `--selftest` on the ten 16 MP JPEGs: RSS 506 ->
150 MB, radius 1 -> 8, riffle ready 0.0 ms at 150 ms dwell; the tall PNG caches at 172x1416
(a first cut produced 172x1414 from a second rounding, which would have failed the "large
enough" check and re-decoded it on every window change - fixed with `scale_to(exact)` + a
unit test).

## Concepts explained
- Wall-clock stamps vs profilers: a stamp is `Instant::now()` at a seam plus `elapsed()`
  later - a few nanoseconds, always on, printed only with `--verbose`. It answers "which of
  the three phases is slow" every run, which a profiler answers once on a developer's box.
  Tuning without a stamp is guessing (the PNG "1.5x" reading above was such a guess).
- `Ready` (blik-core `prefetch.rs`): the cache used to hold bare pixels (`Arc<Frames>`); it
  now holds a small struct - the pixels plus how they were made (`decode_ms`, `scale_ms`).
  `get()` clones it: an `Arc` clone is one atomic increment, the floats are copied - still
  cheap enough to call every frame.
- Worker thread vs UI thread: decode happens on the prefetch worker, so `decode_ms` never
  blocks a frame; the max_tex downscale and the texture upload happen on the UI thread, so
  `upload_ms` IS a frame stall - that is why the tall PNG matters even though its decode is
  23 ms.

## Key files walked
- crates/blik-core/src/prefetch.rs - `Ready` (frames + `full_dims` + `is_full` + timing),
  `Limits` (fit region + max_dim; `wanted` / `satisfied_by`), `decode_entry` (decode, clamp,
  fit copy, centre full-first), `want_full`, `prefetch_radius`, `evict_to_budget` (full
  non-centre entries go first), `shrink_to_fit` (a full still entry under a fit bound
  becomes its fit copy from the cached frame; `set_limits` dirties the window when a fit
  bound appears).
- crates/blik/src/main.rs - `pin_malloc_mmap_threshold` (glibc `mallopt`), `cur_bytes` (the
  centre entry's size the radius was derived from; a change re-runs `refocus`).
- crates/blik-core/src/lib.rs - `fit_dims` / `scale_to` / `scale_to_fit` on
  fast_image_resize (Box, straight alpha); `downscale_to_fit` (thumbnails + the max-dim
  clamp) delegates to them.
- crates/blik-core/src/config.rs - `perf_integer` (shared parser for `thumb_workers` +
  `cache_mb`).
- crates/blik/src/main.rs - `App::new` (`t_app_new`), `ui()` (`t_first_frame`),
  `note_first_paint` (the split line), the upload block (`upload_ms`), `run_selftest`
  (headless numbers).
- bench/bench.py - `read_first_paint` - parses the stamps into `blik_*` metric rows;
  `--quick` (parse() applies the preset, `print_quick_tables` prints open / map / next /
  RSS + the stamp medians from the run's own `-quick.csv`).

## Assumptions + risks (the postmortem ledger)
- Assumed: the fit copy at the draw region's device-pixel size is visually identical to the
  full frame drawn at fit (the GPU would have minified the same pixels). Would break if: the
  GPU's LINEAR minification of a full-res texture looked better than a Box downscale
  (aliasing on fine detail) - then the fit copy needs a better filter (Bilinear / Lanczos in
  fast_image_resize, ~2 ms more). DESIGN bet: O-8 "scaled decode-to-fit keeps 4K/8K snappy".
- Assumed: one extra decode on zoom-past-fit (~60-80 ms for 16 MP, shown from the fit copy
  meanwhile) is acceptable. Would break if: pixel-peeping every image is the workflow (a
  culler zooming 100% on each shot) - then the radius-1 neighbours should be kept full (a
  `[perf]` knob, or want_full for the next id when the view is at 1:1). DESIGN bet: O-14
  "keep the next-image tie while getting under swayimg's RSS".
- Assumed: the centre-full-first publish keeps the open-to-pixels number (the scale step is
  paid after the upload). Would break if: the second publish (the fit copy replacing the
  full entry) triggered a re-upload - it does not (`tex_key` carries `is_full`; a full
  texture is kept). Verified by the upload rule; the windowed `--quick` run (2026-09-01)
  read open 246 vs 241 at N=10 with bimodal runs - not a regression the data can call; the
  second quick run (48dd5ec) read 245 - the owner tagged v0.4.2 on it and skipped the full
  batch (other viewers' rows are known), so "open not worse than 241" stays UNDECIDED until
  the next release-time `make bench`.
- Assumed: getting the CPU cache under 179 MB gets the PROCESS under 179 MB. WRONG: the
  smaps diagnostic (BENCHMARKS.md "Regression preset") measured a 155 MB toolkit floor on a
  64x64 PNG, 107 MB of it Mesa RADV's own libLLVM + libgallium (shared-clean; excluding
  lavapipe changes nothing). RSS is now floor + budget exactly; the gate is restated that
  way. DESIGN bet O-14 stands (469 -> 251).
- Assumed: the first prefetch window and the first frame's `set_limits` happen in an order
  that does not matter, and a full entry may stay full until eviction ("no re-shrinking").
  WRONG: `App::new` issues the window before any frame, so the centre + neighbour decoded
  FULL (2 x 60 MB) and stayed. Fixed the same day: a fit bound APPEARING dirties the window
  and the worker's pass runs `shrink_to_fit` on full still entries from the cached frame
  (6-8 ms, no re-decode; the frame just served for `want_full` is left alone that pass so
  the app can upload it; the app keeps a full texture when its entry shrinks). The app
  re-derives the radius when the centre entry's byte size changes. Would break if: the app
  needed the CPU copy of the full frame after upload (it does not: the texture holds it; a
  cull re-upload of the same id keeps the texture).
- Assumed: freed decode buffers go back to the kernel. WRONG with glibc's dynamic mmap
  threshold: after the first ~11 MB fit copy was freed the threshold rose past it, later
  copies came from thread arenas and stayed resident (+20 MB per next-image even at
  `cache_mb = 32`, 50-60 MB slack at 256). Fixed: `pin_malloc_mmap_threshold`
  (`mallopt(M_MMAP_THRESHOLD, 1 MiB)` first thing in `main`, glibc only). Cost: a page-fault
  pass per fresh >= 1 MiB buffer, under a millisecond per fit copy. Would break if: a
  non-glibc libc ignored it (musl: no-op by the cfg) or something allocated many 1-31 MiB
  buffers per frame (nothing in blik does; egui's per-frame buffers are far smaller).
- Decided (owner, 2026-09-01): `cache_mb` default stays 256 (251 MB flat on 16 MP folders);
  a low-RAM machine lowers it (32 -> 188 MB). Documentation only - the knob existed since
  B1; default-config.toml and README carry the measured numbers and the caveats (narrower
  read-ahead, more full re-decodes on zoom past fit, the 155 MB toolkit floor stays). Would
  break if: a future toolkit change moved the floor - the config comment quotes 155 MB,
  re-measure it at O-7.
- Assumed: `set_limits` every frame is free. Would break if: the mutex contended with a
  decoding worker (the worker holds `want` only for a gen check) - no; or if a resize storm
  dirtied the window each frame - only growth dirties, and only once until the next
  `set_want`.
- Assumed: `t_app_new` is the toolkit-init boundary (eframe creates window + wgpu device
  before calling the app constructor). Would break if: eframe moved surface creation after
  `App::new` (then the stamp undercounts toolkit time). DESIGN bet: O-13 targets "map under
  100 ms" - the stamp must measure the same thing the harness's window-map probe sees.
- Assumed: printing three lines to stdout costs nothing measurable. Would break if: stdout
  is a slow pipe read by nobody (bench.py reads it non-blocking; a full pipe would block
  blik). DESIGN bet: D-010 0% idle - a blocked println on the UI thread would show as a
  stall in the harness, not as CPU.
- Assumed: `decode_ms` from the worker is the number a "decode-isolating metric" needs
  (BENCHMARKS "Reading" section). Would break if: the comparison viewers' decode cannot be
  isolated the same way - then the cross-viewer decode claim stays a derived one and only
  blik's own trend is exact.

## How to verify
- `cargo build --release && ./target/release/blik --selftest bench/scratch/img-g80-jpeg` -
  each line carries `decode_ms=`, the summary carries `rss N MB`.
- Windowed: `./target/release/blik -v <file>` prints `t_app_new=`, `t_first_frame=`, a
  `first-paint` line with `decode_ms= scale_ms= upload_ms=`, then `showing ... decode_ms=`
  per image.
- `python3 bench/bench.py --quick` (owner's go) adds `blik_t_app_new`, `blik_decode_ms`,
  `blik_upload_ms` rows to the CSV. First run 2026-09-01 (`--viewers blik`, N=10): open 246
  / map 180 / next 43 / RSS 290 MB / idle 0.0%; stamps t_app_new 130, t_first_frame 168,
  decode 75, scale 0 (centre published full first), upload 9. Second run on 48dd5ec (after
  the shrink + mallopt fixes): open 245 / map 180 / next 32 / RSS 253 MB flat / idle 0.0%;
  same stamps. Both runs share the CSV (first ten `run` numbers per metric = 753caf4, second
  ten = 48dd5ec). Table + reading in BENCHMARKS.md "Regression preset".
- RSS split by hand (owner's go): launch blik on a 64x64 PNG and on the 16 MP folder, read
  `/proc/<pid>/status` VmRSS + `smaps_rollup` after open and after one and two next-image
  keys; the floor is the tiny-image number, the cache is the growth, anything else is a bug.
  After the fixes: 178 MB open / 251 MB flat (256 default), 188 flat at `cache_mb = 32`;
  headless `--selftest` 107 MB.

## Open questions
- O-13: the split between eframe's window creation and the wgpu adapter request stays inside
  the vendored eframe - not instrumented on purpose (O-7 drops the vendor).
