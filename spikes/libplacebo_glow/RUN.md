# S32 - libplacebo_glow: RUN

**Status (2026-11-26):** the criteria below were fixed before the first run, from T-262's done-when.
The owner moved the spike before the public release (D-378).

**Risk (DESIGN 32, pieces 2 and 3):** blik's own video path for the clip compare would decode with
libav on vaapi and render with libplacebo on eframe's own glow context. Four questions, each a clause of
T-262's done-when:
- can libplacebo take a vaapi frame with no CPU copy?
- can a 4K60 clip play without drops, at no more CPU than a libmpv tile?
- does an SDR frame match standalone mpv's gpu-next?
- do two decoders of one HDR source show the same levels? S29b found two libmpv cores up to 47 levels
  apart (D-292).

**The program** (src/main.rs, src/shim.c):
- One eframe 0.37.0 glow window, blik's eframe on its glow renderer (D-179), with dithering off (D-318).
- libplacebo 7.387 is created on that context: `pl_opengl_create` with `eglGetCurrentDisplay` and
  `eglGetCurrentContext`, taken while eframe's context is current in `App::ui`.
- A C shim (pkg-config, the system C compiler) decodes with libav on a vaapi device and refuses any
  software format.
- Each frame goes through `pl_map_avframe_ex` with **no backing textures**. libplacebo derives a vaapi
  frame to a DRM PRIME dmabuf and imports it (utils/libav_internal.h `pl_map_avframe_derived`). A frame
  that needed an upload would fail the call, since an upload has no texture to go to. The shim counts each
  plane whose texture's `import_handle` is `PL_HANDLE_DMA_BUF`.
- `pl_render_image` draws into a GL texture registered with egui (`register_native_glow_texture`), and egui
  draws it in the window.
- Modes:
  - `play`: the clip on its own clock. A frame is due at its pts after the first shown one. At each paint
    the newest due frame is drawn. A frame that was never drawn is a **drop**; a frame drawn more than one
    frame period after its due time is **late**. The texture is the video fitted into the window, as a
    libmpv tile renders at its size.
  - `shot`: the frame at 2.5 s, at native size, with mpv's unscaled `screenshot-to-file video` settings
    on gpu-next (mpv 0.42 vo_gpu_next.c `video_screenshot`):
    - target `pl_color_space_srgb`;
    - an SDR frame's `max_luma` cleared;
    - peak detection not delayed, the renderer's cache flushed;
    - bilinear scalers and no dither, which mpv gets as `--scale=bilinear --cscale=bilinear
      --dscale=bilinear --dither-depth=no --sigmoid-upscaling=no`.
  - `pair`: two decoders of one clip, each with its own renderer (a compare screen's path, mode 0: an SDR
    monitor target, libplacebo's default params). Every frame is drawn up to 2.5 s, then both are read
    back.

**Clips:** spikes/libmpv_embed/make-clips.sh's ffmpeg `testsrc2`, generated here (D-153):
- `hevc-2160p60.mkv`: 4K60 HEVC 8-bit SDR;
- `hdr10-hevc-2160p30.mkv`: 4K30 HEVC 10-bit, BT.2020 PQ with HDR10 metadata.

**Arms** (run.py, one run each):
- `sdr`: the spike's shot against mpv gpu-next's (`--gpu-api=opengl --hwdec=vaapi`, paused at 2.5 s with
  hr-seek, `screenshot-to-file video`).
- `hdr`: the same on the HDR clip.
- `pair`: the HDR clip, decoder A against decoder B.
- `play`: the spike plays the SDR clip 20 s. Its CPU is read from /proc (utime + stime, all threads)
  between its `at 3` and `at 18` lines (the clip's 3 s and 18 s).
- `tile`: blik's plain libmpv tile in a tiles window (`blik --tiles`, then `blik --tile-into`) plays the
  same clip. Its audio track is off (`aid no`), since the spike plays none. Its CPU (window + helper) is
  read between the tile's `time-pos` 3 s and 18 s, and its drop counts come from the tile's socket.

**Verdict criterion** (PASS when all four hold):
1. no CPU copy: every frame of every arm is a vaapi frame, and every plane came in as a dmabuf;
2. `play`: 0 drops in 20 s, and the spike's CPU at no more than 1.25x the tile's;
3. `sdr`: every pixel's every channel within 2 levels of mpv gpu-next's (the max, not a percentile);
4. `pair`: decoder A and decoder B the same within 1 level on every pixel; `hdr`'s difference to mpv
   written down (no bar).

FAIL on any clause, with its numbers.

**Where:** planned for testpc through exarch's fleet. It ran on this PC's headless rig, one arm at a
time after blik's rig preflight (about 1.5 min of one core, announced), while testpc ran the release's
video suites. The spike and blik's tile ran on the same rig, so clause 2's ratio holds there.

**Commands** (from the repo root):

```
cd spikes/libplacebo_glow && python -I ../../../bench_kit/tools/busy.py -- nice -n 19 cargo build --release --offline
cd ../.. && python -I ../bench_kit/tools/busy.py -- python -I spikes/libplacebo_glow/run.py --blik BLIK [ARM ...]
```

Raw output: `bench/scratch/s32/`. Results: RESULTS.md.
