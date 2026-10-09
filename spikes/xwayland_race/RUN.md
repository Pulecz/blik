# S15 - xwayland_race: why do the X11 viewers sometimes never show a window?

**Question (T-058, journal 0102):** in the night of 2026-10-09, feh, nsxiv and pqiv ended
in "no window within 20s" in 1-30 % of their runs, on both rigs. 2026-09-01 had the same.
They are the only contenders that run under Xwayland. sway starts its Xwayland lazily, at
the first X client, and wlroots passes it `-terminate`, so it exits some seconds after the
last X client has gone. The lead: an X viewer launched around that exit, or during the lazy
start, never gets its window.

**What it runs:** `run.py` on bench_kit's headless rig, so nothing appears on the owner's
display.
- One X viewer (feh by default; `--client nsxiv|pqiv`) is launched again and again, the way
  bench.py launches a contender:
  - pinned to the 96 MB CCD (D-116), with no network;
  - its own HOME and XDG dirs;
  - stopped by its own pid group.
- Each launch comes GAP seconds after the previous window was gone. The gaps run 2, 6, 8, 9,
  9.5, 10, 10.5, 11, 12 and 15 s, gap by gap inside each repetition, 5 repetitions.
- Per launch it records:
  - the rig Xwayland's pid before the launch (none = a lazy start) and when the window maps;
  - the map time, or "no window" after 20 s;
  - Xwayland's `-terminate` argument.
- `--keeper on` holds one X connection (`xprop -root -spy`: no window), meant to keep
  Xwayland from exiting; `alternate` holds it in odd repetitions only. It did not hold
  Xwayland (RESULTS.md).
- `--load` runs the night's screen probe for the whole run: `grim` captures of a 64x64
  region, back to back. Before D-117 the probe also ran during every launch.
- `--client feh,nsxiv,pqiv` makes the clients take turns, launch by launch.
- On "no window" it logs:
  - every window in the rig sway's tree (pid, app_id or class, shell);
  - the client's state, wait channel and socket count;
  - the X server's own top-level windows of that client and their map state (`xwininfo`).

## Commands (repo root)
```
python -I spikes/xwayland_race/run.py                       # run 1: feh, ~9 min, headless
python -I spikes/xwayland_race/run.py --load --client feh,nsxiv,pqiv \
    --gaps 1,4,10,15 --reps 10 --tag r3
python -I spikes/xwayland_race/run.py --client nsxiv,pqiv,feh \
    --gaps 1,4,10,15 --reps 16 --tag noload
python -I spikes/xwayland_race/run.py --report spikes/xwayland_race/results/<csv>
```
`--max-wait-s 0` skips the wait for load1 < 1.5, which is right when a run compares two
conditions under the same load.
No build: the spike is the runner alone, on the installed feh / nsxiv / pqiv and xorg-xprop.

## Verdict rule
- **PASS:** the failures (no window, or a map over 1 s) sit at the lazy start or at the idle
  exit, and the keeper run has none. Then bench.py keeps Xwayland up for a batch.
- **FAIL:** no failure in the run, or failures at every gap. Then the cause is elsewhere,
  and a headless bench batch with the failure logging (fc4f1e9) catches it in place.

Results: [RESULTS.md](RESULTS.md).
