# 0176 - The video bench on the fleet: batch 1's numbers, and the bench's own bugs

- **Date:** 2026-10-17
- **Commits:** `f849541` (sockets, exits, no-audio), `bdf728b` (judge, numbers)
- **Tier:** 2
- **Decisions:** D-190 (amended: yoga3050 refuses 4K)
- **Done when:** bench_kit's handoff of 2026-10-17 19:30 is applied: the sockets out of the repo
  with a preflight row, a run with no valid row exits 1, the six CSVs judged, T-126's baseline
  taken, yoga3050's 4K ruled (the owner: a recorded refusal).

> Plain English. bench_kit ran blik's video bench (journal 0174) on three of the owner's
> machines. The first try on two of them failed every run, because of a bug in blik's
> script. This entry fixes the script and reads the numbers of the second try.

## What + why
### The script's bugs, found by the fleet
- **The socket path.** Each player is driven over a socket file, and Linux caps such a
  path at 107 bytes. The script put the sockets inside the repo. In the kit's run folder
  that path is about 117 bytes, so all 960 runs on z20 and testpc failed, while each step
  still exited 0 and the preflight, which never opened a socket, passed. The kit reran
  under a shorter folder name. Now:
  - the sockets live in a short temporary folder (`$XDG_RUNTIME_DIR/vb-*`, else `/tmp`);
  - the preflight opens one there and fails with the path's length and the fix.
- **Exit codes.** A run where no row is valid now exits 1. A run whose first 4 runs all
  fail the same way stops at once with exit 1, since that error belongs to the box, not to
  a result. The kit had lost a night to the first case.
- **No audio, no A/V sync.** Two of the six sources (`v4k-kalem-boat`,
  `vhd-leningradskaya-aerial`) have no audio track (the kit's ffprobe). The script still
  read `avsync` and wrote an invalid row each time, which made up most of the invalid rows.
  A clip without an audio track now writes no A/V sync row.

### The numbers (batch 1, blik 0.6.45)
The full counts, medians and file paths are in BENCHMARKS.md ("Videos: blik against mpv")
and `bench/results/2026-10-17-videos-fleet.verdict.md`. In short:
- **testpc passes where it decodes in hardware:** 12 PASS and 12 BOTH-DROP in each
  condition. BOTH-DROP means mpv itself drops frames, so the box is the limit.
- **z20 and yoga3050 decode only H.264 in hardware.** Every other codec drops in both
  players. Every FAIL of the run is H.264 Full HD on these two boxes: blik drops 47-80 of
  719 frames where mpv drops none, and spends 7.5-16 points of a core more. That is T-126's
  baseline, and it is a real gap, not noise: desktop's +1-2 points become +15 on a weak CPU.
- **Seeks and first frames:** blik's seeks are 200-310 ms slower on testpc and z20, which
  confirms journal 0174's lead on other GPUs. blik's first frame is 2.6x mpv's on testpc
  (589 against 226 ms).
- **yoga3050's 4K is a recorded refusal** (the owner, D-190 amended: "it's ancient cpu, good
  test"). The kit saw an i915 GPU hang in mpv itself, so the box runs `vhd-*`. `--judge`
  reads the host from the CSV's name and prints its 4K clips as REFUSED with the reason. Any
  other clip of the set missing from a CSV prints NOT RUN.

## Key files walked
- `bench/video-bench.py`:
  - `SOCKS` - the short socket folder, removed at exit;
  - `STOP_AFTER`;
  - `preflight` - the new `socket` row;
  - `one_run` - the `track-list` check for audio;
  - `main` - the exit codes;
  - `judge` - REFUSED / NOT RUN and the first-frame and seek medians per player.

## Checks (headless, desktop)
- `--preflight`: the socket row passes at 36 bytes. With `XDG_RUNTIME_DIR` set to a deep
  folder it FAILs at 190 bytes, "AF_UNIX path too long", and exits 1.
- `--quick` with that deep folder: the run stopped after 4 runs, all "AF_UNIX path too
  long", and exited 1.
- `--quick` normally: 72 rows, 0 invalid, exit 0. One no-audio clip: 16 rows, 0 invalid,
  no A/V sync row.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 4 identical failures in a row are the box's, not the clip's. **Would break
  if:** the first clip alone is broken on a box; then the stop names its error, and the kit
  reruns without it (`--clips`).

## How to verify
```
python -I bench/video-bench.py --preflight --rig headless
XDG_RUNTIME_DIR=<a folder deeper than 100 bytes> python -I bench/video-bench.py --rig headless --quick   # stops, exit 1
```

## Report back
bench_kit's handoff is applied and deleted. `../bench_kit/image_viewer_organizator_handoff.md`
carries the commits, so the kit can drop the `bench-kit-v` unit name. It also carries the
counts, yoga3050's refusal (yoga3050 keeps `--clips 'vhd-*'`), and T-126's baseline.
