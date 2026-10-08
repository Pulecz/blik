# 0097 - The bench in chunks, a full rig manifest, and a compare tool (T-054, D-113)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-113, D-063, D-114
- **Done when:**
  - the tools (manifest, chunk runner, compare) are built, with a compare self-test;
  - the reliability pass PASSES before any baseline chunk;
  - the baseline in ~30 min chunks follows in later sessions (T-054).

> Plain English for an owner who does not read Rust fluently.

## What + why
The full bench takes 3-4 hours and must not be one block. The owner asked for (2026-10-08):
1. a test pass that proves the numbers are reliable;
2. a baseline in ~30 minute chunks with pauses;
3. after the audit and other work, "post" numbers to set against the baseline.

blik will live for years, so each run must say exactly what machine state it measured.

Three tools:
- **`bench/manifest.py`:** bench.py now writes a rig manifest next to every CSV
  (`<csv>.manifest.json` + `<csv>.packages.txt`, both tracked):
  - **Kernel:** the running AND the installed kernel, with a mismatch flag; the kernel command
    line (root UUID redacted); the microcode.
  - **CPU:** governor, EPP, driver, boost.
  - **Machine state, at start and end:** RAM and swap, load, uptime, CPU temperatures; the
    top-10 CPU users over one second, by name only (an argument can be a private path).
  - **Graphics and display:** GPU and driver packages (mesa, Vulkan, every linux-firmware
    split), the display mode and adaptive sync; the open windows counted per app.
  - **blik:** describe, HEAD, the last five commits, a dirty check, the binary's sha256 and
    build features, rustc.
  - **The bench itself:** sha256 of bench.py, viewers.toml, SET.toml and SOURCES.toml; the
    command line; every viewer's version.
  - **The full `pacman -Q` list** (3374 packages), with its sha256 in the JSON.
- **`bench/chunks.py` + `bench/matrix.toml`:** named runs, each a list of chunks; one chunk =
  one bench.py call with its own CSV and manifest. Before every chunk it refuses, printing the
  fix, unless:
  - the governor is `performance` (the owner runs `sudo cpupower frequency-set -g
    performance`; owner ruling 2026-10-08);
  - the running kernel is the installed one;
  - load1 is under 1.5 (it waits up to 5 minutes);
  - DP-1 is at 3440x1440;
  - no other bench runs.

  A state file records the finished chunks, so a crashed chunk reruns alone. At the end it
  prints the line that puts `powersave` back.
- **`bench/compare.py A.csv -- B.csv`:**
  - Per viewer, condition and metric: N, median, IQR and p95 on each side, and the
    difference.
  - It FLAGS a difference over max(5 %, 3 ms); CPU % uses a 0.5-point floor, since idle sits
    near 0. A row needs N >= 5 on both sides.
  - The control viewers (swayimg, qView) show how far the rig itself moved.
  - It lists what changed between the two manifests.
  - `--selftest`: two draws of the same numbers give 0 flags; blik +30 ms gives 1.

## The reliability pass (run `reliability`, chunks A, B, C)
- Each chunk: g80-jpeg, blik + swayimg + qView, warm N=15, next, idle; about 12 minutes.
- B runs right after A; C runs after a 10-minute pause, which separates warm-up drift from
  noise.
- **PASS:** compare.py A vs B and A vs C flag nothing, and blik's probe delta (the camera-side
  open time minus blik's own stamp) moves by under 5 ms.
- **Not run yet:** the rig first needs a reboot (running kernel 7.2.7, installed 7.2.8) and the
  `performance` governor (H-34). The verdict lands here.

## Things the first manifest showed (2026-10-08, before the pass)
- **99 windows open:** 80 foot, 14 of a browser, 5 other programs.
  Over one second the busiest were sshfs 9 %, the agent 8 %, `ds` 6 %, a screen recorder 3 %.
- **Swap nearly full:** 81 MB free of 8 GB, with 41 GB of RAM available.
- **Governor `powersave` with EPP `balance_performance`** (amd-pstate-epp), boost on.

None of this blocks a run, but it is exactly what the manifest exists to show next to the
numbers.

## The baseline (run `baseline-0.6.24`, a DRAFT in matrix.toml)
11 chunks, about 170 minutes:
- g80-jpeg warm N=20 + next;
- g80-jpeg file-cold + idle / occluded / zoom;
- pics2;
- jpeg-sizes;
- six formats pairs (JPEG / PNG, WebP lossless / AVIF, HEIC / JXL, two GIFs, SVGs, SVG / 96 MP
  PNG);
- the 10,000-file gallery + panel-idle.

The sizes are re-estimated from the reliability pass's real minutes. Full-cold is left out
(owner, 2026-10-08).

## Key files walked
- `bench/manifest.py`, `bench/chunks.py`, `bench/compare.py`, `bench/matrix.toml` (new).
- `bench/bench.py`: `main` captures the manifest at the start and end and writes it beside the
  CSV.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** max(5 %, 3 ms) is the right bar. **Would break if:** the rig's own spread is
  wider, and the pass then FAILS on noise alone. That is a finding, not a reason to widen the
  bar: the noise source gets found first. **DESIGN bet:** D-113.
- **Assumed:** swayimg and qView stay stable over years. **Would break if:** they change
  between runs. Their versions are in every manifest, and the drift line shows it.
- **Assumed:** process names and app_ids are not private. **Would break if:** a window title or
  argument held a name or path; only names and app_ids are recorded, never titles or
  arguments.

## How to verify
- `python -I bench/compare.py --selftest`.
- `python -I bench/manifest.py`: prints the rig now.
- `python -I bench/chunks.py --status reliability`.
