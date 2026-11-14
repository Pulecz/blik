# S34 - vaapi_black: RESULTS

Verdict: FAIL

**Date:** 2026-11-14. **Box:** desktop (RX 9070 XT, radeonsi gfx1201, Mesa's VA driver
`radeonsi_drv_video.so`, libva 1.24.0; kernel 7.2.14-arch1-1; mpv 0.41.0). The headless rig is
bench_kit's private sway, the same rig where `blackheal` blacks a core in every run on 0.6.97.
Raw output: `bench/scratch/s34/full-auto-safe/` (out.txt, steps.txt, one libmpv log per core).

**Answer:** blik's open / close order alone does not black a core. Replayed outside blik with
blik's cell options and close order, every core drew a lit picture.

## Arm A, `full` (one run, 18 s)
- Steps: 14 that change a core, from blackheal-blik.log (0.6.98's installed-test run): 27 opens,
  21 closes, 7 size changes. The space step closes six cores and opens one at 2517 x 1416. The
  Backspace step closes it and opens six.
- Result: 27 of 27 cores lit at 1 s, all three framebuffer rows 1.00. That includes the two
  positions that go black in blik: step 12's core 21 (page 2's one video after space) and step 13's
  core 22 (page 1's first video after Backspace).
- Every core decoded on `vaapi`, its VA display opened from the Wayland display (each core's log:
  "Trying to open a wayland VA display", `radeonsi_drv_video.so`).
- The decoder read gave nothing on vaapi. `screenshot-raw video` falls back to a software
  screenshot, and libswscale refuses the `vaapi` image format ("Input image format vaapi not
  supported by libswscale"). A decoder read needs vaapi-copy.

## Arms B, C, D
Not run. By the criterion, they only narrow a black that A reproduces.

## What blik does that this program does not (T-286's next bisect step)
From the same blik log and blik's source, around the Backspace step:
1. The window's own picture: blik shows a1.jpg in the same frame (`showing ... a1.jpg 4864x3648
   texture 1888x1416`), a JPEG decode and a texture upload.
2. libmpv is opened by `dlopen` at the first video (D-214, video.rs `load`), not linked at start.
3. Each core's calls go through blik's calls thread and property observers. The file comes in by
   `load_list` ("tile list of 1 loaded"), not `loadfile` on the window thread.
4. blik's close waits for `vo-configured` to clear, taking queued frames with
   `MPV_RENDER_PARAM_SKIP_RENDERING`. This program draws them for 50 ms.
5. blik's window: its own NativeOptions and egui chrome (status plate, stills of the cells).

The fastest bisect runs from blik's side: blik blacks a core in every run, so an experiment build
that turns one of these off at a time places the cause. Each such build runs `blackheal` once on
0.6.97's code path, with the heal off.

## Numbers lifted
- 27 cores opened and closed in 18 s in one process with no black and no failed render.
- `screenshot-raw video` cannot read a vaapi frame on libmpv 0.41's render API.

## Arms E and F, the upload (T-287, 2026-11-14)
Boxes, testpc first through the fleet (the owner's order), then desktop:
- testpc: RX 6700 XT, radeonsi navi22, Mesa 26.2.6, kernel 7.2.15-arch1-1;
- desktop: RX 9070 XT, radeonsi gfx1201, Mesa 26.2.7, kernel 7.2.14-arch1-1;
- both: libva 1.24.0, `radeonsi_drv_video.so`, the cores on `vaapi`.

The order: blik's `blackheal` route as 0.6.100 logs it on testpc's rig (`PARTS=blackheal`, fetched
back, used on both boxes): 16 steps, 33 cores opened. Each step that opens cores got the upload,
13 of 16 steps.

| arm | testpc | desktop |
|---|---|---|
| A (no upload, control) | 0 of 33 black | 0 of 33 black |
| E `--upload 1888x1416`, the open frame only (13 uploads) | 0 of 33, twice | 0 of 33, twice |
| F30, the open frame and 29 after (390 uploads) | 0 of 33 | 0 of 33 |
| F120, about 2 s of frames (1560 uploads) | 0 of 33 | not run: the box busy twice (load 5.6 and 8.6, `fossilize_replay` and the owner's browser over the rig's bar) |

**Answer:** an upload of the picture's size through egui's path, in the frames where new cores
start, does not black a core outside blik, on either box. E1-E4 did not run (the criterion: only
after a black). So the upload alone is not the cause; something blik does with it, or around it, is.

**What blik does that arms E and F do not** (the next step, from blik's side, T-290):
1. blik decodes the picture first: a 4864x3648 JPEG, about 71 MB of RGBA, then a downscale to
   1888x1416, on a worker, while the cores start. Memory traffic, not GL.
2. blik's cores take their files through its calls thread (`load_list`) and observe properties;
   this program calls `loadfile` on the window thread.
3. blik's collage draws each cell's still picture until its core draws (T-277), and its own chrome
   (the status plate); this program draws only the cores' textures.
Since blik blacks a core in every run with the heal and D-317 off (journal 0336), the bisect goes
on in blik's experiment build: the same upload kept, one switch at a time around it (a GL state
reset after egui's paint, a `glFinish` after the upload, a smaller upload, the decode kept but the
upload skipped, the stills off).

## Numbers lifted (arms E and F)
- 5 runs on testpc, 4 on desktop, 33 cores each, 297 core opens, none black: an upload of 1888x1416
  in up to 120 frames after a step's opens leaves libmpv's VA-API cores lit on radeonsi.
