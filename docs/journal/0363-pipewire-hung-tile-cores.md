# 0363 - A tile's core that never drew: libmpv's pipewire audio start with no PipeWire server (T-318)

- **Date:** 2026-11-15
- **Commits:** (this commit)
- **Tier:** 2 (T-318's done-when, ruled with D-325)
- **Decisions:** D-326 (the cores leave pipewire out of their `ao` list when no PipeWire server
  answers); D-180 (mpv's config in blik's own folder, still read after blik's options)
- **Done when:** T-318's line: the cause placed with its evidence, fixed or a written limit; a
  suite check waits for `blik: tile N first video frame` of every tile in the clip screens and
  tiles parts; 20 runs of the tiles and clip screens with no miss

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
In the headless rig the UI audit's shots (journal 0358) sometimes showed a tile that stayed
black: its libmpv core never reported a video, so blik never made it a texture. The clip
compare's barrier then held the other clips at frame 0 too.

The hunt ran on testpc: 20 runs of `--tiles` (three clips) and `--clip-screens`, each core
logging to its own file (`--log-file`, D-255), each run waiting 15 s for every tile's first
video frame. The misses came to 7 of 40, then 6 of 40 on a second hunt. Every miss told the
same story. The missing core's log stops in the middle of its audio start, right after:

    [ao/pipewire] Could not connect to context '(null)': Host is down

The rig runs no PipeWire server, so every core in it fails to connect, and a healthy core
logs `Trying audio driver 'pulse'` a millisecond later and goes on. In a miss that next line
never comes. The core is stuck inside libmpv's pipewire driver while it cleans up after the
failed connect. That cleanup, from mpv 0.41's `audio/out/ao_pipewire.c`, runs
`pw_context_destroy` with the pipewire thread loop locked, then `pw_thread_loop_stop`,
`pw_thread_loop_destroy` and `pw_deinit`. `pw_deinit` tears down state that all cores of one
process share. The three cores of a tiles window start within a few milliseconds of each
other, and about one start in six hung there.

The arm that placed it: the same 20 runs with blik's mpv.conf saying
`ao=pulse,alsa,jack,openal,sdl,sndio` (the same chain with pipewire left out). That gave 0
misses in 40, against 13 in 80 with pipewire in the chain. At 13 in 80, forty clean runs by
luck is about 0.1 %. Which pipewire call blocks is not placed: the stuck thread was never
backtraced (T-324).

The fix (D-326) leaves pipewire out only where it cannot work. Before a core starts, blik
asks once per process whether a PipeWire server answers where a PipeWire client would look:
- the socket name is `PIPEWIRE_REMOTE`, else `pipewire-0`;
- the folder is the first set of `PIPEWIRE_RUNTIME_DIR`, `XDG_RUNTIME_DIR` and `USERPROFILE`,
  then `/run/pipewire`;
- the rule is read from pipewire's own `local-socket.c`, not its docs.

If nothing answers, the core gets mpv's own driver list without pipewire. A desktop with
PipeWire running, like the owner's, keeps mpv's list untouched; the verbose core line now says
which list a core took (`ao mpv's` or the list).

A second defect showed in the misses: blik's own quit waited on the stuck core for good. q
and then SIGTERM closed the other tiles, and blik hung until the hunt killed it 5 s later.
D-326 removes the trigger seen, but any core stuck in libmpv would hold the exit the same
way: T-323.

The video suite's tiles part (6 tiles) and clip-screens part (3 tiles) now wait for every
tile's `first video frame` line. Until now they checked only labels and plates, so a black
tile passed.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`OnceLock`:** a value worked out the first time it is asked for, then kept for the
  process's life. blik's PipeWire question is asked by the first core and answered from the
  lock for every later one, so a page of tiles costs one probe.
- **A Unix socket probe:** a server such as PipeWire listens on a file of type socket.
  `UnixStream::connect` succeeds only while a process listens on it. A socket file left
  behind by a crashed server refuses the connect, which is why blik connects rather than
  checking that the file exists (one of the unit tests binds a socket, drops the server and
  checks that the leftover file no longer answers).
- **Options before the config:** libmpv reads mpv.conf inside `mpv_initialize`, setting each
  entry "as if mpv_set_option_string() is called". An option blik sets before that is a
  default the user's file can still change.

## Key files walked
- `crates/blik/src/video.rs`:
  - `pipewire_down`, `pipewire_sockets` and `any_answers`: the probe;
  - `AO_WITHOUT_PIPEWIRE`: the list;
  - `Video::new`: where the list goes in, before `config-dir`.
- `scripts/video-test.py` - `tiles_drawn`, and the two checks in `tiles_part` and
  `clipscreens_part`.
- The hunt (`t318-hunt.py`, a scratch script, not kept) and its logs, read on this PC from
  testpc's fetch.

## Measured
- Hunt 1 (0.6.109, testpc, 1280x720): tiles 4 of 20 missed, clip-screens 2 of 20; hunt 0
  (the same build, logs not fetched) 5 and 2. Six misses read: in every one the missing
  core's own log ends at the pipewire line above (0.036-0.067 s after its start); the
  others' logs go on to their close.
- The arm (`ao` without pipewire in mpv.conf): 0 of 20 for each case, every tile drawn in
  0.4 s.
- 0.6.110's package (2026-11-15): the hunt's 20 runs with no `ao` arm, 0 misses in 40 (tiles 20, clip
  screens 20). H-153 on the owner's desktop: CHECK ok, 3 tiles opened and drew, the cores kept mpv's own
  list (`ao mpv's`), answers y y; its route and a second order replayed headless on testpc, CHECK ok, the
  cores on the list without pipewire. installed-test on this PC: 342 of 343, collageload's frame gaps 36.8 ms
  of 936 frames with foreign builds running (bar 33 ms); alone on a quiet box it PASSed. Tagged v0.6.110.
- `just test` on this commit: every test passed. It took 16 min, because the RAW test read
  nine files of bench/images on the NAS at a crawl (927.77 s; T-325).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** where no PipeWire server answers, the pipewire driver could only fail, so
  leaving it out costs no sound. **Would break if:** a PipeWire that starts by socket
  activation after blik's first probe; the cores then keep the list without pipewire for
  that blik's life, and go through pulse (pipewire-pulse) or ALSA instead. **DESIGN bet:**
  D-326.
- **Assumed:** the hang needs the failed connect. **Would break if:** a server that is up but
  has no audio sinks hangs a core too. mpv 0.41 takes the same cleanup there
  (`session_has_sinks`), and blik's probe says "up" and keeps pipewire. T-324's backtrace
  would tell.
- **Assumed:** mpv's driver names stay as in 0.41. **Would break if:** a later mpv renames
  one: that name is then skipped quietly and one fallback driver goes missing; the unit test
  pins today's list.

## How to verify
- `cargo test -p blik --features heif,libwebp,wasm -- video::tests` - the three probe tests.
- `PARTS=tiles,clipscreens just video-test` - every tile's first frame (the rig has no
  PipeWire, so this runs the branch without pipewire).
- `blik --verbose --tiles A.mkv B.mkv` on a desktop with PipeWire: each `blik: video core up`
  line ends its brackets with `ao mpv's`.
