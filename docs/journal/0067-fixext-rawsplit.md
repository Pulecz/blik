# 0067 - `blik fixext` and `blik rawsplit`

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-085 (D-066 organize family, D-019 never overwrite)
- **Done when:** both print a plan without `--apply`; with it they rename / move without
  replacing anything and write an undo log `blik undo` reverses; fixext picks the extension
  from the bytes, rawsplit moves only the RAW half of a pair; tests on generated files +
  CLI.

> Plain English for an owner who does not read Rust fluently.

## What + why
Two more ORGANIZE commands. Like rename and datefolders, they only print a plan unless you
add `--apply`, never replace a file, and log every move for `blik undo`.

`blik fixext` looks at each image's first bytes, the same check `blik check` and the viewer
use (journal 0065). If they say another format than the name does, the file gets the
right extension: a PNG called `photo.jpg` becomes `photo.png`. An upper-case extension
stays upper case (`.JPG` -> `.PNG`). A sidecar named after the full file (`photo.jpg.xmp`)
is renamed along with it. A sidecar named after the stem (`photo.xmp`) still matches and
stays. Spellings that already fit count as right (`.jpeg`, `.tiff`, `.heif`). Files whose
bytes match nothing blik knows are counted and left alone. A second run finds nothing to do.

`blik rawsplit` takes the RAW half of each RAW+JPEG pair (`shot.jpg` + `shot.CR2`) and
moves it into a `RAW/` folder next to the photos, with its own full-name sidecar
(`shot.CR2.xmp`). The JPEG stays where it is, so the folder holds the photos to look at and
`RAW/` the originals. A lone RAW has no JPEG to pair with and is not touched. Undo moves the
RAWs back and removes `RAW/` again once it is empty.

## Key files walked
- `crates/blik-core/src/organize.rs` - `Kind::FixExt`, `Kind::RawSplit`, `plan_fixext`,
  `plan_rawsplit`, `claim`, `full_name_rests`, `canonical_ext`; `apply` / `undo` unchanged.
- `crates/blik-core/src/fileops.rs` - `RAW_EXTS`, `DirListing::names`.
- `crates/blik/src/cli.rs` - the two words in `run_organize` and its usage.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a RAW partner shares the JPEG's stem exactly (`shot.jpg` / `shot.CR2`).
  **Would break if:** a camera names them differently (`shot.JPG` / `shot_RAW.CR2`) -
  rawsplit then counts "no RAW partner". **DESIGN bet:** D-085.
- **Assumed:** an image's sidecar named after its stem belongs to the JPEG. **Would break
  if:** a RAW editor wrote `shot.xmp` for the RAW - it stays next to the JPEG.

## How to verify
- `make test` (organize.rs `fixext_renames_by_content_and_takes_full_name_sidecars`,
  `rawsplit_moves_the_raw_half_into_raw_and_undo_brings_it_back`; `tests/cli_organize.rs`).
- Owner (H-20, 2026-10-07, a copy of their 10 photos): fixext dry run 1 to move, 10
  already right; apply moved 1; rawsplit 1 moved, 10 without a RAW partner; `RAW/` held the
  .RW2; two `blik undo` restored both and removed `RAW/`; `renamed.png` back.
