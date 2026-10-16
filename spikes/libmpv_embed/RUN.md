# S22 - libmpv_embed: RUN

## The risk this answers
T-104 (D-164). blik is to play the videos of a list itself, through libmpv inside its own
window, instead of handing them to a second mpv window (on tiling sway every new window
reshapes the others). libmpv 0.41 renders only through OpenGL or in software; blik draws with
wgpu on Vulkan (RESEARCH_libmpv.md section 2). Which bridge gets mpv's frames into blik's
window, smoothly, at mpv's own cost?
- **sw:** libmpv's software renderer into memory, uploaded as an egui texture each frame.
- **glow:** eframe on its OpenGL backend instead of wgpu; libmpv renders into a framebuffer
  whose texture egui shows.
- **dmabuf:** wgpu stays; libmpv renders in its own EGL context on the same GPU into textures
  shared with wgpu's Vulkan device as dmabufs.

## What it runs
- `sh spikes/libmpv_embed/make-clips.sh` makes the clips in `bench/scratch/s22/clips`
  (gitignored): 30 s of ffmpeg's `testsrc2` (moving pattern, frame counter) with a sine tone
  beeping once a second. H.264 / HEVC / AV1 at 1080p60; H.264 2160p30; HEVC / AV1 2160p60;
  HDR10 HEVC 10-bit 2160p30 (BT.2020, PQ, mastering metadata); HLG HEVC 10-bit 1080p60.
  Generated here, ours (D-153), no download.
- `cargo build --release --offline` in `spikes/libmpv_embed` (blik's vendored eframe with its
  glow feature, khronos-egl, ash, raw-window-handle; libmpv linked by hand in `src/ffi.rs`;
  every crate from the cargo cache).
- From blik's root: `python -I ../bench_kit/tools/busy.py -- python -I
  spikes/libmpv_embed/run.py --runs 3 --shots` (agent, bench_kit's private headless sway at
  DP-1's mode, 3440 x 1416 window, 175 Hz, and its private PipeWire; never the owner's screen
  or sound).
- Every player gets one timeline through mpv's JSON IPC (`input-ipc-server`; the spike sets
  it on its libmpv core): launch, the first `playback-restart`, 1 s, then 12 s of play
  (frame drop counters before and after, `avsync` every 0.5 s, CPU of the process from
  /proc), a keyframe seek (`seek 20 absolute`) and an exact one (`seek 8.5 absolute+exact`)
  each to the next `playback-restart`, pause and 3 s of CPU, a capture of the 10 s frame
  (run 1), `quit`.
- Players: the three bridges (`hwdec=vaapi`; the software bridge `vaapi-copy`, since it can
  take no GPU frame) and standalone mpv 0.41 with `--vo=gpu` (the renderer libmpv uses) and
  `--vo=gpu-next` (the owner's), `--hwdec=vaapi`, `--no-config`.

## PASS criterion (written before the run, agreed with the plan 2026-10-16)
A bridge PASSes when all hold on the clips:
- **Smooth:** 1080p60 H.264 / HEVC / AV1: dropped + delayed frames at most 0.5 % of the frames
  of the 12 s; 4K60 HEVC / AV1 at most 1 %.
- **Start:** the first `playback-restart` within mpv `--vo=gpu`'s + 50 ms on the same clip.
- **Load:** CPU while playing at most 1.5x mpv `--vo=gpu`'s; paused under 1 % of a core.
- **Seek:** the keyframe seek within 1.2x mpv `--vo=gpu`'s.
- **A/V:** `avsync` within +-40 ms after the first second.
- **HDR:** the HDR10 and HLG captures within a few levels of mpv `--vo=gpu`'s capture of the
  same frame (the same renderer); gpu-next's capture is shown beside it, not a bar.
Medians of the 3 runs. The sw bridge is expected to fail at 4K (render.h warns so); it is the
floor.

## Found while building (before the run)
- The glow bridge decoded in software until libmpv got the Wayland display
  (`MPV_RENDER_PARAM_WL_DISPLAY`): VA-API builds its display from it.
- libmpv's render call waits for the frame's display time by default
  (`BLOCK_FOR_TARGET_TIME`), 16 ms a call on the window thread; every bridge turns it off.
- The dmabuf bridge's EGL display on Mesa's surfaceless platform refused every VA-API surface
  (`EGL_BAD_MATCH`); on the window's own `wl_display` with a surfaceless context it works.
- Shared as an sRGB texture the picture came out one gamma too dark (green 216 -> 175):
  egui-wgpu works in gamma space, its textures are plain `Rgba8Unorm`.

## Keys, for trying it by hand (added after the run, 2026-10-16, H-74)
The test window takes mpv's default keys: Space pause, Left / Right seek 5 s, Down / Up seek
60 s, m mute, 9 / 0 volume down / up by 2, q quit (`keys` in src/main.rs; it prints `spike:
key ...` and, at the first frame, `spike: hwdec ...`). `run.py --keys` replays every key on the
dmabuf and glow bridges in the headless rig and reads the property it changes over IPC: 22
checks, all PASS. The measured numbers above came from before the keys and do not change.
