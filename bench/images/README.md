# bench/images - the benchmark image sets

One folder per set, named by the `--set` tag. Each holds a tracked `SET.toml` (which file is opened
first, which one the next-image key must reach, the file list) and the image files themselves, which
are gitignored: they are the owner's own photos and screenshots and are not redistributed. To reproduce
a set on another machine, drop files with the listed names into the folder.

The harness never uses these files directly: `bench.py` copies the whole folder into
`bench/scratch/img-<set>/` before every run (disposable copies, plain file modes - the harness does not
chmod anything) and checks after every viewer run that nothing in the copy was deleted, renamed, added
or rewritten. A run during which that happened is kept with `valid=no` and the note `sandbox drift`,
and the copy is rebuilt.

Sets on this rig: `g80-jpeg` (default; ten 16 MP camera JPEGs, 62 MB) and `pics2` (tall PNG + small
PNG + WebP, 3 MB). Results: BENCHMARKS.md.
