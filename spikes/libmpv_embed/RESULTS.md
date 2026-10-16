# S22 - libmpv_embed: RESULTS

Verdict: PASS (2026-10-16) for the glow bridge (eframe on OpenGL); FAIL for the dmabuf bridge
(wgpu kept) by small margins on two bars; FAIL for the sw bridge. Which bridge blik takes is the
owner's ruling (D-179).

## Where and how
- 2026-10-16 18:02-18:42, `run.py --runs 3 --shots` (RUN.md): 120 runs, 0 errors, in bench_kit's
  private headless sway (3440 x 1416 window, 175 Hz) with its private PipeWire; RX 9070 XT,
  Mesa 26.2.4 (radeonsi, VA-API), mpv 0.41.0. The box was free (busy.py) through the run.
- After the run the two GL-based bridges were found to show the picture upside down (the
  colour bars hide it; the diagonal line shows it): with `FLIP_Y` 0 libmpv already writes the
  framebuffer top row first. Fixed; their captures redone 18:5x (`run.py --runs 1 --players
  glow,dmabuf --shots`, 16 runs, 0 errors). The flip only changes a texture coordinate, so the
  timing numbers of the main run stand.
- Medians of 3 runs; "CPU" is the process's CPU over the 12 s of play in % of one core.

## Numbers
Every player, every clip: 0 dropped and 0 delayed frames over the 12 s (frame-drop-count,
decoder-frame-drop-count, vo-delayed-frame-count), paused CPU 0.0 %.

First `playback-restart` from launch, ms (sw / glow / dmabuf / mpv gpu / mpv gpu-next):
- 1080p60 H.264 131 / 77 / 136 / 220 / 214; HEVC 126 / 74 / 130 / 216 / 213; AV1 125 / 75 / 114
  / 216 / 210
- 2160p30 H.264 141 / 82 / 149 / 224 / 214; 2160p60 HEVC 151 / 79 / 144 / 229 / 219; AV1 157 /
  83 / 133 / 224 / 222
- HDR10 2160p30 154 / 82 / 151 / 248 / 251; HLG 1080p60 133 / 77 / 140 / 236 / 233

CPU while playing, % of a core (sw / glow / dmabuf / mpv gpu / mpv gpu-next):
- 1080p60 H.264 159 / 1.9 / 3.1 / 1.7 / 1.7; HEVC 155 / 2.1 / 2.8 / 1.7 / 1.7; AV1 162 / 1.7 /
  2.5 / 1.6 / 1.7
- 2160p30 H.264 112 / 1.8 / 1.9 / 1.3 / 1.4; 2160p60 HEVC 225 / 2.6 / 3.7 / 2.3 / 2.4; AV1 245 /
  2.7 / 3.7 / 2.5 / 2.0
- HDR10 179 / 1.9 / 2.2 / 1.7 / 2.6; HLG 236 / 2.5 / 3.2 / 2.3 / 2.4

Keyframe seek to the next `playback-restart`, ms (sw / glow / dmabuf / mpv gpu):
- 1080p60 H.264 15.7 / 2.8 / 13.9 / 11.8; HEVC 15.9 / 3.5 / 16.5 / 14.1; AV1 25.7 / 5.2 / 15.6
  / 11.0
- 2160p30 H.264 89.3 / 42.7 / 40.5 / 53.6; 2160p60 HEVC 57.9 / 11.4 / 14.5 / 23.5; AV1 55.8 /
  16.4 / 16.7 / 17.3
- HDR10 74.4 / 17.6 / 12.9 / 21.3; HLG 17.2 / 3.6 / 11.0 / 13.0
Exact seeks are within 9 ms of mpv's for glow and dmabuf (sw up to 1.8x).

Decoding: glow and dmabuf `hwdec-current` = vaapi (zero-copy into libmpv's GL texture); sw
`vaapi-copy`. Render call on the window thread, mean: glow 0.1-0.3 ms; dmabuf 0.6-1.9 ms (the
render plus `glFinish`); sw 3.8-5.4 ms on its own thread, plus its upload.

Captures of the 10 s frame against mpv `--vo=gpu`'s (per pixel, the largest channel
difference): glow and dmabuf median 0-2, p95 1-3 on every clip, HDR10 and HLG included; sw
matches on SDR (p95 1-2) but not on HDR (median 110-111: no tone mapping); mpv `--vo=gpu-next`
matches on SDR and differs on HDR (HDR10 median 110, HLG 81; its picture is much brighter: mean
level 94 against 55).

## Against the bars (RUN.md)
- **Smooth:** all three PASS (0 drops on every clip).
- **Start:** all three PASS (each before mpv's own, which also opens its window).
- **Load:** glow PASS (at most 1.38x mpv `--vo=gpu`: 1.8 against 1.3 on H.264 2160p30). dmabuf
  FAIL on 4 of 8 clips: 1.82x (3.1 against 1.7), 1.65x, 1.56x, 1.61x, i.e. 0.9-1.4 points of a
  core more; the `glFinish` sync on the window thread is the likely cost (UNVERIFIED). sw FAIL
  (86-105x). Paused: all PASS (0.0 %).
- **Seek:** glow PASS (every keyframe seek faster than mpv's). dmabuf FAIL on AV1 1080p60 only
  (15.6 against 11.0 ms, 1.42x), PASS elsewhere. sw FAIL (7 of 8 over 1.2x).
- **A/V:** NOT MEASURED. `avsync` read 0.0 ms on every sample of every player, standalone mpv
  included, so the probe did not measure drift in this rig (its PipeWire has no real device;
  UNVERIFIED why). No bridge is judged on it; it moves to the app task's done-when.
- **HDR:** glow and dmabuf PASS (p95 within 3 levels of `--vo=gpu`); sw FAIL (no tone mapping).

## What it means for blik
- **libmpv inside blik works**, on hardware decoding, with mpv's own smoothness and load: a
  video can play in blik's window instead of a second mpv window (D-164's question).
- **It looks like `vo=gpu`, not the owner's `vo=gpu-next`.** libmpv 0.41 has only the old
  renderer (RESEARCH_libmpv section 2). SDR is the same; HDR is tone-mapped much darker than
  gpu-next does (mean level 55 against 94 on these clips).
- **glow** costs blik's renderer: eframe has to start on OpenGL for the whole window (a
  renderer is chosen at start), which undoes D-110's renderer choice and the measured wgpu
  start; its numbers here are the best.
- **dmabuf** keeps wgpu and costs about one point of a core more than mpv while playing, from
  the `glFinish` sync; an EGL fence exported as a sync file and imported as a Vulkan semaphore
  would remove the wait (not built or measured here).
- **sw** is not a floor anyone would ship: 1.1-2.5 cores for one video, and no HDR.

## Not measured
- A/V sync (above); audio on a real device.
- The owner's screen (DP-1), a slower box (z20's integrated GPU), a window narrower than 4K.
- Interpolation, subtitles, `--keys=mpv` and a media library organizer's keys while a video plays (the app task;
  mpv's own bindings and the a media library organizer profile are checked in the section below).
- An EGL fence instead of `glFinish` for dmabuf.

## mpv's own input, OSC and the a media library organizer profile inside libmpv (2026-10-16, D-180, journal 0169)
Added after H-74, for D-180's design: `--forward` hands every key and mouse event to libmpv's
input system by mpv's names (`keypress`, `keydown` / `keyup` for buttons, `mouse X Y` in
framebuffer pixels, WHEEL_UP / DOWN) with `input-default-bindings=yes` and `osc=yes`;
`--mpv-config DIR` sets `config=yes` + `config-dir`; `--mpv-profile NAME` runs `apply-profile`
after `mpv_initialize` (a profile exists only once the config is read). `run.py --osc DIR` on
the glow bridge, headless, the a media library organizer case on a scratch COPY of the owner's mpv folder: 18 of 18
PASS.
- **plain** (no config): a mouse move at the bottom draws mpv's OSC into the frame (mean
  difference 38.7 levels in the bottom band); right click pauses and resumes; `.` steps one
  frame (628 -> 629); `l` sets A of the A-B loop; Right seeks 5 s by mpv's own binding; q
  quits.
- **a media library organizer** (`--mpv-profile a media library organizer`): uosc and thumbfast load inside libmpv; the bottom band shows
  uosc's timeline with thumbfast's preview of 15 s under the pointer; the built-in OSC stays off
  (the profile's `osc=no`); the same keys and clicks pass.
- **Found:** mpv loads scripts at start only. A profile applied afterwards sets `scripts-append`
  but nothing loads; the spike loads the scripts the profile added with `load-script` (the
  `scripts` option is a path list, `:` between entries). blik does the same.
