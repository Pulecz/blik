# S21 - strip_tiles: RESULTS

Verdict: PASS (2026-10-16) for tiles of 4096 rows with one row of overlap: `lazy --overlap 1`
(the tiles in view plus one each side on the GPU) is the variant blik takes (D-178);
`all --overlap 1` passes too. Without the overlap the seam FAILs (max 5 levels on 2 rows).

## Where and how
- 2026-10-16 16:40-16:47, `run.py 3` (RUN.md) in bench_kit's private headless sway, output
  3440 x 1440 (DP-1's mode), window 3440 x 1416, scale 1; Vulkan on the RX 9070, blik's
  renderer settings (D-110). The strips are 1600 wide, so the width fit is 2.15x.
- The box: `busy.py` ran it while a bench_kit session ran `just bench-build-knobs` (from
  16:39:40, "busy checks only"); the first two `single` runs on the 32000 strip (16:40) are
  slower and dropped frames, most likely from that build. No timed run was live.
- The texture limit was 8192: `single` shrank 1600 x 32000 to 410 x 8192 and 1600 x 65000 to
  202 x 8192 (12.8 and 6.3 MiB of texture).

## Numbers (3 runs each; scrolling 40 screen px a frame top to bottom, 175 Hz output)
Frame interval median 5.03 ms in every run (the refresh); "dropped" = intervals over 1.5x
the median. First frame = from the decoded picture to the second frame.

1600 x 32000 (RGBA 195.3 MiB; PNG decode 334-496 ms, the same for every variant):
- `single`: first frame 141 / 257 / 272 ms (the CPU shrink); dropped 13 / 14 / 0 of 1685
  (the first two under the build); texture 12.8 MiB; RSS 171-177 MB.
- `all`: first frame 55-58 ms; dropped 0; p95 5.08-5.09 ms, max 5.31; texture 195.3 MiB;
  RSS 171-174 MB (the decoded copy dropped after the upload).
- `all --overlap 1`: first frame 55-57 ms; dropped 0; texture 195.4 MiB; RSS 171-174 MB.
- `lazy`: first frame 17-18 ms; dropped 0; max interval 6.3-6.9 ms; texture 50 MiB at the
  top, 100 MiB at most; RSS 366 MB at the top, 394-417 MB at the end (the decoded copy kept);
  8 uploads, the frame's own work up to 7.3 ms on an upload frame (the tile's copy into
  egui's image), 0.001 ms otherwise.
- `lazy --overlap 1`: first frame 17-20 ms; dropped 0; max 6.6-7.3 ms; the same memory.

1600 x 65000 (RGBA 396.7 MiB; decode 673-685 ms):
- `single`: first frame 159-166 ms; dropped 0 of 3459; texture 6.3 MiB.
- `all` / `all --overlap 1`: first frame 110-113 ms; dropped 0; texture 396.7 / 396.9 MiB;
  RSS 171-175 MB.
- `lazy`: first frame 17-20 ms; dropped 3 / 0 / 0 (all 3 on upload frames, max 15.1 ms);
  texture 100 MiB at most; RSS 568-595 MB.
- `lazy --overlap 1`: first frame 18-20 ms; dropped 0 / 1 / 0 (on an upload frame, max 8.2
  ms); the same memory.

The seam (1600 x 8192 strip, the reference one texture; the tile seam at row 4096, drawn at
screen row 430):
- `all` without overlap: max 5 levels, 154 samples over 2, rows 429-430.
- `all --overlap 1`: max 1 level, no sample over 2.

## Against the bars (RUN.md)
- **Sharp:** every tiled variant keeps all 1600 x N source pixels (against 410 or 202 columns
  for `single`, a 4-8x blur at the width fit). Seam: PASS with the overlap only.
- **Smooth:** dropped at most 3 of 3459 (0.09 %) and p95 5.06-5.12 ms in every tiled run:
  PASS. Every dropped tiled frame was an upload frame.
- **Memory:** `all` texture 1.0x the RGBA size: PASS. `lazy` holds at most 4 tiles on the GPU
  (100 MiB at 1600 wide) and keeps the decoded copy in RAM.
- **First paint:** tiled 17-113 ms against `single`'s 141-272 ms: PASS (the shrink costs more
  than the tile uploads). The decode (334-685 ms for these PNGs) is the bigger part either way.

## What blik takes and why
`lazy --overlap 1` (D-178):
- blik's prefetch cache already holds a shown picture's decoded copy, so lazy's RAM copy is
  one blik has anyway; `all` would add a second, GPU copy of the whole strip (397 MiB for
  65000 rows; on an integrated GPU such as the Toshiba's that is system RAM too). The cache's
  256 MB default is smaller than such a strip, but it keeps the centre entry even above the
  budget (`blik_core::prefetch`, test `evict_never_drops_center_even_when_over_budget`).
- First paint 17-20 ms instead of 55-113 (only the tiles in view are uploaded first).
- Lift for the app: the tile's copy into egui's image (the 7 ms upload-frame work) belongs
  off the window thread or one frame ahead of need; tiles need one overlap row each side,
  drawn through the UV.

## Not measured
- A window narrower than the strip (blik decodes strips at the window's width, T-085); a
  scale above 1; the Ctrl+wheel zoom above 1x (more tiles in view at once).
- VRAM directly (the texture bytes are computed); the Toshiba's integrated GPU.
- The wheel's own speed (here a fixed 40 px a frame).
