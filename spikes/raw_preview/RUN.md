# S7 - raw_preview: RUN

Gates T-053 (D-286): which reader finds a camera RAW's largest embedded JPEG and the RAW's
orientation, on one CC0 file per format (bench/images/public-raw, `bench/images/SOURCES-raw.toml`).

## Readers
- **A libraw:** the system LibRaw (Arch `libraw`) through `shim.c`, compiled by build.rs with the
  system `cc`: its thumbnail list, the largest JPEG unpacked, `sizes.flip` as the orientation.
- **B rawler:** rawler 0.8.0 (dnglab, LGPL-2.1): the largest of `full_image`, `preview_image`,
  `thumbnail_image`, `raw_metadata().exif.orientation`.
- **C walk:** `src/main.rs` alone: TIFF IFDs (the IFD0 chain, SubIFDs, the EXIF IFD, Panasonic's
  JpgFromRaw tag 0x2E; ORF's and RW2's own magics accepted), RAF's header (JPEG offset at 84),
  CR3's CMT1 box for IFD0, a JPEG marker scan when the tables give no JPEG of 1024 px or more;
  lossless JPEGs (the sensor data of CR2 / DNG) refused by their SOF marker.

## Measures (named in the plan before the run)
Found or not, the decoded size, the orientation (on the files and on copies turned by exiftool,
`-Orientation=6` written into each copy), the median ms of 5 runs from the bytes in memory to the
JPEG bytes (rawler: to its decoded picture), the license and the crates each reader adds.

## Run
The machine free first (`python -I ../../../bench_kit/tools/marker.py`), then
`python -I ../../../bench_kit/tools/busy.py -- sh run.sh`: it makes the turned copies in
`turned/` (gitignored), builds, and writes `results/<date>-public-raw.log`.
`cargo tree -e normal --prefix none -p rawler | sort -u | wc -l` counts rawler's crates.
