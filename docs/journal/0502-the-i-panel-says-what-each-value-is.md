# 0502 - the i panel says what each value is

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-425 (built)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The `i` panel was up to seventeen lines without a name: two dates of which one is the file's, an exposure over four
lines, two lines of measured quality that decided how wide it was. T-506 builds INFO-A of round 5: the name and the folder
on top, then two groups of rows with the field's name dim at the left.

The two halves are apart in the code now. `info_view.rs` still collects one line per field of the config's list, as it
did. `info_panel.rs` decides where each stands: a table gives every field a group, a row and a place in the row, so
exposure, aperture and ISO meet on one row whatever the config's order. That part is plain data in and out, so its tests
need no window. The drawing knows nothing of fields.

**One plate.** The histogram, the colours and the loupe were plates of their own under the text. They are blocks of one now.
Its height is known only once the last block is drawn, and a plate must lie under its words. egui draws shapes in the
order they are added, so the panel first adds an empty shape, keeps its number, and puts the plate there at the end.

**The dates.** The file's own date shows only for a picture without a taken one. The taken date is read on a thread, so
the panel shows neither until that answer is in: a row that comes and goes for a moment reads as a fault.

**`[info] shows`.** `i` shows the full panel and hides it. `"short"` and `"both"` are the other two; `"both"` is how it
was. The suites that count presses name it.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two folders are enough to know where a picture is. **Would break if:** somebody reads the whole path off
  the panel; `copy_path` in the `:` list copies it.
- **Assumed:** 328 points fit every value on one or two lines. **Would break if:** a plugin writes a paragraph; it wraps
  and the panel grows down.

## How to verify
`LOOK=info,loupe python -I scripts/look-test.py`, `PARTS=info python -I scripts/video-test.py`,
`python -I scripts/plugin-test.py` (the IV cases step through all three levels).
