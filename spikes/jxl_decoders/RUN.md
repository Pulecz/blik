# S20 - jxl_decoders: RUN

## The risk this answers
T-082 (D-158, D-159, D-129): blik opens a 12 MP JPEG XL in 289 ms on DP-1 (decode 195 ms,
jxl-oxide 0.12.6), swayimg on libjxl in 142 ms (journal 0149). Is libjxl, through jpegxl-rs
0.16 on the system libjxl 0.12, fast enough to replace jxl-oxide in blik's viewer, and at
what cost in binary size and build time? jpegxl-rs had been turned down as GPL; D-129 (blik
is GPL-3.0-or-later) removed that reason. libjxl itself is BSD-3-Clause.

## What it runs
Agent, no display, CC0 / generated data only.
1. `src/main.rs` decodes each file once per round with each decoder, alternating:
   - `jxl-oxide` (blik's code path: `render_frame(0)`, 8-bit stream);
   - `libjxl-resizable`: libjxl's resizable runner sized per picture, as swayimg does
     (RESEARCH_swayimg round 2);
   - `libjxl-threads`: libjxl's thread pool on every core.

   It prints ms per decode, the median, and the largest 8-bit RGBA difference against
   jxl-oxide.
2. Files:
   - `bench/images/public-formats/08-jxl.jxl` (12 MP from pixels);
   - `09-jxl-from-jpeg.jxl` (a JPEG transcoded losslessly);
   - the ten 17.7 MP photos of `public-camera` re-encoded with `cjxl -d 1` (VarDCT from
     pixels) into bench/scratch/s20/.
3. Timed: 7 rounds under a `marker.py plan` mark, after `marker.py` says the box is free.
4. Weight: the binary built with `oxide` only, with `libjxl` only, and with neither, all
   stripped. Build time: a clean release build of each in its own target dir.

## PASS criterion (written before the timed run)
- **PASS for libjxl:** one libjxl runner decodes the median file of each group (08, 09, the
  camera set) in <= 0.7x jxl-oxide's median time;
- **and** its pixels are within 2 levels of jxl-oxide's on every file (the same picture),
  same size.
- **Otherwise FAIL** (jxl-oxide stays).

Binary size and build time are reported for the owner's ruling, not a pass condition.
Linking libjxl adds a runtime dependency on the libjxl package (already installed for
swayimg and Qt here); jxl-oxide adds none.

## Then
RESULTS.md with the Verdict; the owner rules the D-row (adopt libjxl or not).
