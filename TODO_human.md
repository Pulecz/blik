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
2026-10-11). An approval another session asks the owner for itself (a bench service's plan) is not
an item.

A package test is a script (D-096): `sh hNN.sh` in the repo root. It says what each step does,
waits for Enter at the GUI steps, and logs everything to `hNN.log`, which the LLM reads itself.
Report back "done", plus anything that looked wrong.

## Run now
- **H-109** (2026-11-07, D-250; T-187 done) Post the winit issue about the slow key repeat: a
  held arrow steps about 20 a second on a 60 Hz screen instead of sway's 25, because winit
  counts each repeat from when its timer was served, about once a refresh (B-60). The text is
  in the repo (docs/upstream/winit-key-repeat.md, it names no blik); outward-facing, so your
  account posts it.
  1. In a terminal, `cd ~/playground/claude/image_viewer_organizator`, then
     `awk '/^## Description$/{f=1;next} /^## Winit version$/{f=0} f' docs/upstream/winit-key-repeat.md | wl-copy`
     (the Description is on the clipboard)
  2. In your browser open https://github.com/rust-windowing/winit/issues/new?template=bug_wayland.yml
     and fill in: Title `Wayland: key repeat drifts below the compositor's rate when the app
     redraws every frame (timer rescheduled with ToDuration)`; Description: paste; Debugging
     output: leave empty; tick "I understand that windows aren't shown on Wayland unless I draw
     and present to them."; Winit version `0.30.13 (the same ToDuration(gap) on master)`;
     Submit.
  Report back: the issue's URL.
- **H-128** (2026-11-11, blik 0.6.86; T-216) Install 0.6.86 and look at clip screens, ffmpegger's
  screens of labelled clips. The test makes four 10 s clips of one test picture (the source and
  three CRFs) and a list of two screens; blik shows one screen at a time as tiles, each label on a
  plate at the tile's top left, PageDown / PageUp step the screens. Both routes of the script
  were replayed headless on this package first. One blik run, about 2 minutes.
  1. `sudo pacman -U ~/playground/claude/image_viewer_organizator/dist/blik-0.6.86-1-x86_64.pkg.tar.zst`
  2. `cd ~/playground/claude/image_viewer_organizator && sh h128.sh` and follow it: read the three
     labels, PageDown, PageDown, PageUp, q three times, then three yes / no questions.
  Report back: "done" (the session reads h128.log).

## Parked
Items the owner put off: moved here unchanged, steps and all; nothing waits on one, no
session chases it until the owner moves it back to Run now or Decide.
- **H-87** (2026-11-02, places the rare video artifacts for ffmpeg_'s offer, its handoff
  2026-11-01) Where do the artifacts some videos show in blik come from: the renderer
  libmpv gives blik (`vo=gpu`), the decode, or blik itself? One file, played in blik, then in
  your mpv with `--vo=gpu`, then with `--vo=gpu-next`, then (only when both showed them)
  `--hwdec=no`; a y / n after each. The video is linked, not copied (the disk has ~6 GB
  free), into `~/tmp/blik_test/h87`, removed at the end; the log keeps the answers, the
  versions and the codec line (`ffprobe` stream fields), never a path or a name.
  1. From the repo root: `sh h87.sh` (it asks for the video's full path and the time the
     artifacts show, e.g. `1:23`).
  2. Another affected file: `sh h87.sh` again (each run overwrites `h87.log`; say "done"
     between runs).
  Report back: "done". The session reads `h87.log` and files the request to ffmpeg_.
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
- **H-127** (2026-11-11, T-239, D-294, D-186) The video grid's speed bar on testpc. The suites now
  run on testpc while this PC (desktop) encodes. Every check there gives the same answer as here
  but one: "a video's grid frame takes at most 150 ms (median)" (D-186, the grid's frames in
  software). desktop meets it: 99-116 ms with 0.6.86 in its suite runs and 100 ms alone (2026-11-11,
  12:23-12:43); testpc (Ryzen 7 5800X3D) takes 182 ms alone, three runs in a row, so it is
  testpc's slower CPU, not the shared load. Pick one:
  - **A - per-box bars (recommended).** A speed bar can have a row per box, as the budgets do:
    desktop keeps D-186's 150 ms, testpc gets its own measured 182 ms + 25 % = 228 ms. Against:
    on testpc the check then means "no slower than testpc today", never D-186's 150 ms, and each
    new box needs its own row.
  - **B - speed bars only on desktop.** On a fleet box a speed bar prints its value as a NOTE and
    never FAILs; desktop's run, once its encodes end, is the release's speed check. Against: a
    release checked only on testpc ships with no speed bar enforced until desktop runs.
  - **C - D-186 everywhere.** testpc FAILs this one check on every run, and a release run there
    waits on desktop's. Against: a FAIL that always shows on one box gets read past, and then a
    real one is missed.
  Done when: your letter; for A, the testpc row and the check reading it, its FAIL on testpc
  watched with a 100 ms row.
