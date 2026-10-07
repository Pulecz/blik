# 0089 - `--no-gpu`: blik on the CPU, no VRAM (T-019)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-106 (from spike S10, journal 0088); D-047 (a v1.0 requirement), D-005
  (amended: no softbuffer front-end)
- **Done when:** a GUI proof with fdinfo VRAM 0 under `--no-gpu`, config and flag tests, the
  refusal tested.

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik --no-gpu`, or `[perf] gpu = false` in the config, draws blik on the CPU through Mesa's
lavapipe, and takes no memory on the graphics card. That memory stays free for your local
LLMs (R-9).
- **Same blik:** the UI is identical, only the drawing engine runs on the CPU.
- **Speed:** riffling stays fast; S10 measured 42 ms per next image against 37 on the GPU.
- **The cost:** zooming and other full redraws cost CPU, about 0.8 s of CPU time per zoom step
  on this 32-thread machine.
- **Missing driver:** without lavapipe installed, blik stops with "install Mesa's lavapipe
  (pacman -S vulkan-swrast)" instead of silently using the GPU. The package lists
  vulkan-swrast as optional.

**Why it is chosen in blik, not with an environment variable.** S10's first run hid the GPU's
Vulkan driver and blik still took 179 MB of VRAM.
- The cause: egui's GPU layer also allows OpenGL, and asks for the fastest adapter, so it
  quietly took OpenGL on the graphics card.
- `--no-gpu` therefore restricts wgpu to Vulkan and picks the adapter whose type is "CPU"
  itself. A GPU is never accepted in this mode.

`blik --verbose` now prints which renderer it got, for example
`blik: renderer llvmpipe (LLVM 23.1.1, 256 bits) (Cpu, Vulkan)`.

## Concepts explained
- **Adapter.** wgpu's word for "a thing that can draw": each GPU, or a software renderer.
  blik normally takes the fastest one. `--no-gpu` takes the software one.

## Key files walked
- `crates/blik/src/main.rs`:
  - `--no-gpu`;
  - `cpu_renderer()`: Vulkan only, plus a `native_adapter_selector`;
  - `pick_cpu`: the first device of type Cpu, else the vulkan-swrast message;
  - the exit-1 path when the adapter cannot be chosen;
  - the `--verbose` renderer line in `App::new`.
- `crates/blik-core/src/config.rs` - `[perf] gpu` (`perf_gpu`), strict like every key.
- `crates/blik-core/default-config.toml` - the `gpu` key with S10's numbers.
- `dist/PKGBUILD` - optdepends vulkan-swrast.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** lavapipe's CPU cost is acceptable where `--no-gpu` is used. **Would break if:**
  a small laptop zooms too slowly. The R-7 slow-box check (H-4) measures it.
- **Assumed:** the compositor's own copy of the window is not blik's VRAM. **Would break if:**
  someone counts the card's total. The card grew by 18-19 MB, one 3440 x 1416 window buffer,
  while blik's own fdinfo stayed at 0. **DESIGN bet:** D-106.
- **Assumed:** wgpu keeps exposing lavapipe as device type Cpu. **Would break if:** an update
  reports it differently. Then `pick_cpu` refuses loudly; it never takes a GPU.

## How to verify
- `just test`:
  - `tests::no_gpu_takes_the_cpu_adapter_and_never_a_gpu`: the CPU device is picked among
    GPUs, there is no GPU fallback, the message names vulkan-swrast, and the setup is Vulkan
    only with a selector;
  - `config::tests::perf_gpu_defaults_on_and_turns_off`.
- GUI proof (2026-10-08, on the owner's go; bench workspace, a generated picture):
  - `--no-gpu`: renderer llvmpipe (Cpu, Vulkan), fdinfo VRAM 0, GTT 0, the picture on screen
    (screenshot read, then deleted).
  - Plain: RADV (DiscreteGpu, Vulkan), 298 MB.
  - `--no-gpu` with only the GPU Vulkan driver visible: exit 1, "Adapter selection failed: no
    CPU renderer found - install Mesa's lavapipe (pacman -S vulkan-swrast)".
- Package test H-29 (0.6.21, owner, 2026-10-08): `blik --no-gpu --verbose` on the owner's
  photos printed renderer llvmpipe (Cpu, Vulkan), and the fdinfo VRAM check passed. Owner:
  "ran fine on my superfast CPU, I can't notice any slowdown; H-4 will be a better test for
  it". The slow-CPU verdict waits on H-4, which now runs `--no-gpu` too. namcap on the built
  package: the four known `W:` lines only (ld-linux, wayland / libxkbcommon /
  vulkan-icd-loader dlopen'd).
