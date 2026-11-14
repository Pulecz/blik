# RESEARCH: an icon set for the toolbar and menus (T-062)

Status: LIVING inventory (D-028; findings only - the verdict lives in DESIGN.md, D-144).
Last verified: 2026-11-14 (blik 0.6.102; egui-phosphor 0.14.0 still its latest, egui ^0.36).
Changelog: 2026-10-12 written for T-062's prep (DESIGN 13: "an icon set is a new dependency,
its own D-row, after a short survey"). 2026-11-14: egui-phosphor has no release for egui 0.37,
so blik carries its regular font (the same 488,636 bytes) and 18 code points and drops the
crate (D-322, T-292; back to the crate T-314).

The question: which icons draw blik's toolbar and menu entries, at what cost? Wanted:
- an egui 0.36 build (blik's vendored eframe, O-7);
- a licence a GPL-3.0-or-later program may ship;
- every command the toolbar shows has a fitting icon;
- crisp at any scale (HiDPI), little binary weight, nothing paid at start in `minimal` mode
  (the bench runs `minimal`, D-124).

## Candidates (crates.io, 2026-10-12)
Each crate was downloaded into a scratch folder and its font files weighed; none was built.

| candidate | version, egui | licence | icons | weight in the binary | how it draws |
|---|---|---|---|---|---|
| egui-phosphor | 0.14.0 (2026-09-10), egui ^0.36 | MIT OR Apache-2.0 (Phosphor: MIT) | 1531 per weight | one weight (regular) 489 KB; thin / light / bold / fill 449-537 KB each, each its own feature | a font added to egui's fonts; an icon is a text glyph |
| egui_material_icons | 0.8.0 (2026-08-06), egui ^0.36 | MIT (Material Symbols: Apache-2.0) | Material Symbols Rounded | outline 1.0 MB, filled 1.5 MB (`compressed` feature: include-flate) | font, as above |
| lucide-icons (+ egui-lucide 0.1.0) | 1.55.0 (2026-10-10); egui-lucide egui ^0.36, 332 downloads | MIT AND ISC | Lucide | lucide.ttf 917 KB | font, or egui-lucide's SVGs |
| egui-remixicon | 0.34.0 (2026-04-11), egui ^0.34 | MIT OR Apache-2.0 | Remix Icon | - | font; behind egui 0.36: out |
| bundled SVGs (Phosphor's or Lucide's files) | - (resvg 0.44 is already in blik for SVG viewing) | MIT / ISC (a credit line) | the ~20 the toolbar needs | about 20 KB of SVG text | rasterised by resvg per size and scale, cached as textures |
| egui's built-in emoji font | - (in egui already) | egui's (OFL / Apache) | a few symbols, no crop / flip / tree / collage | 0 | text glyph |

## Coverage (egui-phosphor, checked by constant name)
Every icon blik's commands need is there: FOLDER_OPEN, CARET_LEFT / RIGHT, SKIP_BACK /
FORWARD, MAGNIFYING_GLASS_PLUS / MINUS, ARROWS_OUT / IN, ARROW_CLOCKWISE /
COUNTER_CLOCKWISE, FLIP_HORIZONTAL / VERTICAL, CROP, TRASH, COPY, ARROW_U_UP_LEFT / RIGHT
(undo / redo), GRID_FOUR, TREE_STRUCTURE, COLUMNS (compare), SQUARES_FOUR (collage), PLAY /
PAUSE, INFO, QUESTION, BOOKMARK_SIMPLE / CHECK_SQUARE (marks), FOLDER_SIMPLE_PLUS,
ARROW_SQUARE_OUT (open with), STAR, LINK, GEAR, LIST, X, SIDEBAR, IMAGE.

## Findings
- A font is the egui-native way: an icon is a glyph, so "icon + label + key" in a menu is
  one text line, it scales with the UI like text, and egui caches the glyphs. The SVG route
  needs a texture per icon per scale and its own cache; no new crate, but more code to own.
- Weight: Phosphor's one weight is the lightest font (489 KB, 1.4 % of the 35.5 MB packaged
  binary); Material and Lucide cost about twice that.
- Start cost: a font only costs when it is added to egui's fonts. Added only when a bar
  is shown (not in `minimal`), the bench and every `minimal` start pay nothing; the bytes
  sit in the binary unread.
- Maintenance: egui-phosphor follows egui releases (0.36 support within weeks, 106 k recent
  downloads); egui-lucide is new (332 downloads); egui-remixicon lags (egui 0.34).
- The emoji font lacks crop, flip, tree and collage glyphs: not enough for a toolbar.
