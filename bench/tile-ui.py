#!/usr/bin/env python
"""T-369 (D-394, DESIGN 40.10): a video tile's controls, blik's own (`tile_ui = "blik"`) against uosc's line with
blik's buttons (`tile_ui = "uosc"`), measured (image_viewer_organizator:B-98).
  python -I bench/tile-ui.py [--counts 4,16] [--clicks 10] [--secs 20] [--uosc DIR] [--quick] [--tag T]
  python -I bench/tile-ui.py --selftest
One window per UI and count on bench_kit's headless sway (1920x1080 by default), its bar off, uosc in the window's
mpv profile (a bare blik tile loads none of it, D-394); n helper tiles on a synthetic 720p30 H.264 clip, looping,
each at its own offset (tile-stress.py's clips, sockets and drop counters). Per UI and count:
  click_ms_p50 / click_ms_max  a pause click on tile 1 to the tile's `pause` change on its socket, ms from the
                               press (held 50 ms, bench_kit's click): the pause button on blik's strip (its rect
                               from blik's --verbose strip line); uosc's play-pause control (uosc prints no
                               rects: its height is found by a first click around uosc 5.13's defaults);
                               --clicks clicks 0.65 s apart
  click_misses                 clicks with no change within 2 s; the note names each missed click (1-based),
                               and the log prints the window's press, row, strip and focus lines around it (T-471)
  cpu_pct                      the window's process tree over --secs while the pointer circles the window, each
                               tile's controls showing as it passes, % of one core
  drop_pct_max                 the worst tile's dropped + late frames over that time, % of its frames
  frame_p95_ms                 the window's frame gaps then
The rule, stated before the run (D-394): the UI with the faster click p50 wins the speed half, provided neither
drops over 1 % of a tile's frames; the look is the owner's side by side (h183). Both UIs read the change through
the same tile socket, so the socket's own delay is in both.
--quick is the shortest form bench_kit runs first: count 4, 3 clicks, 5 s."""
import argparse
import importlib.util
import math
import os
import re
import socket
import statistics
import subprocess
import sys
import time
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
sys.path.insert(0, str(ROOT / "bench"))
import bench_kit  # noqa: E402
from bench_kit import results  # noqa: E402
from bench_kit.probes.procstat import Tree, cpu_pct  # noqa: E402
from mpv_ipc import Ipc, Proc, wait_for  # noqa: E402

bench_kit.require("0.4")

# tile-stress.py's screen, clip, socket and counter code (its name has a dash: loaded by path)
_spec = importlib.util.spec_from_file_location("tile_stress", ROOT / "bench" / "tile-stress.py")
ts = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ts)

BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
UOSC = Path(os.environ.get("BLIK_UOSC", Path.home() / ".local" / "share" / "mpvtender" / "plugins" / "uosc" / "src"
                           / "uosc"))
SCRATCH = ROOT / "bench" / "scratch" / "tile-ui"
OUT = ROOT / "bench" / "results"
UIS = ("blik", "uosc")
CLICK_GAP = 0.65  # s between clicks: egui takes two within 0.3 s for a double (video-test's measured gap)
CHANGE_S = 2.0  # a click whose change does not come within this is a miss
DROP_RULE = 1.0
# uosc 5.13's defaults: controls 32 px, 2 px apart, an 8 px margin, above its 40 px timeline (uosc.conf)
UOSC_SIZE, UOSC_SPACING, UOSC_MARGIN = 32, 2, 8
UOSC_HEIGHTS = (64, 56, 72, 48, 80)  # px above the tile's bottom tried for the controls' middle
PLAY_PAUSE = 2  # its place in blik's line (video.rs UOSC_TILE_BUTTONS)
CIRCLE_HZ = 60  # the pointer's moves per second while it circles


def log(msg):
    print(f"tile-ui: {msg}", flush=True)


def uosc_x(tile, place):
    """The middle x (window px) of uosc's control at `place` (0-based) in a tile at window rect `tile`."""
    return tile[0] + UOSC_MARGIN + place * (UOSC_SIZE + UOSC_SPACING) + UOSC_SIZE // 2


def tile_button(lines, n, name):
    """Tile n's button `name` as blik's last line for its strip (0.6.142: pause and the other playing buttons) or
    its row gives it: (x, y, w, h) window px, or None when that one hid after its line or never showed."""
    for kind in ("strip", "buttons"):
        for x in reversed(lines):
            if x == f"blik: tile {kind} hidden":
                break
            m = re.match(rf"blik: tile {n} {kind} (.*)$", x)
            if m:
                for part in m.group(1).split("; "):
                    label, _, at = part.partition(" at ")
                    if label == name:
                        return tuple(int(float(v)) for v in at.split(","))
                break
    return None


def tile_rects(lines):
    """The tiles' rects (window px) from blik's last `blik: tiles N LAYOUT focus K: x,y,w,h ...` line."""
    for x in reversed(lines):
        m = re.match(r"blik: tiles \d+ \w+ focus \d+( filled)?: (.*)$", x)
        if m:
            return [tuple(float(v) for v in r.split(",")) for r in m.group(2).split()]
    return []


def change_after(timed, t0, before):
    """The monotonic time of the first `pause` property-change after t0 whose value is not `before`, or None."""
    for t, m in timed:
        if t >= t0 and m.get("event") == "property-change" and m.get("name") == "pause" \
                and m.get("data") is not None and m.get("data") != before:
            return t
    return None


def p50(xs):
    return statistics.median(xs) if xs else None


def circle(cx, cy, r, k, steps):
    """The k-th of `steps` points on a circle of radius r around (cx, cy), as ints."""
    a = 2 * math.pi * k / steps
    return int(cx + r * math.cos(a)), int(cy + r * math.sin(a))


class Run:
    """One window of n tiles under one UI; its pointer moves guarded by a focus check (a headless sway, but the
    rule is the same everywhere)."""

    def __init__(self, screen, ptr, ui, n, clip, cfg, mpvdir):
        self.screen, self.ptr, self.ui, self.n = screen, ptr, ui, n
        env = screen.env(f"blik-tile-ui-{ui}-{n}")
        self.win = ts.SOCKS / "w.sock"
        self.w = Proc([str(BLIK), "--verbose", "--tiles", "--config", str(cfg), f"--mpv-config={mpvdir}",
                       "--mpv-profile=t369", f"--input-ipc-server={self.win}"], env)
        self.helpers, self.tiles = [], []
        self.env, self.clip, self.cfg = env, clip, cfg
        self.last_click = 0.0

    def start(self):
        """The window fullscreen and every tile playing: "" or why not."""
        if not wait_for(lambda: ts.answers(self.win), ts.START_S):
            return f"the window did not answer within {ts.START_S:.0f} s"
        self.size = self.screen.fullscreen(self.w.proc.pid)
        if self.size is None:
            return "the window did not go fullscreen"
        for k in range(self.n):
            sock = ts.SOCKS / f"t{k}.sock"
            h = Proc([str(BLIK), f"--tile-into={self.win}", "--config", str(self.cfg), f"--input-ipc-server={sock}",
                      str(self.clip)], self.env)
            self.helpers.append(h)
            if not wait_for(lambda s=sock, h=h: ts.answers(s) or h.proc.poll() is not None, ts.START_S) \
                    or h.proc.poll() is not None:
                return f"tile {k + 1}: its socket did not answer"
            t = Ipc(sock, timeout=5)
            self.tiles.append(t)
            if not wait_for(lambda t=t: (t.get("duration") or 0) > 0, ts.START_S):
                return f"tile {k + 1}: no duration"
            t.cmd("set_property", "loop-file", "inf")
            t.cmd("seek", round((k * 2.9) % (ts.CLIP_S - 2), 1), "absolute")
            for i, name in enumerate(ts.COUNTERS, start=1):
                t.cmd("observe_property", i, name)
        self.tiles[0].cmd("observe_property", 9, "pause")
        for k, t in enumerate(self.tiles):
            if not wait_for(lambda t=t: (t.get("time-pos") or -1) >= 0 and t.get("pause") is False, ts.START_S):
                return f"tile {k + 1} did not play"
        if not wait_for(lambda: len(tile_rects(self.w.out)) == self.n, 10):
            return f"blik never printed {self.n} tile rects"
        return ""

    def focused(self):
        node = self.screen.node(self.w.proc.pid) or {}
        return bool(node.get("focused"))

    def frames(self):
        return sum(1 for x in self.w.out if x.startswith("blik: frame "))

    def move(self, x, y):
        """The pointer to window px (x, y) twice, a pixel apart (egui and uosc wake on motion), each move waiting
        for a window frame (1 s at most)."""
        if not self.focused():
            raise RuntimeError("tile-ui: blik is not focused - move not sent")
        for dx in (0, 1):
            f0 = self.frames()
            self.ptr.move_to(int(x) + dx, int(y))
            wait_for(lambda f0=f0: self.frames() > f0, 1.0)

    def click(self):
        """A left click CLICK_GAP after the last one: the ms from the press to tile 1's pause change, or None."""
        if not self.focused():
            raise RuntimeError("tile-ui: blik is not focused - click not sent")
        wait = CLICK_GAP - (time.monotonic() - self.last_click)
        if wait > 0:
            time.sleep(wait)  # measured: egui takes two clicks within 0.3 s for a double
        before = self.tiles[0].get("pause")
        t0 = time.monotonic()
        self.ptr.click("left")
        self.last_click = time.monotonic()
        t = self.tiles[0]

        def changed():
            with t.lock:
                return change_after(list(t.timed), t0, before)
        got = wait_for(changed, CHANGE_S)
        return (got - t0) * 1000.0 if got else None

    def target(self, uosc_up):
        """Where tile 1's pause control is now (window px), its strip shown first for blik's UI."""
        tile = tile_rects(self.w.out)[0]
        if self.ui == "uosc":
            return uosc_x(tile, PLAY_PAUSE), tile[1] + tile[3] - uosc_up
        self.move(tile[0] + tile[2] * 0.5, tile[1] + tile[3] * 0.5)
        wait_for(lambda: tile_button(self.w.out, 1, "pause"), 2)
        b = tile_button(self.w.out, 1, "pause")
        if b is None:
            said = [x for x in self.w.out if x.startswith("blik: tile ")][-6:]
            raise RuntimeError(f"tile-ui: blik showed no pause button on tile 1; its last tile lines: {said}")
        return b[0] + b[2] // 2, b[1] + b[3] // 2

    def clicks(self, count):
        """`count` measured pause clicks: (the ms of each that changed, misses, the uosc height used)."""
        up = None
        if self.ui == "uosc":
            # uosc's controls' height: the first height whose click changes the pause (not measured)
            for h in UOSC_HEIGHTS:
                x, y = self.target(h)
                self.move(x, y)
                if self.click() is not None:
                    up = h
                    break
            if up is None:
                return [], count, None
        ms, missed = [], []
        for k in range(count):
            n0 = len(self.w.out)
            x, y = self.target(up)
            self.move(x, y)
            got = self.click()
            if got is None:
                missed.append(k + 1)
                self.said_around(k + 1, n0, (x, y))
            else:
                ms.append(got)
        return ms, missed, up

    def said_around(self, k, n0, at):
        """T-471: a missed click's story, the window's press, row, strip and focus lines from its move on."""
        keep = re.compile(r"blik: (tiles (press|release) |tile \d+ (buttons|button |focus|strip)|tile (buttons|strip) "
                          r"hidden|tiles \d+ \w+ focus )")
        lines = [x for x in self.w.out[n0:] if keep.match(x)]
        log(f"{self.ui} {self.n} tiles: click {k} missed, aimed at {at[0]},{at[1]}; the window said "
            f"({len(lines)} lines):")
        for x in lines[-24:]:
            print(f"    {x[:200]}", flush=True)

    def circling(self, secs):
        """CPU, drops and frame gaps over `secs` while the pointer circles the window."""
        tree = Tree(self.w.proc.pid)
        cx, cy = self.size[0] / 2, self.size[1] / 2
        r = 0.35 * min(self.size)
        steps = int(CIRCLE_HZ * 4)  # one turn in 4 s
        a, t0, m0 = tree.sample(), int(time.time() * 1000), time.monotonic()
        k = 0
        end = time.monotonic() + secs
        while time.monotonic() < end:
            if not self.focused():
                raise RuntimeError("tile-ui: blik is not focused - circle stopped")
            self.ptr.move_to(*circle(cx, cy, r, k, steps))
            k += 1
            time.sleep(1.0 / CIRCLE_HZ)  # the pointer's pace, a rate the bench sets, not a wait for an event
        b, t1, m1 = tree.sample(), int(time.time() * 1000), time.monotonic()
        per = []
        for t in self.tiles:
            with t.lock:
                timed = list(t.timed)
            per.append([ts.counted(timed, name, m0, m1) for name in ts.COUNTERS])
        frames = ts.FPS * (m1 - m0)
        drops = [100.0 * ((d or 0) + (late or 0)) / frames for d, late in per]
        gaps = ts.gaps(self.w.out, t0, t1)
        return {"cpu_pct": (cpu_pct(a, b), "the window's tree, the pointer circling"),
                "drop_pct_max": (max(drops), f"{self.n} tiles; dropped + late"),
                "frame_p95_ms": (ts.p95(gaps), f"{len(gaps)} frames")}

    def stop(self):
        for t in self.tiles:
            t.close()
        for h in self.helpers:
            h.stop()
        self.w.stop()
        for f in ts.SOCKS.iterdir():
            f.unlink(missing_ok=True)


def selftest():
    """The parsers and the geometry, on lines blik prints (bench-test)."""
    assert uosc_x((100.0, 0.0, 640.0, 360.0), 0) == 124
    assert uosc_x((100.0, 0.0, 640.0, 360.0), 2) == 192
    lines = ["blik: tile 1 buttons info at 50,8,28,28; close at 90,8,28,28",
             "blik: tile 1 strip prev at 2,516,24,24; pause at 50,516,24,24; band at 122,516,814,24; sound at "
             "936,516,24,24",
             "blik: tiles 4 grid focus 1: 2,2,958,538 962,2,958,538 2,542,958,538 962,542,958,538"]
    assert tile_button(lines, 1, "pause") == (50, 516, 24, 24)
    assert tile_button(lines, 1, "close") == (90, 8, 28, 28)
    assert tile_button(lines, 2, "pause") is None
    assert tile_button([*lines, "blik: tile strip hidden"], 1, "pause") is None
    assert tile_button([*lines, "blik: tile strip hidden"], 1, "close") == (90, 8, 28, 28)
    assert tile_rects(lines)[3] == (962.0, 542.0, 958.0, 538.0)
    ev = [(1.0, {"event": "property-change", "name": "pause", "data": False}),
          (2.0, {"event": "property-change", "name": "time-pos", "data": 3.0}),
          (2.5, {"event": "property-change", "name": "pause", "data": False}),
          (2.7, {"event": "property-change", "name": "pause", "data": True})]
    assert change_after(ev, 1.5, False) == 2.7
    assert change_after(ev, 3.0, False) is None
    assert p50([30.0, 10.0, 20.0]) == 20.0 and p50([]) is None
    assert circle(100, 100, 10, 0, 4) == (110, 100) and circle(100, 100, 10, 1, 4) == (100, 110)
    print("tile-ui selftest: ok")


def main():
    if sys.argv[1:] == ["--selftest"]:
        selftest()
        return
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--counts", default="4,16")
    ap.add_argument("--uis", default=",".join(UIS))
    ap.add_argument("--clicks", type=int, default=10)
    ap.add_argument("--secs", type=float, default=20.0)
    ap.add_argument("--mode", default="1920x1080", help="the private sway's output mode")
    ap.add_argument("--uosc", default=str(UOSC), help="uosc's script folder (uosc 5.13)")
    ap.add_argument("--quick", action="store_true", help="count 4, 3 clicks, 5 s: the shortest form")
    ap.add_argument("--tag", default="")
    # rule 35: a run has a time budget; a UI and count is not started once it is spent
    ap.add_argument("--budget-min", type=float, default=12.0, help="stop starting runs after this many minutes")
    args = ap.parse_args()
    if args.quick:
        args.counts, args.clicks, args.secs = "4", 3, 5.0
    uosc = Path(args.uosc)
    if not (uosc / "main.lua").is_file():
        raise SystemExit(f"tile-ui: no uosc at {uosc} (--uosc DIR, its main.lua inside)")
    if not BLIK.exists():
        raise SystemExit(f"tile-ui: no blik at {BLIK} (just bench-build, or BLIK=)")
    counts = [int(c) for c in args.counts.split(",")]
    uis = args.uis.split(",")
    host = socket.gethostname()
    out = OUT / f"{date.today()}-{host}-tile-ui{'-quick' if args.quick else ''}{'-' + args.tag if args.tag else ''}.csv"
    OUT.mkdir(parents=True, exist_ok=True)
    version = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True, check=False).stdout.strip()
    SCRATCH.mkdir(parents=True, exist_ok=True)
    mpvdir = SCRATCH / "mpv"
    mpvdir.mkdir(exist_ok=True)
    (mpvdir / "mpv.conf").write_text(f"[t369]\nosc=no\nscripts-append={uosc}\n")
    cfgs = {}
    for ui in uis:
        cfgs[ui] = SCRATCH / f"tiles-{ui}.toml"
        cfgs[ui].write_text(f'[ui]\nchrome = "minimal"\n\n[video]\ntiles = 99\ntiles_bar = "off"\n'
                            f'tiles_layout = "grid"\ntile_ui = "{ui}"\n')
    clip = ts.clip("h264", "1280x720")
    screen = ts.Screen("headless", args.mode)
    from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415

    ptr = VirtualPointer(screen.rig.driver_env())
    w = results.Writer(out, {"bench": "bench/tile-ui.py (T-369, B-98)", "rig": "headless", "mode": args.mode,
                             "clip": f"1280x720 h264 {ts.FPS} fps {ts.CLIP_S} s, looping", "clicks": args.clicks,
                             "secs": args.secs, "rule": "the faster click p50, neither UI dropping over "
                             f"{DROP_RULE} % of a tile's frames"})
    t_all = time.monotonic()
    plan = [(ui, n) for n in counts for ui in uis]
    try:
        for i, (ui, n) in enumerate(plan):
            spent = time.monotonic() - t_all
            if spent > args.budget_min * 60:
                log(f"{ui} {n} tiles and the rest not run: the budget of {args.budget_min:.0f} min is spent")
                w.row(contender=ui, version=version, condition=f"{ui}-{n}", metric="click_ms_p50", unit="ms",
                      run=n, value="", valid="no", note=f"not run: the budget of {args.budget_min:.0f} min was spent")
                break
            log(f"run {i + 1} of {len(plan)}: {ui}, {n} tiles ({spent:.0f} s so far)")
            run = Run(screen, ptr, ui, n, clip, cfgs[ui], mpvdir)
            try:
                why = run.start()
                if why:
                    log(f"{ui} {n} tiles: {why}")
                    w.row(contender=ui, version=version, condition=f"{ui}-{n}", metric="click_ms_p50", unit="ms",
                          run=n, value="", valid="no", note=why)
                    continue
                ms, missed, up = run.clicks(args.clicks)
                misses = len(missed)
                rows = {"click_ms_p50": (p50(ms), f"{len(ms)} clicks" + (f"; uosc {up} px up" if up else "")),
                        "click_ms_max": (max(ms) if ms else None, ""),
                        "click_misses": (misses, f"of {args.clicks}, no change within {CHANGE_S:.0f} s"
                                         + (f"; missed: {' '.join(map(str, missed))}" if missed else ""))}
                rows.update(run.circling(args.secs))
            finally:
                run.stop()
            for metric, (value, note) in rows.items():
                w.row(contender=ui, version=version, condition=f"{ui}-{n}", metric=metric,
                      unit={"cpu_pct": "pct", "drop_pct_max": "pct", "click_misses": "count"}.get(metric, "ms"),
                      run=n, value="" if value is None else round(value, 2), valid="no" if value is None else "yes",
                      note=note)
            log(f"{ui} {n} tiles: click p50 {rows['click_ms_p50'][0] or 0:.0f} ms, max "
                f"{rows['click_ms_max'][0] or 0:.0f} ms, {misses} missed; cpu {rows['cpu_pct'][0]:.0f} %, worst tile "
                f"drops {rows['drop_pct_max'][0]:.2f} %, frame p95 {rows['frame_p95_ms'][0] or 0:.1f} ms")
    finally:
        w.close()
        screen.down()
    log(f"results in {out}, {time.monotonic() - t_all:.0f} s")


if __name__ == "__main__":
    main()
