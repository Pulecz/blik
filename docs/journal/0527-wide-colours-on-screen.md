# 0527 - a P3 photo in its own colours on an HDR screen

- **Date:** 2026-12-22
- **Commits:** this commit, spike S36 included
- **Tier:** 2
- **Decisions:** D-436 (wide colours: what, when), D-437 (the Wayland crates by name)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A phone's photo is mostly in Display P3, whose red and green go past what sRGB can say. blik brought every such photo
to sRGB, right on a plain screen and a loss on an HDR one. The task had said for weeks that it waits for egui. It did
not: sway 1.12 takes a window with a colour tag, and a program may speak to the compositor beside its toolkit.

blik now does. It opens a second conversation on the connection the toolkit already has (an *event queue* of its own,
so neither reads the other's mail), asks what the screen is, and while one wide photo shows it hands the window over
as BT.2020. Everything in the window is then BT.2020, blik's own buttons too, so their colours are converted on the
way out.

Three things the code taught, none of them in a document:
- **Ask early.** sway tells a window what its screen is when the window enters it. My first version asked at the first
  wide photo, to cost nothing before, and was told sRGB for ever. The trial had asked at the start and never saw this.
- **P3's red fits nowhere.** It lies a hair outside BT.2020 and even ProPhoto, so a colour library that writes into a
  known space cuts it: 21 where 18 is right. The curves and the matrix are applied here, with no space in between.
- **A colour that is no colour.** egui marks "use this text's fallback" with a special green. Converted, it was no
  longer recognised and every text and icon went green. My numbers said all was well, because fullscreen hid the
  toolbar; the screenshot said otherwise. The test now reads the bars, and failed on that build (2194 pixels, up to 71
  levels).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a real HDR screen goes the way of the headless one that a preload lets claim HDR. **Would break if:**
  the driver refuses 10-bit PQ or the monitor has its own idea of BT.2020. H-200 is the proof.
- **Assumed:** eframe drops the app while winit's loop still runs (`save_and_destroy`), so the queue dies before the
  connection. **Would break if:** an eframe bump changes that order: a crash at exit; `just wide-test` checks the
  exit.
- **Accepted:** HDR switched while blik is idle is followed at the next frame; the colours are right meanwhile.
- **Accepted:** `just wide-test` is not in the release's suites: it needs wlroots' headers and Vulkan.

## How to verify
`just wide-test` (2 s): 16 checks. By hand: `swaymsg output DP-1 hdr on`, a P3 photo, i says `Display P3, wide`.

## Rust KB feedback
moxcms 0.8.1's transforms cut at the edge of the space they write, in floats too; its extended range is behind a
feature. Display P3's red is outside BT.2020 and ProPhoto. The way out: `create_transform_f32` for the three curves
alone, `colorant_matrix()` for the primaries. And a test that starts a copied program: `LD_PRELOAD` is ignored by a
binary with a file capability (/usr/bin/sway), a plain copy has none.

## GUI KB feedback
Written as a lesson there (images-and-video.md, 2026-12-22); nothing left to take.
A probe that compares screens proves nothing about a part that is not on them: look at one picture before believing
the numbers. And a hook over finished shapes leaves the toolkit's marker colours alone.
