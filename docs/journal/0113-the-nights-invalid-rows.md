# 0113 - The night's invalid rows: four causes, three fixes, one exclusion (T-058)

- **Date:** 2026-10-09
- **Commits:** fc4f1e9 (failure logging and screenshots), this commit (the fixes)
- **Tier:** 2
- **Decisions:** D-120 (the probe squares also hold image 2), D-121 (recorded exclusions,
  oculante's seed); D-117 is the X11 fix
- **Done when:** (T-058)
  - each failure has a found cause and a fix, or a recorded exclusion in bench/viewers.toml;
  - a calibrate on pics2 shows open and next for every viewer.

  **Met headless, except two items:**
  - XnViewMP's next on 50 -> 60 MP fails only on DP-1;
  - pqiv's next fails only headless (the known key problem, journal 0099).

  Both wait for a DP-1 check alongside H-43.

> Plain English for an owner who does not read Rust fluently.

## What + why
The night of 2026-10-09 (journal 0102) left four kinds of invalid rows. Each one costs N on
that metric, and two of them hid a whole viewer from a set. This session ran each one down
on the headless rig, with nothing on your display. The first tool was fc4f1e9: on a failed
detection the driver now saves a screenshot, and on "no window" it logs what sway shows.
Before that, no screen had ever been kept from a failure.

## The four, one by one
- **feh, nsxiv, pqiv: "no window within 20s"** (1-30 % of their runs, both rigs, also
  2026-09-01).
  - **Cause:** the screen probe running during the launch (spike S15, journal 0112):
    - with the night's probe load: 4 hangs in 124 launches;
    - without it: 0 in 114;
    - in a hang the viewer waits forever and sway shows no window.
  - The lead before the spike, Xwayland's lazy start, was wrong.
  - **Fix: D-117,** already in since journal 0108: the probe pauses from the launch until
    the window maps.
  - **Check:** the full twelve-viewer batch on g80-jpeg (10 runs + first run, headless,
    while your godot kept the load at 7-11) had 0 "no window" in 33 X11 launches. The
    night's rate would have given about 9.
- **oculante: "no image content"** (pics2 10 of 10, formats-jpeg 3 of 5).
  - **Cause, from the new screenshots:** oculante draws the picture about 86 % big and ~250
    px left of centre, as if the window were 2944x1220.
    - Its config (it lives under `XDG_DATA_HOME`, not config) says
      `fit_image_on_window_resize: false`.
    - So it fits the image once, to its first window size. When sway then tiles the window
      to the whole workspace, the picture stays where it was.
    - It is a race, so formats-jpeg failed only sometimes. pics2's narrow sliver missed the
      probe square every time.
  - **Fix (D-121):** a seed config with that setting `true`, of the same kind as qView's
    `windowresizemode=0`.
  - **Check:** pics2 open 4 of 4 (95-105 ms), formats-jpeg 7 of 7 (105-110 ms).
- **next never seen for imv, qView and feh on pics2.**
  - **Cause (known since 2026-09-01):** these viewers show the small second image 1:1. The
    probe square was chosen on image 1 only, and it sat on a flat patch of image 2.
  - **Fix: D-120.** `pick_regions` now scores each square on image 2 as well:
    - both images, fitted and scaled down only, as stored and EXIF-turned;
    - for squares that must move, also with the picture moved down 16 and 32 px.
  - **Why the shifts:** with the first version oculante's next failed. Its toolbar pushes
    the picture 18 px down, and the confirm square went from stddev 14.4 to 0.0.
  - **Effect:** only pics2's squares move. Every other matrix pair keeps the squares of
    every earlier batch (an offline check over all of them), so old and new numbers stay
    comparable.
- **XnViewMP, next never seen after the SVG pair, and on 50 -> 60 MP.**
  - **SVG, cause:** the screenshot after the key still shows "16/18 16-svg-big.svg". At a
    1.5 s dwell the key is lost while it still renders the 7207x7002 SVG. With a 6 s dwell,
    next took 1.1-1.7 s; space never worked.
  - **SVG, recorded exclusion (D-121):** `skip_next` in viewers.toml. The next row says why,
    as `valid=no`, and no key is sent.
  - **50 -> 60 MP:** not reproduced headless (next 510-531 ms, 3 of 3). The night's failures
    were on DP-1. Cause UNVERIFIED; the DP-1 check rides along with H-43.

## The pics2 calibrate (headless, all twelve)
Open and next, ms:

| viewer | open | next |
|---|---|---|
| blik | 116 | 30 |
| swayimg | 329 | 35 |
| oculante | 99 | 46 |
| nomacs | 251 | 28 |
| feh | 223 | 43 |
| xnviewmp | 224 | 38 |
| imv | 171 | 28 |
| loupe | 297 | 20 |
| qview | 173 | 29 |
| geeqie | 576 | 99 |
| pqiv | 227 | - |
| nsxiv | 171 | 43 |

pqiv's `space` never reaches it on the headless rig: journal 0099, known and outside T-058.
It worked on DP-1 the night before (next 28 ms on g80).

These runs went past the load gate (`--force`), with your godot busy. They prove that the
detection works, not how fast anything is: none of these numbers is published.

## Key files walked
- `bench/bench.py`:
  - `pick_regions` and `square_scores` / `renderings` (D-120);
  - `--selftest-squares`, in `just bench-test`;
  - `skip_next` in `run_open`;
  - `seed_into` in `xdg`;
  - `fail_shot` and the "no window" log (fc4f1e9).
- `bench/viewers.toml`: oculante (the seed, the stale X11 note gone), XnViewMP's
  `skip_next`, and the two keys documented in the header.
- `bench/seed/oculante/oculante/config.json`: oculante's own config with the one setting
  flipped.
- Evidence, `bench/results/2026-10-09-desktop-*-headless-t058diag*.csv` and
  `-t058verify.csv`:
  - `t058diag`: the failures reproduced;
  - `t058diag2`: oculante seeded, and XnViewMP at a 6 s dwell and with space;
  - `t058verify`: the pics2 calibrate, the g80 batch, the SVG skip.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** D-117 removed the X11 hangs. **Would break if:** a DP-1 batch (H-43's run, or
  H-45's parity runs) shows "no window" for feh, nsxiv or pqiv again. Then the next suspect
  is DP-1's real output; the new log line says what sway showed.
- **Assumed:** a downward shift of up to 32 px covers the viewers' own bars. **Would break
  if:** a viewer draws its picture off-centre some other way. The fail screenshot shows it
  at once now.
- **Assumed:** XnViewMP's 50 -> 60 MP failure on DP-1 is the same "still busy" key loss as
  the SVG. **UNVERIFIED** until the DP-1 check. **Refuted 2026-10-11 (journal 0114):** it
  shows image 2; the probe square is flat in its smaller picture.
- **Risk:** `skip_next` hides a viewer's next on that pair for good. The reason stays in
  every row, and BENCHMARKS lists it.

## How to verify
- `just bench-test`: compare and squares selftests, compile.
- Headless, no display:
  ```
  python -I bench/bench.py --rig headless --no-net --set pics2 --calibrate
  ```
  Every viewer but pqiv shows open and next.
- On DP-1, on your go (with H-43):
  ```
  python -I bench/bench.py --no-net --set pics2 --calibrate
  python -I bench/bench.py --no-net --set jpeg-sizes --first d-50mp.jpg --second e-60mp.jpg --viewers xnviewmp --runs 2 --next
  ```
