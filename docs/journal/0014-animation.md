# 0014 - v0.1.x Phase C: animated GIF / WebP playback

- Date: 2026-08-27
- Commits: 75d8efb (core), f795db9 (bin); this (docs)
- DESIGN refs: section 5; D-010

## What + why
Last v0.1.x phase: animated GIF + WebP playback - the one model change of v0.1.x. The
decode/cache value went from a single frame to `Frames` (a still is just one frame).

- blik-core: decode() returns `Frames { Vec<Frame { image, delay_ms }> }`. Animated GIF/WebP
  decode every frame (image crate `AnimationDecoder`, full-canvas RGBA + per-frame delay);
  everything else is one frame. `Frames::frame_at` / `ms_to_next_frame` drive a looping
  clock; `bytes()` budgets the cache. `Prefetcher` now caches `Arc<Frames>`. A `TogglePlay`
  command (key `p`) pauses/resumes.
- blik bin: an animation clock (reset on nav) picks the active frame by elapsed time,
  uploads it, and `request_repaint_after` the exact next-frame delay.

## Concepts explained
- Reactive animation: instead of free-running at a fixed fps, the UI computes the current
  frame from the wall clock and asks egui to repaint AT the next frame boundary. So a 10fps
  GIF wakes ~10x/s, a paused or still image wakes never - the 0%-idle property (D-010)
  survives even with animation.
- Pause banks elapsed time (`anim_offset_ms`) so resume continues where it left off.

## Verified
- Headless: a 3-frame GIF decodes as multi-frame.
- Live (grim + wtype): while playing, the frame advances (red -> blue across 0.3s); after
  `p`, it freezes (red -> red).

## Assumptions + risks
- All frames decode eagerly to full RGBA. A long GIF can be large; the cache byte-budget
  bounds the browse window but never evicts the visible item, so one huge animation can
  exceed the budget. Lazy per-frame decode + a frame cap is a later refinement.
- Frame delays clamped >= 20ms (no 0-delay spin). Loops infinitely (GIF loop-count not yet
  honored).

## How to verify
- `blik anim.gif` auto-plays; `p` pauses/resumes. `blik --selftest` shows it decodes.

## v0.1.x COMPLETE
All v0.1.x features are built: single-file arg, the input architecture (keymap + TOML),
rotate, fixed-scale modes, static formats (SVG + optional HEIF/AVIF), and animation. Next:
v0.2 cull.
