#!/usr/bin/env python
"""T-272: a screenshot of every view, overlay, dialog and plate of blik, for the UI / UX audit.

Runs blik (the installed package, /usr/bin/blik, or BLIK=: a build with the package's features, since
the bench build has no `chrome-icons` and its toolbar shows labels, D-144) in bench_kit's private
headless sway - never the owner's screen - once per output size (SIZES, default DP-1's 3440x1440 at
its scale 1.0 and a small 1280x720), on public pictures only: the full-size CC0 set public-camera
(bench/images, D-298; blik's 384 x 288 test copies only when the set is missing, said in a line),
pictures and a book made here, the S22 test clips (sh spikes/libmpv_embed/make-clips.sh). Each shot is a fresh blik with its own scratch XDG dirs and
config; keys come from the kit's virtual keyboard after a focus check (the focused window is this
blik's pid); a shot waits on blik's own `--verbose` frame lines (the key's frame ran to its end, then
no frame for a while, or a count of frames for a playing video), never on a fixed sleep.

  python -I scripts/ui-shots.py [NAME ...]      (SIZES=3440x1440,1280x720 BLIK=... OUT=DIR THEME=NAME)

Writes bench/scratch/ui-shots/<size>/<name>.png (gitignored, deleted with `just clean`; OUT=DIR writes
DIR/<size>/ instead, a before / after set for scripts/shots-diff.py; THEME=NAME sets `[ui] theme` in every
shot's config, T-310) and prints one line per shot;
exits non-zero when a shot was not taken. Every blik is stopped by its recorded pid.
"""
import json
import os
import shutil
import signal
import subprocess
import sys
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True  # importing suite_waits leaves no __pycache__ in scripts/
import suite_waits
from suite_waits import FRAME, drawing_stopped, frames_after, key_done, wait_for

KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
BLIK = Path(os.environ.get("BLIK", "/usr/bin/blik"))
SIZES = os.environ.get("SIZES", "3440x1440,1280x720").split(",")
SCRATCH = ROOT / "bench" / "scratch" / "ui-shots"
SHOTS = Path(os.environ["OUT"]) if os.environ.get("OUT") else SCRATCH  # the shots; the rig stays in SCRATCH
THEME = os.environ.get("THEME")
DATA = ROOT / "crates" / "blik-core" / "testdata"
CAMERA = ROOT / "bench" / "images" / "public-camera"
CLIPS = ROOT / "bench" / "scratch" / "s22" / "clips"
QUIET_S = 0.6  # no frame for this long = the window drew what it had (thumbs, plates, the picture)
WAIT = 15.0


class Blik:
    """One blik: stdout / stderr lines collected in threads; stopped by its recorded pid."""

    def __init__(self, env, args):
        self.out, self.err = [], []
        self.proc = subprocess.Popen([str(BLIK), "--verbose", *args], env=env, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE, stdin=subprocess.DEVNULL, text=True,
                                     start_new_session=True)
        for stream, sink in ((self.proc.stdout, self.out), (self.proc.stderr, self.err)):
            threading.Thread(target=self._pump, args=(stream, sink), daemon=True).start()

    @staticmethod
    def _pump(stream, sink):
        for line in stream:
            sink.append(line.rstrip("\n"))

    def stop(self):
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(5)


def focused_pid(drv):
    """The pid of the focused window in the rig's sway, or None."""
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("focused") and n.get("pid"):
            return n["pid"]
        stack.extend(n.get("nodes", []) + n.get("floating_nodes", []))
    return None


def make_media(d):
    """The shots' pictures, all public or made here: ten CC0 photos, a strip, a damaged JPEG, a book."""
    from PIL import Image, ImageDraw
    photos = d / "photos"
    photos.mkdir(parents=True)
    src = CAMERA if sorted(CAMERA.glob("cc0-camera-*.jpg")) else DATA
    if src == DATA:
        print(f"note: no {CAMERA}: the shots use blik's 384 x 288 test copies, too small to judge sharpness")
    for p in sorted(src.glob("cc0-camera-*.jpg")):
        shutil.copy(p, photos / p.name)
    strip = d / "strip"
    strip.mkdir()
    img = Image.new("RGB", (1000, 7000), (30, 30, 34))
    draw = ImageDraw.Draw(img)
    for i in range(14):
        shade = (60 + i * 12, 90 + (i * 23) % 120, 160 - i * 6)
        draw.rectangle((40, 40 + i * 500, 960, 460 + i * 500), fill=shade)
    img.save(strip / "tall-strip.png")
    alert = d / "alert"
    alert.mkdir()
    # T-308: a folder name wider than the tree, so the tree shot shows its cut
    (d / "a-folder-whose-name-is-much-wider-than-the-tree-panel-is-by-default").mkdir()
    (alert / "damaged.jpg").write_bytes(b"\xff\xd8\xff\xe0" + bytes(64))
    shutil.copy(photos / "cc0-camera-01.jpg", alert / "fine.jpg")
    books = d / "books"
    books.mkdir()
    pages = sorted(photos.glob("*.jpg"))[:6]
    subprocess.run(["bsdtar", "-c", "-f", str(books / "book.cbz"), "--format", "zip", "-C", str(photos),
                    *[p.name for p in pages]], check=True, stdin=subprocess.DEVNULL)
    cull = d / "cull"
    shutil.copytree(photos, cull / "pics")
    (cull / "target").mkdir()
    screens = d / "screens.txt"
    have = [c for c in ("h264-1080p60.mkv", "hevc-1080p60.mkv", "av1-1080p60.mkv") if (CLIPS / c).exists()]
    screens.write_text("".join(f"{CLIPS / c}\t{c.split('-')[0]}\n" for c in have))
    return {"photos": photos, "strip": strip, "alert": alert, "book": books / "book.cbz",
            "cull": cull, "screens": screens, "clips": [CLIPS / c for c in have]}


MIN = '[ui]\nchrome = "minimal"\n'
# T-320: a picture outside /home, for a shot whose tree shows the folders above it
SYSTEM_PICTURE = Path("/usr/share/pixmaps/archlinux-logo.png")
# /root's row in the tree under `/` (row 0): `/`'s folders in order, links to folders too
_TOP = sorted(p.name for p in Path("/").iterdir() if p.is_dir() and not p.name.startswith("."))
ROOT_ROW = _TOP.index("root") + 1 if "root" in _TOP else 0


def shots(m):
    """(name, config text or None for the first start's question, argv, keys, wait): wait = "quiet" (frames
    stop), a frame count (a playing video), or ("drawn", N): each of N tiles drew its first video frame
    (T-311: a tile's cell is black until then, whatever the window's frame count)."""
    first = str(m["photos"] / "cc0-camera-01.jpg")
    cull_cfg = MIN + f'[cull]\narm_on_start = true\n[targets]\n1 = "{m["cull"] / "target"}"\n'
    out = [
        ("viewer-minimal", MIN, [first], [], "quiet"),
        ("viewer-menus", '[ui]\nchrome = "menus"\n', [first], [], "quiet"),
        ("viewer-toolbar", '[ui]\nchrome = "toolbar"\n', [first], [], "quiet"),
        ("viewer-full", '[ui]\nchrome = "full"\n', [first], [], "quiet"),
        ("first-run-question", None, [first], [], "quiet"),
        ("menu-bar-f10", MIN, [first], ["F10"], "quiet"),
        ("info-short", MIN, [first], ["i"], "quiet"),
        ("info-full", MIN, [first], ["i", "i"], "quiet"),
        ("help", MIN, [first], ["shift+slash"], "quiet"),
        # T-332: the command palette, its empty line (every command) and "compare" typed (compare's
        # own rows dimmed while it is off, D-333)
        ("palette", MIN, [first], ["shift+semicolon"], "quiet"),
        ("palette-compare", MIN, [first],
         ["shift+semicolon", "c", "o", "m", "p", "a", "r", "e"], "quiet"),
        ("grid", MIN, [first], ["Return"], "quiet"),
        # T-307: one step up (cells 200), and three (313, the 512 px thumbnail tier)
        ("grid-200", MIN, [first], ["Return", "equal"], "quiet"),
        ("grid-313", MIN, [first], ["Return", "equal", "equal", "equal"], "quiet"),
        ("tree", MIN, [first], ["t"], "quiet"),
        # T-320: the tree's first rows, `/`'s folders (other file systems marked [fs]), /root expanded
        # (its unreadable row), the cursor's frame idle (Tab gives the content the focus). The picture
        # is a system one, so the tree expands only / -> usr -> share -> pixmaps: one under /home
        # would list the owner's own folders (POSTMORTEM 2026-11-15)
        *([("tree-states", MIN, [str(SYSTEM_PICTURE)],
            ["t", "Home", *["Down"] * ROOT_ROW, "Right", "Tab"], "quiet")]
          if SYSTEM_PICTURE.exists() and ROOT_ROW else []),
        # T-320: the recent folders' list with a folder that is gone (seeded in take)
        ("recent-gone", MIN, [first], ["ctrl+r"], "quiet"),
        ("compare", MIN, [first], ["d"], "quiet"),
        ("collage", MIN, [first], ["w"], "quiet"),
        ("filter", MIN, [first], ["ctrl+f"], "quiet"),
        ("rename-f2", MIN, [first], ["F2"], "quiet"),
        ("open-dialog", MIN, [first], ["ctrl+o"], "quiet"),
        ("cull-plate", cull_cfg, [str(m["cull"] / "pics" / "cc0-camera-01.jpg")], ["1"], "quiet"),
        ("alert-cannot-open", MIN, [str(m["alert"] / "damaged.jpg")], [], "quiet"),
        ("strip", MIN, [str(m["strip"] / "tall-strip.png")], [], "quiet"),
        ("book", MIN, [str(m["book"])], [], "quiet"),
        ("book-spread", MIN, [str(m["book"])], ["b"], "quiet"),
    ]
    if m["clips"]:
        out += [
            ("video", MIN, [str(m["clips"][0])], [], 30),
            ("video-info", MIN, [str(m["clips"][0])], ["i"], 30),
            ("tiles", MIN, ["--tiles", *map(str, m["clips"])], [], ("drawn", len(m["clips"]))),
        ]
        if len(m["clips"]) >= 2:
            out.append(("clip-screens", MIN, ["--clip-screens", str(m["screens"])], [],
                        ("drawn", len(m["clips"]))))
    return out


def first_frames(b):
    """T-311: for each tile that drew its first video frame, how many window frames had run by then."""
    out, frames, at = list(b.out), 0, []
    for line in out:
        if FRAME.match(line):
            frames += 1
        elif line.startswith("blik: tile ") and line.endswith(" first video frame"):
            at.append(frames)
    return at


def take(rig, kb, size_dir, name, cfg, argv, keys, wait):
    """One shot; returns None when taken, else the reason."""
    env = rig.env_for(f"blik-shot-{name}", fresh=True)
    drv = rig.driver_env()
    if name == "recent-gone":
        # a recent folder that is gone: never made; the opened folder goes in front of it
        state = Path(env["XDG_STATE_HOME"]) / "blik"
        state.mkdir(parents=True, exist_ok=True)
        (state / "recent.toml").write_text(f'dirs = ["{SCRATCH / "a-recent-folder-that-is-gone"}"]\n')
    args = list(argv)
    if cfg is not None:
        if THEME:
            assert cfg.startswith("[ui]\n"), f"{name}: its config has no [ui] first"
            cfg = cfg.replace("[ui]\n", f'[ui]\ntheme = "{THEME}"\n', 1)
        conf = SCRATCH / "configs" / f"{name}.toml"
        conf.parent.mkdir(parents=True, exist_ok=True)
        conf.write_text(cfg)
        args = ["--config", str(conf), *args]
    b = Blik(env, args)
    try:
        if not frames_after(b, 0, 2, WAIT):
            return f"no frame within {WAIT:.0f} s ({(b.err or ['no stderr'])[-1][:160]})"
        if THEME and cfg is not None and not any(x.startswith(f"blik: theme {THEME} (") for x in b.out):
            return f"blik did not take the theme {THEME} ({[x for x in b.out if 'theme' in x][:2]})"
        for k in keys:
            if not wait_for(lambda: focused_pid(drv) == b.proc.pid, WAIT):
                return f"focus is not on this blik before {k} - no key sent"
            n0 = len(b.out)
            kb.tap(k)
            if not key_done(b, n0, WAIT):
                return f"no frame took {k}"
        if wait == "quiet":
            if not drawing_stopped(b, QUIET_S, WAIT):
                return f"still drawing after {WAIT:.0f} s"
        elif isinstance(wait, tuple):
            if not wait_for(lambda: len(first_frames(b)) >= wait[1], WAIT):
                return f"{len(first_frames(b))} of {wait[1]} tiles drew a video frame in {WAIT:.0f} s"
            # two window frames after the last one: the drawn frames are on screen
            if not frames_after(b, len(b.out), 2, WAIT):
                return "no window frame after the tiles' first video frames"
            print(f"  {name}: each tile's first video frame came at window frame "
                  f"{', '.join(map(str, first_frames(b)))}", flush=True)
        elif not frames_after(b, len(b.out), wait, WAIT):
            return f"fewer than {wait} frames in {WAIT:.0f} s"
        if b.proc.poll() is not None:
            return f"blik exited with {b.proc.returncode}"
        subprocess.run(["grim", str(size_dir / f"{name}.png")], env=drv, check=True, stdin=subprocess.DEVNULL)
        return None
    finally:
        b.stop()
        # each shot's blik log beside it (T-311: what a tile did when its cell stayed black)
        (size_dir / f"{name}.log").write_text("\n".join(b.out + ["--- stderr"] + b.err) + "\n")


def main():
    if os.environ.get("SELFTEST"):  # D-290's guard: this script holds no plain sleep
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: name a build with the package's features in BLIK=", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig
    from bench_kit.vkbd import VirtualKeyboard
    only = set(sys.argv[1:])
    missed = []
    for size in SIZES:
        rig = kit_rig.Rig("blik-ui-shots", SCRATCH / "rig")
        rig.up(gui=True, mode=size)
        kb = None
        try:
            media = SCRATCH / "rig" / "media"  # inside the rig's marked scratch, so it may remove it
            if media.exists():
                rig.scratch_rmtree(media)
            m = make_media(media)
            size_dir = SHOTS / size
            size_dir.mkdir(parents=True, exist_ok=True)
            kb = VirtualKeyboard(rig.driver_env())
            todo = [s for s in shots(m) if not only or s[0] in only]
            for name, cfg, argv, keys, wait in todo:
                why = take(rig, kb, size_dir, name, cfg, argv, keys, wait)
                print(f"{size} {name}: {'ok' if why is None else 'NOT TAKEN: ' + why}", flush=True)
                if why is not None:
                    missed.append(f"{size} {name}")
            if not m["clips"]:
                print(f"{size}: no S22 clips in {CLIPS}: video, tiles and clip screens not shot "
                      "(sh spikes/libmpv_embed/make-clips.sh)")
                missed.append(f"{size} video shots")
        finally:
            if kb:
                kb.close()
            rig.down(quiet=True)
    print(f"ui-shots: {SHOTS}; " + (f"NOT TAKEN: {len(missed)}" if missed else "every shot taken"))
    return 1 if missed else 0


if __name__ == "__main__":
    sys.exit(main())
