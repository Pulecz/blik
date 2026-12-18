# 0443 - The GUI lessons routed to the framework survey and the Rust KB

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** none (the owner's ask, below; routes are rule 24 and the KBs' own READMEs)
- **Done when:** the framework survey holds the handoff, the Rust KB's section is here, and the gap that hid
  this repo's Rust KB sections is named to the owner

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner, 2026-12-18: "all of the lessons for the gui should be reflected in @../a Rust GUI study/ and
referenced in @../rust_lesson_learned/ too, there are other projects with egui that will heavilly learn from
these lessons".

The GUI KB (`../gui_lessons_learned`, at `5cadeff`) holds 88 lessons, 45 of them about egui or eframe and 49
from blik. The framework survey's egui card meets the KB in one bullet; the Rust KB names the GUI KB in one
line of its README. Each repo takes work its own way:
- **The framework survey** (`../a Rust GUI study`, a project) takes a `<source>_handoff.md` in its root
  (rule 24): `image_viewer_organizator_handoff.md` asks for a section of egui lessons in its egui card, the
  same for iced, gpui and gtk-rs, the KB's index in its cross-cutting findings and DECISION.md, and a list
  kept current by a check, not copied once.
- **The Rust KB** takes no handoff in its root (its D-013): the section below is its route.

## The gap found on the way
The Rust KB's `make intake` reads the journals of the repos listed in its README's "Sources so far" and of
every repo whose CLAUDE.md carries the heading `## Rust experience KB` (its scripts/intake.py, `BLOCK`).
blik is not listed, and its block lives in `docs/working-rules.md` (line 245), moved there to keep CLAUDE.md
small (rule 42). So the Rust KB has never seen blik's `## Rust KB feedback` sections: journals 0298, 0345,
0349 and this one. The gap is the intake's (rule 34): it reads one file where the standard allows two. The
python KB's intake has no `BLOCK` reading working-rules either (not checked further). The fix is the Rust
KB's own, so it goes to the owner: a session there makes the intake read `docs/working-rules.md` too, or
lists blik in "Sources so far", then runs `make intake`.

## Rust KB feedback
The owner's ask of 2026-12-18 (quoted above): the GUI lessons referenced from this KB, since other egui
projects learn from them.
- The README's one line to the GUI KB becomes an index entry: the 45 egui / eframe lessons of
  `../gui_lessons_learned/lessons/*.md` (counted at `5cadeff` by a lesson body naming egui or eframe), and the
  11 winit and 9 wgpu ones, found from this KB's index under a heading a Rust session greps for ("egui",
  "eframe", "GUI"), each pointing at its GUI KB anchor, not copied.
- A Rust lesson of this KB that a GUI lesson cites (the vendored-eframe backport, `config-and-ops.md`) links
  back to it.
- Your intake reads `docs/working-rules.md` for the block as well as CLAUDE.md (see "The gap" above): blik's
  sections 0298, 0345 and 0349 wait there unread.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a lesson "about egui" is one whose body names egui or eframe. **Would break if:** a lesson binds
  egui without naming it (a winit or glow one); the handoff lists winit and wgpu apart for that reason.

## How to verify
`ls ../a Rust GUI study/image_viewer_organizator_handoff.md` exists; in the Rust KB, `make intake` lists
this entry once the gap is closed.
