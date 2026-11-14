# S34 - vaapi_black: RUN

**Status (2026-11-14):** the criterion below is the approved plan's, fixed before the first run.
This file was written after arm A's run, from that plan.

**Risk (T-286, D-316):** in blik's collage on radeonsi, the first core started after a close
decodes black on VA-API: page 2's one video after space, then page 1's first video after the
Backspace that follows. vaapi-copy blacks a core too (journal 0334). blik heals it by switching
that core to software decoding (D-316, 1.4-1.5 cores for six cells, B-78). The heal comes out once
the cause is placed and fixed. The question: does the black come from libmpv and Mesa alone, given
blik's open / close order, or from something blik does?

**The program:** one eframe 0.36.2 glow window. Each cell is its own libmpv core with a render
context and a framebuffer, with blik's collage cell options (crates/blik/src/video.rs
`Video::new`, collage_video.rs): `vo=libmpv`, `hwdec=auto-safe`, `gpu-hwdec-interop=vaapi`,
`keep-open=yes`, `idle=yes`, `osc=yes`, `input-default-bindings=yes`, `loop-file=inf`, muted, the
Wayland display given to the render context.
- A cell closes in blik's order: `force-window=no` and `vid=no` (async), 50 ms of queued frames
  drawn, the render context freed, the texture shrunk to one pixel, `quit`, the handle destroyed.
- A steps file replays blik's open / close order. run.py builds it from a blik log of the
  `blackheal` route (`bench/scratch/video/blackheal-blik.log`, video-test's part on the owner's
  H-139 keys). Each layout line is a step; its `collage cell stop` / `plays` lines close and
  open cores; its last `collage playing` line gives the sizes. Cell I plays file I of h141's page
  (v1..v8 of the four CC0 leningradskaya-aerial clips).
- The next step starts once every core the step opened has drawn its first frame and been read
  1 s later:
  - the framebuffer's rows at 1/4, 1/2 and 3/4 of its height, read as blik's `read_lit`;
  - the decoder's own frame (`screenshot-raw video`), on a thread of its own.

**The arms** (one run each, a second only if a result is unclear):
- A `full`: blik's whole order.
- B `space`, `backspace`: the shortest tail that still blacks, starting from the cores open
  before it.
- C `--no-wl`: the render context without `MPV_RENDER_PARAM_WL_DISPLAY`.
- D `--hwdec vaapi-copy`.

**Verdict criterion:**
- PASS when A blacks a core outside blik in its first run (all three framebuffer rows under 0.02,
  blik's `BLACK_LIT`) and B names the shortest sequence. Then the decoder read places the layer
  (black there too: Mesa's VA driver or libavcodec; lit there: the render / interop), and a report
  draft goes to docs/upstream/.
- FAIL when A stays lit: the difference to blik is T-286's next bisect step, written into the row.
  B, C and D only narrow a black that A reproduces.

**Commands** (from the repo root, the box free: `python -I ../bench_kit/tools/marker.py` 0):

```
cd spikes/vaapi_black && python -I ../../../bench_kit/tools/busy.py -- nice -n 19 cargo build --release --offline
cd ../.. && python -I ../bench_kit/tools/busy.py -- nice -n 19 python -I spikes/vaapi_black/run.py full
```

run.py waits for blik's rig preflight (`scripts/rig-preflight.py`) and runs the spike on bench_kit's
private headless sway. Raw output and each core's libmpv log: `bench/scratch/s34/ARM/`.

## Arm E, the upload (T-287, 2026-11-14)

**Status:** fixed before arm E's first run, from T-287's approved plan.

**Risk (T-286, journal 0336):** in blik, with the heal off, the list's current picture (1888x1416
RGBA) uploaded in the frames where six new cores start blacked the first of them, 3 of 3 runs; with
that upload skipped, 0 of 2. Arm A has no upload and stayed lit. Does an upload in the frame of a
step's opens black a core outside blik, and which GL call or state does it?

**The arms** (one run each, a second only if a result is unclear; testpc through the fleet first,
then desktop, the owner's order of 2026-11-14):
- E `--upload 1888x1416`: in the frame of every step that opens cores, before the cells render, a
  texture of that size goes in through egui's own path (`ctx.load_texture`, replacing the step
  before's, so egui frees the old one as blik's does), never painted. Pixels: a fixed gradient.
- E1 `--upload-how raw`: the same size through glow directly (`UNPACK_ALIGNMENT 1`, `tex_image_2d`,
  the previous texture deleted), egui left out.
- E2 `--upload-how unpack`: only `pixel_store_i32(UNPACK_ALIGNMENT, 1)`, no texture.
- E3 `--upload-how delete`: only the delete of a 1x1 texture created in the frame before.
- E4 `--upload 64x64`: E at a small size.
Each upload prints `spike: upload STEP W H HOW`.

**Criterion:**
- E reproduces when one of its cores reads black at 1 s (all three framebuffer rows under 0.02),
  again in a second run. E1-E4 then run on that box; the call is named by the arms that black and
  the arms that stay lit. A report draft goes to docs/upstream/.
- E stays lit on both boxes: no E1-E4; the next difference to blik goes into T-287's row.

**Arm F** (added 2026-11-14 after E stayed lit on testpc and desktop, 0 of 33 cores black in each
of its four runs): `--upload 1888x1416 --upload-frames N`, the same upload in each of the N frames
from the open frame on. In blik the picture's upload waits for its JPEG decode (4864x3648, on a
worker), so it lands a frame or more after the opens, while the new cores' decoders start. F30
(about 0.5 s) and F120 (about 2 s), one run each; a black repeats once, then E1-E4 run with
`--upload-frames` at the size that blacked. Both stay lit: the next difference goes into T-287's row.

**Commands:** `bash spikes/vaapi_black/fleet.sh testpc "ARGS ..."` runs `PARTS=blackheal` (the
route's blik log) and run.py once per ARGS on testpc, and fetches the outputs into
`bench/scratch/fleet-s34-testpc/`. Here, after the marker and the preflight: `python -I
../bench_kit/tools/busy.py -- nice -n 19 python -I spikes/vaapi_black/run.py full --upload
1888x1416 --log bench/scratch/fleet-s34-testpc/blackheal-blik.log`.
