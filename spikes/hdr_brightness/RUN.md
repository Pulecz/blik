# S37 - hdr_brightness: RUN

## The risk this answers
T-526: an HDR video (HDR10, HLG) is tone-mapped to SDR in blik's window, on an HDR screen too. S36 showed that blik can
tag its window for the compositor. Before app code:
- Does libmpv's OpenGL renderer (`gl_video`) write PQ in BT.2020 into the texture blik shows, with the light the file
  asks for, and does sway pass it on unchanged?
- The whole window is then PQ. blik's own colours and mpv's subtitles must keep their brightness: white at PQ's end
  would be 10,000 nits, as bright as the panel can go.
- eframe's window has 8 bits per channel and PQ spreads them over 10,000 nits. Does a smooth ramp stay smooth?
- mpv takes its options at its own time. Does the first PQ frame go out together with the tag?
- What peak is mpv to be told? Does the compositor say how bright the screen gets?

## What it runs
`python -I spikes/hdr_brightness/run.py` (agent; about a minute; a headless sway of its own with Vulkan, S36's preload
says that its screen takes HDR; no display of the owner's), into `bench/scratch/hdr_brightness/`:
1. `blik-hdr-spike`, an eframe 0.38.1 window with glow: 12 of blik's own colours at the top, below them libmpv's
   texture. It reads its mode from stdin: `sdr` (today: `tone-mapping=hable`, no tag) or `hdr` (the window tagged BT.2020
   and PQ; mpv `target-trc=pq`, `target-prim=bt.2020`, `target-peak`).
2. A made HDR10 clip, lossless: patches of known light and a ramp from 0 to 400 nits. A subtitle in white.
3. An SDR clip, and S22's 4K HDR10 clip and HLG clip for the cost.

## PASS criterion (written before the run)
In `hdr`, on the HDR screen (its values are PQ codes, read with grim):
1. patches of 100, 203 and 400 nits, and BT.2020's red, green and blue at 50 nits or less, reach the screen within 2
   levels (of 255) of the calculated code;
2. blik's 12 own colours and the white of mpv's subtitle are within 2 levels of what `sdr` shows;
3. the ramp has no steps: the mean of any 8 x 8 block is within 1 level of the exact value;
4. 20 switches between an SDR and an HDR file show no frame in wrong colours: every grab is one of the two right
   pictures, or black between two files as today;
5. an SDR video has the same pixels in both modes (blik switches by the file), and the 4K HDR10 clip drops no more frames
   in `hdr` than in `sdr`.

FAIL: T-526's row names the cause and nothing is built.

Needs the PC free: no; nothing here is a benchmark, the drops are compared side by side in one sitting.

Results: RESULTS.md.

## Building it
S36's preload and its copy of sway first (spikes/wide_colour/RUN.md, "Building it"), then `cargo build --release` here.
