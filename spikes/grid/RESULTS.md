# S1 Phase 2 - virtualized thumbnail grid: RESULTS

**Verdict: PASS (smoke - mechanism validated on the dev box).** The owner's real 5k-50k numbers are still
pending and finalize the verdict; nothing in the smoke suggests they will fail. The virtualized egui grid +
background thumbnail worker-pool + visible-window GPU-texture load/unload holds the reactive / ~0%-idle bet
(D-5b) and scrolls well under a frame. Proceed to the app-code grid, applying the findings below.

## Risk
Does a virtualized egui grid + a background thumbnail worker-pool + visible-window GPU-texture load/unload
hold the reactive / ~0%-idle bet (D-5b), scroll smoothly, and keep the GPU-texture set bounded (NOT
proportional to folder size) over 5k-50k images? (DESIGN feature catalog "SPIKE (S1)"; DESIGN sec 6.)

## Environment
- Dev box: 32 logical cores; Vulkan via radv ("not a conformant Vulkan implementation, testing use only").
- Compositor: sway; window tiled (~684 px wide on the shared workspace).
- Load: ONE ffmpeg was competing for cores during the smoke (owner's box). measure.sh samples the app's own
  PID CPU (utime+stime), so ffmpeg does not add to the reading directly - it only slows the worker-pool.
- Data: 2000 synthetic solid-color PNGs (`gen_synthetic.sh`) - tiny + OS-cached, so decode is ~instant.
- RELEASE build, run directly (not `cargo run`).

## Measurements (RELEASE; smoke vs budget)
| metric | budget | smoke (~2k synthetic) | real 5k | real 50k |
|--------|--------|-----------------------|---------|----------|
| scroll build_ms/frame (mean/min/max) | < ~16 ms; target << | 0.49-0.51 / 0.11-0.18 / 11.7-14.6 | | |
| idle CPU at rest (visible) | ~0% | 0.0% | | |
| occluded CPU (steady state) | ~0% | 0 repaints (1 DIAG line / 19 s; see note) | | |
| open-to-first-thumbs | small (few 100 ms) | 27-35 ms | | |
| open-to-scan | recorded (R-3) | ~1 ms (2000 imgs) | | |
| RSS | bounded by visible textures | ~212 MB idle / ~220 MB @ 204 textures | | |
| DIAG textures= while scrolling | bounded (~visible tiles) | tracked visible set (40 -> 204 on maximize) | | |
| inflight (pending thumbs) at rest | drains to 0 | 0 (after the row-cap fix) | | |

The `max` scroll frame (~12-15 ms) is the FIRST bench frame (a burst of texture uploads); every other frame
is ~0.1-0.5 ms. GPU present is separate from build_ms and is covered by measure.sh CPU% + gpu_busy (0->0).

## Decision
Mechanism holds -> write the app-code grid fresh (blik-core `Mode::Grid` + grid commands + an in-memory
thumbs worker-pool; blik virtualized grid view), applying the findings. Final PASS is gated on the owner's
real 5k-50k run (real decode throughput + RSS + scan time on real photos, which the synthetic smoke cannot
exercise). RUN.md has the exact commands.

## Gotchas found (the reason a spike exists - these shape the app code)
1. **Bound the read-ahead by ROWS, never raw egui geometry.** First cut derived the request window from
   `available_height()`; when the window was occluded/maximized the reported size ballooned and the request
   set exploded (`inflight` jumped 0 -> ~196, and the worker wakes drove ~10 fps at "rest"). Fixed here by
   capping the prefetch to a fixed row count (like the viewer's `PREFETCH_RADIUS`). App code must do the
   same.
2. **The in-memory thumb cache is UNBOUNDED in this spike (throwaway simplification).** `ThumbState::Ready`
   holds every decoded thumbnail forever, so scrolling through a whole 50k folder would grow RSS without
   limit (~256 KB per thumb). The GPU *texture* window IS bounded (only visible cells). App code MUST evict
   the CPU thumb cache (byte-budget / distance-from-cursor, like `Prefetcher`), backed by the O-4 on-disk
   cache. Do not read the spike's RSS as the app's steady-state on a full-folder scroll.
3. **measure.sh's occlude test maximizes a tiled window.** Moving to the empty `measure_occluded` workspace
   made the grid window full-width (684 -> 3436 px, 4 -> 21 columns, 40 -> 204 textures). For a GRID that
   changes the visible cell count, so the 8 s "occluded CPU" reading is a one-time resize + 204-texture-load
   STORM, not a leak. Over 19 s only ONE DIAG line appears (the storm), then silence => steady-state
   occluded = 0 repaints. (The single-image spike didn't hit this: 1 texture regardless of window size.)
4. **Visible-window texture load/unload works.** `textures=` tracked the visible cell count as it changed;
   RAII drop frees the GPU texture when a cell scrolls out. This is the O-4 memory bound, confirmed for the
   GPU side.
5. A sudden maximize/relayout is a one-time texture-load burst (here 204 uploads). Acceptable; if it ever
   janks, app code can stagger uploads across frames.

## Follow-ups to fold elsewhere (after the owner's real run finalizes the verdict)
- DESIGN sec 5 grid line: `SPIKE (S1)` -> PASS.
- DESIGN O-4: visible-window texture bound confirmed; CPU thumb cache needs eviction (byte-budget) + the
  on-disk cache.
- DESIGN sec 6: grid-scroll build ~0.5 ms/frame (dev box).
- journal 0000: S1 Phase 2 result + idioms (worker-pool, visible-window textures, virtualized
  show_viewport, row-bounded read-ahead).
