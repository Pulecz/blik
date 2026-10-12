# 0136 - The owner's H-59 notes: a previewed first-run choice, a fading status line, F10's place

- **Date:** 2026-10-12
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-125, D-126 (the first-run question, amended by the owner's preview + OK)
- **Done when:** the owner's answers of 2026-10-12: 1-4 show the bars behind the question and
  OK / Enter writes; Esc writes minimal; information lines fade after 5 s, failures stay until
  the next command; F10's bar below the toolbar

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's package test of 0.6.32 (H-59, journal 0135) left three notes:
- "we should have a preview and confirmation before accepting it though, it's writing the
  first config." Now 1-4 (or a click) switch the bars behind the question at once, so you see
  each mode on your own photo; OK (or Enter) writes the one shown. Esc still writes `minimal`
  (the owner's answer).
- "the message about that it was written needs timeout, it stayed on for too long." The
  bottom line stayed until something replaced it. Now an information line (written, moved,
  marked, the slideshow's speed, the key hints of compare and the collage) fades after 5
  seconds. A failure, a refusal or a "wait for it" stays until your next command, so its
  reason is not missed. A progress line ("writing 3/10 ...") stays until the job replaces it.
- "it is strange that menu renders over the toolbar". F10's menu bar now floats just below
  the toolbar, over the photo, so the toolbar stays visible and clickable.

## Concepts explained
- **A fade without a timer thread:** blik draws only when something happens. At the end of
  each frame it notes when the line appeared and asks egui for one more frame when the 5
  seconds are up; that frame clears the line. An idle window wakes exactly once.
- **Two kinds of line:** `App::alert` marks the failures (51 places: "cannot", "refused",
  "nothing to undo", "an export is still running", ...); every other line is information.

## Key files walked
- `crates/blik/src/main.rs` - `alert`, `settle_status`, `fade_left`, `STATUS_FADE`; the
  question's keys (1-4 preview, Enter writes, Esc minimal).
- `crates/blik/src/chrome.rs` - `show_first_run` (an OK button naming the shown choice),
  `preview_first_run`; the floating bar anchored at the toolbar's bottom edge.
- `scripts/chrome-test.py` - 31 checks now: 3 previews and writes nothing, Enter writes, the
  bar floats below the toolbar, an information line fades, an alert does not.

## Results
chrome-test 31/31 headless; `just test` 355 core + the front-end's 17; clippy 0 on both feature
sets; ipc-test 117, compare-test 36, collage-test 47, url-test 32 unchanged.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 5 seconds is long enough to read a line. **Would break if:** a long path in a
  line needs longer; a config key could make it settable.
- **Assumed:** the 51 alerts are the lines worth keeping. **Would break if:** an information
  line you need gone in 5 s (e.g. a cull summary with its undo hint); `u` still undoes after it
  fades.

## How to verify
`just chrome-test`; by hand: a fresh scratch config, press 2, 3, 4 and watch the bars change
behind the question, Enter.
