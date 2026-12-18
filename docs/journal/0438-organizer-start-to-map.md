# 0438 - The media library organizer's two asks: start to map measured (T-439), the early socket declined (D-392)

- **Date:** 2026-12-18
- **Commits:** `f721b96`, `9b87386` (the events on sway's socket), `d1c8cb4`, `7758ade`, `this commit` (the
  organizer's start replayed)
- **Tier:** 2
- **Decisions:** D-392 (declined: answering on the socket before the window maps); row T-439; bench B-95
- **Done when:** chrome-test `START_BENCH=1` prints blik's start split into its parts with mpv beside it, and runs
  on testpc through the fleet; the organizer's reply names T-439, its measured parts and D-392

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The organizer's bench on testpc (2026-12-14, bench_kit's headless rig, blik 0.6.133) timed its play request to
blik's window at 360 ms, mpv's at 130; after the map blik showed the picture in 15 ms, faster than mpv's 90 to
110. It asked two things.
- **Start to map (T-439, open).** On desktop blik's map was 30 ms headless in T-016 (B-37), so 360 ms on testpc is
  a new picture, not a known cost. Before any cut, the parts: chrome-test gets `START_BENCH=1`, which opens one
  picture nine times with a socket (as the organizer does), each on a fresh home, and splits the time from the
  spawn: to main() (the kernel's exec and the dynamic loader), main() to the toolkit's start (`t_run_native`),
  the toolkit's start to App::new (`t_app_new`: window, GPU, egui), App::new to the first frame with the picture
  (`first-paint`), and the map from sway's `new` window event, with mpv beside it. The fleet passes it to testpc.
- **The socket before the map (D-392, declined).** blik already binds and listens before the toolkit starts, so a
  connect succeeds at once; only the answers wait, because every command acts on the app, which exists from
  App::new. Answering earlier means queueing commands and saying success before they ran, or answering only the
  ones that need no app; the picture would show no sooner either way. The wait is the start to the map, T-439's.

- **The first measure (2026-12-18, testpc, headless rig, nine runs):** blik maps 52 ms after its spawn (52 to 56;
  spawn to main() 4, the toolkit to App::new 40, App::new to the first paint 9), mpv 277. blik's own start is
  not the 360 ms. The organizer starts a viewer otherwise (its internal/mpv): a socket and no file, its flags,
  then 22 setup commands one at a time (observe_property x6, keybind x14, loadlist, set_property
  playlist-pos), and answers its play request after the last reply; its window maps 1.4 ms later. blik runs
  every command on its window thread, so a reply waits for that thread's next turn. The bench now replays
  that start, each reply timed, blik against mpv, once one command at a time and once all in one write.

## Results (B-95, testpc, nine runs each)
- **blik's start is not the gap.** A picture on argv: blik's window maps 52 ms after the spawn, mpv's 277.
- **The organizer's setup is.** Replayed as it sends it, one command at a time, each reply awaited: blik answers
  the 22nd at 150 ms. The first waits 41 ms for App::new; each of the others costs one frame of blik's window
  thread, 5.0 ms here, because blik runs the socket's lines in its frame (up to 256 a frame, `ipc_logic`). mpv
  answers on a thread of its own: 0.0 to 0.5 ms a command after its first at 67 ms. Under the kit's region probe
  a blik frame costs more, which fits the organizer's larger total.
- **Sent at once, the same 22 cost one frame.** One write: blik answers all of them at 45 ms after its spawn,
  before mpv's 69.
- **The organizer's socket poll adds its own grain:** it looks for the socket file every 100 ms; blik's is there
  at 4.6 ms, mpv's at 0.4.
- The cut is therefore the organizer's (standard rule 34: a gap another tool owns is closed in that tool): send
  the setup in one write and read the replies by their request ids, and look for the socket on a finer grain.
  blik keeps its commands on the window thread (D-132): answering them off it would read the app's state from
  another thread, and D-392 declined answering before a command ran.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A window maps on Wayland** when its first buffer is committed: the first frame blik draws is the map, so the
  start to the map holds everything up to that frame, fonts and the first layout included.
- **sway's window events:** sway sends a `new` window event when a window maps. The bench subscribes on sway's
  own socket (`SWAYSOCK`, i3's `i3-ipc` messages: a magic, a length, a type, JSON), waits for sway's success
  reply, then spawns, and stamps each event as it arrives, so the map is an event, not a poll. The first version
  ran `swaymsg -m` and waited for that reply on its output; swaymsg's monitor mode prints no reply, so the first
  run on testpc stopped at once ("did not answer within 5 s").

## Key files walked
- `crates/blik/src/main.rs` - the socket's bind before `run_native`, `Server::start` in the App's creation, the
  `t_run_native` / `t_app_new` / `first-paint` stamps.
- `scripts/chrome-test.py` - `start_bench`; `scripts/fleet-installed-test.sh` - `START_BENCH`, `START_RUNS`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the replay is the organizer's start (its flags, its 22 commands in its order, each awaited).
  **Would break if:** its setup changes (more commands, another order) or it already sends in one write; the
  replay's command list (`setup_commands`) then follows its client.
- **Assumed (and measured false):** the organizer's 360 ms was blik's start. B-95 reads 52 ms.

## How to verify
`SUITES=chrome START_BENCH=1 FORCE_FLEET=1 just installed-test <blik>` prints `start to map, medians of 9: ...`
and `the organizer's start replayed, medians of 9: ...` in its two check lines.
