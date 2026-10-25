# 0186 - huge pictures on limited RAM: six viewers read, a PNG streamed row by row (S24)

- **Date:** 2026-10-25
- **Commits:** 84cbc31 docs(survey): big pictures on limited RAM; 0be6c6b spike: S24 PASS;
  (this) docs: T-142 done
- **Tier:** 3 (spike S24)
- **Decisions:** none yet: DESIGN 19.1 carries the proposal, the owner rules it (D-202, D-203
  stand)
- **Done when:** a research note and a spike verdict with peak RSS for a 216 MP PNG at fit and
  at 1:1, against today's (T-142, the owner 2026-10-25: "figure out loading such big image with
  limited RAM")

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Opening the owner's 12000 x 18000 PNG takes about 1.4 GB, though the screen shows at most 3440
x 1440 pixels of it. The grid is worse: a cell of any picture that is not a JPEG decodes the
whole picture and then shrinks it (`thumbs.rs` `decode_bytes_thumb`), and six grid workers run
at once. T-142 asked how other viewers handle this, and what blik would gain by decoding less.

**The viewers (RESEARCH_big-pictures.md).** swayimg, qView, nomacs and Loupe all decode the
whole picture; what differs is the limit. nomacs has the same shape as blik's D-202 + D-203 (2
GB by default, at most half the RAM, a setting). Loupe runs its decoder in a sandbox limited to
80 % of the free memory. Only libvips decodes less: a PNG that is not interlaced is read top to
bottom one row at a time, and `vips thumbnail` shrinks it while it reads. vipsdisp, libvips's
own viewer, goes one step further: it writes the decoded picture once to an uncompressed
temporary file and draws whatever part is on screen from that file.

**The spike (S24, spikes/big_png).** The same two ideas written against png 0.18, the crate
blik already uses, and measured on two 216 MP PNGs: a mosaic of CC0 camera photos (385 MB on
disk) and the owner's picture (19 MB; numbers only). Medians of 3:
- today's whole decode: 1.0-1.3 s, 1444 MiB;
- rows straight into a screen-size picture: 1.2-1.7 s (1.19-1.35x), 8-10 MiB;
- one 3440 x 1440 window at full size: 21 MiB, 0.5-0.6 s in the middle, 0.9-1.2 s at the bottom
  (every row above it must be decoded and thrown away);
- one pass that makes the screen-size picture and the temporary file together: 1.3-1.6 s, 8-9
  MiB, 823 MiB on disk; after it, any full-size window comes out of the file in 2 ms.
- rows into one RGBA buffer, no RGB copy: 827 MiB at 1.11-1.14x, a smaller step with no new
  behaviour.
The bars written before the run (300 MB, 1.5x) hold: PASS.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Streaming rows.** A PNG stores its pixels compressed as one long stream, top row first.
  `png::Reader::next_row` hands out one decoded row at a time and reuses its buffer, so the
  program holds one row, not the picture. The spike adds each row's pixels into running sums
  for the output row they fall in (a box filter) and writes the output row when the input
  moves past it.
- **Interlaced PNG (Adam7).** An interlaced PNG stores seven coarse-to-fine passes, so its rows
  do not arrive top to bottom. It cannot be streamed this way; libvips decodes those whole too.
- **Peak RSS (VmHWM).** The most physical memory the process ever held, from
  `/proc/self/status`; `/usr/bin/time` reports the same number from outside.
- **Page cache.** A file just written stays in RAM that the kernel lends out and can take back.
  The 2 ms window reads came from there; reading a cold file from the disk would be slower (not
  measured).

## Key files walked
- `spikes/big_png/src/main.rs` - every mode; `fit` is the box filter, `window` stops decoding
  after its last row.
- `spikes/big_png/run.sh`, `make-picture.sh`, `summary.py` - the runs and the test picture.
- `crates/blik-core/src/thumbs.rs` - `decode_bytes_thumb`: the grid's whole decode for every
  format but JPEG (read, not changed).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a non-interlaced PNG is the case that matters. **Would break if:** big pictures
  arrive as interlaced PNG, TIFF or huge WebP / JPEG XL; JPEG already shrinks while it decodes
  (`jpeg_thumb`). **DESIGN bet:** none yet (19.1's proposal).
- **Assumed:** a box filter is good enough for the grid and the fit view. **Would break if:**
  fine patterns alias; against vips's Lanczos thumbnail the mean difference was 1.27 of 255.
- **Assumed:** the time is the decode's, not the filter's. **Would break if:** a slower CPU
  makes the per-pixel sums dominate; on desktop the bottom window (no filter) took 89-91 % of
  the whole decode.

## How to verify
- `python -I spikes/big_png/summary.py spikes/big_png/results/2026-10-25-cc0.log` prints the
  medians above; RUN.md lists the commands that made them.
