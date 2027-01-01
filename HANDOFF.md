# blik - HANDOFF

Onboarding for a fresh session: what is carried in-head, plus a self-test. Do the self-test
first; if any item fails, stop and fix your understanding before touching anything.

## What is left of the release round (written 2027-01-01; delete this section when it is done)
**0.8.11 is the first public release, and it goes out before auditer's stamp** (D-534; T-644, journal 0603). The owner chose so
after four looks in a row had each found something small in the repairs of the one before. Where it was tried: docs/HISTORY.md.
1. **The release day:** docs/public-release.md, "The release"; the commands with their addresses in
   `bench/local/release-day.md`. The tag `v0.8.11` is in the copy alone, signed by the owner. A fault in it is repaired in a
   new version, never by a new tag of the same name. publish.sh lets `main` out with `RELEASE_DAY=yes`, for the README names
   the packages.
2. **Once the repairs are public,** the lessons of T-642 to T-644 go into the collection of security lessons, each as how safe
   code looks: what may be skipped is matched by the whole name, and in doubt nothing is skipped; a table of a program's options
   is held against the program itself; before a file is deleted it is still the one that was copied; a shell with more rights
   writes only where nobody else can; an option and its value are one thing, in one word or in two.
3. **auditer reads 0.8.11** on the owner's go in its chat. What it finds goes into the next version; the next tag makes GitHub
   build every package again (half an hour to an hour, nothing of it here). Its question to the owner whether a LOW in blik's
   own code may wait for the next version is open.
4. **Its stamp** counts for one commit. After that commit only `.auditer-stamp` and `.release-check` may change, so what
   SECURITY.md says at its top about the stamp has to be true before it.
- **How an update of the copy goes out:** `just public-copy`, read what is new in the copy, the read-through row in
  `.release-check` here, `just public-copy`, `release-check` (nothing but the stamp), then in the copy
  `git push origin main && git push github main`, then `after-push.sh look`. publish.sh does all but the reading.
- `origin` is the private repo of this one, not the public one. The owner was asked three times whether `main` goes there, and
  did not answer: no push. The plans of 2026-12-30 and 2026-12-31 leave it out by name, and the owner approved them.
- Scripts with their paths and the version set: `~/.cache/blik/run-0.8.11/` (commit.sh, publish.sh, chain811.sh,
  suites811both.sh, boxgate.sh; Windows: `win/`). GitHub: `~/.cache/blik/github-trial/rehearse.sh push` takes the code alone,
  and docs/names.md, which a test reads. The drawing's source: `~/.cache/blik/settings-canvas/` (editors.py). The suites need
  `bench/scratch/s22/clips`.

## What blik is
A fast, keyboard-driven image VIEWER + light file-operations ORGANIZER for Linux/Wayland.
Views, riffles, culls. NOT a raster editor, NOT a DAM. Full scope: DESIGN.md sections 1-2.

## Where status and work live (since 2026-10-06, journal 0033)
- Current status: CLAUDE.md "Status" paragraph. Release history: ROADMAP.md milestones and
  the journal (docs/journal/, JOURNAL.md index). The long status log this section used to
  carry was deleted then - every line of it is in a journal entry.
- One line again since 2026-12-27 (D-508): the branch `next` went into `main`, and 0.7.0 does not go out by itself. The
  public one is 0.8: 0.8.5 has all that goes into it (D-515 to D-518), the settings window last;
  left are the copy, auditer and the owner's push (docs/public-release.md). The ids T-596 to T-599, D-493 to D-495 and
  journals 0568, 0569 are 0.7.0's.
- What the friend's branch `macos` brought (merged 2026-12-29, D-515) is DESIGN 61; its audit, at
  the end of this file, leaves it entry by entry with T-621 to T-626.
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
