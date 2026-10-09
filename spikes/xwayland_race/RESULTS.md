# S15 - xwayland_race: results

**Verdict: FAIL (2026-10-09) for the lead.** The X11 viewers' hangs do not follow
Xwayland's lazy start or its idle exit. They followed the night's screen probe running
during the launch:
- **with that load:** 4 hangs in 124 launches;
- **without it:** 0 in 114, 64 of them while the machine ran at load ~10.

The bench's probe already pauses from each launch until the window maps (D-117, journal
0108), so a launch no longer runs under that load. T-058 checks this with a headless bench
batch of all twelve viewers (journal 0113).

## Environment
- Ryzen 9 9950X3D, RX 9070 XT. bench_kit 0.2.2 / 0.2.3 headless rig: sway 1.12, wlroots
  0.19.3, sway 3440x1440@175Hz on the display GPU. Nothing ran on the owner's display.
- xorg-xwayland 24.1.14, started by wlroots with `-terminate 10`. feh 3.13.1, nsxiv 34,
  pqiv 2.13.3. Each launch ran pinned to the 96 MB CCD (D-116), with no network.
- For runs 5 and 6 the owner's machine was busy: godot at ~500 % CPU, load1 7-11.

## Runs (`results/`)
| run | CSV | clients | grim load | keeper | launches | no window | lazy starts |
|---|---|---|---|---|---|---|---|
| 1 | `...-feh.csv` | feh | off | off | 50 | 0 | 50 |
| 2 | `...-feh-nsxiv-pqiv-load.csv` | all three | on | off | 24 | 1 (nsxiv) | 24 |
| 3 | `...-nsxiv-feh-pqiv-load-r3.csv` | all three | on | off | 40 | 2 (nsxiv, pqiv) | 40 |
| 4 | `...-keeper-killed-load.csv` | all three | on | lost after launch 1 | 60 | 1 (nsxiv, launch 1) | 59 |
| 6 | `...-nsxiv-pqiv-feh-noload.csv` | all three | off | off | 64 | 0 | 64 |

Run 5 (`--keeper alternate`) stopped after one launch: its keeper had exited, see below.
Its one-row CSV was deleted.

Map times, median by client, without the load / with it:

| client | without load | with load |
|---|---|---|
| feh | 54-62 ms | 71-80 ms |
| nsxiv | 64-69 ms | 70-86 ms |
| pqiv | 154-164 ms | 163-194 ms |

## Findings
- **Xwayland exits within 2 s of its last client,** although it is started with
  `-terminate 10`. Every launch, at every gap from 1 to 15 s, met a lazy start. S14's note
  ("about a second") holds.
- **A connection with no window does not keep it up.** The keeper, `xprop -root -spy`,
  exited with rc 1 after the first launch (runs 4 and 5): its X server was gone.
  - In run 4 it carried the rig token as well, and the kit's `stop_contender` sweeps token
    holders.
  - Run 5 had no token, so the server exit alone ended it.
  - Why Xwayland ignores such a client is UNVERIFIED. The likely reason is that it counts
    only clients with windows.
- **A hang looks like this:**
  - the client is alive and waits in `poll` (wchan `poll_schedule_timeout`), with 1 socket
    (nsxiv) or 3 (pqiv);
  - the rig sway's tree has no window at all, for 20 s.

  One of the four came with Xwayland already up (run 4, launch 1), so the lazy start is not
  needed.
- **The load is the common factor:** 4 of 124 with it, 0 of 114 without it.
  - Alone this is suggestive, not proof: one-sided Fisher p ~ 0.07.
  - The night had a much higher rate with the same load (DP-1 g80-warm: 17 of 63 X11
    launches; headless hl-g80-warm: 6 of 18), as did 2026-09-01. S15 does not explain that
    difference. The bench batch in journal 0113 is the test that counts.
- **Gap to the night's runs:** the night's bench also polled `get_tree` every 4 ms during
  the launch (`window_of`). S15 does the same in `has_window`, and S14 found that poll
  harmless.

## What did not hold
- **The lead:** an X client launched during the lazy start, or as Xwayland exits, loses its
  window. No hang happened in 114 launches without load, and every one of them was a lazy
  start.
- **The planned fix (an Xwayland keeper):** dropped. A window-less client cannot hold
  Xwayland, and the hangs do not need a lazy start.
