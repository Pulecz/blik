# 0580 - macOS: an HDR video has its real brightness

- **Date:** 2026-12-28
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none; it follows D-439 and goes with 0577, which is the owner's to rule (D-458)
- **Done when:** an HDR video alone in the window is brighter than white on a screen that can do it and runs smoothly, every
  other view is as before, and Linux gives the test numbers it gave before

## What + why
On Linux blik's whole window becomes an HDR one while an HDR video is shown. macOS does not do that for an OpenGL window: its
white came out wrong or grey (0579). So on macOS the video gets a layer of its own beneath the window, and the window leaves a
hole there. blik's strip, menus and texts stay in the window, above the video, as bright as ever.

Only videos: a photo would need the same layer and is not done. `[view] hdr = "off"` turns it off. If the layer cannot be made,
blik says why once and the video is squeezed to normal brightness as before.

## Concepts explained (Rust / Wayland / GPU / terminal)
**Buffers.** mpv draws into one of four 10-bit buffers that OpenGL and macOS share (`IOSurface`), and the layer is told to
show it. A buffer macOS still holds is skipped.

**Who says when.** First the window's own frames drew the video, and it stuttered all the time in full screen: a picture stood
for one refresh, the next for three. Now the screen's refresh signal (`CADisplayLink`) draws it, mpv is told the screen's rate
(`video-sync=display-resample`), and the window draws ten times a second for its progress line. The signal stops after 30
refreshes with nothing new, so a paused video costs nothing.

**The window must not wait.** Its own frames waited for the screen, on the thread that draws the video too: with the pointer
moving over the video, the video fell to half its rate. While the signal draws, the window does not wait. The price: it then
draws up to 360 times a second as long as the pointer moves.

**The hole** is egui's own `Shape::Clear`. It needs a window that can be see-through, so eframe's background is made opaque.

## Compared with mpv's own macOS code (0.42, `video/out/mac`, `cocoa_cb_common.swift`)
- The same: PQ with BT.2020 as the layer's colour space, `wantsExtendedDynamicRangeContent`, 10 bits told to the renderer.
- Taken over: the layer is opaque and black; the exact refresh interval (59.94 is not 60); no work for a window out of sight.
  mpv asks its window for that. libmpv always answers "visible", so tied to the screen it would wait 200 ms for each refresh
  of a hidden window; blik gives it its usual timing back until the window is seen again.
- Different: mpv's Vulkan output also hands the film's peak brightness to macOS, which then squeezes what the screen cannot
  show. Here it is cut, as on Linux. mpv's own `target-peak` would squeeze, but took white down with it (203 to 168 nits at
  400, for a film that names no peak).

## What a review found before the commit
- `CAToneMapModeNever` came with macOS 15. Linked by name, it would have kept blik from starting at all on macOS 14; it is
  looked up while blik runs.
- After an HDR video and a photo, blik's own colours were converted for an HDR window until mpv had named the next video.
- The window can be see-through, so wherever the hole and the layer did not meet, the desktop showed. Its ground is black.

## Key files walked
- `crates/blik/src/video/layer_mac.rs` - `Layer`, `Film`, `Beat` - the layer, its buffers and the refresh signal.
- `crates/blik/src/video/render.rs` - `frame_beneath`, `hide`, `draw_into` - where a frame goes to the layer; what mpv is asked.
- `crates/blik/src/video/setup.rs` - `HDR_OPTS` - on macOS with the three timing options, saved and put back like the others.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** everything runs on the main thread, and the layer goes before mpv's render context (`begin_close`). **Would break
  if:** a close skips `begin_close`: the signal would draw with a freed context.
- **Assumed:** the window's frame view takes a view beneath winit's. **Would break if:** winit or macOS puts another view there.
- **Risk:** a mpv script or profile that sets `video-sync` itself is overruled while an HDR video plays.
- **Not tried:** an external screen, a move between two screens, low power mode (mpv measures the slower rate by itself, after
  about 500 refreshes), macOS 14 and 15.

## How to verify
`cargo test -p blik layer_mac`. By eye: an HDR video on a MacBook's own screen is brighter than the white of blik's strip, `i`
does not say `-> SDR`, and full screen runs without stutter. `--verbose` says `video drawn as HDR` and the layer's rate.
Seen so in blik on a MacBook's own 120 Hz screen, 2026-12-28, with a made test clip: brighter than white, smooth in full
screen, no desktop at the edges. Refreshes missed: 92 of 2748 while the window still waited, 7 of 3985 since. After a restore
from the Dock a few pictures come late for 1.5 s; libmpv alone does not do that, so it is the window or macOS' animation.
