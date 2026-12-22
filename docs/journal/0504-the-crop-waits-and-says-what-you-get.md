# 0504 - the crop waits, and says what you get

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-427 (built, its crop part)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
alt+c pressed a moment after a step said "wait for the image to decode" and forgot the key. T-508: it remembers which
picture the crop is for and starts when that one is on screen. Esc, another command, another picture or a file that
cannot open end the wait.

"On screen" is stricter than before. Right after a step the window still holds the texture of the picture before, and the
old check only asked whether there was one. A fast right, alt+c could frame the new file by the old one's size. Now the
texture's own picture must be the current one.

**The line** at the bottom left says what the file will be: size, shape, place, then the keys. The shape is named when it
is one of the shapes shift knows, within one per cent, because a JPEG's grid moves the frame by a few pixels. The small
label on the frame went: it said the same number twice.

**Two faults found by the new test.** egui reports a drag only after the pointer has moved a few pixels, so the frame began
where the hand already was, not where it pressed. And the last move and the release often come in one frame, in which
egui says "stopped" and no longer "dragged": the end of a quick drag was lost. The frame now goes from the press to the
release.

The crop has a file of its own (`crop.rs`); `main.rs` lost 370 lines.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** thin grey lines at the thirds are seen on every picture. **Would break if:** a mid-grey picture hides
  them; `[edit] crop_thirds = false` is for whom they disturb, a brighter line would be the answer for the others.

## How to verify
`LOOK=crop python -I scripts/look-test.py` (a 40-megapixel picture nothing has read ahead; the written file's size).

## GUI KB feedback
A drag in egui: take the start from `press_origin()`, and handle `drag_stopped()` like `dragged()`; else a fast drag
loses its first and its last pixels.
