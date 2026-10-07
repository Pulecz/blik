# S10 - no_gpu: RUN

## The risk this answers
R-9 / D-047: the owner keeps the GPU's memory for local LLMs, so blik needs a `--no-gpu` mode
that takes no VRAM. There are two ways to build it:
- **A. blik's own UI on Mesa lavapipe:** the same egui / wgpu code, with Vulkan run on the
  CPU. `--no-gpu` is then only a choice of adapter.
- **B. A softbuffer CPU renderer:** S1 (spikes/gui_hotpath) measured an image-only path at
  86-105 ms per zoom step at 1080p, idle 0 %, about 100 MB RSS. All of blik's UI (grid, tree,
  overlays, prompts, help) would have to be drawn again without egui: a second front-end.

This spike measures A against the GPU. B is costed from S1 plus that rewrite, not rebuilt.

## What it runs
The cross-viewer harness, with this spike's viewer table: the release blik twice, once as
`blik` (RADV) and once as `blik-lvp` (`VK_DRIVER_FILES` = lavapipe only).
```
cargo build --release -p blik
python bench/bench.py --preflight --viewers-file spikes/no_gpu/viewers.toml
python bench/bench.py --viewers-file spikes/no_gpu/viewers.toml --tag no-gpu \
    --runs 5 --next --idle --occluded --zoom --idle-runs 3
```
- **Set:** g80-jpeg, the 16 MP camera JPEG and its neighbour.
- **Display:** the bench workspace on DP-1 at 3440x1440 / 175 Hz.
- **Keys:** sent through uinput, each behind a focus guard.
- **Duration:** about 3 minutes; it takes the display, hands off.

Per mode it records:
- open time and next-image time, from the external probe;
- idle and occluded CPU, and RSS;
- `idle_vram` / `idle_gtt` (the process's DRM clients in `/proc/<pid>/fdinfo`) and
  `idle_vram_dev_delta` (the card's sysfs `mem_info_vram_used` minus just before the launch);
- 10 zoom steps: key to the zoomed picture on screen, CPU time per step, and VRAM afterwards.

fdinfo alone is not trusted. On this kernel (7.2) it reported 923 GiB of resident VRAM for one
Xwayland client on the 16 GiB RX 9070. The harness flags any value above the card's size, and
the sysfs delta is the cross-check.

The CSV goes to `bench/results/<date>-<host>-no-gpu.csv` and never mixes with a published
batch.

## PASS criterion (written before the run)
blik-lvp must meet all of these:
- **VRAM:** 0. Either fdinfo shows no VRAM for the process, or the device delta stays under
  16 MiB, the noise of a 3 s window.
- **Idle and occluded CPU:** at most 1 %. blik is reactive, so nothing should draw when
  nothing changes.
- **Next image:** p50 at most 2x blik-on-GPU's, and under 250 ms.
- **Zoom:** a step under 100 ms, key to screen, at 3440x1440.

PASS means `--no-gpu` = lavapipe (T-019 builds it as an adapter choice). FAIL means the RESULTS
say which limit broke, and the owner rules between B and a narrower `--no-gpu`.
