# 0354 - The next picture's one-frame step on DP-1: not there (T-110, B-81)

- **Date:** 2026-11-14
- **Commits:** (this)
  bench/results/2026-11-14-desktop-public-camera-t110-v{0.6.37,0.6.39,0.6.102}.*, B-81, T-110
  done
- **Tier:** 2 (a measurement with a finding)
- **Decisions:** D-162 (T-081 big JPEGs), D-179 (glow the renderer of a `video` build),
  bench_kit:D-040 (screen times only on DP-1)
- **Done when:** (T-110) blik's own timers headless locate the frame (journal 0222: no step
  headless), then a fix or the reason it stays, and a DP-1 chunk on the owner's go

> Plain English for an owner who does not read Rust fluently.

## What + why
After T-081 (0.6.38), bench_kit's DP-1 run saw blik's next picture on camera photos land one
175 Hz frame later than in 0.6.37 (journal 0151: 24.0 -> 30.4 ms, p 0.015). The headless rig
showed no such step (journal 0222, B-45). What was left was a DP-1 run of the same builds,
on the owner's go. The owner gave it for the end of this session.

The same three-way comparison as journal 0222, on the owner's screen:
- 0.6.37 and 0.6.39, rebuilt from their tags;
- the 0.6.102 package's binary in place of HEAD.

Each was run as `BLIK_BIN=<build> python -I bench/bench.py --rig display --viewers blik
--set public-camera --next --runs 10 --tag t110-v<version>`: run 0 plus 10 warm runs. The
three runs went one after another between 15:48 and 15:53, each after load1 fell under 1.5.
The first try ran only 0.6.37: bench.py refused the next build because load1 was above 2,
raised by the run just before. The script then waited for low load before each build.

## Measured (B-81; desktop, DP-1 3440x1440 at 175 Hz, 10 warm runs each)
The key to the next picture on screen (`next_t_image`), median and range:
- 0.6.37: 33.1 ms (23.0-36.0)
- 0.6.39: 29.5 ms (28.3-34.3)
- 0.6.102: 34.5 ms (27.0-37.3)

A permutation test on the medians (20000 shuffles):
- 0.6.39 is 3.6 ms faster than 0.6.37 (p 0.036). That is the opposite direction of journal
  0151's step.
- 0.6.102 is 5.0 ms slower than 0.6.39 (p 0.011).
- 0.6.37 and 0.6.102 do not differ (1.4 ms, p 0.28).

Opening the first picture (`open_t_image`): 157.6 / 112.0 / 90.2 ms. T-081's faster decode
and the later start work (T-016, T-059) show plainly.

## What it means
- **T-081's step does not repeat.** It was not seen headless (B-45), and on DP-1 the later
  build is now the faster one. T-110 closes with no fix. Journal 0151's step belonged to
  that run, not to the code.
- **0.6.102's next is one refresh behind 0.6.39.** That matches B-52, measured headless: a
  `video` build draws through glow (D-179), and there the next picture came 4.8 ms later
  than on vulkan (22.2 against 27.0 ms). Here the gap is 5.0 ms. Confirming that the
  renderer causes it on DP-1 needs a run of 0.6.102 on wgpu, and bench.py has no switch for
  blik's renderer, so this part is UNVERIFIED. Glow in a video build is a ruled trade
  (D-179), so no row is opened.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** three runs within five minutes share one uptime band. **Would break if:** the
  probe's capture time drifts within minutes. Journal 0142 saw it grow over days; the box
  was up 6.3 days with 3.4 GB swapped, and 0.6.37 is 9 ms slower than in journal 0151
  (33.1 against 24.0 ms). Only the three compare with each other.
- **Assumed:** the runs need no interleaving. **Would break if:** order matters (the first
  run warms something the later ones reuse). 0.6.102 ran last and was the slowest, so a
  steady warm-up gain for later runs does not explain the order.
- **Foreign load:** the browser held about 0.9 of a core on the other L3 during the
  preflight (rig-preflight: 0.07 on the contenders' L3), not on blik's cores.

## How to verify
- The CSVs above: warm `next_t_image` rows, column 7.
- `BLIK_BIN=<build> python -I bench/bench.py --rig display --viewers blik --set
  public-camera --next --runs 10 --tag t110-v<version>` (a display run: the owner's go per
  run).
