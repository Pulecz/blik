# 0296 - spike S30: a comic strip's pages by a lattice of one page height

- **Date:** 2026-11-11
- **Commits:** (this) spikes/strip_pages (RUN.md, RESULTS.md, run.sh, src/main.rs, the log)
- **Tier:** 3 (spike S30)
- **Decisions:** none new (D-283 put the spike in 0.6.84; D-177 ordered it after the strip view)
- **Done when:** RESULTS.md with the right-cut rate and the cost per strip; a media library organizer takes the same
  boundaries (T-113).

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer asked (2026-10-16) for "some mechanism to detect where each page starts and end" in a tall
strip of stitched comic pages. The spike tried three ways on the three T-084 test strips (five
and ten photo frames with white gutters, ten touching) plus a plain photo and a strip cut inside
its first page.

Looking for white bands alone (what SmartStitch does to find safe cut rows) got 11 of 22: a
page's own flat sky looks exactly like a gutter. Looking for the row where two unrelated pages
meet (a sudden jump in the row-to-row difference) misses pages that are busy all over. What
works is to use both as evidence for one guess: "the strip is n pages of the same height". Each
guess predicts where every boundary is; the guess stands when its typical boundary is backed by a
gutter or a clear jump, and the largest standing n wins. That got all 22 boundaries, no false
one, nothing on the photo, in 11-21 ms a strip after decoding.

## Concepts explained
- **Why one guess for the whole strip beats one decision per row.** A single weak seam (two busy
  pages meeting) cannot be told from a content edge on its own, but it sits exactly where the
  other eight strong seams say the next page should start. Scoring the lattice by its median
  boundary lets the strong ones carry the weak ones, and a mid-page "boundary" of a wrong guess
  pulls the median down.
- **Why the largest n.** Half as many pages (each covering two real ones) also fits every
  predicted boundary; it just predicts too few. Twice as many puts every other boundary mid-page,
  so its median fails. So among the guesses that stand, the one with the most pages is the
  finest that is still backed.

## Key files walked
- `spikes/strip_pages/src/main.rs` - `rows` (each row's flatness and its difference from the row
  above), `gutters`, `seams`, `seam_ratio`, `lattice`, and `truth` (make-sets.py's layout).
- `spikes/strip_pages/RESULTS.md` - the numbers per strip and finder, the limits.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a strip's pages share one height and the strip starts at a page top (stitched
  scans). **Would break if:** a strip is cut mid-page (case e: nothing found) or its pages
  differ in height (webtoons: no lattice, the gutter runs only).
- **Assumed:** inner panel gutters do not line up page after page. **Would break if:** every page
  has a gutter at the same height: the lattice then reports panels. The test strips have no
  inner panels: unmeasured.
- **Risk:** the finders were tuned on these five files in this session; 22 of 22 is a fit, not a
  test on unseen strips. a media library organizer's real strips are the test.

## How to verify
```
python -I bench/fetch.py && python -I bench/make-sets.py --set public-strips
python -I ../bench_kit/tools/busy.py -- sh spikes/strip_pages/run.sh
```
Results (2026-11-11, desktop): spikes/strip_pages/RESULTS.md, the log in its results/.

## Next
a media library organizer gets the method step by step with 0.6.84's handoff (a media library organizer mirrors blik's logic). A blik
feature on it (page keys in the strip view) is not ruled: the owner's call, its own row.
