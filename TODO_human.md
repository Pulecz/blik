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
- **H-98** (2026-11-06, closes T-177 with your look; tags 0.6.61) blik 0.6.61: after alt+l the
  tiles' layout name now shows on blik's dark status plate at the bottom left (T-177; in H-97
  the small text in the tile's corner went unseen), and a media library organizer can give its tiles every tile's
  sound with `--tile-sound=all` (T-176, D-230; checked headless). The session built the package
  itself (D-228); you only install it.
  1. `sudo pacman -U ~/playground/claude/image_viewer_organizator/dist/blik-0.6.61-1-x86_64.pkg.tar.zst`
  2. `cd ~/playground/claude/image_viewer_organizator && sh h98.sh` (about 1 minute; it stops at
     once if 0.6.61 is not installed, says what to press and asks y / n).
  Report back: "done" (the session reads h98.log).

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
- **H-96** (2026-11-06, a bench run bench_kit could not start alone; journal 0231) B-51
  (Celluloid, Haruna and VLC beside blik and mpv on the fleet's screens, T-147) did not run:
  none of the three players is installed on testpc, z20 or laptop. Headless on desktop (B-50)
  none of them dropped a frame; Celluloid took 20.7 % CPU, Haruna 3.1 %, VLC 2.6 % (13-78 % on
  AV1 and 1080p HEVC 10-bit).
  - a) Install celluloid, haruna, vlc and vlc-plugin-ffmpeg on the three boxes (exarch's
       install, as it did for qview), then bench_kit runs B-51. (Recommended: the fleet is
       where B-29 and B-54 found blik's real differences from mpv.) Against: four packages and
       their dependencies on each box, about an hour of kit time on each screen.
  - b) Drop B-51; B-50's headless numbers stand for T-147. Against: no screen numbers for the
       three players, and no testpc / z20 numbers at all.
  Done when: your answer; on a) the agent sends bench_kit the ask by handoff.
- **H-91** (2026-11-05, rules how blik's comic archives show pages, T-087 + T-088; nothing is
  built before T-086 opens archives) Two choices, read from mcomix 5b5850f and YACReader
  552c196:
  1. Two-page spreads (T-087). Both readers pair pages by the same rule: a page pairs with the
     next only when both are portrait; a landscape page (usually a scanned spread already)
     shows alone; the first page of an archive (the cover) shows alone; never a pair on the
     last page. YACReader also keeps the pairs you already saw when you go back, and has a key
     that shifts the pairing by one page when it is wrong (Ctrl+Shift+Left / Right).
     - a) One page by default, the spread on a key (as D-157 says), with that rule, the cover
       alone, the pairs kept when going back, and a one-page shift key. (Recommended.)
       Against: someone reading many comics presses the key in every archive.
     - b) Spreads by default inside archives only, one page in folders. Against: a phone
       screen or a portrait monitor gets two tiny pages; photos in an archive pair too.
     - c) Spreads by default for archives and for folders of portrait pages. Against: a
       folder of portrait photos turns into pairs, which a culling viewer must never do.
  2. Manga right-to-left (T-088). mcomix: one global switch (`m`), remembered for every next
     book. YACReader: per comic, from the archive's own ComicInfo.xml (`Manga` = `Yes` or
     `YesAndRightToLeft`) or a type set in its library; a key (`j`) for the rest. Both swap
     the two pages' order and what Left / Right mean; next and previous keep their direction.
     - a) Right-to-left from the archive's ComicInfo.xml when it says so, plus a key for the
       session; nothing stored by blik. (Recommended.) Against: archives without ComicInfo
       need the key every time.
     - b) As a), and blik remembers the key's choice per archive in its state (as resume,
       D-088). Against: one more state file entry to keep and clean.
     - c) One global switch remembered for every archive (mcomix). Against: a mixed
       collection flips the wrong way for half of it.
  Done when: your two answers, written into DESIGN as D-rows for T-086's comics section.
