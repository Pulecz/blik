# bench/sets - the benchmark image sets

One tracked `<set>.toml` per set, named by the `--set` tag (which file is opened first, which one the
next-image key must reach, the file list), and the source lists `SOURCES*.toml`. The files themselves
sit in `bench/images/<set>/`, gitignored: the owner's own photos and screenshots, and the fetched and
generated public sets, none redistributed. To reproduce a set on another machine, drop files with the
listed names into `bench/images/<set>/`.

On this rig `bench/images` is a symlink to the NAS (D-298): 9 GB of sets stay off the local disk. The
scratch stays local: the rigs' Wayland and IPC sockets live there (sshfs takes no sockets), and a timed
run reads its copy from the local disk, never the NAS. The headless suites (`scripts/video-test.py`,
`scripts/strip-test.py`) read their sets from a copy under their scratch too (`scripts/bench_sets.py`;
a hard link from the NAS into the scratch cannot exist).

The harness never uses these files directly: `bench.py` copies the whole folder into
`bench/scratch/img-<set>/` before every run (disposable copies, plain file modes - the harness does not
chmod anything) and checks after every viewer run that nothing in the copy was deleted, renamed, added
or rewritten. A run during which that happened is kept with `valid=no` and the note `sandbox drift`,
and the copy is rebuilt.

Sets on this rig:
- `g80-jpeg` (default): ten 16 MP camera JPEGs, 62 MB, the owner's own.
- `pics2`: tall PNG + small PNG + WebP, 3 MB, the owner's own.
- T-022 (D-114), generated from public images:
  - `jpeg-sizes`: real camera JPEGs from 1 MP up to a 162 MP panorama, plus a progressive one
    and one with EXIF orientation 6.
  - `formats`: one 12 MP photo in every format blik reads (JPEG, PNG 8 / 16-bit, WebP lossy /
    lossless, AVIF, HEIC, JPEG XL, TIFF, BMP), plus animated GIF / WebP, SVG, an alpha PNG
    and a 96 MP PNG. The same pixels in every codec isolate the decoder.
  - `many-10k`: 10,000 distinct 1-4 MP JPEGs; `bench.py --gallery` copies it instead of
    hard-linking ten files.

To rebuild the T-022 sets on another machine:
```
python -I bench/fetch.py        # the public sources (SOURCES.toml: URL, hashes, license, author)
python -I bench/make-sets.py    # jpeg-sizes, formats, many-10k (vips, magick, avifenc, heif-enc, cjxl, exiftool)
just bench-build && just bench-decode    # blik with the package's features; every set decodes
```
The sources sit in `bench/images/_sources/` (gitignored like the sets). Wikimedia rate-limits bulk
downloads (HTTP 429, Retry-After 600), so `fetch.py` waits 60 s between files.

Results: BENCHMARKS.md.
