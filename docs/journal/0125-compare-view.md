# 0125 - the compare view: two pictures side by side (T-051)

- **Date:** 2026-10-11
- **Commits:** this commit (code, tests, the acceptance script, docs)
- **Tier:** 2
- **Decisions:** D-136 (the owner's answers), D-137 (estimates, the plan this ran under)
- **Done when:** T-051 (D-136): blik-core `compare.rs` unit tests (auto split side by side
  for two 3:2 pictures in 3440x1416, stacked for two 4:1 in 1416x1416; both panes inside
  the area, not overlapping; same region maps a 6000x4000 active to a 1500x1000 reference
  with the same centre fraction and fit-relative zoom; same pixel gives equal screen pixels
  per picture pixel; unlinked leaves the reference untouched); `scripts/compare-test.py` in
  the kit's headless sway, keys through its virtual keyboard, `grim` shots probed by pixel;
  `just test`, `just test-minimal`, clippy on both feature sets, `just fmt-check`.

> Plain English for an owner who does not read Rust fluently.

## What + why
Every culling tool you compared blik with has a 2-up compare, and blik had one pane. Press
`d` (as `vim -d`): the picture on screen becomes the REFERENCE (right, or below), and the
ACTIVE pane on the left shows the next picture. Riffling moves only the active pane, so you
walk candidates past a fixed best-so-far. Zoom and pan are linked: zoom into the eyes on
the left and the right pane shows the same part. The cull keys act on the active picture
only, so Delete throws out the loser you are looking at and the next candidate slides in.
`x` swaps the panes, `shift+x` makes the active picture the new reference, hold `b` to
flash the reference in the active pane's place (a small shift or a re-encode shows as a
jump), `v` flips side by side / stacked, `shift+d` unlinks, `z` switches the link from
"same region" to "same pixel". A strip under each pane names the picture, its size in
pixels and bytes and the date taken, and the larger of each pair is in the accent colour,
so the better copy of a duplicate pair shows at a glance.

`scripts/compare-test.py` (`just compare-test`) starts blik in the bench kit's private
headless sway, presses the keys and reads the window back by pixel: 35 checks, all PASS on
the first run; `just ipc-test` still 108 of 108.

## Concepts explained
- **Same region against same pixel.** "Same region" keeps the zoom relative to each pane's
  fit and puts the same fraction of each picture at its pane's centre: a 6000 px original
  and its 1500 px copy show the same crop, the copy just looks softer. "Same pixel" makes
  one picture pixel the same size on screen in both panes: the copy then shows a quarter of
  the area, at the original's sharpness per pixel. For two files of one size both are the
  same thing. The test proves it with stripes: 10 px stripes on a 600 px and a 1200 px
  picture come out twice as wide on the small one under "same region" and equal under
  "same pixel".
- **The view stays while comparing.** In the single viewer a new picture opens at fit. In
  compare the active pane keeps its zoom and pan from picture to picture, because checking
  the same eye on five burst frames is the point; `f` goes back to fit.
- **A keymap mode of its own.** The compare keys live in a `[keys.compare]` table that sits
  over the viewer's keys: a key it has (d, Esc, x, b, v, shift+d, z) is compare's, every
  other key is the viewer's, so your own `[keys.viewer]` changes keep working inside
  compare. Esc closes compare instead of quitting blik.
- **The reference stays decoded.** blik reads ahead around the cursor and forgets what falls
  out of that window. The reference is added to the read-ahead list, so it never has to be
  decoded again while you riffle.
- **Clipping.** Zoomed in, a picture is bigger than its pane; each pane is drawn with a clip
  rectangle, so the left picture never paints over the right one.

## Key files walked
- `crates/blik-core/src/compare.rs` NEW - `Split`, `LinkMode`, `cells` (the two panes and
  their strips), `auto_split`, `linked_view`, `Compare` (the reference, its view, the link);
  6 unit tests.
- `crates/blik-core/src/input.rs` - the seven compare commands, `Mode::Compare` with its
  fall-through to the viewer table, `d` in the viewer; `config.rs` reads `[keys.compare]`;
  `default-config.toml` lists them (so your next start writes a `config.toml.new`).
- `crates/blik-core/src/cull.rs` - `plan_targets` takes the ids, as `plan_trash` does.
- `crates/blik/src/compare.rs` NEW - opening and closing, the commands, never landing on
  the reference, closing when the reference leaves the list, the reference pane, the blink,
  the strips.
- `crates/blik/src/main.rs` - `texture_of` (one upload path for both panes), the active
  pane drawn into its cell and clipped, the reference kept in the read-ahead list, the
  cull keys on the active picture, crop / slideshow / grid refused while comparing.
- `scripts/compare-test.py` NEW, `justfile` `compare-test`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the strip's file size and date are read once per picture on the window's
  thread (a stat and an EXIF header). **Would break if:** the pictures sit on a slow NAS:
  the first frame with a new picture waits on that read. **DESIGN bet:** D-136.
- **Assumed:** marks mean nothing inside compare (the cull keys act on the active picture).
  **Would break if:** you mark pictures inside compare and expect Delete to take them all;
  close compare first. **DESIGN bet:** D-136.
- **Assumed:** blink follows the held key through egui's `keys_down`. **Would break if:**
  the window loses focus while `b` is held: the next frame sees the key up and the active
  picture returns, which is the safe side.
- **Assumed:** two panes are enough. **Would break if:** you want 3-4 at once; that is the
  post-1.0 N-up (2026-08-29), and the collage (T-065) reuses this pane code.

## How to verify
`just compare-test` (headless, 35 checks), `just ipc-test`, `just test`, `just
test-minimal`, clippy on both feature sets, `just fmt-check`. The real check is yours: H-52
opens compare on your test photos.

## GUI KB feedback
Candidate lesson for `../gui_lessons_learned` (egui, testing): a headless GUI acceptance
test that presses keys through a virtual keyboard and probes `grim` pixels at computed pane
coordinates (with a retry until the frame settles) caught nothing here but ran 35 checks in
about 20 seconds with no screen taken; blik's mine (T-075) should carry it with the IPC test.
