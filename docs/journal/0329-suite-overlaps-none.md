# 0329 - the suites' overlaps: none meets the bar (T-274)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-314 (a check is dropped only where another covers the same behaviour on the
  same path, each drop named)
- **Done when:** every suite's checks read by behaviour and path; a drop only where another check
  covers the same behaviour on the same path; the journal lists each drop with its covering check
  and each suite's count before / after; every suite green.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
T-241 asked which checks "overlap and go": two checks that prove the same thing, so one of them
only costs time. The seven suites hold 786 `check(` call sites (chrome 32, dialog 32, video 365,
plugin 94, ipc 176, compare 41, collage 46). They were read three ways:
1. **The same text at two or more sites.** Only per-launch guards: `the test ran to the end`
   (one per suite), `first paint` and `blik has the focus` (plugin-test's remaining launches),
   `focus guard before keys`, `no panic on stderr`, and one check written as an if / else
   (video-test's `q quits blik`, lines 445 and 447, one check either way).
2. **Near the same text inside a suite** (80 % of the words alike, across parts): 38 pairs. All
   but four are the same per-launch guards in different launches (ipc-test's A, K, L, Z, riffle,
   book, shelf, spread and manga launches each check their own first picture and focus).
3. **The same words across suites** (collage, compare, slideshow, playlist-pos, loadfile, quit,
   http, header, grid, undo): every pair tests another path, a video against a picture, the socket
   against a key, a view tile against a plain window.

The four pairs that looked like real candidates, and why each stays:
- video-test `the grid makes a frame of each of the S22 clips` (`grid_part`) and `... of each of
  the clips` (`uosc_part`'s CC0 set): other files (generated test clips against real-world CC0
  clips with other codecs and containers).
- compare-test `l l: the active pane at 4-gray` / `z same pixel: equal stripe widths` and their
  `pairs ...` twins: the same keys in compare-pairs mode (T-159), another code path (the pair
  list, the reference skipped).
- plugin-test `Y: shift+m clears the marks alt+m set` and `D: shift+m clears alt+d's marks`: the
  marks come from two features (mark below, T-164; near duplicates, T-101).
- ipc-test `book: the first page is shown` and `spread: the book's first page is shown`: one page
  against a two-page spread (T-180).

**Drops: none.** Counts before = after: chrome 33, dialog 31, video 409, plugin 115 (T-273's 32
start checks are the only checks that went, journal 0328), ipc 266, compare 60, collage 59. Where
time goes now is the launches, not the checks: the per-launch guards are the cost of a launch, and
they go only when launches merge (T-275 for the video suite; ipc-test's nine one-flag launches are
a candidate for a later row).

## Concepts explained
- **Same text is not same check.** A check is a behaviour on a path: the same words on another
  input, mode or entry point prove another thing. A drop needs both the behaviour and the path to
  match, which is why the text search only finds candidates.

## Key files walked
- `scripts/check-overlaps.py` (NEW) - the three readings.
- `scripts/*-test.py` - every `check(` call site, read by its text and its part.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** an overlap shows in the check's text (its words name what it proves). **Would
  break if:** two checks with unlike words prove the same thing; reading every check's code (786
  sites) would find those, at a cost no saving here justifies (each check is milliseconds; the
  launches are the seconds).

## How to verify
- `python -I scripts/check-overlaps.py --terms collage,compare,slideshow,playlist-pos,loadfile,quit,http,header,grid,undo`:
  the site counts, the repeated texts, the near pairs per suite and the shared terms above.
