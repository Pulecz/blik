# 0388 - optimize, strip, orient and recompress on the marked from the palette (T-337)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-346 (as built), D-331 (the palette's scope), D-070, D-094, D-100
- **Done when:** each of the four as a command with a config id, a confirm line that counts
  the files, progress on the plate, the result line; unit tests on generated files; a
  plugin-test or chrome-test case per verb; undo checked per verb or its absence said in the
  confirm line.

> Plain English for an owner who does not read Rust fluently.

## What + why
Four of the command line's batch verbs now run from the palette on the marked pictures, or
the shown one when none is marked:
- `optimize_marked`: smaller copies with the same pixels.
- `strip_marked`: copies without metadata. The ICC profile stays, and so does a turned
  photo's Orientation tag, as `blik strip` keeps them.
- `orient_marked`: copies turned upright, losslessly. A JPEG that cannot turn losslessly is
  skipped and counted.
- `recompress_marked`: JPEG XL copies that hold each JPEG's exact bytes.

None of them writes over a picture. Like the command line's verbs and like alt+s, they write
copies into the export folder (`export/` beside each picture, or `[batch] export_dir`). That
is why D-003 still holds: they are copy makers, not editors.

Each starts with a confirm line on the plate:

`strip 2 files: copies without metadata (the ICC profile kept), into .../export  (u deletes
the copies)  Enter runs, Esc cancels`

A fresh Enter runs it; any other key drops it. While it runs, the plate counts `strip 1/2
...`, and at the end the summary line comes, as for alt+s. u deletes the copies it made, and
U makes them again. recompress needs cjxl and blik's JPEG XL module. Without them the row
names what is missing before any line or file.

## Concepts explained
- **One runner for every copy maker.** alt+s (shrink) and alt+x (convert) already ran blik-core's
  batch runner on a worker thread, with progress on the plate and an undo that deletes the
  copies. The runner already knew optimize, strip, orient and recompress, because the command
  line uses the same code. So the new commands only pick the verb and its settings (the
  command line's defaults) and add the confirm line before the run.
- **Why a test fixture changed.** blik-core's test pictures carry a 300-byte stand-in colour
  profile. cjxl reads it as a corrupt JPEG and refuses ("Error while decoding the JPEG
  image"). The recompress part of the new test uses a plain generated JPEG instead. A real
  camera's profile is valid and does not hit this.
- **The minimal build.** Without libjpeg-turbo (`--no-default-features`), optimize skips a
  JPEG ("optimizer not compiled in") and orient fails it ("JPEG turn not compiled in"), as
  the command line does. The test checks those lines there.

## Key files walked
- `crates/blik-core/src/batch.rs`: `gui_fix_op`, `confirm_line`, the test on generated files.
- `crates/blik-core/src/input.rs`, `palette.rs`: the four commands in "export copies", refused
  where the other exports are (a book's page).
- `crates/blik/src/main.rs`: `confirm_fix`, `fix_key`, the confirm line held on the plate,
  the key gate, `blik: export done` / `export undone` under `--verbose`.
- `scripts/plugin-test.py`: `fix_cases` (FX).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the command line's defaults suit the GUI. **Would break if:** a user wants
  progressive JPEGs or a lossy orient; then it is a `[keys]`-free setting to add, not here
  yet. **DESIGN bet:** D-346.
- **Assumed:** the export folder is the right place for every verb. **Would break if:** a
  user expects strip to clean the original in place; the confirm line names the folder each
  time. **DESIGN bet:** D-070, D-346.

## How to verify
- `just test` (723; batch's `the_gui_fix_verbs_write_copies_and_leave_the_sources`: each verb
  through the GUI's own job and items on a turned JPEG with a camera tag, its copy in
  `export/`, stripped / upright / a `.jxl`, the source byte for byte the same), `just
  test-minimal` (582), both clippy runs and `just fmt-check` clean.
- `CASES=list python -I scripts/plugin-test.py`: 93 of 93, FX's 15 among them. Two JPEGs
  turned by EXIF with a Make tag, both marked. Esc drops a confirm line with nothing written.
  For each verb: the row's Enter shows its confirm line (2 files, the export folder, "u
  deletes the copies") and nothing is written; a second Enter writes both copies, the
  sources unchanged (stripped of the Make tag, 480x640 upright, no bigger, JPEG XL); u
  removes 2 of 2.
