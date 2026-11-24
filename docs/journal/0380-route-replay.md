# 0380 - the owner test's routes replayed by a kept script (0.6.114)

- **Date:** 2026-11-24
- **Commits:** this entry's commit
- **Tier:** 2 (a new test script)
- **Decisions:** D-096, D-297, D-290
- **Done when:** h159.sh's route and a minimal route both replayed headless on the 0.6.114
  package's binary, both green.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The rule since H-110's false FAILs: before an owner test goes out, its key route and a minimal
route are replayed headless on the package. Earlier replays were scripts thrown away after
use. `scripts/route-replay.py` keeps one in the repo, so the fleet can run it on testpc (the
fleet ships committed scripts only); the next owner test replaces its two routes.
- **Route A** follows h159.sh: marks, the time order with stars and alt+f, the view per
  picture, an edit copy. **Route B** presses each feature's key once in another order, in one
  start.
- **satty is a stand-in.** A two-line `sh` script waits on a FIFO and saves when the replay
  writes to it, so the replay checks blik's part (the copy, its reload) and the owner checks
  satty's.

## What the replay found (before the owner ran anything)
- **`+` is unbound on a US layout.** egui reports US `+` as the `+` key with shift held, and
  the default keys bind `+` without shift. blik only ignores the shift on `?`, `{` and `}`. So
  h159's "press + three times" would have done nothing on the owner's keyboard. h159 says `=`
  (the same key, unshifted) now; the fix is T-357.
- **A folder opens where it was left.** blik resumes a folder at its last picture (T-012). h159's
  step 2 ends on d-2017-09, so step 3 would have opened there while the script said a-2018. Each
  step now opens `pics/a-2018.jpg` itself.
- Three presses of `=` zoom 1.33x (944 -> 1256 px half width), so the replay's "zoomed" bar is
  1.2x, not the 1.5x it first guessed.

## Key files walked
- `scripts/route-replay.py` - the routes, a `Run` per blik start (keys only while it has the
  focus, positions read over the socket, grid clicks placed from blik's own layout lines).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner's keyboard sends what the kit's virtual keyboard sends for `=`, `m`,
  alt+f and the arrows. **Would break if:** the owner's layout changes; then the route's keys
  differ from the owner's. **DESIGN bet:** D-096.
- **Assumed:** h159.sh and route A stay in step by hand. **Would break if:** one is edited without
  the other; the replay would pass a route the owner never runs. **DESIGN bet:** D-297.

## How to verify
- `BLIK=bench/scratch/pkg-0.6.114/usr/bin/blik python -I scripts/route-replay.py`: 28/28 checks
  PASS on this PC's headless rig, 2026-11-24.
