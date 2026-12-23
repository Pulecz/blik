# 0530 - HDR brightness tried: S37, and 33 GB it should not have taken

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none; S37 (PASS) for T-526

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**The question.** An HDR video says how bright each spot is, in nits. blik squeezes that into SDR, on an HDR screen too.
Can the window carry the real brightness, without mpv's subtitles and blik's own white glaring at 10,000 nits?

**The answer: yes.** The window says "my numbers are PQ" (the scale HDR10 uses), mpv writes PQ, blik converts its own
colours so that white is 203 nits, where sway puts SDR's white. All of it came out of sway as calculated. The feared
part was no problem: mpv converts its subtitles itself.

**What cost the time** was the moment of change between an SDR and an HDR file. mpv runs on threads of its own: it shows
a frame when it has one and says "this file is HDR" when it gets to it. So the first HDR frame came out in the old look
and then jumped. Waiting for the word took 600 ms, because mpv waits as well, for its frame to be drawn. The way out is
to take the frame without showing it; then mpv talks, and the frame is drawn right one refresh later.

**The 33 GB.** POSTMORTEM 2026-12-23. The script kept every screen picture it had taken. It needs 0.25 GB.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a headless sway with a preload treats a PQ window as the real one does on an HDR panel. S36's colours
  held on the real monitor (H-200). **Would break if:** the screen's own tone mapping starts below what blik sends.
- **Assumed:** 2.7 levels of red in pure green at black are not seen (0.003 nits).

## How to verify
- `python -I spikes/hdr_brightness/run.py`, about 35 s, inside its own 2 GB cap.

## Python KB feedback
A battlefield paragraph under "A batch run caps its own memory" went into python_lesson_learned.

## Standard feedback
- Helped: rule 2, the first version's deadlock would have shipped as "a paused video stays black".
- Hurt: nothing.
- Never applied: rule 35 before the first run. It was known and skipped.
