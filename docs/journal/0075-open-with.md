# 0075 - Open with: hand the image to an editor, reload on save (T-021)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-089 (owner ruling 2026-10-07; refines D-046), D-040 (blik never draws
  annotations itself - this is the hand-off)
- **Done when:** argv build + desktop-file parse unit-tested; GUI proof with a satty edit
  that reloads (owner, H-23).

> Plain English for an owner who does not read Rust fluently.

## What + why
blik views and culls; it never edits pixels beyond rotate / flip / crop (D-003, D-040). For
anything else it now hands the image to a program you already have.
- `o` opens a chooser: your `[open_with]` entries first, then every installed app that says
  it opens images, then the desktop's default (`xdg-open`). Keys 1-9 and a-z pick one.
- `e` runs your first entry straight away: the editor key.

The program gets the real file by default. blik then checks the file's modified time twice
a second while that image stays on screen; when the program saves, blik shows the new
pixels. An entry with `copy = true` gets a copy named `<name> (edit).<ext>` beside the
original instead. The copy joins the list and is shown, so the original is never touched.

The config file lists ready-made lines for satty, swappy, GIMP, Krita, Inkscape and Patchy,
commented out.

## Concepts explained
- **Desktop file.** Every installed GUI app ships a small text file (`*.desktop`) with its
  name, the command to start it (`Exec=gimp-3.2 %U`) and the file types it opens
  (`MimeType=image/png;...`). blik reads these from the same folders the desktop uses, and
  replaces `%U` / `%f` with the image's path.
- **No shell.** The command runs as a list of words, never as a shell line. A file name with
  spaces or `$` in it cannot turn into another command.
- **Detached.** blik does not wait for the program. A thread collects it when it exits, so
  no zombie process is left behind.

## Key files walked
- `crates/blik-core/src/open_with.rs`:
  - `Entry::argv_for` (the `{path}` substitution); `parse_config` (`[open_with]`, warnings);
  - `desktop_apps_in` / `parse_desktop` / `exec_argv` (the desktop-file scan);
  - `pick_key` / `pick_index` (the chooser keys); `spawn`.
- `crates/blik-core/src/input.rs` - `OpenWithMenu` (`o`), `OpenWith(n)` (`e` = 1), the "open
  with" help section.
- `crates/blik-core/src/fileops.rs` - `copy_for_edit` (never replaces, D-019);
  `playlist.rs` `insert_new`.
- `crates/blik/src/main.rs` - `open_with_entry`, `poll_watch` (the 500 ms mtime check),
  `show_open_menu`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a program that saves changes the file's modified time. **Would break if:** an
  editor keeps the mtime, which is rare and would only skip the reload; reopening the
  folder shows the new pixels.
- **Assumed:** a 2 Hz repaint while a handed-off image is shown is an acceptable break from
  the 0 % idle (D-005). **Would break if:** the owner leaves blik on that image for hours on
  battery. It stops as soon as another image is shown.
- **Assumed:** half-written files are rare: most editors write a temporary file and rename it
  over the original. **Would break if:** an editor writes in place slowly. blik may then
  decode a partial file once, and the next mtime change reloads it whole.
- **Assumed:** 35 chooser keys are enough. **Would break if:** more image apps are installed;
  the rest are not listed. Bind `open_with_n` or add an `[open_with]` entry for them.

## How to verify
- `make test`: `open_with::tests` (argv, config warnings, desktop parse + scan, keys, spawn),
  `fileops::tests::copy_for_edit_*`, `playlist::tests::insert_new_*`.
- Owner (H-23): uncomment the satty line, `e` on a photo, draw, save -> blik shows the edit;
  `o` lists the apps; a `copy = true` entry leaves the original alone.

## Owner test (H-23, 2026-10-07)
satty edited the photo in place and blik showed the edit; the GIMP `copy = true` entry left
`P1260112 (edit).JPG` beside the untouched original. The owner now opens files in satty
through blik ("satty by default has terrible syntax to open file"; satty takes the image only
as `--filename`, no positional argument - the preset hides that). Tagged v0.6.15.
