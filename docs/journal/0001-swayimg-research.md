# 0001 - swayimg research (first viewer studied)

- Date: 2026-08-26
- Commits / spikes: this commit (docs only, no code)
- DESIGN refs: section 5 (feature catalog), 6 (S1 note), 7 (pipeline), 8 (R-1), 10 (decision
  log)

## What + why
First tool in the research sweep. swayimg is the closest existing tool to blik's viewer half
and the one the owner already likes, so it sets the bar. Read its docs + full C++ source
(read-only, in reference/), wrote the frozen RESEARCH_swayimg.md, and ruled its features
into DESIGN as ADD/DEFER/REJECT. The point is to steal proven mechanisms and, more
importantly, to find the gap blik fills.

Headline outcome: swayimg is a viewer, not an organizer. It marks images (in memory) and can
skip them from the list, but it does NOT move/copy/delete files - that is left to user Lua
scripts. blik's built-in "cull to target folder by keypress" is therefore a real
differentiator, not a me-too feature.

## Concepts explained (idioms swayimg uses that blik will reuse in spirit)
- Software rendering (no GPU): swayimg draws into a plain block of shared memory (a "wl_shm
  buffer" in ARGB pixels) and asks the Wayland compositor to show it. There is no
  graphics-card code at all, yet it is fast. This matters because blik's S1 spike assumed
  the GPU; swayimg shows a CPU path can be enough for a single image (the GPU mainly helps
  the thumbnail grid and buttery continuous zoom).
- Self-probing decoder registry: instead of a big "if extension == jpg" switch, each format
  module says "here are my magic bytes; if the file starts with them, I will decode it."
  They are tried in priority order, first match wins. blik's planned Decoder trait is the
  same idea (with the `infer` crate sniffing magic bytes).
- Read-ahead thread: after showing image N, a background thread quietly decodes N+1, N+2 ...
  into a small cache, and keeps a few just-viewed images in a second cache. So pressing
  "next" shows an already-decoded image instantly. This is exactly blik principle 2
  ("riffle, do not click") and the S2 spike will model it.
- Virtualized gallery: the thumbnail grid only ever builds and decodes the thumbnails you
  can actually see (plus a small margin), not all 50,000. Off-screen ones are evicted.
  Without this a big folder would blow up memory. Thumbnails are also cached on disk, keyed
  by the file's inode+size so a changed file invalidates.

## Key files walked
- reference/swayimg/README.md, USAGE.md, CONFIG.md, TIPS.md - the user-facing feature +
  keybinding + Lua config surface.
- reference/swayimg/src/ - application.cpp (fd poll loop), ui_wayland.cpp (wl_shm present,
  no EGL), render.cpp (CPU rasterizer + Magic Kernel Sharp AA), imageformat.cpp + formats/
  (probe-chain registry), imagelist.cpp + viewer.cpp (image list + read-ahead caches),
  gallery.cpp + layout.cpp (virtualized grid + on-disk thumb cache), fsmonitor.cpp (inotify
  on parent dir), input.cpp + defaults.cpp + luaengine.cpp (per-mode key->action maps + Lua
  bindings).
- Wrote: RESEARCH_swayimg.md (frozen). Amended: DESIGN.md (sections 5,6,7,8,10), SURVEY.md
  (swayimg DONE + nomacs organizer).

## Assumptions + risks (the postmortem ledger)
- Assumed: a CPU present path (wl_shm / softbuffer) can hit blik's open-to-pixels target for
  a single image. Would break if: S2/S1 measurements on the owner's real folders show CPU
  scaling/zoom is janky at 4K+. DESIGN bet: S1 now measures a CPU baseline alongside egui
  and winit+wgpu (section 6), so this is tested, not assumed.
- Assumed: built-in file-op culling (move/copy/trash to target) is the right blik
  differentiator vs swayimg's script-it-yourself marks. Would break if: the owner actually
  prefers a scriptable hook model. DESIGN bet: principle 3 + the culling feature; O-1
  (config model) stays open.
- Assumed: blik can keep a narrow format set (D-004) while swayimg supports 21. Would break
  if: the owner's real folders lean on RAW/exotic formats often. DESIGN bet: pluggable
  Decoder trait + embedded-thumb idea deferred with RAW.
- Assumed: RESEARCH_swayimg.md is complete enough to freeze. Would break if: a later tool
  contradicts a swayimg verdict. DESIGN bet: verdicts live in DESIGN (amendable), the
  RESEARCH file stays frozen.

## How to verify
- RESEARCH_swayimg.md exists and is committed; its ADD/DEFER/REJECT verdicts match DESIGN
  section 5.
- `make ascii-check` clean. reference/swayimg absent from `git status` (gitignored).
- DESIGN section 10 has the Session 1 entry; SURVEY marks swayimg DONE and nomacs as an
  organizer candidate.

## Open questions
- O-1 (config/keybinding): swayimg proves a scriptable Lua model works but it is heavy; blik
  leans toward a declarative TOML keymap. Revisit when studying vimiv-qt (modal keys) and
  after the UI_UX phase.
- Should S1 gain the CPU baseline as a formal third contender, or just a baseline number?
  (Raised for owner.)
