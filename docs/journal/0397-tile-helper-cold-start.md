# 0397 - a tile helper's first start, cold and warm, against a media library organizer's 12 s (T-354)

- **Date:** 2026-11-24
- **Commits:** (this)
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

## How to verify
- (filled when the run on testpc is in)
