# S24 - big_png: RESULTS

**Verdict: PASS (2026-10-25)** for a non-interlaced PNG streamed row by row: the 216 MP picture
fits a 3440 x 1440 screen at a peak of 10 MiB (today 1444 MiB) in 1.35x today's time, and a
3440 x 1440 window at 1:1 peaks at 21 MiB (bars: 300 MB, 1.5x). The owner's PNG: 8 MiB, 1.19x.
Interlaced PNGs cannot stream (Adam7 rows do not come top to bottom) and were not measured.

## Where and how
- 2026-10-25 ~15:00, desktop (Ryzen 9 9950X3D, 32 threads, 94 GB, NVMe), the box free
  (`marker.py`: free), every run under `busy.py`. png 0.18.1, image 0.25.10, release build.
- 3 runs per mode, one process each; medians below. Raw logs: `results/2026-10-25-cc0.log`,
  `results/2026-10-25-owner.log`; table by `summary.py`. The CC0 picture ran twice (before and
  after `fitfile` was added); the table is the second round, which ran 2-5 % slower throughout
  (`fit` 1647 ms in the first).

## Numbers (ms from the open to the result; peak RSS of the process in MiB)
| mode | CC0 mosaic: ms | MiB | owner's PNG: ms | MiB |
|---|---|---|---|---|
| `full` (blik today) | 1289 | 1444 | 1003 | 1444 |
| `full-rgba` (rows into one RGBA buffer) | 1433 | 827 | 1148 | 827 |
| `fit` to 960 x 1440 | 1738 (1.35x) | 10 | 1193 (1.19x) | 8 |
| `window` 3440 x 1440, middle (9720 of 18000 rows) | 639 | 21 | 516 | 21 |
| `window` 3440 x 1440, bottom (all rows) | 1171 | 21 | 895 | 21 |
| `tofile` (raw RGBA, 823 MiB on disk) | 1516 | 4 | 1206 | 3 |
| `fromfile` window, middle / bottom | 2 / 2 | 21 | 2 / 2 | 21 |
| `fitfile` (fit + raw file in one pass) | 1563 | 9 | 1270 | 8 |
| `vips thumbnail` (reference) | 1890 | 392 | 1690 | 405 |

- The pictures: the CC0 mosaic is 12000 x 18000 RGB, 385 MB as PNG; the owner's is 12000 x
  18000, 19 MB as PNG (it compresses 20x better, so it decodes faster). Neither is interlaced.
- Spread: within 2 % across a mode's 3 runs, except `vips thumbnail`'s memory (365-448 MiB).
- The fit is the right picture: against vips's thumbnail of the CC0 mosaic (Lanczos where the
  spike's is a box filter), a mean absolute difference of 1.27 of 255.
- Decoding the rows is most of every mode's time: the bottom window, which only copies 1440 of
  18000 rows, takes 89-91 % of `full`. Today's whole decode spends its extra
  memory, not extra time.

## Decision (the owner's to rule; DESIGN 19.1 carries the proposal)
- Streaming to the shown size works and is cheap in time: a fit or a grid cell of a 216 MP PNG
  needs about 10 MiB instead of 1.4 GB, 1.2-1.35x the time.
- 1:1 beyond the fit needs either a re-decode per window (0.5 s at the middle, 0.9-1.2 s at the
  bottom, every time the view moves to rows not kept) or a raw file written in the same pass
  (vipsdisp's way: 1.3-1.6 s once, 823 MiB of disk for 216 MP, then 2 ms per window).
- `full-rgba` shows a smaller step too: decoding the PNG's rows straight into RGBA drops today's
  peak from 1444 to 827 MiB at 1.11-1.14x the time, with no new behaviour.

## Gotchas found
- png 0.18's `Transformations::normalize_to_color8()` gives 8-bit rows of 1-4 samples for every
  colour type (palette and low bit depths expanded, 16-bit stripped); the spike's `rgba()` maps
  those to RGBA.
- `next_row` on an Adam7 PNG returns the passes' rows in pass order; the spike refuses interlaced
  files rather than mis-filter them. libvips does the same (`VIPS_FOREIGN_PARTIAL`: whole decode).
- /tmp on this box is tmpfs (RAM): a raw file there would cost RAM again. The spike wrote it to
  bench/scratch on the NVMe disk; an app would use `$XDG_CACHE_HOME`.
- The raw file was read right after it was written, from the page cache; a cold read from disk
  would be slower (not measured). The page cache holds RAM too, but the kernel can drop it.
- `vips thumbnail` peaked at about 400 MiB: its thread pool and buffers, not the picture.

## Follow-ups folded elsewhere
- DESIGN 19.1: the S24 verdict and the proposal (the owner rules any T-nnn).
- RESEARCH_big-pictures.md: approaches 2-4 measured here.
- TASKS T-142 done (journal 0186).
