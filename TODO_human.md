# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
as numbered steps and prints them in chat the moment it adds them; the owner deletes an
item once it is done. Results go to the journal or DESIGN, never back into this file;
`git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | numbered steps, each with its command inline, only what the owner's
hands must do, never a pointer to a spike doc, literal values only (no variable set in an
earlier step or session), never a secret (a password is restated in chat, never written
here) | what to report back, only for what the LLM cannot read itself (standard rule 4;
older items get the shape when next touched). A decision item carries the proposal, each
option and the done-when in its own text, never a pointer to DESIGN or TASKS (CLAUDE.md,
2026-10-11).

A package test is a script (D-096): `sh hNN.sh` in the repo root. It says what each step does,
waits for Enter at the GUI steps, and logs everything to `hNN.log`, which the LLM reads itself.
Report back "done", plus anything that looked wrong.

## Run now
- **H-71** (2026-10-16, the package test of 0.6.40; tags v0.6.40) JPEG XL read through the system
  libjxl (T-105): a 12 MP file decodes in about 26 ms instead of 191. The package now depends on
  `libjxl` (makepkg -s installs it if missing).
  1. Build and install the package (done 2026-10-16; h71 passed, but its two files were the same
     photo).
  2. Run the second test from the repo root; it makes six different JPEG XL pictures and asks
     one y / n question:
     ```
     cd ~/playground/claude/image_viewer_organizator && sh h71b.sh
     ```
  Report back: "done" (the LLM reads h71b.log).
- **H-72** (2026-10-16, the package test of 0.6.41; tags v0.6.41; run after H-71's h71b) The strip
  view (T-085): a tall strip opens fitted to the width at its top; the wheel scrolls, Ctrl+wheel
  zooms; PageDown / Space a screen down (at the bottom the next picture), PageUp up, Home / End
  its ends. Other pictures keep their keys.
  1. Build and install the package:
     ```
     cd ~/playground/claude/image_viewer_organizator/dist && makepkg -sircf
     ```
  2. Run the test from the repo root; it opens three CC0 test strips and a photo and asks two
     y / n questions (the wheel and Ctrl+wheel are yours to judge: not replayed headless):
     ```
     cd ~/playground/claude/image_viewer_organizator && sh h72.sh
     ```
  Report back: "done" (the LLM reads h72.log).

## Parked
Items the owner put off: moved here unchanged, steps and all; nothing waits on one, no
session chases it until the owner moves it back to Run now or Decide.
- **H-57** (2026-10-12, rules T-072) Should the cull keys work inside the collage? Today
  the collage refuses them ("1: not in the collage yet - close it first (w)"), so you leave
  the collage to cull. The script works on a copy of `~/tmp/blik_test/PHOTOS` in
  `~/tmp/blik_test/h57` (removed at the end) with scratch config folders and two targets set
  for the run, 1 = keep and 2 = reject. In blik:
  1. w: the collage; arrows move the accent frame between the photos;
  2. on a photo you would cull, 1: the refusal line, nothing moves;
  3. today's way: w (back to the framed photo), 1 or 2 (moves it), w (the collage again);
  4. u: undo the last move (u is not refused inside the collage);
  5. Enter / Enter: the framed photo full size and back (no culling there either);
  6. cull a handful as on a real card, then q.

  The script checks every photo is accounted for, then asks for one word:
  - **yes:** 1-9, Delete and u act on the framed photo and the page refills without it;
    rotate / flip / crop stay refused. A design note and a done-when come to you first.
  - **no:** the collage stays a viewing mode; the line becomes "1: not in the collage - close
    it first (w)"; T-072 is closed.
  - **unsure:** T-072 stays open.

  Plus one line why. Everything goes to `h57.log`.
  ```
  cd ~/playground/claude/image_viewer_organizator && sh h57.sh
  ```
  Report back: "done" (the LLM reads h57.log).

## Decide
