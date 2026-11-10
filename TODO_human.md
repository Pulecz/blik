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
- **H-118** (2026-11-10, T-221, T-222) Package test of 0.6.79: a tile keeps its last shape
  between files, so the tiles no longer jump in size each time one goes on to its next video;
  your a media library organizer play again, and the digest of its tile logs (numbers only) for the dark tile.
  1. `sudo pacman -U ~/playground/claude/image_viewer_organizator/dist/blik-0.6.79-1-x86_64.pkg.tar.zst`
  2. `cd ~/playground/claude/image_viewer_organizator && sh h118.sh` (it asks you to play the
     videos that broke from a media library organizer as tiles for about a minute, next videos and seeks as you like,
     then close the tiles window and answer two questions; no file names in the answers)
  Report back: "done".
- **H-117** (2026-11-10, T-222) The digest of H-116's tile logs: what each tile's video did
  (file starts, decoder reinits, hardware decoding or its fallback, stuck renders), numbers and
  mpv's own words only, never a name or URL; it stops and prints nothing if a line would hold
  anything else.
  1. `cd ~/playground/claude/image_viewer_organizator`
  2. `python -I scripts/tile-log-digest.py --last 13 > ~/tmp/blik_test/tile-digest.txt; echo "exit $?"`
     (the 13 newest blik tile logs in ~/.local/state/a media library organizer/players: the ones h116 read, unless
     you played tiles in a media library organizer since; then say so)
  3. Check it yourself: `grep -n -E '[A-Z]|http|\.[a-z]' ~/tmp/blik_test/tile-digest.txt`
     prints nothing (no capital letter, URL or file extension).
  Report back: "done" (the session reads ~/tmp/blik_test/tile-digest.txt), or the exit code if
  it is not 0.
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
(none)
