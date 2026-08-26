# blik - ROADMAP

Ordered plan, NOT commitments. Items graduate to real work when a session starts them. The source of
truth for scope is DESIGN.md; this file is only about ORDER. Scope discipline lives in DESIGN sections
2 (IS/IS NOT) and 8 (risks) - resist drift toward an editor or a DAM.

## Implementation order

Phase 0 - Scaffold (this session)
- Doc set + Makefile + git init + first commit. blik-core as a compiling stub (no logic). DONE when
  the repo is navigable by a fresh session via HANDOFF.md.

Phase 1 - Research sweep (multi-session)
- SURVEY.md steal/avoid pass over the Arch Wiki image sections.
- RESEARCH_<tool>.md per priority tool (viewers first), verdicts ruled into DESIGN feature catalog.
- Clone priority tools read-only into reference/ for source study (swayimg, imv, nsxiv, qView, nomacs).
- Deliver the "most-similar program + market gap" positioning.

Phase 2 - Blocking spikes (gate)
- S2 decode + lazy-load throughput (the "fast open" bet) - do early, it validates principle 1.
- S3 format coverage.
- S1 GUI hot-path (egui vs winit+wgpu) - decides the toolkit.
- S5 directory scan + watch.
- S4 TUI feasibility (foot/sixel) - decides whether a TUI is ever in scope.
- Gate: fold every verdict into DESIGN + write docs/journal/0000-spike-phase.md before app code.

Phase 3 - v0.1 core + viewer
- blik-core: scan model, decode dispatch, EXIF orientation, lazy prefetch, thumbnail cache.
- blik GUI (chosen toolkit): single-image view, zoom/pan/rotate, folder riffle, fit/1:1 modes.
- End-to-end smoke: `blik pic.png` opens fast; arrow-key riffle with lazy neighbors.

Phase 4 - Organizer + culling
- Grid overview (`blik .`), cull-move to target folders by keypress, file ops (copy/move/rename/trash).

Phase 5 - Structural edits + CLI batch
- Crop / rotate / flip / resize / convert in the GUI.
- CLI batch convert/resize/compress (engine decided by O-2 after Compression research).

Later / maybe
- Opt-in SQLite tags/ratings. Slideshow. Per-image state restore (shufti idea). TUI front-end (if S4
  passed). RAW decoder backend behind the pluggable trait. Light color adjustments (D-3 "maybe").

## Environment notes
- Target: Linux/Wayland (developed on Arch, foot terminal, sway/wlroots).
- Rust 1.98 (Arch package) as of 2026-08-26.
- Heavy measurements run on the owner's real image folders, by the owner (see CLAUDE.md execution model).
