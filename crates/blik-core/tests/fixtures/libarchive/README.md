# libarchive's own test files (D-235)

The `.rar` and `.7z` files here are libarchive's test fixtures, from
https://github.com/libarchive/libarchive at tag v3.8.10, directory `libarchive/test/`, each
decoded from its `.uu` file (archive_tool's `spikes/s5-comics/fetch.sh` and `uudecode.py`).
They are under libarchive's licence, BSD-2-Clause; its COPYING is beside them, unchanged.

blik's `just test` reads them in `crates/blik-core/src/archive.rs` (T-086, DESIGN 26): rar4 and
rar5 read whole (plain, stored, compressed, solid), encrypted books refused (data, partly, the
header, rar5 names, 7z data and header), one part of a multi-volume rar5 refused as damaged.
No rar writer is free to install, so these stand in for rar books made by the test.
