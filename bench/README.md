# bench - the cross-viewer benchmark harness

Measures blik against other image viewers FROM OUTSIDE (a screen probe), so every contender is timed the
same way. Results feed the top-level BENCHMARKS.md. sway / wlroots only (uses swaymsg, grim, /dev/uinput).

## What it measures
- open-to-pixels: process spawn -> the image's content visible on the output. Three stamps per run:
  `open_t_map` (window in the sway tree), `open_t_change` (first probe sample differing from the empty
  workspace), `open_t_image` (content: an off-centre region non-uniform for two samples + a second
  region confirming). Headline = `open_t_image`.
- next-image: key press (a virtual keyboard on /dev/uinput) -> the NEXT image's content on screen.
- idle CPU% + RSS of the viewer sitting still, focused; occluded CPU% on a hidden workspace.
- gallery-open (stretch): a 10k-file folder opened in the viewer's thumbnail mode -> first thumbnails.

## Commands
```
cargo build --release -p blik                      # blik contender = target/release/blik
python3 bench/bench.py --preflight                 # disk, load, no contenders running, probe false-positive check
python3 bench/bench.py --calibrate                 # one instrumented run per installed viewer + a screenshot each
python3 bench/bench.py --runs 20 --cold --cold-runs 10 --next --idle --occluded     # the published batch
python3 bench/plot.py bench/results/<date>-<host>.csv --table bench/results/<date>-<host>-tables.md
```
`bench.py --help` lists every knob. Defaults: images from ~/tmp/pics (P1260112.JPG + P1260118.JPG), scratch
in ~/tmp/blik-bench (a real filesystem: file-cold needs one), workspace `bench` on the focused output.
Image sets: the default set is tagged `g80-jpeg` and keeps the bare `<date>-<host>` result names; any other
`--set NAME` (with `--images DIR --first A --second B`, any of jpg/png/webp/avif/heic/gif/jxl, names with
spaces are fine) writes `<date>-<host>-NAME.csv`, its own proof dir, and `plot.py` names the charts
`<metric>-NAME.svg`. A thin fit (a tall screenshot) drops the probe region from 96 to 64 px automatically.
Second set prepared for this rig: `--images ~/tmp/pics2 --set pics2 --first "Screenshot 2026-08-15 at
20-03-54 a tall page.png" --second "Screenshot 2026-08-22
at 13-13-44 a wide page.png" --runs 10 --next` (tall PNG 1342x11035 -> small
PNG; a WebP follows).
Batch time: about 15-20 minutes for six viewers. Hands off the keyboard and mouse while it runs: the
viewers own the display, and a pointer move steals focus (`focus_follows_mouse`), which the focus guard
turns into an invalid run.

## Fairness rules the driver enforces
- Every viewer: private XDG_CONFIG_HOME / CACHE / DATA / STATE under the scratch (XnViewMP gets a private
  HOME because it ignores XDG); seeds in `seed/<viewer>/` only skip first-run wizards, update checks and
  the browser start. Run 0 is recorded as `first-run` and excluded from the headline.
- Same geometry: an empty workspace, the lone window tiled to the whole workspace from its first configure
  (no fullscreen resize path). Same scaling: fit-to-window per `viewers.toml` args.
- Same images: read-only copies (dir 555, files 444) carrying a `.blik-bench-sandbox` sentinel.
- Round-robin across viewers so drift is shared; load gate (1-min load < 2); versions from `pacman -Q`;
  kernel / sway / mesa / governor recorded in the CSV header.
- The probe's own latency is measured, not guessed: blik prints `first-paint unix_ms=` under `--verbose`,
  the harness logs `probe_delta_internal` = external detection minus that stamp.
- Warm = file read once before spawn; file-cold = `dd iflag=nocache` on the two images + `fincore` check;
  full-cold = owner-assisted (`--full-cold` prints the drop_caches sudo line and waits).

## Safety
- Never sends q / Esc / Delete / Enter / digits; every run ends with SIGTERM then SIGKILL; stragglers by
  exact process name from the whitelist in `viewers.toml`.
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
- The detector assumes the image fills the lone window. Viewers that open in a browser layout (Geeqie:
  539x542 initial rect, image in a side pane) or with their own window size (qView: 1720 px wide) never
  match and time out - their 2026-08-29 rows are calibrate-only, not published. A pane-aware detector
  (search the whole window for the reference) is the fix, not yet written.
- next_key is proven only for the seven published viewers. imv took `]` from uinput in one run of three,
  pqiv and nsxiv reported "changes" 4-17 s after `space` (their own slideshow / auto-advance, not the key):
  each needs a proof screenshot before it is published.

## Files
`bench.py` driver + probe + injector; `viewers.toml` contenders; `plot.py` charts + tables; `seed/`
private configs; `results/<date>-<host>.csv` (committed) + `results/<date>-<host>/proof/*.jpg` and
`results/calib-*.jpg` (ignored); `charts/*.svg` + `charts/proof-*.jpg` (committed, referenced by
BENCHMARKS.md).
