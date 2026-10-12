# 0139 - H-50: your desktop is not T-061's trigger; the capture time follows uptime and swap

- **Date:** 2026-10-12
- **Commits:** this commit
- **Tier:** 2 (two bench result sets and their reading; no code)
- **Decisions:** none; T-061's lead re-ranked
- **Done when:** (H-50) the same 3-viewer DP-1 chunk run with your desktop as it was and then
  bare, the probe's capture times compared, a verdict against the rule written before the runs.

> Plain English for an owner who does not read Rust fluently.

## What + why
T-061: on DP-1 the bench's probe got slower between days, and every viewer's time rose with
it (journal 0122). The probe samples the screen with one whole `grim` run per sample, so a
slower capture adds to every open and next time. The first lead was the other programs on
your desktop. You lent DP-1 at 04:06 ("Let's do H-50 now"); the governor was `performance`
and swayidle was off already.
- **Run 1, the desktop as it was** (04:12): a browser (155 % of a core while the run waited for
  load to settle), a game client, nvtop, mpd, 67 terminals.
- **Run 2, bare** (04:21): you closed everything but the terminals ("foot terminals have to
  stay open, they are foot and not taking up gpu"): 63 foot windows, nothing else.

Both are `python -I bench/chunks.py --run t060-dp1 --only rel-A` (blik, swayimg, qView, 15
runs each, open and next), the files renamed to `2026-10-12-desktop-t061-as-is-rel-A.*` and
`...-t061-bare-rel-A.*` (the chunk runner writes the CSV under the run's own name; the second
run would have appended to the first).

The rule, written before the runs: bare at least 5 ms faster on the capture max (half the
7-10 ms drift) = the desktop is the trigger; less = ruled out.

## Result
- **Ruled out.** The median capture max (the longest of the last 50 captures, per run) was
  25.0 ms as it was and 24.0 ms bare: 1 ms. blik's next image 45.7 / 45.8 ms, its probe delay
  45.1 / 42.4 ms.
- **The day moved again, every viewer alike.** Against 2026-10-11 (t060 rel-A), today's
  medians, as it was / bare:

| viewer | open 10-11 | open today | next 10-11 | next today |
|---|---|---|---|---|
| blik | 163.0 | 174.6 / 171.2 | 36.7 | 45.9 / 46.0 |
| swayimg | 149.1 | 165.8 / 158.4 | 48.6 | 57.5 / 57.0 |
| qView | 116.2 | 124.3 / 121.3 | 35.8 | 42.3 / 41.8 |

- **What else changed between the days.** The same kernel (7.2.9), sway (1.12-4) and mesa
  (26.2.4); package changes outside graphics only (blik 0.6.25 -> 0.6.33, xapp added, a few
  tools). The run manifests show one thing that grows with the drift:

| run start | uptime | swap free (of 8191 MB) | capture max (blik's next) |
|---|---|---|---|
| 2026-10-09 01:06 | 0.34 d | 8191 | 13.0 ms (26.6) |
| 2026-10-11 11:11 | 2.76 d | 2151 | 18.0 ms (36.7) |
| 2026-10-12 04:12 | 3.47 d | 0 | 25.0 ms (45.7) |
| 2026-10-12 04:21 | 3.47 d | 22 | 24.0 ms (45.8) |

  The CPU was also 6-9 C warmer today (Tctl 66-69.5 against 60.5), and 63-67 terminals are
  open against 25 on 2026-10-09 (S16 measured 60 hidden clients headless at +0.8 ms, journal
  0119).

## The next lead (UNVERIFIED)
Something that builds up while the machine stays up: swap filling (sway's or grim's pages
swapped out and read back per capture), or the compositor's own state after 3.5 days. A
fresh boot separates it: the same chunk on DP-1 right after a reboot, same desktop. The rule,
written now: capture max 14 ms or less after the boot = uptime is the trigger, and the bench
gets a preflight line for uptime and swap; above 18 ms = not uptime, the leads left are the
card's clock state and the probe's own process start. A reboot is a system action, so it is
asked alone (H-61).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the longest of the last 50 captures stands for the capture that timed each
  picture (journal 0122 called it rough; it held as a ranking here: both runs, three viewers).
- **Assumed:** closing the browser and a game client emptied the desktop's GPU users; the terminals stayed.
  **Would break if:** a terminal ran something drawing (btop, nvtop were in the first run's
  top processes; btop in the second).
- **Risk:** three days, three points: uptime, swap and terminal count all rise together.
  Only a boot separates uptime from the terminal count (and S16 already put the count near
  +1 ms).

## How to verify
`python -I bench/probetime.py bench/results/2026-10-12-desktop-t061-as-is-rel-A.csv
bench/results/2026-10-12-desktop-t061-bare-rel-A.csv` prints 25.0 and 24.0; the manifests'
`start` blocks hold uptime, swap and temperature.
