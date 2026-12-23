# 0529 - wide colours in compare, and a hint that says what b does

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-438 (T-527: compare only)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**The key was there and nobody could know.** The owner asked for a key that shows the other picture in the same place.
Hold `b` in compare does exactly that since T-051, but the line on opening said "b blinks", `?` said "blink", and
neither says what one gets. Both, the `:` palette and MANUAL.md now say "hold: the other picture in the same place".

**Wide colours in compare (T-527).** A photo with colours past sRGB lost them the moment `d` was pressed, in the one
view made for judging colours. A window has one colour space for everything in it, so the rule is: one wide picture
among those held or shown makes the whole window wide, and the sRGB pictures beside it are converted. `frame_is_wide`
asks that once per frame, before anything is uploaded.

**Why a pane's texture has a new key.** A pane keeps its texture while its picture stays. The same sRGB photo needs
other bytes beside a wide photo than beside an sRGB one, so "converted or not" became part of what the texture is
remembered by (`PaneKey`). Without it the riffle's first wide photo would leave the reference in the wrong colours.

**A branch that could not run.** My first version also converted strip tiles, and its test claimed that a very tall
strip goes up in tiles. The test failed: compare never cuts a strip into tiles, it scales it down to one texture. The
branch was dead code and went out; the test now checks the scaled strip.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 2 levels of movement in the sRGB photo are not seen. **Would break if:** someone compares an sRGB file
  with its own re-encode while a third, wide pane is open; `wide_colour = "off"` or closing that pane answers it.
- **Assumed:** a wide compare's extra conversion stays unnoticed in a riffle. It runs on all threads, once per picture.
  **Would break if:** very large sRGB pictures are riffled beside a wide one.

## How to verify
- `just wide-test`, 28 checks: a P3 photo beside an sRGB one within 2 levels of the calculated colours, `b` held shows it
  in the active pane, the sRGB photo within 2 of itself, a 300 x 20000 strip, `d` closes.
- `just compare-test` holds compare without wide pictures. It did not run with this commit: its rig refuses the box
  while another session compiles here. It runs on the package at the release.

## Standard feedback
- Helped: rule 8's habit of testing the claim, not the code: the tile claim was false.
- Hurt: nothing.
- Never applied: nothing new.
