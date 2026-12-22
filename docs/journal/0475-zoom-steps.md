# 0475 - zoom in real steps, with limits that give a little (T-452)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-411; T-020 (zoom at the pointer), D-337 (what a click does)
- **Done when:** unit tests on the steps, the limits, the stretch and its way back, and on the point under
  the pointer staying put through all of it. The steps on a real window, before and after, are the
  look suite's (journal 0476).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A press of `+` made the picture 10 % larger, so going from fit to pixel level took some fifteen
presses, and a wheel's notch gave 6 %. GNOME's viewer (loupe) uses one and a half times a press and
1.3 times a notch, and it feels right; blik takes those numbers. A key held down still moves in small
steps, since its repeats come 25 times a second.

The old limits were 0.05 and 50 times whatever size the picture fitted at, which means something
else for every picture. The new ones are what one sees: a picture pixel is never larger than 20
screen pixels, and the short side never smaller than 16. At a limit the picture gives a little and
springs back, so one sees that the key was heard and that there is no more.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A wheel and a touchpad speak differently:** a wheel sends lines (one notch is one line, or parts
  of one on a fine wheel), a touchpad sends pixels. The kind of the last event says which rule holds.
- **Steps that multiply:** egui spreads one notch over a few frames. If each frame's part is a power
  (1.3 to the 0.5, 1.3 to the 0.25, ...), the parts multiply to exactly 1.3 however they are cut.
- **A rubber band:** the zoom asked for and the zoom drawn are two numbers past a limit. The asked
  one runs back to the limit in 200 ms, fast at first; the drawn one is the limit times the asked
  way past it to the power 0.3, so pushing harder shows less and less.

## Key files walked
- `crates/blik-core/src/view.rs` (`wheel_factor`, `ZoomLimits`, `ZoomBand`, `ViewState::zoom_step`,
  `zoom_back`); `crates/blik/src/main.rs` (`zoom_key`, `zoom_step`, `zoom_settle`, the wheel, the
  double click).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a wheel comes as lines and a touchpad as points on Wayland (winit's two kinds of
  scroll). **Would break if:** a mouse with a free-spinning wheel sent points: its notch would be
  0.5 % a pixel, about 8 % a notch.
- **Assumed:** any other command may cut the spring short (`zoom_settle`): the view that is kept for
  a picture (`[view] remember`) is never a stretched one.

## How to verify
`cargo test -p blik-core view`; `LOOK=zoom python -I scripts/look-test.py`.
