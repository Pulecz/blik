# 0104 - Timers inside the toolkit start (O-13, T-057)

- **Date:** 2026-10-09
- **Commits:** this commit
- **Tier:** 2 (vendored eframe + main.rs + the bench parser)
- **Decisions:** D-116 (the run they serve); no new D-row (diagnostic output under
  `--verbose`)
- **Done when:** under `--verbose` blik prints `t_run_native`, `t_event_loop`, `t_window`,
  `t_wgpu_instance`, `t_wgpu_device`, `t_integration` and `t_egui_winit` before `t_app_new`,
  in that order; bench.py records each as a `blik_t_*` row; the cargo checks pass; a
  headless smoke shows the rows.

> Plain English for an owner who does not read Rust fluently.

## What + why
On DP-1 blik's toolkit start (`t_app_new`: from main() to the moment the app object is
built) is either ~105 or ~160 ms, in stretches of minutes (journal 0102). On the headless
rig it was always ~110. A single number cannot show which step holds the 55 ms, and the
placement lead that pointed elsewhere was wrong (D-116). So the start is now split into
stamps, each in ms since main():
- **`t_run_native`**: blik's own work before the toolkit: arguments, config, the file
  list.
- **`t_event_loop`**: winit's event loop exists, which means the Wayland connection to
  sway is up.
- **`t_window`**: the window is created. On Wayland that includes the compositor's first
  configure.
- **`t_wgpu_instance`**: the wgpu instance exists. For Vulkan that is the loader: it reads
  the driver manifests (ICDs) and any implicit layers.
- **`t_wgpu_device`**: blik is ready to draw:
  - the surface on the window;
  - the adapter (the GPU picked);
  - the device;
  - the surface configured (the swapchain).
- **`t_integration`**: eframe's own integration object is built.
- **`t_egui_winit`**: egui's input state is built, including the clipboard connection.
- **`t_app_new`**: as before.

The last two were added after the first smoke: run 0 spent ~58 ms between `t_wgpu_device`
and `t_app_new` with no stamp in between.

The difference between two neighbouring stamps is that step's time.

## What the headless smokes already show (UNVERIFIED: 3 smokes x 3 warm runs)
Three headless smokes ran on this build, blik + swayimg, 3 warm runs each, the governor
`performance`. Warm runs, ms from main():

| smoke | `--cpus` | window | wgpu_instance | wgpu_device | app_new |
|---|---|---|---|---|---|
| 1 | big | 3-4 | 29-30 | 59-64 | 59-65 |
| 2 | all | 0-1 | 26-27 | 55-56 | 56 |
| 3 | big | 7-9 | 36-39 | 102-116 | 103-116 |

- **The slow mode happens headless too, and it is not placement:** smokes 1 and 3 are both
  pinned big, and they land in opposite modes. Smoke 3's whole extra ~50 ms is in one step,
  `t_wgpu_instance -> t_wgpu_device`: 66-80 ms against ~30. That step is the surface, the
  adapter, the device and the swapchain configure.
- **Three levels, not two.** Headless today: ~56 or ~110 ms; headless last night: ~110 in
  every run; DP-1 last night: ~105 or ~160. Each level is ~50-55 ms apart, so the cost may
  come once, twice or not at all. A fixed wait (a timeout, a power state waking up) fits
  that better than a slow computation.
- **The first run has a second, separate cost:** run 0 spends ~57 ms in
  `egui_winit::State::new` (`t_wgpu_device -> t_egui_winit`). That is the clipboard and the
  input state, on fresh XDG dirs. It does not happen in later runs.
- Not settled: whether last night's ~110 came from the old binary (built before 5b2fb81,
  journal 0103) or from the same stretchy cost. The binary is overwritten; its sha256 is in
  the night's manifests.

So the placement run (H-38) can now test a sharper claim: on DP-1, the jumps sit in
`t_wgpu_device` too, and `--cpus` does not move them. If they do sit there, the next split
is inside `set_window` (egui-wgpu: surface vs adapter vs device vs configure), which means
stamps in a crate blik does not vendor, or a GPU power-state probe at launch. Both need the
owner's say.

## Concepts (Rust) explained
- **`OnceLock<Instant>`** is a value that can be set once and then read from anywhere
  without a lock. blik sets it to its own start instant under `--verbose`. Until then
  eframe's `start_stamp` finds it empty and prints nothing, so a normal start is unchanged.
- **A vendored crate** is a copy of a library kept inside the repo and used in place of
  the published one (`[patch.crates-io]`). blik's eframe copy carries PR #8398 (O-7). The
  timers are its second change, listed in `vendor/eframe/BLIK-NOTE.md`, and they leave with
  the copy.

## Key files walked
- `vendor/eframe/src/native/mod.rs`: `set_start_stamps`, `start_stamp`.
- `vendor/eframe/src/native/run.rs` `run_wgpu`: the `event_loop` stamp on both paths
  (run-and-return, which blik uses, and run-and-exit).
- `vendor/eframe/src/native/wgpu_integration.rs`: `window` after `create_window`;
  `wgpu_instance` after `Painter::new`; `wgpu_device` after `set_window`; `integration`
  after `EpiIntegration::new`; `egui_winit` after `egui_winit::State::new`.
- `crates/blik/src/main.rs` `main`: `set_start_stamps(started)` and `t_run_native`, just
  before `eframe::run_native`.
- `bench/bench.py` `read_first_paint`: every `blik: t_<step>=` line becomes a stamp; the
  rows are named `blik_t_<step>`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** printing a line costs nothing next to 55 ms. **Would break if:** stdout
  blocks. bench.py sends blik's stdout to a file, never to a pipe (journal 0096), so it
  cannot block there.
- **Assumed:** the 55 ms sits inside one of these steps. **Would break if:** the stamps
  move together, which would mean the time goes before main() (exec, the dynamic linker)
  or is spread over every step (a slower CPU state). Then the next probes are `perf
  trace` around the start and the CPU frequency at launch.
- **Assumed:** `set_window` is one step. **Broken already** by smoke 3: the jump lands in
  `t_wgpu_device`, where surface, adapter, device and configure are lumped together.
  Splitting it further means stamps inside egui-wgpu, which blik does not vendor; ask
  first.

## How to verify
- `target/release/blik --verbose <image>` prints the eight `t_` lines in order before
  `first-paint`.
- `python -I bench/bench.py --rig headless --no-net --set g80-jpeg --viewers blik,swayimg
  --runs 3 --tag smoke` (no display taken) records the `blik_t_*` rows. Ran three times on
  2026-10-09 (the table above), rc 0, 25 owner canaries alive each time; their outputs
  were deleted.
- Checks run: `just fmt-check`, clippy for both feature sets (no warnings), `just test`
  (350 passed), `just test-minimal` (318 passed), `just bench-test`, `just bench-build`.
