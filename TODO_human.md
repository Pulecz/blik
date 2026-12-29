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
  4. Added 2026-12-22 (T-523): libXau's unlocked buffer, the crash of 0.6.148, reported in 2006 and 2011 and never fixed.
     Open https://gitlab.freedesktop.org/xorg/lib/libxau/-/issues/new, sign in, and paste two pieces:
     - Title: `sh scripts/upstream-section.sh docs/upstream/libxau-filename-race.md Title | wl-copy`
     - Description: `sh scripts/upstream-section.sh docs/upstream/libxau-filename-race.md Description | wl-copy`
     blik does not need it (it is out of the fault's way since 0.6.149); it helps every other program.
  Report back: the mpv issue's URL, "commented" for 5581, and libXau's URL or "not that one".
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

## Decide

- **H-212** (2026-12-29, D-516, D-520; T-620) Install blik 0.8.4 and click a link that shows a file. The headless tests clicked
  it in Chromium and in Firefox; only you have your browser, your file manager and your notices. About 3 minutes. One thing
  of yours changes, by your hand: two lines in blik's config.toml, which you can take out again.
  1. Install the package:

     ```
     cd ~/playground/claude/image_viewer_organizator && sudo pacman -U dist/blik-0.8.4-1-x86_64.pkg.tar.zst
     ```

     you should see: `upgrading blik` and no error.
  2. After step 1, run the test and do the five things it prints:

     ```
     cd ~/playground/claude/image_viewer_organizator && sh h197-link.sh
     ```

     you should see: six lines `CHECK ok`, then two questions with y or n.
  Report back: "done", and one line for each n.

- **H-211** (2026-12-29, T-627) Is this the settings window you want? I build it only after your yes. The drawing works by
  mouse and by keys: a private page
  The first board is the window itself, the others show one state each.
  - The window. a) Yes, build it so. b) Yes, with changes: say which, or leave a comment on the board. c) No.
    What to look at: the 13 pages and their names; the words of the settings; the first `Esc` with changes that are not saved
    says how many there are, the second one takes them back (in ds the first `Esc` closes at once).
    Against it: keys, single colours, the folders of the keys 1 to 9 and your programs are only counted there. A click opens
    the file at that place in your editor, since blik has no box for them. A box for the keys would be a task after 0.8.
  - The button "Only what I changed" beside the search (the board "Option"). a) In (my pick): with 130 settings on 13 pages
    it is the only way to see at a glance what you changed. Against: one more button at the head. b) Out: the yellow arrow
    marks each changed setting already. Against: you go through 13 pages to find them.
  Report back: a letter for each. Done when: both answers stand in the row T-627.
- **H-210** (2026-12-29, T-629) Shall blik get keys that rate a picture? You ruled in Luminary that both programs write
  ratings into the sidecar file (XMP) by the same rules. blik reads stars today and writes none. The digits 1 to 9 move a
  picture into a folder in blik, so ratings need other keys.
  - a) After 0.8: `ctrl+1` to `ctrl+5` rate, `ctrl+0` takes the rating away, one more key rejects (my pick). All six are
    free today. Luminary measures first what darktable, RawTherapee, ART and Lightroom make of such a file. Against: until
    then only Luminary rates.
  - b) Now, inside 0.8. Against: one more thing that writes files auditer has to read, and Luminary's measurements may
    change the rules a week later.
  - c) No keys: blik shows ratings and Luminary sets them. Against: you leave blik for every star.
  Report back: a, b or c. Done when: the row T-629 says which, and Luminary has its answer.
