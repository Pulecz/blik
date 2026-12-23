# S18 - windows_try: RESULTS

**Verdict: PASS.** blik compiles on Windows and shows a picture there, upright and in its right colours. Nothing beyond that was
tried. A port is possible; most of its work is not the compiling.

2026-12-23, winpc (Core i5-10500T, Intel UHD 630, driver 31.0.101.2140), Windows 11 Pro 10.0.26300, Rust 1.100.1 (msvc),
blik 0.6.155 at 7a8f5a2, `--no-default-features` (no videos, no libjpeg-turbo, no JPEG XL, no socket, no archives).

## Measured against the criteria
| Criterion | Result |
|---|---|
| compiles, unchanged | no: 69 errors, all in blik-core, 41 of them in watch.rs; every one of the 230 libraries compiled. 128 s |
| compiles, with `port.patch` | yes: 147 changed lines in 17 files; the first try left 4 errors, the second none. A build takes 157 s |
| the window opens and shows the picture | yes with DirectX 12: `first-window.webp`. The four colours are within 1 level of what was painted |

## What broke at the launch
1. **Vulkan, what blik asks for in this build: it dies before the first frame** (0xC0000005 in `igvk64.dll`, Intel's driver).
   With `WGPU_BACKEND=dx12` the picture shows after 828 ms, in a debug build.
2. **OpenGL: the window stays white.** blik's log says that it drew (234 ms). The cause is not known: this PC's monitor was
   off, which stops part of the desktop's drawing, or it is the driver. **It matters, because videos play through OpenGL only.**
3. **No settings, no undo after a restart, no recent files.** blik looks for its folders by `HOME` and `XDG_*`, which Windows
   does not set, and says so.
4. **A terminal window opens beside blik,** since the program is built as a console one.

## What a real port needs
Sizes as in TASKS: S is hours, M a day or two, L more.

| Part | State here | Work |
|---|---|---|
| graphics | DirectX 12 works, Vulkan and OpenGL do not on this PC | S for pictures; unknown for videos (2 above) |
| settings, undo log, thumbnails: their folders | off | S |
| folder watching | off (`port.patch` answers "not watched") | M, Windows has its own interface for it |
| videos | not built | L: libmpv as a DLL, OpenGL or another way to draw, hardware decoding, the sound |
| libjpeg-turbo, JPEG XL, HEIC, archives | not built | M: each library has to come with blik; Windows has no package for them |
| the recycle bin, undo of a delete, moving files | compiles, not tried; undo reads the Linux trash's own files | M |
| the control socket | not built | M, for the media library organizer only, which is a Linux program |
| other programs ("open with"), paths, the tree's drives | compiles, not tried | S to M |
| an installer, a signature | nothing | M: Smart App Control, on in many new PCs (off on this one), blocks a program nobody signed |
| **tests** | nothing | **L: all 14 screen suites need sway. Without them every release goes to Windows unchecked** |

## Not tried
Keys, the mouse, the grid, a second picture, another PC or graphics card, a release build, speed.

## What stays on that PC
Rust's download cache of the `exarch` account (367 MB, shared by every project). blik's folder (2.2 GB) is deleted, the booking
ended, nothing was installed and no setting changed.

