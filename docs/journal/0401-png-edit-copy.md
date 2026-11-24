# 0401 - A PNG edit copy for PNG-only editors: `copy = "png"` (T-356)

- **Date:** 2026-11-24
- **Commits:** see the git log for T-356 (the code with this entry)
- **Tier:** 2
- **Decisions:** D-354 (refines D-089)
- **Done when:** the value parsed and unit-tested; chrome-test's open-with case on a JPEG with
  `copy = "png"`: the PNG copy made and shown, a stand-in's PNG save shown, the original untouched;
  the satty example uses it

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's satty test worked on a PNG. On a JPEG it could not work: `copy = true` gives satty
`photo (edit).jpg`, and satty 0.22 refuses to save any name that does not end in `.png`, so the
drawing is lost when satty closes.

`copy = "png"` (D-354) gives the program `photo (edit).png` instead:
- blik's own decoders read the photo upright, with the camera's EXIF turn applied;
- blik writes the pixels as PNG, carrying the EXIF and colour profile with the orientation tag reset
  to "upright".

This runs on a worker thread, since a 20 MP photo takes a second or two and makes about 40 MB of
PNG. Then the copy joins the list right after its original and is shown, satty starts on it, and
blik reloads it when satty saves (the D-089 mtime watch, unchanged). The shipped satty example now
uses `copy = "png"`; swappy's stays `copy = true`.

Mistakes in the setting fail loudly, never quietly onto the original:
- the start-up check stops on a `copy` that is not `true`, `false` or `"png"`, naming the file, the
  line and the key;
- the parser skips such an entry rather than falling back to "edit the file itself", because that
  fallback would let an annotator write over the original.

## Concepts explained
- **An enum for the setting:** `copy` was a yes / no (`bool`). It is now `EditCopy` with three
  values, `Off`, `Same` and `Png`. A Rust `match` over it must name every value, so the compiler
  found every place that needed the new case (the chooser's "(on a PNG copy)" label, the launch).
- **The worker and the poll:** the window thread starts a thread that makes the copy and sends the
  result down a channel. Each frame, `poll_png_copy` looks at the channel without waiting
  (`try_recv`) and finishes the job when the result is there. While the copy is being made, the
  folder watch holds its batches (`own_file_work`), so the new file is not listed twice.

## Key files walked
- `crates/blik-core/src/open_with.rs`:
  - `EditCopy` and its parse;
  - `png_copy_for_edit`: decode upright, encode PNG, write without clobbering;
  - unit tests: the parse and the skip; an EXIF-6 JPEG gives a 40 x 60 upright PNG, its tag reset;
    a second copy is `(edit) (1).png`; the original's bytes unchanged; an SVG refused.
- `crates/blik-core/src/fileops.rs` - `write_new_retrying`: a new file under the first free name
  (`create_new`, D-019), synced, a partial file removed on a failed write; a unit test.
- `crates/blik-core/src/config.rs` - `check_open_with`: `copy` is `true`, `false` or `"png"`; a
  unit test for both refusals with their lines.
- `crates/blik/src/main.rs`:
  - `open_with_entry` starts the worker for `Png`;
  - `poll_png_copy` lists, shows and hands the copy over;
  - `hand_to` starts the program and watches the file.
- `scripts/chrome-test.py` - the T-356 case: a JPEG stored 600 x 400 with EXIF orientation 6. A
  stand-in editor refuses any name but `.png` and saves a square PNG when the test says so (a FIFO,
  no sleep). The case checks:
  - blik's `open_with png copy` line;
  - the copy upright (400 x 600) at list position 2;
  - the square save drawn;
  - the JPEG's sha256 unchanged.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the editor saves over the path it was handed (satty's `--output-filename {path}`).
  **Would break if:** satty's save writes elsewhere (its save-as); blik then shows the unsaved
  copy, as with `copy = true`. **DESIGN bet:** D-089.
- **Assumed:** the pixels blik decodes are what the user wants to annotate. **Would break if:** a
  photo needs colour management to look right; the copy carries the ICC profile, but satty may
  ignore it, as it did before with `copy = true`.
- **Assumed:** the first frame is enough for an animation. **Would break if:** someone annotates a
  GIF and expects the animation kept; satty saves a still either way.

## How to verify
- `just test`: the open_with, fileops and config tests named above.
- chrome-test's T-356 case on testpc: 8 of 8 runs with the dev binary (2026-11-24 12:48 - 12:56),
  then 3 of 3 on 0.6.122's package binary (installed-test and two chrome runs), 116/116 checks
  each: `PASS e with copy = "png" on a JPEG makes 1 (edit).png, upright (400, 600), shown next to
  1.jpg` and `PASS the stand-in's PNG save is shown, the JPEG's bytes unchanged (True)`.
- Route H166 on the package binary: 3/3 alone, 140/140 with every route (`ROUTES=all`).
- The owner's h166-satty.sh (H-166, run 1, 2026-11-24 13:46, on the installed 0.6.122-1 whose
  /usr/bin/blik matches the package's sha256): all four CHECKs ok (the PNG copy made, blik reloaded
  satty's save, the copy on disk a PNG, the JPEG unchanged) and "was your line in blik's picture?"
  answered y. 0.6.122 tagged on it.
- `ROUTES=h166 BLIK=... python -I scripts/route-replay.py`: route H166 starts blik with h166-satty.sh's
  exact command line from its run folder, the shipped satty argv on a stand-in that refuses any
  name but `.png` and saves when the replay writes its FIFO.
