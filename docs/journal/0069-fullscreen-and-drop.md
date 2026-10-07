# 0069 - F11 fullscreen with its own fit; dropping files onto the window (X11 only)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-082 (fullscreen), D-084 (drop); T-009 done, T-011 open (blocked upstream)
- **Done when:** F11 toggles fullscreen in viewer and grid, entering applies `[view]
  fullscreen_fit`, leaving restores the previous mode; files / folders dropped onto the
  window open as on the command line; config test; the owner checks in H-20.

> Plain English for an owner who does not read Rust fluently.

## What + why
**Fullscreen (T-009).** F11 asks the compositor for fullscreen and switches the view to
`[view] fullscreen_fit` (default `fit`; `actual`, `width`, `height`, `fill` also work).
XnViewMP and most viewers keep a separate fit for fullscreen. F11 again leaves fullscreen
and puts back the scale mode you had.

**Drop to open (T-011).** Dropping files from a file manager opens them like the command
line does: one file opens its folder positioned at it, one folder opens the folder (with
`[view] recursive`), several make exactly that set. BUT the window library blik uses
(winit 0.30.13) implements file drops only for X11. Its Wayland backend has no drag and
drop (checked in its source: only `x11/event_processor.rs` emits the event). On the owner's
Wayland session nothing happens. The code is in, works under X11 / XWayland, and starts
working on Wayland the day winit adds it. T-011 stays open as blocked upstream. Writing a
Wayland drag-and-drop client by hand is not worth it for this one convenience.

## Key files walked
- `crates/blik/src/main.rs` - `Command::ToggleFullscreen` arm, `open_dropped`, the
  `dropped_files` read at the top of `ui`.
- `crates/blik-core/src/config.rs` - `[view] fullscreen_fit`.
- `crates/blik-core/src/input.rs` - `Command::ToggleFullscreen` (F11).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the compositor reports fullscreen state back (egui's
  `viewport().fullscreen`). **Would break if:** it reports nothing - a second F11 would then
  ask to enter again instead of leaving; the owner's H-20 run shows it.
- **Assumed:** winit will gain Wayland drops. **Would break if:** never - then the feature
  is X11-only for good, and DESIGN says so.

## How to verify
- `make test` (config.rs `fullscreen_fit_parses_the_five_modes`; input.rs name round trip).
- Owner (H-20, 2026-10-07): F11 in and out with the mode restored - correct; a drop on
  Wayland does nothing, as expected.
