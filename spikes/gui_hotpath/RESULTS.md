# S1 - GUI hot-path: RESULTS

**Verdict: PENDING** (owner runs the windowed measurements on their sway session; a GUI window is
interactive -> owner's, per CLAUDE.md). D-5 (the toolkit) is decided once these land.

Build status: softbuffer BUILT (compiles --release). winit_wgpu + egui: TODO (next build).

## Per-path measurements (fill from measure.sh RESULT lines; RELEASE builds only)

| path | open-to-pixels | idle cpu | load fps | load ms/frame | occluded cpu | RSS | gpu_busy | LoC | verdict |
|------|----------------|----------|----------|---------------|--------------|-----|----------|-----|---------|
| softbuffer (CPU) |  |  |  |  |  |  | n/a (CPU) |  |  |
| winit_wgpu |  |  |  |  |  |  |  |  |  |
| egui (vendored eframe) |  |  |  |  |  |  |  |  |  |

Budgets: idle ~0%, occluded ~0%, load fps at/near panel rate. See RUN.md.

## Environment (fill)
- Machine / CPU / GPU:
- Compositor: sway (wlroots), panel Hz:
- Rust / crate versions (from each Cargo.lock):

## Observations (fill)
- Softbuffer (CPU) zoom/pan smoothness at 4K / on a 16MP image?
- egui occluded cpu ~0% (confirms the vendored eframe #8398 patch)?
- winit_wgpu vs egui frame cost + memory - is the raw-wgpu boilerplate worth it over egui?

## Decision - D-5 (fill)
- Chosen default toolkit + why:
- CPU softbuffer kept as `--no-gpu` fallback: yes/no + how it measured.
- Fold into DESIGN D-5 and the decision log; then S1 Phase 2 (thumbnail grid) on the front-runner.

## Notes / gotchas (fill)
-
