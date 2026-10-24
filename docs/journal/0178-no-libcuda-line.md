# 0178 - no "Cannot load libcuda.so.1" from blik's videos

- **Date:** 2026-10-24
- **Commits:** this commit
- **Tier:** 2
- **Tag:** v0.6.47
- **Decisions:** D-195 (the video core picks libmpv's hwdec interop); T-132 drops it later
- **GUI KB lesson:** committed in gui_lessons_learned 1d03346
  (`lessons/images-and-video.md`, 2026-10-24); nothing left for its intake
- **Done when:** blik on a video prints no libcuda line where mpv 0.41 does; `just
  video-test` checks it (part `quiet`), FAIL on 0.6.46, PASS on the fix; the rest of
  video-test still passes with vaapi decoding.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's bug.md (2026-10-20): blik printed `Cannot load libcuda.so.1` in the terminal on
an AMD box, every time with one AV1 10-bit 1080p clip. The session reproduced it on the
kit's headless rig with that clip and three CC0 clips (AV1, H.264, HEVC 4K).
- Every blik run printed the line 0.07 s after its start, before the file played.
- **Plain `mpv --terminal=no` printed the same line on every clip.** That disproved the
  session's first lead (ffmpeg's log falling back to stderr once a second mpv core was gone):
  one core is enough, and mpv's own log never sees the line.
- The real path:
  - libmpv has no on-demand loading, so `gpu-hwdec-interop=auto` loads every hwdec interop
    when the render context starts (mpv's manual, `--gpu-hwdec-interop`).
  - The CUDA interop tries to open `libcuda.so.1` through ffnvcodec's loader.
  - mpv 0.41.0's `hwdec_cuda.h` defines no `FFNV_LOG_FUNC`, so ffnvcodec-headers 13.1
    (`/usr/include/ffnvcodec/dynlink_loader.h:82`) falls back to `fprintf(stderr, ...)`.
  - mpv's master fixed it on 2026-07-05 (8e88661, "video/out/hwdec_cuda: use mp_msg for
    ffnvcodec logging"); Arch's mpv is 0.41.0-6, without it.

**The fix (D-195):** before the core starts, blik tries to open `libcuda.so.1` itself, the
same test ffnvcodec makes.
- Where that fails, blik sets `gpu-hwdec-interop=vaapi`, so the CUDA interop never loads.
- Where it works (an NVIDIA box), the default stays.
- On this box mpv decoded through vaapi before and after (`hwdec-current`).
- An mpv.conf in blik's mpv folder still overrides the pick: libmpv reads it in
  `mpv_initialize`, after blik's options (`/usr/include/mpv/client.h`; not run here).
- `--verbose` names the pick in "video core up".

## Concepts explained
- **dlopen:** the C library call that loads a shared library by name at run time; it returns
  a null handle when the library cannot be found, silently. blik keeps the handle open on
  success, because libmpv opens the same library a moment later.
- **hwdec interop:** the bridge that lets a frame decoded on the GPU (vaapi, CUDA) be drawn
  without copying it back to the CPU. blik draws through OpenGL, so the vaapi bridge is the
  one an AMD or Intel box uses.

## Key files walked
- `crates/blik/src/video.rs` - `hwdec_interop`: the dlopen test and the pick;
  `Video::new` passes it with the core's other options.
- `scripts/video-test.py` - `quiet_part`: plays one clip in blik and in mpv, and FAILs when
  blik's output carries a libcuda line; mpv's own line is shown so a reader knows whether the
  box could print it at all.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `gpu-hwdec-interop` keeps taking `vaapi`. mpv calls it a debugging option
  whose semantics may change. **Would break if:** a later mpv refuses the value; then
  `Video::new` fails loudly ("libmpv: option gpu-hwdec-interop=vaapi: ...") and videos do not
  play. video-test catches it on this box after an mpv update. **DESIGN bet:** D-195.
- **Assumed:** a box without libcuda decodes through vaapi or on the CPU. **Would break if:**
  an ARM board needs drmprime: it loses that bridge under the pick (decoding still works,
  with a copy).
- **Risk:** the pick outlives its reason. T-132 removes it once Arch's mpv carries 8e88661.

## How to verify
- `PARTS=quiet just video-test` -> `PASS  blik prints no libcuda line (D-195)`. With
  `BLIK=/usr/bin/blik` (0.6.46) the same part FAILs with `['Cannot load libcuda.so.1']`.
- `just video-test` -> 77/77 PASS (hwdec vaapi; CPU within D-187's bar on the 4K clips).

## The owner's H-80 (2026-10-24)
On the installed 0.6.47 (h80.log): version ok; blik opened the clip from bug.md with the
owner's own settings, printed 0 libcuda lines and the video played ("plays: y"); the owner:
"H-80 is fine, cuda error is gone". The headless suites on the installed package: chrome
32/32, dialog 29/29, video 77/77. 0.6.47 is tagged.

