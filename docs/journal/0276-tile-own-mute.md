# 0276 - A tile's own mute holds across focus moves

- **Date:** 2026-11-10
- **Commits:** (this) the fix, `PARTS=mute`; c04ffb2 the digest's mute lines
- **Tier:** 2
- **Decisions:** D-269
- **Done when:** headless `PARTS=mute just video-test`, one video and two tiles, with blik's
  defaults and with uosc + thumbfast: after m a click on the seekbar leaves the video muted; in
  tiles a tile muted with m stays muted through a focus move away and back, and a tile never muted
  still gets the sound when focused; it FAILs on 0.6.79 and PASSes on the fix (T-223).

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's note on H-119: "I muted and after clicking seekbar it unmuted". In the tiles window
with `tile_sound = "focused"` (the default) only the focused tile has the sound: when the focus
moves, blik mutes every other tile and sets the focused one's `mute` to "no". That "no" threw away
an m the user had pressed in that tile. A click on the other tile's seekbar moves the focus there
(its video gets the sound); the next click back gives the first tile its sound again, though the
user had muted it. The owner ruled it a bug: "per-tile mute must work" (D-269).

Now blik remembers each tile's own mute: while a tile has the sound, its mute as libmpv reports it
is the user's (m, or uosc's mute button); when the focus leaves, blik mutes it; when the focus
returns, blik sets the remembered value, not "no". View tiles do the same. `tile_sound = "all"`
still leaves every tile's mute alone.

The owner also saw it with one video alone (run c of H-119). That did not reproduce: on a single
video, with blik's defaults and with uosc + thumbfast (as a media library organizer's profile adds them), m then a click
on the seekbar seeks and the video stays muted, on 0.6.79 too. Run c's own log agrees: mpv's
`mute` changed once in the whole run, by the m. The digest now prints each mute, volume, pause and
fullscreen change with its time (c04ffb2), so the owner's next play shows when and in which file
the sound came back, if it does.

## Concepts explained
- **Mirror, not ask.** The window thread may never wait on a libmpv core (D-243), so blik does not
  ask the core "are you muted?". The core's event thread already tells blik about `pause` and
  `fullscreen` whenever they change (`mpv_observe_property`); `mute` is now one more of those, kept
  in an atomic the window reads every frame (`Video::muted`).
- **A lagging echo.** When blik itself sets `mute`, libmpv's event saying so arrives a few
  milliseconds later. Until then the mirror still holds the old value, and reading it as the user's
  choice would undo blik's own set. `OwnMute` keeps blik's last set as "sent" and ignores the
  mirror until the mirror agrees with it; only after that is a change the user's.

## Key files walked
- `crates/blik/src/video.rs` - `MUTE_ID` and `Mirror::mute`, `Video::muted`, `OwnMute` (`follow`
  while the tile has the sound, `set` when blik sets it) and its unit test.
- `crates/blik/src/video_tiles.rs` - each `Tile` has an `own_mute`; the frame follows it for the
  focused tile and uses it when the focus moves and when a core starts.
- `crates/blik/src/main.rs` - `App::tile_mute`, the same for a view tile's video.
- `scripts/video-test.py` - `mute_part` (`PARTS=mute`), clips with a sound track (`sound_clip`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the user's m comes at least a frame before a click that moves the focus. **Would
  break if:** m and a click land in the same frame: the old tile's own mute is the value before the
  m. **DESIGN bet:** D-269.
- **Assumed:** whatever sets `mute` while a tile has the sound is the user's will (m, a script's
  button). **Would break if:** a script sets `mute` by itself (say, on a file change); blik then
  keeps that as the tile's own mute. **DESIGN bet:** D-269.
- **Assumed:** the single-video unmute the owner reported has another cause than blik's tiles.
  **Would break if:** the owner's next play shows a `set mute` in a single video with no m or
  button: then it is blik's or a script's, and T-223 reopens.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test -p blik own_mute
PARTS=mute just video-test                                    # 8/8
BLIK=/usr/bin/blik PARTS=mute python -I scripts/video-test.py   # 0.6.79: 4 FAIL, the tiles' checks
PARTS=tiles,tilesock,viewtile just video-test                 # the sound follows the focus still
```

Results: on 0.6.79 the single-video checks PASS and every tiles check after the first FAILs (back
on the muted tile: mute no); on the fix 8/8. tiles, tilesock and viewtile 66/66 on the fix.

## The release (0.6.80)
The package's check() passed 560 tests. installed-test on the package's binary: chrome 33/33,
dialog 31/31, video 307/307 in 469 s (arustiles 61, tools 60, keys 57, collagevideo 53, mute 31;
main.rs's change brought tools and containers back in), past D-231's 5 minutes; the trim waits on
T-221 as the owner asked (2026-11-10). h120's scripted and minimal routes replayed on the package
with a stand-in `[a media library organizer]` profile (uosc + thumbfast): CHECK ok both; the tiles' mute read over the
window socket True / False / True / False along the steps, the single video's True after the
seekbar clicks; a `/` in the notes asked again; no path in either log. The first replay found the
runs' sockets too long for a deep HOME (SUN_LEN); they sit in `$XDG_RUNTIME_DIR` now.

## The owner's check (H-120)
The owner ran h120.sh on the installed 0.6.80 (its sha256 is the package's binary) with a media library organizer's
mpv folder and profile, on two CC0 clips: "2 own mute held: yes", "3 mute held: yes", notes "no".
The digest of the tile logs agrees: in the tiles run tile 1's m (`cycle`) at 1.7 s, blik's
`set mute yes` when the focus left it and again when the focus came back (its own mute given
back), the second m at 25.9 s, `set mute no` when the focus returned at the end; tile 2 got
`no` / `yes` as the focus came and went. The single video changed `mute` once, by the m.
Stuck-render bursts showed between the owner's actions in all three logs (12 to 56 per tile,
each with mpv's A/V warning), as T-224 reads them a window out of sight (a paused tile logs
none); nothing was reported. v0.6.80 tagged on 84f01b6.
