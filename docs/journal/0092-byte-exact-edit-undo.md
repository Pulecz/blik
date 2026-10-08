# 0092 - Byte-exact undo for a lossless rotate (D-108, H-30)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-108 (new; amends D-048), D-061
- **Done when:** a lossless rotate + `u` gives back the original file byte for byte and with its
  mtime, in the trash and the memory store; old `inverse` records still undo; a bulk run in
  memory mode caps its originals in total

> Plain English for an owner who does not read Rust fluently.

## What + why
The 0.6.22 test (H-30) compared every photo with its original after the undos. On a re-run with
one rotate and `u`, 9 of 10 matched: the rotated photo looked right, but its bytes differed.

The reason was D-048 (journal 0043). A lossless rotate kept no copy of the original, because it
"needs no store". Undo turned the file back with the opposite rotation. The picture was the same,
but libjpeg-turbo writes the file anew: other bytes, and the EXIF orientation set to 1. The rotate
had already stored that orientation in the pixels. Any `cmp` against a backup, a dupe finder that
hashes bytes, or a sync tool would see a changed file.

The owner ruled that undo gives the file back exactly (D-108). A lossless rotate or flip now keeps
its original in the `[edit] undo` store, the same way a crop does:
- `trash` (default): the original moves to the trash. On the same drive that is a rename, so it
  copies nothing.
- `memory`: the original's bytes stay in RAM.
- `off`: no undo, as before.

`u` then puts the original file back, with the same bytes and the same modified time.

A bulk rotate in memory mode used to check the cap per file, so a 1000-photo run could hold
1000 originals in RAM. The cap is now the run's total: the files past `[edit] undo_memory_mb`
are refused, untouched, and the status line names the key.

The h30 test now also gets `--verbose` stamps for each edit landing and each edit undo or redo
(`blik: edit RotateCW: written, 12 ms`, `blik: undo edit: 1/1 back`). They give counts only and
never file names, so the log can be read on real photos.

## Concepts explained
- **Why rotating back is not the same file.** A JPEG stores compressed blocks plus a header.
  The lossless rotate rearranges the blocks without decoding them, so no pixel changes, but the
  file around them is written fresh: the Huffman tables, the marker order and the EXIF tag. Two
  files can show identical pixels and still differ in bytes.
- **One store for every edit.** `Sink::commit` used to ask what kind of edit it was writing
  (`Kind::Destructive` or `Kind::Lossless`). Both now take the same path, so that question and
  its type are gone: the undo policy alone decides.

## Key files walked
- `crates/blik-core/src/edit_undo.rs`:
  - `Sink::commit`: one path for every edit.
  - `EditUndo::Inverse`: kept so a record saved by 0.6.22 or older still undoes after the update.
- `crates/blik-core/src/edit.rs`:
  - `write_bulk`: the run-total memory cap.
  - tests `png_rotate_undo_brings_the_original_bytes_back`,
    `jpeg_rotate_undo_brings_the_original_bytes_back` (trash and memory),
    `an_old_inverse_record_still_turns_the_file_back`, `bulk_memory_undo_caps_the_whole_run`.
- `crates/blik/src/main.rs`: `poll_edit` (the edit stamp) and `stamp_undo`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the trash is on the photo's own drive, so keeping the original costs a rename.
  **Would break if:** the drive has no usable `.Trash-<uid>` (a read-only card, some FUSE
  mounts). Then a rotate is refused with the "no trash here" message, which before needed no
  trash. This is the same dependency the cull's Delete has had all along. **DESIGN bet:** D-108.
  UNVERIFIED: not tried on an exFAT card.
- **Assumed:** the trash crate falls back to the home trash only when the drive's own trash can't
  be made. **Would break if:** it falls back for a removable drive. A rotate on an SD card would
  then copy the original into the home trash (slower, but on the worker since journal 0091).
  UNVERIFIED.
- **Assumed:** keeping one more trash item per rotate is fine. **Would break if:** someone rotates
  thousands of photos and never empties the trash. That costs the photos' size once more, the same
  as trashing them would. The files stay in the trash, never deleted, as D-048 ruled for crops.

## How to verify
- `just test`: the four tests above, plus the older edit undo tests.
- `blik --verbose`, rotate a JPEG copy with alt+r, then `u`: `cmp` with a backup prints nothing,
  and `stat` shows the old modified time.
- The owner: `sh h30.sh` (H-30, rewritten), which checks 10 of 10 photos byte for byte after one
  rotate and its undo.

## Owner test (H-30, 2026-10-08, package 0.6.23, the owner's 10 photos)
Every check passed, and blik never froze:
- **The move to /tmp and its undo:** 16 ms and 223 ms; the longest frame was 0.5 ms.
- **The rotate and its undo:** one rotate written (146 ms), one undo with its file back.
- **The photos:** 10 of 10 identical to the originals, byte for byte, with 0 changed of any
  kind.
- **ctrl+c:** the clipboard holds one of the photos, byte for byte.

v0.6.23 is tagged on e5d5065. 0.6.22 was never tagged: its run found the rotate-undo bytes.
