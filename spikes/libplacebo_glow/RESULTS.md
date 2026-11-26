# S32 - libplacebo_glow: RESULTS

**Verdict: FAIL** (2026-11-26, this PC's headless rig, RX 9070 XT, radeonsi). Three of the four clauses PASS. The
SDR frame comes within **3** levels of mpv gpu-next's, not 2:
- 5.8e-5 of the samples are 3 levels off;
- G sits 0.5 of a level low on average, in dark G;
- the decode and dmabuf path is bit-exact (mpv's software decode gives the same image as its vaapi one),
  so the gap is a render parameter. Five candidates are ruled out; the gap is not placed.

## Environment
- Ryzen 9 9950X3D, RX 9070 XT (renderD128, vaapi's default device; radeonsi, Mesa 26.3.1),
  libplacebo 7.387.0, ffmpeg 9.1, mpv 0.42.0, eframe 0.37.0 (glow, GL 4.6 core, GLSL 460).
- bench_kit's private headless sway, its output copying the owner's mode (3440x1440 at 175 Hz); the
  window is 3440x1416.
- Run on this PC, with the load announced (about 1.5 min of one core), while testpc ran the release's
  video suite.

## Measurements against the criteria

| Clause | Bar | Measured | |
|---|---|---|---|
| 1 no CPU copy | every frame vaapi, every plane a dmabuf | sdr 1/1 (2 of 2 planes), hdr 1/1 (2/2), pair 152/152 (304/304), play 1201/1201 (2402/2402) | PASS |
| 2 play, 4K60 SDR 20 s | 0 drops, CPU <= 1.25x the tile's | 1201 shown, 0 dropped, 0 late (worst 7.2 ms); 0.044 cores against blik's libmpv tile 0.061 = **0.72x** | PASS |
| 3 sdr against mpv gpu-next | every pixel within 2 levels | max **3** in R, G and B; over 2: R 5.8e-5, G 4.5e-5, B 1.8e-5 of the samples; mean R 0.012, G 0.497, B 0.009; p99.9 1 / 2 / 1 | **FAIL** |
| 4 pair, two decoders of the HDR clip | within 1 level | max 1, mean 0.11 / 0.17 / 0.16 (S29b's two libmpv cores: up to 47) | PASS |
| hdr against mpv gpu-next | written down, no bar | mean R 57.9, G 39.3, B 30.3 levels; max 144; 83 % of the samples over 2 | (recorded) |

More numbers:
- The render call (`pl_map_avframe_ex` + `pl_render_image` + unmap, CPU side) takes p50 0.15 ms and
  p99 0.46 ms per frame in `play`, into a 2517x1416 texture. A native 4K render takes 4.7-5.5 ms for
  one SDR frame alone and 30.5 ms for one HDR frame with a fresh peak detection.
- Paints run at a median 5.01 ms. Each frame is drawn once, at its due time.
- blik's tile (0.6.130's package, `aid no`): `frame-drop-count` 21, `decoder-frame-drop-count` 0,
  `vo-delayed-frame-count` 0, hwdec vaapi. **The libmpv tile drops 21 frames** of the 4K60 clip in 18 s
  on this rig, while the spike drops none.

## Placing the SDR gap (each run once; the outputs agree to the digit where the setting changes nothing)
- mpv decoding in software (`--hwdec=no`): the same numbers, so the vaapi decode and both dmabuf imports
  are bit-exact.
- mpv with `--gamut-mapping-mode=clip --tone-mapping=clip`: the same, so it is not tone or gamut mapping.
- Shader scalers in the spike (`disable_builtin_scalers`): R and B move a little (means 0.010 / 0.006),
  G's 0.497 stays.
- The source's black point: given as 0.2 nits (the inferred 1000:1), the same numbers; at infinite
  contrast (1e-6), worse (G mean 6.6). The 1000:1 inference holds on both sides.
- Chroma location LEFT, as mpv guesses (`CL=mpeg2/4/h264`): the same, so libplacebo already takes the
  untagged frame as left.
- Where it sits: G is 1-2 levels low on 2.7 M of 8.3 M pixels, mostly where G is under 32. The over-2
  samples are channels under about 30 beside a clipped one (for example (255, 28, 6) against
  (255, 29, 9)), most of them in the frame's top two rows.
- Not placed: mpv 0.42 prints no shader source for gpu-next at trace with `--gpu-shader-cache=no`, so its
  pipeline could not be set beside the spike's (pass_read_image, decode_color, BT.1886 linearize, sRGB
  delinearize, encode).

## Decision
- Libplacebo on eframe's glow context works as DESIGN 32 pieces 2 and 3 assume:
  - eframe's own EGL display and context;
  - vaapi frames imported as dmabufs with no copy;
  - 0 drops at 4K60;
  - 0.72x the CPU of blik's libmpv tile, which drops 21 frames on the same rig;
  - two decoders of one HDR source within 1 level.
- The FAIL is the colour match. The build path would match standalone mpv only after mpv's own render
  parameters are copied exactly (vo_gpu_next.c `update_options` and `update_render_options`). HDR
  shows it plainly: libplacebo's defaults against mpv's defaults differ by 30-58 levels on average.
- S33 (T-263) does not depend on the colour clause: it measures the clock and the ring.
- The follow-up is the owner's: a spike S32b that copies mpv's parameters and repeats clauses 3 and 4's
  HDR line (TASKS T-398).

## Gotchas
- mpv's `screenshot-to-file ... video` fails ("Taking screenshot failed") until the VO is configured. A
  `time-pos` at the frame and `hwdec-current` set are not enough; wait for `vo-configured`.
- gpu-next's unscaled video screenshot renders to `pl_color_space_srgb`, not to the display's space, and
  clears an SDR frame's `max_luma` (vo_gpu_next.c `video_screenshot`). A comparison against it has to
  render the same way.
- `pl_map_avframe_ex` with `.tex = NULL` succeeds only on the hardware paths: a cheap proof that no frame
  was uploaded.
- libplacebo leaves its own framebuffer, program, VAO and pixel-store state bound. The spike resets
  them after each render (`reset_gl`), and egui then draws correctly.
- A run of `just docs-check` refuses a spike with RUN.md and no RESULTS.md unless spikes/README.md lists
  it as `running`.

## Follow-ups folded elsewhere
- DESIGN 32: S32's line with the verdict.
- TASKS: T-262 done -> 0418 (FAIL); T-398 opened (S32b, the owner's call).
- spikes/README.md: the S32 row.
