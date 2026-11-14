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
