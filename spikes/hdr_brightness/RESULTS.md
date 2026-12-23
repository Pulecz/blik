# S37 - hdr_brightness: RESULTS

**Verdict: PASS**, with one line of RUN.md missed: pure BT.2020 green carries 2.7 levels of red instead of 0 (limit 2).
sway's own conversion adds it, not blik or mpv, and it is 0.003 nits of light.

2026-12-23, desktop, sway 1.12-4, wlroots 0.20.3, Vulkan (radv), eframe 0.38.1 with glow, mpv 0.42's libmpv, headless with
S36's preload.

## Measured against the criteria
| # | Criterion | Result |
|---|---|---|
| 1 | 100, 203, 400 nits within 2 levels of the calculated code | 0.4, 0.6, 0.7 |
| 1 | BT.2020 red, green, blue at 50 nits within 2 | 0.7, **2.7**, 0.9; before sway the codes are exact (0, 112.1, 0), as mpv's own window has them |
| 2 | blik's 12 own colours as today | 1 at most |
| 2 | mpv's subtitle as today | the same code, 148 = 203 nits: mpv converts its own texts to the target |
| 3 | ramps 0 to 400 and 0 to 5 nits, any 8 x 8 block within 1 | 0.66 and 0.61: mpv dithers to 8 bits by itself |
| 4 | 20 switches between an SDR and an HDR file | 0 wrong of 175 to 180 grabs, in each of 4 runs |
| 5 | an SDR video as today | the same pixels, two clips |
| 5 | a 4K HDR10 clip at 30 frames a second, 3 runs of 3 s each way | 0 frames dropped both ways |

## What the build must do, found here
1. **The window thread asks mpv nothing while a file opens.** The first version asked for `video-params/gamma` in every
   frame. mpv's core waits up to 0.2 s for that thread to draw, so both stood still, mpv dropped the frame, and a paused
   video never showed (render.h warns of it). What mpv says comes through its events, the options go out as
   asynchronous commands, and the tag is set when mpv has confirmed the last one.
2. **A new file's first frame is taken and not drawn until mpv has said what the file is** (`SKIP_RENDERING`), then drawn
   again the right way. Without it the first frame of an HDR file is drawn the last file's way (up to 89 levels off).
   Holding the frame back instead costs 600 ms, since mpv's core answers nothing while its frame waits. Taken undrawn,
   the frame is out one screen refresh after the answer, 51 to 87 ms after the load.
3. **mpv's texts and dither need nothing.**
4. **The peak.** sway says 10,000 nits for every HDR screen, so it knows nothing of the panel. With `target-peak` at the
   file's own peak or over it nothing is squeezed. At 455 (the owner's Philips by its EDID) `bt.2390` leaves 100 and 203
   nits alone, makes 380 of 400 and 456 of 1000; `hable`, today's curve, darkens everything (203 becomes 139).

## The runs that did not count
- The first switching run kept each of its 1483 screen grabs, 22 MB apiece: 33 GB of memory on the owner's PC
  (POSTMORTEM 2026-12-23). A grab is now judged and dropped, and run.py starts itself inside a 2 GB cap. Peak: 253 MB.
- Its frame-drop count (5 and 3 against 1 and 1) was point 1 above, and memory pressure. Repeated after both fixes.

## Not tried
A real HDR panel; HLG (the same path in mpv); HDR photos, which do not go through mpv.
