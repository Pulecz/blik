# 0164 - S21: strips over the texture limit, drawn in tiles

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 3 (spike S21)
- **Decisions:** D-178 (the variant); D-156, D-177 (the order)
- **Done when:** spikes/strip_tiles RUN.md + RESULTS.md (Verdict): a 1600 x 32000 strip
  drawn sharp at the width fit, memory and frame time measured (T-114)

> Plain English for an owner who does not read Rust fluently.

## What + why
A graphics card takes pictures ("textures") up to a size limit, 8192 px a side here. The
strip view (0.6.41) shrinks a taller strip to fit it: 1600 x 32000 becomes 410 x 8192, so at
your window's width every pixel is stretched about eight times - a blur. 4,792 of your strips
are that tall. The spike cut such strips into pieces ("tiles") of 4096 rows, each its own
texture, and drew them one under the other.

Result, PASS: every source pixel kept, scrolling smooth (0-3 frames missed out of 3459 at
175 Hz, each on a frame that uploaded a tile), first paint 17-20 ms. blik will upload only
the tiles in view plus one each side, so a 1600 x 65000 strip needs at most 100 MiB on the
card instead of 397. Building it into blik is T-115.

## Concepts explained
- **The seam:** the card smooths a stretched picture by blending each screen pixel from the
  four nearest source pixels. At a tile's edge the next row is in another texture, so the
  edge row is blended wrong: here 5 levels off on 2 screen rows. The fix: each tile also
  holds one row of each neighbour and draws only its own rows (the UV, the part of a texture a
  quad shows); the difference drops to 1 level.
- **First paint:** uploading every tile first took 55-113 ms; the visible ones only, 17-20.
  Today's shrink costs 141-272 ms (the CPU resize). The decode itself (334-685 ms for these
  PNGs) is the bigger part either way.

## Key files walked
- `spikes/strip_tiles/src/main.rs` - `gen` (stacks the CC0 frames into strips), `show` (the
  three ways: `single`, `all`, `lazy`), `diff` (the seam check).
- `spikes/strip_tiles/run.py` - runs every variant in bench_kit's headless sway and captures
  the seam with grim.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the headless rig's numbers (RX 9070, 175 Hz, a 3440 px window) carry over.
  **Would break if:** the Toshiba's integrated GPU uploads a 26 MB tile much slower; T-115
  checks its upload frames (the frame's work is the copy, 7 ms here).
- **Assumed:** blik keeps the shown picture's decoded copy even above `[perf] cache_mb`
  (verified: `blik_core::prefetch`, `evict_never_drops_center_even_when_over_budget`).
  **Would break if:** that rule changes; a strip would then lose the copy its tiles come from.
- **Assumed:** the bench_kit build that ran alongside (16:39, `just bench-build-knobs`) only
  touched the first two `single` runs. **Would break if:** the tiled runs were also slowed;
  they dropped 0-3 frames, so the PASS holds either way.
- **Not measured:** a window narrower than the strip, a scale above 1, zoom above 1x, VRAM
  directly.

## How to verify
From the repo root: `cargo build --release --offline` in `spikes/strip_tiles`, then
`python -I ../bench_kit/tools/busy.py -- python -I spikes/strip_tiles/run.py 3`; the
PERF / SEAM / DIFF lines match RESULTS.md.
