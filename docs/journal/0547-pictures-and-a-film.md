# 0547 - Six pictures and a film for the README

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new (T-069; public_release_standard:D-024 asks for a picture, the film rule is the standard's)
- **Done when:** a reader of the README sees what blik does before reading how; one command makes the pictures again.

## What + why
The README described blik in words only. Now it has a film of 40 seconds and six pictures: one photo, the grid beside the
folder tree, sorting, comparing, four videos, the command search.

`just demo` makes all of them again in about 80 seconds, so they can follow a change of the look. It runs blik in the headless
sway of bench_kit, on a photo library made for it, inside a mount namespace that shows it as `/mnt/nas`: no folder of this PC
and nobody's photos can get in. The pictures are CC0 or public domain.

**The film** is blik driven by real key presses. The words under the window are not typed by hand: the script notes when it
pressed each key and burns the line in below the picture. The recorder may start later than blik, so the script finds the
first key's change of picture in the recording and sets its clock by that. The first try, set by blik's first frame, was 2
seconds off.

The pauses in the film are its pace. Everything else waits for what it needs: a key for the frame that took it, the last scene
for four running videos. A first take without that check showed one video where four were announced.

## What making them found
- **A video in HDR has a pale thumbnail** (T-538). libmpv's software path, which draws the thumbnails, does not squeeze HDR
  for a normal screen; the window does. The demo uses an SDR copy of that clip.
- **The tree's count stays** after a move by key (T-539): the title says 21 pictures, the row 22. Only a drag onto the tree
  recounts.
- **blik has no icon and no desktop file** (T-540), so no application menu lists it.

## Decision ledger
- **Assumed:** a repository host shows WebP pictures and opens a WebM behind a link. Breaks if: the mirror shows neither; then
  the pictures become PNG.
- **Risk:** each retake adds about 5 MB to the history for good. Retake for a visible change of the look, not for each release.
- **Rejected:** a GIF (the standard: nobody can pause it), the owner's photos, a recording of the owner's screen.
- **Trap:** with the tree in focus a digit names a target folder and moves nothing; the script goes back to the picture first.

## What this unlocks / next
- The logo (T-540), then the copy for the public (docs/public-release.md).

