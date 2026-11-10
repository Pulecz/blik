# 0294 - camera RAWs open by their embedded preview

- **Date:** 2026-11-11
- **Commits:** (this) `raw` module, the RAW branch of `decode_dispatch` / `profile_of`, the
  prefetch's and the grid's swap to the preview JPEG, `scan::set_list_raws` +
  `drop_paired_raws`, `i`'s format line
- **Tier:** 2
- **Decisions:** D-286 (the ruling), D-288 (the reader, S7)
- **Done when:** S7 PASS and its reader's D-nnn; a RAW of each of the nine formats among the CC0
  fixtures opens by its largest embedded JPEG, turned by its orientation; a RAW with a
  same-named JPEG stays its companion; the cull keys move a RAW with its companions and u brings
  it back; `i` names the RAW and its preview's size; fixture tests per format (D-051); a DESIGN
  section (T-053).

> Plain English for an owner who does not read Rust fluently.

## What + why
Until now a folder of RAW files looked empty in blik: RAWs were only companions that travel
with their JPEG. D-286 ruled that a RAW opens by the JPEG the camera stored inside it, and S7
showed blik's own reader finds the largest one in every format (D-288). Now a RAW with no
same-named picture is an item of the list, shown, zoomed, culled and undone like any photo; a
RAW beside its JPEG stays what it was, the JPEG's companion, so a RAW+JPEG card still shows each
shot once. `i` says `RAW (NEF), preview 5568 x 3712`.

## Concepts explained
- **Turning a RAW into a JPEG early.** The new `raw::preview_jpeg` cuts the preview out of the
  RAW and replaces its EXIF block with a tiny one that holds only the RAW's orientation (a
  preview usually has none of its own, or a wrong one). From there the viewer, the grid and the
  batch decoders see a plain JPEG, so everything blik already does for JPEGs applies unchanged:
  libjpeg-turbo, the fast scaled first paint, the turn in strips for big pictures, colour
  management if the preview carries a profile.
- **One item per shot.** A scan now lists RAWs when the GUI asks (`set_list_raws`, the CLI's
  batch commands never do), then `drop_paired_raws` removes each RAW whose folder holds a
  same-named picture, and each second RAW of one name (`a.cr2` beside `a.dng`). Both stay
  companions of the item that remains, so moving it moves them, and no cull pulls another item
  off the disk behind the list.
- **Refused, not misread.** A file the extension or its signature calls a RAW but that holds no
  JPEG gets a clear error ("a RAW file without an embedded JPEG preview"); it is never handed to
  the TIFF decoder, which would show its tiny RGB thumbnail or garbage.

## Key files walked
- `crates/blik-core/src/raw.rs` (NEW) - `is_raw` (the nine extensions, RAF / CR3 / ORF / RW2
  signatures), `find_preview` (the TIFF walk, RAF's header, CR3's CMT1, the marker scan),
  `preview_jpeg`; tests build each container shape small, and read the nine CC0 files when
  bench/images/public-raw is fetched.
- `crates/blik-core/src/decode.rs` - `decode_dispatch` and `profile_of` take the preview.
- `crates/blik-core/src/prefetch.rs`, `thumbs.rs` - the swap before their JPEG fast paths.
- `crates/blik-core/src/scan.rs` - `set_list_raws`, `is_listed`, `drop_paired_raws`.
- `crates/blik/src/main.rs` - `format_line`, `set_list_raws(true)` at start.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the largest JPEG is the preview (D-288). **Would break if:** a maker stores a
  larger JPEG of something else.
- **Assumed:** the RAW's IFD0 orientation is the shot's (RAF: its JPEG's EXIF). **Would break
  if:** a camera writes the turn only into a maker note.
- **Risk:** the tree's per-folder counts (`counts.rs`) count pictures only, so a folder of lone
  RAWs still counts 0 there; the list itself holds them.
- **Risk:** `i`'s camera lines read EXIF through kamadak-exif from the file, which reads the TIFF
  RAWs (CR2, NEF, ARW, PEF, DNG) but not CR3, RAF, ORF or RW2; those show the format line and
  sizes, not the camera.
- **Risk:** Samsung's SRW is in the companion list but not among the nine formats ruled; a lone
  SRW is not listed.

## How to verify
```
just test        # raw::tests (each container shape, the nine CC0 files when fetched),
                 # scan::tests (one item per shot), cull::tests (a lone RAW's move and undo)
python -I bench/fetch.py --manifest bench/images/SOURCES-raw.toml --pause 2
python -I bench/make-sets.py --set public-raw
```
Results (2026-11-11): the tests above PASS, `just test-minimal`, clippy on both feature sets and
`just fmt-check` clean. Headless on the window (bench_kit's rig, a scratch runner not kept): each
of the nine CC0 files opened to a first paint with no error line, 6.3 (CR2) to 38.6 ms (RAF's
4416 x 2944 preview) from the read to the decoded fit copy.
