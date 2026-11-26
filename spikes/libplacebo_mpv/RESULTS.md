# S32b - libplacebo_mpv: RESULTS

**Verdict: FAIL** (2026-11-26, this PC's headless rig, RX 9070 XT, radeonsi). Copying mpv 0.42 gpu-next's
own render parameters changes neither frame's gap:
- **SDR:** within **3** levels of mpv gpu-next's, not 2 (as S32);
- **HDR:** 30-58 levels off on average, the same numbers as S32's libplacebo defaults to 0.1 of a level.

So mpv's render parameters are not where either gap sits. Ruled out for HDR as well: the frame's HDR
description (identical on both sides) and peak detection alone. The HDR gap is not placed.

## Environment
- Ryzen 9 9950X3D, RX 9070 XT (radeonsi, Mesa 26.3.1), libplacebo 7.387.0, ffmpeg 9.1, mpv 0.42.0,
  eframe 0.37.0 (glow, GL 4.6 core, GLSL 460).
- bench_kit's private headless sway; load announced (a release build of 18 s on all cores, then about
  1 min of one core for the runs).

## Measurements against the criteria (two runs, identical to the digit)

| Clause | Bar | Measured | |
|---|---|---|---|
| 1 sdr against mpv gpu-next, mpv's defaults on both sides | max <= 2 per channel | max **3** in R, G and B; mean R 0.014, G 0.433, B 0.010; p99.9 2 / 2 / 1; over 2: R 1.1e-4, G 1.8e-4, B 4.2e-5 | **FAIL** |
| 2 hdr against mpv gpu-next, mpv's defaults on both sides | max <= 2 per channel | max 144 / 117 / 97; mean **57.8 / 39.2 / 30.4**; p99.9 87 / 65 / 66; over 2: 83 / 83 / 67 % of the samples | **FAIL** |

For comparison, S32 (libplacebo's defaults on the spike's side, bilinear scalers and no dither on both
sides): SDR max 3, G mean 0.497; HDR mean 57.9 / 39.3 / 30.3. mpv's scalers (lanczos, hermite) and its dither
moved SDR's G mean by 0.06 and HDR by 0.1.

## Placing the HDR gap (each run once)
- **The frame's description.** libplacebo's `pl_map_avframe_ex` and mpv's `video-params` agree: min_luma
  0.0001, max_luma 1000, max_cll 1000, max_fall 400, BT.2020 primaries, white 0.3127 / 0.3290, PQ. Not the
  cause.
- **Peak detection off on both sides** (mpv `--hdr-compute-peak=no`, the spike without peak params): still
  off (mean 17.3 / 67.7 / 59.1, max 151 / 162 / 128). Not the cause alone.
- **The direction, from the mean levels of the frame (R, G, B):**
  - mpv: 119.7 / 106.9 / 97.1 with its peak detection, 124.3 / 130.5 / 125.6 without;
  - the spike: 121.3 / 129.9 / 119.2 with peak detection, 137.8 / 196.4 / 179.3 without.
  - So the spike with peak detection is near mpv without it. Without it the spike is far brighter in G and
    B than mpv. With the same parameters and the same metadata, the tone and gamut mapping runs
    differently in the two libplacebo instances.
- **Candidates left, none tried:**
  - the GL context the instance runs on: eframe's against mpv's own, and libplacebo picks compute and
    3D LUT paths from the context's capabilities;
  - the renderer's history: mpv's renderer drew the frame to its window before the screenshot, while the
    spike's draws it once into a flushed cache;
  - a step of mpv's `map_frame` (vo_gpu_next.c:1000) not copied here.
  - mpv 0.42 prints no gpu-next shader source (S32), so the two pipelines cannot be set side by side
    from logs.

## Decision
- A libplacebo path in blik does not match the owner's mpv by copying mpv's parameters. SDR stays 3 levels
  off in dark G, HDR 30-58.
- DESIGN 32's build waits on placing the HDR gap (T-405, the owner's call) or on a ruling that a
  difference to mpv is acceptable for the clip compare. The compare compares clips with each other, and
  S32's pair arm showed two decoders within 1 level.
- The spike stays as the tool for T-405: `S32B_NO_PEAK=1` turns the spike's peak detection off, and
  `S32_MPV_EXTRA` passes options to mpv.
