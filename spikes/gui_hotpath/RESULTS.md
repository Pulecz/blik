# S1 - GUI hot-path: RESULTS

**Verdict: PASS (decisive) - DECIDED (Claude-measured on the owner's Ryzen 9 + sway; owner
delegated the call).** D-005 -> **egui (eframe/wgpu) as the primary GPU path + softbuffer as
the `--no-gpu` fallback.** The raw winit+wgpu path was not built - egui IS wgpu-backed (its
numbers are the GPU numbers) and it also gives the UI chrome blik needs (thumbnail grid,
dialogs, config, text overlay) that raw wgpu would not. Build the raw path later only if
egui's overhead ever becomes a problem.

A viewer is REACTIVE, so the metrics are idle/occluded CPU (~0), open-to-pixels, and
per-zoom-step cost.

## Per-path measurements (RELEASE, dev sway, 4K PNG / 16MP JPEG)

| path | open-to-pixels | idle cpu | occluded cpu | zoom cost / frame | RSS | gpu_busy | verdict |
|------|----------------|----------|--------------|-------------------|-----|----------|---------|
| egui (eframe/wgpu) | 84-112 ms | 0.0% | 0.0% | 0.088 ms (8MP) / 0.145 ms (16MP), flat | ~189 MB | 0 idle | PRIMARY |
| softbuffer (CPU) | 86-105 ms | 0.0% | 0.0% | @1080p: scale ~20 (8MP) / 24 (16MP) + present ~3 ms (~40Hz) | ~100 MB | n/a | FALLBACK (--no-gpu) |
| winit_wgpu (raw) | - | - | - | - | - | - | not built (see verdict) |

Notes:
- egui zoom cost is the update() CPU-build time per frame (measured with `--bench 30`); it
  is ~flat vs source megapixels because zoom is a transform on a once-uploaded texture (the
  first frame's ~2.6-4.3 ms max is the one-time texture upload). This is the GPU bet,
  confirmed.
- softbuffer re-scales from full-res on the CPU each zoom step, so its cost grows with
  source MP AND window pixels. @1920x1080: scale ~20ms (8MP) / 24ms (16MP) + present ~3ms =
  ~25ms/step (~40Hz - borderline); @800x600 it was ~9/18ms + 0.8ms. Usable fallback, janky
  on big images / large windows. (Bench trigger fixed to about_to_wait + a 15s watchdog so
  `--bench` can never hang.)
- Both are 0% idle and 0% occluded (reactive; egui via the vendored eframe + PR #8398 -
  occluded 0% proves the patch). egui costs ~89 MB more RSS + GPU/VRAM; softbuffer is
  lighter but janky on big-image zoom.
- open-to-pixels is decode-bound (S2); O-8 scaled-decode-to-fit + embedded-thumb would cut
  it and also make softbuffer's re-scale cheaper.

## Decision - D-005 (DECIDED)
egui/eframe (wgpu, native Wayland via the vendored PR #8398 eframe) is the PRIMARY;
softbuffer is the `--no-gpu` fallback. Measured on the owner's Ryzen 9; owner delegated the
call. Next: S1 Phase 2 (virtualized thumbnail grid) on egui, during the app build. Raw
winit+wgpu not built (egui provides blik's UI chrome).

## Caveats
- Numbers are one machine (dev sway) at 800x600 / 1280x800 windows; the owner should re-run
  maximized on their Ryzen 9 + panel Hz, especially softbuffer present at 4K.
- Blik's real app should use a CLEANLY vendored eframe (standard `update()` API); this spike
  borrowed music_player's fork (App::ui) for speed - the GPU numbers are unaffected.
