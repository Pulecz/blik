# 0287 - ctrl+f filters the list by rating, label or screenshot

- **Date:** 2026-11-10
- **Commits:** (this) blik-core `filter`, `Playlist::set_aside` / `put_back`, the pass's screenshot
  verdict, `crates/blik/src/list_filter.rs`, the FA .. FE cases in `scripts/plugin-test.py`
- **Tier:** 2
- **Decisions:** D-279 (DESIGN 28)
- **Done when:** T-200's row: ctrl+f in both key tables of both key sets; the hidden pictures leave
  the list with their marks and come back in order; the plate `filter: STATE, N of M`; sidecars on a
  worker; no screenshots from shift+o's pass; a new folder unfiltered; headless cases on generated
  pictures with scratch sidecars; 0.6.82 FAILs them.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner ruled "ctrl+f cycles": ctrl+f shows only the rated pictures (an XMP sidecar rating of 1
or more), then only the labelled ones, then every picture but the screenshots, then all again.
The status line says where it stands, e.g. `filter: rated, 2 of 6`. Every key acts on what is
shown: the arrows riffle the shown pictures, the digits move only a shown one, the grid draws
only them, alt+m and alt+d mark among them.

## Concepts explained
- **Set aside, not flagged.** A filter could have been a flag every key checks ("skip the hidden
  ones"), and each key that forgot would act on a hidden picture. Instead the hidden pictures
  leave the list and wait aside with their marks; nothing else in blik needs to know a filter
  is on. When the filter steps on or ends they come back.
- **Back in order.** At the filter's start blik remembers the list's order of every picture.
  Coming back, the pictures take that order again (blik-core `filter::put_back`); one that
  came back by an undo meanwhile stays beside its neighbour. When shift+o's sharpest-first order
  is on, the order's base keeps the hidden pictures, so they come back sorted with the rest.
- **The two sources.** Rating and label come from each picture's `.xmp` sidecar, read once per
  list on a thread of its own (the window never waits on a slow disk, D-107). The screenshot
  verdict comes from shift+o's folder pass, which now runs the screenshot plugin on the copy it
  already decodes for the sharpness (T-102's rule: flat fills crossed by sharp edges, no camera
  EXIF); ctrl+f starts the pass when it has not run, and hides each screenshot as its verdict
  comes.
- **Plugins off stay off.** The pass runs the screenshot plugin only with `[plugins] screenshot`
  on (and the colours plugin only with `colours` on, T-232); with it off, ctrl+f's no-screenshots
  says why and shows every picture.

## Key files walked
- `crates/blik-core/src/filter.rs` - the four states, `shows`, `put_back`, the plate's text, tests.
- `crates/blik-core/src/playlist.rs` - `set_aside` (the shown picture stays, or the next takes its
  place) and `put_back`; a test with marks.
- `crates/blik-core/src/sharpness.rs` - `Measured` / `Landed` carry the screenshot verdict and the
  largest swatch, `Extra` says which plugins the pass runs; a test on a drawn screen and a red one.
- `crates/blik-core/src/stats.rs` - `camera_of` (the camera EXIF test on parsed EXIF).
- `crates/blik/src/list_filter.rs` - ctrl+f, the sidecar read, the put back, the plate.
- `crates/blik/src/main.rs` - the list reset clears the filter; shift+o's base keeps the hidden
  ids; the pass measures the hidden pictures too.
- `crates/blik-core/src/input.rs`, `default-config.toml` - `filter_next` on ctrl+f.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a cull op's undo while the filter is on puts the picture back in the filtered list
  at its old place there. **Would break if:** the filter changed between the move and the undo;
  then the picture comes back near its old index, not beside its old neighbours.
- **Assumed:** the sidecars do not change while blik shows the folder. **Would break if:** another
  tool rates pictures meanwhile; the read is once per list, so a folder reopened reads them anew.
- **Assumed:** the extra plugin runs cost little beside the decode. **Would break if:** a big folder
  takes noticeably longer to measure; the pass's line under `--verbose` gives the ms per picture.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test -p blik-core --features wasm --lib -- filter:: set_aside sharpness::
CASES=list python -I scripts/plugin-test.py
BLIK=/usr/bin/blik CASES=list python -I scripts/plugin-test.py    # 0.6.82: FAILs
```
Results (2026-11-10, the owner's encoder running; nothing here is timed): the unit tests PASS
(filter 6, playlist 1, sharpness 8). FA .. FE 12 / 12 PASS: rated 2 of 6 (a, d), labelled 2 of 6
(c, d), `1` there moved c.png and its sidecar and u brought both back, no screenshots 5 of 6 once
the pass ran, all 6 in the folder's order. 0.6.82: 8 of the 12 FAIL (ctrl+f does nothing).
