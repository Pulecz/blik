# 0370 - The right click after mpv 0.42: mpv's menu in normal mode, a pause in a media library organizer mode

- **Date:** 2026-11-20
- **Commits:** this entry's commit (T-346)
- **Tier:** 2
- **Decisions:** D-337
- **Done when:** a unit test of the mapping by key profile; video-test's right-click check split (normal:
  the menu opens; `--keys=mpv`: pause), a picture route under `--keys=mpv` (right: the slideshow paused;
  middle: the previous picture), both on the package

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik hands the mouse buttons on a video to mpv as they are (D-180). Two things changed underneath that:
- mpv 0.41's default input.conf had `MBTN_RIGHT cycle pause`;
- mpv 0.42's binds the right click to its new context menu (`script-binding select/context-menu`).

So since this morning's update a right click on a video opens mpv's menu and pauses nothing. The owner
ruled it as D-337:
- **Normal mode** follows mpv: the menu.
- **a media library organizer mode** keeps the pause. a media library organizer mode is `--keys=mpv`, which a media library organizer always passes, to the window and
  to each tile helper. There a right click pauses a video or a tile (`cycle pause`, as mpv 0.41 did) and
  a picture's slideshow (what space does in that profile). A middle click on a picture is the previous
  file, because the right button is taken.
- Pictures in normal mode keep left = next, right = previous (`[mouse] click_navigates`).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A pure mapping in blik-core.** `picture_click` and `video_click_pauses` take the key profile and a
  button and say what happens. They know nothing of egui, so a unit test covers every case. The window
  code only turns egui's button into blik-core's `MouseButton` and runs the answer. There are three
  places: the picture, the video, and a tile of the tiles window.
- **The keymap remembers its profile.** `--keys=mpv` was only a set of key lines laid over the config's
  tables. The mouse needs to know the profile too, so `apply_profile` now records it and `profile()`
  reads it back. A tiles window started by a tile helper inherits `--keys` (`window_args`), so the
  window that receives the clicks knows a media library organizer mode as well.
- **A press, not a release.** mpv's bindings act on the button going down. blik sends `cycle pause` on
  the press and sends no `MBTN_RIGHT` at all, neither down nor up, so mpv never sees half a click.

## Key files walked
- `crates/blik-core/src/input.rs` - `MouseButton`, `picture_click`, `video_click_pauses`,
  `Keymap::profile`; the help's pointer line says both behaviours.
- `crates/blik/src/main.rs` - the picture's click block, the video's pointer forward, `mouse_button`.
- `crates/blik/src/video_tiles.rs` - a tile's pointer forward.
- `crates/blik/src/video.rs` - `Video::cycle_pause`, off the window thread like every call (T-192).
- `scripts/video-test.py`:
  - `keys`: on mpv 0.42 a right click opens the menu (`user-data/mpv/context-menu/open`, which mpv
    0.42's context_menu.lua sets) and Esc to the core closes it; on 0.41 the old pause check;
  - `mpvkeys`: the video's pause, the picture's slideshow pause and the middle click back;
  - `tileleave`: a tile's pause under `--keys=mpv`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer starts every blik it drives with `--keys=mpv` (../a media library organizer/internal/mpv/mpv.go:541,
  `blikArgs`, which `blikTileArgs` appends). **Would break if:** a media library organizer drops the flag for some list; that
  list's right click would open mpv's menu. **DESIGN bet:** D-337, D-154.
- **Assumed:** mpv's context menu draws inside blik's libmpv video, since mpv's built-in scripts load
  there. **Would break if:** the `keys` part's menu check FAILs on 0.42; the menu then needs
  `load-select` / `load-context-menu` checked. **DESIGN bet:** D-180.
- **Assumed:** `user-data/mpv/context-menu/open` stays mpv's flag for an open menu. **Would break if:**
  a later mpv renames it; the check would FAIL loudly, not pass falsely. **DESIGN bet:** D-337.

## How to verify
- `cargo test -p blik-core --features heif,libwebp,wasm mouse_clicks_by_key_profile`.
- `PARTS=keys,mpvkeys,tileleave just video-test` (on testpc while this PC is busy).
- The owner's h158.sh steps on the 0.6.113 package.
