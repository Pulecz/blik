# 0474 - the late loading line, Reload and More information, shadows by level (T-450, T-459, T-443)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-410; D-150 (the amber plate), T-302 (no words in the middle), T-313 (fetching, then decoding)
- **Done when:** unit tests cover the silent second and its one wake, the box's words, and the two levels'
  shadows; clippy refuses a dialog made outside `style.rs` (seen refusing one). The checks on a real
  window come with 0.6.145's suites.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Three things that lie over the picture, or stand where one should be.

(1) Every picture that was not decoded yet said "decoding 3 of 120 ..." at once, so a fast one
flashed the words for a frame or two. Nothing shows in the first second now. After it the line comes
with a small hourglass and stays until the picture is there. A grid cell gets the hourglass alone.

(2) A picture that cannot open said why in amber, and that was all: to try again one had to leave it
and come back, and a long error was cut to one line. Two buttons stand above the line now. Reload
(F5) reads the file from the disk again; it works on any picture. More information (`i`) opens a box
with the file's place and the whole error, and c copies both.

(3) The boxes over the window had egui's own shadow, thrown to the lower right, the same for a small
list and a big dialog. Each names its level now, and the level gives the shadow: a wide soft one and
a close one that draws the edge, deeper for a dialog.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Waking a sleeping window:** blik draws a frame only when something changed. A line that has to
  appear after a second needs one wake at that second: `request_repaint_after`. A turning spinner
  would need sixty a second for as long as a slow disk takes.
- **Asked for this frame:** `Waits` keeps no list to clean up. A frame names what it still waits for;
  whatever the next frame does not name is forgotten. A picture that arrived or left the screen
  starts at zero when it is waited for again.
- **Two nested frames:** egui gives a frame one shadow. An empty frame around the box carries the
  second one, so no size has to be known before the box is laid out.

## Key files walked
- `crates/blik/src/waits.rs` (new); `notice.rs` (`fail_buttons`, `show_failure`, `failure_keys`);
  `style.rs` (`Level`, `floating`, `modal`, `waiting`, `hourglass`); `main.rs` (`reload_shown`,
  `copy_out`); `clippy.toml`.
- New lines for the suites: `cannot open: reload X,Y,W,H; toggle_info ...`, `failure box at ...`,
  `waiting line of item N at ...`, `reload NAME`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a second is long enough that a local picture never shows the line and short enough
  that nobody thinks blik hangs. **Would break if:** the owner's NAS pictures often take 0.5 to 1 s;
  the number is `waits::SILENT`.
- **Assumed:** a URL's error text holds no login: the box and the copy show it as the fetch gave it.
- egui's own menus take one shadow layer (the wide one); their frame is not ours to nest.

## How to verify
`cargo test -p blik waits`, `cargo test -p blik notice`, `cargo test -p blik shadow`; the shots
`alert-cannot-open`, `alert-more-information` and `help` of `scripts/ui-shots.py`.
