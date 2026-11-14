# 0352 - The UI / UX audit: every view shot, a palette before themes (T-272)

- **Date:** 2026-11-14
- **Commits:** (this) scripts/ui-shots.py, DESIGN 35, TASKS T-302 .. T-312
- **Tier:** 2 (a new tool and the overhaul's design; no app code)
- **Decisions:** none new; the rows wait on the owner's rulings at their plan's start
  (D-270). Read against D-150 (plates, alerts), D-144 (icons), D-147 (F10's bar), D-233 /
  D-241 (spreads)
- **Done when:** (T-272) a findings list, each with its screenshot or measured evidence or
  marked UNVERIFIED, and a proposal in DESIGN (layout, type scale, colours and themes,
  spacing, icons, motion, discoverability) whose rows are in TASKS sized S / M / L, shown
  side by side in a local HTML page the session never opens

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner asked for a "big design improvement on all of the UI/UX" (2026-11-13). Changing
the look without first seeing all of it would fix the views someone happens to remember and
miss the rest. So the first step is a full set of screenshots, then a reading of each one
against the written house styles, then a proposal split into tasks.

`scripts/ui-shots.py` takes the screenshots. It starts a fresh blik for each of 25 views
(the four chrome modes, the first start's question, F10, `i` short and full, `?`, grid,
tree, compare, collage, filter, F2, the open dialog, a cull, a damaged file, a strip, a book
and its spread, a video with and without `i`, tiles, clip screens). Each runs in bench_kit's
private headless sway, at 1280x720 and at DP-1's 3440x1440. It uses public CC0 photos only,
plus pictures and a book the script makes, so none of the owner's photos are involved.
- Each key goes in only after the script checks that this blik's window has focus.
- Each shot waits for blik's own frame lines (the key's frame ran and the drawing stopped),
  never for a fixed time.
- The shots of 0.6.102 are in bench/scratch/ui-shots/ (gitignored; `just clean` removes
  them, the script makes them again).

The findings (DESIGN 35.1) split into three kinds:
- **Defects against rules already made:**
  - a picture that cannot open shows grey text with the decoder's raw message, where D-150
    says amber, on a plate, "cannot open";
  - a filter that hides everything says "no images in <the folder>", which blames the
    folder;
  - the `i` panel's long lines run out of it onto the picture;
  - F10's bar is wider than its menus.
- **Missing controls:**
  - the grid's thumbnails are 160 px on every screen, so on DP-1 ten pictures fill half a
    row;
  - `?` shows the config's internal names (`spread_toggle`) instead of words;
  - the folder tree cuts long names without a mark.
- **The groundwork a theme needs:** blik has no palette. Colours and font sizes are typed as
  numbers where each thing is drawn: 8 font sizes, 4 levels of see-through for plates, 10
  greys, 7 colours. A theme swaps one set of named colours for another, so it cannot exist
  before the colours have names. That is why the proposal puts the palette (T-309) before
  themes (T-310), and why the palette task by itself must change no pixel: the shots before
  and after are compared.

Two shots are not explained yet and are marked UNVERIFIED rather than guessed:
- the clip screens are black in both sizes (T-311: the screenshot's wait, or blik);
- the open dialog lists raw disks (T-312: which of egui-file-dialog's options hide them).

The proposal (DESIGN 35.2) keeps blik's base, as the GUI house style rules for a tool that
already "looks right":
- the picture first, the chrome modes, the one-line plates;
- three type sizes;
- 4 px spacing steps;
- one plate see-through level;
- no animations;
- themes as complete palettes in a file, the way PIC ships its themes, but without PIC's 16
  layered CSS priorities, which its own notes show fighting each other.

egui 0.37's new `StyleProvider` was weighed as the theme mechanism and not taken. It styles
only egui's own widgets, and it is experimental. Most of what you see in blik (plates, the
panel, the grid, strips) is painted by blik itself, so blik needs its own palette either
way.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Alpha:** how much of a colour covers what is under it. A plate at alpha 235 of 255
  covers 92 % of the picture behind it. The `i` panel at 170 covers 67 %, so a third of the
  picture shows through: over a red video the panel turns dark red, which the measured pixel
  shows ((85, 8, 0) over the red bar (255, 24, 0)).
- **A cache key (PIC's lesson):** a cache stores results under a key. If the key holds
  something the result does not depend on, such as the window's width for a thumbnail, every
  change of that thing throws the whole cache away. PIC measured 60 fps of needless redraws
  from exactly that. T-307's done-when says the thumbnail key holds only the cell size and
  the scale.

## Key files walked
- `scripts/ui-shots.py`: the views list (`shots`), the focus check (`focused_pid`), the
  waits from scripts/suite_waits.py.
- `crates/blik/src/main.rs`:
  - the viewer's centre lines (the failed decode, the empty list);
  - `draw_info_panel` (420 px, alpha 170);
  - `show_help` (one grid per group, `cmd.name()`).
- `crates/blik/src/grid.rs`: `CELL`.
- bench_kit `rig.py`: the bar reservation, which explains the black band at the bottom of
  every shot.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the headless sway draws blik as DP-1 does, apart from the screen's colours.
  **Would break if:** fractional scaling or the owner's fonts change the layout. The shots
  are at scale 1.0, DP-1's own scale.
- **Assumed:** the web KB's look rules (A1-A11) are a fair yardstick for a GUI's colours,
  type and spacing. **Would break if:** the owner rules the GUI's own way. The GUI house
  style has no type or palette lines yet (a KB feedback item below).
- **Not covered:** the comparison against other viewers' screenshots. PIC, Loupe and gThumb
  were read from their source for their mechanisms (SURVEY), not shot.

## How to verify
- `python -I scripts/ui-shots.py` (or `SIZES=1280x720 python -I scripts/ui-shots.py help`)
  prints one line per shot and "every shot taken".
- `SELFTEST=1 python -I scripts/ui-shots.py` passes the no-sleep guard (D-290).
- bench/scratch/ui-shots/t272.html shows each finding beside its two shots.

## GUI KB feedback
- house-style.md has no line on a palette, a type scale or spacing steps for a GUI; the web
  house style's A1, A2, A5 and A10 filled that gap here. A GUI line ("every colour a named
  role, a test fails on one typed by hand") is proposed.
- A screenshot set of every view, taken headless with a focus check and frame-line waits, is
  a reusable audit tool (scripts/ui-shots.py).
