# 0135 - Chrome modes: the menu bar, the toolbar, the first-run question (T-062)

- **Date:** 2026-10-12
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-124, D-125, D-126 (the modes, the first-run question, ds's config write),
  D-144 (Phosphor icons, ruled by the owner in H-58)
- **Done when:** agreed 2026-10-12 (H-58), TASKS T-062: the four modes and their bars, F10,
  entries from the registry with live keys, a click = the key, named Move to / Copy to, the
  one-time question and its config write, the session switch, no slower start, the icons,
  unit tests, the bench stays minimal

> Plain English for an owner who does not read Rust fluently.

## What + why
blik showed only the picture, so someone with a mouse saw no way in (the owner, 2026-10-11).
Now `[ui] chrome` picks what surrounds the picture:
- `minimal` (the default): nothing, as before;
- `menus`: a menu bar - File, Edit, View, Go, Help - every row with its key;
- `toolbar`: 17 icon buttons, each with a tooltip naming its key; F10 shows the menu bar;
- `full`: both.

Nothing in the menus or on the toolbar is new behaviour: each entry is a row of the same
command list the keys use, so a click does exactly what its key does, and a key rebound in the
config shows beside its menu row. Move to / Copy to name their target folders; an unset slot
is greyed. View > Chrome switches the mode until blik quits; the status line names the config
line that keeps it (blik never rewrites your config after the first start).

The first start with no config file asks once, over the first picture: four choices with a
small sketch each, picked by 1-4 or a click; Esc keeps `minimal`. The answer writes the full
commented config template with `[ui] chrome` set, and never replaces a file. It is never asked
when blik is started with `--config` or by a controller over the socket: the media library
organizer starts blik with the socket and binds 1-5 for ratings, which the question's 1-4
would swallow.

The owner's answers to H-58: icons "Phosphor"; the switch "Session only"; the done-when
agreed ("DP-1 is yours then T-062", then "T-062 now please").

## Concepts explained
- **Generated from one list:** blik-core's `chrome.rs` holds the menu layout (which command
  sits in which menu and submenu) and the toolbar's 17; the front-end walks those tables each
  frame. A test fails the build if a command appears twice, lacks a label, or a toolbar
  command lacks an icon or a key.
- **Fonts arrive one frame late:** egui applies a newly added font at the start of the next
  frame. Drawing with the icon font in the frame it was added crashed blik
  (`FontFamily::Name("phosphor") is not bound to any fonts`), so the toolbar shows words for
  that one frame. The font is only added when the toolbar first shows, so `minimal` and the
  bench never load it.
- **A floating bar:** F10's menu bar is drawn over the picture instead of pushing it down,
  so nothing moves under the pointer (the GUI lessons repo's rule).

## Key files walked
- `crates/blik-core/src/chrome.rs` - `Chrome`, `Menu`, the menu tables, `TOOLBAR`,
  `Command::label` / `icon` / `menu`, `first_run_config`, their tests.
- `crates/blik-core/src/config.rs` - `[ui] chrome`, `write_first_run` (create_new, the
  template marker advanced as `init` does); the module doc now says the GUI's first start may
  write the config (D-126).
- `crates/blik-core/src/input.rs` - the new commands `chrome_*` and `menu_bar` (F10).
- `crates/blik/src/chrome.rs` - the bars, the toolbar's icons (feature `chrome-icons`), F10,
  the first-run question and its sketch.
- `crates/blik/src/main.rs` - the App's chrome state, the key handling (the question owns the
  keyboard; Esc hides the F10 bar), when to ask.
- `scripts/chrome-test.py` - the headless test (27 checks); `bench/seed/blik/` - the bench's
  config with `[ui] chrome = "minimal"`.

## Results
`just chrome-test` 27 of 27 headless: each mode's bars, an unknown mode, F10 / Esc, a click on
the toolbar's Next (picture 2, then the Right key picture 3), the session switch, the question
(asked, 3 writes `toolbar`, the next start does not ask, the file untouched; Esc writes
`minimal`; an unwritable config folder asks again; a socket start never asks). 10 headless
starts to the first frame: median 55.5 ms against the installed 0.6.31's 54.5 (alternating).
`just test` 401, `just test-minimal` 318, clippy 0 on both feature sets, fmt; ipc-test 117,
compare-test 36, collage-test 47, url-test 32 unchanged.

On the way: the first click check used `wlrctl pointer`, and no click ever arrived. wlrctl makes
a new virtual pointer for each call and drops it when it exits; blik had not bound the pointer
before the click was gone (sway's seat showed no pointer device at all). The test now keeps one
virtual pointer for its whole run, built on bench_kit's virtual-keyboard wire code, and moves it
by absolute position. bench_kit has a handoff to offer it in the kit.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the headless rig's clicks stand for real ones. **Would break if:** a real
  pointer's hover or press timing differs; your package test (H-59) clicks for real.
- **Assumed:** a config file is the only signal of "not the first start". **Would break if:**
  someone deletes their config on purpose; the question then comes once more, which is the
  design (D-126).
- **Assumed:** 489 KB of icon font in the binary is acceptable unread in `minimal` (D-144).
- **Assumed:** a controller never wants the question. **Would break if:** a controller user
  has no config and expects bars; `[ui] chrome` in a config is their way.

## The owner's package test (H-59, 2026-10-12)
The installed 0.6.32 named `chrome-icons` among its features and passed the chrome test
headless (26 of 26; the start comparison skipped, the package being the blik under test).
namcap on the package: the four known `W:` lines only. Tag v0.6.32 on d85f80a.
- The first start: "yes, 4 bring both bars, we should have a preview and confirmation before
  accepting it though, it's writing the first config. And then the message about that it was
  written needs timeout, it stayed on for too long".
- The menus and F10: "yes, it is strange that menu renders over the toolbar though, but if
  toolbar is not clickable during f10 show menu then it's fine".
- The look: "fine".

The three notes became journal 0136: 1-4 preview the bars behind the question and OK writes;
information lines fade after 5 s while failures stay; F10's bar floats below the toolbar.

## How to verify
`just chrome-test`, `just test`; by hand: `blik --config /dev/null PICTURE` with `[ui] chrome`
set in a file, F10, the toolbar's tooltips; yours: H-59.

## GUI KB feedback
- Proposed lesson (egui): a font added with `Context::add_font` is live from the NEXT pass;
  text in its family in the same pass panics ("FontFamily::Name(..) is not bound to any
  fonts"). Draw a fallback for that one pass and log layouts only after it.
- Proposed lesson (testing, sway): `wlrctl pointer` creates and destroys a virtual pointer per
  call; a client that binds the pointer after the seat gains it never sees that call's
  events. Keep one zwlr_virtual_pointer_v1 for the whole test (absolute motion).
- Applied: "Chrome does not move under the pointer" - F10's menu bar floats over the picture.
