# S1 - GUI hot-path: RESULTS

**Verdict: softbuffer PASS as a fallback (see below). winit_wgpu + egui: PENDING build.** D-5 decided once
all three are measured.

A viewer is REACTIVE (idle until you zoom/pan/next), so the metrics are: idle CPU (~0), occluded CPU (~0),
open-to-pixels, and the per-zoom-step cost (`--bench`: scale_ms = re-scale on a zoom change, present_ms =
background+blit). NOT sustained fps (that only mattered for the always-animating music player).

## Per-path measurements (RELEASE)

| path | open-to-pixels | idle cpu | occluded cpu | zoom scale_ms | present_ms | RSS | gpu_busy | verdict |
|------|----------------|----------|--------------|---------------|------------|-----|----------|---------|
| softbuffer (CPU) | 86-105 ms* | ~0% (reactive) | ~0% (reactive) | 8.9 (8MP) / 18.6 (16MP) | 0.7 | ~100 MB idle | n/a | PASS (fallback) |
| winit_wgpu |  |  |  |  |  |  |  | PENDING build |
| egui (vendored eframe) |  |  |  |  |  |  |  | PENDING build |

*open-to-pixels is decode-bound (see S2); includes to_rgba8 + EXIF read.

Softbuffer measured by Claude on the dev sway session, window 800x600, `--bench 30`:
- 4K PNG (3840x2160, 8.3 MP source): scale_ms mean 8.88 (6.71-13.88), present_ms mean 0.74.
- G80 JPEG (16 MP source): scale_ms mean 18.63 (12.14-28.07), present_ms mean 0.79.
- idle was 0.0% in the earlier reactive run; the 99% figures were a busy-loop bug (now removed).

## Observations
- CACHING + fast_image_resize (SIMD) turned a naive 40ms/frame re-scale into a ~9-19ms re-scale that runs
  ONLY on a zoom change; pan/present is ~0.7ms. So CPU display is a viable `--no-gpu` fallback: smooth on
  ~8MP, borderline (~18ms = ~54 Hz) on 16MP, and it re-scales from the FULL-res source each zoom step.
- Two caveats to measure at scale: scale_ms grows with SOURCE megapixels (a decode-to-fit / cached
  intermediate would cut it - see O-8); present_ms grows with WINDOW pixels (this bench was 800x600; rerun
  maximized for 4K-window present cost).
- Expectation for the GPU paths: zoom = a transform on a once-uploaded texture, so scale_ms ~ 0 regardless
  of source size. That is the case GPU-primary is betting on; the wgpu/egui numbers will confirm it.

## Owner to confirm (optional)
`spikes/gui_hotpath/RUN.md` idle + occluded runs on a maximized window (the reactive design should give
~0% for both). Then the wgpu + egui rows.

## Decision - D-5 (fill once all three built)
- Chosen default toolkit + why; CPU softbuffer kept as `--no-gpu` fallback (measured usable). Fold into
  DESIGN D-5 + decision log; then S1 Phase 2 (thumbnail grid) on the winner.
