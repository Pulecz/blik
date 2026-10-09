# 0112 - Spike S15: X11 viewers lose windows under the probe's load, not lazy Xwayland

- **Date:** 2026-10-09
- **Commits:** this commit (`spikes/xwayland_race/`: the runner, RUN.md, RESULTS.md, the
  CSVs)
- **Tier:** spike (S15, Verdict FAIL for its lead)
- **Decisions:** none. The planned fix, an Xwayland keeper, is dropped (below).
- **Done when:** (RUN.md) the failures sit at the lazy start or the idle exit, and the
  keeper run has none. **Not met:** the lead is wrong. The finding is below.

> Plain English for an owner who does not read Rust fluently.

## What + why
In the night of 2026-10-09, feh, nsxiv and pqiv sometimes started and never showed a window
("no window within 20s"). 2026-09-01 had the same. They are the three viewers that run
under Xwayland, the X11 server sway starts on demand.
- **The lead:** sway's Xwayland is lazy. It starts at the first X program and exits soon
  after the last one. An X viewer launched just as it starts or exits might lose its
  window.
- **The spike:** a runner on the headless rig. It launches one X viewer after another, at
  gaps from 1 to 15 s, the way the bench does. It records whether Xwayland had to start,
  the time to the window, and, on a hang, what sway and the X server show.

## What happened
- **The lead is wrong.**
  - Xwayland exits within 2 s of its last client. So every one of the 114 launches without
    load met a lazy start.
  - None of them hung, not even the 64 made while your godot kept the machine at load ~10.
- **Hangs came only with the night's screen probe running** (grim copies back to back): 4
  in 124 launches.
  - Each time the viewer was alive, waiting in `poll`, and sway had no window at all.
  - One hang came with Xwayland already running, so a lazy start is not needed for it.
- **The probe no longer runs during a launch:** since D-117 it pauses from the launch until
  the window maps. The bench as it is now should therefore not hang these viewers. Journal
  0113 checks that with a full headless batch.
- **The keeper idea failed too.** One X connection with no window (`xprop -root -spy`) does
  not keep Xwayland alive: the server exited under it. That fix is dropped.
- **A runner bug on the way:** in its first keeper run, the keeper carried the rig's token,
  and the kit's `stop_contender` sweeps every process that carries it. The CSV says so in
  its name (`-keeper-killed-`).
- **Your terminals:** 11 of 48 canaries (8 foot, 3 claude) were gone after run 1, and a few
  more after later runs.
  - Two new Claude sessions started during that run, and the sway journal shows your own
    Xwayland starting at 12:39 and 12:40, so you were busy.
  - The runner stops only pids it started, plus processes that carry the rig token. The
    kit's `rig.py` is unchanged since 0.2.2.
  - The runner kills nothing else, but I cannot prove the closes were yours. Tell me if
    they were not.

## Key files walked
- `spikes/xwayland_race/run.py`:
  - `one_launch`: a bench-style contender launch, then `has_window` polls until the window
    maps;
  - `xwayland` finds the rig's Xwayland by its display argument;
  - on a hang, `windows`, `proc_state` and `x_side` log what sway, `/proc` and the X server
    see;
  - `GrimLoop` is the night's probe.
- `RESULTS.md`: every run, its CSV, the numbers.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the probe's load during the launch is what hangs the X viewers. **Would
  break if:** the full headless batch with the paused probe (journal 0113) still shows "no
  window" for feh, nsxiv or pqiv. Then the next suspects are the 12-viewer round itself, or
  DP-1's real output.
- **Assumed:** S15's low rate with load (3 %, against the night's ~27 % on DP-1 and 33 %
  headless) comes from the missing parts of a bench round, not from a different cause.
  **UNVERIFIED:** S15 does not explain that gap.
- **Assumed:** Xwayland ignores window-less clients when it decides to exit. **UNVERIFIED:**
  only what was seen (the keeper's server went away).

## How to verify
- For each CSV, `python -I spikes/xwayland_race/run.py --report <csv>` prints the tables
  in RESULTS.md.
- RUN.md has the commands of the runs.
