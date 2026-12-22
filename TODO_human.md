# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
as numbered steps and prints them in chat the moment it adds them. The LLM also deletes a
done item, as soon as the owner reports it, in the commit that writes its result into the
journal or DESIGN (rule 21); the owner never has to delete one. Results never go back into
this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | numbered steps, each printed in chat as `Step N of M`: the action first,
the command or text alone in its own fenced block (a long one split with ` \` continuation lines;
key names inline; standard 2.23.0), then `you should see:` and what shows, an earlier step it
needs named (standard 2.33.0); only what the owner's hands must do, never a pointer to a spike
doc, literal values only (no variable set in an earlier step or session), never a secret (a
password is restated in chat, never written here) | what to report back, only for what the
LLM cannot read itself (standard rule 4; older items get the shape when next touched). A
decision item carries the proposal, each option and the done-when in its own text, never a
pointer to DESIGN or TASKS (CLAUDE.md, 2026-10-11). An approval another session asks the owner
for itself (a bench service's plan) is not an item.

A package test is a script (D-096): `sh hNN.sh` in the repo root. It says what each step does,
waits for Enter at the GUI steps, and logs everything to `hNN.log`, which the LLM reads itself.
Report back "done", plus anything that looked wrong.

## Run now
- **H-193** (2026-12-22, D-412 to D-414, D-417; T-492, T-493, T-483, T-458, T-461) Install 0.6.147 (it
  holds 0.6.146's changes too) and try pictures by hand: whether the strip, the darker grey, the end
  of a folder and the loupe are right for you. About 3 minutes, one blik, eight actions.
  1. Install the package:
     ```sh
     sudo pacman -U ~/playground/claude/image_viewer_organizator/dist/blik-0.6.147-1-x86_64.pkg.tar.zst
     ```
     you should see: `upgrading blik` with 0.6.145-1 -> 0.6.147-1 (0.6.146-1 if you installed that one).
  2. Run the script; it prints each action and asks four questions at the end:
     ```sh
     cd ~/playground/claude/image_viewer_organizator && sh h187-pictures.sh
     ```
     you should see: eight `CHECK ok` lines, then the questions.
  Report back: "done", and in words what you would change (the script logs the answers itself).
  Done when: h187.log holds the four answers; each `n` becomes a row.
- **H-194** (2026-12-22, D-415; T-495 to T-498) With 0.6.147 installed (H-193's step 1): the same video
  in blik's own controls and in uosc, side by side, and the pick of the default. About 3 minutes, six
  actions.
  1. Run the script; it prints each action, closes both windows itself and asks three questions:
     ```sh
     cd ~/playground/claude/image_viewer_organizator && sh h188-single.sh
     ```
     you should see: six `CHECK ok` lines, then the questions.
  The last question is a decision: which one a video alone in the window has by default.
  - `b`, blik's strip: pictures and videos have one bar. Against it: your mpv scripts (uosc, thumbfast,
    any other) do not run then, and it is a day old where uosc is years old.
  - `u`, uosc, as today. Against it: a picture and the video after it keep two different bars.
  My pick: `u` for this release, `b` once you have used it for a week (`[video] single_ui = "blik"` in
  config.toml).
  Report back: "done", and in words what you would change.
  Done when: h188.log holds the three answers; a `b` flips the default in the next release.
- **H-192** (2026-12-22, D-401, D-418; T-499, T-500, T-462, T-463) Pick rounds 4 and 5 on the
  canvas: a private page (pages "Round 4: grid and tree" and
  "Round 5: the rest"; private to you). Nothing of it is built; the grid's release waits on it.
  Answer in chat with what you want changed ("TREE-A, RIGHT-B, rest yes") or "all yes":
  Round 4, the grid with the tree:
  - **TREE**: A from /, tidied; B from the place that holds your pictures, the other places one row
    each (my pick; against: a folder elsewhere is one step more, Home no longer goes to /); C one
    folder at a time. **TREE-1** targets carry their number on their row (yes). **TREE-2** a closed
    folder counts what lies below it (no: slow on the NAS).
  - **GRID**: A square cells; B cells in the folder's shape, 30 % more pictures (my pick; against:
    the shape differs between folders); C rows filled to the edge. **GRID-1** names off, a key shows
    them. **GRID-2** a line below the grid in all modes but minimal (against: 24 px).
  - **MODE**: A the toolbar has its own set in the grid (my pick; against: buttons change place);
    B today's set, five of 17 dimmed.
  - **BAR**, the filter: A a bar over the grid, icons and typed line (my pick; against: 40 px);
    B in the line below. **BURST**: A a plate with the number (my pick); B a stack.
  Round 5, today's screen and my polish beside it:
  - **INFO**: A names and groups, the loupe below (my pick; against: as high as today); B fewer
    lines. **COMP** the active side stands out, three keys in the line. **COLL** nothing to change.
  - **FIRST** the first-start question in line. **RIGHT**: A a right-click menu on a picture where
    the click does not step (my pick; against: two ways to open it); B none, and the promise of one
    leaves the question and the config. **TARG** the tree's nine target rows in one submenu.
  - **CROP** the key waits for the picture; size and shape in the line, thirds. **CONV** a list to
    click. **NAME** old name over new. **RECENT** name first, numbers open. **OPEN** recent
    folders and a preview (against: on a slow disk it comes late).
  Done when: each point has your answer.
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
- **H-155** (2026-11-15, T-324 done, D-329) Two upstream posts about the audio hang behind T-318, both outward-
  facing, so your accounts post them. (a) PipeWire already fixed its part on master (issue 5581, commit
  2aee8b43) but not on the 1.6 branch Arch ships: a comment asks for the backport. (b) mpv's sdl audio output
  lets two players of one process start SDL audio at once and hang or crash (seen on mpv 0.41.0 and 0.42.0): a
  new issue. Both texts are in the repo and name no blik. Each command puts one piece on the clipboard; run
  them in a terminal in `~/playground/claude/image_viewer_organizator`.
  1. `sh scripts/upstream-section.sh docs/upstream/pipewire-thread-loop-stop-hang.md 'Comment for issue 5581' plain | wl-copy`
  2. In your browser open https://gitlab.freedesktop.org/pipewire/pipewire/-/work_items/5581, sign in, paste
     into the comment box at the bottom, and press Comment.
  3. Open https://github.com/mpv-player/mpv/issues/new?template=2_bug_report_linux.yml. For each box run its
     command, then paste into the box (the file is docs/upstream/mpv-ao-sdl-init-race.md in each):
     - Title: `sh scripts/upstream-section.sh docs/upstream/mpv-ao-sdl-init-race.md Title | wl-copy`
     - mpv Information:
       `sh scripts/upstream-section.sh docs/upstream/mpv-ao-sdl-init-race.md 'mpv Information' plain | wl-copy`
     - Other Information (replace the box's template text):
       `sh scripts/upstream-section.sh docs/upstream/mpv-ao-sdl-init-race.md 'Other Information' plain | wl-copy`
     - Reproduction Steps:
       `sh scripts/upstream-section.sh docs/upstream/mpv-ao-sdl-init-race.md 'Reproduction Steps' | wl-copy`
     - Expected Behavior:
       `sh scripts/upstream-section.sh docs/upstream/mpv-ao-sdl-init-race.md 'Expected Behavior' | wl-copy`
     - Actual Behavior:
       `sh scripts/upstream-section.sh docs/upstream/mpv-ao-sdl-init-race.md 'Actual Behavior' | wl-copy`
     - Log File: drag in `~/tmp/blik_test/h155/player-0.log`, `player-1.log` and `player-2.log` (libmpv
       v0.42.0's logs of a hung round; checked: no user, host or path names).
     - Sample Files: type `None needed: the program plays av://lavfi:sine=duration=5.`
     - Tick both boxes (v0.42.0 was tested, the versions are given), then Create.
  Report back: the mpv issue's URL, and "commented" for 5581.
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

