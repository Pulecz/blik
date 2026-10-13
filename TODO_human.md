# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
as numbered steps and prints them in chat the moment it adds them; the owner deletes an
item once it is done. Results go to the journal or DESIGN, never back into this file;
`git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | numbered steps, each with its command inline, only what the owner's
hands must do, never a pointer to a spike doc | what to report back, only for what the
LLM cannot read itself (standard rule 4, 2.9.0; older items get the shape when next
touched). A decision item carries the proposal, each option and the done-when in its own
text, never a pointer to DESIGN or TASKS (CLAUDE.md, 2026-10-11).

A package test is a script (D-096): `sh hNN.sh` in the repo root. It says what each step does,
waits for Enter at the GUI steps, and logs everything to `hNN.log`, which the LLM reads itself.
Report back "done", plus anything that looked wrong.

## Run now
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

## Decide
- **H-67** (2026-10-13, unblocks T-080 and a media library organizer's T-368) How far does blik's mpv key profile go?
  a media library organizer will open picture lists in blik with `--keys=mpv`. Both options give these mpv keys:
  - `>` and Enter next, `<` previous, Shift+Home / Shift+End first / last;
  - f fullscreen, Esc leaves fullscreen and never quits;
  - Space and p pause (slideshow and animation), q / Q quit;
  - Alt+arrows pan, Alt++ / Alt+- zoom, Alt+Backspace fit, F8 the grid;
  - Delete does nothing (it is mpv's on-screen-controls key);
  - compare's pane link moves from Shift+D to Ctrl+D (Shift+D is a media library organizer's dataset key).
  a media library organizer's own keys win in both: 1-5, j, n, a, Tab, Shift+D.
  The options differ on the keys mpv spends on video, audio or subtitles, which do nothing on a
  picture in mpv:
  - **where it shows** (proposed): those keys keep blik's action. Right / Left next and
    previous, Backspace previous, Home first, r / R rotate, d compare, w collage, s / S slideshow
    and shuffle, 0 scale cycle, m mark, o open with, e app 1, t tree, u undo, l next, g / G
    first and last, 6-9 move to a target slot, Ctrl+C copy, Ctrl+S save a copy.
  - **strict**: those keys do nothing (Ctrl+C quits, as in mpv). Their actions could move to
    the keys mpv and a media library organizer leave free (h k y B C H K M N U X Y - = ; ' \): about 14 keys for 15
    actions, so arbitrary places.
  The same side by side, a local page for your browser: `~/tmp/blik_test/mpv-profile.html`
  Report back: "where it shows" or "strict".
- **H-66** (2026-10-12, unblocks the WASM plugins, D-151, RESEARCH_plugins.md) Which three
  WASM plugins first? A plugin runs sandboxed: it sees a picture's pixels or its EXIF and returns a
  picture, a number or a name; no files, network or clock (S19 measured wasmtime at 1.84x native,
  +11.3 MB to the binary behind an optional `wasm` feature; wasmi +2.4 MB, 20x slower). blik never
  edits pixels on disk (D-003), so the candidates look, measure or name:
  - **A. Sharpness score:** a focus number per picture; sort a burst sharpest first, mark the
    blurry ones for the cull. Done when: a sort / mark-below key, the score in the info overlay, a
    headless test on a sharp and a blurred copy.
  - **B. Focus peaking and clipping:** in-focus edges and blown / crushed areas drawn over the
    picture while viewing, a key toggles it, never saved. Done when: the key, the overlay, a
    headless pixel probe sees the peaking colour on a sharp edge.
  - **C. Rename rule:** your own naming scheme from EXIF (date, camera, lens, a counter) for `blik
    rename` and the GUI's rename. Done when: `blik rename --plugin X` dry-runs and applies through
    blik's never-overwrite file layer, a test on generated files.
  - alternates: **D. LUT preview** (a .cube film look while viewing, never saved) for B; **E.
    Exposure hints** (clipping and mean exposure as numbers, a too-dark / too-bright filter) for A.
  Proposed: A, B, C (the cull, the view, the organizer: one each).
  Report back: three letters, e.g. "A B C".
- **H-4** (2026-10-06, unblocks R-7, the slow-machine check; pre-1.0 work since D-127) The
  Toshiba Portege Z20 (Core m5-6Y57, exarch's S1 box, powered on only on demand). Ruled
  2026-10-11: blik sessions reach it through exarch, which prepares the box from blik's
  handoff (`../exarch/image_viewer_organizator_handoff.md`). The LLM then runs the install +
  `blik --selftest` + timed-open checks, including a `blik --no-gpu` riffle + zoom (journal
  0089: the Ryzen showed no slowdown, so this box is the real test).
  Report back: "up now" once the box is on and exarch has applied the handoff.
