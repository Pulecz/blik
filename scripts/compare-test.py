#!/usr/bin/env python
"""T-051 acceptance test: blik's compare view (D-136, DESIGN 17).

Runs blik (target/release/blik) in bench_kit's private headless sway - its own Wayland socket on
the GPU, never the owner's screen - presses keys through the kit's virtual keyboard and reads the
window back with grim, probing pixels:

  python -I scripts/compare-test.py            (or: just compare-test)

Checks (T-051's done-when): `d` opens (active left, reference right); `l` moves only the active pane;
zoom while linked zooms both, after `shift+d` only the active one; `z` on a different-size pair gives
equal stripe widths; `v` flips the split; `x` swaps; `shift+x` makes a new reference; `b` held shows
the reference in the active pane, released goes back; Delete trashes only the active picture (a marked
third one stays, one file in the trash), the reference stays; `u` brings it back; Esc closes compare
and blik keeps running. T-159: `--compare-pairs` (an odd count refused; l / h move both panes one
pair; x keeps the pairs; the link, b and z; Esc leaves a plain list). T-331: `a` adds panes (three in
a row, four as 2x2, a fifth refused), ctrl+tab moves the active pane with the pictures in place, the
riffle skips the held pictures, the link zooms them all, shift+a drops the active pane. blik's own IPC socket answers which picture is active and guards focus before
every key. Prints PASS / FAIL per check and exits non-zero on any FAIL.

Every blik is started here and stopped by its recorded pid; the rig stops what it started.
"""
import json
import os
import signal
import socket
import subprocess
import sys
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True  # importing suite_waits leaves no __pycache__ in scripts/
import launch_ledger  # noqa: E402 - T-241's inventory
import suite_waits  # noqa: E402
from suite_waits import frames_after, key_done  # noqa: E402
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SCRATCH = ROOT / "bench" / "scratch" / "compare"
# BLIK=/usr/bin/blik tests the installed package instead (the owner's package test).
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()  # a run may set its own cwd (T-361)
WAIT = 10.0
STRIP_H = 26  # crates/blik/src/compare.rs

ACCENT = (0x54, 0xa0, 0xf0)  # config.rs
RED, GREEN, BLUE, GRAY, WHITE = (200, 40, 40), (40, 200, 40), (40, 40, 200), (128, 128, 128), (255, 255, 255)
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    launch_ledger.check()
    print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + str(detail)) if detail and not ok else ''}", flush=True)
    return ok


def wait_for(pred, timeout=WAIT, step=0.05):
    return suite_waits.wait_for(pred, timeout, step)


def make_pictures(d):
    """Six pictures, sorted by name: four 600x400 colours with a white centre square (20% of each side),
    then two vertical 10 px stripe pictures, 600x400 and 1200x800 (the `z` pair)."""
    from PIL import Image, ImageDraw  # noqa: PLC0415 (only the test needs it)
    d.mkdir(parents=True, exist_ok=True)
    for i, (name, rgb) in enumerate((("red", RED), ("green", GREEN), ("blue", BLUE), ("gray", GRAY)), 1):
        im = Image.new("RGB", (600, 400), rgb)
        ImageDraw.Draw(im).rectangle((240, 160, 359, 239), fill=WHITE)
        im.save(d / f"{i}-{name}.png")
    for i, (w, h) in ((5, (600, 400)), (6, (1200, 800))):
        im = Image.new("RGB", (w, h), (0, 0, 0))
        draw = ImageDraw.Draw(im)
        for x in range(0, w, 20):
            draw.rectangle((x, 0, x + 9, h - 1), fill=WHITE)
        im.save(d / f"{i}-stripes.png")


class Blik:
    """The blik under test: stdout / stderr lines collected in threads."""

    def __init__(self, env, *args, cwd=None):
        self.out, self.err = [], []
        self.proc = subprocess.Popen([str(BLIK), "--verbose", *args], env=env, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE, text=True, start_new_session=True, cwd=cwd)
        launch_ledger.started(self.proc.pid, "blik")
        for stream, sink in ((self.proc.stdout, self.out), (self.proc.stderr, self.err)):
            threading.Thread(target=self._pump, args=(stream, sink), daemon=True).start()

    @staticmethod
    def _pump(stream, sink):
        for line in stream:
            sink.append(line.rstrip("\n"))

    def stop(self):
        """By the recorded pid only (never by name): SIGTERM, then SIGKILL."""
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(3)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(3)


class Ipc:
    """blik's socket, for questions only (which picture is active, focus, the count)."""

    def __init__(self, path):
        self.s = wait_for(lambda: self._connect(path))
        self.rid, self.buf = 0, b""

    @staticmethod
    def _connect(path):
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            s.connect(str(path))
            return s
        except OSError:
            s.close()
            return None

    def get(self, prop):
        self.rid += 1
        self.s.sendall(json.dumps({"command": ["get_property", prop], "request_id": self.rid}).encode() + b"\n")
        self.s.settimeout(WAIT)
        while True:
            while b"\n" in self.buf:
                line, self.buf = self.buf.split(b"\n", 1)
                msg = json.loads(line)
                if msg.get("request_id") == self.rid:
                    return msg.get("data")
            self.buf += self.s.recv(65536)


class Screen:
    """The blik window inside the rig's output, read back with grim."""

    def __init__(self, drv):
        self.drv = drv
        self.shot_path = SCRATCH / "shot.png"
        tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True,
                                         text=True, check=True).stdout)
        found = []

        def walk(n):
            if n.get("app_id") == "blik":
                found.append(n)
            for c in n.get("nodes", []) + n.get("floating_nodes", []):
                walk(c)
        walk(tree)
        n = found[0]
        r, wr = n["rect"], n["window_rect"]
        self.x, self.y, self.w, self.h = r["x"] + wr["x"], r["y"] + wr["y"], wr["width"], wr["height"]
        self.focused = n.get("focused")
        self.img = None

    def grab(self):
        from PIL import Image  # noqa: PLC0415
        subprocess.run(["grim", str(self.shot_path)], env=self.drv, check=True)
        self.img = Image.open(self.shot_path).convert("RGB")
        self.shot_path.unlink()

    def cells(self, stacked=False, n=2):
        """(x, y, w, h) of the picture areas by screen slot, as blik-core's compare::layout cuts them:
        two side by side (or stacked), three in a row, four as 2x2 (T-331)."""
        x, y, w, h, gap = self.x, self.y, self.w, self.h, 4
        if n == 4:
            cw, ch = (w - gap) / 2, (h - gap) / 2
            return [(x + col * (cw + gap), y + row * (ch + gap), cw, ch - STRIP_H)
                    for row in (0, 1) for col in (0, 1)]
        if n == 3:
            cw = (w - 2 * gap) / 3
            return [(x + k * (cw + gap), y, cw, h - STRIP_H) for k in range(3)]
        if stacked:
            ch = (h - gap) / 2
            return [(x, y, w, ch - STRIP_H), (x, y + ch + gap, w, ch - STRIP_H)]
        cw = (w - gap) / 2
        return [(x, y, cw, h - STRIP_H), (x + cw + gap, y, cw, h - STRIP_H)]

    def at(self, px, py):
        """The mean colour of a 5x5 patch."""
        px, py = int(px), int(py)
        pix = [self.img.getpixel((px + dx, py + dy)) for dx in range(-2, 3) for dy in range(-2, 3)]
        return tuple(sum(c[i] for c in pix) // len(pix) for i in range(3))


def near(c, want, tol=45):
    return all(abs(a - b) <= tol for a, b in zip(c, want))


def probe(cell, dx_frac=0.0):
    """A point in a cell: its centre, moved right by `dx_frac` of the fit width of a 3:2 picture."""
    x, y, w, h = cell
    fit_w = min(w, h * 1.5)
    return x + w / 2 + dx_frac * fit_w, y + h / 2


def expect(screen, name, wants, stacked=False, timeout=4.0, n=2):
    """Grab until every (cell index, dx_frac, colour) probe matches, or report the last colours seen."""
    seen = []

    def ok():
        screen.grab()
        cells = screen.cells(stacked, n)
        seen[:] = [screen.at(*probe(cells[i], dx)) for i, dx, _ in wants]
        return all(near(c, want) for c, (_, _, want) in zip(seen, wants))
    return check(name, wait_for(ok, timeout, step=0.1), f"saw {seen}")


def stripes_until(screen, lo, hi, timeout=1.8):
    """Grab until the active / reference stripe width ratio is inside (lo, hi), the new view drawn; the
    last (active, reference) widths either way (the old fixed 0.6 s x 3 is the timeout)."""
    last = [(0.0, 0.0)]

    def ok():
        screen.grab()
        cells = screen.cells()
        last[0] = (stripe_width(screen, cells[0]), stripe_width(screen, cells[1]))
        return lo < last[0][0] / max(last[0][1], 0.1) < hi

    wait_for(ok, timeout, step=0.1)
    return last[0]


def stripe_width(screen, cell):
    """The mean width of the complete light / dark runs across the middle 400 px of a cell's centre row."""
    x, y, w, h = cell
    cy, x0 = int(y + h / 2), int(x + w / 2 - 200)
    light = [sum(screen.img.getpixel((x0 + i, cy))) > 384 for i in range(400)]
    runs, n = [], 1
    for a, b in zip(light, light[1:]):
        if a == b:
            n += 1
        else:
            runs.append(n)
            n = 1
    inner = runs[1:]  # the first run is cut by the window
    return sum(inner) / len(inner) if inner else 0.0


def trashed(home):
    return [p for p in Path(home).rglob("Trash/files/*")]


def run(rig, kb):
    env = rig.env_for("blik-compare", fresh=True)
    drv = rig.driver_env()
    pics = SCRATCH / "rig" / "pics"  # inside the rig's marked scratch, so it may remove it
    if pics.exists():
        rig.scratch_rmtree(pics)
    make_pictures(pics)
    sock = Path(env["XDG_RUNTIME_DIR"]) / "blik-compare.sock"
    b = Blik(env, f"--input-ipc-server={sock}", str(pics))
    try:
        ipc = Ipc(sock)
        name = lambda: Path(ipc.get("path") or "").name  # noqa: E731
        check("blik opens the folder at 1-red", wait_for(lambda: name() == "1-red.png"))
        if not check("focus guard before keys", wait_for(lambda: ipc.get("focused") is True)):
            raise RuntimeError("blik is not focused - no key sent")
        screen = Screen(drv)

        def key(k, **kw):
            if ipc.get("focused") is not True:
                raise RuntimeError(f"focus lost before {k}")
            kb.tap(k, **kw)

        expect(screen, "one pane: red at the centre", [(0, 0.0, RED)], timeout=6.0)
        key("d")
        check("d: compare on", wait_for(lambda: "blik: compare on" in b.out))
        check("d: the active picture is the next one (2-green)", wait_for(lambda: name() == "2-green.png"))
        expect(screen, "d: active green left, reference red right", [(0, 0.3, GREEN), (1, 0.3, RED)])
        # the hint ("compare:  x swaps ...") sits just above the strips, not on the active one
        cells = screen.cells()
        x0, top = int(cells[0][0]) + 10, int(cells[0][1] + cells[0][3])
        bright = sum(1 for x in range(x0, x0 + 400) for y in range(top - 24, top - 8)
                     if min(screen.img.getpixel((x, y))) > 215)
        check("d: the hint sits above the strips", bright > 40, f"{bright} light pixels in the band above")
        edge = [screen.img.getpixel((int(c[0] + c[2] / 2), int(c[1] + c[3]))) for c in cells]
        check("d: the active strip stands under a line in the accent colour, the reference's does not",
              near(edge[0], ACCENT, 12) and not near(edge[1], ACCENT, 60), str(edge))
        key("l")
        check("l: the active pane moves to 3-blue", wait_for(lambda: name() == "3-blue.png"))
        expect(screen, "l: active blue, the reference stays red", [(0, 0.3, BLUE), (1, 0.3, RED)])

        for _ in range(15):  # 1.1 ** 15 = 4.2x
            key("equal")
        expect(screen, "zoom linked: both panes zoom (the white centre reaches the probe)",
               [(0, 0.15, WHITE), (1, 0.15, WHITE)])
        key("f")
        expect(screen, "f: both back at fit", [(0, 0.15, BLUE), (1, 0.15, RED)])
        key("shift+d")
        for _ in range(15):
            key("equal")
        expect(screen, "shift+d unlinked: only the active pane zooms", [(0, 0.15, WHITE), (1, 0.15, RED)])
        key("shift+d")
        expect(screen, "shift+d relinked: the reference follows", [(0, 0.15, WHITE), (1, 0.15, WHITE)])
        key("f")

        key("x")
        check("x: the reference (1-red) becomes active", wait_for(lambda: name() == "1-red.png"))
        expect(screen, "x: active red left, reference blue right", [(0, 0.3, RED), (1, 0.3, BLUE)])
        key("shift+x")
        check("shift+x: red is the reference, the active moves on to 2-green",
              wait_for(lambda: name() == "2-green.png"))
        expect(screen, "shift+x: active green, reference red", [(0, 0.3, GREEN), (1, 0.3, RED)])
        key("v")
        expect(screen, "v: stacked, active green on top, reference red below",
               [(0, 0.3, GREEN), (1, 0.3, RED)], stacked=True)
        key("v")
        expect(screen, "v again: side by side", [(0, 0.3, GREEN), (1, 0.3, RED)])

        held = threading.Thread(target=key, args=("b",), kwargs={"hold": 2.0})
        held.start()
        # the grabs wait for the flash (the old 0.4 s + 1.4 s), well inside the 2 s hold
        expect(screen, "b held: the reference (red) in the active pane's place", [(0, 0.3, RED), (1, 0.3, RED)],
               timeout=1.8)
        held.join()
        expect(screen, "b released: the active (green) again", [(0, 0.3, GREEN), (1, 0.3, RED)])

        # a marked third picture must stay when the active one is trashed
        key("l")
        key("l")
        check("l l: the active pane at 4-gray", wait_for(lambda: name() == "4-gray.png"))
        key("m")
        key("h")
        key("h")
        check("h h: back at 2-green (gray marked)", wait_for(lambda: name() == "2-green.png"))
        count = ipc.get("playlist-count")
        key("Delete")
        check("Delete: one picture left the list", wait_for(lambda: ipc.get("playlist-count") == count - 1),
              f"count {ipc.get('playlist-count')} (was {count})")
        files = [p.name for p in trashed(env["HOME"])]
        check("Delete: only the active picture is in the trash", files == ["2-green.png"], str(files))
        check("Delete: the marked 4-gray stays", (pics / "4-gray.png").exists())
        check("Delete: the active pane shows the next picture (3-blue)", wait_for(lambda: name() == "3-blue.png"))
        expect(screen, "Delete: the reference stays red", [(0, 0.3, BLUE), (1, 0.3, RED)])
        key("u")
        check("u: the trashed picture is back", wait_for(lambda: (pics / "2-green.png").exists()
                                                          and ipc.get("playlist-count") == count))

        key("shift+g")
        check("shift+g: the active pane at 6-stripes (1200x800)", wait_for(lambda: name() == "6-stripes.png"))
        key("shift+x")
        check("shift+x at the end: the active moves back to 5-stripes (600x400)",
              wait_for(lambda: name() == "5-stripes.png"))
        a, r = stripes_until(screen, 1.6, 2.4)
        said = [next((l.split(": ", 2)[2].split(" | ") for l in reversed(b.out)
                      if l.startswith("blik: compare strip at ") and f" {who} | " in l), []) for who in ("active", "reference")]
        check(f"the larger picture's size has a plus, the other's has none ({[s[2:3] for s in said]})",
              [s[1:3] for s in said] == [["5-stripes.png", "600 x 400"], ["6-stripes.png", "1200 x 800 +"]], str(said))
        check("same region: the half-size picture's stripes are about twice as wide", 1.6 < a / max(r, 0.1) < 2.4,
              f"active {a:.1f} px, reference {r:.1f} px")
        key("z")
        a, r = stripes_until(screen, 0.85, 1.18)
        check("z same pixel: equal stripe widths", 0.85 < a / max(r, 0.1) < 1.18,
              f"active {a:.1f} px, reference {r:.1f} px")

        key("Escape")
        check("Esc: compare off", wait_for(lambda: "blik: compare off" in b.out))
        off = next(i for i, x in enumerate(b.out) if x == "blik: compare off")
        frames_after(b, off, 2, 0.9)  # two frames drawn after Esc: blik went on
        check("Esc: blik keeps running", b.proc.poll() is None and ipc.get("playlist-count") == count)
    finally:
        b.stop()
        errors = [line for line in b.err if "panicked" in line]
        check("no panic on stderr", not errors, "; ".join(errors))


def run_panes(rig, kb):
    """T-331 (D-350): `a` holds the active picture as a new pane, three in a row, four as 2x2; a fifth
    refused; ctrl+tab moves the active pane, the pictures stay; riffling skips the held pictures; the
    link zooms every pane; shift+a drops the active pane and the next one is active."""
    env = rig.env_for("blik-compare", fresh=True)
    drv = rig.driver_env()
    pics = SCRATCH / "rig" / "pics"
    if pics.exists():
        rig.scratch_rmtree(pics)
    make_pictures(pics)
    sock = Path(env["XDG_RUNTIME_DIR"]) / "blik-panes.sock"
    b = Blik(env, f"--input-ipc-server={sock}", str(pics))
    try:
        ipc = Ipc(sock)
        name = lambda: Path(ipc.get("path") or "").name  # noqa: E731
        check("panes: blik opens at 1-red", wait_for(lambda: name() == "1-red.png"))
        if not check("panes: focus guard before keys", wait_for(lambda: ipc.get("focused") is True)):
            raise RuntimeError("blik is not focused - no key sent")
        screen = Screen(drv)

        def key(k, **kw):
            if ipc.get("focused") is not True:
                raise RuntimeError(f"focus lost before {k}")
            kb.tap(k, **kw)

        def said(line):
            return wait_for(lambda: line in b.out)

        key("d")
        check("panes: d opens two panes, active 2-green", wait_for(lambda: name() == "2-green.png"))
        expect(screen, "panes: green left, red right", [(0, 0.3, GREEN), (1, 0.3, RED)])
        key("a")
        check("a: three panes, the active one moves on to 3-blue",
              said("blik: compare panes 3 active slot 0") and wait_for(lambda: name() == "3-blue.png"))
        expect(screen, "a: three in a row, blue (active), red (reference), green (held)",
               [(0, 0.3, BLUE), (1, 0.3, RED), (2, 0.3, GREEN)], n=3)
        key("a")
        check("a again: four panes, the active one at 4-gray",
              said("blik: compare panes 4 active slot 0") and wait_for(lambda: name() == "4-gray.png"))
        expect(screen, "a again: 2x2, gray red on top, green blue below",
               [(0, 0.3, GRAY), (1, 0.3, RED), (2, 0.3, GREEN), (3, 0.3, BLUE)], n=4)
        key("a")
        key("ctrl+Tab")
        check("a at four is refused, ctrl+tab: pane 2 (red) is the active one",
              said("blik: compare panes 4 active slot 1") and wait_for(lambda: name() == "1-red.png")
              and not any(line.startswith("blik: compare panes 5") for line in b.out), str(b.out[-4:]))
        expect(screen, "ctrl+tab: the pictures stay in their panes",
               [(0, 0.3, GRAY), (1, 0.3, RED), (2, 0.3, GREEN), (3, 0.3, BLUE)], n=4)
        key("l")
        check("l: the active pane riffles past the three held pictures to 5-stripes",
              wait_for(lambda: name() == "5-stripes.png"))
        expect(screen, "l: the other three panes stay", [(0, 0.3, GRAY), (2, 0.3, GREEN), (3, 0.3, BLUE)], n=4)
        for _ in range(15):  # 1.1 ** 15 = 4.2x
            key("equal")
        expect(screen, "zoom linked: every held pane zooms with the active one",
               [(0, 0.15, WHITE), (2, 0.15, WHITE), (3, 0.15, WHITE)], n=4)
        key("f")
        expect(screen, "f: back at fit", [(0, 0.15, GRAY), (2, 0.15, GREEN), (3, 0.15, BLUE)], n=4)
        key("shift+a")
        check("shift+a: the active pane goes, pane 3 (2-green) is the active one",
              said("blik: compare panes 3 active slot 1") and wait_for(lambda: name() == "2-green.png"))
        expect(screen, "shift+a: three in a row, gray green blue",
               [(0, 0.3, GRAY), (1, 0.3, GREEN), (2, 0.3, BLUE)], n=3)
        key("Escape")
        check("panes: Esc closes compare", wait_for(lambda: "blik: compare off" in b.out))
    finally:
        b.stop()
        errors = [line for line in b.err if "panicked" in line]
        check("panes: no panic on stderr", not errors, "; ".join(errors))


def run_pairs(rig, kb):
    """T-159 (D-217): `--compare-pairs` opens pictures 1-2 as reference + active, 3-4 next, ...;
    next / prev move both panes one pair; x keeps the pairs; the link, z and b as in compare; Esc
    leaves a plain list; an odd count is refused before a window opens."""
    env = rig.env_for("blik-pairs", fresh=True)
    drv = rig.driver_env()
    pics = SCRATCH / "rig" / "pics"
    names = ["1-red", "2-green", "3-blue", "4-gray", "5-stripes", "6-stripes"]
    odd = subprocess.run([str(BLIK), "--compare-pairs", *(str(pics / f"{n}.png") for n in names[:3])], env=env,
                         capture_output=True, text=True, timeout=WAIT, stdin=subprocess.DEVNULL)
    check("pairs: an odd count is refused (exit 2, a line saying why)",
          odd.returncode == 2 and "even count of pictures, got 3" in odd.stderr, f"rc {odd.returncode}")
    sock = Path(env["XDG_RUNTIME_DIR"]) / "blik-pairs.sock"
    b = Blik(env, f"--input-ipc-server={sock}", "--compare-pairs", *(str(pics / f"{n}.png") for n in names))
    try:
        ipc = Ipc(sock)
        name = lambda: Path(ipc.get("path") or "").name  # noqa: E731
        check("pairs: compare on with 3 pairs", wait_for(lambda: "blik: compare on (pairs 3)" in b.out))
        check("pairs: the active picture is the pair's second (2-green)", wait_for(lambda: name() == "2-green.png"))
        if not check("pairs: focus guard before keys", wait_for(lambda: ipc.get("focused") is True)):
            raise RuntimeError("blik is not focused - no key sent")
        screen = Screen(drv)

        def key(k, **kw):
            if ipc.get("focused") is not True:
                raise RuntimeError(f"focus lost before {k}")
            kb.tap(k, **kw)

        expect(screen, "pairs: active green left, reference red right", [(0, 0.3, GREEN), (1, 0.3, RED)], timeout=6.0)
        key("l")
        check("pairs l: the active pane at 4-gray", wait_for(lambda: name() == "4-gray.png"))
        expect(screen, "pairs l: both panes moved, active gray, reference blue", [(0, 0.3, GRAY), (1, 0.3, BLUE)])
        key("h")
        check("pairs h: back at 2-green", wait_for(lambda: name() == "2-green.png"))
        expect(screen, "pairs h: active green, reference red", [(0, 0.3, GREEN), (1, 0.3, RED)])
        key("x")
        check("pairs x: red active", wait_for(lambda: name() == "1-red.png"))
        key("l")
        check("pairs x then l: the next pair, the active side kept (3-blue)", wait_for(lambda: name() == "3-blue.png"))
        expect(screen, "pairs x then l: active blue, reference gray", [(0, 0.3, BLUE), (1, 0.3, GRAY)])
        key("x")
        check("pairs x again: gray active", wait_for(lambda: name() == "4-gray.png"))

        for _ in range(15):  # 1.1 ** 15 = 4.2x
            key("equal")
        expect(screen, "pairs zoom linked: both panes zoom", [(0, 0.15, WHITE), (1, 0.15, WHITE)])
        key("f")
        held = threading.Thread(target=key, args=("b",), kwargs={"hold": 2.0})
        held.start()
        # the grabs wait for the flash (the old 0.4 s + 1.4 s), well inside the 2 s hold
        expect(screen, "pairs b held: the reference (blue) in the active pane's place",
               [(0, 0.3, BLUE), (1, 0.3, BLUE)], timeout=1.8)
        held.join()
        expect(screen, "pairs b released: the active (gray) again", [(0, 0.3, GRAY), (1, 0.3, BLUE)])

        key("shift+g")
        check("pairs shift+g: the last pair, active 6-stripes (1200x800)", wait_for(lambda: name() == "6-stripes.png"))
        a, r = stripes_until(screen, 0.4, 0.62)
        check("pairs same region: the full-size picture's stripes are about half as wide", 0.4 < a / max(r, 0.1) < 0.62,
              f"active {a:.1f} px, reference {r:.1f} px")
        key("z")
        a, r = stripes_until(screen, 0.85, 1.18)
        check("pairs z same pixel: equal stripe widths", 0.85 < a / max(r, 0.1) < 1.18,
              f"active {a:.1f} px, reference {r:.1f} px")
        n0 = len(b.out)
        key("l")
        key_done(b, n0, 0.9)  # the key's frame ran: the pair stays
        check("pairs l on the last pair: it stays", name() == "6-stripes.png")

        key("Escape")
        check("pairs Esc: compare off", wait_for(lambda: "blik: compare off" in b.out))
        check("pairs Esc: the list stays whole (6)", ipc.get("playlist-count") == 6)
        key("h")
        check("pairs closed, h: one picture back (5-stripes), a plain list", wait_for(lambda: name() == "5-stripes.png"))
    finally:
        b.stop()
        errors = [line for line in b.err if "panicked" in line]
        check("pairs: no panic on stderr", not errors, "; ".join(errors))


def main():
    launch_ledger.part("compare")
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: run `cargo build --release` first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-compare", SCRATCH / "rig")
    rig.up(gui=True)
    kb = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        run(rig, kb)
        run_panes(rig, kb)
        run_pairs(rig, kb)
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, the rig still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        rig.down(quiet=True)
    failed = [n for n, ok in RESULTS if not ok]
    launch_ledger.report("compare")
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
