# 0478 - the look measured on a real window, before and after (T-442 to T-459)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-407 to D-411 (what is checked), D-290 (waits on events), D-294 (the fleet)
- **Done when:** the suite `look` passes 31 of 31 on desktop (30 of 30 on testpc, before the typed +
  was added), and the same suite on 0.6.144 fails where the look changed.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The look's rules had unit tests on their numbers, and none on what the window shows. `look-test.py`
starts blik in a hidden desktop, moves a pointer over it, presses keys and reads the pixels. It is a
suite of its own: chrome-test is close to its time budget, and one part of it cannot run alone.

Measured, 0.6.144 beside this build (1280 x 720):

- a zoom key: x1.100, now x1.500; its repeats x1.1 in both;
- a wheel's notch: x1.061, now x1.301, and a notch back is the first size again;
- the largest: 50 times the fit, now 20 screen pixels a picture pixel (9000 of 9000 half width,
  11150 for a moment on the way);
- the grid's margins: 0 px left, now the same left and right at three widths (8 and 8 at 1280);
- a held picture: its line at once, now after 1000 ms and only if it is still held;
- a frame with the key list open and the pointer moving: 0.51 ms of blik's CPU, now 0.47 (median of
  four runs each; the graphics card's own time is not in it).

On 0.6.144 the suite fails 16 of the 23 checks it reaches, which is what shows that it can fail.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A check that has been seen failing:** a test that passes on the old program too proves nothing.
  Running the new suite once on the old package is the cheapest way to see it fail.
- **CPU a frame:** the system counts how long each thread ran. The sum over a run, divided by the
  frames drawn, does not care how busy the rest of the box is, where a stopwatch would.

## Key files walked
- `scripts/look-test.py` (six parts, `LOOK=a,b` picks some); `scripts/suite-budgets.txt` (20 s on
  desktop, 23 s on testpc); `scripts/route-replay.py` (`route_h186`, the owner's look tour).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one look run at a time on a box. **Would break if:** two start together: the rig keeps
  one that is already up, both windows share one screen, and every width is wrong. It happened here
  once, by two waiting runs of this session; installed-test runs its suites from one place.
- **Assumed:** the shadow costs the graphics card nothing one sees. **Would break if:** an old laptop
  GPU at 4K stutters with a box open; then the wide layer of the two goes first.

## How to verify
`just look-test`; `LOOK=zoom BLIK=/usr/bin/blik python -I scripts/look-test.py` on an older blik.
