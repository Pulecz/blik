#!/usr/bin/env python
"""T-085 / T-115 acceptance test: the strip view's keys (D-177) and its tiles (D-178), headless.

Runs blik in bench_kit's private headless sway (never the owner's screen) on bench/images/public-strips
(T-084: a 1600x6160 strip, a 1600x12360 one, a 1600x12000 one without gutters, then a photo), with scratch
config folders and the chrome set to minimal. Keys go through the kit's virtual keyboard, the wheel and
Ctrl+wheel through its virtual pointer (bench_kit >= 0.2.33), each after a focus guard. It reads blik's
--verbose lines: `blik: strip <what> at <pos> of <range> zoom <z>` (pos 0 = the strip's top) and
`blik: showing <path> ... texture WxH`.

BLIK=<a blik> picks the binary (default target/release/blik); ONLY=slideshow runs the slideshow's checks alone. usage: python -I scripts/strip-test.py
"""

import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True  # importing suite_waits leaves no __pycache__ in scripts/
import suite_waits  # noqa: E402
from suite_waits import key_done  # noqa: E402
import bench_sets  # noqa: E402
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SCRATCH = ROOT / "bench" / "scratch" / "strip"
PICS = SCRATCH / "sets" / "public-strips"  # D-298: a local copy of bench/images (the NAS), staged in main()
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
# T-115's seam check: a build with bench-knobs tiles a strip under the limit (`just bench-build-knobs`)
KNOBS = Path(os.environ.get("BLIK_KNOBS", ROOT / "target" / "bench-knobs" / "release" / "blik")).absolute()
TALL = SCRATCH / "tall"  # a generated 1600 x 32000 strip (public-strips' CC0 frames stacked) and the photo
RESULTS = []
STRIP = re.compile(r"^blik: strip (\w+) at (-?[0-9]+) of ([0-9]+) zoom")
STRIP_ZOOM = re.compile(r"^blik: strip \w+ at -?[0-9]+ of [0-9]+ zoom ([0-9.]+)")


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + detail) if detail and not ok else ''}", flush=True)
    return ok


def wait_for(pred, timeout=10.0, period=0.02):
    return suite_waits.wait_for(pred, timeout, period)


def strips_quiet(b, quiet_s, timeout):
    """True once no new `blik: strip` line came for `quiet_s` s: the smooth scroll or zoom settled."""
    state = {"n": len(b.strips()), "t": time.monotonic()}

    def quiet():
        n = len(b.strips())
        if n != state["n"]:
            state.update(n=n, t=time.monotonic())
        return time.monotonic() - state["t"] >= quiet_s

    return wait_for(quiet, timeout, 0.05)


class Blik:
    def __init__(self, env, *args, binary=None):
        self.out = []
        self.proc = subprocess.Popen([str(binary or BLIK), "--verbose", *args], env=env, cwd=SCRATCH,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                     start_new_session=True)
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        for line in self.proc.stdout:
            self.out.append(line.rstrip("\n"))

    def strips(self):
        return [m.groups() for m in (STRIP.match(line) for line in self.out) if m]

    def zoom(self):
        return float([m.group(1) for m in map(STRIP_ZOOM.match, self.out) if m][-1])

    def showing(self):
        return [line for line in self.out if line.startswith("blik: showing ")]

    def stop(self):
        """By the recorded pid only (never by name)."""
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(3)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(3)


def focused_pid(drv):
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True,
                                     text=True, check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("focused"):
            return n.get("pid")
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def run(rig, kb, ptr):
    drv = rig.driver_env()
    env = rig.env_for("blik-strip", fresh=True)
    conf = SCRATCH / "strip.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n')
    b = Blik(env, "--config", str(conf), str(PICS))

    def key(k, want_strips=None, want_showing=None):
        n_s, n_v, n0 = len(b.strips()), len(b.showing()), len(b.out)
        if not focused_pid(drv) == b.proc.pid:
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)
        if want_strips:
            wait_for(lambda: len(b.strips()) >= n_s + want_strips, 5)
        if want_showing:
            wait_for(lambda: len(b.showing()) >= n_v + want_showing, 8)
        key_done(b, n0, 0.45)  # the key's frame ran to its end

    def wheel(n):
        """n wheel notches (positive = down) over blik's window; waits until the smooth scroll settles."""
        if not focused_pid(drv) == b.proc.pid:
            raise RuntimeError(f"blik is not focused - wheel {n} not sent")
        ptr.scroll(n)
        strips_quiet(b, 0.4, 10)

    try:
        check("the first strip opens", wait_for(lambda: b.strips(), 15), str(b.out[-3:]))
        check("blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))
        what, pos, rng = b.strips()[0]
        check("a: opens at its top", (what, pos) == ("open", "0"), str(b.strips()[0]))
        rng = int(rng)
        check("a: taller than the window (something to scroll)", rng > 0, str(rng))
        key("Page_Down", want_strips=1)
        _, pos, _ = b.strips()[-1]
        check("PageDown moves down by most of a screen", 500 < int(pos) <= rng, pos)
        key("End", want_strips=1)
        _, pos, r = b.strips()[-1]
        check("End goes to the bottom", int(pos) == int(r), f"{pos} of {r}")
        key("Page_Up", want_strips=1)
        _, pos2, _ = b.strips()[-1]
        check("PageUp moves up", int(pos2) < int(pos), f"{pos2} after {pos}")
        key("Home", want_strips=1)
        _, pos, _ = b.strips()[-1]
        check("Home goes to the top", pos == "0", pos)
        wheel(3)
        what, pos, _ = b.strips()[-1]
        check("the wheel scrolls down", what == "wheel" and int(pos) > 0, str(b.strips()[-1]))
        wheel(-6)
        what, pos, _ = b.strips()[-1]
        check("the wheel scrolls back up, to the top", what == "wheel" and pos == "0", str(b.strips()[-1]))
        zoom0 = b.zoom()
        with kb.held("ctrl"):
            wheel(-1)
        check("Ctrl+wheel zooms", b.strips()[-1][0] == "zoom" and b.zoom() != zoom0, f"{zoom0} -> {b.zoom()}")
        with kb.held("ctrl"):
            wheel(1)
        check("Ctrl+wheel the other way zooms back", abs(b.zoom() - zoom0) < 0.02, f"{zoom0} -> {b.zoom()}")
        key("Home", want_strips=1)
        key("End", want_strips=1)
        key("space", want_showing=1, want_strips=1)
        shown = b.showing()[-1]
        check("Space at the bottom opens the next picture", "b-strip-10-gutters" in shown, shown)
        check("b: opens at its top", b.strips()[-1][:2] == ("open", "0"), str(b.strips()[-1]))
        tex = re.search(r"texture ([0-9]+)x([0-9]+) tiles ([0-9]+)", shown)
        check("b: full height 12360 over the 8192 limit, in tiles (T-115)",
              tex and int(tex.group(2)) == 12360 and int(tex.group(1)) > 600 and int(tex.group(3)) >= 3, shown)
        key("End", want_strips=1)
        key("space", want_showing=1)
        key("End", want_strips=1)
        key("space", want_showing=1)
        shown = b.showing()[-1]
        check("after the strips, the photo", "d-photo" in shown, shown)
        n = len(b.strips())
        key("Home", want_showing=1)
        shown = b.showing()[-1]
        check("Home on a photo goes to the first picture, as always", "a-strip-5-gutters" in shown, shown)
        check("the first strip opens at its top again", wait_for(lambda: len(b.strips()) > n, 5)
              and b.strips()[-1][:2] == ("open", "0"), str(b.strips()[-1:]))
    finally:
        b.stop()


def window_height(drv, pid):
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True,
                                     text=True, check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("pid") == pid:
            return n["rect"]["height"]
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def ipc(b, sock, *words):
    """One command over blik's socket; blik answers when it ran."""
    s = wait_for(lambda: connect(sock), 10)
    with s:
        s.sendall(json.dumps({"command": list(words)}).encode() + b"\n")
        return s.recv(4096)


def connect(sock):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    try:
        s.connect(str(sock))
        return s
    except OSError:
        s.close()
        return None


def watch(b, done, secs):
    """[(when it came, line)] of `b` until `done(lines)`."""
    timeline = []

    def record():
        while len(timeline) < len(b.out):
            timeline.append((time.monotonic(), b.out[len(timeline)]))
        return done([x for _, x in timeline])

    wait_for(record, secs, 0.01)
    return timeline


def walk_of(timeline):
    return [(t, *STRIP.match(x).groups()) for t, x in timeline if STRIP.match(x)]


def reading(rig, name, view, files, done, secs, then=None, last=None):
    """A slideshow of 1.6 s a page and 0.6 s a screen, with no input: (its lines, the window's height)."""
    conf = SCRATCH / f"{name}.toml"
    conf.write_text(f'[view]\nslideshow_scroll_secs = 0.6\n{view}[ui]\nchrome = "minimal"\n')
    sock = Path(tempfile.mkdtemp(prefix="blik-", dir=os.environ.get("XDG_RUNTIME_DIR"))) / name
    b = Blik(rig.env_for(f"blik-{name}", fresh=True), "--config", str(conf), "--image-display-duration=1.6",
             f"--input-ipc-server={sock}", *files)
    try:
        if then:
            wait_for(lambda: b.showing(), 15)
            then(b, sock)
        timeline = watch(b, done, secs)
        if last:
            last(b, sock)
        return timeline, window_height(rig.driver_env(), b.proc.pid)
    finally:
        b.stop()
        shutil.rmtree(sock.parent)


def check_steps(name, walk, end, h):
    """The first page of `walk` read in steps from its top to its bottom, `end` = when the next page came."""
    slides = [(t, int(pos), int(rng)) for t, what, pos, rng in walk if what == "slide" and t < end]
    if not check(f"{name}: it goes down with no input", len(slides) >= 2, str(walk[:6])):
        return
    rng = slides[0][2]
    steps = [y[1] - x[1] for x, y in zip([(0, 0, 0), *slides], slides)]
    check(f"{name}: each step is 75 % of the window (PgDn's 90 % stays the keys')",
          all(abs(d - 0.75 * h) <= 2 for d in steps[:-1]), f"steps {steps}, window {h}")
    check(f"{name}: the last step stops at the bottom", slides[-1][1] == rng and steps[-1] <= 0.75 * h + 2,
          f"last {slides[-1][1]} of {rng}")
    gaps = [y[0] - x[0] for x, y in zip(slides, slides[1:])]
    check(f"{name}: a step takes slideshow_scroll_secs (0.6)", all(0.45 <= g <= 0.95 for g in gaps),
          str([f"{g:.2f}" for g in gaps]))
    check(f"{name}: the last screen waits the page's own seconds (1.6), then the next page comes",
          1.4 <= end - slides[-1][0] <= 2.2, f"{end - slides[-1][0]:.2f} s")


def run_slideshow(rig):
    """D-191, D-500 (T-602): a slideshow reads a strip down, 75 % of the window at a time or in even motion, with
    no input, and a comic's page at the width; the last screen has the page's own time, then the next page shows."""
    def next_strip(lines):
        return any("b-strip-10-gutters" in x for x in lines if x.startswith("blik: showing "))

    for name, view in (("slide", ""), ("smooth", 'slideshow_scroll = "smooth"\n')):
        timeline, h = reading(rig, f"strip-{name}", view, [str(PICS)], next_strip, 40)
        walk = walk_of(timeline)
        check(f"{name}: the strip opens at its top", walk and walk[0][1:3] == ("open", "0"), str(walk[:1]))
        end = next((t for t, x in timeline if x.startswith("blik: showing ") and "b-strip-10" in x), 0)
        if name == "slide":
            check_steps(name, walk, end, h)
            rng = walk[0][3]
            last = max((t for t, what, _, r in walk if what == "slide" and r == rng), default=0)
            between = [w for w in walk if last < w[0] < end and w[3] == rng]
            check("slide: no line of the old strip between its bottom and the next picture", not between, str(between))
            continue
        glide = [w for w in walk if w[1] == "glide"]
        bottom = [w for w in walk if w[1] == "slide" and w[0] < end]
        if check("smooth: one motion from the top to the bottom", len(glide) == 1 and len(bottom) == 1
                 and glide[0][2] == "0" and bottom[0][2] == bottom[0][3], str(walk[:6])):
            check("smooth: the top stays a step's time (0.6)", 0.45 <= glide[0][0] - walk[0][0] <= 0.95,
                  f"{glide[0][0] - walk[0][0]:.2f} s")
            takes, wants = bottom[0][0] - glide[0][0], int(bottom[0][3]) / (0.75 * h) * 0.6
            check("smooth: 75 % of the window a step's time", 0.9 * wants <= takes <= 1.2 * wants,
                  f"{takes:.2f} s, {wants:.2f} expected")
            check("smooth: the last screen waits the page's own seconds (1.6)", 1.4 <= end - bottom[0][0] <= 2.2,
                  f"{end - bottom[0][0]:.2f} s")
    run_comic(rig)


def run_comic(rig):
    """D-500, D-501: a comic at the scale "the width": the scale holds for the book, a page starts at its top."""
    import io  # noqa: PLC0415
    import zipfile  # noqa: PLC0415
    from PIL import Image  # noqa: PLC0415
    book = SCRATCH / "book.cbz"
    with zipfile.ZipFile(book, "w") as z:
        for i, rgb in enumerate(((200, 90, 60), (60, 140, 90), (70, 90, 200)), 1):
            page = io.BytesIO()
            Image.new("RGB", (800, 1240), rgb).save(page, "PNG")
            z.writestr(f"p{i}.png", page.getvalue())

    def third(lines):
        return any(x.startswith("blik: showing ") and "p3.png" in x for x in lines)

    def slower(b, sock):
        """`[` on the first screen of page 3 and on its last one: the time that runs is the one that changes."""
        wait_for(lambda: sum(w[0] == "open" for w in b.strips()) >= 3, 5)
        ipc(b, sock, "blik", "slideshow_slower")
        ipc(b, sock, "blik", "scroll_bottom")
        ipc(b, sock, "blik", "slideshow_slower")

        def said(line):
            return wait_for(lambda: line in b.out, 3)
        check("comic: `[` changes the screen's time, and on the last screen the page's",
              said("blik: slideshow_scroll_secs=1.1") and said("blik: slideshow_secs=2.1"), str(b.out[-6:]))

    timeline, h = reading(rig, "comic", "", [str(book)], third, 30,
                          then=lambda b, sock: ipc(b, sock, "blik", "scale_width"), last=slower)
    walk = walk_of(timeline)
    second = next((t for t, x in timeline if x.startswith("blik: showing ") and "p2.png" in x), 0)
    end = next((t for t, x in timeline if x.startswith("blik: showing ") and "p3.png" in x), 0)
    opened = [w for w in walk if w[1] == "open"]
    check("comic: at the width a page starts at its top, and so does the next one",
          len(opened) >= 2 and all(w[2] == "0" for w in opened) and opened[1][0] >= second - 0.2, str(opened))
    check_steps("comic, page 1", walk, second, h)
    check_steps("comic, page 2", [w for w in walk if w[0] > second], end, h)


def make_tall():
    """1600 x 32000: a-strip and c-strip stacked until the height (PIL), plus the photo after it."""
    from PIL import Image  # noqa: PLC0415
    TALL.mkdir(parents=True, exist_ok=True)
    out = TALL / "a-tall-32000.png"
    if not out.exists():
        srcs = [Image.open(PICS / n).convert("RGB") for n in ("a-strip-5-gutters.png", "c-strip-10-touching.jpg")]
        strip, y, i = Image.new("RGB", (1600, 32000)), 0, 0
        while y < 32000:
            strip.paste(srcs[i % 2], (0, y))
            y += srcs[i % 2].height
            i += 1
        strip.save(out, compress_level=1)
    photo = TALL / "b-photo.jpg"
    if not photo.exists():
        photo.write_bytes((PICS / "d-photo.jpg").read_bytes())


def focus_on(drv, b):
    return wait_for(lambda: b.strips() and focused_pid(drv) == b.proc.pid, 30)


def run_tall(rig, kb, ptr):
    """T-115: a 1600 x 32000 strip scrolled top to bottom by the wheel at a quarter of the width fit, so the
    tiles come and go; at most 1 % of its frames late."""
    drv = rig.driver_env()
    b = Blik(rig.env_for("blik-strip-tall", fresh=True), "--config", str(SCRATCH / "strip.toml"), str(TALL))
    try:
        check("tall: the 32000 strip opens", focus_on(drv, b), str(b.out[-3:]))
        # the first copy may be at the window's first size; the full decode follows (want_full)
        full = wait_for(lambda: [x for x in b.out if re.search(r"texture 1600x32000 tiles 8", x)], 10)
        check("tall: in tiles at full size, 1600x32000 in 8", full, str(b.out[-3:]))
        for _ in range(12):  # Ctrl+wheel down: zoom out to the 0.25x floor
            if focused_pid(drv) != b.proc.pid:
                raise RuntimeError("blik is not focused - Ctrl+wheel not sent")
            with kb.held("ctrl"):
                ptr.scroll(1)
        # the 0.25x floor reached and the zoom settled (the old fixed 0.5 s x 3 the timeout)
        wait_for(lambda: any((m := STRIP_ZOOM.match(x)) and float(m.group(1)) <= 0.2501 for x in b.out), 1.5)
        strips_quiet(b, 0.2, 1.5)
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError("blik is not focused - wheel not sent")
        ptr.scroll(400, gap=0.008)
        wait_for(lambda: b.strips()[-1][1] == b.strips()[-1][2], 20)
        what, pos, rng = b.strips()[-1]
        check("tall: the wheel reached the bottom", pos == rng, str(b.strips()[-1]))
        n_tiles = len({line.split()[3] for line in b.out if line.startswith("blik: strip tile ")})
        check("tall: every tile uploaded on the way (8)", n_tiles >= 8, str(n_tiles))
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError("blik is not focused - space not sent")
        kb.tap("space")
        frames = wait_for(lambda: [line for line in b.out if line.startswith("blik: strip frames ")], 8)
        m = frames and re.match(r"blik: strip frames ([0-9]+) late ([0-9]+)", frames[-1])
        print(f"      {frames[-1:]}", flush=True)
        check("tall: at most 1 % of the scroll's frames late", m and int(m.group(1)) >= 100
              and int(m.group(2)) <= int(m.group(1)) // 100, str(frames[-1:]))
    finally:
        b.stop()


def run_seam(rig, kb):
    """T-115: the same strip drawn as one texture and in 256-row tiles (the knobs build both times) at the
    same place, two seams on screen, with the linear filter (`n` twice: auto -> nearest -> linear; auto is
    nearest above 2x, where a tiny UV difference picks the next texel row and no seam can blend): the two
    screens within 2 levels."""
    from PIL import Image, ImageChops  # noqa: PLC0415
    drv = rig.driver_env()
    shots = []
    for name, binary, extra in (("one", KNOBS, {}), ("tiled", KNOBS, {"BLIK_BENCH_TILE_ROWS": "256"})):
        env = rig.env_for(f"blik-strip-{name}", fresh=True) | extra
        b = Blik(env, "--config", str(SCRATCH / "strip.toml"), str(PICS / "a-strip-5-gutters.png"), binary=binary)
        try:
            check(f"seam: {name} opens", focus_on(drv, b), str(b.out[-3:]))
            if name == "tiled":
                check("seam: the knobs build tiles it", " tiles " in b.showing()[-1], b.showing()[-1])
            for _ in range(2):
                if focused_pid(drv) != b.proc.pid:
                    raise RuntimeError("blik is not focused - n not sent")
                n0 = len(b.out)
                kb.tap("n")
                key_done(b, n0, 0.9)  # the filter's frame drawn
            strips_quiet(b, 0.2, 2.4)
            shot = SCRATCH / f"seam-{name}.png"
            subprocess.run(["grim", str(shot)], env=drv, check=True)
            shots.append(shot)
        finally:
            b.stop()
    a, c = (Image.open(s).convert("RGB") for s in shots)
    worst = max(hi for _, hi in ImageChops.difference(a, c).getextrema())
    check("seam: tiles against one texture within 2 levels", worst <= 2, f"max {worst}")
    for s in shots:
        s.unlink()


def main():
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    only = os.environ.get("ONLY")
    if not only and not KNOBS.exists():
        print(f"no {KNOBS}: run `just bench-build-knobs` first (the seam check)", file=sys.stderr)
        return 2
    if not BLIK.exists():
        print(f"no {BLIK}: run `just bench-build` first", file=sys.stderr)
        return 2
    try:
        bench_sets.stage("public-strips", PICS.parent)
    except FileNotFoundError:
        pass
    if not (PICS / "a-strip-5-gutters.png").exists():
        print(f"no public-strips set in {bench_sets.SETS} (the NAS mounted? python -I bench/make-sets.py --set "
              "public-strips)", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard, VirtualPointer  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-strip", SCRATCH / "rig")
    rig.up(gui=True)
    kb = ptr = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        ptr = VirtualPointer(rig.driver_env())
        ptr.move_to(ptr.size[0] // 2, ptr.size[1] // 2)
        run_slideshow(rig)
        if only != "slideshow":
            run(rig, kb, ptr)
            make_tall()
            run_tall(rig, kb, ptr)
            run_seam(rig, kb)
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, the rig still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        if ptr:
            ptr.close()
        rig.down(quiet=True)
    failed = [n for n, ok in RESULTS if not ok]
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
