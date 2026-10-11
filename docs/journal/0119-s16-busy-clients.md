# 0119 - Spike S16: busy clients do not explain the DP-1 drift; one refresh does

- **Date:** 2026-10-11
- **Commits:** this commit (spike only; no app or bench code)
- **Tier:** 3 (spike S16)
- **Decisions:** none. T-061's leads are re-ranked.
- **Done when:** (S16) RESULTS.md has a verdict, and T-061 says what is tested next.

> Plain English for an owner who does not read Rust fluently.

## What + why
You asked whether T-061 could run without DP-1. The drift itself only showed on DP-1. Its
first lead could be tested headless, though: your desktop had 62 open windows on
2026-10-11 against 26 on 2026-10-09, mostly foot terminals, and the kit's headless sway has
none. Spike S16 put 60 busy terminals on a hidden workspace of the headless sway, each
printing and changing its title every 50 ms. It then ran the repeat check's three viewers
with and without them, twice each. All four runs exited 0 and left no client behind.

## Result (`spikes/busy_clients/RESULTS.md`): FAIL for the lead
- **Busy clients:** with 60 clients, blik's probe delay went 23.6 -> 24.4 ms, and no row
  of the compare flagged. That is a tenth of the 8-10 ms to explain.
- **But the control failed too:** two runs with no clients differed. blik's next image
  went 22.0 -> 26.3 ms between two identical runs 5 minutes apart. By the rule written
  before the run, that makes S16 inconclusive. The values show why it failed.
- **Two modes, one refresh apart.** Sorted, every run's next-image times fall into two
  groups, about 21-23 ms and 26-30 ms. The output runs at 175 Hz, a refresh every 5.7 ms;
  a picture reaches the screen at one refresh or at the next. How many of a run's 15 land
  in the later group changed from run to run (3, 8, 5, 9). The median of 15 sits in
  whichever group holds more, so it jumps by a whole refresh when the share crosses half.
- **DP-1 shows the same shape.** In journal 0117's rel-B, blik's probe delay is 22.6-27.4
  ms in 8 runs and 33.4-39.8 in 7; rel-A has more in the upper group. That is the A vs C
  FAIL.

## What it means
- The repeat check's failures on 2026-10-11 can be the median jumping between two groups,
  not anything getting slower. The drift between days can be the share of the later group
  moving.
- This can be studied without DP-1: every CSV since 2026-10-09 has the values, run by run.
- T-061's next steps, all offline or headless:
  - per run, the two groups and the share, over every CSV since 2026-10-09;
  - whether the compare should judge each group and the share, not one median, or take more
    runs;
  - whether the bench can time against sway's own "shown at" feedback instead of the
    probe's next sample.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the two groups are one refresh apart, because the output runs at 175 Hz.
  **Would break if:** a 60 Hz run shows groups about 5 ms apart instead of about 17.
  PARTLY BROKEN 2026-10-11 (journal 0122): on DP-1 the groups follow the probe's capture
  time; headless the refresh reading still stands.
- **Risk:** hidden headless clients are not your terminals. Their titles, sizes and output
  differ, and the direct DP-1 test stays T-061's (later, when you lend DP-1).
- **Risk:** bench_kit's compare judges medians. Every project timing frames on screen
  inherits this. Told to the kit.

## How to verify
```
python -I bench/compare.py spikes/busy_clients/results/*c0-r1.csv -- spikes/busy_clients/results/*c0-r2.csv
python -I bench/compare.py spikes/busy_clients/results/*c0-r[12].csv -- spikes/busy_clients/results/*c60-r[12].csv
```
The first FLAGs blik's `next_t_image` 22.0 -> 26.3 (FAIL); the second prints `0 flagged ->
PASS`.
