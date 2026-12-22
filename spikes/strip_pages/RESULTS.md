# S30 - strip_pages: RESULTS

**Verdict: PASS (2026-11-11)** for finder L, the page lattice, on strips that start at a page's
top: all 22 true boundaries of the three T-084 strips right, none false, none on the photo, in
11-21 ms a strip after the decode (65-100 ms). It FAILs, by design, on a strip cut inside its
first page (case e: 0 of 9; it falls back to the gutter runs and reports one false boundary).

The measures were T-113's done-when (the right-cut rate and the cost per strip); no bar number was
set before the run. The finders were tuned in this session on these same files (two rounds: G
alone, then L), so the rate is a fit to five files, not a test on unseen strips.

## Where and how
2026-11-11 00:33, desktop (Ryzen 9 9950X3D), the box free (`marker.py`), the owner's encoder
paused; release build, image 0.25.10. Log: `results/2026-11-11-public-strips.log`.

## Numbers
| strip | true | G gutters | S seams | L lattice | find ms |
|---|---|---|---|---|---|
| a, 5 frames, 40 px gutters (PNG 1600 x 6160) | 4 | 3 right, 2 false | 8 right (both edges of each gutter) | 4 right: 5 pages of 1200, gutter 40 | 11.4 |
| b, 10 frames, 40 px gutters (JPEG 1600 x 12360) | 9 | 8 right, 1 false | 18 right (both edges) | 9 right: 10 of 1200, gutter 40 | 21.3 |
| c, 10 frames touching (JPEG 1600 x 12000) | 9 | 0 right, 1 false | 4 right, 5 missed | 9 right: 10 of 1200, gutter 0 | 20.6 |
| d, one photo (JPEG 4864 x 3648) | 0 | 0 | 0 | none (right) | 12.4 |
| e, c without its top 300 rows (PNG 1600 x 11700) | 9 | 1 false | 4 right | none; G's 1 false | 20.4 |

## What each finder taught
- **G, flat rows, fails alone.** A page's own flat band (an overexposed sky in frame 4) is as
  flat as a gutter: it merges with the gutter below it (a: 3680-3863 instead of 3680-3720) or
  fakes one where pages touch (c: 3600-3768). In comics a white background or an empty panel does
  the same; SmartStitch (MechTechnology/SmartStitch, `core/detectors/pixel_comparison.py`) uses
  the same flat-row test, but to find any safe row to cut near a target height, not a page edge.
- **S, seams, misses textured pages.** Where two unrelated pages meet, the row-to-row difference
  jumps; on two busy photos its ratio to the neighbourhood's median was only 1.7-1.8 (seams 1 and
  6 of c), on calm ones 5-15. No one threshold takes them all without taking content edges.
- **L, the lattice, works because the pages share one height.** For every page count n (2-60)
  and gutter width (0 and each run's), the lattice's boundaries are scored (a gutter run covering
  one: any score; else its seam ratio), and the lattice stands when its median boundary scores 3
  or more. The largest standing n wins: n / 2 pages stands too but skips every other boundary,
  2n puts half its boundaries mid-page and its median falls. One weak seam no longer decides; the
  set of boundaries does.

## Limits (for the media library organizer and a blik feature)
- The strip must start at a page top and hold pages of one height (stitched scans, the media
  library organizer's case: "a strip height that is a whole multiple of a common page height").
  Case e shows a cut strip finds nothing; the next step would search an offset too (the first
  page partial).
- Panels inside a page with gutters at the same height on every page give a standing lattice of
  2n "pages": panels, not pages. Unmeasured: the T-084 set has no inner panels.
- Webtoons with pages of different heights get no lattice; they fall back to G's runs.
- kumiko (njean42/kumiko, `lib/page.py`) finds panels on one page (Sobel, contours, then the
  gutters between panels), a different question; not tried here.
