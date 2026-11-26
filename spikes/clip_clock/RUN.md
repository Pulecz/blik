# S33 - clip_clock: RUN

**Status (2026-11-26):** the criteria below were fixed before the first run, from T-263's done-when.
The owner moved the spike before the public release (D-378).

**Risk (DESIGN 32 piece 4):** the clip compare on libmpv cannot hold N clips in step (S29, S29b and S29c
FAIL: each core has its own clock; S29b's barrier dropped 1-2 frames a tile at a resume at 6 x 4K), and a
step back is a decode from the keyframe before (S31 FAIL). With blik's own path, one clock and a ring of
drawn frames per clip are blik's to build. Does it hold 6 x 4K in step, step back as fast as forward, and
resume without a drop?

**The program** (src/main.rs; src/shim.c is S32's shim with an exact seek added, spike to spike):
- One eframe 0.37 glow window with N screens in a 3 x 2 grid. Each clip has its own decoder thread
  (libav on vaapi, a queue of 6 frames), and libplacebo draws each frame by dmabuf into the screen's
  texture.
- **One clock, a barrier:** the window thread picks the frame number for every screen at each paint.
  While playing it is the start frame plus elapsed time times the frame rate. Screens change only when
  every clip has that frame: all of them in one paint, or none.
- A frame number no screen showed while playing is a **drop**. A paint where a frame was due but some
  clip lacked it is a **barrier wait**.
- **A ring of 40 drawn frames per clip:** a step back to a frame in every ring draws nothing new. A step
  back past the ring, and a seek, seek every clip to the same frame. Each decoder seeks to the keyframe
  before and drops the frames before the target.
- **The loop:** at the clip's end each decoder goes on from its start, the frame numbers one lap on, so
  the clock never stops at the wrap.
- Op latency: from the paint that issues the op to the paint whose frame shows its result on every
  screen.
- **The pixels:** the clip carries its frame number in bars. After every op, and every 12th frame
  played, the spike reads each screen's bars back from its texture and compares them with the clock's
  frame. That checks "one frame on every screen" on the pixels, not on the spike's own counters.

**The clip** (run.py, generated here, D-153): testsrc2 3840x2160 at 24 fps, 20 s, with S29's 12-bit
frame-number bars. HEVC 8-bit on the GPU's encoder (`hevc_vaapi`, qp 24), a keyframe every 48 frames.
Six decoders of one file: six independent vaapi decodes.

**The script** (in src/main.rs):
1. play 3 s from the start;
2. 12 steps forward, then 12 steps back (in the ring);
3. resume for 3 s;
4. seek to 10 s, 3 steps forward, then 5 steps back (3 in the ring, 2 past it);
5. resume for 2 s;
6. seek to 1 s before the end, play 3 s across the loop;
7. 3 steps back.

**Verdict criterion** (N = 6, PASS when all hold):
1. every op and every sampled played frame shows the clock's frame on all six screens' pixels (every
   check);
2. inside the ring, the median step back is within 1.25x of the median step forward (S31's bar);
3. 0 drops in every play segment after the first: the resume after the steps, the resume after the seek
   and the loop's wrap. The start is reported too (S29b counted resumes).

FAIL on any clause, with its numbers.

**Where:** this PC's headless rig (RX 9070 XT, radeonsi), after blik's rig preflight. About 1 min at 1-2
cores, announced before the run.

```
cd spikes/clip_clock && python -I ../../../bench_kit/tools/busy.py -- nice -n 19 cargo build --release --offline
cd ../.. && python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_clock/run.py 6
```

Raw output: `bench/scratch/s33/`. Results: RESULTS.md.

## The derive arm (added after run 1, 2026-11-26)
Run 1 dropped frames with 0 barrier waits, so the paints themselves came late. Run 2 added timings: the
window thread's draw of the six took a median 56 ms after a seek. Two changes came out of that:
- `S33_DERIVE=1`: each decoder thread maps its vaapi frame to the DRM PRIME dmabuf
  (`av_hwframe_map`, which waits for the surface's decode). The window thread then only imports it.
- The window waits for sway's tiled size before sizing the screens (run 1 sized them at 800x600).

The criterion is unchanged and applies to each arm.

```
S33_DERIVE=1 python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_clock/run.py 6
```
