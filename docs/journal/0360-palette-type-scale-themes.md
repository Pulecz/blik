# 0360 - The palette and type scale named, then themes (T-309, T-310), 0.6.108

- **Date:** 2026-11-15
- **Commits:** (this) T-309 part 1
- **Tier:** 2 (each row's done-when ruled at the plan's start, D-324)
- **Decisions:** D-324 (T-309 named first, pixel-equal, then collapsed in a commit of its own;
  T-310's `[colors]` over a theme); D-150 (the plates); D-270 (the M rows after the S rows)
- **Done when:** each row's TASKS line as amended by D-324

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-272's audit (DESIGN 35.1 F8) counted 8 font sizes, 4 plate alphas, 10 greys and 7 RGB
colours typed at the place each was drawn, so a theme or a size change meant hunting through
seven files. This entry grows by one part per commit.

## T-309 part 1, every colour and size named (no pixel moved)
- A new module, `crates/blik/src/style.rs`, holds blik's look: the type scale (11, 12, 13,
  14, 15, 16 and 18 points, each named for what it is used for), the plates' four alphas
  (235, 220, 200, 170), the 4 px spacing step with today's 8 px padding and 10 px margin, and
  every colour that belongs to no theme: the checkerboard, the histogram's three channels,
  the first-run question's window sketches, the tree's row states, a waiting or failed cell.
- The palette (`[colors]`, blik-core) grows four roles: `text` (the words on every plate and
  panel), `dim_text` (a line in the middle of the canvas), `ok` (the SLIDESHOW badge) and
  `armed` (CULL ARMED). Each is a `[colors]` key now, with today's value as its default. One
  table, `COLOR_KEYS`, lists the keys; the config's key check and the reader both use it, so
  a role cannot be readable and unknown at once. T-310's theme files will name the same keys.
- Every paint site reads style.rs or the palette. A unit test reads each source file of the
  front-end and fails on a `Color32::from_...`, a `FontId::...` or a `.size(...)` whose first
  argument is a number anywhere but style.rs; a second test feeds the scan lines it must and
  must not flag, so a scan that sees nothing cannot pass by accident.
- `scripts/shots-diff.py` (new) compares two ui-shots sets shot by shot: the changed pixels
  and their box, or `same`. `--noise` names a second "before" set from the same binary: a shot
  that differs between the two is a playing video or a clock, said and left out. ui-shots
  takes `OUT=DIR` to write a set where the diff can find it.

Measured: two "before" sets from the 0.6.107 package agree on 45 of 53 shots; the rest are
the playing videos (video, tiles), one changing row in info-full and three video shots that
T-318's core never drew. The "after" set from this commit's release build (the package's
features): 42 same; the tree shot changed only because the release build had made the repo's
`target/` folder, one more row in the tree (retaken with the folder there: tree and clip
screens same at both sizes); info-full differs only in its file-time row (the shots' pictures
are copied fresh each run). Nothing in a still shot moved.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`const` colours:** `Color32::from_gray(140)` can be a `const` because egui marks those
  constructors `const fn`, so the compiler works the value out once at build time; style.rs's
  `TREE_FAINT` costs nothing at draw time.
- **`#[cfg(feature = "wasm")]` on a constant:** the histogram's colours exist only in a build
  with plugins; in the minimal build an unused constant would be a warning, so it is left out
  of that build altogether.

## Key files walked
- `crates/blik/src/style.rs`: the scale, the alphas, the fixed colours, `plate`, the tests
  `no_typed_style_outside_this_module` and `the_scan_sees_a_typed_number`.
- `crates/blik-core/src/config.rs`: `Palette`'s new roles, `COLOR_KEYS`, `Palette::role_mut`,
  the test `every_color_key_names_its_own_role`.
- `scripts/shots-diff.py`; `scripts/ui-shots.py` (`OUT=`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a colour typed as a variable (`Color32::from_rgb(r, g, b)` from data) is not a
  style colour, so the scan lets it pass. **Would break if:** a site builds a fixed colour
  from local variables to dodge the scan; review catches it, the scan does not.
- **Assumed:** the tree's eight greys and the sketches' four are not theme roles: a theme
  sets the plates, text and canvas, and these keep their contrast against the panel colours
  they sit on. **Would break if:** the high-contrast theme (T-310) needs the tree's rows
  brighter; then they become roles in T-310.
- **Assumed:** ui-shots' stills are pixel-stable on one machine (two runs agree on 45 of 45
  stills but info-full's file-time row). **Would break if:** a font's hinting or the
  compositor's scale changed between runs; the diff would then show changes in every shot.

## How to verify
- `cargo test -p blik style::`; `cargo test -p blik-core --lib every_color_key`
- `OUT=/tmp/x/before BLIK=<0.6.107> python -I scripts/ui-shots.py`, the same with this build
  into `/tmp/x/after`, then `python -I scripts/shots-diff.py /tmp/x/before /tmp/x/after
  --noise /tmp/x/before2`
