# 0134 - T-067 headless measurements: IPC ms (part 5)

- **Date:** 2026-10-12
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-131, D-139 (T-067's parts; the IPC timings from the owner's "hunt every ms")
- **Done when:** per measurement a method note in bench/README, its selftest, a first headless
  run, a BENCHMARKS table (TASKS T-067, agreed 2026-10-11)

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer plays pictures by talking to a viewer over a socket: it starts the viewer, sends the
playlist (`loadlist`), then `playlist-next` on each key. The owner asked to "hunt every ms" on
that path. `bench/ipc_time.py` drives blik and mpv exactly as a media library organizer does, in bench_kit's private
headless desktop, and times each command until the picture is on screen.

Two clocks, because neither alone is enough:
- **The screen:** a screenshot loop over a small square in the middle of the output. The first
  screenshot that changed after the command is the picture arriving. Fair to both programs,
  but only as fine as one screenshot (about 10 ms).
- **The program's own word:** blik prints `blik: showing` in the frame it uploads the picture;
  mpv sends a `playback-restart` event. Fine-grained, but each program says it at a different
  moment.

## Results (10 rounds, 16 MP camera JPEGs)
- First picture after `loadlist`: blik 95 ms on screen, mpv 124 ms (blik's own line 87 ms).
- Next picture: blik 11 ms on screen (2 ms its own word), mpv 63 ms. blik decodes the next
  picture before it is asked (prefetch); mpv decodes when asked.
- About 2 other cores were busy the whole run (another session's load, not marked). It falls
  on both programs alike; absolute numbers may read a little high.

The table: BENCHMARKS.md, "T-067: a media library organizer's commands to a picture on screen".

## Key files walked
- `bench/ipc_time.py` - `Conn` (the socket, every event timestamped), `Viewer` (the process and
  its output lines timestamped), `screen_after` (the first changed screenshot), `one` (a round).
- `bench/README.md` - the method note, "T-067: headless measurements".
- `bench/results/2026-10-12-t067-ipc.csv` - the CSV, with its manifest beside it.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the headless desktop shows the same ranks as DP-1. **Would break if:** the real
  screen's refresh (and sway's frame timing there) dominates; a DP-1 run with the owner's go
  checks it.
- **Assumed:** a 96 px square in the middle changes on every picture change. **Would break if:**
  two pictures share a flat middle; then the step reads no value and the CSV marks it invalid.
- **Assumed:** a media library organizer's argv as read on 2026-10-12. **Would break if:** a media library organizer changes its flags;
  the driver names its source file.

## How to verify
`python -I bench/ipc_time.py --selftest` (1 round, PASS when every step has both times);
`python -I bench/ipc_time.py` for the full run (about 2 minutes, headless).
