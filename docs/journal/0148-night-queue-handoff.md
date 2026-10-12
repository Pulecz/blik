# 0148 - T-054 and O-1 run 3 handed to bench_kit's night queue

- **Date:** 2026-10-12
- **Commits:** this commit (the matrix runs); the handoff
  `../bench_kit/image_viewer_organizator_handoff.md`
- **Tier:** 2 (bench configuration)
- **Decisions:** D-152 (blik + two controls until the release; overnight runs are
  bench_kit's), D-153 (CC0 sets), bench_kit:D-031 (O-1 run 3)
- **Done when:** the two runs exist in `bench/matrix.toml` and the kit has the steps to
  queue them.

> Plain English for an owner who does not read Rust fluently.

## What + why
You: "T-054: So yet another '3h' benchmark, that will have to run overnight, bench_kit will
run multiple benchmarks so hand it off there". bench_kit's night queue starts each project's
command from its own folder, one after another, holding the box for the whole night. blik
now gives it two runs:
- **`parity3`**: the kit's O-1 run 3 (bench_kit:D-031, your "Ask blik for a re-run, then
  close it for good"): parity's chunks once more on a fresh boot, under their own name so
  the kit's compare does not pool day 1 or day 2.
- **`baseline-public`** (T-054): the repeat check first, then blik with swayimg and qView
  over the CC0 sets: camera warm, cold, idle, occluded and panel idle; 12 to 155 MP; every
  format; the gallery. 20 chunks.

T-067: parts 1 (riffle with the key held) and 3 (the cull loop) have no bench mode yet; they
are blik work first, then a later handoff. Part 4 (your NAS folder) is run with you, not
queued.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the kit's queue holds the box all night, so blik's runs meet no other
  project's load; the in-run monitor records any.
- **Assumed:** the night starts on a fresh boot (journal 0142); the bench warns otherwise.
- **Risk:** `baseline-public` needs the CC0 sets built; until then its chunks fail at the
  set check (`--keep-going` records it).

## How to verify
`python -I bench/chunks.py --status parity3`; `python -I bench/chunks.py --status
baseline-public`.
