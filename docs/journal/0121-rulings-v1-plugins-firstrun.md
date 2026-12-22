# 0121 - Rulings: v1.0 is the end, plugins, the first-run config, privacy, the order

- **Date:** 2026-10-11
- **Commits:** this commit (docs only)
- **Tier:** decide session (no code)
- **Decisions:** D-126, D-127, D-128, D-130, D-131; D-124, D-125 amended; the gates of
  D-024, D-111, D-113, D-119 superseded. The licence (D-129) is journal 0120.
- **Done when:** every ruling is a ledger row with the owner's words, DESIGN 13 and 14,
  ROADMAP, TASKS and TODO_human agree with them, `docs-check` is green.

> Plain English for an owner who does not read Rust fluently.

## What + why
You answered H-49 and a round of questions on 2026-10-11. In short:
- **The first-run config (D-126).** blik follows ds. The first GUI start with no config file
  opens the picture at full speed and shows the chrome choice as an overlay over it. The
  answer writes `config.toml` once: the full commented template, with `[ui] chrome` set to
  your choice. CLI subcommands never write a config. `blik init` stays.
- **The fourth chrome mode** is `full` (D-124).
- **v1.0 (D-127).** "blik 1.0.0 only when we run out of ideas", with plugins that turn on
  and off, and a PKGBUILD that builds minimal, all or in between. blik goes public only at
  1.0, with "proper presentation and convincing benchmark numbers". The old gates (O-7, R-7,
  compare, the audit, the full bench) stay wanted work, no longer gates.
- **Plugins (D-128, DESIGN 14).** A plugin is a cargo feature. One that acts on its own
  (opens a socket, makes network calls, lists new file kinds) also gets an off-switch in
  `[plugins]`. One PKGBUILD with a `_preset` line at the top.
- **Privacy (D-130).** Before the public push the history is rewritten. Your photos in the
  tracked proof screenshots, home paths, host names and LAN addresses go, and so do the
  names the media library organizer and exarch (not public yet). unda, music_player, ds,
  gui_lessons_learned, the standards and bench_kit may appear.
- **The order (D-131).** T-061's offline analysis, then IPC for the media library organizer
  (the socket, then the HTTP source), then the collage and slideshow, then a video spike.
  After that you pick from: chrome modes, compare, plugins and presets, new measurements,
  the public picture set, a Windows try-build. The public 1.0 prep comes last. Slow machines
  run Linux and exarch prepares them.

## Concepts explained
- **Why blik had an init-only rule.** It came from the packaging standard's
  xdg-config-defaults: a program must run without a config, and a config appears only
  through an explicit `init`. Its three reasons: `package()` runs under makepkg, so a write
  to `$HOME` lands in the build user's home; a read-only or missing `$HOME` makes a
  first-start write throw; a package cannot reach every user's home. The first and third are
  about `package()`, not about the program's own first start. The second only matters if a
  failed write stops the start, and D-126 says it never does. ds has written its config on
  first start for months, and that standard's own table describes ds wrongly ("never;
  explicit seed only"). blik sends the standard a handoff asking it to adopt ds's rule.
- **Why not a `ui.toml` in the state dir** (H-49's option a). It would hold only the
  first-run answer, and `[ui] chrome` in config.toml would override it: one setting in two
  files, the hidden layer the same standard forbids in its section 3. Writing config.toml
  keeps one visible file.
- **The one cost of writing a config.** A user who never edits the written file still gets a
  `config.toml.new` beside it after a release that changes the template (blik's upgrade
  notice). ds lives with this.
- **Cargo features as plugins.** A feature decides at build time whether some code is
  compiled in at all; blik already has six (turbo, avif-out, heif, libwebp, png-squeeze,
  jxl). The runtime switch only turns off something that is compiled in. Neither needs a
  plugin loader, so D-016's WASM plan stays post-v1.

## Key files walked
- `DESIGN.md` - the ledger (D-126..D-131; D-024, D-111, D-113, D-119, D-124, D-125
  annotated), section 13 (the overlay, D-126; the storage question superseded), NEW section
  14 (plugins and presets), section 12's tier 2 pointer.
- `ROADMAP.md` - the v1.0 definition amended, a NEW "### Next" list.
- `TASKS.md` - NEW sections "Next, in order" (T-063, T-064, T-065, T-070) and "Before 1.0,
  unordered" (T-062 and T-051 moved there; T-066, T-067, T-068, T-071, T-069 new); the old
  v1.0 gate section renamed.
- `TODO_human.md` - H-49 deleted (ruled); H-4: through exarch.
- `spikes/README.md` - S17 (video preview), S18 (Windows try-build), not started.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** writing a config on the first GUI start is safe when the write is create_new
  and a failure only warns. **Would break if:** blik runs as a service with a read-only home
  and the overlay returns on every start; then the overlay needs a "do not ask again" that
  survives without a file. **DESIGN bet:** D-126.
- **Assumed:** "out of ideas" leaves room for many 0.x releases without users being misled.
  **Would break if:** someone else packages blik before 1.0; it stays private until then
  (D-127, D-130).
- **Assumed:** a history rewrite before the first push is cheap enough. **Would break if:**
  the journals' commit citations cannot be mapped; T-069 builds the old -> new hash map
  first. **DESIGN bet:** D-130.
- **Risk:** the collage (T-065) and compare (T-051) both draw N pictures at once; built
  apart, they would duplicate the cell renderer. T-065's DESIGN section starts from
  compare's needs.

## How to verify
`just docs-check` passes; DESIGN shows D-126 to D-131 and TASKS the new rows they name. each
new row and its users.
