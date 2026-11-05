# 0214 - XMP sidecars: the rating and label in the overlay (T-096)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-161 (Luminary's code under GPL-3.0-or-later, with a header), D-160
  (plugin G, built in), D-220 (the row closes on the overlay line; the filter is T-164's)
- **Done when:** `<image>.xmp` read built in (Luminary's `read_sidecar`, D-161 header);
  xmp:Rating and xmp:Label in the `i` overlay; unit tests on sidecar fixtures; a Luminary
  handoff asks whether blik writes sidecars when it marks.

> Plain English for an owner who does not read Rust fluently.

## What + why
Photo tools keep ratings and colour labels outside the picture, in a small text file next to
it: `DSC_0001.JPG.xmp` for `DSC_0001.JPG` (XMP, Adobe's XML format). Luminary, darktable and
digiKam write them. The `i` overlay now shows what such a file says: "XMP: rated 4 of 5,
label Blue", "XMP: rejected", or nothing when there is no sidecar. `[plugins] xmp = false`
turns it off. It is built into blik, not a WASM plugin: a plugin cannot open files (DESIGN
14.1), and the sidecar is a file.

## Copied, and what changed
The reading is Luminary's (`xmp.rs` at 0606b16, the header names it and D-161). It finds the
two values as attributes (`xmp:Rating="4"`) or elements (`<xmp:Rating>4</xmp:Rating>`) by
plain text search, no XML library, and falls back to darktable's `rating_stars`. Three
changes, each with a test:
- **A FIFO under the name hung it.** Luminary reads whatever exists at the name. A FIFO (a
  pipe that looks like a file) blocks the open until something writes to it, which on blik's
  window thread is a frozen window. blik opens the file non-blocking and reads it only when
  it is a regular file of at most 1 MiB (the Rust KB's lesson on files from a stranger's
  folder).
- **Entities were shown raw.** A label written as `R&amp;D` (XML's way to write `R&D`)
  showed as `R&amp;D`. Luminary's own writer escapes labels, so its own round trip changed
  them.
- **Single quotes.** XML allows `xmp:Rating='4'`; Luminary looked only for double quotes.

The text search itself is rewritten with `split_once` instead of byte offsets: the offsets
were safe (they come from finding ASCII text), but blik's lint against byte-slicing strings
flags them, and the rewrite is no longer than the original.

The four defects (these three and the Sony one from journal 0211) go to Luminary in its
handoff, which replaced the unapplied one of 2026-10-13 and carries its asks forward: record
the grant, one calibration, and the XMP questions (which labels Luminary writes, whether
blik should write sidecars when its user marks, whether Lightroom's `DSC_0001.xmp` naming
matters).

## Concepts explained
- **Non-blocking open.** Opening a FIFO for reading normally waits until a writer opens the
  other end. `O_NONBLOCK` makes the open return at once; blik then sees it is not a regular
  file and skips it.
- **A label is any text.** The overlay cuts it at 60 characters, counted as characters: a
  cut in the middle of a multi-byte character would panic (the Rust KB's byte-slicing
  lesson).

## Key files walked
- `crates/blik-core/src/xmp.rs` - `read_sidecar`, `read_small`, `parse`, `unescape`,
  `Sidecar::line`; Luminary's four tests and blik's (sidecars as Lightroom, digiKam and
  darktable write them, a rejected one, an entity, a FIFO, a folder, a file over 1 MiB).
- `crates/blik/src/main.rs` - read once per picture on the first `i`; its line before the
  plugin lines.
- `scripts/plugin-test.py` - O: a sidecar with Rating 4 and Label Blue gives the line; P:
  `xmp = false` reads nothing.
- `../luminer/image_viewer_organizator_handoff.md` - the rewritten handoff.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `<image>.xmp` is the naming that matters. **Would break if:** the owner's
  sidecars come from Lightroom or Capture One, which name them `<stem>.xmp`: no line shows.
  Asked of Luminary; a second name to try is a small change. **DESIGN bet:** D-161.
- **Assumed:** a text search finds the right attribute. **Would break if:** a sidecar holds
  `xmp:Rating` twice (a history, a second description): the first one wins.
- **Assumed:** reading a sidecar on the window thread costs nothing visible. **Would break
  if:** the folder is on a slow network mount: one more small read per picture, the first
  time `i` shows it.

## How to verify
- `cargo test -p blik-core xmp` - the fixtures, the FIFO, the folder, the big file,
  entities.
- `just plugin-test` - checks O and P.
- The owner's look is in H-90 (0.6.55).
