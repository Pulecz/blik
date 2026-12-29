# blik - HANDOFF

Onboarding for a fresh session: what is carried in-head, plus a self-test. Do the self-test
first; if any item fails, stop and fix your understanding before touching anything.

## Next session: 0.8.6, then the release round (written 2026-12-29; delete this section when it is done)
The plan of 2026-12-28 is closed. 0.8.5 is installed and its test on the owner's screen passed. In this order:
1. **The four editors (T-632, D-524).** The owner's answer to the drawing first: H-215 in TODO_human.md. Then build.
   - Colours: `config/edit.rs` writes them already, `[colors]` is a table of single values.
   - Folders: `state_dir()/targets.toml` (set in the tree, saved at the end) is laid over config.toml at each start. The
     window shows what counts, and a folder it saves goes out of that file, else nothing changes.
   - Keys: `[keys.SET]` says key = command; `"none"` takes a default away; compare and collage fall back to the viewer's. The
     last of two spellings of one key wins. egui keeps some keys for itself (gui_lessons_learned, "egui acts on keys of its
     own").
   - Programs: the order in the file is the order in `o`, and `e` starts the first. `open_with::desktop_apps()` has the list
     to pick from. A record is a list, or a table with `command` and `copy` (true, false, "png").
   - The live test: `scripts/settings-test.py`; the page's rule: `../standard_desktop/settings-window.md`, 34 to 36.
2. **0.8.6:** the suites on testpc, the Windows test (its part `settings` has never run; that a `.toml` without a program
   brings Windows' own question is a guess), the Arch package, the install line. No suite ran on the package of 0.8.5. The
   time of the suites with `settings` in them is not measured: correct the row of the budgets.
3. **The other packages** of 0.8.6, two at a time on testpc. **4. The public copy and auditer's letter:**
   docs/public-release.md; both wait for the standard: its `scrub-history` needs the `person` row, and its next version comes
   after the owner's walk.
- Owed to the knowledge bases, each only with its evidence: a release workflow is rehearsed in a private repo (journal 0592);
  a worker wakes the window, the window does not ask for the next frame (0584); a texture's key holds size and filter (0585).
- The owner was asked three times whether `main` goes to `origin`, and did not answer: no push. Ask once more with 0.8.6.
- Scripts for all this, with their paths and the version set: `~/.cache/blik/run-0.8.6/` (commit.sh, gate.sh, chain86.sh,
  suites86both.sh, pkgs86-start.sh, win/win86.sh); not run there yet. The drawing's source: `~/.cache/blik/settings-canvas/`
  (editors.py). auditer's letter: `bench/scratch/auditer-letter-draft.md`. The suites need `bench/scratch/s22/clips`.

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
