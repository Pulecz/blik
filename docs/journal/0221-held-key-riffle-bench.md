# 0221 - The held-key riffle, measured (T-146, B-44)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2 (a new bench measurement and a DESIGN section)
- **Decisions:** D-183 (the bench's open questions split into T-145 .. T-147 and this row),
  DESIGN 23
- **Done when (agreed 2026-11-05):** bench.py `--riffle`, a NEW 200-picture set (the CC0 camera
  photos cut under 200 names; 300 after the first batch, below), Right held 10 s through the
  kit's keyboard; pictures per second (screen changes the probe sees), keys skipped (repeats sent
  minus pictures shown), settle time after release, memory growth; a DESIGN section; headless
  blik / swayimg / qview, 10 runs each, a B-n; the fleet run asked of bench_kit by handoff.

> Plain English for an owner who does not read Rust fluently.

## What + why
Culling a card means holding Right and letting the pictures run past. A viewer that keeps up
shows a new picture on every key repeat; one that does not either drops repeats (it jumps ahead)
or queues them (it runs on after the key comes up). DESIGN 23 holds the method; the set is
`public-riffle` (300 distinct crops of the ten CC0 camera photos, 460 MB; first built with 200 in
41782d4).

## Measured (B-44; desktop headless, 10 warm runs per viewer)
`python -I bench/bench.py --rig headless --viewers blik,swayimg,qview --set public-riffle --riffle
--runs 10 --tag t146`, load1 1.47 at the start (the owner paused a heal run and another session's
job), gpu busy 0.16, sandbox drift 0. The rig's keyboard repeats after 600 ms at 25 a second, so
the 10 s hold makes 236 keys. Medians of 10:

| | blik 0.6.55+ | swayimg 5.7 | qView 7.1 |
|---|---|---|---|
| pictures a second (probe changes) | 23.4 | 23.4 | 23.5 |
| keys "skipped" (keys minus changes seen) | 2 | 1 | 1 |
| blik's own pictures shown | 236 of 236 keys | - | - |
| gaps over 80 ms during the hold | 2 | 2 | 1 |
| gap p95 | 44.0 ms | 61.0 ms | 44.7 ms |
| key up to the last change | 0 ms | 23.2 ms | 0 ms |
| CPU over hold and settle | 5.4 s | 15.0 s | 6.8 s |
| VmHWM growth | 184 MB | 143 MB | 345 MB |

- **All three keep up at 25 repeats a second** on desktop: no viewer drops a key; the 1-2
  "skipped" are pictures the probe did not catch (blik's own log shows every key). The riffle
  ends with the key for blik and qView; swayimg runs on for about one picture.
- **What differs is the cost:** swayimg spends 15 s of CPU for 10 s of riffling (1.5 cores),
  blik 5.4 s and qView 6.8 s; swayimg's gap tail is longer (61 vs 44 ms at p95). qView keeps the
  most memory (345 MB more after the riffle), blik 184 MB (its read-ahead cache), swayimg 143 MB.
- The fleet's slower boxes are where keeping up can fail: asked of bench_kit (B-46).

**The first batch measured the folder, not blik.** The set was first 200 pictures, as ruled. At
236 keys blik reached the last picture (200/200 in all 10 runs) and stopped, so its "19.7 a
second, 39 skipped" was the folder's end; swayimg and qView wrap to the first picture and kept
going (235 changes), partly over pictures they had already loaded. The set is now 300 pictures
(460 MB; the first 200 are byte-identical to before, same seed), DESIGN 23 says why, and
bench.py refuses a riffle whose hold makes as many keys as the folder has pictures. The first
batch is kept as `...-t146-set200.csv`.

## Concepts explained
- **Key repeat on Wayland.** The compositor does not send repeats; it tells each client the
  delay and rate (sway's `repeat_delay` / `repeat_rate` for the keyboard device) and the client
  repeats the key itself while it is down. So the number of keys a hold makes is computed, not
  counted: 1 + (hold - delay) x rate.
- **Why "skipped" is an upper bound.** The probe samples one square every few milliseconds; a
  picture on screen for less than one sample can pass unseen and is then counted as skipped.
  blik's own `showing` lines give the true count for blik.

## Key files walked
- `bench/bench.py` - `run_riffle` (with the guard on the set's length), `repeat_info`, `blik_shown`.
- `bench/make-sets.py` - `public_riffle` (41782d4; 300 pictures here).
- `DESIGN.md` 23 - the method.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the probe square changes on every new picture (distinct crops; neighbours always
  from different photos). **Would break if:** two crops look alike in that square; then
  `riffle_pps` undercounts, and blik's own count shows the gap.
- **Assumed:** headless numbers rank the viewers as a screen would. **Would break if:** the
  fleet's screen runs (B-46, bench_kit) order them differently.

## How to verify
- `python -I bench/make-sets.py --set public-riffle`, then `python -I bench/bench.py --rig
  headless --viewers blik,swayimg,qview --set public-riffle --riffle --runs 10 --tag t146`.
