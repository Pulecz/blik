# 0100 - The DP-1 calibrate before the night: three holes in the overnight matrix (T-054)

- **Date:** 2026-10-09
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-113, D-114, D-115
- **Done when:** every overnight chunk measures something on every viewer that can show its image:
  the probe region sits on the image in every viewer, the first image decodes for the probe's
  reference, and no chunk waits for a "next" it can never see

> Plain English for an owner who does not read Rust fluently.

## What + why
Before starting the overnight run (H-34), the plan ran a short calibrate on DP-1: every viewer,
one open + one next, with a screenshot, on each image set. g80-jpeg passed 12 of 12 (every
screenshot showed the photo, no dialog). The other sets showed three holes the 10 minute check
of 2026-10-08 (journal 0097) had not caught, because it ran only 3 viewers on a few pairs:
1. **Small images (jpeg-sizes' default first image, 1 MP, 1224x813):**
   - 9 of 12 viewers reported "no image content within 15s";
   - the probe watches two small squares placed as if every viewer scales the image up to
     fill the window; imv, feh, nsxiv and others draw a small image at its real size in the
     middle, so the squares looked at empty background.
2. **HEIC, JXL and SVG as the first image:** the bench reads the first image with PIL to
   choose the squares, and PIL cannot read those formats. formats-heic-jxl and formats-svg
   would have crashed at start.
3. **"Next" inside the formats set:** every file there is the same 12 MP photo in another
   format. The next file looks identical, so the probe never sees a change; every next row
   of the 2026-10-08 formats check says "no change within 10s". In the night, each run would
   have waited 10 s for nothing.

## The fixes
- **bench.py:**
  - `ref_image` decodes what PIL cannot through ImageMagick (`magick`, already installed),
    into a scratch PNG;
  - `display_rect` works out the area every viewer covers whatever it does (scale up to fit,
    show small images 1:1, obey the EXIF turn or not), for both images of the pair;
  - `pick_regions` keeps its old grid of candidate squares and only drops the ones outside
    that shared area, falling back to a grid inside it when fewer than two are left.
  - An offline check of every overnight pair: g80-jpeg, pics2, 12 -> 22 MP, JPEG / PNG,
    WebP / AVIF and the GIFs keep exactly the squares of every earlier batch, so old and
    new numbers stay comparable. Only the 1 MP, the EXIF-turned, HEIC and SVG pairs move.
- **The rechecks on DP-1:**
  - **1 MP:** 10 of 12 found. oculante draws small images about 250 px left of centre, and
    xnviewmp's square fell on a flat dark patch of the 1 MP tunnel photo (screenshots read,
    then deleted).
  - **HEIC opened in 10 of 12:** nomacs and qView have no HEIC.
  - **The SVG pair:** next found in 11 of 12.
- **matrix.toml:**
  - jpeg-sizes uses only pairs larger than the window: 12 -> 22 MP (with idle), 50 -> 60 MP,
    and the 75 -> 162 MP panoramas. The last two are new chunks, so the set now does its job
    (D-114: sizes up to 162 MP).
  - formats is open only, one chunk per format: JPEG, PNG8, WebP lossless, AVIF, HEIC, JXL,
    the GIF, SVG and the 96 MP PNG. Only the SVG pair keeps next.
  - The overnight estimate went from 255 to 273 minutes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a square inside the shared area holds image content in every viewer.
  **Would break if:** a viewer draws off-centre (oculante with small images) or the patch is
  flat. **Check:** the 1 MP pair is out of the night; small images remain only in the GIF and
  SVG chunks, where an oculante row may come out invalid. The morning report names every
  invalid row.
- **Assumed:** the 50 / 60 MP and panorama pairs work like the 12 / 22 MP pair (larger than the
  window, different photos, no EXIF turn). **Would break if:** a viewer needs more than the
  20 s timeout for 162 MP. That is then a measured result ("no image content within 20s"), not
  a harness fault. These two pairs had no calibrate before the night.

## How to verify
- `python -I bench/chunks.py --status overnight` lists the new chunks (about 273 min).
- In the morning, `bench/results/overnight.verdict.md` and each chunk's CSV: the 1 MP pair is
  gone; formats rows hold open times only.
