# 0468 - canvas round 3: pictures, the single view, tools (H-190)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-401 (a canvas approved before a big UI build), D-402 (the single view behind a
  switch), D-400 (picture tiles drawn on their own)
- **Done when:** H-190 has the owner's pick on each point, and each pick is a build row.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Eight open GUI rows change where things sit, so each needs a drawing the owner approves before
any code (D-401). Drawn one by one they are eight reviews; drawn together they are one, and two
of them turn out to be the same thing: the folder slider (T-457) is what a picture's strip
(T-483) can show in its band, and the picture bar's hit area (T-449) is then the strip's height.
The single view (T-482) takes over what was left of T-456, one bar for pictures and videos.
The round is a new page on the same private canvas (a private page),
rounds 1 and 2 untouched: a sheet of nine points with a proposal and the case against it, and
four boards at 1:1 on public CC0 pictures.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **One control, one meaning:** the strip's band is time on a video and place in the folder on a
  picture. That is the round's real question (PIC), and its case against stands on the board.

## Key files walked
- `TODO_human.md` (H-190), `TASKS.md` (the eight rows' status).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a thumbnail for any place in a folder comes fast enough from the nearest cached
  one. **Would break if:** a large folder has no thumbnails yet; then the plate shows the number
  and the name first. To measure before T-457 is built.
- **Assumed:** blik can draw the frame under the pointer of a video without thumbfast. Not
  measured; a spike before that part of T-482.
- The boards were checked in an offline drawing of the same files (no text cut, every frame as
  tall as its content), not on the canvas itself.

## How to verify
The canvas opens on "Round 3" with six boards; `just docs-check`.
