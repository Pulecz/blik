# 0163 - T-085: the strip view - tall strips read top to bottom

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-156, D-174 (the rule), D-177 (the keys, the order); DESIGN 20
- **Done when:** the view with unit tests for the rule's test sizes (shared with the media
  library organizer) and the scroll steps; a headless check on T-084's files; the owner's
  test

> Plain English for an owner who does not read Rust fluently.

## What + why
You asked, through the media library organizer, for your comic-style strips to open "in 'fit
width' mode and scrollwheel would move picture down or up and zoom ... ctrl+scrollwheel".
Before this, blik shrank a 1600x16000 strip until all of it fit the window: a thin column
you could not read.

Now a picture at least three times taller than wide and 3000 px tall (the rule the media
library organizer shares):
- **opens fitted to the window's width, at its top;**
- **wheel:** scrolls; **Ctrl+wheel:** zooms between a quarter and four times;
- **PageDown / Space:** a screen less a tenth down, so a line of the last screen stays in
  view; at the bottom, the next picture;
- **PageUp:** a screen up, and at the top the previous picture;
- **Home / End:** the strip's top and bottom.
Every other picture keeps today's keys: Space and PageDown are next, Home and End first and
last. `[view] strip_detect = false` turns it off.

**Sharpness.** blik's read-ahead used to keep a window-sized copy of every picture, which
for a strip is a sliver; scaled up to the width it would be a blur. Strips now keep a copy
at the window's width. Past the GPU's 8192 px texture limit they are still shrunk (a
1600x12360 strip becomes 1060x8192); drawing them in tiles is the next spike (T-114, S21).

## Concepts explained
- **Pan limit:** blik keeps the picture's centre at the window's centre plus a "pan". For a
  strip taller than the window, the pan may move by half the part that does not fit, up or
  down; the top and the bottom are its two ends.
- **egui's zoom gesture:** egui turns Ctrl+wheel into a zoom event, not a scroll, so the
  strip reads that event for its zoom.

## Key files walked
- `crates/blik-core/src/view.rs`:
  - `is_strip` (the 12 shared sizes as a test);
  - `strip_pan_limit`, `strip_page`, `ViewState::strip_scroll` / `strip_end` /
    `strip_at_end`.
- `crates/blik-core/src/prefetch.rs` - `Limits::strips`: a strip is cached at the window's
  width.
- `crates/blik-core/src/input.rs` and `default-config.toml`:
  - the four commands `scroll_page_down` / `scroll_page_up` / `scroll_top` /
    `scroll_bottom`;
  - Space, PageDown, PageUp, Home and End bound to them.
- `crates/blik/src/main.rs` - `strip_limit`, `strip_key`, the strip block before the wheel.
- `scripts/strip-test.py` (`just strip-test`): 14 checks headless.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a strip is decided on the decoded picture's size, so a key pressed before the
  first decode lands acts as on any picture (Space = next). **Would break if:** someone
  presses Space faster than a strip decodes; it then skips that strip.
- **Assumed:** egui's zoom gesture is what Ctrl+wheel sends on sway. **Would break if:** a
  mouse or compositor sends it as a scroll with Ctrl held; the owner's test (H-72) checks
  it.
- **Not replayed headless:** the wheel and Ctrl+wheel. bench_kit's virtual pointer has no
  scroll events yet (asked); the scroll math has unit tests.

## How to verify
- `just test` (the shared table, the scroll steps, the strip-sized cache, the defaults);
  `just strip-test` (bench_kit's headless sway, public-strips).

## Owner test (H-72, 2026-10-16, package 0.6.41-1)
The first makepkg stopped in check() on a flaky IPC socket test (an umask race between
parallel tests, fixed in c1830b6, POSTMORTEM 2026-10-16); the tarball was rebuilt from that
commit. h72: version ok; the headless strip-test against the installed blik 14/14; in the
owner's run, strips opened at their top 11 times, strip keys 31, the photo shown 2;
"strips: yes" (width, top, the wheel, Ctrl+wheel and the keys), "photo: yes", no note.
Tagged v0.6.41 on c1830b6. The keys are final for the media library organizer.
