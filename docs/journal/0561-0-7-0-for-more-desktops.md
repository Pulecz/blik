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
black on X11 even with the other software renderer, which is too slow. Nine settings side by side in half a minute showed
what cures it: `scale=bilinear`, `profile=fast` or `fbo-format=rgba8`. So mpv's quality scaler, which draws through a
buffer of floating-point numbers, comes out black on that Mesa (26.2.4). mpv alone, told to use this renderer
(`--gpu-sw=yes --vo=gpu`), is black in the same way on X11 and on Wayland and shows the clip with `--scale=bilinear`: the
fault is not blik's, as journal 0560 said. mpv's own window looked right on X11 only because mpv refuses a software
renderer and draws without OpenGL. blik has no such second way, so it asks the renderer's name and takes the fast scaling
there. Why Mesa leaves the buffer black is not known.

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
- Two package builds, openSUSE's and Debian testing's, failed because a test gave up after 2 s or 10 s while another build
  had the machine. The first was cured alone, the second came three hours later. Now every such wait is the same 2
  minutes, which only a hang costs; two tests that relied on a sleep have a gate; the tests of the real plugins no longer
  run under the product's 2 s. `just test-slow` shows such a test in 88 s: before, the same one failed there; after, three
  copies on one core pass.
- The menu entry was first in `dist/`, which git ignores but for two files; it would have been missing from every archive.

- A script joined its steps with `;`: the Arch build refused an uncommitted file, and the suites began on the package
  before. Steps that need each other are joined so that the first failure ends the run.
- Stopping that run left two test rigs (sway, dbus, pipewire) on the test PC. They were ended by the run's own temporary
  folder in their command line.

## What was measured (2026-12-24, testpc)
- **The Arch package**, all suites: video 610, look 256, ipc 348, plugin 151 and 23, chrome 119, dialog 36, compare 80,
  collage 60 and 1; none failed, 451 s, each inside its budget.
- **Every other package**, tried in a fresh container on Wayland and on X11, with T-562 in them: Debian 13 (490 s with the
  build), the same package on Ubuntu 26.04, openSUSE (718 s), Nix (775 s), Fedora (1104 s). Debian testing passed before
  T-562 and then failed in one of blik's own tests, below; after that only tests changed.
- **Windows**, with T-562: the zip in under 2 minutes, `just windows-test` 123 steps in 39 s, no white window in 60 looks.

## How to verify
`sh pkg/smoke.sh` in a container with blik installed says "on Wayland and on X11". `cargo test own_menu_entry`.
