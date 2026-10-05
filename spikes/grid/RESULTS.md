# S1 Phase 2 - virtualized thumbnail grid: RESULTS

**Verdict: PASS.** Confirmed on a clean fullscreen 3440x1440 run over a 40k folder (ffmpeg
gone): idle 0.0%, occluded 0.0% (both reactive - no repaints), grid-scroll 0.66 ms/frame
build, open-to-first-thumbs 36 ms, RSS 267 MB (bounded by visible textures, not folder
size). The virtualized egui grid + background thumbnail worker-pool + visible-window
GPU-texture load/unload holds the reactive / ~0%-idle bet (D-010) and scrolls well under a
frame. Proceed to the app-code grid (after the S5 async-scan spike), applying the findings
below.

## Risk
Does a virtualized egui grid + a background thumbnail worker-pool + visible-window
GPU-texture load/unload hold the reactive / ~0%-idle bet (D-010), scroll smoothly, and keep
the GPU-texture set bounded (NOT proportional to folder size) over 5k-50k images? (DESIGN
feature catalog "SPIKE (S1)"; DESIGN sec 6.)

## Environment
- Box: 32 logical cores; Vulkan via radv ("not a conformant Vulkan implementation, testing
  use only"); sway.
- Runs:
  - **smoke**: 2000 synthetic PNGs, tiled ~684 px window, ONE ffmpeg competing (dev-box).
    Tiny OS-cached images (decode ~instant); measure.sh samples the app's OWN PID CPU, so
    ffmpeg only slowed the pool.
  - **clean (definitive)**: 40000 local hardlinked PNGs, **fullscreen 3440x1440, ffmpeg
    gone** - the numbers in the verdict. 40k is 20x the smoke; idle is independent of folder
    size (visible-window).
  - **owner real folders**: ~5k high-res (4274 imgs) and 153k on a ~115 MB/s NAS.
- RELEASE build, run directly (not `cargo run`).
- Note: an earlier "50k idle 30%/108fps" reading was POLLUTED - split screen with the mouse
  moving over the window (pointer-motion repaints). The clean hands-off fullscreen rerun
  read idle 0.0%.

## Measurements (RELEASE)
| metric | budget | smoke (2k, tiled) | **clean (40k, fullscreen)** | owner real |
|--------|--------|-------------------|-----------------------------|------------|
| idle CPU at rest | ~0% | 0.0% | **0.0%** | (polluted 30% run was mouse; see note) |
| occluded CPU | ~0% | 0 repaints | **0.0%** | - |
| scroll build_ms/frame (mean/max) | < ~16 ms; << | 0.49 / 14.6 | **0.66 / 17.2** | - |
| open-to-first-thumbs | few 100 ms | 27-35 ms | 36 ms | 1681 ms (5k high-res) |
| open-to-scan | recorded (R-3) | ~1 ms | 15 ms (40k local) | 1512 ms (5k); NAS 153k COLD ~85 s, warm 197 ms |
| RSS | bounded by visible textures | ~212 MB | 267 MB (21 cols) | - |
| DIAG textures= scrolling | bounded (~visible) | 40 -> 204 | ~190 | - |
| inflight at rest | drains to 0 | 0 | 0 | - |

The lone `max` scroll frame (~14-17 ms) is the FIRST bench frame (a burst of texture
uploads); every other frame is ~0.1-0.66 ms. GPU present is separate from build_ms (covered
by measure.sh CPU% + gpu_busy 0->0). **R-3 confirmed:** the NAS 153k COLD enumerate is ~85 s
(I/O-bound directory read; the blocking `scan_dir` freezes startup) - this drives the S5
async/streamed-scan spike before the grid app code. Real high-res decode
(open-to-first-thumbs ~1.7 s on 5k) is the CPU cost the synthetic smoke could not exercise.

## Decision
PASS. Write the app-code grid fresh (blik-core `Mode::Grid` + grid commands + an in-memory
thumbs worker-pool WITH byte-budget eviction; blik virtualized grid view), applying the
findings - but AFTER the S5 async-scan spike, since the NAS cold-enumerate freeze (~85 s)
must be solved before the grid opens huge dirs. Spike code is never promoted.

## Gotchas found (the reason a spike exists - these shape the app code)
1. **Bound the read-ahead by ROWS, never raw egui geometry.** First cut derived the request
   window from `available_height()`; when the window was occluded/maximized the reported
   size ballooned and the request set exploded (`inflight` jumped 0 -> ~196, and the worker
   wakes drove ~10 fps at "rest"). Fixed here by capping the prefetch to a fixed row count
   (like the viewer's `PREFETCH_RADIUS`). App code must do the same.
2. **The in-memory thumb cache is UNBOUNDED in this spike (throwaway simplification).**
   `ThumbState::Ready` holds every decoded thumbnail forever, so scrolling through a whole
   50k folder would grow RSS without limit (~256 KB per thumb). The GPU *texture* window IS
   bounded (only visible cells). App code MUST evict the CPU thumb cache (byte-budget /
   distance-from-cursor, like `Prefetcher`), backed by the O-4 on-disk cache. Do not read
   the spike's RSS as the app's steady-state on a full-folder scroll.
3. **measure.sh's occlude test maximizes a tiled window.** Moving to the empty
   `measure_occluded` workspace made the grid window full-width (684 -> 3436 px, 4 -> 21
   columns, 40 -> 204 textures). For a GRID that changes the visible cell count, so the 8 s
   "occluded CPU" reading is a one-time resize + 204-texture-load STORM, not a leak. Over 19
   s only ONE DIAG line appears (the storm), then silence => steady-state occluded = 0
   repaints. (The single-image spike didn't hit this: 1 texture regardless of window size.)
4. **Visible-window texture load/unload works.** `textures=` tracked the visible cell count
   as it changed; RAII drop frees the GPU texture when a cell scrolls out. This is the O-4
   memory bound, confirmed for the GPU side.
5. A sudden maximize/relayout is a one-time texture-load burst (here 204 uploads).
   Acceptable; if it ever janks, app code can stagger uploads across frames.

## Follow-ups (FOLDED 2026-08-28)
- DESIGN sec 5 grid line: `SPIKE (S1)` -> `S1 Phase 2 PASS`. DONE.
- DESIGN sec 6: S1 Phase 2 verdict + numbers + the NAS-enumerate -> S5 note. DONE.
- DESIGN O-4: visible-window texture bound confirmed; CPU thumb cache needs byte-budget
  eviction. DONE.
- journal 0000: S1 Phase 2 result + idioms (worker-pool, visible-window textures,
  virtualized show_viewport, row-bounded read-ahead, byte-budget eviction). DONE.
