# 0077 - `blik dupes`: exact and near-duplicate images (T-035)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-092; builds on D-090 (S11's dHash), D-065 (the batch list), D-019 (report
  only, nothing replaced)
- **Done when:** S11 verdict, then tests on generated near-copies; report only, aggregate
  output (the summary line).

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik dupes INPUT...` lists duplicate images and never deletes anything.
- **Exact copies:** the same bytes under another name or in another folder. Only files of
  the same size are compared. A fingerprint of the bytes picks the candidates, and a full
  byte compare confirms them, so two files are never called copies by a fingerprint alone.
- **Near copies:** the same picture saved again (JPEG quality 20 or 50, PNG), made smaller,
  or cropped by a few percent.
  - blik decodes each picture upright and shrinks it to 9x8 grey cells. It writes one bit per
    neighbour pair: the dHash from spike S11.
  - Two pictures whose 64 bits differ in at most 4 places are listed together.
  - An exact copy is shown once, in its exact group, not again among the near ones.

The default of 4 is measured in the tests on a 1200x800 generated photo:
- the copies land at 0-2 bits;
- the same scene with the camera moved 40 px (a burst neighbour) at 6;
- other scenes at 21-30.

4 keeps a gap on both sides. `--threshold 6` and above starts joining burst shots, which is
grouping, not duplicates.

`--json` writes one line per group for scripts. a media library organizer, the media catalog, has a duplicate
finder only for videos; it can call this for images (handoff written to ../a media library organizer, 2026-10-07).

## Concepts explained
- **Hash, then compare.** A hash turns a whole file into one number. Equal files always give
  equal numbers; unequal files almost never do. Comparing numbers is cheap, so the slow byte
  compare runs only for the rare candidates.
- **Union-find.** If A looks like B and B looks like C, all three end up in one group, even
  when A and C differ a little more. `max_distance` reports how far the group spread from
  its first file.

## Key files walked
- `crates/blik-core/src/dupes.rs`:
  - `dhash`: the 9x8 cells, with alpha mixed over grey;
  - `find`: probes on up to 6 workers, exact buckets, the near union-find;
  - `Report::line`; `json_line`.
- `crates/blik/src/cli.rs` - `run_inspect` gained `dupes`, `--threshold`, `--json`, `-j`.
- `crates/blik/tests/cli_dupes.rs` - the binary: groups, `-r`, JSON on stdout + summary on
  stderr, the usage error.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** comparing every picture with every other is fast enough. 10 000 pictures are
  50 million comparisons of two numbers, well under a second. The decode is the slow part:
  each picture is decoded in full. **Would break if:** a 100 000-photo library - then a
  bucketed search, or the scaled-down JPEG decode, is the fix.
- **Assumed:** the generated photo stands in for real ones. **Would break if:** real burst
  shots sit closer than 4 bits and show up as "near duplicates". They are near duplicates in
  a sense, and `--threshold 2` narrows it. H-24 runs it on the owner's test photos (summary
  only). **DESIGN bet:** D-092.
- **Assumed:** a cut-off file still belongs in the exact check. A copy of a broken file is
  still a copy; it is counted as "not decodable".

## How to verify
- `make test`: `dupes::tests` (prints the distances with `--nocapture`), `tests/cli_dupes.rs`.
- Owner (H-24): `blik dupes -r` on a copy set with a duplicate and a resized copy.

## a media library organizer's request (arus_request.md, 2026-10-07, a media library organizer journal 0207) - both asks taken
a media library organizer keeps 2.6 M of its pictures inside pack files that have no path blik could open. So it
will compute the same hash itself, in Go, and asked for an exact, fixed definition.
- **The hash is now a contract: `blik-dhash-v1`** (docs/dhash-v1.md, D-093). The first
  version shrank the picture to 288 px with a resize filter before averaging; that cannot be
  reproduced bit for bit in another language.
  - v1 averages the cells straight from the full upright picture, in integers only: Rec.601
    grey, alpha over grey 128, exact cell bounds, cross-multiplied compares.
  - The distances above barely moved (the 160 px thumbnail went from 1 to 2 bits). A 640 px
    thumbnail hashes 0 bits away from the original on the generated photo.
  - Five small PNGs in `crates/blik-core/tests/data/dhash/` carry the expected hashes. One of
    them (9x8, one pixel per cell) is also checked against the bit rule written out by hand
    in the test.
- **`--files-from FILE|-` (`-0` for NUL-separated)** on check, stats and dupes, for long
  lists of selected files.
- Not taken: nothing; a media library organizer needs no group id and keeps the JSON Lines shape.

## Owner test (H-24, 2026-10-07)
On the h24 copy set, `blik dupes -r` found:
- the exact pair (8971776 bytes each);
- the half-size copy at distance 3;
- a second near group at distance 0, `aligned.jpg` + `odd.jpg`. Both are crops of the same
  top-left region (1024x768 and 1000x750), so the same picture: correct. The H-24 text that
  predicted "in no group" was wrong.

`--json` gave the three lines. On the owner's PHOTOS test set, 17 of 22 photos fell into 5
near groups at the default threshold 4. Whether those are true repeats is open: the owner
checks group by group in H-25, and only the per-group verdict comes back. Tagged v0.6.16 ->
c441fa5.

## Owner check on real photos (H-25, 2026-10-07)
On the owner's PHOTOS, 22 files (10 originals and 12 exported copies in `export/`, left from the
alt+s / alt+x tests) gave 5 near groups at distance 0-1. Each group was one original with its
own resized / WebP / AVIF copies: exactly what the finder is for. Two separate shots of the same
garden view (minutes apart) stayed apart. The default threshold 4 holds on real photos.

The check itself was a poor one: it asked the owner to eyeball what a script could have counted
by file stem. Owner tests are now scripts (D-096). Tagged v0.6.17 -> 157c082.
