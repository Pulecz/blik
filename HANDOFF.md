# blik - HANDOFF

Onboarding for a fresh session: what is carried in-head, plus a self-test. Do the self-test
first; if any item fails, stop and fix your understanding before touching anything.

## What blik is
A fast, keyboard-driven image VIEWER + light file-operations ORGANIZER for Linux/Wayland.
Views, riffles, culls. NOT a raster editor, NOT a DAM. Full scope: DESIGN.md sections 1-2.

## Where status and work live (since 2026-10-06, journal 0033)
- Current status: CLAUDE.md "Status" paragraph. Release history: ROADMAP.md milestones and
  the journal (docs/journal/, JOURNAL.md index). The long status log this section used to
  carry was deleted then - every line of it is in a journal entry.
- Two lines since 2026-12-26 (D-496): `main` is 0.7.0, waiting for its stamp, and takes only what that needs (its next ids:
  T-596, D-493, journal 0568); `next` is 0.8.0 (from T-600, D-496, journal 0570). `git switch main` before the standard's
  letter is applied, then `git rebase main next`. Built on `next` by 2026-12-27: T-600, T-601, T-602. T-603 (the bar) and
  T-604 (the zoom, `mosaic`) wait for the owner's yes to the drawings page `bench/local/drawings-0.8/index.html` (gitignored);
  its two questions are in TODO_human.md.
- LLM work queue: TASKS.md. Owner queue (package tests, real-folder runs, decisions):
  TODO_human.md. Rulings: DESIGN "Decisions ledger" (D-nnn).
- Read order and commands: CLAUDE.md.

## Knowledge carried in-head, not obvious from the repo
- Origin: the owner is dissatisfied with existing viewers. mpv *.png is fast but dumb;
  xnviewmp is powerful but slow/closed; GIMP/Krita are editors. swayimg (C, Wayland, no
  toolkit) is the closest usable tool and the main thing to learn from. IrfanView is the
  reference feel.
- The dominant real-world action is riffling next/next/next through a folder - hence the
  lazy-load + prefetch obsession (principle 2).
- The organizer is FILE OPERATIONS, not metadata. Culling = move files to target folders by
  keypress.
- GUI toolkit was chosen by spike S1 = egui/eframe on wgpu (crates.io eframe 0.37.0 since
  0.6.103, T-292; 0.36.2 first carried the PR #8398 Wayland occluded-CPU fix; blik vendored
  it until T-017, D-212). blik-core stays toolkit-agnostic (R-1) so a future
  TUI/softbuffer front-end can reuse it.
- The reusable decode crates (image, fast_image_resize, kamadak-exif, libheif-rs, resvg,
  thumbhash, notify, sqlx) were chosen on their own merit, not copied from any other
  project.
- Spike code is throwaway reference. Lift patterns and numbers into DESIGN + journal 0000;
  never copy a spike file into app code as v0.1.
- Four doors that new code goes through since the security read (DESIGN 52; tests/one_door.rs fails
  on a way around): a file is opened by `os.rs`, what goes to libmpv or ffmpeg is a `Playable`,
  `println!` is blik's own and prints one plain line (`print_text!` for several), a wait of a
  float comes from `units::wait`. A decoder asks `check_need` before it starts.

## Self-test (answer before working)
1. Is blik allowed to do brightness/contrast in v0? (Answer: no - D-003, structural only;
   maybe later.)
2. Where does a per-tool competitive finding get recorded, and where does the resulting
   verdict go? (Answer: finding -> RESEARCH_<tool>.md, a LIVING inventory with a `Last
   verified:` header (unfrozen 2026-08-29); verdict -> DESIGN feature catalog. A code change
   that flips a `blik:` status line in a RESEARCH file updates it in the same commit.)
3. Which GUI toolkit does blik use? (Answer: egui/eframe on wgpu - crates.io eframe 0.37.0
   (T-292); 0.36.2 first carried the PR #8398 Wayland occluded-CPU fix (vendored until
   T-017) - decided by spike S1 (D-005). blik-core
   stays toolkit-agnostic so a TUI/softbuffer front-end can follow; the app paints one
   full-rect canvas via the fork's `ui()`. S6 proved `egui::Panel::left(..).show(ui, ..)` +
   `CentralPanel` work inside that root `Ui` - there is no `SidePanel` in egui 0.36 - which
   is how v0.5 added the tree panel: `crates/blik/src/tree.rs` paints the panel,
   `App::content` in app/picture_view.rs paints the viewer / grid into the `CentralPanel`; where
   what lies: DESIGN section 4 and `just code-map`.)
4. Can you run a 50k-image scan benchmark yourself and paste the numbers? (Answer: not on
   the owner's REAL folders - write the code + exact command, the owner runs it and reports.
   Bounded, self-exiting checks on a sandbox - unit tests, `--selftest*` on generated
   images, a fullscreen GUI capture driven by swaymsg + wtype + grim - you run yourself.)
5. What does blik store per image on disk for tags/ratings? (Answer: nothing by default;
   opt-in CENTRAL SQLite only. No per-file sidecars - D-002.)
6. The owner must run a package test before a tag. Where does that request go, and what
   happens to it afterwards? (Answer: an `H-n` item in TODO_human.md with the exact
   commands and what to report back; when the owner confirms, the agent tags and DELETES
   the item in the commit that records the result - TODO_human is a queue, not a log.)
