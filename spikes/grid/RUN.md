# S1 Phase 2 - virtualized thumbnail grid: RUN

## Risk this answers
DESIGN feature catalog marks the grid `SPIKE (S1)`, and DESIGN sec 6 lists "grid-scroll
cost" as an intended-but-unmeasured number. The question:

> Does a virtualized egui grid + a background thumbnail worker-pool + visible-window
> GPU-texture load/unload hold the reactive / ~0%-idle bet (D-5b) AND scroll smoothly AND
> keep RSS bounded (NOT proportional to folder size) over 5k-50k images?

PASS unlocks writing the real app-code grid (v0.3 slice 1). See RESULTS.md for the verdict.

## MEASURE RELEASE ONLY
egui/wgpu debug builds are ~5x slower per frame (CLAUDE.md / DESIGN D-5a). Always build
`--release` and run the release binary DIRECTLY (not `cargo run`, so the sampled PID is the
app).

## Prerequisites
- A Wayland session (sway/wlroots); `swaymsg` for focus/occlude assertion.
- The vendored eframe at `../../vendor/eframe` (gitignored; restore it as in
  `../gui_hotpath/RUN.md` if this is a fresh clone).
- A folder of images. For a no-risk smoke, generate synthetic ones (does not touch your
  photos):
  ```
  ./gen_synthetic.sh 2000 /tmp/blik_grid_smoke
  ```
  For the real measurement, point at your actual big folders (5k-50k).

## Build
```
cd spikes/grid
cargo build --release
BIN=target/release/blik-grid-spike
```

## Interactive sanity
```
$BIN /tmp/blik_grid_smoke
```
Expect: a grid of thumbnails that fill in lazily as you scroll (mouse wheel / PageUp /
PageDown / Home / End); scrolling stays smooth; only visible cells hold GPU textures. `q` /
`Esc` quits. Startup prints `open-to-scan <ms> <n> images` and `open-to-first-thumbs <ms>`
on stderr, plus a `DIAG` line per second while frames are being produced.

## Grid-scroll cost (bounded benchmark)
Scrolls one row per frame for N frames, prints per-frame CPU-build ms (mean/min/max), then
exits (30s watchdog so it can never hang). MAXIMIZE the window first for a representative
present cost.
```
$BIN /tmp/blik_grid_smoke --bench-scroll 200
# -> BENCH grid-scroll frames=.. build_ms(mean/min/max)=../../.. cols=.. rows=..
```
`build_ms` is the UI-thread CPU build per frame; GPU present is separate (captured by
measure.sh CPU% + gpu_busy). Run it on a real 5k-50k folder for the number that matters.

## Idle + occluded CPU (the reactive bet, in grid mode)
```
./measure.sh -s 8    -f '[app_id="BlikGridSpike"]' -- $BIN /tmp/blik_grid_smoke   # idle: expect ~0%
./measure.sh -s 8 -o -f '[app_id="BlikGridSpike"]' -- $BIN /tmp/blik_grid_smoke   # occluded: expect ~0%
```
(Let it settle a second so the visible thumbs finish decoding; then at rest there must be no
repaints.) `measure.sh` prints `RESULT cpu=.. fps=.. rss=.. gpu_busy=..`.

## RSS-vs-folder-size (the visible-window bound)
Run `measure.sh` on a SMALL folder and on a HUGE folder; RSS at rest should be similar
(visible-window textures dominate, not the image count). Watch the `DIAG ... textures=`
field while scrolling a huge set - it must stay bounded (~ visible tiles), never grow with
the folder.
```
./measure.sh -s 6 -f '[app_id="BlikGridSpike"]' -- $BIN /tmp/blik_grid_smoke        # ~2k
./measure.sh -s 6 -f '[app_id="BlikGridSpike"]' -- $BIN /path/to/50k_folder          # ~50k
```

## Budgets (decide PASS/FAIL in RESULTS.md)
| metric | budget |
|--------|--------|
| scroll build_ms/frame | < ~16 ms (60Hz feel); target << |
| idle CPU (at rest) | ~0% |
| occluded CPU | ~0% |
| open-to-first-thumbs | small (few 100 ms) |
| RSS at rest | bounded; does NOT scale with folder size |
| DIAG textures= while scrolling huge folder | bounded (~ visible tiles) |
| open-to-scan @ 50k | recorded (R-3) |

Heavy measurements on real 5k-50k folders are the owner's to run (CLAUDE.md execution
model). Report the numbers; they get folded into RESULTS.md + DESIGN + journal 0000.

## Spike caveats (throwaway simplifications - not the app's behavior)
- **The in-memory thumb cache is UNBOUNDED here.** Every decoded thumbnail is kept forever,
  so scrolling through a whole 50k folder grows RSS without limit (~256 KB/thumb). The GPU
  *texture* window IS bounded (visible cells only). So on a full-folder scroll, expect RSS
  to climb - that is the spike, not the app (app code evicts the CPU cache by byte-budget +
  backs it with the O-4 on-disk cache). For the RSS-bound check, look at the *texture* count
  in DIAG, not process RSS after a long scroll.
- **The `-o` occlude test maximizes a tiled window** (empty workspace -> full monitor
  width), which for a grid increases the visible cell count -> a one-time resize +
  texture-load storm. Steady-state occluded is 0 repaints (watch the DIAG stream: one storm
  line, then silence). Read the `measure.sh -o` % as that storm, not a leak.
