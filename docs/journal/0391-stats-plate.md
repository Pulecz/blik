# 0391 - `blik stats` on a plate in the GUI; dupes stays alt+d (T-339)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-348 (as built), D-331 (the palette's scope), D-077 (`blik stats`), D-271
  (alt+d), the plan's R8
- **Done when:** what dupes adds over alt+d ruled at this row's plan start; the plate's unit and
  chrome-test cases; stats' numbers equal the CLI's on a generated set.

> Plain English for an owner who does not read Rust fluently.

## What + why
`stats_report` ("stats: a report on the marked or the list") shows `blik stats`'s report inside
the GUI. It reports on the marked pictures, or on the whole list when none is marked:
- the count, the size and the formats;
- the smallest and largest picture;
- the capture dates, with a line per day;
- the cameras and the lenses;
- the ISO, focal length and aperture spreads.

While the files are read, the plate says `stats: reading 12 files`. The box then opens with a
heading such as `Stats - 12 files (the list)`. The wheel scrolls it, and Esc closes it. Like
the CLI's report, it holds no file names.

**dupes stays alt+d**, as ruled (R8). The ruling said alt+d's plate line would gain the group
count, but that line already names it, and has since T-101: `5 near duplicates marked, the
sharpest of 3 groups kept (5 marked)`. That premise in the plan was wrong, and nothing was
added for it. There is no group walker.

## Concepts explained
- **The same text as the command line.** The plate does not count anything itself. It calls
  the function `blik stats` prints (`stats::gather(...).render()`) and shows its lines. So the
  GUI and the CLI can never disagree, and the test can compare them line by line.
- **Why a worker thread.** The report reads each file's header and EXIF. On a slow mount
  (sshfs), a few hundred files take seconds. Reading them on the thread that draws the window
  would freeze it, so a worker (`blik-stats`) reads and sends back the text (D-107).

## Key files walked
- `crates/blik/src/stats_ui.rs` (NEW): `StatsPlate` (reading, then shown), `open_stats`,
  `show_stats`, `close_stats`.
- `crates/blik-core/src/stats.rs`: `plate_heading` and its test.
- `crates/blik-core/src/input.rs`, `palette.rs`: `StatsReport` in the "view" group.
- `crates/blik/src/main.rs`: the execute arm, Esc while the box is up, the key gate.
- `scripts/chrome-test.py`: the T-339 case.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a report with no file names is enough. **Would break if:** a user wants to see
  which files lack a date; then that is a filter (T-200's ctrl+f), not this plate. **DESIGN
  bet:** D-348.
- **Assumed:** "the marked, else the list" is the right scope. **Would break if:** someone
  expects "the shown picture" when none is marked, as the cull keys work. The heading names
  the scope each time.

## How to verify
- `just test` (726; stats' `the_plate_heading_names_the_count_and_the_source`), `just
  test-minimal` (585), both clippy runs and `just fmt-check` clean.
- `python -I scripts/chrome-test.py`: 106 of 106, in 27 s on desktop. The set is three JPEGs
  with set EXIF (Make TestCam, Model T-1, dates on two days, ISO 100 / 400 / 800) and a PNG.
  - `stats report` + Enter on the list: 4 files, and the report's 10 lines equal `blik stats`
    on the four.
  - The box keeps its size and place from its first frame.
  - Esc closes it, and blik runs on.
  - m on s1 and s2, then the plate: 2 files, and its 9 lines equal `blik stats s1.jpg s2.jpg`.
