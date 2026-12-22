# S21 - strip_tiles: RUN

## The risk this answers
T-114 (D-156, D-177). blik's strip view (T-085) shrinks a strip taller than the GPU's texture
limit (8192 on wgpu's defaults) until it fits: a 1600 x 32000 strip becomes 410 x 8192, so at
the width fit every source pixel is stretched about 4x - a blur. 4,792 of the owner's strips
are at least 8192 px tall (the media library organizer's counts). Before app code:
- **Sharpness:** do tiles of at most 8192 rows draw the strip at its full resolution, with no
  line where two tiles meet? The linear filter does not read past a texture's edge, so a seam
  row may come out different; an overlap of one source row, drawn through the UV, should fix it.
- **Cost:** what does each way cost in memory, first paint and frame time while scrolling?

## What it runs
`python -I ../bench_kit/tools/busy.py -- python -I spikes/strip_tiles/run.py` from blik's root,
after `cargo build --release --offline` in `spikes/strip_tiles` (agent, bench_kit's private
headless sway, never the owner's screen; its output copies DP-1's mode). Into
`bench/scratch/strip_tiles/` (gitignored):
1. `gen` stacks public-strips' CC0 frames (`a-strip-5-gutters.png`, `c-strip-10-touching.jpg`,
   both 1600 wide) into strips 1600 x 8192, 1600 x 32000 and 1600 x 65000 (PNG).
2. `show` draws a strip at the width fit, in one of:
   - `single`: today's blik - one texture, shrunk to the limit;
   - `all`: tiles of 4096 rows, every one uploaded at the start, the decoded copy dropped;
   - `lazy`: the decoded copy kept; only the tiles in view plus one each side are uploaded, the
     others freed as the view moves;
   - `--overlap 1` on `all` and `lazy`: each tile holds one row of each neighbour.
   With `--scroll 40` it moves 40 screen px a frame from the top to the bottom and prints the
   frame intervals, the time the frame's own work took, the uploads, the texture bytes and its
   RSS; 3 runs per variant on the 32000 and 65000 strips.
3. The seam: on the 8192 strip, which fits one texture whole (the reference), `single`, `all` and
   `all --overlap 1` are drawn with the 4096 seam 200 rows below the window's top and captured
   with grim; `diff` gives the largest channel difference to the reference and the rows over 2.

Spike code (`src/main.rs`) uses blik's vendored eframe and its default renderer (Vulkan, small
memory blocks, D-110); it shares no app code.

## PASS criterion (written before the run)
A tiled variant (`all` or `lazy`, with or without the overlap) PASSes when all hold on both
strips:
- **Sharp:** the texture holds every source row (no shrink), and against the reference no row
  differs by more than 2 levels at the seam.
- **Smooth:** while scrolling, at most 1 % of frame intervals are over 1.5x the median (a missed
  refresh), and the interval p95 is under 16.7 ms (one 60 Hz frame).
- **Memory:** texture bytes at most 1.2x the strip's RGBA size (`all`), RSS reported.
- **First paint:** no more than 1.2x `single`'s first frame (from the decoded picture to the
  second frame).
The verdict names the variant blik takes. FAIL if none meets all four.
