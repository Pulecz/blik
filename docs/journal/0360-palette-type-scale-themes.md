# 0360 - The palette and type scale named, then themes (T-309, T-310), 0.6.108

- **Date:** 2026-11-15
- **Commits:** fa2a4e7 T-309 part 1; d6a2176 T-309 part 2; (this) T-310
- **Tier:** 2 (each row's done-when ruled at the plan's start, D-324)
- **Decisions:** D-324 (T-309 named first, pixel-equal, then collapsed in a commit of its
  own; T-310's `[colors]` over a theme); D-150 (the plates); D-270 (the M rows after the S
  rows)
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
  (235, 220, 200, 170), the 4 px spacing step with today's 8 px padding and 10 px margin,
  and every colour that belongs to no theme: the checkerboard, the histogram's three
  channels, the first-run question's window sketches, the tree's row states, a waiting or
  failed cell.
- The palette (`[colors]`, blik-core) grows four roles: `text` (the words on every plate and
  panel), `dim_text` (a line in the middle of the canvas), `ok` (the SLIDESHOW badge) and
  `armed` (CULL ARMED). Each is a `[colors]` key now, with today's value as its default. One
  table, `COLOR_KEYS`, lists the keys; the config's key check and the reader both use it, so
  a role cannot be readable and unknown at once. T-310's theme files will name the same
  keys.
- Every paint site reads style.rs or the palette. A unit test reads each source file of the
  front-end and fails on a `Color32::from_...`, a `FontId::...` or a `.size(...)` whose
  first argument is a number anywhere but style.rs; a second test feeds the scan lines it
  must and must not flag, so a scan that sees nothing cannot pass by accident.
- `scripts/shots-diff.py` (new) compares two ui-shots sets shot by shot: the changed pixels
  and their box, or `same`. `--noise` names a second "before" set from the same binary: a
  shot that differs between the two is a playing video or a clock, said and left out.
  ui-shots takes `OUT=DIR` to write a set where the diff can find it.

Measured: two "before" sets from the 0.6.107 package agree on 45 of 53 shots; the rest are
the playing videos (video, tiles), one changing row in info-full and three video shots that
T-318's core never drew. The "after" set from this commit's release build (the package's
features): 42 same; the tree shot changed only because the release build had made the repo's
`target/` folder, one more row in the tree (retaken with the folder there: tree and clip
screens same at both sizes); info-full differs only in its file-time row (the shots'
pictures are copied fresh each run). Nothing in a still shot moved.

## T-309 part 2, three sizes and one plate alpha
- The type scale is three sizes: small 11 (the tree's counts and targets line, a swatch's
  share), body 13 (plates, the panel, the tree's rows, the badges, the compare strips, a
  collage cell's line, the crop's size, a drag's label, a clip screen's label) and large 18
  (a centred message, the IPC text panels, the toolbar's icons). The 12 went to 11, the 14
  and the 15 to 13 (DESIGN 35.2).
- Every plate is at alpha 235: the compare strips' black plate was 200, the IPC text panels'
  170, a drag's blue label 220. Their colours stay.
- Left as it was: the comic book's mark on its cover, 16 in the viewer (and 10 to 15 in the
  grid, by cell), an icon's size rather than the type scale's; the text shadows under the
  badges (black at 200), which are no plates.
- `scripts/shots-diff.py --html DIR` writes the side-by-side page: each changed shot before
  beside after, cut to its changed box and whole.

Measured: part 1's set against this commit's (ui-shots, both sizes): 40 same; changed as
meant: cull-plate (CULL ARMED 14 -> 13), tree (the targets line 12 -> 11), compare (the
strips 14 -> 13 on a darker plate), clip screens (the labels 15 -> 13; the clips under them
stop on another frame each run, so the rest of that shot moves too); info-full only in its
file-time row; video-info only under its panel, where the video plays. Read side by side at
both sizes in `~/tmp/blik_test/t309-collapse/index.html`: every changed line still reads. No
shot shows the IPC text panels, a drag's label or the crop's size, so those three changes
are unchecked by eye: the IPC panel goes from a see-through black to nearly opaque.

## T-310, themes as whole palettes
- `[ui] theme = "NAME"` picks a palette. Three come inside the binary: `dark` (today's
  colours, the default), `black` (the canvas, grid, panel and plates black, for OLED
  screens, where a black pixel is off) and `high-contrast` (white text, cyan cursor, yellow
  marks on black). A user's own theme is `<config dir>/themes/NAME.toml`, the config file's
  folder; a file named like a shipped theme comes first, so `dark.toml` there changes the
  default.
- A theme names every role of the palette and nothing else. A missing role, an unknown key
  or a value that is not `"#rrggbb"` refuses the whole theme with the key and its line
  ("theme mine (...) line 12: unknown key glow"); blik warns and keeps the shipped dark
  theme, as every other config mistake keeps its default. A theme's name is lower-case
  letters, digits, `-` and `_`, so `theme = "../x"` cannot reach a file outside the themes
  folder.
- `[colors]` keys set single roles over the theme (D-324): `theme = "black"` with `accent =
  "#ff00ff"` is black with a magenta cursor.
- The palette grew one more role, `faint_text` (the tree's header and counts while it is not
  focused, egui's plain labels): high-contrast needs it white.
- egui's own widgets (menus, dialogs, the help, the panels) take the panel colour, and their
  plain labels the faint text, so black's and high-contrast's menus are black too. egui
  keeps its own button text, hover and selection colours: they read on any of the three.
- `--verbose` says `blik: theme black (shipped)` or `blik: theme mine (<path>), [colors]
  over it: accent`.
- ui-shots takes `THEME=NAME` and refuses a shot whose blik did not report that theme.

Measured: the dark theme against T-309's set: 39 shots same; help, first-run question and
the open dialog changed by at most 5 grey levels (egui's own 27 grey -> the panel's 1c1c20),
the rest are the playing videos and info-full's file-time row. Black and high-contrast
against dark: 46 to 47 shots changed, side by side in
`~/tmp/blik_test/t310-theme-black/index.html` and
`~/tmp/blik_test/t310-theme-high-contrast/index.html`; read at both sizes: grid, tree, help,
info-full, cull plate, compare. The help's dimmed config ids (egui's weak text, 0.6 of the
faint text) were 5.8:1 on high-contrast's black with faint_text at e0e0e0; faint_text went
to white (7.4:1, in the test). The tree's fixed colours are not roles, so high-contrast
leaves four of them under 7:1 (T-320, the owner's ruling).

The owner's test on the 0.6.108 package (H-151, h151 run-2, CHECK ok; /usr/bin/blik's sha256
the package's): dark with `[colors] accent` gave a magenta cursor ring; black's grid and
help box pure black; high-contrast's cyan ring and white words on black; answers y. The
headless suites on testpc: all green in 388 s.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`const` colours:** `Color32::from_gray(140)` can be a `const` because egui marks those
  constructors `const fn`, so the compiler works the value out once at build time;
  style.rs's `TREE_ROW` costs nothing at draw time.
- **`include_str!` for the shipped themes:** the three theme files are pasted into the
  binary at build time, so they are always there, the same text a user copies to start their
  own; the test parses each one, so a shipped theme cannot miss a role.
- **Contrast ratio (WCAG):** each colour's relative luminance L, then (L1 + 0.05) / (L2 +
  0.05); 7:1 is the bar for text in high contrast. The test measures each ink against the
  plate laid over a white picture, the lightest a plate gets.
- **`#[cfg(feature = "wasm")]` on a constant:** the histogram's colours exist only in a
  build with plugins; in the minimal build an unused constant would be a warning, so it is
  left out of that build altogether.

## GUI KB feedback
- egui's weak text is the faint text times `weak_text_alpha` (0.6 in 0.37), so a
  high-contrast theme reaches 7:1 for its dimmed labels only with the faint text's base at
  white: measure the weak colour, not the role it is made from.
- A pixel-equal check needs two "before" sets from the same binary: the shots that differ
  between them (a playing video, a clock row, a stopped frame) are noise, said and left
  out; without that the diff shows changes the commit never made.

## Key files walked
- `crates/blik/src/style.rs`: the scale, the alphas, the fixed colours, `plate`, the tests
  `no_typed_style_outside_this_module` and `the_scan_sees_a_typed_number`.
- `crates/blik-core/src/config.rs`: `Palette`'s new roles, `COLOR_KEYS`,
  `Palette::role_mut`, the test `every_color_key_names_its_own_role`.
- `scripts/shots-diff.py` (`--noise`, `--html`); `scripts/ui-shots.py` (`OUT=`, `THEME=`).
- `crates/blik-core/themes/*.toml`; config.rs `THEMES`, `parse_theme`, `theme_from_toml`,
  `parse_in`, the tests `every_shipped_theme_is_complete_and_dark_is_the_default`,
  `high_contrast_inks_reach_seven_to_one_on_their_plates`,
  `a_broken_theme_is_refused_with_its_line`, `colors_set_single_roles_over_the_theme`,
  `a_user_theme_comes_first_and_a_missing_one_warns`.
- `crates/blik/src/style.rs` `apply_visuals`; main.rs `App::new` (the theme line).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a colour typed as a variable (`Color32::from_rgb(r, g, b)` from data) is not
  a style colour, so the scan lets it pass. **Would break if:** a site builds a fixed colour
  from local variables to dodge the scan; review catches it, the scan does not.
- **Assumed:** the tree's eight greys and the sketches' four are not theme roles: a theme
  sets the plates, text and canvas, and these keep their contrast against the panel colours
  they sit on. **Would break if:** the high-contrast theme (T-310) needs the tree's rows
  brighter; then they become roles in T-310.
- **Assumed:** the IPC text panels read better nearly opaque (235) than see-through (170).
  **Would break if:** the media library organizer's `osd-overlay` panels cover the picture
  it wants seen under them; the alpha is one constant, `PLATE_ALPHA`, shared with every
  plate.
- **Assumed:** a refused or missing theme keeps dark with a warning, as every config mistake
  keeps its default. **Would break if:** the owner wants a broken theme to stop blik; the
  warning prints at start in the terminal only.
- **Assumed:** egui's button text (215), hover (245) and selection stay egui's in every
  theme. **Would break if:** a future light or coloured theme needs them; they are not roles
  yet.
- **Assumed:** ui-shots' stills are pixel-stable on one machine (two runs agree on 45 of 45
  stills but info-full's file-time row). **Would break if:** a font's hinting or the
  compositor's scale changed between runs; the diff would then show changes in every shot.

## How to verify
- `cargo test -p blik style::`; `cargo test -p blik-core --lib every_color_key`; `cargo test
  -p blik-core --lib theme`
- `THEME=high-contrast OUT=/tmp/x/hc python -I scripts/ui-shots.py help tree`
- `OUT=/tmp/x/before BLIK=<0.6.107> python -I scripts/ui-shots.py`, the same with this build
  into `/tmp/x/after`, then `python -I scripts/shots-diff.py /tmp/x/before /tmp/x/after
  --noise /tmp/x/before2`
