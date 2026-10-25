# S24 - big_png: RUN

**Risk (T-142, D-202):** a 12000 x 18000 PNG (216 MP) takes about 1.5 GB to open today: 648 MB
of RGB from the decoder plus the 864 MB RGBA copy (journal 0183). Six grid workers meeting six
such pictures would ask for 9 GB. The question: what does the same picture cost when its rows
are streamed straight to the size that is shown, at fit and at 1:1? The approaches come from
RESEARCH_big-pictures.md (libvips's sequential PNG load, vipsdisp's temporary file).

**Criterion (written before the run, the plan of 2026-10-25):** PASS if the streamed fit and the
streamed 1:1 window each peak at 300 MB or less on the 216 MP picture, and the fit's time is
within 1.5x of today's whole decode.

**What the session runs** (from the repo root):
```
python -I ../bench_kit/tools/marker.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/big_png/Cargo.toml
python -I ../bench_kit/tools/busy.py -- sh spikes/big_png/make-picture.sh
python -I ../bench_kit/tools/busy.py -- sh spikes/big_png/run.sh bench/scratch/s24/cc0-216mp.png cc0 compare
python -I spikes/big_png/summary.py spikes/big_png/results/2026-10-25-cc0.log
```
- `make-picture.sh`: 15 CC0 camera photos (bench/images/public-camera, 4864 x 3648) joined 3
  across x 5 down and cropped to 12000 x 18000, a non-interlaced RGB PNG of 385 MB: real photo
  content at its own resolution, so it compresses like a real big photo.
- `run.sh PICTURE LABEL [compare]`: 3 runs; every mode is its own process under `/usr/bin/time`
  (wall time, peak RSS); the binary prints its own ms and VmHWM. The modes (`big-png`, head of
  src/main.rs):
  - `full`: the image crate's whole decode + `into_rgba8` (blik today);
  - `full-rgba`: png rows into one RGBA buffer (a whole decode without the RGB copy);
  - `fit`: png rows box-filtered into a buffer that fits 3440 x 1440 (DP-1);
  - `window` at 0.5 and 1.0: a 3440 x 1440 window at the middle and at the bottom, decoding
    stops after its last row;
  - `tofile`, then `fromfile` at 0.5 and 1.0: one pass to a raw RGBA file, then the windows
    read out of it with `pread` (the page cache hot, as right after an open);
  - `fitfile`: one pass that makes the fit buffer and the raw file together;
  - `vips thumbnail` to the same box, the reference (libvips 8.18.7).
  `compare` keeps the fit result and vips's thumbnail and prints their mean absolute difference.
- The owner's PNG (the one that failed before D-202) ran the same way with the label `owner` and
  no `compare`: the script prints only its size and numbers, and deletes everything it derived.

Nothing here takes the display. Results: RESULTS.md.
