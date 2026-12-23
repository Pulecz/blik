# 0531 - The black videos were blik's own fault: libmpv drew with blending on

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new; the ground under D-305, D-316, D-317 and D-391 is gone (T-529)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Since November some of your videos came out black, or as a few stripes, and stayed so. blik blamed the Radeon driver and
got three workarounds: a new texture per size, no hidden photo upload, and a watch that switches a black video to
software decoding. It was blik.

**How it came out.** HDR (T-526) made it happen in every start: a clip of patches lost most of its rows. mpv's own copy of
the same decoded frame was whole, so the decoder was innocent. Kept old textures cured it, and so did another format for
mpv's working textures. That pointed at old memory being mixed into new pictures.

**The cause.** OpenGL is one big switchboard that everyone in the window shares. egui switches *blending* on (new colour
mixed with the old one) and leaves it on. libmpv's header asks for it to be off. With it on, mpv's first step mixes the
video into whatever its fresh texture's memory held before. That is harmless for numbers, since the video covers them
completely: 1 times the new one plus 0 times the old one. But such a texture can also hold "not a number", and 0 times
not-a-number is not a number. That pixel is black, and since each frame mixes with the last, it stays black.

So it needed memory that something else had just used: a closed video, a changed size, a photo. This is why it looked like
a matter of order and luck, and why software decoding often helped: it uses other textures.

**The fix** is one function, `standard_state`, called before libmpv makes its renderer and before each draw.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **NaN**, "not a number": what 0/0 gives. Every sum with it is NaN again. Only float textures can hold one; mpv takes
  16-bit floats for its working steps.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** T-258, T-279, T-285 and T-287 are this fault. Shown is only today's case (a size change right after the
  first frame); theirs have the same marks. **Would break if:** a black comes back; the watch (D-316) stays in until T-529
  has replayed their routes without it.
- **Assumed:** no other switch egui leaves matters to mpv. Read before a draw: cull, depth, stencil and scissor tests off,
  sRGB writes off, blending on.

## How to verify
`just wide-test` compares every pixel of HDR and SDR clips on the card's decoder, in a window that changes its size at the
start. By hand, that start 20 times: 226 or more black rows of 270 in every one before, 0 in every one after, for `vaapi`
and `vaapi-copy`.

## GUI KB feedback
A lesson goes to gui_lessons_learned: a foreign renderer in egui's GL context gets the state its header asks for, before
every call.
