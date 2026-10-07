# 0083 - Contact sheet themes: light, dark, print, custom colours (T-047)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-099 (supersedes D-097's fixed light grey)
- **Done when:** a background pixel test per preset, the custom override, the print frame,
  config parsing.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner looked at the first sheet (H-26) and said it "looks like a screenshot of windows
explorer": an almost-white 242 grey with thin dark names. Now a sheet has a theme:
- **light** (the default): background 230,230,230, names in dark grey 32;
- **dark**: background 30, names in light grey 200 - like a darkroom proof sheet, where photos
  stand out against black;
- **print**: white paper, black names, and a thin grey frame round each photo so the photos
  keep their edges on paper.

`--theme NAME` picks one; `--background R,G,B` and `--ink R,G,B` (or `#rrggbb`, as in
`[colors]`) change one colour of it. The same three keys can live in a new `[sheet]` config
table; a flag always wins over its key. A typo in the config warns and keeps the default; a
bad flag stops with the usage text.

## Concepts explained
- **Preset + override.** A theme is a small bundle of colours with a name. Overriding one
  colour keeps the rest of the bundle, so `--theme dark --ink 255,200,0` is the dark sheet with
  yellow names.

## Key files walked
- `crates/blik-core/src/sheet.rs`:
  - `Theme`, `THEMES`, `Theme::preset`;
  - `parse_rgb`;
  - `render`, which draws the print frame just outside each photo (the cell padding is at least
    4 px, so the frame never touches a neighbour).
- `crates/blik-core/src/config.rs` - `SheetConfig`, `sheet_from_toml`, `[sheet]` in the known
  tables.
- `crates/blik/src/cli.rs` - `run_sheet`: flag > config key > preset.
- `crates/blik-core/default-config.toml` - the commented `[sheet]` block.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** three presets cover the first use ("All sound good, for a start", owner).
  **Would break if:** the owner wants a header line (folder name, date) or rounded cells - a
  layout change, not a colour. **DESIGN bet:** D-099.
- **Assumed:** grey 200 names on 30 are readable at the default 16 px. **Would break if:** the
  sheet is shrunk a lot - then `--ink 255,255,255`.

## How to verify
- `make test`:
  - `sheet::tests::themes_colour_the_page_and_print_frames_each_photo` - the corner pixel of
    each preset; the print frame 1 px outside the photo, white beyond it; a custom background;
  - `sheet::tests::colours_parse_as_rgb_triples_or_hex`;
  - `config::tests::sheet_table_parses_and_warns_on_bad_values` - three warnings for a bad
    theme, a bad colour, an unknown key;
  - `tests/cli_sheet.rs` - the config theme, `--theme` over it, `--background` over the theme
    (JPEG corner pixels within 3), the two refused flags.
- Rendered here: a light, a dark and a print sheet of 8 generated photos, looked at side by
  side.
- Owner: `h27.sh` writes all four of the owner's test sheets and opens them in blik.

## Owner test (H-27, 2026-10-07) and the dark default (D-102)
`h27.sh` wrote the four test sheets (light, dark, print, light grey with red names); every
corner pixel was within 3 of its theme (CHECK ok) and the owner looked at all four: "looks good,
I like dark of course". Ruled the same day: `dark` is the default (D-102), so `THEMES` now
lists it first and `Theme::default` follows; light and print stay one flag away. The tests that
check layout set light explicitly (they look for dark name pixels on a light page). Tagged
v0.6.19.

H-28 (2026-10-07): a sheet with no flags came out dark (corner 30, CHECK ok). Tagged v0.6.20.
