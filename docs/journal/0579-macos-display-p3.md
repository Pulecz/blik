# 0579 - macOS: a photo's wide colours on a Display P3 screen

- **Date:** 2026-12-27
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none; it follows D-436 and D-438 and goes with 0577, which is the owner's to rule (D-458)
- **Done when:** a Display P3 photo shows its own red on a screen that has it, an sRGB photo keeps its pixels, and Linux
  gives the test numbers it gave before

## What + why
Phones store photos in Display P3, and every newer Mac's screen shows it. On macOS blik cut them to sRGB, because the way to
tell the system about wide colours was written for Wayland. Now the window is tagged Display P3 while such a photo is the
one shown, and sRGB otherwise. What decides when a picture is wide, and decodes it again, is the code Linux uses.

On Linux `"auto"` waits for a screen in HDR, since sway does not tell whether a screen is wide. macOS tells it, for each
screen, so there `"auto"` means: the window's screen has Display P3.

## Concepts explained (Rust / Wayland / GPU / terminal)
**Why P3 and not BT.2020.** The wide window on Linux is BT.2020, the widest space the protocol names. No Mac screen shows
all of it, and 8 bits spread over it are coarser. In Display P3 a P3 photo keeps its very numbers. macOS also decodes a
window with sRGB's own curve where sway takes gamma 2.2, so `wide.rs` has two functions, `decode` and `encode`, for both.

**The tag and OpenGL.** AppKit gives the new colour space to the window, but the surface OpenGL draws to keeps the old one
until the context gets `update`.

## Key files walked
- `crates/blik/src/wide_colour_mac.rs` - `WideColour` - the same doors as the Wayland file.
- `crates/blik/src/own_colours.rs` - `OwnColours` - moved out of `wide_colour.rs` as it was, for both systems.
- `crates/blik-core/src/wide.rs` - `TO_WIDE`, `FROM_WIDE`, `decode`, `encode`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the tag changes with the frame drawn after it. **Would break if:** macOS shows the old frame once more under
  the new tag: colours would jump a little for one frame.
- **Tried and dropped: HDR by the same tag** (PQ in BT.2020, as on Linux). macOS takes it and says HDR is on, and white is
  wrong or the picture falls back to grey. A layer of its own beneath a see-through window showed it right.

## How to verify
`cargo test -p blik-core wide`. By eye: a picture tagged Display P3 with (255, 0, 0) beside (234, 51, 35): two reds on a P3
screen, one red with `wide_colour = "off"`. Seen so in blik's window on a MacBook's own screen,
2026-12-27: two reds, two greens, and an sRGB picture beside them looked as usual. No external screen was tried.
