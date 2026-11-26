# S33 - clip_clock: RESULTS

**Verdict: PASS** (2026-11-26, this PC's headless rig, RX 9070 XT, radeonsi), on the **derive** arm:
- six 4K24 HEVC clips on one clock showed the clock's frame on all six screens' pixels in 60 of 60
  checks;
- a step back inside the ring took 5.0 ms against 5.0 ms forward (1.0x);
- every play segment dropped 0 frames: the start, the resume after steps, the resume after a seek, the
  loop's wrap.

The arm was added after run 1. The first design (plain) **FAILed** clause 3 at the resume after a seek
and at the loop. libav's vaapi-to-dmabuf map waits for the surface's decode, and in the plain design that
wait ran on the window thread. Mapping each frame on its decoder's thread holds every clause. That is the
pattern DESIGN 32 piece 4 takes.

## Environment
- Ryzen 9 9950X3D, RX 9070 XT (renderD128, Mesa 26.3.1), libplacebo 7.387.0, ffmpeg 9.1, eframe 0.37.0
  (glow, GL 4.6).
- bench_kit's private headless sway at 3440x1440 and 175 Hz; the window 3440x1416, six screens of
  1147x645.
- One clip made here on the GPU's encoder: testsrc2 4K24 with S29's frame-number bars, HEVC 8-bit, a
  keyframe every 48 frames (2 s). Six decoders of one file.

## Runs (one each; the arm was added after run 1 placed the drops)

| Run | Screens | start | resume after steps | resume after a seek | across the loop | pixels |
|---|---|---|---|---|---|---|
| 1 plain | 267x150 (sized before sway tiled the window: a spike defect) | 2 dropped | 1 | 29 | 15 | 54 / 54 |
| 2 plain | 1147x645 | 0 | 0 | **18** (draws median 56.4 ms, max 135.1) | **8** (max 130.2) | 57 / 57 |
| 3 derive | 1147x645 | 0 | 0 | **0** (draws median 0.7 ms, max 1.1) | **0** (max 1.2) | 60 / 60 |

- Barrier waits (a paint where a frame was due and some clip lacked it): 0 in every segment of every run.
  The drops were late paints, not missing frames.
- Steps (runs 2 and 3): forward 15, median 5.0 ms, max 5.0; back in the ring 18, median 5.0 ms, max
  5.0. A step is one paint at 175-200 Hz, both ways.
- The step back past the ring (2 per run) is an exact seek of all six. It took 1818-2169 ms: decoder 0
  dropped 46-47 frames from the 2 s keyframe before its target, about 24 frames a second while all six
  decode. A seek to a keyframe took 0.4-0.7 ms in the decoder and 971-1023 ms to the screen. The seek to
  1 s before the end dropped 24 frames in about 940 ms.
- CPU: 0.09-0.10 cores on average for the whole run (six 4K decodes on the GPU, six libplacebo renders
  per frame).
- No CPU copy: 3312 of 3312 planes were dmabufs (run 3).

## Against the criteria (run 3)
1. Every op and every sampled frame shows the clock's frame on all six screens: 60 / 60. **PASS**
2. The step back in the ring within 1.25x of the step forward: 5.0 / 5.0 ms = 1.0x. **PASS**
3. 0 drops in every play segment after the first: 0, 0, 0 (the start 0 too). **PASS**

Run 2, the design as RUN.md first described it: clause 3 FAIL (18 and 8).

## Decision
- DESIGN 32 piece 4 holds: one clock on the window thread, a barrier that changes every screen in one
  paint, and a ring of drawn frames per clip.
- The decoder thread maps each vaapi frame to its DRM PRIME dmabuf (`av_hwframe_map` with
  `AV_HWFRAME_MAP_READ | AV_HWFRAME_MAP_DIRECT`), which waits for the frame's decode there. The window
  thread only imports and draws.
- A step back past the ring is the slow path: about 2 s at six 4K decoders with a 2 s GOP. The ring's
  length (40 here) sets how far back a step stays instant. vivictpp keeps 50.

## Gotchas
- libav's map from vaapi to DRM PRIME syncs the surface. `avcodec_receive_frame` hands out a vaapi frame
  whose decode can still be running, so whoever maps it first waits.
- eframe's first paints come at 800x600, before sway tiles the window. A spike that sizes its textures at
  the first paint gets 267x150 screens. Wait for the tiled size.
- Six vaapi decoders of 4K HEVC share the GPU's decoder: about 24 frames a second each while all six
  decode flat out. That is enough for 4K24 but would not be for 6 x 4K60 (360 frames a second).

## Follow-ups folded elsewhere
- DESIGN 32: S33's line with the verdict and the decoder-thread map.
- TASKS: T-263 done -> 0419.
- spikes/README.md: the S33 row.
