# 0006 - organizer sweep + market-gap synthesis

- Date: 2026-08-27
- Commits / spikes: this commit; RESEARCH_gThumb/Geeqie.md; SURVEY "Positioning / market
  gap"
- DESIGN refs: section 2 (positioning), 4 (LocationSource + central DB), 5 (organizer
  catalog), 7, 10, 11 (O-5 refined)

## What + why
Finished the organizer research (gThumb, Geeqie; nomacs was studied earlier) and produced
the bonus market-gap synthesis the owner asked for, answering "why are there so many image
viewers?".

Organizer outcomes folded into DESIGN:
- COLLECTIONS: a named, ordered, CROSS-FOLDER list of image path-references that BECOMES the
  navigation set (open a collection, next/prev walks it across folders) [Geeqie .gqv /
  gThumb catalogs]. blik stores these as rows in the opt-in central DB (references only,
  files never move to join a collection).
- FLAG-BUCKETS: press Alt+1/2/3 to toss the current image into a scratch bucket while
  riffling, then flush a bucket to a target folder [gThumb selections] - the lightest
  "collect then act" cull primitive, the piece nomacs did not cover.
- MARKS + set algebra + filter-by-flag [Geeqie]; RATINGS 0-5 kept separate from binary
  marks; the SORT-BAR CULL ENGINE (keypress -> move/copy/trash/append-to-collection to a
  target, auto-advance, reversible undo)
  - which is blik's cull loop almost verbatim, but blik binds targets to direct keys.
- LocationSource abstraction [gThumb FileSource]: folders / collections / flag-buckets all
  implement ONE trait, so one grid + viewer + keymap serve every location type.
- gThumb and Geeqie both store metadata as sidecars + optional embedded write-back; the
  per-op sync tax (every copy/move/delete must also copy/move/delete the .comments/.xmp) is
  concrete proof of why blik's central-DB-only choice (D-002) is right. Steal only the
  READ-side merge (read embedded EXIF/XMP for display, never write back) + the
  deferred-write-queue-with-timeout.

Market-gap synthesis (SURVEY): the image-viewer space fragments like the
terminal-file-manager space (analogy from ds) - low barrier, orthogonal axes (layout x
interaction-culture), toolkit/DE lock-in + the X11->Wayland orphaning, and scope overreach.
There is NO "mc of image viewers" for the fast-viewer-culler niche; the wanted feature-set
is SPLIT across mpv (speed) / XnViewMP (cull) / IrfanView (light) / swayimg (Wayland), none
combining them open + Wayland-GPU + built-in-cull. That empty intersection is blik's gap.
Positioning is honest and modest: a personal tool for ~5 kindred users, vibe-coded prototype
-> planned clean human rewrite as the credibility path; not a market disruptor.

## Concepts explained
- Collection vs folder: a folder is where files physically live; a collection is just a
  saved LIST OF PATHS (possibly from many folders) that blik shows and navigates as if it
  were a folder - without moving anything. Storing the list in a central DB (not scattered
  files) means culling a collection never disturbs the originals.
- The sidecar-sync tax: when ratings/tags live in a little file next to each image (a
  "sidecar"), every copy/move/delete of the image must also copy/move/delete its sidecar, or
  the metadata is lost/orphaned. A central database sidesteps this entirely - the metadata
  is keyed by the file, not glued beside it.

## Key files walked
- reference/{gthumb,geeqie}/src (catalogs/collections, selections/marks, sort-bar, metadata
  write paths). Wrote RESEARCH_gThumb/Geeqie.md (frozen). Amended DESIGN (sections 2, 4, 5,
  7, 10, 11 O-5) + SURVEY (positioning section + gThumb/Geeqie steal/avoid).

## Assumptions + risks (the postmortem ledger)
- Assumed: collections + flag-buckets + marks + ratings all belong in the one opt-in central
  DB (off by default). Would break if: users want their collections/ratings portable to
  other apps. DESIGN bet: keep optional .gqv / XMP EXPORT, but the DB is the working store;
  D-002 (no sidecars).
- Assumed: the "fast + light + Wayland-GPU + built-in-cull + open" intersection is genuinely
  empty. Would break if: a tool already fills it (re-check XnViewMP-open-clones, newer
  Wayland viewers). DESIGN bet: the 9 viewers + 3 organizers studied support the claim;
  revisit if a closer tool surfaces.
- Assumed: the modest ~5-user bar + vibe-coded->rewrite path is the honest positioning. This
  is the owner's own framing; recorded, not invented.

## How to verify
- RESEARCH_gThumb/Geeqie.md committed + frozen + license-guarded; verdicts match DESIGN
  section 5 + O-5. SURVEY has the "Positioning / market gap" section; DESIGN section 2 has
  the positioning summary. Organizer sweep marked done in section 7. `make ascii-check`
  clean.

## Open questions
- The v0.1 app build plan is the next step (core lib: Decoder + LocationSource +
  scan/prefetch + thumbnail cache + central DB; egui viewer; riffle; basic cull).
  Processing/compression sweeps (O-2) + color pickers remain, lower priority.
  Perceptual-hash near-dup grouping [Geeqie] is a strong future cull milestone.
