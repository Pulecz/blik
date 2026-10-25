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
- **H-85** (2026-10-25, the 0.6.51 package test, T-136 / T-137 / T-140, D-197, D-202; replaces
  H-84, which never ran)
  Install 0.6.51, then the script asks for the path of a long clip (type
  ~/tmp/blik_bug/huba.mkv, the one whose GIF took 5 minutes; Enter alone takes a 20 s
  CC0 clip, which cannot show the fix), copies it to ~/tmp/blik_test/h85 and opens the copy in
  blik. There you set A and B 15 to 20 s apart early in the clip with mpv's `l`, then alt+x `g`
  (it should finish within about 10 s, where 0.6.49 took about 5 minutes) and alt+x `w`; blik
  then opens the GIF and the WebP by their own names (Right / Left between them); two y / n
  questions and one line on the colours. Last, it copies your 12000 x 18000 PNG
  (~/tmp/blik-bench/img-pics3/ep0mrmz61gxh1.png, which 0.6.50 refused with "decode
  error: Memory limit exceeded") and opens the copy: the picture shows, `+` zooms in, `-` zooms out;
  one y / n. The headless suites already ran on this build; the log holds answers and counts
  only.
  1. `cd ~/playground/claude/image_viewer_organizator/dist && makepkg -sircf`
  2. `cd ~/playground/claude/image_viewer_organizator && sh h85.sh`
  Report back "done"; the session reads h85.log itself.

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
