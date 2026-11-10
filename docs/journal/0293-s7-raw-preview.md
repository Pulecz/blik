# 0293 - spike S7: a RAW's embedded preview, read by blik's own walk

- **Date:** 2026-11-10
- **Commits:** (this) spikes/raw_preview (RUN.md, RESULTS.md, run.sh, src/main.rs, shim.c,
  build.rs), bench/images/SOURCES-raw.toml, the public-raw set in bench/make-sets.py, the
  raw.pixls.us host in bench/fetch.py
- **Tier:** 3 (spike S7)
- **Decisions:** D-288 (the reader), D-286 (the ruling it serves)
- **Done when:** spikes/raw_preview with RUN.md + RESULTS.md and a verdict; the reader's D-nnn
  (the plan's step 7 for T-053).

> Plain English for an owner who does not read Rust fluently.

## What + why
A camera RAW file holds the sensor's raw data and, beside it, one or more JPEGs the camera made
for its own screen; the biggest is usually close to the photo's full size. D-286 ruled that
blik opens a RAW by that JPEG, and left the reader to a spike: the system LibRaw library, the
rawler crate (from dnglab), or a walk blik writes itself. S7 ran the three on one CC0 file per
format from raw.pixls.us (nine cameras, 2008 to 2026) and on copies of them turned by exiftool.

blik's own walk won: it found the largest JPEG in all nine and read the orientation right on all
eighteen files, in at most 5 ms, with no new crate (D-288). LibRaw could not open the 2025 Sony
file (the library is older than the camera) and on the Canon CR3 only offered its small 1620 px
preview; rawler refused the two newest cameras because its camera list does not know them, had
no ORF preview and a 640 px PEF one, and would bring 131 crates.

## Concepts explained
- **Why a walk needs no camera list.** A developer like rawler must know each camera's sensor
  layout and colour; a preview reader only needs the container. Eight of the nine formats are
  TIFF underneath (a header, then directories of numbered tags pointing at data; Olympus and
  Panasonic only change the header's magic number), Fujifilm's RAF has a fixed header with the
  JPEG's offset at byte 84, and Canon's CR3 is the MP4 box format. The tags that point at JPEGs
  are the same across makers.
- **The scan.** Some previews hide where the tables do not say (Olympus puts its preview's offset
  in the maker note, a private block; CR3 keeps its full-size JPEG as a "track"). When the
  tables name no JPEG of 1024 px or more, the walk looks through the file for the JPEG start
  marker (FF D8 FF) and checks each hit is a real JPEG by reading its headers to the end marker.
  A CR2's or DNG's sensor data is also stored as a JPEG, a lossless one, which the walk refuses
  by its frame marker (SOF3); the largest remaining JPEG is the preview.
- **IFD0 and the chain.** The first TIFF directory (IFD0) describes the picture, its orientation
  included; the next directory in its chain (IFD1) describes a small thumbnail. The spike first
  read the orientation from both and took the last, so a turned RAF read 1; only IFD0 counts.

## Key files walked
- `spikes/raw_preview/src/main.rs` - the three readers and the timing loop; `walk`, `tiff_walk`,
  `jpeg_info` are the reader D-288 takes (app code is written fresh, never promoted).
- `spikes/raw_preview/shim.c` - LibRaw's thumbnail list and flip, two fields its C API has no
  getter for.
- `bench/images/SOURCES-raw.toml` - the nine files, CC0 1.0, the SHA-256 raw.pixls.us lists.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a RAW's largest baseline / progressive JPEG is its preview. **Would break if:** a
  maker stores another JPEG (a stamp, an overlay) bigger than the preview. **DESIGN bet:** D-288.
- **Assumed:** nine files stand for their formats. **Would break if:** a maker changes the layout
  between models (Sony's ARW and Nikon's NEF have; the walk follows tags, not offsets).
- **Measured, not assumed:** the bars in RESULTS.md (every file, the largest any reader found,
  every orientation, under 10 ms, no new crate) were written after the run, from the measures
  the plan named before it.

## How to verify
```
python -I bench/fetch.py --manifest bench/images/SOURCES-raw.toml --pause 2
python -I bench/make-sets.py --set public-raw
python -I ../bench_kit/tools/busy.py -- sh spikes/raw_preview/run.sh
```
Results (2026-11-10, desktop): see spikes/raw_preview/RESULTS.md; walk 18 of 18 with the largest
JPEG and the right orientation (1 on the files, 6 on the turned copies), 0.1-4.9 ms; the fetch
took 32 s for 145 MB.
