# 0142 - H-61: after a reboot the probe is fast again; T-061's drift builds up with uptime

- **Date:** 2026-10-12
- **Commits:** this commit
- **Tier:** 2 (a bench result set and its reading; no code)
- **Decisions:** none; T-061's cause narrowed to what a reboot clears
- **Done when:** (H-61) the same 3-viewer DP-1 chunk right after a reboot, its capture max judged
  by the rule written in journal 0139 before the run.

> Plain English for an owner who does not read Rust fluently.

## What + why
H-50 (journal 0139) ruled your open programs out and found the probe's capture time following
how long the machine had been up. You rebooted at about 10:06, set the governor to
`performance`, stopped swayidle and said "go"; the chunk ran at 10:12, 5 minutes after the boot,
with one terminal and this session open. It is the same chunk as H-50's (`t060-dp1 rel-A`: blik,
swayimg, qView, 15 runs each), its files renamed to `2026-10-12-desktop-t061-boot-rel-A.*`. This
run also recorded the graphics card's load (bench_kit 0.2.10's gpuload, 257841d).

The rule: capture max 14 ms or less after the boot = uptime is the trigger; above 18 ms = not.

## Result
- **Uptime is the trigger: 13.0 ms.** The probe's median capture max went back to the 2026-10-09
  value, and every viewer with it:

| run | uptime | swap free | terminals | capture max | blik next | swayimg next | qView next |
|---|---|---|---|---|---|---|---|
| 2026-10-09 01:06 | 0.34 d | 8191 MB | 23 | 13.0 | 24.9 | 44.8 | 31.2 |
| 2026-10-11 11:11 | 2.76 d | 2151 MB | 61 | 18.0 | 36.7 | 48.6 | 35.8 |
| 2026-10-12 04:12 (as it was) | 3.47 d | 0 | 67 | 25.0 | 45.9 | 57.5 | 42.3 |
| 2026-10-12 04:21 (bare) | 3.47 d | 22 MB | 63 | 24.0 | 46.0 | 57.0 | 41.8 |
| 2026-10-12 10:12 (after the boot) | 0.00 d | 8191 MB | 1 | 13.0 | 27.1 | 41.4 | 30.6 |

  (ms; the next columns are medians over the run, the capture max as `bench/probetime.py` prints
  it.) Opens moved the same way: blik's open 174.6 -> 150.8 ms, swayimg's 165.8 -> 147.2.
- **Not the terminals:** 23 terminals on 2026-10-09 gave the same 13 ms as one terminal today, and
  S16 measured 60 hidden clients at +0.8 ms (journal 0119).
- **Not the temperature:** 2026-10-11 ran at Tctl 60.5 C, the same as both 13 ms runs (59.5,
  59.75), and was already at 18 ms.
- **The graphics card:** no other program used it during the run (foreign 0.00); the card was 12 %
  busy with the bench's own drawing and sway (sway's share cannot be attributed, it hides its
  file handles). Its memory in use was 289 MiB, against 853 MiB at 05:31 before the reboot (the
  earlier session's 63 terminals and its programs).

## What it means
The drift is something a reboot clears and that builds up over days: the swap filling (it was
full at 3.5 days), the compositor's own state after days of windows, or the graphics memory
in use. One boot cannot tell those apart, and for the bench it does not need to: **DP-1 numbers
are comparable only within the same uptime band.** A run on a machine up for days measures
5-10 ms slower on every viewer, the probe included.

Next (proposed to you): the bench records uptime and swap already (the manifest); a preflight
line that warns when uptime is over a day or swap is in use, so a compare refuses to mix
bands (a bench_kit handoff, since the kit owns the preflight); and T-061's remaining done-when,
the DP-1 repeat check (rel-A, rel-B, then rel-C after 10 minutes), run on a fresh boot.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one fresh-boot run stands for "after a boot". **Would break if:** the next fresh
  boot measures 18 ms; then the reboot only coincided with the drop.
- **Assumed:** the capture max ranks runs (journal 0122 called it a rough stand-in; it ranked
  all five runs the same way as every viewer's next time did).
- **Risk:** the build-up can start within hours; the 2026-10-09 run at 0.34 days was already
  13 ms, so a band of "under a day" is a guess until a run between 0.5 and 2 days is in.

## How to verify
`python -I bench/probetime.py bench/results/2026-10-12-desktop-t061-boot-rel-A.csv` prints 13.0;
the manifest's `start.uptime_s`, `start.mem_mb.SwapFree` and `end.gpuload`.
