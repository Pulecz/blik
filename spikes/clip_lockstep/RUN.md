# S29 - clip_lockstep: RUN

**Status (2026-11-10):** written before the first run (the criterion below is fixed before any
number is read).

**Risk (T-215, D-265, DESIGN 27):** ffmpegger's CRF trial shows clips of one scene side by
side, the owner picking by eye in playback ("frame against frame doesn't tell whole story").
The tiles must show one frame together: after a pause, a seek, a frame step either way, and
while playing, in an A-B loop and at 0.25x. Two ways:
- (a) `--way tiles`: one libmpv core per clip, as blik's tiles (DESIGN 25, S27). The spike sends
  each op to all cores, and at a pause snaps every core to the reference's frame by an exact
  seek to the frame's middle (ezcomp's pattern, SURVEY). `--sync speed` also nudges a playing
  core 3 % slower or faster while it is a frame off the reference.
- (b) `--way stack`: one core plays clip 1 with the others as `external-files`, composed by
  ffmpeg's `xstack` (`lavfi-complex`); one clock and one video output for all (GNOME Identity's
  one pipeline, in mpv's terms).

Both use `hdr-compute-peak=no` and `tone-mapping=bt.2390`, so a tile's tone-map follows only
its clip's tags, never its own measured peak.

**Clips** (run.py `--clips`, made by ffmpeg into bench/scratch/s29/clips, gitignored):
- a 10 s `testsrc2` picture with noise, scrolling sideways (a pan);
- a black band on top holding the frame number as 14 blocks: block 0 white, blocks 1-12 the
  bits (lowest first), block 13 black;
- 1080p60 8-bit H.264 (x264 fast) and 4K24 10-bit HEVC (x265 ultrafast) tagged BT.2020 / PQ
  with mastering metadata;
- each as a source (CRF 10 / 8) and at CRFs 18, 23, 28, 33 and 38, all in Matroska.

**How a frame is read:** each window frame, the spike reads the band's middle row back from
each tile's framebuffer (`--read bars`) and decodes the number. So the numbers are what the
window shows together. A read whose markers are wrong, or a block between dark and light, counts
as invalid. Each core's `estimated-frame-number` is logged beside it. `--read none` reads nothing
back: its runs give drops, CPU and RSS without the readback's GPU stalls.

**The timeline** (every run):
- the start: every core has drawn, every band reads;
- paused 0.6 s;
- play 3 s; pause 1 s;
- seek to 4.0 (exact) 1 s;
- 5 x `frame-step` (0.5 s each); 5 x `frame-back-step` (0.9 s each);
- the A-B loop 2-6 s, played 9 s (two loops);
- loop off and pause 1 s;
- speed 0.25, played 3 s;
- pause 0.6 s.

A paused op is judged on its last 0.3 s; a playing op from 0.2 s in.

**The matrix:** both formats, at 2, 4 and 6 tiles, way (a) without and with `--sync speed`,
way (b); `--read none` runs at 4 and 6 tiles for each way; and the source shown twice (2 tiles)
for each way and format, for the tone-map check.

**Criterion (written before the run).** A way PASSes when all of these hold for it, at 2, 4
and 6 tiles, in both formats (way (a) passes if either sync mode does):
1. every paused op: every tile shows the same frame (a spread of 0, on the read bands) in its
   last 0.3 s;
2. the steps move the reference by exactly 1 frame each, forward and back;
3. playing, looping and at 0.25x: at least 95 % of window frames have the tiles within 1 frame,
   and none is more than 1 apart;
4. the source shown twice: the two tiles' pictures equal (no byte more than 1 apart) while
   paused at 4.0;
5. `--read none` at 4 tiles of 4K HEVC: 0 dropped frames (`frame-drop-count`) on every core;
   `decoder-frame-drop-count` and `vo-delayed-frame-count` are reported;
6. invalid reads below 1 % of the reads.

CPU (% of one core, the process over the run), RSS peak and `hwdec-current` are reported, and
judged only between the ways. Checking the reads: on the paused tails, the read band equals
`estimated-frame-number` (the counts are reported); a mismatch beyond 1 % makes the reads
suspect, and the verdict waits.

**What runs** (from the repo root; the session runs it, the rig is headless):
```
python -I ../bench_kit/tools/marker.py
python -I scripts/rig-preflight.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/clip_lockstep/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py --clips
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py --dry
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py
```
Nothing here takes the owner's display, sound or files. Results: results/ and RESULTS.md.
