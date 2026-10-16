# 0160 - blik on testpc's OLED and z20's panel; the fit bar 0.95; ratios with 3 decimals

- **Date:** 2026-10-16
- **Commits:** 41e96ac (the screens, the bar), the next commit (the delay knob)
- **Tier:** 2 (bench data and the bench's CSV writer)
- **Decisions:** D-175 (the fit bar), D-176 (the bench-only delay knob)
- **Done when:** the two boxes' results are in the repo and BENCHMARKS; the owner's C-6 bar is a
  D-row; ratio metrics carry 3 decimals

> Plain English for an owner who does not read Rust fluently.

## What + why
You chose "blik alone, open + next" for the two screens nobody sits at. bench_kit ran it
the same morning; the plan's approval was the go (bench_kit D-052):
- **testpc's OLED (2560x1600, 57.7 Hz):** a camera photo opens in 229.7 ms and the next one
  shows in 131.1 ms. One screen capture takes 37 ms there, so these are good to about a
  capture, not a frame.
- **z20's panel (1920x1080, 60 Hz, the Core m5):** open 372.7 ms, next 69.3 ms. Its capture
  is 20 ms.
Every run matched the picture (fit 1.0). The boxes are never compared with DP-1 or with each
other.

**The fit bar (D-175).** bench_kit's spike S15 measured how well each viewer's first frame
matches the picture: blik and swayimg 1.0, geeqie 0.9 (its first frame at another zoom), feh
with its old settings 0.3. You set the bar at 0.95: a screen time counts only when the frame
is the picture at the fit zoom. The bench wrote every number with one decimal, which leaves a
fit only eleven possible values, so ratios now carry three.

**One finding for later (T-111):** on z20, blik's first-paint timestamp comes about 20 ms
after the probe already sees the frame. On the fast box it comes about 15 ms before.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a 37 ms capture still separates blik's open from its next on testpc. **Would
  break if:** someone reads testpc's rows as frame-exact; the BENCHMARKS section says they are
  not.

## How to verify
- `bench/results/2026-10-16-testpc-*` and `2026-10-16-toshiba-*`; the BENCHMARKS table.

## The delay knob (D-176)
bench_kit wants to prove that blik's first-paint timestamp really follows the screen: hold the
frame X ms after the stamp, and the probe's reading must move by X. Only blik can hold its
frame, so a build with the `bench-knobs` feature reads `BLIK_BENCH_PRESENT_DELAY_MS`. Your
package never has that feature; `just bench-build-knobs` builds it apart. Checked on the
headless rig: X = 200 moved the probe-minus-stamp gap from 17.4 to 219.6 ms (n 5, under the
other sessions' load, the preflight forced). The kit runs the real check (its part B).

