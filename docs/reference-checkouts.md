# The folder reference/

`reference/` in the repo root holds read-only source checkouts of OTHER people's tools, studied for ideas and algorithms. This directory is
gitignored: the checkouts are NOT part of blik and are never built into it.

## Rules
- Clone here to READ, never to copy code. Findings go into a living, dated RESEARCH_<tool>.md at the repo root;
  verdicts go into DESIGN.md. Mind each project's license - described behavior and ideas only.
- Nothing here compiles as part of blik. Keep it out of the Cargo workspace.

## Priority checkouts (Phase 1 research)
- swayimg (C, Wayland, no toolkit) - the closest tool to blik; study its render loop, config/keybindings,
  and gallery/thumbnail mode.
- imv (Wayland/X11) - lightweight viewer, backend abstraction.
- nsxiv / sxiv (imlib2, X11) - minimal viewer + thumbnail mode, keybinding model.
- qView (Qt) - minimalist viewer UX.
- nomacs (Qt) - fast start, configurable panels; where the viewer/organizer line sits.

Add others as the sweep proceeds (pqiv, gThumb, Geeqie, oxipng, etc.).
