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
- **H-125** (2026-11-11, blik 0.6.85; T-234, T-112; h124 step 3 again) Install 0.6.85 and look at
  colour management on a picture where it makes a large difference. h124's photo was nearly grey,
  so on and off looked alike; this time a generated colour card (six bars and a rainbow) and a
  copy tagged with a wide-gamut profile (Krita's LargeRGB) are shown side by side. Measured on
  screen (0.6.85 drawing both, a screenshot, pane against pane): with colour management on they
  differ by dE00 0.25 on average (invisible); off, by dE00 9.2 (plainly duller). Two blik runs,
  about 2 minutes.
  1. `sudo pacman -U ~/playground/claude/image_viewer_organizator/dist/blik-0.6.85-1-x86_64.pkg.tar.zst`
  2. `cd ~/playground/claude/image_viewer_organizator && sh h125.sh` and follow it: run on (do the
     two cards look the same?), run off (does the left card look duller than the right one?).
  Report back: "done" (the session reads h125.log).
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
- **H-126** (2026-11-11, rules T-216 / T-217; S29b, journal 0299) Two rulings for ffmpegger's
  clip compare. S29b put blik in charge of the clip tiles: after every pause, seek and frame step
  all tiles show the same frame, steps are exact both ways, and blik's own loop keeps them within
  one frame over three wraps. What failed: at 4 and 6 tiles of 4K each tile dropped 1-2 frames,
  at the start and at the loop's jump back to its start (14-20 a tile on a busier box). Separately,
  the 4K HDR source shown on two hardware-decoded tiles differs by up to 47 levels in a pixel byte
  (0.28 on average); software decoding makes them identical but costs 5-8 CPU cores and 1.8-4.9 GB
  at 2-6 tiles.
  1. The drops. (A) Accept them: a dropped frame or two at a loop's seam is not where an encoding
     is judged; T-217 is built on S29b's barrier. Against: the owner may notice a hitch at each
     loop. (B) A follow-up spike S29c first (about 30-45 minutes of session time): resume the
     tiles staggered, or let each decode ahead while paused, until 0 drops at 4 and 6 x 4K.
     Against: it may not reach 0, and T-216 / T-217 wait for it. (C, recommended) Build T-216
     (screens and labels, which do not depend on the drops) now, and run S29c before T-217 (the
     transport). Against: T-216 alone shows clips you cannot yet step through in lockstep.
  2. HDR tiles. (A, recommended) Software decoding for HDR clips only, hardware for SDR (1080p
     differs by at most 1 level on hardware). Against: 6 tiles of 4K HDR load 8 CPU cores and
     about 5 GB. (B) Hardware everywhere. Against: two tiles of one 4K HDR clip can look
     different, which reads as an encoding difference. (C) Software everywhere. Against: the
     same CPU cost on SDR clips for no visible gain.
  Report back: 1 A / B / C and 2 A / B / C (or your own).
