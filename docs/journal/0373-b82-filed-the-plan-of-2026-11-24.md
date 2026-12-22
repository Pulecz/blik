# 0373 - B-82 filed (T-322); the plan of 2026-11-24: six versions of rows that wait on nothing

- **Date:** 2026-11-24
- **Commits:** this entry's commits (docs: T-322, then the rechecks, then D-341 and the rulings)
- **Tier:** 1
- **Decisions:** D-339 (the order), D-341 (the cadence), D-270 (rulings at the plan's start)
- **Done when:** T-322's done-when is answered from B-82; the plan's rulings are in their rows.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why: B-82 (T-322)
T-322 asked how much of blik's extra CPU over mpv on laptop's screen is mpv's on-screen
controller (the OSC), the Lua script libmpv runs inside blik. bench_kit ran the pairs on
2026-11-15 (its journal 0124), but its answer never came back as a handoff, so the row still
read "waits on B-82". Read there and filed in BENCHMARKS:
- with the OSC off, blik uses 9.0 % of a core against mpv's 5.9;
- with it on, 13.5 against 7.0.

So the OSC carries 3.5 of blik's 6.6 extra points. Its script runs at 2.4 % in blik against
1.0 in mpv, and blik's main thread does 1.8 points more while it is on.

Without the OSC, blik's +3.1 points are mostly its window thread, egui's frame around the
video. No row for the rest (R14): the hybrid video path (T-260, after the public release) is
where that path changes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 0.6.111 on mpv 0.41 stands for 0.6.113 on mpv 0.42. **Would break if:** mpv
  0.42's OSC (it gained the context menu) costs differently; a later bench on laptop would
  show it. **DESIGN bet:** D-306.

## What + why: the plan of 2026-11-24 (D-341)
The owner asked for "multiple batches and multiple versions that don't wait on anything, the
more tasks closed the better". Read on 2026-11-24:
- **Rows that wait on nothing.** Of the 43 open rows, 20 can be built now: S35 and T-347, the
  Viewer and files rows, the palette and its five follow-ups, T-351, and the two video S rows.
  Two new rows are added: T-354 (the media library organizer's offered cold-start measurement)
  and T-355 (rule 32).
- **T-334, drag a picture out.** winit 0.30.13 has no Wayland data device at all, so per its
  own done-when it waits on winit with T-011.
- **T-314.** egui-phosphor 0.14.0 is still the newest and still needs egui ^0.36.

D-341 puts the rows into six versions, 0.6.114 .. 0.6.119, in D-339's order. Within the M rows
there are two changes:
- T-328 comes first, because it uses T-327's capture times;
- the palette, T-332, comes before T-326 and T-331, so its five follow-ups close a version
  sooner.

A version's work never waits for the previous owner test. An hNN.sh not yet run folds into
the next one.

**The rulings.** Fourteen rulings went to the owner as one list in the plan, each with a
recommendation and its case against (standard rule 29's bulk path), and were accepted with the
plan. Each now stands in its row, before the done-when:
- the new keys: alt+shift+m / ctrl+shift+m, alt+f, ctrl+arrows, and compare's `a`;
- the defaults: per-picture view state off, stars on, the folder watch on;
- the palette's file match by substring;
- the stats plate with no dupes walker;
- the two new rows T-354 and T-355.
