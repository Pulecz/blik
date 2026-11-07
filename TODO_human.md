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
- **H-105** (2026-11-07, tags 0.6.68; closes T-180, T-181) blik 0.6.68: two-page spreads and
  manga read right to left. `b` turns spreads on for the session: the cover, a landscape page and
  the last page show alone, two portrait pages side by side; `shift+b` moves the pairing by a page;
  Left / Right move by a spread and the position names both pages ("2-3/9"). A book whose
  ComicInfo.xml says Manga = YesAndRightToLeft opens right to left: Left goes on, a pair's first
  page on the right; `alt+b` flips the order. View > Pages lists the three keys. Also in this
  release, nothing to look at: a held key waits for each picture (T-185), the socket's `seeking`
  after a short seek (T-188). The session checked the keys headless (`just ipc-test`, the
  installed-test on this package) and built the package itself (D-228); you install it and look.
  1. `sudo pacman -U ~/playground/claude/image_viewer_organizator/dist/blik-0.6.68-1-x86_64.pkg.tar.zst`
  2. `cd ~/playground/claude/image_viewer_organizator && sh h105.sh` (about 3 minutes; it stops
     at once if 0.6.68 is not installed). It makes two books of numbered colour cards in
     ~/tmp/blik_test/h105 (removed at the end): spreads.cbz (9 pages, page 5 wide) and manga.cbz
     (5 pages, marked right to left). In spreads.cbz: b, Right four times, Left three times,
     shift+b, Right, F10 > View > Pages, q (five y/n). In manga.cbz: read the bottom line, Left,
     Right, b, Left, alt+b, Right, q (four y/n). Then a notes line.
  Report back: "done" (the session reads h105.log).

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
