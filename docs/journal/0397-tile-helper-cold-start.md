# 0397 - a tile helper's cold start: 0.12 s to its socket, the hangs not the shader cache (T-354, B-86)

- **Date:** 2026-11-24
- **Commits:** 8a88924 (the script), this entry's last commit (the results)
- **Tier:** 2 (a measuring script)
- **Decisions:** the plan's R12 (D-341)
- **Done when:** both times in BENCHMARKS as a B-n; under 12 s closes the row with the cause
  still unpinned (said); over 12 s opens a fix row.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
a media library organizer reported twice, on 0.6.113's first start after the upgrade, that blik's tile helpers wrote
nothing and opened no socket within a media library organizer's 12 s wait (and 15 s once). a media library organizer's own reruns on
bench_kit's headless sway opened the socket in 0.1 s, and 23 new mesa shader-cache entries were
written in that minute. So the suspect is the first start after an upgrade, when the GPU
driver's shader cache has nothing for the new binary.

`scripts/tile-coldstart.py` starts one helper the way a media library organizer starts a video list: `--tile-into`
with no tiles window yet, so the helper starts the window itself, and `--tile-view --keys=mpv
--tile-sound=all --image-display-duration=inf` with its own socket. It times from the helper's
start to its socket's first answer, and to its video playing. Cold runs get an empty
`MESA_SHADER_CACHE_DIR` and fresh scratch home folders each; warm runs reuse one shader cache
that the first warm run filled. The page cache is not dropped, which would need root.

## Key files walked
- `scripts/tile-coldstart.py` (NEW).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** an empty mesa shader cache is what an upgrade's first start meets. **Would break
  if:** the slow part is the page cache (the new binary and libraries read from disk), which this
  run cannot empty; then the cold numbers here stay low while the owner's first start is slow.

## The result (image_viewer_organizator:B-86)
On testpc, on 0.6.119's package, three cold and three warm starts:
- cold: the helper's socket answered at 0.123 s (median; max 0.125), the video played at
  0.185 s (median; the first run 0.279 s);
- warm: the socket at 0.123 s, playing at 0.182 s;
- every cold run filled its empty shader cache with 30 files, so the cold runs were cold.

An empty shader cache costs about 0.1 s once. That is a hundred times short of a media library organizer's 12 s, so it
is not the cause of the two hangs on 0.6.113's first start. By the row's done-when, T-354 closes
with the cause unpinned. What this run cannot reach: an empty page cache (blik and its
libraries read from disk after an upgrade, which needs root to drop), and a media library organizer's own start
sequence around the helper. If the hang comes back, a media library organizer's log of the helper's first stderr
lines (a media library organizer T-779) is the next evidence.

## How to verify
- `python -I ../bench_kit/tools/fleet.py run testpc --repo . --paths scripts,bench/mpv_ipc.py
  --dest bench/scratch/fleet-coldstart --ship
  "bench/scratch/pkg-0.6.119/usr/bin/blik=image_viewer_organizator/bench/bin/blik" --ship (the
  module and the clip the same way) -- sh -c 'BLIK="$PWD/bench/bin/blik" RUNS=3 python -I
  scripts/tile-coldstart.py'`: PASS, every socket within 12 s.
- `SELFTEST=1 python -I scripts/tile-coldstart.py`: the sleep guard passes on the script and
  fails on its planted sleeps (D-290).
