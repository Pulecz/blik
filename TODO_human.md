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

- **H-213** (2026-12-29, T-627; unblocks nothing) The settings window of 0.8.5 on your screen. The headless test turned all
  130 settings; your screen, your settings, your editor and your notices are what it cannot know. blik gets a copy of your
  `config.toml`, so nothing of yours changes.
  1. Install the package:
     ```sh
     cd ~/playground/claude/image_viewer_organizator && sudo pacman -U dist/blik-0.8.5-1-x86_64.pkg.tar.zst
     ```
     you should see: `blik-0.8.5-1` among the packages, no error.
  2. Run the test, seven actions and three questions:
     ```sh
     cd ~/playground/claude/image_viewer_organizator && sh h198-settings.sh
     ```
     you should see: five lines `CHECK ok`, then `all checks ok`.
  Report back: "h198 ran", and what looked wrong.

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

- **H-214** (2026-12-29, T-632) Do keys, single colours, target folders and own programs get editors in the settings window?
  Today it only counts them ("14 keys of your own"), and a click opens `config.toml` in your editor.
  - **a) Now, in 0.8, before auditer reads (my pick).** auditer waits for your walk on the laptop anyway. Against: about 900
    more lines for auditer, one more drawing for you to look at, and every package is built once more, as 0.8.6.
  - **b) After the public release.** Against: the first strangers on Windows click on "All keys" and get Notepad, and auditer
    reads the window a second time later.
  - **c) Never.** Against: the four lists stay for people who edit files.
  Done when: you answer a, b or c.

