# S13 - srgb: RUN

## The risk this answers
T-041 (D-065, batch use 17) converts a picture's embedded ICC profile to sRGB, so a wide-gamut
photo (Adobe RGB, Display P3) stops looking dull in a viewer that ignores profiles, and on the
web. blik has no colour management yet. Before app code:
- **Accuracy:** does moxcms (pure Rust, already compiled into blik through image 0.25.10)
  match lcms2, the reference colour engine that ImageMagick, GIMP and Krita use?
- **Speed:** is it fast enough for a batch command?
- **Refusals:** which profiles does it refuse, and does it say so?

## What it runs
`sh spikes/srgb/run.sh` (agent, no display, synthetic data only), into `bench/scratch/srgb/`
(gitignored):
1. `gen` writes the test pictures as PNG with the profile embedded, and `srgb.icc`.
   - **Accuracy pictures:** 4096 x 4096 RGB, holding every 8-bit colour exactly once, tagged
     with each profile:
     - `a98`: Adobe RGB, ghostscript's a98.icc;
     - `p3`: Display P3, written by moxcms;
     - `large-v2`: Elle Stone's LargeRGB, a ProPhoto-like D50 gamut, ICC v2;
     - `clay-v4`: ClayRGB, Adobe RGB primaries with the sRGB curve, ICC v4;
     - `pq`: ITU-R BT.2100 PQ, HDR.
   - **Grey:** a grey ramp tagged with a gamma 2.2 grey profile.
   - **Timing picture:** a smooth 6000 x 4000, 16 bits per channel, in Adobe RGB.
2. `run` converts each picture with moxcms to sRGB, relative colorimetric, on 32 threads (row
   bands) and on 1 thread. It times both and writes `mox-*.png` with no profile.
3. The reference is ImageMagick 7.1.2 with its lcms delegate (lcms2 2.19.1):
   `magick in-X.png -intent relative -profile srgb.icc -strip ref-X.png`. One value was also
   checked with lcms2's own `transicc -t1`.
4. `cmp` reports the max and mean channel difference against the reference, and the share of
   samples off by more than 1 and more than 2.

`S13_FLOAT=1 sh spikes/srgb/run.sh` runs moxcms in floating point. Its default is fixed point,
Q2.13.

## PASS criterion (written before the run)
- On matrix-shaper RGB profiles, moxcms is within 1 (8-bit) of lcms2.
- It converts a 24 MP picture in under 0.5 s.
- A profile it cannot handle is refused with an error, not converted wrongly.
