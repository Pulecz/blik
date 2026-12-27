# bench - the cross-viewer benchmark harness

Measures blik against other image viewers FROM OUTSIDE (a screen probe), so every contender is timed the
same way. Results feed the top-level BENCHMARKS.md. sway / wlroots only (uses swaymsg, grim, /dev/uinput).

## What it measures
- open-to-pixels: process spawn -> the image's content visible on the output. Three stamps per run:
  `open_t_map` (window in the sway tree), `open_t_change` (first probe sample differing from the empty
  workspace), `open_t_image` (content: an off-centre region non-uniform for two samples + a second
  region confirming). Headline = `open_t_image`. The probe pauses from the launch until the window
  is in the sway tree (D-117): its back-to-back screen copies kept sway busy while a Vulkan viewer's
  start waited on it (spike S14, blik +20-60 ms). Open times before 2026-10-09 carry that load and do
  not compare with later ones.
- next-image: key press (a virtual keyboard on /dev/uinput) -> the NEXT image's content on screen.
- idle CPU% + RSS of the viewer sitting still, focused; occluded CPU% on a hidden workspace.
- memory and CPU per open and next (T-123, D-183), read from /proc over the viewer's process tree
  (the pid and its descendants) the moment the probe sees the picture: `open_vmhwm` / `next_vmhwm`
  (VmHWM summed, kB; the peak so far, so next's is never below open's) and `open_cpu_ms` (spawn ->
  picture) / `next_cpu_ms` (key -> picture), CPU time as utime + stime + cutime + cstime in 10 ms
  steps. A child that exited before the read keeps its CPU in its parent and loses its peak.
  Whether a headless run may stand in for DP-1 on these is bench_kit's ruling (T-123's handoff).
- gallery-open (stretch): a 10k-file folder opened in the viewer's thumbnail mode -> first thumbnails.

## Commands
```
just bench-build                                  # blik contender = target/release/blik, the package's features
just bench-decode                                 # every image set decodes headless (T-022)
python bench/bench.py --preflight                 # disk, load, no contenders running, probe false-positive check
python bench/bench.py --calibrate                 # one instrumented run per installed viewer + a screenshot each
python bench/bench.py --quick                     # regression preset: blik + swayimg + qview, ~3 min, tables printed
python bench/bench.py --runs 20 --cold --cold-runs 10 --next --idle --occluded     # the published batch
python bench/plot.py bench/results/<date>-<host>.csv --table bench/results/<date>-<host>-tables.md
```
`bench.py --help` lists every knob. Image sets live in `bench/images/<set>/` (gitignored; on this rig a
symlink to the NAS, D-298), each set's first / second / file list in the tracked `bench/sets/<set>.toml` -
see `bench/sets/README.md`; the scratch is `bench/scratch/` (disposable copies + private viewer configs,
gitignored, on the repo's real local filesystem so file-cold works and the rigs' sockets can exist),
workspace `bench` on the focused output.
Image sets: `--set NAME` picks `bench/images/NAME/`; the default `g80-jpeg` keeps the bare `<date>-<host>`
result names, any other set writes `<date>-<host>-NAME.csv`, its own proof dir, and `plot.py` names the
charts `<metric>-NAME.svg`. `--images DIR --first A --second B` override a set's folder and toml (a
`SET.toml` in DIR is read; any of jpg/png/webp/avif/heic/gif/jxl; names with spaces are fine). A thin fit (a tall screenshot) drops the
probe region from 96 to 64 px automatically. Second set on this rig: `--set pics2 --runs 10 --next`
(tall PNG 1342x11035 -> small PNG; a WebP follows).
`--quick` is the per-feature REGRESSION preset (BENCHMARKS.md "Regression preset"): three viewers, warm
N=10, next + idle/RSS, its own `<date>-<host>-quick.csv` (never mixed into a published batch), and the
open / map / next / RSS tables plus blik's own `--verbose` stamps printed at the end. Run it before a
feature lands; the full batch stays per release. Since S10 (2026-10-07) the idle runs also record
GPU memory: `idle_vram` / `idle_gtt` from the process's `/proc/<pid>/fdinfo` DRM clients (flagged
IMPLAUSIBLE above the card's size - kernel 7.2 reported 923 GiB for an Xwayland client) and
`idle_vram_dev_delta` from the card's sysfs `mem_info_vram_used` around the launch. `--panel-idle` (with `--idle`) samples idle CPU again with blik's folder tree open (`panel_key` in viewers.toml; D-049, T-022). `--gallery` copies `bench/images/many-10k` (10,000 distinct JPEGs) when it exists, else the old 10k hard links of the set's JPEGs. `--zoom` (opt-in,
viewers with a `zoom_key`) times 10 zoom steps on the idle runs; `--viewers-file` takes another viewer
table (spikes/no_gpu/viewers.toml) and `--tag` keeps its CSV apart. Batch time: about 45 minutes for twelve viewers. Hands off the keyboard and mouse while it runs: the
viewers own the display, and a pointer move steals focus (`focus_follows_mouse`), which the focus guard
turns into an invalid run.

## Chunked runs and long-term comparison (journal 0097)
```
python -I bench/chunks.py --status overnight       # what is done / left
python -I bench/chunks.py --run overnight --keep-going --max-wait-min 30   # unattended: record failures, go on
python -I bench/compare.py A.csv -- B.csv          # bench_kit's compare: FLAG over max(5 %, 3 ms) AND the IQR
python -I bench/manifest.py                        # the rig as a run would record it
```
`bench/matrix.toml` names the runs and their chunks; `bench/chunks.py` runs them through bench_kit's
chunk runner (journal 0099). Before each chunk the kit's preflight wants the `performance` governor
(`sudo cpupower frequency-set -g performance`, the owner's), the running kernel's modules installed,
load1 under 1.5 and no process over 25 % of a core (both waited for), DP-1 powered at 3440x1440, no
swayidle or screen locker, and no contender already running. `--rig headless` chunks skip the display
checks. Compare steps write PASS / FAIL into `bench/results/RUN.verdict.md`. Every bench.py run
now writes `<csv stem>.manifest.json` + `.packages.txt` (not in the public copy) beside its CSV: kernels, governor,
RAM / swap / load / temperatures, GPU drivers, open windows per app, blik's git state and binary
hash, the bench files' hashes, every package. `compare.py` diffs two manifests too.

Headless or DP-1 (bench_kit:D-040, the kit's O-1 closed 2026-10-13 after parity runs 2 and 3):
- **A `--rig headless` number may stand in for DP-1**, and be published from the gated
  profile (bench_kit:D-011), for blik's 12 internal timers (`blik_t_*`, `blik_decode_ms`,
  `blik_scale_ms`, `blik_upload_ms`), idle CPU / GTT / VRAM and `probe_delta_internal`.
- **Idle RSS and the four screen times** (`open_t_map`, `open_t_image`, `open_t_change`,
  `next_t_image`) come from DP-1 only.

## Fairness rules the driver enforces
- Every viewer: private XDG_CONFIG_HOME / CACHE / DATA / STATE under the scratch (XnViewMP gets a private
  HOME because it ignores XDG); seeds in `seed/<viewer>/` only skip first-run wizards, update checks and
  the browser start. Run 0 is recorded as `first-run` and excluded from the headline.
- Same geometry: an empty workspace, the lone window tiled to the whole workspace from its first configure
  (no fullscreen resize path). Same scaling: fit-to-window per `viewers.toml` args.
- Same images: disposable copies rebuilt from `bench/images/<set>/` into `bench/scratch/img-<set>/` at
  every invocation. The harness NEVER changes file permissions (the 0444/0555 copies of 2026-08-29 broke
  the owner's own `--calibrate` as soon as the source folder gained files). Safety against a stray
  Delete inside a viewer: after every viewer run the copy is compared with its manifest (name, size,
  mtime); any deletion / rename / rewrite / extra file marks that run `valid=no` with the note
  `sandbox drift`, rebuilds the copy, and the batch goes on. `rmtree` only ever runs on a path under
  `bench/scratch/` next to the `.blik-bench-sandbox` sentinel.
- Round-robin across viewers so drift is shared; load gate (1-min load < 2); versions from `pacman -Q`;
  kernel / sway / mesa / governor recorded in the CSV header.
- Same CPUs (D-116): `--cpus big` (the default) pins every contender, on both rigs, to the CCD with the
  larger L3 (CPUs 0-7, 16-23 on the 9950X3D); `small` to the other one; `all` pins nothing, which is
  what a user sees, and every batch has one such blik chunk. The set is read back from each started
  process (a mismatch stops the batch) and recorded in the CSV header and the manifest
  (`contender_cpus`). The driver and its probes are not pinned. Runs before 2026-10-09 were unpinned.
- The probe's own latency is measured, not guessed: blik prints `first-paint unix_ms=` under `--verbose`,
  the harness logs `probe_delta_internal` = external detection minus that stamp.
- Warm = file read once before spawn; file-cold = `dd iflag=nocache` on the two images + `fincore` check;
  full-cold = owner-assisted (`--full-cold` prints the drop_caches sudo line and waits; with
  `--full-cold-sudo`, the owner's own run only, bench.py runs that sudo line itself before each run,
  sudo asking in the owner's terminal). On testpc sudo asks for the password since the end of 2026-12 (exarch:D-266), and
  again when it has forgotten it (5 minutes by default): such a run cannot be left alone there overnight; exarch can allow
  that one command if it has to. Since T-145 every full-cold run starts with an empty
  XDG_CACHE_HOME, so the GPU's shader cache (mesa's, under it) is cold too.
- `--probe-trace` (T-152): every probe sample of every run, as (ms after the spawn, capture ms,
  region mean), and the next key's time, one JSON line per run in `<csv>.probe.jsonl`: whether a
  change was missed because the viewer never drew or because the probe was not looking.
- `--riffle` (T-146, DESIGN 23; use `--set public-riffle`, 200 distinct JPEGs): on every warm run the
  next key is held 10 s, then 3 s to settle: `riffle_pps` (probe changes a second during the hold, the
  probe's sample time in the note), `riffle_keys` / `riffle_skipped` (from sway's repeat_delay and
  repeat_rate for the bench's keyboard), `riffle_late` and `riffle_gap_p95_ms`, `riffle_settle_ms`,
  `riffle_vmhwm_kb` growth, `riffle_cpu_ms`; blik also `riffle_shown_blik` (its own `showing` lines).
  T-175: each riffle also appends one JSON line to `<csv>.riffle.jsonl`, numbers only: the probe's
  change times (ms after key down) for every viewer, and for blik its `landed` decodes (ms after key
  down, center = the picture on screen, so a read-ahead miss, ok, decode_ms) and its `showing` lines
  in order (place in the list, decode / scale / upload ms; the location is never kept).
- `--lut` (T-167, blik only, the kit's rig keyboard): on every warm run shift+l with an inverting
  17-point LUT, on the fit copy and after one `=` (the full decode): `lut_fit_ms` / `lut_zoom_ms` key ->
  the inverted picture on screen, and blik's own `lut` stamps of that press (`..._stamp1_ms`,
  `..._stamp2_ms` when the full decode lands later and gets the LUT again).
- `--cull` (T-067 part 3, DESIGN 33; viewers with a `cull_cmd` in viewers.toml: blik): on every warm
  run the viewer starts with a config of the driver's (the seed's plus `cull_config`: blik's `[cull]
  arm_on_start = true` and `[targets] 1` = an empty folder under the scratch, on its filesystem, so
  the move is a rename) and the cull key (`1`) is pressed on picture 1: `cull_moved_ms` key -> the
  file gone from the folder and in the target (the driver polls both names every ms),
  `cull_t_image` key -> the next picture on screen (the probe), `cull_cpu_ms`. The driver moves
  the file back at once, before the sandbox's integrity check. A run of its own: never with
  `--next` or `--riffle` (picture 1 leaves the folder).
- The reach launch (T-435, bench_kit.reach): a batch with `--next`, `--riffle` or `--cull` first
  starts each viewer once (condition `reach`, run 0) and sends each key it times once, with the
  picture still: `reach_next` / `reach_cull` is the ms to the first changed capture, or an invalid
  row `MISSING` (no change within 1 s), `not still`, `ended` or `not sent` (focus elsewhere). A timed
  cell of a key that did not reach the viewer carries `reach: <key> <state>`. `--reach-only` stops
  after the reach launch; `--reach-key KEY` (with `--reach-only`) sends KEY instead of the viewer's
  own, the check of the check: a key that does nothing must read MISSING.

## Safety
- A probe grab that times out (grim gave no frame within 2 s) is tried once more after 1 s; a second
  timeout ends only that run, recorded as one `open_t_map` row with valid=no and the reason "run
  lost: ...", and the batch goes on (T-174: on z20 one timeout had ended B-46's and B-48's batches).
- Never sends q / Esc / Delete / Enter, and a digit only in a `--cull` run (to a target folder
  under the scratch the driver wrote into the viewer's config); every run ends with SIGTERM then SIGKILL to the viewer's
  whole process group (each viewer starts in its own session, so wrappers such as `/usr/bin/imv` and forked
  helpers die with it); then stragglers PROVEN ours - every contender's environment carries the batch's
  `BLIK_BENCH_TOKEN`, and only processes whose `/proc/<pid>/environ` holds it are swept. NEVER by name
  (2026-10-08: unda's `pkill -x foot` closed every terminal of the owner; `just docs-check` fails on
  any kill by name in tracked code, the standard's check 11, rule 25). The owner's own copy of a contender is detected and refused before a
  batch, never killed; the owner's foot and claude pids are recorded before a batch and checked alive after
  it (`owner_canaries` in the manifest). Then the driver waits (<= 2 s) until sway shows no window for the
  pid, because a lingering surface would tile the next viewer beside it.
- Never stalls (earned 2026-09-01: two `--calibrate` runs needed hand kills and one froze for minutes):
  the window and image waits abort the moment the viewer process exits (one relaunch, recorded in the
  note); `--calibrate` limits are 15 s to a picture and 8 s for the next key, the batch keeps 60 s for
  cold / first runs and 10 s for next; the bench workspace must be EMPTY before every launch - stray
  contenders are killed by name, anything else stays (it is the owner's) and marks the run `valid=no`
  with `stray window before launch`.
- Every key is preceded by a focus assertion (focused sway node pid == viewer pid); no match = no key.
- Refuses to start while any contender is already running (single-instance handoff would time a no-op).
- Restores the previous workspace on exit.

## Rig gotchas (earned)
- wtype's virtual keyboard ships its OWN keymap; clients that read the keymap once (swayimg, winit-0.28
  X11 apps like oculante 0.9.2) then misread every key. python-evdev + /dev/uinput (user in group
  `input`) is a real keyboard: works for all six.
- `/usr/bin/imv` on Arch may be renameutils' interactive-move, not the viewer: the driver requires the
  pacman package, not just a binary of that name.
- oculante 0.9.2 aborts on native Wayland here (`unknown opcode 0 for wl_shm`): run under Xwayland
  (`WINIT_UNIX_BACKEND=x11`), stated in its note.
- swayimg 5.5 with a single file argument has a one-image list; `swayimg.imagelist.adjacent=true` via `-e`.
- XnViewMP `--help` opens the GUI; versions come from pacman. `swayimg -v` is `--viewer` (segfaults with no
  file), `-V` is the version. Its `startBrowser` / `oneInstance` /
  `updater` / `survey` keys live in `[Start]`.
- grim costs 11-26 ms per 96x96 sample on this rig (one compositor frame + process spawn); the period
  and its max are logged with every detection. A frame-exact `wlr-screencopy` probe is the upgrade
  path if a metric's median ever drops under ~5x the period.
- New windows may open on the other output when one is attached; the driver switches to the workspace
  on the FOCUSED output first.
- The detector assumes the image fills the lone window, so every viewer must be started in an image-only,
  fit-to-window mode: Geeqie opens with browser panes and the image in a side pane -> `geeqie -f`
  (fullscreen, image only); qView resizes its window to the image and paints that surface top-left of
  the tiled window until a resize event -> seed `windowresizemode=0` (and `firstlaunch=true`, which in
  qView's config means "the welcome dialog was already shown" - `false` opens it as a second toplevel that
  tiles beside the image). Anything else needs the same treatment, not a smarter detector.
- A single file argument is a ONE-image list for imv, pqiv and nsxiv (titles said `[1/1]`), so the next key
  did nothing and the 2026-08-29 "imv took `]` in one run of three / pqiv, nsxiv changed 4-17 s later" was
  the harness waiting on a no-op plus the owner's hand kills. Fix per viewer: `imv -n FILE DIR`,
  `pqiv --browse`, `nsxiv -n INDEX DIR` (`{index}` placeholder); feh already used `--start-at FILE DIR`.
  Calibrate 2026-09-01 after the fix: imv 75 ms, pqiv 39, nsxiv 107, geeqie 129, qView 30 for next.
- `{index}` (nsxiv `-n`) is the file's position under the user's LOCALE collation (`strcoll`, what nsxiv
  sorts with), not bytewise order: under en_CA "bafk...webp" sorts before "Screenshot...png", bytewise it
  is the reverse, and the first pics2 batch opened the WebP in nsxiv (rows marked invalid, re-run).
- Viewers that do NOT upscale a small image (imv, qView, oculante, feh) can advance without the probe
  seeing it when the next image is smaller than the window: the region chosen for the first image can
  land on a flat patch of the second at 1:1 (pics2: stddev 6-8 under a threshold of 8). SUPERSEDED
  2026-10-09 (D-120, journal 0113): the squares are now scored on image 2 too (fitted and 1:1, the
  picture moved down by a viewer's bars); a failed detection saves `proof/fail-*.jpg` to read. From
  2026-10-11 also inside a viewer's own chrome, 122 px above and 28 px below the picture (D-123, journal
  0116; XnViewMP's next on 50 -> 60 MP had a probe square on a flat patch there).

## T-067: headless measurements (journal 0134)
Drivers beside `bench.py`, each in bench_kit's headless sway or with no display at all, so they
need no hands-off window; each holds the timed mark and records bench_kit's disturbance monitor.
- **Part 5, IPC (`bench/ipc_time.py`, `--selftest` = 1 round):** blik against mpv, each started
  the way the media library organizer starts it (its `internal/mpv/mpv.go`: blik with the socket and
  `--image-display-duration=inf`; mpv with the socket, `--idle`, `--force-window`,
  `--keep-open`, `--load-unsafe-playlists` and the same duration) plus `--verbose` for blik and
  `--no-config` for mpv. A fresh process per round, the order alternating; the organizer's four
  `observe_property` calls, then `loadlist FILE replace` and 5 x `playlist-next` 0.4 s apart,
  over the owner's 10 camera JPEGs of `images/g80-jpeg` (only read). Two clocks, both from the moment the
  command left the driver (blik never times from a launch line, the organizer's D-108):
  - `screen_ms`: the first grim sample of a 96 px region at the output's centre whose mean
    absolute gray difference to the sample before the command exceeds 8. It reads up to one
    capture late; `capture_ms` (about 10 ms headless) is recorded per step;
  - `self_ms`: blik's `blik: showing` line (printed in the frame its texture uploads); mpv's
    `playback-restart` event. They are each program's own word, not the same instant.
  Results: `results/<date>-t067-ipc.csv` + `.manifest.json`.
- **Part 2, CLI batch (`bench/cli_batch.py`, `--selftest` = 1 run of each task):** bench_kit's
  `cmdbench`, 3 runs round-robin, wall / CPU / peak RSS of the process tree, plus `out_bytes`
  from a verify hook that counts the outputs and decodes each (`magick identify`). Tasks:
  shrink to 2048 px JPEG q85 (blik shrink / magick mogrify / vipsthumbnail), WebP q80 (blik
  convert / magick), AVIF q70 from 2048 px copies (blik convert, rav1e / magick, libheif),
  lossless JPEG optimisation (blik optimize / jpegoptim), PNG at oxipng level 2 (blik optimize
  / oxipng), the rename dry run (blik rename / exiftool `-TestName<DateTimeOriginal`), dupes
  (blik alone: czkawka_cli is AUR only). Each tool keeps its own parallelism (blik 4 files at
  once; magick, vipsthumbnail, jpegoptim, exiftool one at a time). Every task works on copies
  under `scratch/t067-cli`; the originals' names, sizes and times are compared before and after
  and a change fails the run (2026-10-12: a wrong exiftool flag renamed g80-jpeg, journal 0134).
  Results: `results/<date>-t067-cli-<task>.csv` + manifest + packages.
- **Part 4, the NAS (`bench.py --nas DIR`, `--selftest-nas`; D-357):** the same open / next /
  grid runs as any set, with the set's disposable copies and the gallery folder under DIR, a
  folder on the NAS (here /mnt/nas, sshfs from the file server) instead of the
  local scratch; the XDG dirs, the rig and the logs stay local. DIR gets the bench's sentinel, and
  the delete guard takes a folder only under a root with it, the scratch or DIR (the selftest:
  seven cases). `file-cold` drops this PC's page cache for the two pictures (`dd iflag=nocache`);
  the NAS's own cache stays warm, so a cold row is "this PC has not read it", never "the disks
  spin". Rows carry `-nas` in their file names and `images_on` in the manifest. Compared against
  the same set from the local disk.

## Files
`bench.py` driver + probe + injector; `viewers.toml` contenders; `plot.py` charts + tables; `seed/`
private configs; `results/<date>-<host>.csv` (committed) + `results/<date>-<host>/proof/*.jpg` and
`results/calib-*.jpg` (ignored); `charts/*.svg` + `charts/proof-*.jpg` (committed, referenced by
BENCHMARKS.md).
