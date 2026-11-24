# 0389 - the palette goes to a file by its name (T-336)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-347 (as built), D-331 (the palette's scope), D-332 (the command match), the
  plan's R7
- **Done when:** the match ruled at this row's plan start; unit tests for it and the cap; a
  chrome-test case on generated names; the match's time on a 100000-name list in BENCHMARKS as a
  B-n, the window thread's frame time beside it.

> Plain English for an owner who does not read Rust fluently.

## What + why
The palette (`:` or ctrl+p) now finds files as well as commands. Typing a piece of a file's
name lists the files that hold it, below the command rows. Case does not matter. The names
that start with the piece come first, the rest after them, each group in the list's order.
Enter (or a click) on a file row shows that picture.

At most 50 file rows are shown. Past that, one dimmed line says `+ 6 more file names (type
more of the name)`. That line is never selected. The footer counts too: `0 of 205 commands,
56 of 58 files`.

The match is a plain substring, as ruled (R7). A typo finds nothing. A fuzzy match would find
it, but needs a crate and a ranking to rule.

## Concepts explained
- **Why a worker thread.** A list can hold 100000 names. Matching all of them on every key
  would run on the thread that draws the window, and a slow key would freeze a frame. So the
  palette reads the names once, at the first letter typed after it opens, and hands them to a
  small worker thread (`blik-palette-files`). The worker lowercases every name once, then
  answers each new query. If several queries arrive while it works, it answers only the newest.
  It wakes the window when an answer is ready. When the palette closes, the worker ends.
- **An Enter faster than the worker.** If Enter comes before the file rows for the typed text
  have arrived, the palette waits for them, at most half a second. Otherwise the Enter would
  pick from the rows of an older query.
- **Picked by id, not by place.** Each file row remembers its item's id. If the list changes
  while the palette is up (a scan still adding files), the pick still finds the same file, or
  says it left the list.
- **No names in the log.** The `--verbose` lines carry counts, times and list positions only:
  `blik: palette files 'zeb' 2 of 2 shown of 58 names in 3 us, first file 58`. The typed query
  is the user's own typing, as the command match's line already printed it.
- **The window thread's cost.** Under `--verbose`, closing the palette prints the longest
  frame the palette took on the window thread: `blik: palette frames 26 longest 1951 us`. The
  reading of the names happens in one of those frames, so this line is what the B-n reports
  beside the worker's match time.

## Key files walked
- `crates/blik-core/src/palette.rs`: `FILES_SHOWN`, `FileHits`, `lower_names`, `file_hits`,
  and their two tests.
- `crates/blik/src/palette_ui.rs`: `FileMatch`, `file_worker`, `palette_ask_files`,
  `palette_file_answers`, `palette_go_file`, the "+ N more" line, the frame timing.
- `scripts/chrome-test.py`: the T-336 case and `PALETTE_BENCH=1` (the 100000-name run).
- `scripts/fleet-installed-test.sh`: `PALETTE_BENCH` goes to the fleet box.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** reading 10^5 labels once per opening is cheap on the window thread. **Would
  break if:** the B-n shows it over a frame (5.7 ms at 175 Hz); then the reading moves to the
  worker too, from a copy the playlist keeps. **DESIGN bet:** D-347. **It broke:** B-85 reads
  100000 names in 8.7 ms, and the opening's longest frame is 5.7-8.9 ms, one 175 Hz frame at the
  first letter. A copy costs as much as the labels, so T-358 makes the playlist's items
  shareable first.
- **Assumed:** a substring is enough for names. **Would break if:** users type names with
  typos; then the fuzzy match comes back as its own row. **DESIGN bet:** D-347, R7.
- **Assumed:** a file's own name is what people type. **Would break if:** they type a folder
  name for a recursive list; then the label (the file's name) misses it.

## How to verify
- `just test` (725; palette's `file_names_match_by_substring_prefix_hits_first_capped` and
  `file_hits_cap_the_shown_and_count_them_all`), `just test-minimal` (584), both clippy runs
  and `just fmt-check` clean.
- `python -I scripts/chrome-test.py`, the T-336 case on 58 generated names (beach-01 .. 55,
  Sunset-Beach, x-zeb, zebra):
  - `zeb`: 2 file rows, the first is file 58 (zebra.png, which starts with it, before x-zeb.png),
    no command row. Enter goes to file 58, and zebra.png shows.
  - `SUNSET` finds Sunset-Beach.png, and Enter shows it.
  - `beach`: 50 of its 56 shown, first file 1. The box keeps its size and place.
  - Esc prints the longest palette frame.
  - `zoom in` still runs zoom_in, with 0 file rows.
  - No palette line names a file.
- `PALETTE_BENCH=1 python -I scripts/chrome-test.py` (through the fleet on testpc): B-85.
  100000 names. Read on the window thread in 8658 us and lowered on the worker in 6065 us. The
  worker's match per key: median 2618 us, max 3893 us, over 37 keys. The window thread's longest
  palette frame per opening: 8937, 6811, 5708, 5687 and 5746 us.
- On testpc, chrome-test passes 100 of 100 in 28 s. It needed two fleet fixes: its two fixtures
  shipped, and libjxl hidden without patchelf (testpc has none).
