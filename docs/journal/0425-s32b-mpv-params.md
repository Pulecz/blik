# 0425 - S32b: mpv's own render parameters in libplacebo, FAIL (T-398)

- **Date:** 2026-11-26
- **Commits:** the `spike: S32b ...` commit
- **Tier:** 3 (spike)
- **Decisions:** D-378 (S32 / S33 before the release), D-306
- **Done when:** RESULTS.md's verdict: PASS when the SDR frame is within 2 levels of mpv gpu-next's on every
  pixel and the HDR frame within 2 levels with mpv's defaults copied

> Plain English for an owner who does not read Rust fluently.

## What + why
S32 (journal 0418) showed that blik could play videos through libplacebo, gpu-next's own drawing library,
instead of libmpv's older renderer. One gap was left: the frames did not match standalone mpv exactly.
SDR was 3 levels off at worst and HDR 30-58 levels off on average. S32 had set libplacebo's options by
hand. S32b copies mpv's own option code (mpv 0.42's `update_render_options` and the screenshot path)
line by line, to see whether the gap was in the options.

## What it found
- **No.** Both gaps stay where they were: SDR at most 3 levels, HDR 30-58 on average, the same to 0.1
  of a level. The options are not the cause.
- **Also ruled out for HDR:**
  - the video's HDR description (both sides read the same metadata);
  - peak detection alone: with it off on both sides, they still differ.
- **What is left:** with the same settings and the same input, the HDR tone and gamut mapping comes out
  different in the two programs. The likely places are the OpenGL context libplacebo runs in (eframe's
  against mpv's own), the renderer's history, or a step in mpv's frame mapping not yet copied. RESULTS.md
  lists them; none was tried.

## What it means
DESIGN 32's own player for the clip compare cannot claim "looks exactly like mpv" yet. Two ways on, both
the owner's:
- place the HDR gap first (T-405, a further spike, its size unknown);
- or rule that the clip compare needs clips to match **each other** (S32: two decoders within 1 level),
  not mpv.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** mpv 0.42.0's source read from the tag is the source of the installed mpv 0.42.0-3.
  **Would break if:** Arch's package carries patches to vo_gpu_next.c.
- **Assumed:** mpv's unscaled `screenshot-to-file video` draws what its window shows, at native size.
  **Would break if:** the screenshot path differs from the window path in a way that matters. Then the
  reference itself is off.
