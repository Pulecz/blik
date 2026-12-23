# 0536 - Trial S38: copies of one video on one moment

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none yet; T-530 is built on it

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik can already step short clips together, by frame number, for encodes of one scene. Whole videos of other frame rates
need a common *time* instead (T-530). Two things were unknown: how long an exact jump takes in an hour of 4K, and whether
players that each run on their own drift apart.

They do not drift: 1 ms after a minute. A jump takes 0.03 to 1.1 s; six 4K copies share one decoder and take up to 2.4 s.

The surprise was the start. The 29.97 copy was 23 ms ahead of the 25 one the whole minute. A player starts from the
picture it stands on, and that copy has no picture at exactly 60.000 s, only at 60.027. So blik has to start that one
27 ms later, and then they agree.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a copy with sound drifts no more. It follows the sound card's clock, not the system's; the trial had no
  sound. **Would break if:** an hour with sound ends visibly apart.
- **Assumed:** keyframes at most 10 s apart. Longer gaps make every jump slower in proportion.

## How to verify
`python -I spikes/play_in_step/clips.py`, then `python -I spikes/play_in_step/run.py`; RESULTS.md has the numbers.

