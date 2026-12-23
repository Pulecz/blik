# 0532 - HDR videos and photos with their real brightness

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-439

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
With HDR on, blik still squeezed an HDR video into ordinary brightness and showed an HDR photo pale. Now, alone in the
window, both have the light the file asks for. S37 had shown the way; this is the build.

**One word instead of a yes or no.** Since T-460 the code asked "is it wide?" in a dozen places. HDR would have been a
second yes or no beside it, with one combination that must never happen. Now there is one word, `Space`: sRGB, wide or
HDR. Each picture has one, the window has one, and converting is one function between them.

**The switch** is its own small file, `video/hdr.rs`, without mpv or OpenGL in it: what mpv said goes in, what this
frame should do comes out. So its cases, a silent mpv among them, are plain unit tests.

**Plates.** blik's half-black plates looked right at first and were a third too dark over black. The graphics card mixes
numbers, not light, and PQ's numbers lie differently. A see-through colour has two dials, colour and alpha, so two cases can
be exact: over black and over a middle grey.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **PQ:** a scale from 0 to 10,000 nits whose steps are as big as the eye's. **HLG:** the broadcasters' scale, relative to
  the screen. **Nit:** one candle a square metre; a monitor's white is 100 to 300.
- **State machine:** a thing that remembers where it is and answers each event by a rule.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a cut by the panel looks fine without `target-peak`. **Would break if:** highlights of the owner's films
  turn into flat patches at 455 nits. H-201 shows a picture with such a highlight. **DESIGN bet:** D-439.
- **Assumed:** 203 nits is what the owner's desktop white is in HDR; sway says so for every screen.
- **Assumed:** mpv answers within 500 ms. A slower one gets its first frame squeezed, then right.
- **Assumed:** sway's own conversion on a real HDR screen is the headless one's; held for colours in H-200.

## How to verify
`just wide-test hdr` (30 checks, 35 s, 0.6 GB). On the panel: H-201.

## GUI KB feedback
Lessons go to gui_lessons_learned: a PQ window needs every own colour converted, white included, and textures' tint left
alone; see-through colours need two points, not a copied alpha.
