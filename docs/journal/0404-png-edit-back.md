# 0404 - satty's edit comes back in the original's format (T-362)

- **Date:** 2026-11-24
- **Commits:** see the git log for T-362 (the code with this entry)
- **Tier:** 2
- **Decisions:** D-356 (refines D-354)
- **Done when:** unit tests (the way back beside the original, never over a file, the PNG removed
  only after the write, HEIC refused with the PNG kept, spawn's exit signal); chrome-test's
  openwithpng saved and unsaved cases on testpc; the owner's h167-satty-back.sh

> Plain English for an owner who does not read Rust fluently.

## What + why
With `copy = "png"` (journal 0401) satty edits `photo (edit).png`, because it saves PNG only. The
owner passed H-166, then asked: "So then user has to convert it back to e.g. jpg, hmm maybe we can
offer to convert back to the original file format?" Then the ruling: "don't trash the png, just
delete it straight away ... blik can always convert to png again from the original. keep it simple
dude."

So when the program closes, blik looks at the PNG:
- **Saved** (its modification time moved since blik wrote it): blik writes the edit in the
  original's format, `photo (edit).jpg`, beside it. The original's EXIF and colour profile are
  carried, with the orientation reset, since the pixels are upright. Then blik deletes the PNG,
  puts the JPEG in the PNG's place in the list, and shows it if the PNG was shown.
- **Not saved:** blik deletes the PNG, and it leaves the list.
- **A PNG original:** its edit is already in its format and stays.
- **A format blik cannot write** (HEIC, JPEG XL, TIFF, ...): the PNG stays, with an alert.

No new setting: `copy = "png"` means "PNG in, the original's format out". JPEG is written at
`[edit] jpeg_fallback_quality` (95, blik's quality for re-encoding an edit). WebP and AVIF use
`[batch]`'s qualities.

## Concepts explained
- **Hearing the program close:** blik starts the program and a small thread waits for it to end.
  Since 0.6.15 that thread only cleaned up the finished process. Now it also sends one message on a
  channel when the program ends, and the window checks that channel each frame.
- **Saved or not:** blik remembers the PNG's modification time from when it wrote it. A different
  time at the exit means the program saved.
- **Delete only after the write:** the new file is written to a fresh name and flushed to disk
  first (`write_new_retrying`, never over a file, D-019). Only then is the PNG removed. A failed
  decode or write leaves the PNG where it was.

## Key files walked
- `crates/blik-core/src/open_with.rs`:
  - `spawn` returns the exit receiver;
  - `back_from_png`, `Back` and `BackQuality`;
  - unit tests:
    - an EXIF-6 JPEG's copy comes back as an upright JPEG under `(edit) (1).jpg` beside a file
      that already holds `(edit).jpg`, the PNG deleted, the original unchanged;
    - a PNG original's edit stays;
    - HEIC is refused with the PNG kept;
    - a PNG that does not decode is kept, nothing is written;
    - `true`'s exit is heard.
- `crates/blik/src/main.rs`:
  - `PngBack`, one per PNG edit handed out;
  - `poll_png_backs`: the exit, the worker, the unsaved delete; `png_back_done`;
  - `list_swap_file`: the PNG's list item leaves, the new file takes its place.

  `--verbose` prints `blik: open_with back NAME` and `blik: open_with png removed NAME`.
- `crates/blik/src/folder_watch.rs` - the watch holds its batches while a way back runs.
- `scripts/chrome-test.py` - the T-356 case goes on:
  - the stand-in saves, then exits on the test's word: `1 (edit).jpg` is a JPEG with the square,
    at list position 2, the PNG gone, the original unchanged;
  - on 2.jpg the stand-in exits without a save: `2 (edit).png` is gone from disk and list, no
    jpg written.
- README, default-config.toml: the satty line says what happens at the close.

## Results on 0.6.123
- chrome-test on testpc with the package: 118 of 118, the openwithpng case's save-and-close and
  close-unsaved halves included; dialog-test 32 of 32.
- The package's replay: 145 of 145, h167-satty-back's checks among them.
- The owner's h167-satty-back.sh with real satty on the installed 0.6.123 (H-167, 2026-11-24): every
  CHECK ok; `photo (edit).jpg` a JPEG, the PNG gone, the original unchanged; the line seen (y).
- The release's video suite on testpc: 454 of 454 on its third full run; clipback FAILed in two of
  the three (its ring kept no frame), opened as T-372, not a change of this release's.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the program's process ends when its window closes (satty and swappy do). **Would
  break if:** a program hands the file to a running instance and exits at once (`gimp` with a
  window already open). blik would then see an exit before any save and delete the PNG while that
  instance still edits it. **DESIGN bet:** D-356; a program like that wants `copy = true`.
- **Assumed:** a later modification time means a save. **Would break if:** a program touches the
  file without saving (a lock, a metadata write); blik then writes a JPEG of the unchanged copy,
  which is harmless.
- **Risk:** the lossless PNG of the edit is gone (the owner's ruling); the JPEG softens thin lines
  and text a little at quality 95.
- **Limit:** blik quitting before the program closes leaves the PNG.

## How to verify
- `just test`: the open_with tests named above.
- chrome-test's openwithpng case on testpc (dev binary, then 0.6.123's package).
- The owner's h167-satty-back.sh with real satty; `ROUTES=h167 python -I scripts/route-replay.py` replays
  its exact start with the stand-in (dev: PASS; 0.6.122: step 4-5 FAILs, no jpg, the PNG kept).
