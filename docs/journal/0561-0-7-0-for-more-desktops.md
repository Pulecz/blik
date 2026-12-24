# 0561 - 0.7.0: videos on X11, Ubuntu, a menu entry, packages to download

- **Date:** 2026-12-24
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-558, T-559, T-560, T-561, T-562
- **Decisions:** D-459, D-460, D-461 (DESIGN 51)

## What + why
The owner asked what else 0.7.0 has to cover. Three gaps came up, and the version is 0.7.0 with them.

**Videos on X11.** `video_setup` in `crates/blik/src/app/start.rs` hands libmpv the window's OpenGL and, on Wayland, its
display. On any other display it gave nothing, and blik said that videos cannot play. Windows had already shown that
libmpv needs no display: it then decodes with the processor. X11 takes the same way now; it is one line.

**Ubuntu 26.04.** Its Rust is too old to build blik, but its libraries are newer than Debian 13's, so that package
installs there. `pkg/deb/build.sh` tries it on both.

**A menu entry.** `pkg/blik.desktop` names the kinds of files blik opens. A test walks the four lists of extensions and
fails on one without a type, so a new format cannot be forgotten. blik leaves itself out of its own "Open with...", as
before.

**Packages to download.** The README told people on Debian to build blik in podman first. Now GitHub does that on a
release's tag: `scripts/release-file.sh` runs the recipe of one system, which ends with the trial, and gives the file a
name that says what it is for. The workflow only calls it for five systems and puts the files into one draft.

**Two faults found by reading** (T-561, llm_lessons_learned's handoff of 2026-12-24). A picture's size in bytes was taken
in 64 bits, so a header that claims 2^31 by 2^31 pixels needed "0 bytes" and passed the limit; `rgba_bytes` stops at the
largest number instead. And a real folder named `~`, which a downloaded tree can hold, was taken for the home by the file
picker; `~` means home only where no such folder is. A test for each fails on the code before.

**Videos without a graphics card** (T-562). The trial draws with the processor, and on Ubuntu 26.04 the small clip was
black on X11 even with the other software renderer, which is too slow. mpv's own window showed the clip on X11 with
llvmpipe and blik did not, so journal 0560's "a black clip that was not ours" was too quick. Nine settings side by side in
half a minute gave the cause: mpv's quality scaler draws through a buffer of floating-point numbers, and that Mesa leaves
it black. `scale=bilinear`, `profile=fast` and `fbo-format=rgba8` each show the clip. blik now asks the renderer's name
and takes the fast scaling there.

## Concepts explained
- **llvmpipe** is OpenGL without a graphics card: Mesa lets the processor draw. Virtual machines often have only that.
- **A draft release** is on GitHub, but only the owner of the repository sees it until it is published.
- **Xvfb** is an X11 screen in memory. With `-fbdir` it keeps the screen in a file, so the trial reads a pixel without
  another program.
- **MIME type:** the desktop's name for a kind of file. The menu entry lists types, never extensions.

## Decision ledger
- **Assumed:** GitHub's machine can run these containers as testpc does. Fedora's recipe is the one to doubt: mock wants
  `SYS_ADMIN` inside its container. One that fails keeps no other from its package.
- **Assumed:** a new Ubuntu keeps the names of Debian 13's libraries. The trial says so when it no longer does.
- **Not seen by a person:** blik on a real X11 desktop. The trial uses i3 on a screen in memory.

## What went wrong on the way
- The clip was black on Ubuntu. Two first guesses were too quick: a bigger clip looked black as well, because the look
  ended before the clip began. With the compositor on testpc's graphics card and full logs both clips play, in blik and in
  mpv.
- Under X11 the pixel in the middle was the wrong red: the pointer was on it. The trial looks beside it now.
- Five package builds at once took all 31 GB of the test PC, and the kernel ended its desktop session with them. Limiting
  each to some threads from outside did not help, since a container sees all of them. Two at a time fit.
- The event log's new default broke three tests that counted on the old one; `just test` cannot see that.
- The menu entry was first in `dist/`, which git ignores but for two files; it would have been missing from every archive.

## How to verify
`sh pkg/smoke.sh` in a container with blik installed says "on Wayland and on X11". `cargo test own_menu_entry`.
