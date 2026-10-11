# 0116 - Probe squares that hold inside a viewer's chrome (T-058, XnViewMP 50 -> 60 MP)

- **Date:** 2026-10-11
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-123
- **Done when:** (T-058, owner's ruling H-46 (b)) an offline check over every matrix pair
  moves only d-50mp -> e-60mp, and XnViewMP's next on that pair is valid on DP-1. The first
  part is met; the second rides with H-47.

> Plain English for an owner who does not read Rust fluently.

## What + why
XnViewMP did go to image 2 on the 50 -> 60 MP pair, but the bench never saw it (journal
0114). The bench watches two small squares of the screen, chosen from a model of where a
viewer draws the picture. That model filled the whole window. XnViewMP keeps a menu, a
toolbar, tabs and a status bar, so its picture is smaller and lower. One square then fell on
a nearly flat patch of image 2. A flat square never counts as "a picture is here".

You ruled (b) on H-46: teach the model about a viewer's chrome, but only if no other image
pair's squares move. If they had, the fallback was (a), skipping that next.

## What changed
- **A second frame.** The model now also draws each picture inside 122 px of chrome on top
  and 28 px below (`CHROME`), read off XnViewMP's failure screenshot. A square must hold
  content in both frames: the whole window, and the chrome frame.
- **The first try moved pics2 too.** pics2's squares had already been moved once (D-120).
  The move picks the best squares by a score, and the new frame changed that score's order.
  So pics2 got a new confirm square, although the old one still held content.
- **The fix: the chrome frame only filters.** Squares that must move are still ranked by the
  whole-window score. A set moved before therefore keeps its squares, as long as they still
  hold content in the chrome frame.
- **The second try still moved pics2.** D-120 also moves the picture down by 16 and 32
  px, to model a viewer's bars. Applied on top of the chrome frame, that counted the bars
  twice, and the old pics2 square fell on a white page. Those shifts now apply to the
  whole-window frame only.
- **Like with like.** Image 1 and image 2 are compared only within the same frame: a viewer
  does not grow chrome between two pictures.

## The offline check (every matrix pair, no display)
- Only `jpeg-sizes` d-50mp -> e-60mp moves. Its squares go from (2202, 376) / (2202, 1084)
  to (2202, 235) / (1330, 704).
- The new squares keep a stddev of 14.6 or more for any chrome top from 97 to 147 px, so
  they hold even if the screenshot reading is off by 25 px. The bench's threshold is 8.
- Every other pair keeps its squares: g80-jpeg, pics2, the other two jpeg-sizes pairs and
  the nine formats pairs. Their earlier numbers stay comparable.

The check scripts were throwaway; the selftest keeps the idea. `--selftest-squares` now has
a second case: two full-window images whose best texture is in the top rows, which lie above
the chrome frame's picture. The squares must move off them.

**Not run:** a headless XnViewMP check. Unda's session started a headless batch while blik
was building, and a second batch would have loaded it. The DP-1 check is the one that
matters (the pair failed only there), and it is the last chunk of H-47's `[t060-dp1]` run.

## Key files walked
- `bench/bench.py`:
  - `CHROME`;
  - `renderings(path, chrome=True)`: each rendering carries its frame;
  - `square_scores(..., chrome=True)`: the window-only shifts and the same-frame
    comparison;
  - the move branch of `pick_regions`: filter by the full score, rank by the window score;
  - `selftest_squares`, the D-123 case.
- `bench/README.md` and BENCHMARKS's Method section: the note.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 122 / 28 px is close to XnViewMP's chrome on DP-1 (read off one screenshot,
  +-10 px). **Would break if:** H-47's `xnv-50-60` chunk still logs "no change within 10s".
  **DESIGN bet:** D-123.
- **Assumed:** a viewer with chrome draws its picture centred in what is left. **Would break
  if:** a viewer anchors its picture top-left; its fail screenshot would show it at once.
- **Risk:** pics2's squares are marginal for a chrome viewer at some chrome sizes (stddev
  as low as 3.1 for a top between 97 and 147 px; 12.9 at 122). They worked for XnViewMP on
  DP-1 on 2026-10-11 (journal 0114) and are unchanged here; a failure saves a screenshot.

## How to verify
```
just bench-test
grep -n 'CHROME' bench/bench.py
```
The first prints `squares selftest D-120: ok` and `squares selftest D-123: ok`. On DP-1,
with your go (H-47), `bench/results/*-jpeg-sizes-t060-dp1-xnv-50-60.csv` has valid next
rows for xnviewmp, and its log reads `probe squares moved (D-120)` to (2202, 235) /
(1330, 704).
