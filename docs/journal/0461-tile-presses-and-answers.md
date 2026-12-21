# 0461 - tile buttons press amber; a controller's buttons ring and answer (T-472, T-481)

- **Date:** 2026-12-21
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new; D-400, D-403 (PRESS-B, R2-5, R2-6), D-404 (the protocol), D-382,
  D-390
- **Done when:** every tile button draws amber while held and info amber while its panel
  shows (a unit test reads the drawn fills); a `slow` controller button rings at its click
  until `button_done` or its wait, then "no answer"; `button_done` shows its text on a plate;
  `button_state ID lit` lights a tile or bar button; `--version` names `button-answer`
  (video-test's tilectl part; unit tests in blik-core's `ipc.rs` and `ctl.rs`).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner on H-183: blik's buttons gave no feedback on a press. Every tile button is now one
painted button, `glyph_button`, in place of egui's stock button: amber with a dark icon while
held, a point smaller, and amber at rest while lit. Info is lit while its panel shows.
The organizer's buttons do work that takes seconds (a new playlist) or that wants a
confirmation (rate up). D-404 gave the protocol: a button added with `slow` (or `slow=N`)
rings a quarter more each second after its click until the organizer answers with
`button_done ID TEXT [fail]`, or its wait runs out ("no answer", 3 s, the warning look); a
second click while it rings sends nothing. An answer shows its text 1.5 s under the button
(`fail`: 3 s, amber text); one after the wait replaces "no answer". `button_state ID lit |
unlit` lights a button beside the old `off | on`.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Drawing a button by hand:** `ui.interact(rect, id, sense)` gives the click and hover
  state for a rectangle blik chose itself; blik then paints the fill and the icon. That is
  what lets one helper serve the row (its 28 pt plate) and the strip (bare on its bar), and
  lets a test read the fills egui produced (`ctx.run_ui` returns the shapes).
- **State per list, ticked once a frame:** `Answers` keeps the running rings and showing
  plates by button ID, per tile and for the bar. `tick_answers` ends rings past their wait and
  asks egui for one repaint at the next change (a ring's next quarter, a plate's end), so a
  ring costs one repaint a second, not a frame each (the GUI KB's "pace egui by its data").
- **Flags in any order, each once:** `CtlButton::parse` splits the five fixed words from the
  rest and reads each flag, refusing a repeat or an unknown word with its reason.
- **Reasons in the reply:** `button_state`'s refusals now say `invalid parameter: <reason>`
  as `button_add`'s have since D-390; a controller matching the word still matches. A line
  whose parse fails goes to the tile's mpv (it may be mpv's own command), and mpv answers
  its bare word: the first tilectl run read `invalid parameter` for a 61-character answer.
  A parse refusal that carries blik's reason is now answered by blik on every socket.

## Key files walked
- `crates/blik/src/video_tiles/buttons.rs` (`glyph_button`, `Look`, the row's lit and answer
  drawing), `video_tiles/ctl.rs` (`Answers`, `draw_answer`, `ctl_click`, `ctl_reach`,
  `button_state`, `button_done`), `video_tiles/bar.rs` (the bar's controller buttons),
  `crates/blik-core/src/ipc.rs` (`CtlButton::parse`, `ButtonSet`, `ButtonDone`),
  `crates/blik/src/ipc.rs` and `video_tiles.rs` (the dispatch), `main.rs` (`button-answer`),
  `scripts/video-test.py` (tilectl).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a ring is watched where it was clicked: rings and plates draw while their row
  shows, and the pointer resting on a button holds its row (T-447). **Would break if:** the
  owner clicks and leaves the tile; the ring then runs unseen and its plate may show to no
  one. Holding a row for a running ring would need more than one row at a time.
- **Assumed:** a bar button's lit look is the bar's own selected look (as its layout
  buttons), not PRESS-B's amber; the bar is not a tile button (T-472's scope).
- **Left as is:** blik's own bar buttons keep egui's stock look and press.

## How to verify
`PARTS=tilectl python -I scripts/video-test.py`: the slow button's start, its second click
refused, its timeout, the late answer's plate, an in-time answer ending the ring, an instant
answer and a `fail` one, a tile button and a bar button lit, each refusal's reason, the
feature word. The press look: `just test` (`a_held_button_turns_amber_and_a_lit_one_stays_amber`);
h184 shows both on DP-1.

## GUI KB feedback
- A test can read what an egui widget painted without a window: run passes with
  `Context::run_ui` and synthetic pointer events, then walk `FullOutput::shapes` for the
  fills; a press needs a pass with the pointer on the widget first (egui hit-tests a press
  against the pass before).
