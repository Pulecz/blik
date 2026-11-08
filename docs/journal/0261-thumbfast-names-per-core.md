# 0261 - Each libmpv core its own thumbfast names: the tiles no longer share one thumbnail file

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-254
- **Done when:** T-202's: the collision shown headless first (real thumbfast in a scratch mpv
  dir, `blik --tiles` on 2 clips: helpers on one socket); each core then gets its own
  `thumbfast-socket` / `thumbfast-thumbnail` unless the config or profile names them; the
  same rerun gives one socket per tile; a unit test for the key check; a case in `just
  video-test`

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
a media library organizer reported a blik crash (SIGBUS, 2026-11-07) inside libmpv's `overlay-add`, the command an
mpv script uses to put a picture from a file over the video. thumbfast, the seek-bar
thumbnail script in the owner's `[a media library organizer]` profile, makes those pictures: it starts a hidden
helper mpv that writes each thumbnail into a file, and its own core shows that file with
`overlay-add`. It names the helper's control socket and the file after the process id.

mpv is one player per process, so for mpv the name is unique. blik's tiles window runs one
libmpv core per tile in one process. Every tile loaded thumbfast, every thumbfast took the
same pid, and so every tile's helper wrote the same file. A helper that truncates the file
while another core's `overlay-add` is reading it from memory is a SIGBUS of the crash's
shape.

**Shown before the fix**, headless: a copy of the owner's thumbfast in a scratch mpv folder,
a profile that loads it with `spawn_first` (the helper starts with the file), `blik --tiles`
on two clips. blik's children were two helper mpvs, both with
`--scripts=/tmp/thumbfast<pid>.run` and `--o=/tmp/thumbfast.out<pid>`: one socket, one
output file for two tiles.

**The fix (D-254):** blik counts the libmpv cores it starts with the mpv folder and gives core
N `thumbfast-socket=/tmp/thumbfast-blikN-` and `thumbfast-thumbnail=/tmp/thumbfast.out-blikN-`
(thumbfast appends the pid to both). They are set before the core starts, so a script in the
folder's `scripts/` reads them at its own start. After `apply-profile` they are added again
if the profile's `script-opts=` replaced them, before blik loads the profile's scripts. A key
the config or the profile names itself keeps its value. **After the fix**, the same run: two
helpers, `thumbfast-blik1-<pid>` and `thumbfast-blik2-<pid>`, two output files.

That this was a media library organizer's crash is still not shown (the crash itself needs a hover in two tiles at
once); the shared file it needs is gone.

**Found on the way (T-204, opened, S).** blik has no handler for SIGTERM: the process ends at
once, its libmpv cores never shut down, and a script's `shutdown` never runs. thumbfast's
quits its helper and removes its files, so after a SIGTERM the helpers stay: 6 helper mpvs
and their /tmp files outlived the 2-tile run (the test removed them by their names, which
carry the recorded pid). A clean quit leaves none: `quit` over the socket ended blik with rc
0, 0 helpers and 0 files left. a media library organizer ends a player with `quit` and kills only on its error
paths, so the leak is rare there; mpv itself treats SIGTERM as quit, and T-204 does the same.

## Concepts explained
- **`script-opts`:** mpv's one option that carries settings for scripts, `name-key=value`
  pairs between commas. A script reads its own keys when it starts (thumbfast's `socket`
  and `thumbnail` are `thumbfast-socket`, `thumbfast-thumbnail`). `-append` adds or replaces
  one pair; a plain `script-opts=` replaces the whole list, which is why blik checks again
  after the profile.
- **A process-wide counter:** a `static AtomicUsize`, a number every thread may add to safely;
  each new core takes the next value, so two tiles never get the same names.

## Key files walked
- `crates/blik/src/video.rs` - `CORES`, `thumbfast_names`, `missing_opts`; `Video::new` (before
  `mpv_initialize`) and `Partial::apply_profile` (after the profile); the unit test
  `thumbfast_names_differ_per_core_and_yield_to_the_profile`.
- `scripts/video-test.py` - `thumbnames_part` (`PARTS=thumbnames`, in the default set).

## Measured
- `PARTS=thumbnames just video-test` 3/3 (1 s): a `scripts/` script and a profile's script
  each read two sockets and two thumbnails in two tiles; a profile's own socket stays, the
  thumbnails stay two.
- The scratch proof above, before and after (not committed: it runs the owner's copy of
  thumbfast, a third-party script).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the shared file was the SIGBUS. **Would break if:** a media library organizer sees the crash again
  on 0.6.72 in one-window mode; then libmpv's own log (T-203) is the next lead.
  **DESIGN bet:** D-254.
- **Assumed:** a `script-opts=` in mpv.conf (not a profile) is rare: it would replace blik's
  names before the `scripts/` scripts start, and they would share again. Written in D-254.
- **Assumed:** the owner's thumbfast guardian (mpv_tweaking's `config/thumbfast-helper`, its
  D-033) still covers a blik crash. **Would break if:** as now: it stops the helper by the
  pid, unchanged, but removes the files by thumbfast's default names only, so blik's
  `-blikN-` files stay after a crash. Asked of mpv_tweaking (handoff 2026-11-08, rewritten with
  its 2026-10-17 asks).
- **Assumed:** no other script the owner runs keys its files by the pid. **Would break if:**
  one does; it needs its own names the same way.

## mpv_tweaking's answer (its handoff of 2026-11-08, applied after 0.6.72's tag)
- **The guardian removes blik's per-core files** (mpv_tweaking 97a4b44, mpv_tweaking:D-033
  amended): `config/thumbfast-helper` now also removes `/tmp/thumbfast-blik*-<pid>` and
  `/tmp/thumbfast.out-blik*-<pid>` (and their `.run` / `.bgra` / `.tmp`); its `make
  config-test` removed 15 own files and kept 4 decoys. Live for a media library organizer at once: the `[a media library organizer]`
  profile names the wrapper by its absolute path. Nothing to change in blik.
- **HDR under blik's render path** (the 2026-10-17 ask, from mpv 0.41's source, nothing
  rendered): blik's libmpv renders through vo=gpu's shaders, not gpu-next's. The likely cause of
  a darker HDR picture is peak detection: vo=gpu drops it quietly (log level v, "Disabling HDR
  peak computation") unless the GL context has compute shaders and SSBOs (GLSL 4.20+, not GLES),
  and then tone maps from the mastering peak. Their proposal for `~/.config/blik/mpv/mpv.conf`:
  `hdr-compute-peak=yes` (the message then comes as a warning) and nothing else until a
  side-by-side. UNVERIFIED for blik's glow context: T-206 reads it from `--log-file` (D-255).
- **The `[a media library organizer]` profile inside blik, line by line:** nothing breaks. Two notes: each tile whose
  seekbar is hovered starts its own thumbfast helper, 55-60 MB while it lives
  (mpv_tweaking:B-2, the profile's `quit_after_inactivity=60`); uosc's icons need `~~/fonts`,
  which a blik config folder of its own lacks (a media library organizer passes the owner's `~/.config/mpv`, which has
  them).
- **A grid plugin for mpv:** none fits (occivink/mpv-gallery-view keeps its thumbnails in
  `~/.cache` and never deletes one, mpv_tweaking:D-009); blik's own grid stays the answer.

## How to verify
- `PARTS=thumbnames just video-test`; `cargo test -p blik thumbfast_names`.
- With the owner's thumbfast: two tiles, hover each seek bar; `ls /tmp/thumbfast*` shows a
  `-blik1-` and a `-blik2-` set (H-110).
