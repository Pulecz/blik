# S32b - libplacebo_mpv: RUN

**Status (2026-11-26):** the criteria below were fixed before the first run, from T-398's done-when.
The owner moved the spike before the public release (2026-11-26).

**Risk (DESIGN 32, piece 3):** S32 (journal 0418) rendered mpv's screenshot settings onto libplacebo's
own defaults and approximated mpv (bilinear scalers, no dither, on both sides). Its SDR frame came within 3
levels of mpv gpu-next's, not 2 (G 0.5 low on average, five candidates ruled out), and its HDR frame,
rendered with libplacebo's defaults, was 30-58 levels off on average. A clip screen built on libplacebo
must look like the owner's mpv. S32b asks: with mpv's own render parameters copied, does the frame match
mpv gpu-next's?

**What is copied** (mpv v0.42.0, read from the tag's source on 2026-11-26):
- vo_gpu_next.c `update_render_options` (lines 2863-2990), every field it sets, at mpv's default options:
  `gl_video_opts_def` (video/out/gpu/video.c) and `gl_next_conf`'s defaults (vo_gpu_next.c:254);
- `map_scaler`: scale=lanczos, dscale=hermite, cscale inherits scale, clamp 0, the preset's own window;
- `update_options`: the equalizer at its defaults (neutral colour adjustment), no LUT;
- `video_screenshot` (line 1924): no frame mixer, peak detection not delayed, an SDR frame's `max_luma`
  cleared, target `pl_color_space_srgb`, unscaled (the frame's own size);
- the start: `pl_options_alloc` gives `pl_render_default_params`, so fields mpv never sets keep libplacebo's
  defaults on both sides.

**The program:** S32's (src/main.rs, src/shim.c, build.rs), copied spike to spike. Only `s32_render`'s mode 1
changes: the fields above replace S32's bilinear / no-dither settings. Decode (libav on vaapi), the dmabuf
import and the GL texture are S32's.

**Clips:** S32's, from spikes/libmpv_embed/make-clips.sh (ffmpeg `testsrc2`, D-153):
- `hevc-2160p60.mkv`: 4K60 HEVC 8-bit SDR;
- `hdr10-hevc-2160p30.mkv`: 4K30 HEVC 10-bit, BT.2020 PQ with HDR10 metadata.

**Arms** (run.py, one run each, then a second run of both to confirm):
- `sdr`: the spike's shot at 2.5 s against mpv gpu-next's `screenshot-to-file video` of the same frame,
  mpv started with `--no-config --vo=gpu-next --gpu-api=opengl --hwdec=vaapi --pause --start=2.5
  --hr-seek=yes` and only `--screenshot-high-bit-depth=no --screenshot-format=png` beyond that (mpv's
  defaults otherwise);
- `hdr`: the same on the HDR clip.

**Verdict criterion** (PASS when both hold, on both runs):
1. `sdr`: every pixel within 2 levels of mpv gpu-next's, in each of R, G and B (max <= 2);
2. `hdr`: every pixel within 2 levels of mpv gpu-next's, in each of R, G and B (max <= 2).

FAIL otherwise; the numbers (max, mean, p99.9, the share over 2 per channel) go into RESULTS.md either way.

**Load:** about 2 min of one core for the runs (4K decode on vaapi, two players), and the spike's release
build (eframe from the cargo cache) on all cores, about 2 min; both announced before they start.

**Run** (from the repo root):

    cd spikes/libplacebo_mpv && cargo build --release && cd ../..
    python -I ../bench_kit/tools/busy.py -- python -I spikes/libplacebo_mpv/run.py
