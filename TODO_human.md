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
- **H-73** (2026-10-16, the package test of 0.6.42; tags v0.6.42) Strips taller than 8192 px
  are drawn in tiles at full resolution instead of shrunk (T-115). Other pictures unchanged.
  1. Build and install the package:
     ```
     cd ~/playground/claude/image_viewer_organizator/dist && makepkg -sircf
     ```
  2. Run the test from the repo root with a folder of your tall strips (some over 8192 px
     tall); blik only reads them and the log keeps counts only:
     ```
     cd ~/playground/claude/image_viewer_organizator && sh h73.sh FOLDER
     ```
  Report back: "done" (the LLM reads h73.log).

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
- **D-179** (2026-10-16) Which bridge blik's videos take (S22, journal 0167). libmpv plays in
  blik's window on VA-API with 0 dropped frames at 1080p60 and 4K60:
  - **dmabuf (proposed):** blik keeps wgpu; libmpv draws in its own OpenGL context and hands
    each frame over as a shared GPU buffer. S22: CPU 1.56-1.82x mpv's on 4 of 8 clips (about
    one point of a core more), one seek 1.42x; the app task replaces S22's `glFinish` with a
    GPU fence and must meet the 1.5x bar.
  - **glow:** blik's whole window runs on OpenGL instead of wgpu. Passed every bar (CPU at most
    1.38x mpv's, seeks faster), but undoes the renderer choice of D-110 for every user.
  - **wait for gpu-next's look:** libmpv 0.41 draws like `vo=gpu`; HDR comes out much darker
    than your `vo=gpu-next` (mean level 55 against 94). Nothing to build until mpv offers it.
  Done-when for the app task (T-116), proposed: a headless test plays, seeks, pauses and steps
  the S22 clips in blik by key; 0 drops at 1080p60 and 4K60 HEVC / AV1 within 1.5x mpv's CPU;
  A/V sync within +-40 ms on a real sink; HDR within 3 levels of vo=gpu; no slower picture
  start; `[plugins] video = false` shows no videos; your package test on real clips.
