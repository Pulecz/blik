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
- **H-88** (2026-11-02, checks the 0.6.53 package: T-157 an mpv EDL plays as one video, D-211;
  T-158 has no GUI step) Two clips and two EDL files are made by the script in
  `~/tmp/blik_test/h88` (removed at the end); the log keeps your answers only.
  1. First the three dead `fuse.dsnas` mounts a ds test rig left on 2026-10-31 must be gone, or
     makepkg's `check()` hangs in two trash tests exactly as the session's runs did (journal
     0198; ds has a handoff to remove them). Check: `grep dsnas /proc/mounts` prints nothing.
     If it prints three lines and no ds session is running its tests, remove them yourself:
     `for n in 132 110 131; do echo 1 > /sys/fs/fuse/connections/$n/abort; done` then
     `for m in /tmp/claude-1000/-home-pulec-playground-claude-ds/01572528-118f-4fa7-ae33-c16ee3748424/scratchpad/rig/ds-cf-9b-*/mnt; do fusermount3 -u -z "$m"; done`
  2. `cd ~/playground/claude/image_viewer_organizator/dist && makepkg -sircf`
  3. `cd ~/playground/claude/image_viewer_organizator && sh h88.sh`
  Report back: "done".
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

- **H-77** (2026-10-17, rules T-128) The first video's one-line hint: when should it show?
  Use blik 0.6.44 with your videos first; nothing is asked until you bring it up. Today the
  hint shows once per session, on the first video, and fades. Pick one:
  - **(a)** a setting, `[video] hint = "first" | "off"`, so it can be turned off entirely;
  - **(b)** shown more often, for example on the first video of each folder or every Nth
    video, never on every one;
  - **(c)** only behind `?` (the help overlay gains a video section), no hint on screen.

  Done when: your pick is a D-row, then the code with a video-test check.

## Decide
(none)
