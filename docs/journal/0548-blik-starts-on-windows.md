# 0548 - blik starts on Windows (S18)

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 3
- **Decisions:** none; whether there is a port is the owner's (H-204)
- **Done when:** a build and one launch on the Windows PC, and a list of what breaks.

## What + why
Nobody had ever compiled blik on Windows, so nobody could say whether 1.0 should have it. Now it is known: 69 errors, all from
Linux-only calls in eight files, gone after 147 changed lines. The window opens and shows a picture over DirectX 12.

The patch switches things off, it does not port them: folder watching answers "not watched", signals and the Wayland colours
do nothing. It stays in `spikes/windows_try/port.patch`; `crates/` did not change.

The errors were the small part. The large ones are videos, the libraries blik takes from the system on Linux, and tests: every
screen suite needs sway.

## Decision ledger
- **Assumed:** one Intel PC says enough for a yes or no. Breaks if: Vulkan or OpenGL behave on another card; then the graphics
  part gets smaller.
- **Risk:** the white OpenGL window is not explained. Before any work on videos it is the first thing to find out, with the
  monitor on.
- **Rejected:** trying more there (keys, file moves): the owner asked for the build and one launch.
- **Trap:** a Windows program started over ssh has no desktop; exarch's `open.ps1` starts it inside one.

## GUI KB feedback
- eframe on Windows with wgpu held to Vulkan crashed in Intel's `igvk64.dll` (UHD 630, 31.0.101.2140) before the first frame;
  DirectX 12 worked. A program that names its backend for Linux should leave Windows to wgpu's own choice.
- A screen recording's clock is set by an event seen in the picture, not by when the recorder was started (journal 0547).

## What this unlocks / next
- H-204: Windows in 1.0, later, or never.

