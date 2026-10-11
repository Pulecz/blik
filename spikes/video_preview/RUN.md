# S17 - video_preview: RUN

## The risk this answers
T-070 (D-131, D-128): can a `video` plugin show a video's first frame, and an animated preview
of a few frames looped silently like a GIF, fast enough for the viewer and the grid? Two paths:
- **A, an argv hook:** blik runs the `ffmpeg` / `ffprobe` programs (D-014's long tail): nothing
  linked, a runtime dependency, one process per frame.
- **B, in process:** libav* linked through the `ffmpeg-next` crate (C, LGPL / GPL; blik is
  GPL-3.0-or-later, D-129): a build and package dependency on the system FFmpeg.

## What it runs
Agent, no display, generated clips only. The owner's clips run later (H-55, aggregate output).
1. `sh spikes/video_preview/gen.sh` writes `bench/scratch/s17/corpus/` (gitignored) with
   ffmpeg's `testsrc2`:
   - `drone-4k60-h264`: 10 s, 60 Mbit/s, GOP 60;
   - `phone-4k-hevc10`: 6 s, 10-bit;
   - `phone-1080p60-h264`: 10 s;
   - `long-1080p30-3min`: 3 minutes, for the seeks;
   - `trunc-nomoov`: the 4K clip cut at 40 % with its index at the end;
   - `trunc-faststart`: the same cut with its index in front;
   - `grid/`: 50 clips, 1080p, 2 s each.
2. `python -I spikes/video_preview/bench.py` runs bench_kit's `cmdbench`, n = 5 round-robin
   per clip (2 for the truncated ones), timed mark held, with wall, CPU, peak RSS and the
   disturbance monitor. Contenders:
   - `A-first-fit` / `B-first-fit`: the first frame scaled to fit 3440 x 1416;
   - `A-first-256` / `B-first-256`: the same at a 256 px thumbnail;
   - `A-preview8` / `B-preview8`: 8 frames spread over the clip at 256 px (A: one `ffprobe`,
     then 8 `ffmpeg -ss`);
   - grid: `A-grid-6` / `B-grid-6`, all 50 clips' first frames at 256 px on 6 workers.

   B also reports `internal_ms`, its time without the process start (in blik, B runs inside
   the already running app).
3. Weight: B's stripped binary against a stub, and the libav* libraries it loads (`ldd`).
4. Added 2026-10-12, after the verdict (the owner: "I should rather see the clips no?"):
   - `sh spikes/video_preview/gen-look.sh` writes `bench/scratch/s17/look/`: solid
     0x3080C0 clips turned into YUV by a stated matrix and range (BT.709 limited and full,
     BT.601, one without tags), testsrc 720p (its frame counter) and a 4K HEVC 10-bit testsrc2;
   - `video-preview diff CLIP`: B's first frame with swscale's default matrix and with the
     stream's, each against the `ffmpeg` program's (mean absolute difference per channel);
   - `video-preview sheet CLIP OUT.png [exact] [default]`: the first frame and 8 preview frames
     as one 3 x 3 PNG;
   - `python -I spikes/video_preview/bench.py CORPUS NAMES... --previews`: `A-preview8`,
     `B-preview8` (the keyframe before each point) and `B-preview8-exact` (decoding on to each
     point, frame threads), with `distinct` (how many of the 8 frames differ), into
     `results/previews/` (`results/previews-1thread/`: the exact mode before its threads);
   - `python -I spikes/video_preview/look.py FOLDER OUTDIR`: the sheets and the numbers on the
     owner's clips (H-56), aggregate output only.

## PASS criterion (written before the run)
One path, on the generated clips, gives all four:
- the first frame of `drone-4k60-h264` at fit in <= 150 ms (B: `internal_ms`; A: wall);
- an 8-frame preview of `long-1080p30-3min` in <= 1 s;
- a clean error on both truncated files: exit != 0 with a message, no crash, under 2 s;
- the 50-clip grid in <= 15 s.

Caveat stated up front: `testsrc2` compresses far better than camera footage, so decode times
here are a floor. The owner's clips (H-55) confirm or overturn the verdict before any plugin
code.
