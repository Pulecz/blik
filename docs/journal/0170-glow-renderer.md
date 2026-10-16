# 0170 - glow renderer: the default of a build with videos (pictures missed the 5 % bar)

- **Date:** 2026-10-16
- **Commits:** (this) - with T-116 (journal 0171): both change the same files
- **Tier:** 2
- **Decisions:** D-179 (the fallback applied)
- **Done when:** headless, the CC0 sets, glow vs wgpu, 3 runs each: start, open, next, zoom
  step, VRAM and `just strip-test`; glow within 5 % on every median and VRAM not higher -> the
  default flips; otherwise glow only with `video`
- **Tag:** - (0.6.43 with T-116)

> Plain English for an owner who does not read Rust fluently.

## What + why
Videos play through libmpv, which draws only with OpenGL, so blik's window has to run on
eframe's own OpenGL renderer ("glow") instead of wgpu (D-179, S22). The owner's ruling: glow
becomes the default for everyone if pictures are no slower on it; otherwise glow only where
videos need it.

The check ran on bench_kit's headless rig at DP-1's mode (3440 x 1416, 175 Hz), the same release
binary twice: `[perf] renderer = "vulkan"` (wgpu) and `"glow"`, the public-camera (10 runs) and
public-sizes (5 runs) sets, medians:

| | camera wgpu | camera glow | sizes wgpu | sizes glow |
|---|---|---|---|---|
| window to picture (open) | 106.1 ms | 84.4 (-20 %) | 77.7 | 58.9 (-24 %) |
| eframe start to first frame | 39.5 ms | 19.0 | 40.0 | 22.0 |
| next picture | 24.0 ms | 26.7 (+11 %) | 21.0 | 21.1 (+0.5 %) |
| zoom step | 10.6 ms | 10.4 | - | - |
| idle VRAM | 140 MB | 163 MB (+16.5 %) | 160 MB | 100 MB (-38 %) |
| VRAM after zoom | 197 MB | 163 MB (-17 %) | - | - |
| idle GTT (system memory the GPU maps) | 4 MB | 20 MB | 4 MB | 20 MB |

Verdict: **the bar is missed**, so the fallback applies. Idle VRAM on camera photos is 16.5 %
higher on glow, the same number in every run (real, not noise). Next picture on camera is 11 %
slower by the median; the runs spread from 18 to 38 ms on glow and 18 to 27 on wgpu, so that
one is mostly noise, but the VRAM alone fails the bar. Everything else is better on glow: the
window opens 20-24 % sooner and eframe is up 20 ms earlier.

So: **a build with the `video` feature (the package) defaults to glow; a build without it
defaults to vulkan, as before.** `[perf] renderer = "vulkan"` still picks wgpu in any build
(then videos show an alert instead of playing). The public-strips set measured nothing on
either renderer (the probe saw no picture content in 1600 x 6160 strips, a bench limit);
`just strip-test` covers strips instead: 27/27 on glow.

One fix came out of strip-test: glow asked the driver for the largest texture and got at least
32000 (the 1600 x 32000 strip went up whole; wgpu keeps 8192), so tall strips skipped the
tiles (T-115) on glow and 4 checks failed. glow now keeps at most 8192 too, so both
renderers take the same, tested path. Every other headless suite passes on glow unchanged:
ipc 146, compare 36, chrome 33, dialog 29, collage 47, url 32.

## Concepts explained
- **Option = "unset".** `[perf] renderer` is now `Option<Renderer>` in blik-core: `None` means
  "the build's default", which only the front-end knows (blik-core is built without blik's
  cargo features). `main` picks glow when compiled with `video`, vulkan otherwise
  (`cfg!(feature = "video")`).
- **VRAM vs GTT.** VRAM is the graphics card's own memory; GTT is ordinary memory the card
  maps. glow's driver keeps about 16 MB more in GTT; the bar was set on VRAM.

## Key files walked
- `crates/blik-core/src/config.rs` - `perf_renderer_from_toml` - unset or wrong = None.
- `crates/blik/src/main.rs` - `main` (the build's default), `App::new` (`max_tex` capped).
- `bench/viewers-t117.toml`, `bench/seed/blik-wgpu`, `bench/seed/blik-glow` - the two rows.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 23 MB more idle VRAM on 12 MP photos does not matter to a user with a video
  build. **Would break if:** a small-VRAM machine (the Z20, R-7) runs short; then
  `renderer = "vulkan"` is the answer and the bench (T-123) shows it. **DESIGN bet:** D-179.
- **Assumed:** next picture on glow is as fast as on wgpu (the median gap is within the run
  spread). **Would break if:** T-123's held-key riffle on DP-1 shows glow behind.
- **Assumed:** 8192 is enough for both renderers. **Would break if:** a picture over 8192 in
  both sides; it is downscaled as on wgpu since T-048.

## How to verify
`just bench-build && just strip-test` (27 checks); the medians:
`bench/results/2026-10-16-desktop-public-{camera,sizes}-headless-t117.csv` (viewer `blik` =
wgpu, `blik-glow` = glow).
