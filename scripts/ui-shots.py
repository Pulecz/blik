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
T-475: the tile-controls shots put the kit's virtual pointer (after the same focus check) on tile 1's
line, 10 px above its bottom, in a two-tile window: `tile-controls-blik` (blik's own row, timeline,
volume and time plate, `tile_ui = "blik"`) and `tile-controls-uosc` (blik's row and uosc's controls,
uosc appended by the window's mpv profile, as bench/tile-ui.py does; skipped without uosc). Each is
taken once the row line (and blik's timeline line) printed and 30 window frames ran (the fade-ins).
T-499: the library shots (`grid-tree-*`, `tree-menu`, `recent`) run blik in its own mount namespace
(bwrap) whose `/` holds only the system's plain folders and a photo library made here on /mnt/nas, so
the tree shows a real depth and none of this machine's folder names; skipped, and said, without bwrap.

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
import re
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
RIFFLE = ROOT / "bench" / "images" / "public-riffle"
CLIPS = ROOT / "bench" / "scratch" / "s22" / "clips"
UOSC = Path(os.environ.get("BLIK_UOSC", Path.home() / ".local" / "share" / "mpvtender" / "plugins" / "uosc" / "src"
                           / "uosc"))  # the suites' uosc (video-test.py's UOSC)
QUIET_S = 0.6  # no frame for this long = the window drew what it had (thumbs, plates, the picture)
WAIT = 15.0


class Blik:
    """One blik: stdout / stderr lines collected in threads; stopped by its recorded pid."""

    def __init__(self, env, args, wrap=None):
        self.out, self.err = [], []
        argv = [str(BLIK), "--verbose", *args]
        self.proc = subprocess.Popen(wrap(argv) if wrap else argv, env=env, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE, stdin=subprocess.DEVNULL, text=True,
                                     start_new_session=True)
        for stream, sink in ((self.proc.stdout, self.out), (self.proc.stderr, self.err)):
            threading.Thread(target=self._pump, args=(stream, sink), daemon=True).start()
        self.wrapped = wrap is not None

    @property
    def pid(self):
        """blik's own pid: the started process, or under bwrap its child (bwrap waits, the child is blik)."""
        if not self.wrapped:
            return self.proc.pid
        try:
            kids = Path(f"/proc/{self.proc.pid}/task/{self.proc.pid}/children").read_text().split()
        except OSError:
            kids = []
        return int(kids[0]) if kids else None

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


def window_rect(drv, pid):
    """The window of `pid` in the rig's sway: x, y, width, height; None when it has none."""
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("pid") == pid:
            r = n["rect"]
            return r["x"], r["y"], r["width"], r["height"]
        stack.extend(n.get("nodes", []) + n.get("floating_nodes", []))
    return None


def tile_rects(b):
    """The tiles' rects (window px) from blik's last `blik: tiles N LAYOUT focus K: x,y,w,h ...` line."""
    for x in reversed(b.out):
        m = re.match(r"blik: tiles \d+ \w+ focus \d+( filled)?: (.*)$", x)
        if m:
            return [tuple(float(v) for v in r.split(",")) for r in m.group(2).split()]
    return []


def hover(b, drv, ptr, need):
    """T-475: the pointer on tile 1's line, 10 px above its bottom (two moves 3 px apart, each after a focus
    check and followed by a window frame), then each control in `need` shown, (its line pattern, its hide
    line): its latest line of the two is its own (a row already shown when the window opened under a resting
    pointer prints no new line), and 30 window frames (the strip's and uosc's fade-ins); None when done, else
    why not."""
    rects = tile_rects(b)
    win = window_rect(drv, b.pid)
    if not rects or win is None:
        return f"no tile rects ({len(rects)}) or no window"
    tx, ty, tw, th = rects[0]
    px, py = win[0] + tx + tw * 0.4, win[1] + ty + th - 10
    for dx in (0, 3):
        if focused_pid(drv) != b.pid:
            return "focus is not on this blik - the pointer not moved"
        ptr.move_to(int(px) + dx, int(py))
        frames_after(b, len(b.out), 1, WAIT)
    def shown(pat, gone):
        for x in reversed(b.out):
            if x == gone:
                return False
            if re.match(pat, x):
                return True
        return False

    for pat, gone in need:
        if not wait_for(lambda pat=pat, gone=gone: shown(pat, gone), WAIT):
            return f"{pat!r} not shown after the hover"
    if not frames_after(b, len(b.out), 30, WAIT):
        return "fewer than 30 frames after the hover"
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
    library = make_library(d / "library", photos)
    mpv = d / "mpv"  # T-475: the window's profile appends uosc; a `tile_ui = "blik"` tile loads none of it
    mpv.mkdir()
    (mpv / "mpv.conf").write_text(f"[shots-uosc]\nosc=no\nscripts-append={UOSC}\n")
    return {"photos": photos, "strip": strip, "alert": alert, "book": books / "book.cbz",
            "cull": cull, "library": library, "screens": screens, "clips": [CLIPS / c for c in have], "mpv": mpv}


LIBRARY = {  # T-499: folder -> how many pictures; the first is the one the shots open
    "2026/2026-10 Coast": 118, "2026/2026-08 Mountains": 64, "2026/2026-05 Garden": 9,
    "2026/2026-05 Garden/macro": 24, "2026": 0, "2025/2025-12 Winter": 42, "2025/2025-07 Lake": 86,
    "2024": 0,  # the ten whole camera photos, for what reads their EXIF
    "scans/negatives 1987": 31, "scans/prints": 0, "_keep": 5, "_print": 0,
}


def make_library(d, photos):
    """T-499: a photo library of the CC0 riffle crops (bench/images/public-riffle), 1600 px copies made once
    beside the rig's scratch and linked into each folder."""
    from concurrent.futures import ThreadPoolExecutor
    from PIL import Image

    def small(src):
        out = SCRATCH / "library-pics" / src.name
        if not out.exists():
            img = Image.open(src)
            img.draft("RGB", (1600, 1200))
            img.thumbnail((1600, 1200))
            img.save(out.with_suffix(".tmp"), "JPEG", quality=88)
            out.with_suffix(".tmp").rename(out)
        return out

    (SCRATCH / "library-pics").mkdir(parents=True, exist_ok=True)
    found = sorted(RIFFLE.glob("riffle-*.jpg"))[::2][:max(LIBRARY.values())] or sorted(CAMERA.glob("*.jpg"))
    with ThreadPoolExecutor(8) as pool:
        pics = list(pool.map(small, found))
    at = 0
    for name, count in LIBRARY.items():
        folder = d / "Pictures" / name
        folder.mkdir(parents=True, exist_ok=True)
        for i in range(count):
            os.link(pics[at % len(pics)], folder / f"P{1260001 + at}.jpg")
            at += 1
    for p in sorted(photos.glob("*.jpg")):
        os.link(p, d / "Pictures" / "2024" / p.name)
    return d


def in_library(library, runtime, argv):
    """`argv` under bwrap: the system read-only, this repo (blik, its scratch dirs), the rig's `runtime` dir
    with its sockets, and `library` as /mnt/nas; every other folder of `/` is empty. blik ends with its bwrap."""
    system = [x for p in ("/usr", "/etc", "/sys", "/opt") for x in ("--ro-bind", p, p)]
    links = [x for p, to in (("bin", "bin"), ("sbin", "bin"), ("lib", "lib"), ("lib64", "lib"))
             for x in ("--symlink", f"usr/{to}", f"/{p}")]
    empty = [x for p in ("/home", "/tmp", "/srv", "/var", "/boot", "/root", "/run") for x in ("--dir", p)]
    return ["bwrap", "--die-with-parent", *system, *links, *empty,
            "--dev-bind", "/dev", "/dev", "--proc", "/proc",
            "--bind", runtime, runtime, "--bind", str(ROOT), str(ROOT), "--bind", str(library), "/mnt/nas", "--", *argv]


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
    # a shot that spells a path or lists disks: from the library, so none of this machine's names show
    clean = "/mnt/nas/Pictures/2024/cc0-camera-01.jpg" if shutil.which("bwrap") else first
    cull_cfg = MIN + f'[cull]\narm_on_start = true\n[targets]\n1 = "{m["cull"] / "target"}"\n'
    out = [
        ("viewer-minimal", MIN, [first], [], "quiet"),
        ("viewer-menus", '[ui]\nchrome = "menus"\n', [first], [], "quiet"),
        ("viewer-toolbar", '[ui]\nchrome = "toolbar"\n', [first], [], "quiet"),
        ("viewer-full", '[ui]\nchrome = "full"\n', [first], [], "quiet"),
        ("first-run-question", None, [first], [], "quiet"),
        ("menu-bar-f10", MIN, [first], ["F10"], "quiet"),
        ("info-short", MIN, [clean], ["i"], "quiet"),
        ("info-full", MIN, [clean], ["i", "i"], "quiet"),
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
        ("crop", MIN, [first], ["(still)", "alt+c"], "quiet"),  # before its full decode crop only says to wait
        ("convert", MIN, [first], ["alt+x"], "quiet"),
        ("menu-open", '[ui]\nchrome = "menus"\n', [first], [], ("click", "left", 20, 12)),
        ("compare", MIN, [first], ["d"], "quiet"),
        ("collage", MIN, [first], ["w"], "quiet"),
        ("filter", MIN, [first], ["ctrl+f"], "quiet"),
        ("rename-f2", MIN, [first], ["F2"], "quiet"),
        ("open-dialog", MIN, [clean], ["ctrl+o"], "quiet"),
        ("cull-plate", cull_cfg, [str(m["cull"] / "pics" / "cc0-camera-01.jpg")], ["1"], "quiet"),
        ("alert-cannot-open", MIN, [str(m["alert"] / "damaged.jpg")], [], "quiet"),
        # T-459: its box (More information)
        ("alert-more-information", MIN, [str(m["alert"] / "damaged.jpg")], ["i"], "quiet"),
        ("strip", MIN, [str(m["strip"] / "tall-strip.png")], [], "quiet"),
        ("book", MIN, [str(m["book"])], [], "quiet"),
        ("book-spread", MIN, [str(m["book"])], ["b"], "quiet"),
    ]
    if shutil.which("bwrap"):
        shown = "/mnt/nas/Pictures/2026/2026-10 Coast/P1260001.jpg"
        for chrome in ("minimal", "menus", "toolbar", "full"):
            cfg = f'[ui]\nchrome = "{chrome}"\n'
            out.append((f"grid-tree-{chrome}", cfg, [shown], ["Return", "t"], "quiet"))
        out += [
            ("view-tree-full", '[ui]\nchrome = "full"\n', [shown], ["t"], "quiet"),
            ("tree-menu", MIN, [shown], ["Return", "t"], ("click", "right", 90, 260)),
            ("recent", MIN, [shown], ["ctrl+r"], "quiet"),
        ]
    else:
        print("note: no bwrap: the library shots (grid-tree-*, tree-menu, recent) not taken")
    if m["clips"]:
        out += [
            ("video", MIN, [str(m["clips"][0])], [], 30),
            ("video-info", MIN, [str(m["clips"][0])], ["i"], 30),
            ("tiles", MIN, ["--tiles", *map(str, m["clips"])], [], ("drawn", len(m["clips"]))),
        ]
        # T-475: both UIs' tile controls under the pointer, the same window and profile but tile_ui
        row = (r"blik: tile \d+ buttons ", "blik: tile buttons hidden")
        line = (r"blik: tile \d+ strip ", "blik: tile strip hidden")
        two = ["--tiles", f"--mpv-config={m['mpv']}", "--mpv-profile=shots-uosc", *map(str, m["clips"][:2])]
        ui = MIN + '[video]\ntiles_bar = "off"\ntile_ui = '
        out.append(("tile-controls-blik", ui + '"blik"\n', two, [], ("hover", len(m["clips"][:2]), [row, line])))
        if (UOSC / "main.lua").is_file():
            out.append(("tile-controls-uosc", ui + '"uosc"\n', two, [], ("hover", len(m["clips"][:2]), [row])))
        else:
            print(f"note: no uosc at {UOSC}: tile-controls-uosc not shot")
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


def take(rig, kb, ptr, size_dir, name, cfg, argv, keys, wait, library):
    """One shot; returns None when taken, else the reason."""
    env = rig.env_for(f"blik-shot-{name}", fresh=True)
    drv = rig.driver_env()
    if name == "recent-gone":
        # a recent folder that is gone: never made; the opened folder goes in front of it
        state = Path(env["XDG_STATE_HOME"]) / "blik"
        state.mkdir(parents=True, exist_ok=True)
        (state / "recent.toml").write_text(f'dirs = ["{SCRATCH / "a-recent-folder-that-is-gone"}"]\n')
    if name == "recent":
        state = Path(env["XDG_STATE_HOME"]) / "blik"
        state.mkdir(parents=True, exist_ok=True)
        dirs = [f"/mnt/nas/Pictures/{d}" for d in LIBRARY] + ["/mnt/usb/DCIM/100_PANA"]
        (state / "recent.toml").write_text("dirs = " + json.dumps(dirs) + "\n")
    args = list(argv)
    wrap = (lambda a: in_library(library, env["XDG_RUNTIME_DIR"], a)) if any(str(a).startswith("/mnt/nas/") for a in argv) else None
    if cfg is not None:
        if THEME:
            assert cfg.startswith("[ui]\n"), f"{name}: its config has no [ui] first"
            cfg = cfg.replace("[ui]\n", f'[ui]\ntheme = "{THEME}"\n', 1)
        conf = SCRATCH / "configs" / f"{name}.toml"
        conf.parent.mkdir(parents=True, exist_ok=True)
        conf.write_text(cfg)
        args = ["--config", str(conf), *args]
    b = Blik(env, args, wrap)
    try:
        drew = lambda: sum(1 for x in list(b.out) if FRAME.match(x)) >= 2  # noqa: E731
        if not wait_for(lambda: drew() or b.proc.poll() is not None, WAIT) or not drew():
            return f"no frame within {WAIT:.0f} s ({(b.err or ['no stderr'])[-1][:160]})"
        if THEME and cfg is not None and not any(x.startswith(f"blik: theme {THEME} (") for x in b.out):
            return f"blik did not take the theme {THEME} ({[x for x in b.out if 'theme' in x][:2]})"
        for k in keys:
            if not wait_for(lambda: focused_pid(drv) == b.pid, WAIT):
                return f"focus is not on this blik before {k} - no key sent"
            if k == "(still)":
                if not drawing_stopped(b, QUIET_S, WAIT):
                    return "still drawing before the next key"
                continue
            n0 = len(b.out)
            kb.tap(k)
            if not key_done(b, n0, WAIT):
                return f"no frame took {k}"
        if wait == "quiet":
            if not drawing_stopped(b, QUIET_S, WAIT):
                return f"still drawing after {WAIT:.0f} s"
        elif isinstance(wait, tuple) and wait[0] == "click":
            _, button, x, y = wait
            win = window_rect(drv, b.pid)
            if not drawing_stopped(b, QUIET_S, WAIT) or win is None or focused_pid(drv) != b.pid:
                return "still drawing, no window, or the focus elsewhere: no click"
            ptr.move_to(win[0] + x, win[1] + y)
            n0 = len(b.out)
            ptr.click(button)
            if not frames_after(b, n0, 1, WAIT) or not drawing_stopped(b, QUIET_S, WAIT):
                return "no frame after the click"
        elif isinstance(wait, tuple):
            if not wait_for(lambda: len(first_frames(b)) >= wait[1], WAIT):
                return f"{len(first_frames(b))} of {wait[1]} tiles drew a video frame in {WAIT:.0f} s"
            # two window frames after the last one: the drawn frames are on screen
            if not frames_after(b, len(b.out), 2, WAIT):
                return "no window frame after the tiles' first video frames"
            print(f"  {name}: each tile's first video frame came at window frame "
                  f"{', '.join(map(str, first_frames(b)))}", flush=True)
            if wait[0] == "hover":
                why = hover(b, drv, ptr, wait[2])
                if why:
                    return why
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
    from bench_kit.vkbd import VirtualKeyboard, VirtualPointer
    only = set(sys.argv[1:])
    missed = []
    for size in SIZES:
        rig = kit_rig.Rig("blik-ui-shots", SCRATCH / "rig")
        rig.up(gui=True, mode=size)
        kb = ptr = None
        try:
            media = SCRATCH / "rig" / "media"  # inside the rig's marked scratch, so it may remove it
            if media.exists():
                rig.scratch_rmtree(media)
            m = make_media(media)
            size_dir = SHOTS / size
            size_dir.mkdir(parents=True, exist_ok=True)
            kb = VirtualKeyboard(rig.driver_env())
            ptr = VirtualPointer(rig.driver_env())
            todo = [s for s in shots(m) if not only or s[0] in only]
            for name, cfg, argv, keys, wait in todo:
                why = take(rig, kb, ptr, size_dir, name, cfg, argv, keys, wait, m["library"])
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
            if ptr:
                ptr.close()
            rig.down(quiet=True)
    print(f"ui-shots: {SHOTS}; " + (f"NOT TAKEN: {len(missed)}" if missed else "every shot taken"))
    return 1 if missed else 0


if __name__ == "__main__":
    sys.exit(main())
