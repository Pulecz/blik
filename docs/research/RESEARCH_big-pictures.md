# RESEARCH: big pictures on limited RAM (T-142)

Status: LIVING inventory (edit any time; verdicts live only in DESIGN.md, 19.1). Last verified:
2026-10-29. Changelog: 2026-10-25 written for T-142 (the owner: "figure out loading such big
image with limited RAM"); searches in DESIGN 1, rows in SURVEY "Big pictures on limited RAM";
2026-10-25 approaches 2-4 measured by spike S24 (spikes/big_png/RESULTS.md, journal 0186);
2026-10-25 blik's line: one RGBA buffer built (T-143, journal 0188); 2026-10-29 blik's line:
JPEG XL under the ceiling and in one buffer (T-149, journal 0193); HEIF tiles and EXIF turns
measured, not built (S25, S26, journals 0191, 0192); 2026-10-29 EXIF quarter turns of 100 MP and up
in strips (T-154, journal 0196).
- blik: MISSING streamed decode (every PNG decodes whole, the grid's cells too); HAVE the
  ceiling (D-202, D-203), JPEG XL included since T-149; HAVE one RGBA buffer for the image
  crate's formats, RGB widened in place (T-143, D-205): a 216 MP PNG peaks at its RGBA size
  plus its file, not 1.5x more; HAVE it for JPEG XL (T-149, D-206: plus libjxl's own work);
  PARTIAL for HEIF (libheif's picture plus blik's copy; tiles measured by S25, built after the
  public release, D-207) and for EXIF-turned pictures (flips in place, T-151; a quarter turn of
  100 MP and up decodes in 4 strips into the turned picture, 1.37x its RGBA, T-154, D-209; under
  100 MP decode plus a turned copy);
  lossless WebP stays at 2x inside libwebp (its own ARGB picture), lossy WebP is 1x (B-34).
- Source read: shallow clones of each tool's own repository, 2026-10-25, HEADs named per
  section. The installed packages (swayimg 5.6, qView 7.1, nomacs 3.23.3, loupe 51.0, glycin
  2.2.3, libvips 8.18.7) were not launched for this pass.
- The question: blik decodes a 12000 x 18000 PNG (216 MP) into 648 MB of RGB plus an 864 MB
  RGBA copy, about 1.5 GB at the peak (journal 0183). How do other viewers open such a picture,
  and which of their ways would bring blik's peak down?

## What each tool does
- **swayimg** (artemsen/swayimg, MIT, e348f56): decodes the whole picture.
  `src/formats/png.cpp:315-317` allocates a full ARGB pixmap and calls `png_read_image`, so a
  216 MP PNG takes 864 MB. No size limit in the loader.
  blik: same as today.
- **qView** (jurplel/qView, GPL-3.0, b436dff): decodes the whole picture with Qt's
  `QImageReader`. `src/qvimagecore.cpp:22-24` raises Qt 6's allocation limit (256 MB by default)
  to 8 GiB: "Set allocation limit to 8 GiB on Qt6".
  blik: D-202 is the same move, with blik's own limit, 2048 MiB, configurable.
- **nomacs** (nomacs/nomacs, GPL-3.0-or-later, 83565b4): whole-picture decode through
  `QImageReader`, under its own limit `maxImageAlloc`:
  - default 2048 MiB (`DkSettings.cpp:1139`);
  - capped at half the system RAM (`DkUtils.cpp:183-196`: "many cases where double the memory
    needed temporarily"), applied with `QImageReader::setAllocationLimit` (`DkSettings.cpp:572`);
  - settable in its preferences (`DkPreferenceWidgets.cpp:1152-1165`).
  blik: D-202 + D-203 have the same shape, with a quarter of the RAM written at the first start.
- **Loupe / glycin** (GNOME/glycin, MPL-2.0 OR LGPL-2.1-or-later, 794d7a2):
  - The PNG loader (glycin-image-rs) turns the image crate's limits off
    (`glycin-loaders/glycin-image-rs/src/lib.rs:136`, `Limits::no_limits()` at :575) and decodes
    the whole picture into shared memory (a memfd, `glycin-utils/src/memory/shared.rs`).
  - The limit is the sandbox's instead: the loader process gets an address-space rlimit of 80 %
    of (MemAvailable + SwapFree, at most 20 GB) minus 200 MB (`glycin-core/src/sandbox.rs:552-606`;
    1 GB when /proc/meminfo cannot be read).
  - glycin's `FrameRequest` has `scale` and `clip` ("only decode part of the image",
    `glycin-utils/src/api/loader.rs:71-87`), but only the SVG loader honours them; PNG ignores
    both.
  - Loupe's big-picture work (">256 megapixels ... on systems with limited VRAM", GNOME blog,
    2024) is GTK splitting the texture for the GPU, not a smaller decode.
  blik: the GPU side is S21 / T-115's tiles (strips only). The RAM side is the same as blik's.
- **libvips** (libvips/libvips, LGPL-2.1-or-later, 198a67d): the one that decodes less.
  - A non-interlaced PNG is a sequential source (`libvips/foreign/spngload.c:141-144`): rows come
    out of `spng_decode_row` one strip at a time (:540), so `vips thumbnail` shrinks a huge PNG
    while it streams and holds only a strip.
  - An interlaced PNG cannot stream (VIPS_FOREIGN_PARTIAL).
  - When a caller wants random access to a source that has none, libvips decodes it once to an
    uncompressed temporary file if it is larger than 100 MB (`vips_get_disc_threshold`,
    `libvips/iofuncs/image.c:2554`; `foreign.c:955-963`), and smaller ones to memory.
- **vipsdisp** (libvips/vipsdisp, MIT, 942d191): libvips's own viewer, the closest tool in
  method.
  - It opens a PNG with libvips's default options (`src/tilesource.c:236-238`), and the default
    access is random (`libvips/foreign/foreign.c:1307`), so a big PNG goes through libvips's
    temporary file above.
  - It builds its zoom levels by subsampling that image (:480-500) and draws visible tiles in
    the background with `vips_sink_screen` (:535).
  - RAM holds tiles; the full picture sits on disk.
- **pngtile** (qmsk/pngtile) (R): from its README in the search, "linearly decoding the PNG
  image to an uncompressed memory-mapped file" for random access to regions. The same idea as
  libvips's temporary file.

## The approaches, for blik
1. **A limit and nothing more** (swayimg, qView, nomacs, Loupe): blik has it (D-202, D-203).
2. **Stream rows straight to screen size** (libvips sequential + shrink): the fit view of a
   216 MP PNG needs only the screen-size result plus one row. No other desktop viewer read here
   does it for PNG. blik's png 0.18 dependency gives rows one at a time
   (`png::Reader::next_row`).
3. **Decode once to an uncompressed file, read tiles from it** (libvips / vipsdisp, pngtile):
   zoom to 1:1 reads only the visible window from disk. The cost is 648 MB of disk (RGB) per
   picture while it is shown, plus one decode pass.
4. **Re-stream for each 1:1 window** (no tool does it): no disk use, but every pan to a lower
   part decodes from the top again.
Spike S24 (spikes/big_png, PASS) measured 2, 3 and 4 against today's decode, and `vips
thumbnail` as the reference. On a 216 MP PNG: today 1444 MiB; approach 2 at 8-10 MiB in
1.19-1.35x the time; approach 3 one pass of 1.3-1.6 s, 823 MiB of disk, 2 ms per window;
approach 4 21 MiB and 0.5-1.2 s per window.
