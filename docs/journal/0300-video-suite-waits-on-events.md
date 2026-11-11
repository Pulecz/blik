# 0300 - The video suite waits on events, not fixed sleeps

- **Date:** 2026-11-11
- **Commits:** (this) test(video): the video suite waits on events (T-235)
- **Tier:** 2
- **Decisions:** D-290 (a check waits on the event it reads)
- **Done when:** every `time.sleep` in scripts/video-test.py is either a poll inside a wait on the
  event the check reads (the old sleep its timeout) or a duration the check itself measures, with
  that reason on its line; `VIDEO=all` 340/340 PASS twice in a row on the package; each part's
  seconds before and after in the journal.

> Plain English for an owner who does not read Rust fluently.

## What + why
0.6.85's video suite took 541 s for 340 checks, and most of that was waiting on nothing: 146
fixed sleeps, among them a `settle` of 0.4-1.0 s after each of 165 key taps, slept whether blik
had taken the key in 5 ms or not at all (POSTMORTEM 2026-11-11, D-290). Now every check waits on
the thing it reads: the window frame that took a key, a socket property, a log line, a pixel grab
that meets the check's own threshold. The old sleep became that wait's timeout (x 3 for a key or a
state, the same for a check whose point is "at once"), so a check is never weaker than before and
ends as soon as its event comes.

What is left as a plain sleep is a duration the check itself measures (1 s of video frames counted,
four shots 1 s apart to catch a tile going dark in between, "nothing closes within 0.5 s", clicks
0.65 s apart so egui never reads a double or triple click). Those go through `hold(secs, "measured:
...")`, and the suite refuses to start when a bare sleep or a hold without that reason is in its
source.

## Concepts explained
- **The key's frame.** With `--verbose` blik prints `blik: frame unix_ms=.. keys=N repeats=M` as
  each window frame starts (T-187). A frame with keys >= 1 took the key; the frame line after it
  means that frame ran to its end, which `key_done` waits for when the check is that nothing
  changed.
- **A wait, not a sleep.** `wait_for(test, timeout)` asks again every 20 ms and returns as soon as
  the test holds; on a timeout it returns the last answer, which the check then fails on. A sleep
  of the same length passes the same cases and only costs more.
- **The source guard.** Python can read its own source as a tree (`ast`); the guard walks it and
  names every sleep outside the two polling helpers and `hold`, and every `hold` whose reason is not
  a literal starting `measured: `. A nested function that happens to share a helper's name does not
  count.

## Key files walked
- `scripts/video-test.py` - `key_taken`, `key_done`, `frames_after`, `pixels_until`, `settled`,
  `hold`, `tile_layout`; `sleep_guard` / `sleep_selftest` (`SELFTEST=1`), and `main`, which refuses
  a bare sleep.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a frame line with keys >= 1 means the key's handler ran in that frame. **Would break
  if:** blik counted a key in the frame line before acting on it in a later frame; a check would then
  read too early, and FAIL rather than pass wrongly.
- **Assumed:** mute's still grey clips (`color=c=0x404040`) test the same as testsrc2 did: the
  checks read mute and focus, not the picture. The grey lets the OSC's bar be seen appearing before
  the seekbar click. **Would break if:** an OSC that draws nothing on grey; the wait's 1.5 s
  timeout then clicks as before.
- **Risk:** a wait's timeout is the old sleep x 3 for most keys; on a slower rig (T-236's shared
  load) a check that met its old sleep only just may now take longer before it fails, never pass
  wrongly.

## Seconds per part (0.6.85's suite, then the two runs in a row)
`BLIK=/usr/bin/blik VIDEO=all`, blik 0.6.85, this PC's headless rig (preflight CHECK ok before each,
the owner's encoders paused). Before: 0.6.85's release run (541 s by the clock, its parts 536 s).
After: 340/340 PASS twice, 365 s and 362 s by the clock.

```
part             0.6.85  run 1  run 2
tools                60     34     32
arustiles            59     37     38
keys                 57     35     35
collagevideo         52     41     42
info                 36     22     22
mute                 32     18     18
containers           30     17     18
tiles                29     23     23
slideshow_video      16     14     14
viewtile             14     10     10
redraw               14      2      2
end                  14     11     11
tilehttp             13     13     13
riffle               13     11     11
tilesize             12      5      5
gridshow             12     10     10
tilechurn            11     11     11
tilesock              8      8      7
tileinfo              8      5      5
signal                7      8      7
slideshow             6      5      5
rotated               5      5      5
mpvkeys               4      1      1
hint                  4      3      2
edl                   4      4      4
tileorder             3      1      1
quiet                 3      2      2
thumbnames            2      2      2
logfile               2      2      2
fullscreen            2      1      1
uosc                  1      1      1
profile               1      0      0
loadlist              1      1      1
grid                  1      1      1
vulkan                0      0      0
off                   0      0      0
parts total         536    364    362
```
What is left is mostly the durations the checks measure (collagevideo's 10 s of six cells and its
loops, arustiles' and tilechurn's shots over seconds, tilehttp's timed picture changes, playback
windows of 1-5 s) and each part's blik starts. 362 s is still past D-290's 150 s: running the parts
on several rigs at once is T-236, the budget's enforcement T-238.

## What the runs changed
- The first full run stopped the mute part at its start: the still grey source was written
  `color=c=0x404040=s=...` (lavfi takes `:` between a source's options); fixed, the part alone 8/8
  in 16 s, then the two full runs above.

## How to verify
```
SELFTEST=1 python -I scripts/video-test.py
BLIK=/usr/bin/blik VIDEO=all python -I ../bench_kit/tools/busy.py -- python -I scripts/video-test.py
```
