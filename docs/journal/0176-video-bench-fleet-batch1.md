# 0176 - The video bench on the fleet: batch 1's numbers, and the bench's own bugs

- **Date:** 2026-10-17
- **Commits:** (this) and the ones after it, listed at the end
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

## Key files walked
- `bench/video-bench.py`:
  - `SOCKS` - the short socket folder, removed at exit;
  - `STOP_AFTER`;
  - `preflight` - the new `socket` row;
  - `one_run` - the `track-list` check for audio;
  - `main` - the exit codes.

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
