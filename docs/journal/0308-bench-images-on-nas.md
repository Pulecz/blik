# 0308 - The bench's image sets on the NAS, the rest of bench back in the repo

- **Date:** 2026-11-11
- **Commits:** c8283fa (the move, the readers, the suites' copy); (this) the results
- **Tier:** 2
- **Decisions:** D-298 (new); moves the paths of D-114, D-189 and D-286's tracked lists
- **Done when:** the plan of 2026-11-11, agreed with the owner ("Only images on NAS"): `git status`
  is empty with `bench/images` a symlink to the NAS; `just dist` builds without ALLOW_DIRTY;
  fetch.py, make-sets.py and bench.py read their sets through the link; a local video-test part and
  the same part on testpc through the fleet pass.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The owner moved the whole `bench/` folder to the NAS and left a symlink in its place, to keep its
11 GB (9.1 GB of picture and video sets) off the local disk. Git does not follow a symlink over a
folder it tracks: all 636 tracked files under bench/ (bench.py, the results, the charts, the seed,
each set's SET.toml) read as deleted. That blocked `just dist` (it refuses a dirty tree) and the
fleet wrapper (it ships HEAD's files only and refused a changed `bench/mpv_ipc.py`). The test rigs
also put their Wayland and IPC sockets in `bench/scratch`, and sshfs cannot hold a socket.

The owner ruled: only the sets go to the NAS. `bench/` is a real folder in the repo again, and only
`bench/images` is a symlink to the NAS copy. Git cannot have a symlink where it tracks files
inside the folder, so the tracked metadata moved out of `bench/images`: each
`bench/images/<set>/SET.toml` is now `bench/sets/<set>.toml`, and the source lists
`SOURCES*.toml` and the sets' README moved beside them. `.gitignore` now ignores `bench/images` as
a whole. The NAS copies of those 17 files were checked equal to git's (sha256) and then removed
there, so the NAS holds only the files themselves.

## Concepts explained
- **A hard link cannot cross filesystems.** A hard link is a second name for the same file on one
  disk. The video suite made its test folders with `os.link` from `bench/images/public-camera`
  into the scratch (no copy, no space). With the sets on the NAS and the scratch on the NVMe, that
  call fails (`EXDEV`). The new `scripts/bench_sets.py` gives each suite a local copy of a set
  under its scratch, made once and kept while each file's size and modification time match: a hard
  link where the set sits on the scratch's own disk (a fleet box, where the shipped set is a real
  folder), a copy where it does not. The parts link from that copy, as before.
- **Timed runs never read the NAS.** `bench.py` already copies a set into its sandbox under
  `bench/scratch` before it times anything, and its gallery copies `many-10k` the same way. The
  suites' local copies do the same for the clips a part plays. `/tmp` was not used: it is a RAM
  disk here, not the NVMe.
- **A set file opened by blik itself.** blik opens a `.toml` with a `files` list as an image set,
  names relative to the toml's folder (T-065). The bench's set tomls now sit in `bench/sets/`, away
  from their files, so `blik bench/sets/public-camera.toml` would list missing files; nothing ran
  blik on the bench's set tomls (the collage suite writes its own SET.toml in its scratch).

## Key files walked
- `bench/sets/` - each set's toml (first, second, files, the videos' sha256) and the SOURCES lists.
- `bench/bench.py` - `resolve_set` reads `bench/sets/<set>.toml`; with `--images DIR` a SET.toml
  inside DIR as before; the manifest records the toml the run read.
- `bench/make-sets.py` - writes `bench/sets/<set>.toml`; the set folders hold only the files now.
- `bench/fetch.py`, `bench/video-bench.py`, `bench/manifest.py`, `scripts/bench-decode.sh` - read
  the lists and tomls from `bench/sets/`.
- `scripts/bench_sets.py` - `stage(name, dest, files)`, the suites' local copy.
- `scripts/video-test.py`, `scripts/strip-test.py` - their pictures and clips from that copy.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the NAS is mounted when a bench run or suite starts. **Would break if:** the mount
  is down: `bench/images` dangles, bench.py stops with "image folder ... missing (the NAS
  mounted?)", the suites stop before a rig starts, and the Rust tests that read public-raw /
  public-camera skip and say so. **DESIGN bet:** D-298.
- **Assumed:** a set's files on the NAS keep their size and mtime unless rebuilt. **Would break
  if:** a file is rewritten in place with the same size within the same second; the suites' copy
  would then go stale. make-sets.py writes new files, so their times change.
- **Assumed:** the fleet wrapper reads the shipped sets over the link at an acceptable cost (it
  hashes and sends public-camera, public-strips and public-videos-1, 1.2 GB). **Would break if:**
  the fleet run's start grows noticeably; then the wrapper ships from the suites' local copy.
- **Assumed:** bench_kit needs no change: its code never reads a set toml, its nights cite
  `bench/images/<set>/<file>` paths, valid through the link, and `--paths bench` ships
  `bench/sets/` with the rest of HEAD's bench files.

## Results (2026-11-11)
- The tree: `git status` empty with `bench/images` a symlink; the dist condition holds (tracked
  files equal HEAD) and `git ls-files` tars 1524 files, 17 of them in `bench/sets/`, none under
  `bench/images/` (run into the scratchpad: `just dist` would overwrite the tagged 0.6.88 tarball).
- The readers through the link: `fetch.py --print-sha256 --only cc0-camera-01.jpg` 0.1 s;
  `make-sets.py --check-next --set public-sizes,public-camera` reads both tomls from bench/sets and
  both nexts differ at fit size; bench.py's `resolve_set` loads public-camera (10 files),
  public-sizes (9) and public-strips (4) from bench/sets/<set>.toml; `just test`'s
  `the_public_raw_set_opens_by_its_previews` read all nine RAW files through the link, none skipped.
- The suites' copy: the first local video-test run copied public-camera's 10 files into
  `bench/scratch/video/sets/`; the next run copied none (size and mtime kept). A cold copy of
  public-strips (4 files, 34 MB) from the NAS took 0.1 s.
- `PARTS=clipzoom just video-test` here: 4 of 5; the Alt++ check FAILs at 2x (each source tile 10
  of 13 edges placed), the same twice and with HEAD~1's script, so not this change: T-247.
- testpc through the fleet wrapper (`PARTS=clipzoom`): 5 of 5, the part 5 s, 36 s by the clock with
  the 47 shipped files (public-camera, public-strips, public-videos-1 and the S22 clips, about 1.2 GB)
  read through the link. There the shipped set is a real folder on the scratch's disk, so the
  suite's copy is hard links; main() stops before a rig when the copy lacks its first picture, and
  the part ran.

## How to verify
```
git status --short                      # empty, bench/images a symlink
ls -l bench/images                      # -> ~/nas/blik_test/bench/images
python -I bench/fetch.py --print-sha256 # reads bench/sets/SOURCES.toml, hashes the files on the NAS
PARTS=clipzoom just video-test          # a local part: the sets staged into bench/scratch/video/sets
```
