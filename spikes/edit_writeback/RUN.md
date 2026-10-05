# S8 edit_writeback spike - RUN

## The risk this answers
v0.6 slice A writes rotate/flip BACK TO THE USER'S FILES. Before any app code: can
turbojpeg's lossless transform carry blik's promise (no pixel loss, EXIF kept sane, fast
enough), what happens on JPEGs whose dimensions are not MCU-aligned, and does the atomic
tmp+rename + mtime-restore write path work? DESIGN O-6; ROADMAP v0.6; owner rulings
2026-09-16 (rotate/flip slice, in-place atomic, JPEG+PNG only, `[edit] rotate_keeps_mtime`).

## Commands
```
cd spikes/edit_writeback
cargo run --release
```
Prints one PASS/FAIL line per check and a final VERDICT line; exit 1 on any FAIL.

Fixtures are synthesized on every run under `bench/scratch/edit-writeback/` (gitignored):
gradient JPEGs (24MP 6000x4000 4:2:0 MCU-aligned; 4001x3001 unaligned; 1600x1200 with a
hand-built EXIF APP1 Orientation=6) and a 4K PNG. No real image folders are read or written.

## Pass/fail budget (set before running)
- R1: worst lossless op on the 24MP JPEG < 300 ms; rot90 then rot270 = pixel-identical.
- R2: transform copies EXIF; in-place APP1/TIFF byte patch resets Orientation to 1
  (kamadak-exif re-reads it).
- R3: EXIF orientation x view rotation composes into one physical op whose decoded pixels
  match the on-screen reference (tolerance 4 counts - see RESULTS on IDCT rounding).
- R4: 4K PNG decode + rotate + encode < 1 s; roundtrip pixel-identical.
- R5: mtime restored exactly over a tmp+rename overwrite.
