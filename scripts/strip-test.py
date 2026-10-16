#!/usr/bin/env python
"""T-085 acceptance test: the strip view's keys (D-177), headless.

Runs blik in bench_kit's private headless sway (never the owner's screen) on bench/images/public-strips
(T-084: a 1600x6160 strip, a 1600x12360 one, a 1600x12000 one without gutters, then a photo), with scratch
config folders and the chrome set to minimal. Keys go through the kit's virtual keyboard, the wheel and
Ctrl+wheel through its virtual pointer (bench_kit >= 0.2.33), each after a focus guard. It reads blik's
--verbose lines: `blik: strip <what> at <pos> of <range> zoom <z>` (pos 0 = the strip's top) and
`blik: showing <path> ... texture WxH`.

BLIK=<a blik> picks the binary (default target/release/blik). usage: python -I scripts/strip-test.py
"""

import os
import re
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SCRATCH = ROOT / "bench" / "scratch" / "strip"
PICS = ROOT / "bench" / "images" / "public-strips"
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
RESULTS = []
STRIP = re.compile(r"^blik: strip (\w+) at (-?[0-9]+) of ([0-9]+) zoom")
STRIP_ZOOM = re.compile(r"^blik: strip \w+ at -?[0-9]+ of [0-9]+ zoom ([0-9.]+)")


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + detail) if detail and not ok else ''}", flush=True)
    return ok


def wait_for(pred, timeout=10.0):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        v = pred()
        if v:
            return v
        time.sleep(0.02)
    return pred()


class Blik:
    def __init__(self, env, *args):
        self.out = []
        self.proc = subprocess.Popen([str(BLIK), "--verbose", *args], env=env, cwd=SCRATCH,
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
    import json  # noqa: PLC0415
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
        n_s, n_v = len(b.strips()), len(b.showing())
        if not focused_pid(drv) == b.proc.pid:
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)
        if want_strips:
            wait_for(lambda: len(b.strips()) >= n_s + want_strips, 5)
        if want_showing:
            wait_for(lambda: len(b.showing()) >= n_v + want_showing, 8)
        time.sleep(0.15)

    def wheel(n):
        """n wheel notches (positive = down) over blik's window; waits until the smooth scroll settles."""
        if not focused_pid(drv) == b.proc.pid:
            raise RuntimeError(f"blik is not focused - wheel {n} not sent")
        ptr.scroll(n)
        seen, quiet = len(b.strips()), time.monotonic()
        while time.monotonic() - quiet < 0.4:
            time.sleep(0.05)
            if len(b.strips()) != seen:
                seen, quiet = len(b.strips()), time.monotonic()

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
        tex = re.search(r"texture ([0-9]+)x([0-9]+)", shown)
        check("b: decoded at the window's width, height capped at 8192 (not a fit sliver)",
              tex and int(tex.group(2)) == 8192 and int(tex.group(1)) > 600, shown)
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


def main():
    if not BLIK.exists():
        print(f"no {BLIK}: run `just bench-build` first", file=sys.stderr)
        return 2
    if not (PICS / "a-strip-5-gutters.png").exists():
        print("no public-strips set: python -I bench/make-sets.py --set public-strips", file=sys.stderr)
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
        run(rig, kb, ptr)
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
