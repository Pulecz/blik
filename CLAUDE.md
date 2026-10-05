# CLAUDE.md - blik

Standard: llm_vibecoding_standard v1.3.0

Machine-readable rules digest for any agent working on blik. Read this first, then
HANDOFF.md (onboarding + self-test), then DESIGN.md (the source of truth).

## What blik is (one line)
A fast, keyboard-driven image VIEWER + light file-operations ORGANIZER for Linux/Wayland.
It views, riffles, and culls. It is NOT a raster editor (that stays GIMP/Krita) and NOT a
photo-management DAM. Full scope in DESIGN.md.

## Read order for a new session
1. CLAUDE.md (this file) - rules + commands.
2. HANDOFF.md - current status, what is carried in-head and not in the repo, a self-test.
3. DESIGN.md - single source of truth: principles, decisions, feature catalog, risks,
research pipeline. Then the relevant docs/journal/NNNN-*.md for the area you touch.

## Project status
Shipping: v0.5.1 (2026-09-01; recursive open + [colors]), packaged, tested and tagged by the
owner's procedure. App code lives in crates/blik-core (toolkit-agnostic library) +
crates/blik (the egui/eframe front-end); see HANDOFF.md for what each release built. The
SPIKE GATE below still applies to every NEW risky feature - it is not a phase that ended
(the folder-tree spike S6 passed 2026-08-28 and gates the v0.5 tree build; the edit
write-back spike S8 PASSED 2026-09-16, the v0.6 rotate/flip slice was BUILT on it the same
day and its fullscreen GUI proof passed 2026-09-22; the owner then superseded the
unaligned-JPEG REFUSE policy with warn-then-re-encode-on-confirm and the satty unbound-key
status feedback was built (journal 0030); the crop slice was BUILT 2026-10-01 on spike S9
(alt+c, lossless MCU-snap, journals 0031/0032) - the v0.6.0 package test + tag wait on the
owner). BENCHMARKS.md measured 0.4.1 on 2026-08-29 and again on 2026-09-01 against eleven
viewers (9th of twelve to open, heaviest RSS, fast group on next-image): v0.4.2 PERF CORE
shipped the same day (O-14 memory budget + O-8 decode-to-fit + O-13 stamps + a `bench.py
--quick` preset; RSS 469 -> 253, next 42 -> 32; tagged on the quick numbers, full bench
skipped by owner ruling; wgpu micro-tuning stays v0.8). v0.5 FOLDER TREE code landed the
same day (journals 0025 / 0026: panel, runtime targets, new folder, drag-and-drop, recent
dirs, natural sort default, companion files) - GUI proof + `--quick` + the v0.5.0 tag wait
on the owner. Then v0.6 structural edit (spike first), v0.9 compare + color + JXL + RAW
preview; `make bench` re-measures at a later release. Every display-taking bench run needs
the owner's explicit go for THAT run - never start one as a plan's last step.

## Build / run commands
- `make` or `make help` - list targets (NEVER builds or runs on its own).
- `make cargo-check` / `make test` / `make fmt` - cargo over the workspace.
- `make check` - docs consistency per llm_vibecoding_standard (standard.mk +
  scripts/check-standard.sh); passes before every commit.
- `make ascii-check` - fail if any non-ASCII byte is in tracked *.rs / *.md / *.toml. Each
spike is its own crate under spikes/<name>/ with its own RUN.md (exact commands) and
RESULTS.md.

## Hard rules (each will be earned by a shipped bug; seeded from ds/a media library organizer/unda methodology)
- SPIKE GATE: prototype risky features in spikes/ (throwaway), measure, record a PASS/FAIL
  verdict in the spike's RESULTS.md, fold numbers into DESIGN.md + docs/journal/0000. Spike
  code is NEVER promoted into app code - lift the patterns, rewrite fresh.
- EXECUTION MODEL: heavy / long-running / interactive runs on the owner's REAL image folders
  are the OWNER's, not the agent's. The agent writes the code + exact copy-paste commands
  (RUN.md / Makefile); the owner runs them and reports numbers; the agent folds results into
  DESIGN/RESULTS and commits. The agent may self-run only tiny read-only smoke checks. The
  agent NEVER changes file permissions (chmod/chown) on anything - the owner's files or the
  harness's copies; sandboxes are disposable copies with an integrity check
  (bench/README.md), not permission games (earned 2026-09-01: 0444/0555 bench copies broke
  the owner's own `--calibrate`).
- JOURNAL: every feature / work-chunk / decide-session gets docs/journal/NNNN-slug.md (copy
  TEMPLATE.md), committed WITH the code it describes. Plain-English teaching for an owner
  who does not read Rust fluently, plus an assumptions + risks ledger ("Assumed X. Would
  break if Y. DESIGN bet Z."). Cite commit + DESIGN section; never restate the diff. Add a
  row to JOURNAL.md. Small fixes and pure research-inventory tasks get no entry.
- DOC-SYNC: a change updates every tracked *.md it touches, in the SAME commit. A decision
  that contradicts an older doc amends that doc (mark old text superseded, point to the new
  place) - never leave drift. RESEARCH_*.md are LIVING inventories (rule changed 2026-08-29;
  they were frozen before): edit them any time facts change, keep the header's `Last
  verified:` date and `Changelog:` line current, and a code change that flips a `blik:
  HAVE/PARTIAL/MISSING` line updates that file in the same commit. Verdicts still live ONLY
  in DESIGN.md; a RESEARCH file proposes, DESIGN decides.
- ASCII ONLY in code and output: U+002D hyphen-minus only, no en/em dashes, no smart quotes,
  no unicode bullets or arrows (use `->`). Grep-verified via `make ascii-check` before
  commit. Only exemption: strings that ARE test data.
- NO invented abbreviations in identifiers or docs; spell names out.
- Prefer reusing proven crates over new code; minimize and pin dependencies.
- MEASURE RELEASE: judge performance only on `--release` builds - an egui/wgpu debug build
  is ~5x slower per frame. Set dev deps to opt-level 2 (`[profile.dev.package."*"]
  opt-level = 2`) for a usable `cargo run`, but never conclude a toolkit is slow from a
  debug build. (Earned from music_player docs/EGUI_CPU.md; see DESIGN D-009.)

## Git / commits (a media library organizer/unda variant)
- Commit each self-contained change unasked. Conventional Commits: feat / fix / docs /
  refactor / perf / test / chore, plus `spike:` for prototype work.
- Commit body carries a `Reasoning:` section: what was wrong / why this change, evidence,
  alternatives ruled out.
- One logical change per commit. `git add` explicit paths, never `-A`. Push only when asked.
- Tag vX.Y.Z at known-good states, only when the owner confirms - AFTER the package
  procedure: the `chore(release)` bump (Cargo.toml + Cargo.lock + dist/PKGBUILD) by the
  agent -> `make build` / makepkg by the OWNER ONLY (the agent never runs makepkg: two
  makepkg runs in one dist/ clobbered each other on 2026-09-01) -> the owner installs and
  tests the package -> tag. Never tag on `cargo run` alone (earned 2026-09-01: v0.4.2 was
  tagged before its package existed).
- End commit messages with the Co-Authored-By trailer for the model that produced them.

## Naming
The tool, workspace, and primary binary are all `blik` (Czech "flash of light"; free on
crates.io and the Arch repos as of 2026-08-26). The core library crate is `blik-core`. See
DESIGN.md "Naming" for the rejected alternatives and why.
