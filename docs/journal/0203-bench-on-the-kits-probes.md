# 0203 - bench.py measures through bench_kit's probes; one code path for both rigs (T-055)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-115, D-117, bench_kit:D-025
- **Done when:** T-055's: no kit part has a copy in bench/, `just bench-test` passes, a DP-1
  calibrate matches the previous one; with the plan of 2026-11-02: a headless batch on the same
  blik before and after compares PASS (B-38). The DP-1 calibrate waits on the owner's go (the
  plan's step 7).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik's bench was written first, and bench_kit was cut out of it (journal 0099): the screen
probe, sway's window tree, the virtual keyboard, the GPU memory reader, the owner-canary check
and the rig manifest all exist in the kit now, improved there since (a capture that times out
instead of hanging on a powered-off screen, a hold that reports whether it took, a manifest
that names the package a tested binary came from). bench.py still carried its own older
copies, so a fix in the kit never reached blik's numbers, and the headless rig and DP-1 ran
partly different code.

bench.py now imports the kit once at the top and uses its parts for both rigs. What it keeps
is what the kit does not have or means differently, each with its reason below. The rig manifest
is the kit's version 2 record plus blik's own additions; `bench/manifest.py --diff` still reads
the version 1 manifests of every earlier run.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A subclass that keeps one extra thing:** the kit's screen probe forgets its samples when a
  run clears them. blik's runs record the median capture time of every grab since the run
  started (T-076), so blik's `Probe` extends the kit's and keeps the (time, duration) of what
  it drops. Everything else is the kit's.
- **Manifest version 2:** the kit's field names (`tested`, `files_sha256`,
  `contender_versions`) replace blik's own (`blik`, `bench_files_sha256`, `viewer_versions`);
  nothing in blik reads those names, and `--diff` compares only the fields both versions share.

## Key files walked
- `bench/bench.py` - imports `bench_kit` (window, region, uinput, gpumem, rig) at the top; its
  copies of `find_node`, `focused_pid`, `grab`, `stats`, `ncc`, `Keys`, `Probe`, `gpu_mem`,
  `device_vram`, `owner_canaries` and the dead-canary check are gone; `Probe` is the kit's
  `RegionProbe` plus T-076's capture log; the end of a batch records the headless rig's load check.
- `bench/seed/blik*/blik/config.toml` - `[view] strip_detect = false`; `Bench.xdg` re-seeds on a
  changed seed (`seed_digest`).
- `bench/manifest.py` - a wrapper over `bench_kit.manifest`: blik's GPU / decode packages, each
  card's boot_vga and vbios, the DPM level at start and end (H-39), the build line, `--diff`.

Kept in bench.py, with the reason:
- `tree_usage` - the peak memory (VmHWM) of a process tree; the kit's `procstat` samples the
  current RSS / PSS, a different number.
- `workspace_windows` - windows per workspace; the kit's window list has no workspace.
- `blocks`, `prev_border`, `xwayland_pid`, the squares - blik's own measurements (D-120,
  D-122, D-123).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the kit's parts mean what bench.py's copies meant (read side by side: grab,
  stats, ncc, the probe loop and the GPU readers are the same code; the kit adds timeouts).
  **Would break if:** the kit changes a probe; bench.py now follows it, and `bench_kit.require`
  pins the minor version. **DESIGN bet:** D-115.
- **Assumed:** a run's capture times keyed by time (since the run's mark) equal the old count
  of captures since the mark. **Would break if:** a run lasts longer than the kit keeps samples
  (20000, about 140 s at 7 ms); no single run does.
- **Not tested here:** the uinput keyboard and the calibrate path (its toplevel count now reads the
  kit's window list) run only on DP-1 (the plan's step 7).

## The test run (2026-11-03)
`just bench-test` passes (squares, border, manifest, probetime selftests; everything compiles);
`ruff --select F` clean. B-38 (BENCHMARKS, section "T-055: bench.py on bench_kit's probes"): the same
blik through bench.py before and after, back to back at 03:17 with the other session's jobs
stopped: 0 flagged, PASS (window map 31.1 / 30.1 ms, image 88.6 / 87.4, probe capture 6.1 / 5.7).
`--diff` from a version 1 to a version 2 manifest prints no kernel, graphics or package change.

A first after batch at 03:08 ran at load1 16.9 and was thrown out (POSTMORTEM 2026-11-03). The
clean before batch doubled as a repeat check of B-37's forced dlopen2 pair: the window map and
blik's own stamps hold, the image time moved 7 ms with the probe's delay (B-37's note).

## DP-1 (the plan's step 7, the owner's go)
B-39: `--quick` puts blik's window map at 33.0 ms warm on DP-1, so T-016's bar (under 100 ms)
holds with D-214. The pics2 calibrate found 11 of 12 viewers; blik's window mapped but the probe
never saw the picture. Not T-055: since the strip view (0.6.41) blik opens a picture at least 3
times taller than wide and 3000 px tall fitted to its width (D-156), and pics2's first picture is
such a screenshot, while the bench places its probe squares on the whole picture fitted, as every
other viewer shows it. The bench's blik seeds now turn strip detection off.

That change exposed a second bench bug: a viewer's scratch config was seeded once (a bare
`.seeded` marker) and the scratch lives across batches, so a changed seed never reached the
viewer. `.seeded` now holds a digest of the seed and a changed seed is copied again. With both,
blik's calibrate passes headless and on DP-1 (map 35.2, image 69.7, next 26.7 ms).

Which sets it touches (counted 2026-11-03, height >= 3 x width and >= 3000 px): formats,
public-camera, public-formats and public-sizes hold no strip; public-strips holds 3 of 4 and pics2
its first picture. matrix.toml's t084-strips chunk (public-strips, blik against swayimg and qView)
recorded blik before the strip view; since 0.6.41 blik there showed the strip view, and with the
seed it measures the fitted picture again, like its first run and its controls. The strip view's
own checks are `just strip-test`, which sets its own config.

## How to verify
- `just bench-test` - squares, border, manifest and probetime selftests, everything compiles.
- `python -I bench/manifest.py --diff A.manifest.json B.manifest.json` across a version 1 and a
  version 2 manifest.
