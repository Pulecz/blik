# 0114 - H-43's night: the repeat check fails on sway's titlebar, XnViewMP's square is flat

- **Date:** 2026-10-11
- **Commits:** this commit (results and docs only; no code)
- **Tier:** 2 (a bench night's results, as journal 0102; the fixes it proposes are T-060
  and T-058, the owner rules)
- **Decisions:** none new. D-117 holds on DP-1. Proposed: T-060 (its D-row once the owner
  rules).
- **Done when:** (H-43) the series ran unattended, and each result is folded in, sent to the
  kit, or proposed as a task.

> Plain English for an owner who does not read Rust fluently.

## What ran
One script, after the owner's "go night", started 05:58:28 and ended 08:57:32. Each step had
its own process group (`setsid`), its pid recorded, its own log. All four ended with exit
code 0. The logs and the script are in `~/tmp/bench-night-2026-10-11/`.

| step | start | end | load1 at start |
|---|---|---|---|
| reliability (DP-1) | 05:58:28 | 06:21:52 | 0.12 |
| t058-dp1 (DP-1) | 06:21:52 | 06:24:04 | 1.39 |
| parity day 1 (DP-1 + headless twins) | 06:24:04 | 07:04:47 | 1.57 |
| Unda's batch 2 (headless) | 07:04:47 | 08:57:32 | 1.16 |

The night took 3 hours, not the 6 planned: matrix.toml's per-chunk estimates are generous
(a 10 min chunk ran in 4-5 min).

**For Unda's session** (its handoff asked for this line): Unda's batch 2 exited with code 0,
ran 07:04:47 - 08:57:32, logged to `~/tmp/bench-night-2026-10-11/unda.log`, and started at
load1 1.16 (under 1.5 at once, no wait). Its 156 of 156 runs wrote
`../music_player/bench/results/2026-10-11-desktop.*`, left untracked for unda's session.

## Reliability: A vs C PASS, A vs B FAIL - and why
The repeat check runs the same chunk three times (A, B right after, C after a 10 min pause).
A vs C passed (0 of 31 rows flagged). A vs B failed on two rows, both qView: the time until
its window appears (`open_t_map`) went 35.2 -> 48.3 ms, and `open_t_change` 48.4 -> 54.5 ms.
blik's rows did not flag. D-117 holds: blik's open-to-pixels is 157-162 ms (222 ms on
2026-10-09, before D-117 and D-118), with no bimodal start.

**The cause: a titlebar.** Every run logs the size sway gave the window. On DP-1 it is
either 3440x1416 or 3440x1385, 31 px shorter. sway-ipc(7) says a window's `rect` leaves out
the window decorations, so 1385 is a window with sway's titlebar. Your sway config has no
`default_border` line, which means `normal`: a titlebar in `pango:monospace 12`, 31 px. The
kit's headless sway sets `default_border none` (bench_kit `conf/sway-bench.conf`), and no
headless window was ever 1385. Whether a DP-1 window gets the titlebar depends on the app,
and on the run:

| viewer | windows with a titlebar (p-g80, 20 runs) | map without / with, ms |
|---|---|---|
| feh | 20 | - / 117 |
| oculante | 18 | 62 / 67 |
| pqiv | 15 | 175 / 183 |
| nsxiv | 14 of 19 | 83 / 90 |
| qView | 11 | 37 / 50 |
| imv | 9 | 48 / 53 |
| blik | 5 | 54 / 61 |
| swayimg, loupe, nomacs, XnViewMP | 0 | - |
| geeqie | 0 (fullscreen in 11 runs: 3440x1440) | - |

Why one app gets it always, another never and a third in some runs is UNVERIFIED (lead:
whether, and how early, the app asks sway to draw its decorations). With the titlebar the
window appears 5-14 ms later. The image itself barely moves (blik 160 -> 167, qView 117 ->
117). qView had a titlebar in 4 of 15 runs in A and 11 of 15 in B; that mix is the FAIL.
The same finding settles BENCHMARKS's "GL's window is 3440x1385 (unexplained)" from
2026-09-01.

**Proposed fix (T-060, the owner rules):** DP-1 bench windows without a titlebar, like the
headless rig. The bench sets `swaymsg default_border none` at start and restores `normal`
at exit. That changes your live sway for the length of a run: a window you open meanwhile
has no titlebar. `for_window [workspace="^bench$"] border none` would not touch your
windows, but it acts after the window maps, too late for the first frame. The 2026-10-09
and 2026-10-11 DP-1 window-appears times carry the titlebar; no baseline is published yet
(T-054), so changing now costs nothing.

## T-058's two DP-1 checks
- **pics2 calibrate, all twelve viewers:** open and next valid for every one on DP-1 too
  (D-120's squares moved as they did headless). pqiv's next works here (28 ms). T-058's
  pics2 condition is met on both rigs.
- **XnViewMP, 50 -> 60 MP, next:** 3 of 3 "no change within 10s" again. The failure
  screenshot shows `5/9 e-60mp.jpg`: XnViewMP did show image 2. Journal 0113's assumption
  (the key is lost while it is busy) is wrong.
  - **Cause:** the probe square holds content in the bench's model of the screen (the
    picture fitted into the whole 3440x1416 window: stddev 34.6 in image 2). XnViewMP's
    menu, toolbar, tabs and status bar leave the picture about 3440x1266, so the picture is
    smaller and shifted. There the same square falls on a nearly flat patch of image 2:
    stddev 6.4-10.6 for chrome sizes within +-25 px, against `STDDEV_TH` 8.0. The probe
    only counts a square as "a picture" above 8.0.
  - Headless it passed (journal 0113): a few pixels of different chrome are enough to cross
    the threshold. UNVERIFIED in detail (no headless screenshot of that run).
  - **Fix options (T-058, the owner rules):**
    - (a) a recorded exclusion, `skip_next = { "d-50mp.jpg" = "..." }` (D-121);
    - (b) D-120's square choice also renders each picture into a window with ~150 px of
      chrome, so a square that is flat there moves. Before any code, an offline check that
      no other pair's squares move (as journal 0113 did), so old numbers stay comparable.
    - Recommended: (b) if the check shows no other square moves, else (a).

## Parity day 1, a preview with the kit's tool
`tools/parity.py` on the three twins, `--skip open_ncc_fit,idle_vram_dev_delta`. Its
usage line shows `A.csv -- B.csv [A2.csv -- B2.csv ...]`. In fact every group needs a `--`
(`A1 -- B1 -- A2 -- B2`); the first call pooled the wrong files. Told to the kit.
- **PASS:** all twelve of blik's own timers (decode, upload, wgpu, window, first frame and
  the rest), idle CPU, GTT and VRAM.
- **FAIL:** every window-level metric, for most viewers.
  - `next_t_image` is faster headless for all twelve: blik 37.7 -> 21.9 ms, qView -24 %,
    loupe -35 %, swayimg -13 %. Next opens no window, so the titlebar does not explain
    this. The DP-1 display path does.
  - `open_t_map` / `open_t_change` / `open_t_image` move both ways. The X11 viewers are
    slower headless (feh's image +17 %, pqiv +10 %), and qView's map is faster headless
    (50 -> 34 ms, the titlebar).
  - `idle_rss`: swayimg +13 %.
- **Reading:** headless can stand in for blik's internal timers, not for window-level
  times. One day is a preview; the kit's D-015 rules after two. Day 2 cannot turn one flag
  into a PASS, so the kit is asked whether it still wants it (H-45 is on hold).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 1385 is sway's titlebar. Evidence: sway-ipc(7) on `rect`; headless
  (`default_border none`) never 1385. **Would break if:** a DP-1 run with `default_border
  none` still shows 1385. **DESIGN bet:** T-060 (proposed).
- **Assumed:** XnViewMP's picture area is about 3440x1266 at y 122, read off the failure
  screenshot (+-10 px). **Would break if:** a chrome-aware square still misses its next.
- **Risk:** T-060 changes the owner's live sway during a run; a crashed bench leaves new
  windows without titlebars until `swaymsg default_border normal`.
- **Risk:** the parity preview mixes the titlebar into the DP-1 window times; a parity day
  after T-060 would read cleaner.

## How to verify
```
grep -c 'rect=3440x1385' bench/results/2026-10-11-desktop-reliability-rel-B.csv
grep -c 'rect=3440x1385' bench/results/2026-10-11-desktop-headless-parity-hl-p-g80.csv
sed -n '/rel-AvB/,/flagged ->/p' bench/results/reliability.verdict.md | grep '^FLAG'
grep -n 'default_border' ../bench_kit/bench_kit/conf/sway-bench.conf ~/.config/sway/config
```
The first prints a count above 0, the second 0. The third prints qView's two rows. The
fourth prints only the kit's `default_border none`.
