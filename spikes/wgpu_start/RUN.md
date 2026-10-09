# S14 - wgpu_start: which call inside `set_window` waits ~50 ms?

**Question (H-40 (a), T-057, DESIGN O-13):** blik's toolkit start swings by ~50 ms, in
stretches of minutes. All of it sits in egui-wgpu's `Painter::set_window` (journals
0104-0106). The causes ruled out so far are CPU placement, GPU suspend, and the GPU's clock
and core sleep. This spike asks two things:
- which call inside `set_window` waits;
- under what condition it waits.

**What it runs:**
- `src/main.rs` repeats `set_window`'s steps one by one, as egui-wgpu 0.36.1 does them:
  - `create_surface`, `enumerate_adapters`, `request_adapter` (with the surface),
    `request_device`, `get_capabilities`, egui's `Renderer::new`, the surface `configure`;
  - then one presented frame;
  - it uses blik's default `[perf] renderer = vulkan` setup and the display handle eframe
    injects;
  - it prints `spike: t_<step>=<ms since main>` after each step, then exits.
- `run.py` drives it on bench_kit's headless rig, so nothing appears on the owner's display.
  Every round launches:
  1. blik as the reference (`--verbose`, stopped at its first-paint line);
  2. the spike in five variants:

     | variant | environment | tests |
     |---|---|---|
     | default | - | blik's setup |
     | vulkan-only | `WGPU_BACKEND=vulkan` | the GL / EGL backend |
     | shader-cache-off | `MESA_SHADER_CACHE_DISABLE=true` | Mesa's shader cache |
     | no-device-select | `NODEVICE_SELECT=1` | the always-on device-select layer |
     | radv-only | `VK_ICD_FILENAMES=.../radeon_icd.json` | the other ICDs (lavapipe, ...) |

- Each process runs as a bench contender: pinned to the 96 MB CCD (D-116), no network, its
  own HOME and XDG dirs, stopped by its own pid group only.
- `--probe alternate` (the default) runs bench.py's screen probe during the odd rounds:
  `grim` captures of a 64x64 region, back to back, against the rig's sway. It was added
  after the 2-round smoke, which had blik's `set_window` at 10 ms without the probe and
  54 ms with it.

## Commands (repo root)
```
cargo build --release --offline --manifest-path spikes/wgpu_start/Cargo.toml
just bench-build                                     # target/release/blik, the reference
python -I spikes/wgpu_start/run.py --rounds 60       # ~10 min, headless -> results/<date>-<host>.csv
python -I spikes/wgpu_start/run.py --report spikes/wgpu_start/results/<date>-<host>.csv
```
`Cargo.lock` is a copy of the repo root's lock, so the versions are blik's exactly; the
build needs no network.

## Verdict rule
- **PASS:** one call (or one condition) carries the swing, i.e. at least 80 % of the slow
  minus fast difference, and blik's reference swings with it in the same rounds.
- **FAIL:** the swing never appears in the spike while blik's reference swings, or it is
  spread over several calls. Then H-40 (b) follows: stamps inside egui-wgpu in blik itself.
- **Inconclusive:** blik's reference does not swing during the run. Rerun at another time.

## T-059 mode (blik journal 0111)
`--blik-only --probe off --gap 8 --tag NAME` launches blik alone, 8 s apart (the rig's
Xwayland exits about a second after its last X client), and records whether the rig's
Xwayland ran before and while blik was up. sway double-forks Xwayland, so it is found by the
rig's X display on its command line, not by its parent.
```
python -I spikes/wgpu_start/run.py --blik-only --probe off --rounds 10 --gap 8 --tag t059-after
```

Results: [RESULTS.md](RESULTS.md).
