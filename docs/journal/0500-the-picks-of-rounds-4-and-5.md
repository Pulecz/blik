# 0500 - the picks of canvas rounds 4 and 5

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 1
- **Decisions:** D-420 to D-429

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner answered H-192 point by point. Every point is a row in the ledger, with what speaks against it, and DESIGN 45 (the
screens) and 46 (the grid and the tree) say how each is built. Two releases: 0.6.148 has the strip as a video's default, its
height, and the screens; 0.6.149 has the grid, the tree, the filter and bursts.

**H-195 is closed, no bug.** The check of h187 waits for a press on the band. The owner hovered, saw the plate say "10 of 10",
and took it as done. The hover moves nothing by design. A step that asks for a click must say so in its first word.

**What the drawing had wrong.** Board BAR used `taken:`, `type:` and `OR`. The media library organizer's code (its `parseQuery`)
knows none of them for a picture: the day is `date:`, the file type `format:`, "either" is `a|b`, and its `type:` is a video's
kind. The board was drawn from memory of the idea, not from the code. The words now come from the code.

**Square cells go.** The owner was not sure they are needed. With the average shape of the folder's first pictures, a
folder with as many portraits as landscapes comes out square by itself, so the setting would only matter in a folder of
one shape, where it wastes a quarter of the screen.

**How a burst is judged** was the owner's question. blik already reads the taken time for shift+o: EXIF first, then the file's
modification time (`capture.rs`). A camera's burst has the same or the next second in EXIF. The modification time is kept by a
card reader and by `cp -a`, and reset by a plain copy or a download, where fifty pictures get the same second. So it counts,
but drawn dashed, and a long run of it is taken for a copy. ctime changes on every rename and move and is never read.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** fifty pictures say what shape a folder has. **Would break if:** a folder starts with fifty portraits
  and goes on with landscapes: its cells are upright, nothing is cut.
- **Assumed:** a user tells a dashed line from a solid one. **Would break if:** the plate's "by file time" is not read.
- **Assumed:** reading the taken times of a big folder is cheap enough to do in the background. It is measured
  before the default is set (plan step 20).

## How to verify
`just docs-check`; H-192 and H-195 are gone from TODO_human.md.
