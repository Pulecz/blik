# 0398 - 0.6.120 built and checked; h163 folded into h164 (D-341 batch F)

- **Date:** 2026-11-24
- **Commits:** 205cfee (the bump), 67d14da (the fuzz lock), 8db3f75 (H-164, the replay's names),
  this entry's commit (the results)
- **Tier:** 1 (a release)
- **Decisions:** D-341 R13 (a batch never waits for the previous owner test), D-297, D-352
- **Done when:** the package built with its check(); installed-test green on it; h164's routes,
  the scripted one and a minimal one, CHECK ok on it; the owner's h164 and the tag still to come.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.120 carries batch F, the video S rows of the plan:
- blik's list follows the core's own load in a video's first moments, as uosc's prev / next do
  on a one-entry playlist (T-353, D-352, journal 0396);
- the right click on a view tile under `--keys=mpv`, now a suite check (T-352, journal 0395);
- a tile helper's cold start measured on testpc, 0.12 s to its socket (T-354, B-86, journal
  0397); no code.

0.6.119 was built but never installed, so its owner test h163 moves into h164 unchanged (R13).
Batch F adds no owner step: T-353's race lasts milliseconds after a video starts, which no hand
hits on purpose, and its check runs headless with a script that decides the race. 0.6.119 stays
untagged.

The first build stopped on a full disk (`No space left on device`, the root filesystem at 100 %;
this repo held 46 GB of it, the rest is outside this session). The dev build's 38 GB in target/
went (`cargo clean`, plan step 32's work done early), and the second build passed.

## Key files walked
- `h164.sh` (gitignored), H-164 in TODO_human.md; `scripts/route-replay.py` names h164.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** batch F changes nothing an owner step sees in h163's routes. **Would break if:**
  the stray check fires in an ordinary riffle; then a video step of h164 shows the wrong file's
  title. The riffle, keys and slideshow parts on testpc showed no stray (journal 0396).
  **DESIGN bet:** D-352.

## How to verify
- `just build`: check() 747 passed; namcap lists the known ld-linux note and the dlopened
  libraries. The extraction holds usr/bin/blik (sha256 59170fdb0c738168...) and
  usr/lib/blik/libblik_jxl.so (2d00e8534f0aa8ee...).
- `BLIK=bench/scratch/pkg-0.6.120/usr/bin/blik python -I scripts/route-replay.py` here, after
  rig-preflight: 113 of 113 (route A in h164's order, and the minimal routes B, B2, B3).
- installed-test on 0.6.120 on testpc through the fleet (`sh scripts/fleet-installed-test.sh
  bench/scratch/pkg-0.6.120/usr/bin/blik testpc "chrome dialog video plugin ipc compare
  collage"`), 425 s by the clock, the suites 396 s of their 437 s:
  - ipc 266 of 266, plugin 151 of 151 plus its 23 timing checks, collage 58 of 58 plus 1,
    dialog 32 of 32, compare 78 of 78.
  - video: 453 of 454, T-353's six checks among the passes; clipsync's h129 2c FAILs as on
    0.6.119, 0.6.117 and 0.6.113, the same signature `(('0', 48, True), 2, [1])` (T-359).
  - chrome: 112 of 114 and 45 s against its 35. The grid's shift+click was taken as a plain
    click, and the `1` after it moved one file, not three. The waits at the FAIL ran the suite
    past its budget. Rerun alone on the same package: 114 of 114 in 30 s. A race of T-329's
    check, not of batch F, which changed no grid or mark code: T-360 (S), its cause not pinned.
  - The tag waits on T-359 and on the owner's y.
- After the owner's install: `sha256sum /usr/bin/blik /usr/lib/blik/libblik_jxl.so` against the
  extraction's hashes above.
