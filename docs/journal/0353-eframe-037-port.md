# 0353 - eframe 0.37 ported on a branch, held by egui-phosphor (T-292)

- **Date:** 2026-11-14
- **Commits:** branch `t292-egui037` (from 80c3617, 0.6.102; local, not pushed): the port;
  (this) on main: the journal, T-292's status
- **Tier:** 2 (a toolkit bump; it would ship as a release)
- **Decisions:** D-212 (crates.io eframe, re-measured idle and occluded at each bump), D-144
  (Phosphor icons through egui-phosphor), D-215 (a hidden vulkan blik answers no socket
  line)
- **Done when:** (T-292) blik builds on eframe 0.37 with the package's features and the
  minimal build; `just test`, `just test-minimal`, both clippy runs and `just fmt-check`
  pass; `just idle-test` holds its 0 % idle and occluded checks; the owner rules the
  dependency block before a release

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
eframe 0.37.0 (2026-10-15) is the toolkit's next release: roomier buttons, a larger corner
radius, any system font as a fallback (file names in other scripts), and an experimental
theme system. The owner wanted it right after T-272, as a release. It is ported and
measured, but it is not released, for one reason outside blik.

**The block:** blik's toolbar icons come from egui-phosphor (D-144). Its latest release,
0.14.0, still asks for egui 0.36, and no release for 0.37 exists (crates.io, 2026-11-14).
With eframe 0.37, Cargo then builds two eguis: 0.37 for blik and 0.36 for egui-phosphor
alone.
- It builds and runs. blik takes only two things from egui-phosphor: the font file's bytes
  and 18 icon names (plain text). Neither is an egui type, so the two eguis never meet.
- The binary grows little: stripped, the port is 48.40 MB against 0.6.102's package at 47.05
  MB (+1.35 MB, 2.9 %). That number holds 0.37's own growth too. The package is built by
  makepkg with its own C flags, so the two are close but not the same build.
- The cost is elsewhere: a second copy of egui compiled in every build, and a lock file that
  breaks blik's own rule "do NOT add a separate egui dep (avoids a 2nd egui crate)"
  (crates/blik/Cargo.toml).

**What the port changed** (six files): eframe's `clipboard` is now its own feature (blik
turns it on, or the clipboard is gone); egui-file-dialog 0.15 -> 0.16 (it needs 0.37);
`Id::new` is deprecated for `Id::unique` (same hash, so saved window state is not lost); the
side panels take their name as plain text; the grid reads its scroll position through
`clamped_offset()`, since the field it read is private now.

**Measured on the port:**
- `cargo test` with the package's features: 648 tests pass (7 ignored), 16 test binaries.
- Both clippy runs (package features, minimal) have zero warnings.
- `cargo fmt --check` passes after `cargo fmt`.
- `cargo test --no-default-features`: 520 tests pass (6 ignored).
- `just idle-test`'s checks on the port's bench build: 14 of 14 PASS. glow and vulkan are
  both at 0.00 % of a thread idle and 0.00 % hidden.

The release notes' #8631 ("keep running on Wayland when frame callbacks stop") was the risk
for blik's 0 % idle while hidden (D-212). The idle checks above are the answer.

One more observation: on 0.36 a hidden blik on vulkan answers no socket line (D-215, T-163,
a written limit). On the port, idle-test's "vulkan: blik answers its socket while hidden"
passes (on 0.36 the script prints it as KNOWN). That would retire D-215's limit, but only
after the release's own suites confirm it.

**The owner's choice, before a release:**
- (a) Wait for egui-phosphor's 0.37 release.
  - For: no change to blik.
  - Against: no date. The port goes stale as main moves, and its rebase is redone each time.
- (b) Release with two eguis in the lock.
  - For: 0.37 now; +1.35 MB.
  - Against: the "one egui" rule broken. egui is built twice. A later egui-phosphor is still
    a bump to do.
- (c) Carry the font in blik.
  - What: the Phosphor regular font (MIT; 489 KB, or a subset of the 18 glyphs blik uses, a
    few KB) as a file in crates/blik, the 18 icons as constants; egui-phosphor dropped.
  - For: one egui; no wait; a subset is smaller than today.
  - Against: a font file and 18 code points kept by hand; a new icon means looking up its
    code point; the subset needs fonttools at the time it is made, not at build time.
- Recommended: (c). blik uses a small fixed set of icons, and D-144 chose Phosphor the font,
  not the crate.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Two versions of one crate:** Cargo allows it when two dependencies ask for incompatible
  versions. Each copy is compiled separately, and a value of one copy's type cannot be
  passed where the other's is expected. blik passes no egui values to egui-phosphor, so it
  compiles.
- **A git worktree and a branch:** the port was made in a second checkout of the same
  repository (`git worktree`), so main stayed on 0.36.2 for the 0.6.102 release. Its commit
  is kept on a local branch, `t292-egui037`, ready to rebase when the owner rules.

## Key files walked
- `crates/blik/Cargo.toml` (branch): eframe =0.37.0 with `clipboard`, egui-file-dialog
  =0.16.0, the comments on the second egui.
- `crates/blik/src/chrome.rs`: the 18 icons (`egui_phosphor::regular as p`), the font bytes.
- `crates/blik/src/grid.rs`, `tree.rs`, `main.rs`: the API renames.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** egui 0.37's look changes (rounder buttons and menus) are wanted, or at least
  harmless. **Would break if:** the owner dislikes them. T-272's shots of 0.6.102 are the
  "before" set for a comparison on the port.
- **Assumed:** idle-test covers the risk in #8631. **Would break if:** the owner's real
  desktop (frame callbacks while a window is on another workspace) acts other than the
  headless sway. The release's hNN.sh would carry a hidden-window check.
- **Not done:** the video suite on the port (glow 0.17 is new under the video path). It runs
  at the release (D-249: an eframe bump runs it whole, `VIDEO=1`).

## How to verify
- `git log --oneline -1 t292-egui037` shows the port's commit on top of 80c3617.
- In a checkout of that branch: `cargo test --workspace --features
  blik/heif,blik/libwebp,blik/wasm`, `cargo test --workspace --no-default-features`, `just
  idle-test`.
- `cargo tree -d -e normal -p blik` there lists egui 0.36.2 and 0.37.0.

## Outcome (2026-11-14, later the same day)
The owner ruled option (c) and confirmed 0.37 for 0.6.103 (D-322):
- the font is carried in blik first, on 0.36.2, pixel-identical (journal 0355, c64974f);
- the port's commit was applied onto main (`git cherry-pick -n 4ac7d80`), its egui-phosphor
  lines dropped;
- one more duplicate showed up: blik-core's `blik sheet` labels took `epaint_default_fonts`
  0.36, so the binary carried egui's default fonts twice, part of the branch's +1.35 MB.
  blik-core now asks for 0.37 (its Ubuntu-Light.ttf is byte-identical, sha256 80307b8d...).
- `cargo tree -d -e normal -p blik` lists no egui, epaint, eframe or skrifa twice.
- On main with the carried font: `just test` and `just test-minimal` 1169 tests pass (13
  ignored), both clippy runs zero warnings, `just fmt-check` and `just deny` pass, `just
  idle-test` 14 of 14 PASS (the vulkan hidden socket answers too).
The branch `t292-egui037` is spent once this commit is on main.
