# 0283 - The AV1 CPU placed per thread; HDR peak detection runs in blik's context

- **Date:** 2026-11-10
- **Commits:** (this) measurement only, no code
- **Tier:** 2 (two measured rows)
- **Decisions:** D-273 (the video batch, timed steps while the owner's encoder is paused)
- **Done when:** T-201: the main thread's and the OSC's extra placed headless on desktop
  (per-thread CPU, blik against mpv on the same clip), then a fix with a headless number, or the
  reason it stays; the fleet's rerun asked as a B-n. T-206: batch 1's HLG clip played headless
  with `--log-file` shows whether peak detection runs; if it is disabled, the cause named and the
  fix costed; `hdr-compute-peak=yes` tried and its log line read.

> Plain English for an owner who does not read Rust fluently.

## What + why
Two video rows that only needed a measurement, run while the owner's encoder was paused
(2026-11-10). Neither needs a change in 0.6.82.

**T-201, blik's AV1 CPU against mpv's (B-70).** On the fleet's laptop laptop blik used 1.75x
mpv's CPU on a Full HD AV1 clip (B-65: 12.2 against 7.0 % of a core), and two threads carried the
growth since 0.6.63: blik's main thread and libmpv's OSC script (`lua/osc` 2.3 %, mpv's own 1.0).
The same five pairs on desktop's headless rig, HEAD's build: blik 2.6 % against mpv 2.1 % (1.28x,
+0.6 points). Per thread (medians of the five runs): the OSC 0.2 against 0.2, so the OSC's extra
does not repeat here; blik's window thread (egui plus libmpv's render call) 1.3 against mpv's `vo`
thread 1.0; the core (`core` / mpv's main thread) 0.8 against 0.7. One run with frame lines: the
window drew 64.9 frames a second for the 59.94 fps clip, 5 more a second than the video has, each
video render 0.23 ms (median).

So on this machine the extra is blik's own egui frame around the video, about 0.3 points of a core:
blik draws its window (the video, the plate, the overlay) itself, which is what D-179's glow path
is for. Nothing to fix in this release. The laptop number and its OSC lead come from the
laptop's screen, which the headless rig cannot repeat; the fleet's rerun on 0.6.82, per thread, is
asked as `image_viewer_organizator:B-71` (bench_kit handoff, written at the release).

**T-206, HDR peak detection.** mpv_tweaking read in mpv's source that libmpv's renderer drops HDR
peak detection without compute shaders (GLSL 4.20+), which would leave an HDR picture darker than
mpv's (journal 0261). In blik it runs: libmpv's log on batch 1's 4K HLG clip reads
`GL_VERSION='4.6 (Core Profile) Mesa 26.2.6-arch1.1'` and `Detected desktop OpenGL 4.6.`, then
compiles the tone-mapping compute shader with its `PeakDetect` buffer; no `Disabling HDR peak
computation` line. The same with `hdr-compute-peak=yes` (`Setting option 'hdr-compute-peak' =
'yes'`, the same shader). eframe asks glutin for a desktop GL context, and Mesa gives 4.6 core.

If blik's HDR picture still looks darker than mpv's, the lead left is the renderer, not the peak:
libmpv's render API draws with vo=gpu's renderer, while the mpv command line picks gpu-next
(libplacebo) first (`mpv --vo=help` lists it first), whose tone mapping differs. The bench's mpv
runs `--vo=gpu --gpu-api=opengl` on purpose, so blik and mpv draw the same way there.
UNVERIFIED that the picture is darker at all; no row is opened for it.

## Concepts explained
- **Per-thread CPU.** Linux counts each thread's CPU time apart (`/proc/PID/task/TID/stat`), so
  the bench reads the busiest threads of each player by name. A player's total says how much; the
  threads say where.
- **A compute shader.** A GPU program that is not drawing pixels. mpv's peak detection uses one to
  measure the brightest part of each HDR frame into a small buffer (an SSBO), so the tone mapping
  fits the picture's real brightness rather than the brightness the file's metadata promises.

## Key files walked
- `bench/video-bench.py` - the CPU and thread notes, `--frame-lines`, `--mpv-log`.
- `bench/results/2026-11-10-desktop-videos-t201.csv`, `...-t201f.*`, `...-t206.*` - the runs.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** desktop headless places the same threads as laptop's screen does. **Would break
  if:** B-71 shows the OSC's extra again on 0.6.82; then the OSC reacts to something only a real
  output gives (its size, a pointer), and the rerun names it.
- **Assumed:** 5 extra window frames a second cost nothing that matters. **Would break if:** a
  slower box shows them as a share of its CPU; they come from events that wake the window twice.
- **Assumed:** Mesa's 4.6 core context is what every box gets. **Would break if:** a GLES-only
  driver (some ARM boards) gives blik GLES; then peak detection is off there, as mpv_tweaking read.

## How to verify
```
python -I bench/video-bench.py --rig headless --players mpv,blik --clips 'vhd-granvia-snow-av1*' \
    --conditions fullscreen --pairs 5 --no-grid --tag t201
python -I bench/video-bench.py --rig headless --players mpv,blik --clips 'v4k-crewe-train-hevc10*' \
    --conditions fullscreen --pairs 1 --no-grid --mpv-log --tag t206
grep -E 'GL_VERSION|PeakDetect|Disabling' bench/scratch/video-bench/blik-v4k-crewe-train-hevc10-*/mpv.log
```
Results: as above (B-70).

## The owner's check (H-122)
0.6.82's package (`/usr/bin/blik` sha256 75d81a2d..., the package's binary), h122.sh on three public
clips: "2 info keys: yes" (i showed blik's panel twice, its lines held the size 18 times; shift+i
mpv's stats), "3 tile keys: yes" (alt+b 4 times, alt+] 34 share lines, the fill held 2). Tagged
v0.6.82 on c0bcd56. The notes: "these are all libmpv windows, no blik with i, why? a media library organizer can still play
sound in all right?" A tile is a bare libmpv core (D-226) and `i` there went to its mpv; i on a tile
becomes blik's panel (T-231, D-278). Sound in every tile: `--tile-sound=all` or `[video] tile_sound =
"all"` (D-230). The owner's Tab question (a media library organizer binds Tab on each tile) is T-230 (D-277).
