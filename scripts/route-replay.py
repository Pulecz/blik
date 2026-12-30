#!/usr/bin/env python
"""The owner test's key routes replayed headless on a package's binary (CLAUDE.md, OWNER TESTS ARE
SCRIPTS): route A in the hNN.sh's order, route B each feature's key once in another order. This file
holds h164's routes (blik 0.6.120, D-341 batches A to F (F adds no step), h159's to h162's folded in: T-329 marks,
T-327 time order, T-330 stars and alt+f, T-333 the view per picture, T-335 an edit copy, T-347 JPEG XL
through the module, T-328 time groups, T-332 the command palette, T-340 colour management for the
session, T-338 date folders, T-337 strip and recompress copies, T-336 a file by its name, T-339 the
stats plate, T-326 the list following its folder, T-331 four compare panes, T-355 a refused config);
the next owner test replaces them.

  BLIK=bench/scratch/pkg-0.6.120/usr/bin/blik python -I scripts/route-replay.py

Runs in bench_kit's private headless sway, never the owner's screen, with the kit's virtual keyboard and
pointer; the pictures are copies of bench/images/public-camera (CC0), named by capture year as h159.sh
names them; satty is a stand-in, an sh script that saves its file when the replay writes its FIFO.
Every wait is on a line blik prints, a socket reply or a file (D-290). Prints PASS / FAIL per check."""
import hashlib
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import time
import zipfile
from pathlib import Path

sys.dont_write_bytecode = True  # importing chrome-test's helpers leaves no __pycache__ in scripts/
_spec = importlib.util.spec_from_file_location("chrome_test", Path(__file__).with_name("chrome-test.py"))
cht = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(cht)
ct = cht.ct
check, wait_for, Blik, Ipc, Screen = ct.check, ct.wait_for, ct.Blik, ct.Ipc, ct.Screen
suite_waits = ct.suite_waits
ROOT, KIT, BLIK = ct.ROOT, ct.KIT, ct.BLIK
SCRATCH = ROOT / "bench" / "scratch" / "replay"
ct.SCRATCH = SCRATCH
CAM = ROOT / "bench" / "images" / "public-camera"
NAMES = {"a-2018.jpg": "cc0-camera-05.jpg", "b-2016.jpg": "cc0-camera-04.jpg",
         "c-2017-04.jpg": "cc0-camera-03.jpg", "d-2017-09.jpg": "cc0-camera-01.jpg"}
RATINGS = {"b-2016.jpg": 2, "d-2017-09.jpg": 4}
DRAWN = re.compile(r"blik: picture drawn centre (-?\d+),(-?\d+) half (\d+)x(\d+) quarters (\d+)$")
MATCH = re.compile(r"blik: palette '(.*)' (\d+) of (\d+) rows in \d+ us, first (.+)$")
LAYOUT = re.compile(r"blik: grid layout first cell at (-?\d+),(-?\d+), (\d+) columns, pitch ([\d.]+)$")
SETTLED = re.compile(r"blik: grid settled, cell (\d+) px")
MINIMAL = '[ui]\nchrome = "minimal"\n'
# h160's step 6: in the time order g e f d (red, e and f at one second) | c b (green) | a (blue)
GROUPS = (("g", "10:00:00", (200, 40, 40)), ("e", "10:00:01", (170, 30, 30)), ("f", "10:00:01", (230, 80, 80)),
          ("d", "10:00:04", (140, 20, 20)), ("c", "10:00:10", (40, 170, 60)), ("b", "10:00:12", (90, 210, 110)),
          ("a", "10:05:00", (50, 70, 210)))


def group_pictures(d):
    """h160.sh's seven pictures in three time groups"""
    from PIL import Image  # noqa: PLC0415
    d.mkdir(parents=True)
    for name, when, rgb in GROUPS:
        exif = Image.Exif()
        exif.get_ifd(0x8769)[0x9003] = f"2026:05:03 {when}"  # DateTimeOriginal
        Image.new("RGB", (800, 600), rgb).save(d / f"{name}.jpg", exif=exif.tobytes())


def pictures(d):
    """h159.sh's four copies and two sidecars"""
    d.mkdir(parents=True)
    for name, src in NAMES.items():
        shutil.copyfile(CAM / src, d / name)
    for name, r in RATINGS.items():
        (d / f"{name}.xmp").write_text(
            '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF><rdf:Description rdf:about=""\n'
            f'  xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="{r}"/>\n</rdf:RDF></x:xmpmeta>\n')


class Run:
    """One blik with its socket, keys sent only while it has the focus."""

    def __init__(self, rig, kb, env, name, config, target):
        self.rig, self.kb, self.drv = rig, kb, rig.driver_env()
        cfg = SCRATCH / f"{name}.toml"
        cfg.write_text(config)
        sock = Path(env["XDG_RUNTIME_DIR"]) / f"replay-{name}.sock"
        self.b = Blik(env, f"--input-ipc-server={sock}", "--config", str(cfg), str(target))
        self.ipc = Ipc(sock)
        wait_for(lambda: any(line.startswith("blik: showing ") for line in self.b.out), 20)
        wait_for(self.focus)
        self.settle()

    def focus(self):
        return cht.blik_focused(self.drv)

    def key(self, k):
        if not self.focus():
            raise RuntimeError(f"blik is not focused - {k} not sent")
        self.kb.tap(k)

    def said(self, k, pattern, timeout=10):
        """`k`, then the first line matching `pattern` (a regex) printed after it"""
        n0 = len(self.b.out)
        self.key(k)
        rx = re.compile(pattern)
        return wait_for(lambda: next((line for line in self.b.out[n0:] if rx.search(line)), None), timeout)

    def settle(self):
        return suite_waits.drawing_stopped(self.b, 0.3, 5)

    def drawn(self):
        got = [m.groups() for line in self.b.out if (m := DRAWN.match(line))]
        return got[-1] if got else None

    def name(self):
        return Path(str(self.ipc.get("path"))).name

    def step(self, k, pos):
        """an arrow key; True once the socket's position is `pos` and the window stopped drawing"""
        self.key(k)
        if not wait_for(lambda: self.ipc.get("playlist-pos") == pos, 5):
            print(f"  note: {k}: the socket's position is {self.ipc.get('playlist-pos')}, not {pos}")
            return False
        if not self.settle():
            frames = [ln for ln in self.b.out if ln.startswith("blik: frame ")][-2:]
            why = [ln for ln in self.b.out if ln.startswith("blik: why")][-2:]
            print(f"  note: {k}: still drawing 5 s after it: {frames} {why}")
            return False
        return True

    def grid_click(self, cell_index, shift):
        """a click (shift held or not) on a grid cell, placed from blik's own layout lines"""
        x, y, w, h = ct.suite_waits.grid_places(self.b.out).get(cell_index, (0, 0, 0, 0))
        if not w:
            return False
        from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
        screen = Screen(self.drv)
        pointer = VirtualPointer(self.drv)
        try:
            n1 = len(self.b.out)
            pointer.move_to(screen.x + x + w // 2, screen.y + y + h // 2)
            ct.suite_waits.frames_after(self.b, n1, 2, 0.45)  # the window ran a frame after the motion
            if not self.focus():
                raise RuntimeError("blik is not focused - the click not sent")
            if shift:
                with self.kb.held("shift"):
                    # two Wayland clients: click once blik drew after the shift press (chrome-test's note)
                    n2 = len(self.b.out)
                    if not ct.suite_waits.frames_after(self.b, n2, 1, 2):
                        print("  note: no frame after the shift press")
                    pointer.click()
            else:
                pointer.click()
        finally:
            pointer.close()
        return True

    def canvas(self):
        """the window's top left pixel on screen: the canvas beside a fitted picture"""
        scr = Screen(self.drv)
        scr.grab()
        return scr.img.getpixel((scr.x + 2, scr.y + 2))

    def typed(self, text):
        """`text` typed into the palette, a key per character; the match line of the whole text"""
        n0 = len(self.b.out)
        for i, ch in enumerate(text):
            self.key({" ": "space", "-": "minus"}.get(ch, ch))
            wait_for(lambda: any((m := MATCH.match(ln)) and m.group(1) == text[:i + 1] for ln in self.b.out[n0:]), 5)
        return next((m.groups() for ln in self.b.out[n0:] if (m := MATCH.match(ln)) and m.group(1) == text), None)

    def quit(self):
        self.key("q")
        gone = wait_for(lambda: self.b.proc.poll() is not None, 10)
        self.b.stop()
        return gone


def standin(d, saved):
    """the stand-in editor: waits on its FIFO, then copies `saved` over its file"""
    fifo = d / "save-now"
    os.mkfifo(fifo)
    script = d / "standin.sh"
    script.write_text(f'#!/bin/sh\nread _ < "{fifo}"\ncp "{saved}" "$1"\n')
    return fifo, script


def save_now(fifo):
    with open(fifo, "w") as f:
        f.write("save\n")


def release(fifo):
    """a stand-in still waiting (a FAIL before its save) gets its line and ends"""
    try:
        fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK)
        os.write(fd, b"end\n")
        os.close(fd)
    except OSError:
        pass


def square(d1):
    return bool(d1) and d1[2] == d1[3]


def route_a(rig, kb, env):
    from PIL import Image  # noqa: PLC0415
    d = SCRATCH / "rig" / "a"
    pics = d / "pics"
    pictures(pics)
    # step 1: marks
    r = Run(rig, kb, env, "a1", MINIMAL, pics / "a-2018.jpg")
    ok = r.said("m", r"^blik: marked 1$") and r.step("Right", 1) and r.step("Right", 2)
    check("A1 m, Right, Right: c-2017-04 shown", bool(ok) and r.name() == "c-2017-04.jpg", r.b.out[-3:])
    check("A1 alt+shift+m: 3 marked (2 added by the range)",
          bool(r.said("alt+shift+m", r"^blik: marked 3 \(range \+2\)$")), r.b.out[-3:])
    check("A1 ctrl+shift+m: 1 marked (inverted)", bool(r.said("ctrl+shift+m", r"^blik: marked 1 \(inverted\)$")),
          r.b.out[-3:])
    ok = r.said("Return", LAYOUT.pattern, 15) and r.settle()
    ok = ok and r.grid_click(0, shift=True)
    check("A1 the grid, shift+click on the first cell: all 4 marked",
          bool(ok) and bool(wait_for(lambda: "blik: marked 4 (range +3)" in r.b.out, 5)), r.b.out[-3:])
    check("A1 q quits", bool(r.quit()), r.b.err[-3:])
    # step 2: time order, stars, the threshold
    r = Run(rig, kb, env, "a2", MINIMAL, pics / "a-2018.jpg")
    ok = (r.said("shift+o", r"^blik: order sharpest first", 60) and r.said("shift+o", r"^blik: order by colour", 60)
          and r.said("shift+o", r"^blik: order by time", 60))
    check("A2 shift+o three times: sharpest, colour, time", bool(ok), r.b.out[-3:])
    names = []
    if r.step("Home", 0):
        names.append(r.name())
        for i in (1, 2, 3):
            if r.step("Right", i):
                names.append(r.name())
    check(f"A2 Home, Right x3 in the time order ({names})",
          names == ["b-2016.jpg", "c-2017-04.jpg", "d-2017-09.jpg", "a-2018.jpg"], str(names))
    check("A2 Enter: the grid draws stars on 2 cells", bool(r.said("Return", r"^blik: grid stars on 2 cells", 15)),
          r.b.out[-3:])
    r.settle()
    for n, of in ((1, 2), (2, 2), (3, 1)):
        check(f"A2 alt+f: {n} stars or more, {of} of 4", bool(r.said("alt+f", rf"^blik: filter: rating:>={n}, {of} of 4")), r.b.out[-3:])
    check("A2 q quits", bool(r.quit()), r.b.err[-3:])
    # step 3: the view per picture
    r = Run(rig, kb, env, "a3", MINIMAL + '[view]\nremember = "session"\n', pics / "a-2018.jpg")
    fit = r.drawn()
    for _ in range(3):
        r.key("equal")  # h159 says =: US + (shift+=) is unbound in the default keys, T-357
    zoomed = wait_for(lambda: (d1 := r.drawn()) and fit and int(d1[2]) > int(fit[2]) * 1.2 and d1, 5)
    r.settle()
    zoomed = r.drawn() if zoomed else None
    ok = r.step("Right", 1) and r.step("Left", 0)
    back = r.drawn()
    check(f"A3 + x3, Right, Left: a-2018 at its zoom again ({back})",
          bool(ok and zoomed) and back == zoomed and any(ln.startswith("blik: view recalled zoom") for ln in r.b.out),
          f"fit {fit} zoomed {zoomed} back {back}")
    n0 = len(r.b.out)
    r.key("f")
    r.settle()
    ok = r.step("Right", 1) and r.step("Left", 0)
    again = [ln for ln in r.b.out[n0:] if ln.startswith("blik: view recalled")]
    check(f"A3 f, Right, Left: a-2018 fitted ({r.drawn()})", bool(ok) and r.drawn() == fit and not again,
          f"steps {ok} fit {fit} now {r.drawn()} recalled {again}")
    check("A3 q quits", bool(r.quit()), r.b.err[-3:])
    # step 4: an edit copy of a PNG, the editor a stand-in
    png = d / "png"
    conv = subprocess.run([str(BLIK), "convert", "-o", str(png), "--to", "png", str(pics / "a-2018.jpg")],
                          capture_output=True, text=True, timeout=120)
    orig = png / "a-2018.png"
    check("A4 blik convert made a-2018.png", conv.returncode == 0 and orig.exists(), conv.stderr[-300:])
    before = orig.read_bytes()
    saved = d / "saved.png"
    Image.new("RGB", (400, 400), (200, 30, 30)).save(saved)
    fifo, script = standin(d, saved)
    cfg = MINIMAL + f'[open_with]\nsatty = {{ command = ["sh", "{script}", "{{path}}"], copy = true }}\n'
    r = Run(rig, kb, env, "a4", cfg, orig)
    try:
        r.key("e")
        made = wait_for(lambda: (png / "a-2018 (edit).png").exists(), 5)
        shown = wait_for(lambda: r.ipc.get("playlist-pos") == 1 and r.name() == "a-2018 (edit).png", 5)
        check("A4 e: the copy made and shown", bool(made and shown), r.b.out[-3:])
        n0 = len(r.b.out)
        save_now(fifo)
        got = wait_for(lambda: (d1 := [m.groups() for ln in r.b.out[n0:] if (m := DRAWN.match(ln))]) and square(d1[-1]),
                       10)
        check("A4 the stand-in's save drawn (square now)", bool(got), r.b.out[-3:])
        ok = r.step("Left", 0)
        check(f"A4 Left: the original, 4:3, unchanged ({r.drawn()})",
              bool(ok) and not square(r.drawn()) and orig.read_bytes() == before, str(r.drawn()))
    finally:
        release(fifo)
    check("A4 q quits", bool(r.quit()), r.b.err[-3:])
    # step 5: JPEG XL through the module
    ver = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True, timeout=30).stdout
    check("A5 --version lists jxl, not jxl-paused", " jxl " in ver and "jxl-paused" not in ver, ver)
    jxl = d / "jxl"
    rc = subprocess.run([str(BLIK), "recompress", "-o", str(jxl), str(pics / "a-2018.jpg")],
                        capture_output=True, text=True, timeout=120)
    check("A5 blik recompress made a-2018.jxl", rc.returncode == 0 and (jxl / "a-2018.jxl").exists(),
          rc.stderr[-300:])
    r = Run(rig, kb, env, "a5", MINIMAL, jxl / "a-2018.jxl")
    shown = next((ln for ln in r.b.out if ln.startswith("blik: showing ") and "a-2018.jxl" in ln), None)
    check(f"A5 the JPEG XL shown ({r.drawn()})", bool(shown) and r.drawn() is not None, r.b.err[-3:])
    check("A5 q quits", bool(r.quit()), r.b.err[-3:])
    restored = d / "restored"
    rc = subprocess.run([str(BLIK), "recompress", "--restore", "-o", str(restored), str(jxl / "a-2018.jxl")],
                        capture_output=True, text=True, timeout=120)
    back = restored / "a-2018.jpg"
    check("A5 --restore gives back the exact JPEG",
          rc.returncode == 0 and back.exists() and back.read_bytes() == (pics / "a-2018.jpg").read_bytes(),
          rc.stderr[-300:])
    # step 6: time groups
    groups = d / "groups"
    group_pictures(groups)
    r = Run(rig, kb, env, "a6", MINIMAL + "[plugins]\nassess = false\n", groups / "g.jpg")
    ok = r.said("shift+o", r"^blik: order by time", 10) and wait_for(
        lambda: any(ln.startswith("blik: time pass ") for ln in r.b.out), 10)
    check("A6 shift+o once: the time order, its pass done", bool(ok), r.b.out[-3:])
    for k, line, pos in (("ctrl+Right", r"^blik: group 2 of 3, 2 pictures, first at 5$", 4),
                         ("ctrl+Right", r"^blik: group 3 of 3, 1 picture, first at 7$", 6),
                         ("ctrl+Right", r"^blik: group jump: the last time group already$", 6),
                         ("ctrl+Left", r"^blik: group 2 of 3, 2 pictures, first at 5$", 4),
                         ("ctrl+Left", r"^blik: group 1 of 3, 4 pictures, first at 1$", 0)):
        got = r.said(k, line)
        check(f"A6 {k}: {line[7:-1]} (at {r.ipc.get('playlist-pos')})",
              bool(got) and r.ipc.get("playlist-pos") == pos, r.b.out[-3:])
    check("A6 Enter: the grid's bars before cells 5 and 7",
          bool(r.said("Return", r"^blik: grid group bars on 2 cells: 5 7$", 15)), r.b.out[-3:])
    check("A6 q quits", bool(r.quit()), r.b.err[-3:])
    # step 7: the command palette
    r = Run(rig, kb, env, "a7", MINIMAL, pics / "a-2018.jpg")
    opened = r.said("shift+semicolon", r"^blik: palette opens in viewer, \d+ rows")
    rows = re.search(r"(\d+) rows", opened).group(1) if opened else "?"
    check(f"A7 `:` opens the palette in the viewer ({rows} rows)", bool(opened) and int(rows) >= 200, r.b.out[-3:])
    got = r.typed("rot")
    check(f"A7 'rot': the rotations ({got})", bool(got) and int(got[1]) >= 4 and "rotate" in got[3])
    n0 = len(r.b.out)
    for _ in range(3):
        r.key("BackSpace")
    check("A7 BackSpace x3: every row again", bool(wait_for(
        lambda: any((m := MATCH.match(ln)) and m.group(1) == "" and m.group(2) == rows for ln in r.b.out[n0:]), 5)),
        r.b.out[-3:])
    got = r.typed("3")
    check(f"A7 '3': go to picture 3 first ({got})", bool(got) and got[3] == "picture 3")
    ok = r.said("Return", r"^blik: palette goes to picture 3 of 4$")
    check("A7 Enter: picture 3 (c-2017-04)", bool(ok) and bool(wait_for(lambda: r.ipc.get("playlist-pos") == 2, 5))
          and r.name() == "c-2017-04.jpg", r.b.out[-3:])
    r.settle()
    dark = r.canvas()
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    r.typed("theme black")
    check("A7 'theme black', Enter: the black theme", bool(r.said("Return", r"^blik: theme black \(shipped\)$")),
          r.b.out[-3:])
    r.settle()
    black = r.canvas()
    # the difference h161 asks the owner to see, measured where the owner looks: #202024 -> #000000
    check(f"A7 the canvas beside the picture turned from dark grey to black on screen ({dark} -> {black})",
          dark == (32, 32, 36) and black == (0, 0, 0))
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    got = r.typed("compare")
    check(f"A7 'compare': compare on / off first ({got})", bool(got) and got[3] == "compare" and int(got[1]) == 10)  # T-331 added a, shift+a, ctrl+tab
    r.key("Down")
    ok = r.said("Return", r"^blik: alert compare_swap: compare is closed \(d opens it\)$")
    check("A7 Down, Enter: compare_swap's reason on the plate", bool(ok), r.b.out[-3:])
    r.settle()
    check("A7 ctrl+p opens it too", bool(r.said("ctrl+p", r"^blik: palette opens in viewer")), r.b.out[-3:])
    ok = r.said("Escape", r"^blik: palette closed$") and r.settle()
    check("A7 Esc closes it, blik runs", bool(ok) and r.b.proc.poll() is None, r.b.out[-3:])
    ok = r.said("Return", LAYOUT.pattern, 15) and r.settle()
    ok = ok and r.said("shift+semicolon", r"^blik: palette opens in grid")
    check("A7 Enter (the grid), `:`: the palette in the grid", bool(ok), r.b.out[-3:])
    check("A7 Esc closes it", bool(r.said("Escape", r"^blik: palette closed$")), r.b.out[-3:])
    r.settle()
    check("A7 q quits", bool(r.quit()), r.b.err[-3:])
    # step 8: colour management for the session (T-340)
    shutil.copyfile(ROOT / "crates" / "blik-core" / "testdata" / "colour-p3.png", d / "p3-card.png")
    r = Run(rig, kb, env, "a8", MINIMAL, d / "p3-card.png")
    for state in ("off", "on"):
        r.said("shift+semicolon", r"^blik: palette opens in viewer")
        got = r.typed("colour management")
        ok = r.said("Return", rf"^blik: colour management {state} \(this session\)$")
        check(f"A8 'colour management', Enter: {state} for the session ({got})",
              bool(got) and got[3] == "colour_management_toggle" and bool(ok), r.b.out[-3:])
        r.settle()
    check("A8 q quits", bool(r.quit()), r.b.err[-3:])
    # step 9: the marked into date folders and back (T-338)
    dated = d / "dated"
    dated.mkdir()
    for name, src in NAMES.items():  # h162 copies the four JPEGs alone, no sidecar
        shutil.copyfile(CAM / src, dated / name)
    r = Run(rig, kb, env, "a9", MINIMAL, dated / "a-2018.jpg")
    ok = r.said("m", r"^blik: marked 1$") and r.step("Right", 1) and r.said("m", r"^blik: marked 2$")
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    got = r.typed("date folders")
    line = r.said("Return", r"^blik: datefolders line ")
    check(f"A9 m, Right, m, 'date folders', Enter: the count line, nothing moved ({line})",
          bool(ok) and bool(got) and got[3] == "datefolders_marked" and bool(line)
          and line.startswith("blik: datefolders line datefolders 2 into 2 folders: 2018/2018-03-01")
          and (dated / "a-2018.jpg").exists(), r.b.out[-3:])
    moved = r.said("Return", r"^blik: datefolders applied 2 moved 0 failed$")
    check("A9 Enter: the two moved into their date folders", bool(moved)
          and (dated / "2018" / "2018-03-01" / "a-2018.jpg").exists() and not (dated / "b-2016.jpg").exists(),
          r.b.out[-3:])
    r.settle()
    back = r.said("u", r"^blik: datefolders undone 2 restored 0 refused$")
    left = sorted(x.name for x in dated.iterdir() if x.is_dir())
    check(f"A9 u: both back in dated/, no date folder left ({left})",
          bool(back) and (dated / "a-2018.jpg").exists() and (dated / "b-2016.jpg").exists() and not left,
          r.b.out[-3:])
    r.settle()
    check("A9 q quits", bool(r.quit()), r.b.err[-3:])
    # step 10: strip and recompress copies of the marked (T-337)
    r = Run(rig, kb, env, "a10", MINIMAL, pics / "a-2018.jpg")
    ok = r.said("m", r"^blik: marked 1$") and r.step("Right", 1) and r.said("m", r"^blik: marked 2$")
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    got = r.typed("strip copies")
    line = r.said("Return", r"^blik: strip confirm strip 2 files: ")
    check(f"A10 m, Right, m, 'strip copies', Enter: the confirm line, nothing written ({got})",
          bool(ok) and bool(got) and got[3] == "strip_marked" and bool(line) and not (pics / "export").exists(),
          r.b.out[-3:])
    check("A10 Enter: strip wrote 2 copies",
          bool(r.said("Return", r"^blik: export done strip: 2 written", 30)), r.b.out[-3:])
    r.settle()
    check("A10 u: the copies deleted",
          bool(r.said("u", r"^blik: export undone undo: removed 2 of 2 exported files$")), r.b.out[-3:])
    r.settle()
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    got = r.typed("recompress jpeg")
    line = r.said("Return", r"^blik: recompress confirm recompress 2 files: ")
    done = line and r.said("Return", r"^blik: export done recompress: 2 written", 60)
    jx = sorted(x.name for x in (pics / "export").glob("*.jxl")) if (pics / "export").is_dir() else []
    check(f"A10 'recompress jpeg', Enter, Enter: 2 JPEG XL copies in export/ ({jx})",
          bool(got) and got[3] == "recompress_marked" and bool(done) and len(jx) == 2, r.b.out[-3:])
    r.settle()
    check("A10 q quits", bool(r.quit()), r.b.err[-3:])
    # step 11: a file by its name (T-336), h162's 63 names
    names = d / "names"
    names.mkdir()
    for i, n in enumerate([f"beach-{k:02d}.png" for k in range(1, 61)] + ["Sunset-Beach.png", "x-zeb.png", "zebra.png"]):
        Image.new("RGB", (320, 240), (40 + i * 3, 120, 200 - i * 2)).save(names / n)
    r = Run(rig, kb, env, "a11", MINIMAL, names / "beach-01.png")

    def files_line(query):
        return wait_for(lambda: next((m.groups() for ln in r.b.out if (m := cht.FILES_RE.match(ln))
                                      and m.group(1) == query), None), 10)
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    got = r.typed("zeb")
    files = files_line("zeb")
    check(f"A11 'zeb': no command row, two file rows, zebra.png first ({files})",
          bool(got) and got[1] == "0" and bool(files) and files[1:4] == ("2", "2", "63") and files[5] == "file 63")
    ok = r.said("Return", r"^blik: palette goes to file 63 of 63$")
    check("A11 Enter: zebra.png shown", bool(ok) and bool(wait_for(lambda: r.name() == "zebra.png", 5)), r.b.out[-3:])
    r.settle()
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    r.typed("beach")
    files = files_line("beach")
    check(f"A11 'beach': 50 of 61 file rows ({files})", bool(files) and files[1:4] == ("50", "61", "63"))
    n0 = len(r.b.out)
    for _ in range(4):
        r.key("Page_Down")
    seen = wait_for(lambda: "blik: palette '+ 11 more' line in view" in r.b.out[n0:], 5)
    check("A11 Page Down x4: the '+ 11 more file names' line in view", bool(seen), r.b.out[-3:])
    check("A11 Esc closes it", bool(r.said("Escape", r"^blik: palette closed$")), r.b.out[-3:])
    r.settle()
    check("A11 q quits", bool(r.quit()), r.b.err[-3:])
    route_a_new(rig, kb, env, d, pics, groups)


STATS_RE = re.compile(r"^blik: stats report of (\d+) files in \d+ ms, (\d+) lines$")
JOINED_RE = re.compile(r"^blik: watch joined (\d+) left (\d+) ")


def stats_plate(r):
    """`:`, `stats report`, Enter: the report's file count, or None"""
    r.said("shift+semicolon", r"^blik: palette opens in ")
    r.typed("stats report")
    n0 = len(r.b.out)
    r.key("Return")
    got = wait_for(lambda: next((m.groups() for ln in r.b.out[n0:] if (m := STATS_RE.match(ln))), None), 15)
    return got[0] if got else None


def watch_folder(d):
    """h164's step 13: a c e in a folder, b beside it"""
    w = d / "watch"
    w.mkdir()
    for dst, src in (("a.jpg", "a-2018.jpg"), ("c.jpg", "c-2017-04.jpg"), ("e.jpg", "d-2017-09.jpg")):
        shutil.copyfile(CAM / NAMES[src], w / dst)
    shutil.copyfile(CAM / NAMES["b-2016.jpg"], d / "b.jpg")
    return w


def refused(env, cfg_text, cfg_name, target):
    """a blik on a refused config: (its stderr, its stdout, the exit after q)"""
    cfg = SCRATCH / f"{cfg_name}.toml"
    cfg.write_text(cfg_text)
    b = Blik(env, "--config", str(cfg), str(target))
    shown = wait_for(lambda: any(ln.startswith("blik: config refused, ") for ln in b.out), 10)
    code = None
    if shown and wait_for(lambda: cht.blik_focused(cht_drv[0]), 5):
        ct_kb[0].tap("q")
        try:
            code = b.proc.wait(5)
        except subprocess.TimeoutExpired:
            code = None
    b.stop()
    return cfg, b.err, b.out, code


cht_drv, ct_kb = [None], [None]


def route_a_new(rig, kb, env, d, pics, groups):
    """h164's steps 12 to 16 (T-339, T-326, T-331, T-355)"""
    cht_drv[0], ct_kb[0] = rig.driver_env(), kb
    # step 12: the stats plate, on the list, then on the 2 marked
    r = Run(rig, kb, env, "a12", MINIMAL, pics / "a-2018.jpg")
    check("A12 `:`, 'stats report', Enter: the report on the 4 files", stats_plate(r) == "4", r.b.out[-3:])
    check("A12 Esc closes it", bool(r.said("Escape", r"^blik: stats closed$")), r.b.out[-3:])
    r.settle()
    ok = r.said("m", r"^blik: marked 1$") and r.step("Right", 1) and r.said("m", r"^blik: marked 2$")
    check("A12 m, Right, m, the report: on the 2 marked", bool(ok) and stats_plate(r) == "2", r.b.out[-3:])
    check("A12 Esc closes it", bool(r.said("Escape", r"^blik: stats closed$")), r.b.out[-3:])
    r.settle()
    check("A12 q quits", bool(r.quit()), r.b.err[-3:])
    # step 13: the list follows its folder
    w = watch_folder(d)
    cfg = SCRATCH / "a13.toml"
    cfg.write_text(MINIMAL)
    # h164's exact start: the relative watch/c.jpg from the run folder (T-361 hid behind an absolute path, D-353)
    b = Blik(env, "--grid", "--config", str(cfg), "watch/c.jpg", cwd=d)
    ready = wait_for(lambda: "blik: watch ready 1 folder" in b.out, 15)
    check("A13 blik in the grid on watch/c.jpg (relative): the folder watched", bool(ready), b.out[-3:])
    n0 = len(b.out)
    shutil.copyfile(d / "b.jpg", w / "b.jpg")
    got = wait_for(lambda: next((m.groups() for ln in b.out[n0:] if (m := JOINED_RE.match(ln))), None), 10)
    check(f"A13 b.jpg copied in: it joined ({got})", got == ("1", "0"), b.out[-3:])
    n1 = len(b.out)
    (w / "a.jpg").unlink()
    got = wait_for(lambda: next((m.groups() for ln in b.out[n1:] if (m := JOINED_RE.match(ln))), None), 10)
    check(f"A13 a.jpg deleted: it left ({got})", got == ("0", "1"), b.out[-3:])
    shows = [ln for ln in b.out[n0:] if ln.startswith("blik: showing ")]
    check("A13 c stayed shown", all("/c.jpg (" in ln for ln in shows), shows)
    if wait_for(lambda: cht.blik_focused(rig.driver_env()), 5):
        kb.tap("q")
    check("A13 q quits", bool(wait_for(lambda: b.proc.poll() is not None, 10)), b.err[-3:])
    b.stop()
    # step 14: up to four compare panes on step 6's seven
    r = Run(rig, kb, env, "a14", MINIMAL + "[plugins]\nassess = false\n", groups / "a.jpg")
    ok = r.said("d", r"^blik: compare on") and wait_for(lambda: r.name() == "b.jpg", 5)
    check("A14 d: two panes, b active", bool(ok), r.b.out[-3:])
    ok = r.said("a", r"^blik: compare panes 3 active slot 0$") and wait_for(lambda: r.name() == "c.jpg", 5)
    check("A14 a: three panes, c active", bool(ok), r.b.out[-3:])
    ok = r.said("a", r"^blik: compare panes 4 active slot 0$") and wait_for(lambda: r.name() == "d.jpg", 5)
    check("A14 a: four panes, d active", bool(ok), r.b.out[-3:])
    check("A14 a: a fifth refused", bool(r.said("a", r"^blik: alert compare shows 4 panes at most")), r.b.out[-3:])
    ok = r.said("ctrl+Tab", r"^blik: compare panes 4 active slot 1$") and wait_for(lambda: r.name() == "a.jpg", 5)
    check("A14 ctrl+tab: pane 2 (a) active", bool(ok), r.b.out[-3:])
    r.settle()
    check("A14 Right: past the three held, to e", bool(r.step("Right", 4)) and r.name() == "e.jpg", r.b.out[-3:])
    ok = r.said("shift+a", r"^blik: compare panes 3 active slot 1$") and wait_for(lambda: r.name() == "b.jpg", 5)
    check("A14 shift+a: three panes, b active", bool(ok), r.b.out[-3:])
    check("A14 Esc closes compare", bool(r.said("Escape", r"^blik: compare off$")), r.b.out[-3:])
    r.settle()
    check("A14 q quits", bool(r.quit()), r.b.err[-3:])
    # h164 step 14 at a person's speed: Right and shift+a back to back, no wait for Right's picture
    # (h164's log had no line at all for its shift+a: pressed or lost while the pane loaded, D-353)
    r = Run(rig, kb, env, "a14b", MINIMAL + "[plugins]\nassess = false\n", groups / "a.jpg")
    ok = r.said("d", r"^blik: compare on") and r.said("a", r"^blik: compare panes 3 active slot 0$")
    ok = ok and r.said("a", r"^blik: compare panes 4 active slot 0$")
    ok = ok and r.said("ctrl+Tab", r"^blik: compare panes 4 active slot 1$")
    check("A14b four panes, pane 2 active", bool(ok), r.b.out[-3:])
    r.settle()
    n0 = len(r.b.out)
    r.key("Right")
    r.key("shift+a")
    dropped = wait_for(lambda: any(ln == "blik: compare panes 3 active slot 1" for ln in r.b.out[n0:]), 10)
    check("A14b Right then shift+a at once: shift+a still drops the pane", bool(dropped), r.b.out[n0:][-4:])
    check("A14b Esc closes compare", bool(r.said("Escape", r"^blik: compare off$")), r.b.out[-3:])
    r.settle()
    check("A14b q quits", bool(r.quit()), r.b.err[-3:])
    # step 15: a config with errors
    cfg, err, out, code = refused(env, '[view]\nsortt = "size"\nrecursive = "yes"\n', "a15", pics / "a-2018.jpg")
    want = [f"blik: config: {cfg}:2: [view] sortt is not a blik setting",
            f"blik: config: {cfg}:3: [view] recursive must be true or false, not a string"]
    check("A15 the refused config: its window, both lines on stderr, q exits 2",
          all(x in err for x in want) and "blik: config refused, 2 error(s) shown" in out and code == 2,
          f"exit {code} {err[-3:]}")
    # step 16: a config of one's own, read by --selftest-decode (here a scratch one, clean, then not)
    own = d / "a16-config"  # under route A's folder, cleared at each start
    (own / "blik").mkdir(parents=True)
    (own / "blik" / "config.toml").write_text(MINIMAL)
    e16 = dict(env, XDG_CONFIG_HOME=str(own))
    e16.pop("BLIK_CONFIG_HOME", None)
    run = subprocess.run([str(BLIK), "--selftest-decode", str(pics)], env=e16, capture_output=True, text=True,
                         stdin=subprocess.DEVNULL, check=False)
    check("A16 a clean config of one's own: --selftest-decode exits 0, no config line",
          run.returncode == 0 and "blik: config: " not in run.stderr, run.stderr[-300:])
    (own / "blik" / "config.toml").write_text(MINIMAL + "[view]\nsortt = 1\n")
    run = subprocess.run([str(BLIK), "--selftest-decode", str(pics)], env=e16, capture_output=True, text=True,
                         stdin=subprocess.DEVNULL, check=False)
    check("A16 an unknown key in it: exit 2, one config line",
          run.returncode == 2 and run.stderr.count("blik: config: ") == 1, run.stderr[-300:])


class Script(Run):
    """An h165 script's own start: its exact arguments from its own run folder, no socket (D-353)."""

    def __init__(self, rig, kb, env, cwd, *args, ready="blik: showing "):
        self.rig, self.kb, self.drv = rig, kb, rig.driver_env()
        self.b = Blik(env, *args, cwd=cwd)
        self.ipc = None
        wait_for(lambda: any(line.startswith(ready) for line in self.b.out), 20)
        wait_for(self.focus)


def h165_run(rig, name):
    """h165-NAME.sh's run folder, emptied"""
    run = SCRATCH / "rig" / "h165" / name
    if run.exists():
        rig.scratch_rmtree(run)
    run.mkdir(parents=True)
    (run / "plain.toml").write_text(MINIMAL)
    return run


def route_h165(rig, kb, env):
    """h165's four scripts, each with its own blik command line and its keys in its order"""
    from PIL import Image  # noqa: PLC0415
    # h165-palette.sh: blik --verbose --config plain.toml pics/a-2018.jpg
    run = h165_run(rig, "palette")
    (run / "pics").mkdir()
    for n in ("a-2018.jpg", "b-2016.jpg"):
        shutil.copyfile(CAM / NAMES[n], run / "pics" / n)
    r = Script(rig, kb, env, run, "--config", "plain.toml", "pics/a-2018.jpg")
    check("H165 palette 1. : opens it", bool(r.said("shift+semicolon", r"^blik: palette opens in viewer")), r.b.out[-3:])
    got = r.typed("swap the panes")
    check(f"H165 palette 2. 'swap the panes': compare_swap on top ({got})", bool(got) and got[3] == "compare_swap")
    ok = r.said("Return", r"^blik: alert compare_swap: compare is closed \(d opens it\)$")
    check("H165 palette 3. Enter: the faint row's reason", bool(ok), r.b.out[-3:])
    r.settle()
    check("H165 palette 4. q quits", bool(r.quit()), r.b.err[-3:])
    # h165-copies.sh: the same start, three pictures
    run = h165_run(rig, "copies")
    (run / "pics").mkdir()
    for n in ("a-2018.jpg", "b-2016.jpg", "c-2017-04.jpg"):
        shutil.copyfile(CAM / NAMES[n], run / "pics" / n)
    r = Script(rig, kb, env, run, "--config", "plain.toml", "pics/a-2018.jpg")
    ok = r.said("m", r"^blik: marked 1$") and r.said("Right", r"^blik: showing pics/b-2016\.jpg ")
    ok = ok and r.said("m", r"^blik: marked 2$")
    check("H165 copies 1-3. m, Right, m: two marked", bool(ok), r.b.out[-3:])
    r.settle()
    ok = r.said("shift+semicolon", r"^blik: palette opens in viewer")
    got = r.typed("recompress")
    check(f"H165 copies 4-5. `:`, 'recompress': recompress_marked on top ({got})",
          bool(ok) and bool(got) and got[3] == "recompress_marked")
    ok = r.said("Return", r"^blik: recompress confirm recompress 2 files")
    check("H165 copies 6. Enter: the confirm line counts 2", bool(ok), r.b.out[-3:])
    ok = r.said("Return", r"^blik: export done recompress: 2 written", 60)
    jxl = sorted(p.name for p in (run / "pics" / "export").glob("*.jxl"))
    check(f"H165 copies 7. Enter again: 2 written, pics/export holds {jxl}", bool(ok) and len(jxl) == 2,
          r.b.out[-3:])
    r.settle()
    check("H165 copies 8. q quits", bool(r.quit()), r.b.err[-3:])
    # h165-watch.sh: blik --verbose --grid --config plain.toml watch/c.jpg
    run = h165_run(rig, "watch")
    (run / "watch").mkdir()
    for dst, src in (("a.jpg", "a-2018.jpg"), ("c.jpg", "c-2017-04.jpg"), ("e.jpg", "d-2017-09.jpg")):
        shutil.copyfile(CAM / NAMES[src], run / "watch" / dst)
    shutil.copyfile(CAM / NAMES["b-2016.jpg"], run / "b.jpg")
    r = Script(rig, kb, env, run, "--grid", "--config", "plain.toml", "watch/c.jpg", ready="blik: watch ready 1 folder")
    n0 = len(r.b.out)
    shutil.copyfile(run / "b.jpg", run / "watch" / "b.jpg")
    got = wait_for(lambda: next((m.groups() for ln in r.b.out[n0:] if (m := JOINED_RE.match(ln))), None), 10)
    check(f"H165 watch 1. b.jpg copied in: it joined ({got})", got == ("1", "0"), r.b.out[-3:])
    n1 = len(r.b.out)
    (run / "watch" / "a.jpg").unlink()
    got = wait_for(lambda: next((m.groups() for ln in r.b.out[n1:] if (m := JOINED_RE.match(ln))), None), 10)
    check(f"H165 watch 2. a.jpg deleted: it left ({got})", got == ("0", "1"), r.b.out[-3:])
    r.settle()
    check("H165 watch 3. q quits", bool(r.quit()), r.b.err[-3:])
    # h165-panes.sh: blik --verbose --config groups.toml groups/a.jpg, seven plain pictures
    run = h165_run(rig, "panes")
    (run / "groups").mkdir()
    for name, rgb in (("a", (50, 70, 210)), ("b", (90, 210, 110)), ("c", (40, 170, 60)), ("d", (140, 20, 20)),
                      ("e", (170, 30, 30)), ("f", (230, 80, 80)), ("g", (200, 40, 40))):
        Image.new("RGB", (800, 600), rgb).save(run / "groups" / f"{name}.jpg")
    (run / "groups.toml").write_text(MINIMAL + "[plugins]\nassess = false\n")
    r = Script(rig, kb, env, run, "--config", "groups.toml", "groups/a.jpg")
    ok = r.said("d", r"^blik: compare on")
    check("H165 panes 1. d: compare on", bool(ok), r.b.out[-3:])
    check("H165 panes 2. a: three panes", bool(r.said("a", r"^blik: compare panes 3 active slot 0$")), r.b.out[-3:])
    check("H165 panes 3. a: four panes", bool(r.said("a", r"^blik: compare panes 4 active slot 0$")), r.b.out[-3:])
    ok = r.said("ctrl+Tab", r"^blik: compare panes 4 active slot 1$")
    check("H165 panes 4. ctrl+tab: pane 2 active", bool(ok), r.b.out[-3:])
    r.settle()
    check("H165 panes 5. Right: the active pane shows e", bool(r.said("Right", r"^blik: showing groups/e\.jpg ")),
          r.b.out[-3:])
    ok = r.said("shift+a", r"^blik: compare panes 3 active slot 1$")
    check("H165 panes 6. shift+a: three panes", bool(ok), r.b.out[-3:])
    check("H165 panes 7. Esc: compare off", bool(r.said("Escape", r"^blik: compare off$")), r.b.out[-3:])
    r.settle()
    check("H165 panes 8. q quits", bool(r.quit()), r.b.err[-3:])


def route_b(rig, kb, env):
    """each feature's key once, in another order, in one start"""
    from PIL import Image  # noqa: PLC0415
    d = SCRATCH / "rig" / "b"
    pics = d / "pics"
    pictures(pics)
    saved = d / "saved.jpg"
    Image.new("RGB", (400, 400), (30, 30, 200)).save(saved)  # no EXIF: the file's time, the newest
    fifo, script = standin(d, saved)
    cfg = (MINIMAL + '[view]\nremember = "session"\n'
           + f'[open_with]\nsatty = {{ command = ["sh", "{script}", "{{path}}"], copy = true }}\n')
    r = Run(rig, kb, env, "b", cfg, pics / "a-2018.jpg")
    try:
        r.key("e")
        shown = wait_for(lambda: r.ipc.get("playlist-pos") == 1 and r.name() == "a-2018 (edit).jpg", 5)
        n0 = len(r.b.out)
        save_now(fifo)
        got = wait_for(lambda: (d1 := [m.groups() for ln in r.b.out[n0:] if (m := DRAWN.match(ln))]) and square(d1[-1]),
                       10)
        check("B e: the copy made, shown, its save drawn", bool(shown and got), r.b.out[-3:])
    finally:
        release(fifo)
    r.settle()
    ok = (r.said("shift+o", r"^blik: order sharpest first", 60) and r.said("shift+o", r"^blik: order by colour", 60)
          and r.said("shift+o", r"^blik: order by time", 60))
    ok = ok and r.step("Home", 0)
    check(f"B shift+o x3, Home: the oldest first ({r.name()})", bool(ok) and r.name() == "b-2016.jpg", r.b.out[-3:])
    # five groups of one: the four years and the edit copy (no EXIF, the file's time: now)
    wait_for(lambda: any(ln.startswith("blik: time pass ") for ln in r.b.out), 10)
    got = r.said("ctrl+Right", r"^blik: group 2 of 5, 1 picture, first at 2$")
    check("B ctrl+right: group 2 of 5", bool(got) and r.ipc.get("playlist-pos") == 1, r.b.out[-3:])
    got = r.said("ctrl+Left", r"^blik: group 1 of 5, 1 picture, first at 1$")
    check("B ctrl+left: group 1 of 5", bool(got) and r.ipc.get("playlist-pos") == 0, r.b.out[-3:])
    ok = r.said("m", r"^blik: marked 1$") and r.step("Right", 1)
    check("B m, Right, alt+shift+m: 2 marked (1 added)",
          bool(ok) and bool(r.said("alt+shift+m", r"^blik: marked 2 \(range \+1\)$")), r.b.out[-3:])
    check("B ctrl+shift+m: 3 of 5 marked (inverted)",
          bool(r.said("ctrl+shift+m", r"^blik: marked 3 \(inverted\)$")), r.b.out[-3:])
    r.settle()
    fit = r.drawn()
    for _ in range(3):
        r.key("equal")  # h159 says =: US + (shift+=) is unbound in the default keys, T-357
    wait_for(lambda: (d1 := r.drawn()) and fit and int(d1[2]) > int(fit[2]) * 1.2, 5)
    r.settle()
    zoomed = r.drawn()
    ok = r.step("Right", 2) and r.step("Left", 1)
    check(f"B + x3, Right, Left: the zoom back ({r.drawn()})", bool(ok) and r.drawn() == zoomed != fit,
          f"fit {fit} zoomed {zoomed} now {r.drawn()}")
    for n in (1, 2):
        check(f"B alt+f: {n} stars or more, 2 of 5", bool(r.said("alt+f", rf"^blik: filter: rating:>={n}, 2 of 5")), r.b.out[-3:])
    r.settle()
    ok = r.said("Return", r"^blik: grid stars on 2 cells", 15)
    check("B Enter: the grid draws stars on 2 cells", bool(ok), r.b.out[-3:])
    r.settle()
    n0 = len(r.b.out)
    ok = r.grid_click(0, shift=True)
    rx = re.compile(r"^blik: marked \d+ \(range \+\d+\)$")
    check("B shift+click on a grid cell marks a range",
          bool(ok) and bool(wait_for(lambda: any(rx.match(ln) for ln in r.b.out[n0:]), 5)), r.b.out[-3:])
    r.settle()
    # the palette from the grid: ctrl+p first, a blocked row, digits, `:` and Esc
    check("B ctrl+p in the grid: the palette", bool(r.said("ctrl+p", r"^blik: palette opens in grid")), r.b.out[-3:])
    r.typed("compare")
    r.key("Down")
    check("B 'compare', Down, Enter: compare_swap's reason",
          bool(r.said("Return", r"^blik: alert compare_swap: compare is closed \(d opens it\)$")), r.b.out[-3:])
    r.settle()
    r.said("shift+semicolon", r"^blik: palette opens in grid")
    r.typed("2")  # alt+f's filter shows 2 of the 5
    check("B `:`, '2', Enter: picture 2 of the 2 shown",
          bool(r.said("Return", r"^blik: palette goes to picture 2 of 2$"))
          and bool(wait_for(lambda: r.ipc.get("playlist-pos") == 1, 5)), r.b.out[-3:])
    r.settle()
    r.said("shift+semicolon", r"^blik: palette opens in grid")
    check("B `:`, Esc: closed, blik runs", bool(r.said("Escape", r"^blik: palette closed$"))
          and r.b.proc.poll() is None, r.b.out[-3:])
    r.settle()
    check("B q quits", bool(r.quit()), r.b.err[-3:])
    # B2: h162's four new features, each once, in another order, in one start
    b2 = d / "b2"
    pictures(b2)
    r = Run(rig, kb, env, "b2", MINIMAL, b2 / "a-2018.jpg")
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    r.typed("c-20")
    files = wait_for(lambda: next((m.groups() for ln in r.b.out if (m := cht.FILES_RE.match(ln))
                                   and m.group(1) == "c-20"), None), 10)
    ok = r.said("Return", r"^blik: palette goes to file 3 of 4$")
    check(f"B2 'c-20', Enter: c-2017-04 by its name ({files})",
          bool(files) and files[5] == "file 3" and bool(ok) and bool(wait_for(lambda: r.name() == "c-2017-04.jpg", 5)),
          r.b.out[-3:])
    r.settle()
    r.said("m", r"^blik: marked 1$")
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    r.typed("orient copies")
    ok = r.said("Return", r"^blik: orient confirm orient 1 file: ") and r.said("Return", r"^blik: export done orient: ", 30)
    check("B2 m, 'orient copies', Enter, Enter: its copy in export/",
          bool(ok) and bool(wait_for(lambda: (b2 / "export" / "c-2017-04.jpg").exists(), 5)), r.b.out[-3:])
    r.settle()
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    r.typed("date folders")
    ok = r.said("Return", r"^blik: datefolders line ") and r.said("Return", r"^blik: datefolders applied 1 moved 0 failed$")
    ok = ok and r.settle() and r.said("u", r"^blik: datefolders undone 1 restored 0 refused$")
    check("B2 'date folders', Enter, Enter, u: moved and back",
          bool(ok) and (b2 / "c-2017-04.jpg").exists(), r.b.out[-3:])
    r.settle()
    r.said("shift+semicolon", r"^blik: palette opens in viewer")
    r.typed("colour management")
    check("B2 'colour management', Enter: off for the session",
          bool(r.said("Return", r"^blik: colour management off \(this session\)$")), r.b.out[-3:])
    r.settle()
    check("B2 q quits", bool(r.quit()), r.b.err[-3:])
    # B3: h164's new features, each once, in another order
    b3 = d / "b3"
    b3.mkdir()
    cht_drv[0], ct_kb[0] = rig.driver_env(), kb
    cfg, err, _out, code = refused(env, '[view]\nsort = "size"\nrecursive = true\nsort = "name"\n', "b3bad",
                                  b3)
    check("B3 a key written twice: its window, line 4 on stderr, q exits 2",
          any(ln.startswith(f"blik: config: {cfg}:4: ") and "duplicate key" in ln for ln in err) and code == 2,
          f"exit {code} {err[-3:]}")
    groups = b3 / "groups"
    group_pictures(groups)
    r = Run(rig, kb, env, "b3", MINIMAL + "[plugins]\nassess = false\n", groups / "a.jpg")
    ok = r.said("d", r"^blik: compare on") and r.said("a", r"^blik: compare panes 3 active slot 0$")
    ok = ok and r.said("ctrl+Tab", r"^blik: compare panes 3 active slot 1$")
    ok = ok and r.said("shift+a", r"^blik: compare panes 2 active slot [01]$")
    check("B3 d, a, ctrl+tab, shift+a: 3 panes, pane 2 active, back to 2", bool(ok), r.b.out[-3:])
    check("B3 the report on the 7 in compare", stats_plate(r) == "7", r.b.out[-3:])
    check("B3 Esc closes it", bool(r.said("Escape", r"^blik: stats closed$")), r.b.out[-3:])
    r.settle()
    check("B3 q quits", bool(r.quit()), r.b.err[-3:])
    w = watch_folder(b3)
    cfg = SCRATCH / "b3w.toml"
    cfg.write_text(MINIMAL)
    b = Blik(env, "--config", str(cfg), str(w / "e.jpg"))
    ready = wait_for(lambda: "blik: watch ready 1 folder" in b.out, 15)
    n0 = len(b.out)
    (w / "a.jpg").unlink()
    left = wait_for(lambda: next((m.groups() for ln in b.out[n0:] if (m := JOINED_RE.match(ln))), None), 10)
    n1 = len(b.out)
    shutil.copyfile(b3 / "b.jpg", w / "b.jpg")
    joined = wait_for(lambda: next((m.groups() for ln in b.out[n1:] if (m := JOINED_RE.match(ln))), None), 10)
    check(f"B3 the viewer on e: a deleted left, b copied joined ({left}, {joined})",
          bool(ready) and left == ("0", "1") and joined == ("1", "0"), b.out[-3:])
    if wait_for(lambda: cht.blik_focused(rig.driver_env()), 5):
        kb.tap("q")
    check("B3 q quits", bool(wait_for(lambda: b.proc.poll() is not None, 10)), b.err[-3:])
    b.stop()


def route_h167_satty(rig, kb, env):
    """h167-satty-back.sh's start, `blik --verbose --config satty.toml pics/photo.jpg` from its run folder, the
    shipped satty line's argv with a stand-in in satty's place: it refuses any name but .png, as satty does;
    "save" saves a square PNG over the file and waits, the next line exits (Esc), any other line exits
    unsaved (a FIFO, no sleep). At the exit the save goes back as photo (edit).jpg, the PNG deleted (T-362)"""
    from PIL import Image  # noqa: PLC0415
    run = SCRATCH / "rig" / "h167" / "satty-back"
    if run.exists():
        rig.scratch_rmtree(run)
    (run / "pics").mkdir(parents=True)
    shutil.copyfile(CAM / NAMES["a-2018.jpg"], run / "pics" / "photo.jpg")
    before = hashlib.sha256((run / "pics" / "photo.jpg").read_bytes()).hexdigest()
    saved = run / "saved.png"
    Image.new("RGB", (300, 300), (240, 240, 20)).save(saved)
    fifo = run / "save-now"
    os.mkfifo(fifo)
    standin = run / "satty-standin.sh"
    standin.write_text(f'#!/bin/sh\n# satty in the replay: --filename F --output-filename F, PNG only\n'
                       f'case "$4" in *.png) ;; *) echo "standin: only png" >&2; exit 1 ;; esac\n'
                       f'read cmd < "{fifo}"\n'
                       f'if [ "$cmd" = save ]; then cp "{saved}" "$4"; read _ < "{fifo}"; fi\n')
    (run / "satty.toml").write_text(
        MINIMAL + "[open_with]\n"
        f'satty = {{ command = ["sh", "{standin}", "--filename", "{{path}}", "--output-filename", "{{path}}"], '
        'copy = "png" }\n')
    r = Script(rig, kb, env, run, "--config", "satty.toml", "pics/photo.jpg")
    png = run / "pics" / "photo (edit).png"
    jpg = run / "pics" / "photo (edit).jpg"
    try:
        ok = r.said("e", r"^blik: open_with png copy photo \(edit\)\.png$", 20)
        check("H167 satty-back 1. e: the PNG copy made and handed over",
              bool(ok) and png.read_bytes()[:4] == b"\x89PNG", r.b.out[-3:])
        n0 = len(r.b.out)
        with open(fifo, "w") as f:  # steps 2-3: draw, ctrl+s
            f.write("save\n")
        ok = wait_for(lambda: "blik: open_with reloaded photo (edit).png" in r.b.out[n0:], 10)
        check("H167 satty-back 3. ctrl+s: the save reloaded", bool(ok), r.b.out[-3:])
        n1 = len(r.b.out)
        with open(fifo, "w") as f:  # step 4: Esc, satty closes
            f.write("close\n")
        ok = wait_for(lambda: "blik: open_with back photo (edit).jpg" in r.b.out[n1:], 15)
        head = jpg.read_bytes()[:2] if jpg.exists() else b""
        same = hashlib.sha256((run / "pics" / "photo.jpg").read_bytes()).hexdigest() == before
        check(f"H167 satty-back 4-5. Esc: photo (edit).jpg a JPEG ({head}), the PNG deleted "
              f"({not png.exists()}), the JPEG unchanged ({same})",
              bool(ok) and head == b"\xff\xd8" and not png.exists() and same, r.b.out[-3:])
    finally:
        try:  # a stand-in still waiting (a FAIL before its exit) gets its line and ends
            fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK)
            os.write(fd, b"end\n")
            os.close(fd)
        except OSError:
            pass
    r.settle()
    check("H167 satty-back 6. q quits", bool(r.quit()), r.b.err[-3:])


def route_h167_fill(rig, kb, env):
    """h167-fill.sh's starts from its run folder: `blik --verbose --config fill.toml --tiles
    --input-ipc-server=w.sock`, then three view tiles as the controller starts them, `blik --tile-into=w.sock
    --tile-view
    --config fill.toml --input-ipc-server=tN.sock clips/tone-N.mkv`, one at a time; alt+Return fills, the other
    two are held (their videos paused), alt+Return again gives them back, q quits (T-363)"""
    run = SCRATCH / "rig" / "h167" / "fill"
    if run.exists():
        rig.scratch_rmtree(run)
    (run / "clips").mkdir(parents=True)
    for k, hz in ((1, 300), (2, 600), (3, 1000)):
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=90",
                        "-f", "lavfi", "-i", f"sine=frequency={hz}:duration=90", "-c:v", "libx264", "-preset",
                        "ultrafast", "-c:a", "aac", "-shortest", str(run / "clips" / f"tone-{k}.mkv")],
                       stdin=subprocess.DEVNULL, check=True)
    (run / "fill.toml").write_text(MINIMAL + '[video]\ntile_sound = "all"\n')
    w = Blik(env, "--config", "fill.toml", "--tiles", "--input-ipc-server=w.sock", cwd=run)  # Blik adds --verbose
    helpers = []
    try:
        up = wait_for(lambda: (run / "w.sock").is_socket(), 15)
        for k in (1, 2, 3):
            helpers.append(Blik(env, "--tile-into=w.sock", "--tile-view", "--config", "fill.toml",
                                f"--input-ipc-server=t{k}.sock", f"clips/tone-{k}.mkv", cwd=run))
            up = up and wait_for(lambda k=k: (run / f"t{k}.sock").is_socket(), 20)
        check("H167 fill: the tiles window and three view tiles up", bool(up), w.out[-3:])
        own = [Ipc(run / f"t{k}.sock") for k in (1, 2, 3)]
        playing = wait_for(lambda: all((o.get("time-pos") or -1) > 0.5 for o in own), 20)
        focused = wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        n0 = len(w.out)
        if focused:
            kb.tap("alt+Return")
        held = wait_for(lambda: "blik: tiles held 2" in w.out[n0:], 5)
        # the focused tile fills (the pointer's or the first); the other two pause
        paused = wait_for(lambda: sorted(bool(o.get("pause")) for o in own) == [False, True, True], 5)
        check("H167 fill 1. alt+Return: one tile fills, the other two held, their videos paused",
              bool(playing and held and paused) and "blik: tile fill on" in w.out[n0:]
              and any(ln.startswith("blik: view held video true") for ln in w.out[n0:]),
              (w.out[n0:][-4:], [o.get("pause") for o in own]))
        n1 = len(w.out)
        if cht.blik_focused(rig.driver_env()):
            kb.tap("alt+Return")
        back = wait_for(lambda: [o.get("pause") for o in own] == [False, False, False], 5)
        check("H167 fill 2. alt+Return again: the tiles back, all three playing",
              bool(back) and "blik: tile fill off" in w.out[n1:], w.out[n1:][-4:])
        for o in own:
            o.s.close()
        for i in range(3):  # each q closes the focused tile, the third quits blik
            if w.proc.poll() is None and cht.blik_focused(rig.driver_env()):
                kb.tap("q")
            wait_for(lambda i=i: w.proc.poll() is not None
                     or sum(bool(re.match(r"blik: tile \d+ closed$", ln)) for ln in w.out) > i, 10)
        closed = sum(bool(re.match(r"blik: tile \d+ closed$", ln)) for ln in w.out)
        check(f"H167 fill 3. q three times: {closed} tiles closed, the third quits",
              bool(wait_for(lambda: w.proc.poll() is not None, 10)) and closed == 3, (w.out[-3:], w.err[-3:]))
    finally:
        w.stop()
        for h in helpers:
            h.stop()


# H-168 (T-364 .. T-366): the tiles by mouse, replayed with a virtual pointer
BAR_LINE = re.compile(r"blik: tiles bar (\S+) at (\d+),(\d+),(\d+),(\d+)$")
ROW_LINE = re.compile(r"blik: tile (\d+) buttons (.*)$")
TILES_LINE = re.compile(r"blik: tiles \d+ \w+ focus \d+( filled)?: (.*)$")


def sway_rect(drv, pid):
    """The window of `pid` in the rig's sway: x, y, width, height (video-test's window_rect)."""
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    nodes = [tree]
    while nodes:
        n = nodes.pop()
        if n.get("pid") == pid:
            r = n["rect"]
            return r["x"], r["y"], r["width"], r["height"]
        nodes += n.get("nodes", []) + n.get("floating_nodes", [])
    raise RuntimeError(f"no window for pid {pid}")


def tile_rects(w):
    """The last `blik: tiles N LAYOUT focus K[ filled]: x,y,w,h ...` line's rects (video-test's tile_rects)."""
    lines = [x for x in w.out if TILES_LINE.match(x)]
    if not lines:
        return []
    return [tuple(float(v) for v in r.split(",")) for r in TILES_LINE.match(lines[-1]).group(2).split()]


class Mouse:
    """The pointer on one tiles window: moves that egui sees (two motions, a frame after each), clicks 0.65 s
    apart (egui takes two within 0.3 s for a double), each behind the focus guard."""

    def __init__(self, rig, ptr, w):
        self.drv, self.ptr, self.w, self.last = rig.driver_env(), ptr, w, 0.0

    def origin(self):
        x, y, _, _ = sway_rect(self.drv, self.w.proc.pid)
        return x, y

    def move(self, x, y):
        if not cht.blik_focused(self.drv):
            raise RuntimeError("H168: blik is not focused - pointer not moved")
        ox, oy = self.origin()
        for dx in (0, 3):
            n0 = len(self.w.out)
            self.ptr.move_to(int(ox + x) + dx, int(oy + y))
            suite_waits.frames_after(self.w, n0, 1, 1.0)

    def click(self, x, y, button="left"):
        gap = 0.65 - (time.monotonic() - self.last)
        if gap > 0:
            suite_waits.hold(gap, "measured: clicks 0.65 s apart, egui takes two within 0.3 s for a double")
        self.move(x, y)
        if not cht.blik_focused(self.drv):
            raise RuntimeError("H168: blik is not focused - click not sent")
        self.ptr.click(button)
        self.last = time.monotonic()

    def bar(self):
        got = {}
        for x in self.w.out:
            m = BAR_LINE.match(x)
            if m:
                got[m.group(1)] = tuple(int(m.group(k)) for k in range(2, 6))
        return got

    def bar_current(self):
        """The bar's lines at the window's present size (video-test's bar_current): the window at its
        workspace's size, then the pointer in the bar's strip, so a bar hidden while sway sized the window
        shows and logs its buttons again (T-391; 0.6.128's testpc runs clicked a first-size place)."""

        def sized():
            ws = next(x for x in json.loads(subprocess.run(["swaymsg", "-t", "get_workspaces"], env=self.drv,
                                                           capture_output=True, text=True, check=True).stdout)
                      if x["focused"])["rect"]
            _, _, cw, ch = sway_rect(self.drv, self.w.proc.pid)
            return cw >= ws["width"] - 50 and ch >= ws["height"] - 50
        wait_for(sized, 5)
        _, _, cw, ch = sway_rect(self.drv, self.w.proc.pid)
        self.move(cw / 2, ch - 12)
        suite_waits.frames_after(self.w, len(self.w.out), 2, 1.0)

    def bar_click(self, name):
        if not wait_for(lambda: name in self.bar(), 5):
            return False
        self.bar_current()
        bx, by, bw, bh = self.bar()[name]
        self.click(bx + bw / 2, by + bh / 2)
        return True

    def rects(self):
        return tile_rects(self.w)

    def tile_click(self, k, button="left"):
        r = self.rects()[k]
        self.click(r[0] + r[2] * 0.3, r[1] + r[3] * 0.3, button)

    def row(self):
        for x in reversed(self.w.out):
            if x == "blik: tile buttons hidden":
                return None
            m = ROW_LINE.match(x)
            if m:
                got = {}
                for part in m.group(2).split("; "):
                    name, at = part.split(" at ")
                    got[name] = tuple(int(float(v)) for v in at.split(","))
                return int(m.group(1)), got
        return None

    def hover(self, k):
        r = self.rects()[k]
        self.move(r[0] + r[2] * 0.5, r[1] + r[3] * 0.6)

    def row_click(self, k, name):
        """Tile k's row button `name`, the row shown first by a move over the tile."""
        r = self.rects()[k]
        self.hover(k)

        def mine():
            """tile k's row (the last row line may be another tile's): the button across tile k and above its
            bottom; the row sits at the top of the tile's cell, which can be above the picture's rect"""
            got = self.row()
            if not got or name not in got[1]:
                return False
            bx, by, _, _ = got[1][name]
            return r[0] <= bx < r[0] + r[2] and by < r[1] + r[3]

        if not wait_for(mine, 3):
            return False
        bx, by, bw, bh = self.row()[1][name]
        self.click(bx + bw / 2, by + bh / 2)
        return True


def h168_start(env, run, cfg, files):
    """The script's starts from its run folder: `blik --verbose --config CFG --tiles --input-ipc-server=w.sock`,
    then one view tile per entry, `blik --verbose --tile-into=w.sock --tile-view --config CFG
    --input-ipc-server=tK.sock FILES...`, each after the one before answers."""
    w = Blik(env, "--config", cfg, "--tiles", "--input-ipc-server=w.sock", cwd=run)
    helpers = []
    up = wait_for(lambda: (run / "w.sock").is_socket(), 15)
    for k, names in enumerate(files, 1):
        helpers.append(Blik(env, "--tile-into=w.sock", "--tile-view", "--config", cfg,
                            f"--input-ipc-server=t{k}.sock", *names, cwd=run))
        up = up and wait_for(lambda k=k: (run / f"t{k}.sock").is_socket(), 20)
    up = up and wait_for(lambda: len(tile_rects(w)) == len(files), 20)
    return w, helpers, bool(up)


def h168_why(w, helpers):
    """A start that failed: the window's last tile lines and each helper's last lines."""
    return ([x for x in w.out if x.startswith("blik: tile")][-4:],
            [(h.out[-2:], h.err[-2:], h.proc.poll()) for h in helpers])


def h168_quit(rig, kb, w, mouse, tiles, tag):
    """q on the tile under the pointer until the window quits (each q closes one tile)."""
    for i in range(tiles):
        if w.proc.poll() is not None:
            break
        if mouse.rects():
            mouse.hover(0)
        if cht.blik_focused(rig.driver_env()):
            kb.tap("q")
        wait_for(lambda i=i: w.proc.poll() is not None
                 or sum(bool(re.match(r"blik: tile \d+ closed$", ln)) for ln in w.out) > i, 10)
    check(f"{tag}: q until the window quits", bool(wait_for(lambda: w.proc.poll() is not None, 10)), w.out[-3:])


def h168_clips(run, kind, n):
    run.mkdir(parents=True)
    (run / "clips").mkdir()
    for k in range(1, n + 1):
        src = (["-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=90", "-f", "lavfi", "-i",
                f"sine=frequency={(300, 600, 1000)[k - 1]}:duration=90", "-c:v", "libx264", "-preset", "ultrafast",
                "-c:a", "aac", "-shortest", str(run / "clips" / f"tone-{k}.mkv")] if kind == "tone" else
               ["-f", "lavfi", "-i", (f"color=c={('0xc02020', '0x20c020', '0x2020c0', '0xc0c0c0')[k - 1]}:size=640x360"
                                      ":rate=30:duration=90"), "-c:v", "libx264", "-preset", "ultrafast",
                str(run / "clips" / f"colour-{k}.mkv")])
        subprocess.run(["ffmpeg", "-v", "error", *src], stdin=subprocess.DEVNULL, check=True)


# h170-bar.sh's uosc: mpvtender's plugin folder here, a fleet box's shipped copy there (D-299)
UOSC = Path(os.environ.get("BLIK_UOSC", Path.home() / ".local" / "share" / "mpvtender" / "plugins" / "uosc" / "src"
                           / "uosc"))
H170_TOML = '[ui]\nchrome = "minimal"\n\n[video]\nat_end = "stay"\n\n[colors]\nbackground = "#808080"\n'
H170_LOAD = r"^blik: video load .*media/tone\.mkv "


def route_h170_bar(rig, kb, env, keys, tag):
    """h170-bar.sh: `blik --verbose --config bar.toml --mpv-config=mpv --mpv-profile=blik-uosc
    --image-display-duration=4 media/grey.png media/tone.mkv` from its run folder; `keys` sent while the grey
    picture shows (none: the slideshow moves on by itself), then q; the script's two CHECKs (T-370)"""
    run = SCRATCH / "rig" / "h170" / f"bar-{tag[0]}"
    if run.exists():
        rig.scratch_rmtree(run)
    (run / "media").mkdir(parents=True)
    (run / "mpv").mkdir()
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "color=c=0x808080:size=800x600", "-frames:v", "1",
                    str(run / "media" / "grey.png")], stdin=subprocess.DEVNULL, check=True)
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=30", "-f",
                    "lavfi", "-i", "sine=frequency=440:duration=30", "-c:v", "libx264", "-preset", "ultrafast", "-c:a",
                    "aac", "-shortest", str(run / "media" / "tone.mkv")], stdin=subprocess.DEVNULL, check=True)
    (run / "bar.toml").write_text(H170_TOML)
    (run / "mpv" / "mpv.conf").write_text(f"[blik-uosc]\nosc=no\nscripts-append={UOSC}\n")
    r = Script(rig, kb, env, run, "--config", "bar.toml", "--mpv-config=mpv", "--mpv-profile=blik-uosc",
               "--image-display-duration=4", "media/grey.png", "media/tone.mkv")
    try:
        painted = sum(1 for x in r.b.out if x.startswith("blik: first-paint"))
        check(f"H170 bar {tag} 1. the grey picture shown ({painted})", painted >= 1, r.b.out[-3:])
        for k in keys:
            r.said(k, H170_LOAD, 10)
        played = wait_for(lambda: any(re.match(H170_LOAD, x) for x in r.b.out), 15)
        n = sum(1 for x in r.b.out if re.match(H170_LOAD, x))
        check(f"H170 bar {tag} 2. the video played after it ({n})", bool(played) and n >= 1, r.b.out[-3:])
        u = sum(1 for x in r.b.out if re.match(r"^blik: video profile blik-uosc script .*uosc 0$", x))
        check(f"H170 bar {tag} 2. uosc loaded for the video's bar ({u})", u >= 1,
              [x for x in r.b.out if x.startswith("blik: video profile")][-2:])
        r.settle()
    finally:
        check(f"H170 bar {tag} 3. q quits", bool(r.quit()), r.b.err[-3:])


# h171-tilebuttons.sh's helper, written into its run folder as add.py: 12 controller buttons on every tile's
# row through the window's socket (T-389, T-390), the same text here and in the script
H171_ADD = """import json
import socket
import sys

s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(10)
s.connect(sys.argv[1])
f = s.makefile("rb")
ok = 0
for k in range(1, 13):
    line = {"command": ["blik", "button_add", f"c{k}", "tile", "U+E244", f"Button {k}", f"h171 c{k}"],
            "request_id": k}
    s.sendall(json.dumps(line).encode() + b"\\n")
    while True:
        msg = json.loads(f.readline())
        if msg.get("request_id") == k:
            break
    ok += msg.get("error") == "success"
print(f"blik: h171 buttons added {ok} of 12")
"""
H171_STEP = {"forward": r"^blik: tile \d+ button forward$", "back": r"^blik: tile \d+ button back$",
             "more": r"^blik: tile \d+ more open$", "list": r"^blik: tile \d+ button ctl:c\d+ \(more\)$",
             "big": r"^blik: tile \d+ to place 1 \(tile \d+ to place \d+\)$"}
LIST_LINE = re.compile(r"^blik: tile (\d+) list (.*)$")


def h171_float(rig, w, size=(1100, 700)):
    """The scripts' `swaymsg "[pid=W] floating enable, resize set 1100 700"`, retried until sway has the window,
    then its new size"""
    drv = rig.driver_env()
    cmd = ["swaymsg", f"[pid={w.proc.pid}] floating enable, resize set {size[0]} {size[1]}"]
    done = wait_for(lambda: subprocess.run(cmd, env=drv, capture_output=True).returncode == 0, 10)
    return bool(done) and bool(wait_for(lambda: sway_rect(drv, w.proc.pid)[2:] == size, 5))


def route_h171_buttons(rig, kb, ptr, env, steps, tag):
    """h171-tilebuttons.sh: three view tiles with tones, `python -I add.py w.sock` (12 controller buttons on every
    row), the window floated to 1100 x 700 so a row overflows; `steps` of (button, tile index), each with its
    outcome line (T-387, T-390); "list" clicks the open list's last line."""
    run = SCRATCH / "rig" / "h171" / f"tb-{tag[0]}"  # short: a socket path has 108 bytes
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "tone", 3)
    (run / "tb.toml").write_text(MINIMAL)
    (run / "add.py").write_text(H171_ADD)
    w, helpers, up = h168_start(env, run, "tb.toml", [[f"clips/tone-{k}.mkv"] for k in (1, 2, 3)])
    try:
        check(f"H171 buttons {tag}: the tiles window and three view tiles up", up, h168_why(w, helpers))
        added = subprocess.run(["python", "-I", "add.py", "w.sock"], cwd=run, capture_output=True, text=True,
                               stdin=subprocess.DEVNULL).stdout.strip()
        check(f"H171 buttons {tag}: add.py added 12 buttons", added == "blik: h171 buttons added 12 of 12", added)
        check(f"H171 buttons {tag}: the window floated to 1100 x 700", h171_float(rig, w), sway_rect(
            rig.driver_env(), w.proc.pid))
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        wait_for(lambda: len(tile_rects(w)) == 3 and max(r[0] + r[2] for r in tile_rects(w)) <= 1100, 5)
        mouse = Mouse(rig, ptr, w)
        for name, k in steps:
            n0 = len(w.out)
            if name == "list":
                lines = [x for x in w.out if LIST_LINE.match(x)]
                ok = bool(lines)
                if ok:
                    last = LIST_LINE.match(lines[-1]).group(2).split("; ")[-1]
                    lx, ly, lw, lh = (int(float(v)) for v in last.split(" at ")[1].split(","))
                    mouse.click(lx + lw / 2, ly + lh / 2)
            else:
                ok = mouse.row_click(k, name)
            got = ok and wait_for(lambda n0=n0, name=name: any(re.match(H171_STEP[name], x) for x in w.out[n0:]), 3)
            check(f"H171 buttons {tag}: tile {k + 1}'s {name} -> {H171_STEP[name]}", bool(got),
                  (ok, mouse.row(), mouse.rects(), [x for x in w.out[n0:] if x.startswith("blik: tile")][-6:]))
        h168_quit(rig, kb, w, mouse, 3, f"H171 buttons {tag}")
    finally:
        w.stop()
        for h in helpers:
            h.stop()


H171_BAR = {"away": r"^blik: tiles bar away$", "edge": r"^blik: tiles bar shown$",
            "click": r"^blik: tiles close all (asked )?\(2\)$", "esc": r"^blik: tiles close all kept \(2\)$",
            "alt+q": r"^blik: tiles close all (asked )?\(2\)$"}


def route_h171_bar(rig, kb, ptr, env, steps, tag, label="H171"):
    """h171-bar.sh / h172-bar.sh: two view tiles with tones, the default config (the bar over the tiles, hidden
    3 s after the pointer leaves, close all asked first): `steps` of away (the pointer to the window's middle),
    edge (to its bottom edge), click (the bar's close all), hold (h172's step 4: the question stays 6.5 s, no
    plate fade), esc, alt+q, each with its outcome line (T-391, T-388); the last close quits the window."""
    run = SCRATCH / "rig" / label.lower() / f"bar-{tag[0]}"
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "tone", 2)
    (run / "bar.toml").write_text(MINIMAL)
    w, helpers, up = h168_start(env, run, "bar.toml", [[f"clips/tone-{k}.mkv"] for k in (1, 2)])
    try:
        check(f"{label} bar {tag}: the tiles window and two view tiles up", up, h168_why(w, helpers))
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        mouse = Mouse(rig, ptr, w)
        _, _, ww, wh = sway_rect(rig.driver_env(), w.proc.pid)
        for step in steps:
            n0 = len(w.out)
            if step == "hold":
                # the owner's step 4 is a wait: held past the plate's 5 s fade, then the next step answers.
                # The window took the question as a sticky line (never faded); a view tile is a whole blik
                # view with its own plate, so a bare `status faded` may be a view's own line
                sticky = any(x.startswith("blik: status line sticky: close all ") for x in w.out)
                suite_waits.hold(6.5, "measured: the owner's step 4, the question held past the plate's 5 s fade")
                check(f"{label} bar {tag}: hold -> the question is the window's sticky line, held 6.5 s", sticky,
                      [x for x in w.out if x.startswith(("blik: tiles close", "blik: status line"))][-4:])
                continue
            if step == "away":
                mouse.move(ww / 2, wh / 2)
                timeout = 8
            elif step == "edge":
                mouse.move(ww / 2, wh - 10)
                timeout = 3
            elif step == "click":
                mouse.bar_click("close_all")
                timeout = 3
            else:
                if not cht.blik_focused(rig.driver_env()):
                    raise RuntimeError(f"H171: blik is not focused - {step} not sent")
                kb.tap("Escape" if step == "esc" else step)
                timeout = 3
            got = wait_for(lambda n0=n0, step=step: any(re.match(H171_BAR[step], x) for x in w.out[n0:]), timeout)
            check(f"{label} bar {tag}: {step} -> {H171_BAR[step]}", bool(got),
                  [x for x in w.out[n0:] if x.startswith("blik: tiles")][-4:])
        closed = any(re.match(r"^blik: tiles close all \(2\)$", x) for x in w.out)
        check(f"{label} bar {tag}: close all closed both tiles and the window quit", closed
              and bool(wait_for(lambda: w.proc.poll() is not None, 10)), w.out[-3:])
    finally:
        w.stop()
        for h in helpers:
            h.stop()


# h173-stars.sh's helper, written into its run folder as panel.py: the controller's toast (show-text) and
# Tab panel (osd-overlay ass-events, id 42) with its rating, U+2605 filled and U+2606 empty stars, on a
# tile's socket (T-392); the same text here and in the script. argv: the socket, then the order
# (`toast,panel`)
H173_PANEL = r"""import json
import socket
import sys

stars = "\u2605\u2605\u2605\u2606\u2606"
cmds = {"toast": ["show-text", "Rating test  " + stars, 30000],
        "panel": ["osd-overlay", 42, "ass-events", "{\\b1}Rating test{\\b0}\\N" + stars + " 3.5"]}
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(10)
s.connect(sys.argv[1])
f = s.makefile("rb")
names = sys.argv[2].split(",")
ok = 0
for k, name in enumerate(names, 1):
    s.sendall(json.dumps({"command": cmds[name], "request_id": k}).encode() + b"\n")
    while True:
        msg = json.loads(f.readline())
        if msg.get("request_id") == k:
            break
    ok += msg.get("error") == "success"
print(f"blik: h173 sent {ok} of {len(names)}")
"""


def route_h173_bar(rig, kb, ptr, env, steps, tag):
    """h173-bar.sh: one view tile with a tone, the default config (T-393, D-376): `steps` of away (the pointer
    to the window's middle: `tiles bar away`, the tile down to the window's bottom) and edge (to its bottom
    edge: `tiles bar shown`, the tile stopping at the bar's 36 px), then q quits."""
    run = SCRATCH / "rig" / "h173" / f"bar-{tag[0]}"
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "tone", 1)
    (run / "bar.toml").write_text(MINIMAL)
    w, helpers, up = h168_start(env, run, "bar.toml", [["clips/tone-1.mkv"]])
    try:
        check(f"H173 bar {tag}: the tiles window and one view tile up", up, h168_why(w, helpers))
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        mouse = Mouse(rig, ptr, w)
        _, _, ww, wh = sway_rect(rig.driver_env(), w.proc.pid)

        def low():
            rs = tile_rects(w)
            return max((r[1] + r[3] for r in rs), default=0)
        for step in steps:
            n0 = len(w.out)
            if step == "away":
                mouse.move(ww / 2, wh / 2)
                line, timeout = r"^blik: tiles bar away$", 8
                shape = lambda: low() > wh - 36 + 1  # noqa: E731
            else:
                mouse.move(ww / 2, wh - 10)
                line, timeout = r"^blik: tiles bar shown$", 3
                shape = lambda: 0 < low() <= wh - 36 + 1  # noqa: E731
            got = wait_for(lambda n0=n0, line=line: any(re.match(line, x) for x in w.out[n0:]), timeout)
            fits = wait_for(shape, 2)
            check(f"H173 bar {tag}: {step} -> {line[1:-1]}, the tile's bottom {round(low())} of {wh}",
                  bool(got) and bool(fits), [x for x in w.out[n0:] if x.startswith("blik: tiles")][-3:])
        h168_quit(rig, kb, w, mouse, 1, f"H173 bar {tag}")
    finally:
        w.stop()
        for h in helpers:
            h.stop()


def route_h173_stars(rig, kb, ptr, env, order, tag):
    """h173-stars.sh: one view tile with a tone, then `python -I panel.py t1.sock ORDER` (the controller's
    toast and panel with stars); each draws with no glyph missing (`blik: show-text glyphs missing 0 ...`,
    T-392); q quits."""
    run = SCRATCH / "rig" / "h173" / f"stars-{tag[0]}"
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "tone", 1)
    (run / "stars.toml").write_text(MINIMAL)
    (run / "panel.py").write_text(H173_PANEL)
    w, helpers, up = h168_start(env, run, "stars.toml", [["clips/tone-1.mkv"]])
    try:
        check(f"H173 stars {tag}: the tiles window and one view tile up", up, h168_why(w, helpers))
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        sent = subprocess.run([sys.executable, "-I", "panel.py", "t1.sock", order], cwd=run, env=env,
                              capture_output=True, text=True, timeout=30, check=False).stdout.strip()

        def lines():
            return [x for b in [w, *helpers] for x in b.out if " glyphs missing " in x]
        wait_for(lambda: len(lines()) >= 2, 3)
        ok = {name: any(x.startswith(f"blik: {name} glyphs missing 0 ") for x in lines())
              for name in ("show-text", "osd-overlay")}
        check(f"H173 stars {tag}: {sent}; the toast and the panel draw every star", sent == "blik: h173 sent 2 of 2"
              and all(ok.values()), (sent, lines()[-2:]))
        mouse = Mouse(rig, ptr, w)
        h168_quit(rig, kb, w, mouse, 1, f"H173 stars {tag}")
    finally:
        w.stop()
        for h in helpers:
            h.stop()


SVG_INSIDE = {"frame-png.svg": ((224, 128, 32), "PNG", "image/png"),
              "frame-jpeg.svg": ((32, 80, 208), "JPEG", "image/jpeg")}


def h168_svg_files(run):
    """h168-svg.sh's two SVGs, 800 x 500: a grey frame with an orange PNG / a blue JPEG of 640 x 360
    inside (PIL in ffmpeg's place, the same colours and the same SVG text)"""
    import base64  # noqa: PLC0415
    import io  # noqa: PLC0415

    from PIL import Image  # noqa: PLC0415
    for name, (rgb, fmt, mime) in SVG_INSIDE.items():
        buf = io.BytesIO()
        Image.new("RGB", (640, 360), rgb).save(buf, fmt)
        data = base64.b64encode(buf.getvalue()).decode()
        (run / name).write_text(
            '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
            'width="800" height="500"><rect width="800" height="500" fill="#808080"/>'
            f'<image x="80" y="70" width="640" height="360" xlink:href="data:{mime};base64,{data}"/></svg>\n')
    (run / "svg.toml").write_text(MINIMAL)


def h168_svg_seen(r, name):
    """the window shows `name`: its picture's colour at the drawn centre, the grey frame 20 of 800 px in
    from the left edge (both read on screen, so the embedded picture was drawn, not only the SVG)"""
    rgb = SVG_INSIDE[name][0]

    def both():
        got = r.drawn()
        if not got:
            return False
        cx, cy, hw, _hh, _q = (int(v) for v in got)
        scr = Screen(r.drv)
        scr.grab()
        inside = scr.at(scr.x + cx, scr.y + cy)
        frame = scr.at(scr.x + cx - hw + max(2, hw * 2 * 20 // 800), scr.y + cy)
        return ct.near(inside, rgb) and ct.near(frame, (128, 128, 128)) and (inside, frame)
    return wait_for(both, 5)


def route_h168_svg(rig, kb, env, keys, tag):
    """h168-svg.sh's start, `blik --verbose --config svg.toml frame-png.svg frame-jpeg.svg` from its run
    folder; each key in `keys` (Right / Left) and the picture inside the SVG then on screen"""
    run = SCRATCH / "rig" / "h168" / f"svg-{tag[0]}"
    if run.exists():
        rig.scratch_rmtree(run)
    run.mkdir(parents=True)
    h168_svg_files(run)
    r = Script(rig, kb, env, run, "--config", "svg.toml", "frame-png.svg", "frame-jpeg.svg")
    try:
        r.settle()
        seen = h168_svg_seen(r, "frame-png.svg")
        check(f"H168 svg {tag} 1. the orange PNG inside the grey frame ({seen})", bool(seen), r.b.out[-3:])
        for k in keys:
            name, pos = ("frame-jpeg.svg", 2) if k == "Right" else ("frame-png.svg", 1)
            shown = r.said(k, rf"^blik: showing .*{re.escape(name)} \({pos}/2\)", 10)
            r.settle()
            seen = h168_svg_seen(r, name) if shown else None
            check(f"H168 svg {tag} {k}: {name} shown, its picture inside the frame ({seen})", bool(seen),
                  r.b.out[-3:])
        refused = [ln for ln in r.b.out if "cannot open" in ln or ln.startswith("blik: alert")]
        check(f"H168 svg {tag}: no picture refused ({len(refused)})", not refused, refused[-2:])
    finally:
        check(f"H168 svg {tag}: q quits", bool(r.quit()), r.b.err[-3:])


def route_h168_bar(rig, kb, ptr, env, order, tag):
    """h168-bar.sh: three view tiles with tones; each bar button in `order` and its outcome line (T-364)."""
    run = SCRATCH / "rig" / "h168" / f"bar-{tag[0]}"  # short: a socket path has 108 bytes
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "tone", 3)
    (run / "bar.toml").write_text(MINIMAL)
    w, helpers, up = h168_start(env, run, "bar.toml", [[f"clips/tone-{k}.mkv"] for k in (1, 2, 3)])
    try:
        check(f"H168 bar {tag}: the tiles window and three view tiles up", up, h168_why(w, helpers))
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        mouse = Mouse(rig, ptr, w)
        pauses = 0
        for name in order:
            n0 = len(w.out)
            if name == "pause_all":
                pauses += 1
                want = "blik: tiles: every tile paused" if pauses % 2 else "blik: tiles: every tile playing"
            else:
                want = {"centre": "blik: tiles layout centre", "best": "blik: tiles layout best",
                        "grid": "blik: tiles layout grid", "sound": "blik: tile sound: all tiles",
                        "grow": "blik: tiles size share", "shrink": "blik: tiles size "}[name]
            ok = mouse.bar_click(name) and wait_for(
                lambda n0=n0, want=want: any(x.startswith(want) for x in w.out[n0:]), 3)
            check(f"H168 bar {tag}: {name} -> {want}", bool(ok), w.out[n0:][-3:])
        h168_quit(rig, kb, w, mouse, 3, f"H168 bar {tag}")
    finally:
        w.stop()
        for h in helpers:
            h.stop()


def route_h168_reorder(rig, kb, ptr, env, steps, tag, label="H168"):
    """h168-reorder.sh / h169-reorder.sh: four one-colour view tiles; `steps` of ("bar" | "key" | ("pick", k) |
    ("undo", k) | ("undo", "gap") | ("none", k) | "esc"), each with its outcome line (T-365, T-384): an undo
    takes the last pick back, on tile k or in the gap between tiles 0 and 1; "none" is a right click with no
    pick left. No click in the mode may reach a tile's video (mpv 0.42 opens its menu on a right click)."""
    run = SCRATCH / "rig" / label.lower() / f"reo-{tag[0]}"  # short: a socket path has 108 bytes
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "colour", 4)
    (run / "reorder.toml").write_text(MINIMAL)
    w, helpers, up = h168_start(env, run, "reorder.toml", [[f"clips/colour-{k}.mkv"] for k in (1, 2, 3, 4)])
    try:
        check(f"{label} reorder {tag}: the tiles window and four view tiles up", up, h168_why(w, helpers))
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        mouse = Mouse(rig, ptr, w)
        for step in steps:
            n0 = len(w.out)
            if step == "bar":
                ok, want = mouse.bar_click("reorder"), "blik: tiles reorder on"
            elif step == "key":
                if cht.blik_focused(rig.driver_env()):
                    kb.tap("alt+o")
                ok, want = True, "blik: tiles reorder on"
            elif step == "esc":
                if cht.blik_focused(rig.driver_env()):
                    kb.tap("Escape")
                ok, want = True, "blik: tiles reorder cancelled"
            else:
                what, k = step
                if k == "gap":
                    # the middle of the gap between tile 0's right edge and tile 1's left edge
                    a, b = mouse.rects()[0], mouse.rects()[1]
                    mouse.click((a[0] + a[2] + b[0]) / 2, a[1] + a[3] * 0.5, "right")
                else:
                    mouse.tile_click(k, "left" if what == "pick" else "right")
                ok = True
                want = {"undo": "blik: tiles reorder undo", "none": "blik: tiles reorder undo none"}.get(
                    what, "blik: tiles reorder pick")
            got = ok and wait_for(lambda n0=n0, want=want: any(
                (x.startswith(want) and (want.endswith(" none") or not x.endswith(" none")))
                or (want.endswith("pick") and x.startswith("blik: tiles order "))
                for x in w.out[n0:]), 3)
            check(f"{label} reorder {tag}: {step} -> {want}", bool(got), w.out[n0:][-3:])
        orders = [x for x in w.out if x.startswith("blik: tiles order ")]
        net, applies = 0, False  # three picks in one mode session apply the order (the fourth tile goes last)
        for s in steps:
            if not isinstance(s, tuple):
                net = 0
            elif s[0] == "pick":
                net += 1
                applies = applies or net >= 3
            elif s[0] == "undo":
                net -= 1
        if applies:
            check(f"{label} reorder {tag}: the order applied once its picks were in", len(orders) >= 1, orders)
        on, mpv = False, []
        for x in w.out:
            if x.startswith("blik: tiles reorder on"):
                on = True
            elif x.startswith(("blik: tiles reorder cancelled", "blik: tiles order ")):
                on = False
            elif on and x.startswith("blik: video mouse MBTN"):
                mpv.append(x)
        check(f"{label} reorder {tag}: no click in the mode reached a tile's mpv (T-384)", not mpv, mpv[:4])
        h168_quit(rig, kb, w, mouse, 4, f"{label} reorder {tag}")
    finally:
        w.stop()
        for h in helpers:
            h.stop()


def route_h168_buttons(rig, kb, ptr, env, steps, tag, label="H168"):
    """h168-buttons.sh: a video view tile and a picture view tile; `steps` of (tile, button) or "still" (the row
    hides), each with its outcome line (T-366)."""
    run = SCRATCH / "rig" / label.lower() / f"but-{tag[0]}"  # short: a socket path has 108 bytes
    if run.exists():
        rig.scratch_rmtree(run)
    (run / "media").mkdir(parents=True)
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=90",
                    "-f", "lavfi", "-i", "sine=frequency=440:duration=90", "-c:v", "libx264", "-preset", "ultrafast",
                    "-c:a", "aac", "-shortest", str(run / "media" / "tone.mkv")], stdin=subprocess.DEVNULL, check=True)
    for k, c in ((1, "0xc02020"), (2, "0x20c020"), (3, "0x2020c0")):
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"color=c={c}:size=800x450", "-frames:v", "1",
                        str(run / "media" / f"pic-{k}.png")], stdin=subprocess.DEVNULL, check=True)
    (run / "buttons.toml").write_text(MINIMAL + "[view]\nslideshow_secs = 1\n")
    w, helpers, up = h168_start(env, run, "buttons.toml",
                                [["media/tone.mkv"], ["media/pic-1.png", "media/pic-2.png", "media/pic-3.png"]])
    try:
        check(f"{label} buttons {tag}: the tiles window, a video tile and a picture tile up", up, h168_why(w, helpers))
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        own = Ipc(run / "t1.sock")
        wait_for(lambda: (own.get("time-pos") or -1) > 0.5, 20)
        own.s.close()
        mouse = Mouse(rig, ptr, w)
        for step in steps:
            n0 = len(w.out)
            if step == "still":
                # the script's step 7: the pointer over the right tile, then still; the row shows, then hides
                mouse.hover(len(mouse.rects()) - 1)
                shown = wait_for(lambda: mouse.row() is not None, 3)
                n0 = len(w.out)
                ok = shown and wait_for(lambda n0=n0: "blik: tile buttons hidden" in w.out[n0:], 4)
                check(f"{label} buttons {tag}: the row hides while the pointer stands still", bool(ok),
                      [x for x in w.out[max(0, n0 - 200):] if x.startswith("blik: tile")][-8:])
                continue
            k, name = step
            ok = mouse.row_click(k, name)
            line = {"maximize": r"blik: tile fill (on|off)$", "close": r"blik: tile \d+ closed$"}.get(
                name, rf"blik: tile \d+ button {name}$")
            got = ok and wait_for(lambda n0=n0, line=line: any(re.match(line, x) for x in w.out[n0:]), 3)
            check(f"{label} buttons {tag}: tile {k + 1}'s {name} -> {line}", bool(got),
                  (ok, mouse.row(), mouse.rects(), [x for x in w.out[n0:] if x.startswith("blik: tile")][-6:]))
        h168_quit(rig, kb, w, mouse, len(mouse.rects()) or 1, f"{label} buttons {tag}")
    finally:
        w.stop()
        for h in helpers:
            h.stop()


def route_h174_events(rig, kb, env, keys, tag):
    """h174-events.sh: `blik --verbose --config events.toml pics` from its run folder on six ffmpeg testsrc2
    PNGs, each key in `keys`, q; then that start's lines in the event log (T-399, D-380) and the digest
    (T-400) on that log. The log is the rig's private state folder's (env's XDG_STATE_HOME), never the
    owner's."""
    run = SCRATCH / "rig" / "h174" / tag
    if run.exists():
        rig.scratch_rmtree(run)
    (run / "pics").mkdir(parents=True)
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=1920x1080:rate=1", "-frames:v", "6",
                    str(run / "pics" / "pic-%d.png")], check=True, stdin=subprocess.DEVNULL)
    (run / "events.toml").write_text(MINIMAL + "[log]\nevents = true\n")
    state = Path(env["BLIK_STATE_HOME"]) if env.get("BLIK_STATE_HOME") else Path(env["XDG_STATE_HOME"]) / "blik"
    r = Script(rig, kb, env, run, "--config", "events.toml", "pics")
    pid = r.b.proc.pid
    try:
        for k, key in enumerate(keys, 2):
            shown = r.said(key, rf"^blik: showing .*pic-{k}\.png \({k}/6\)", 10)
            check(f"H174 events {tag} {key}: pic-{k}.png shown", bool(shown), r.b.out[-3:])
    finally:
        check(f"H174 events {tag}: q quits", bool(r.quit()), r.b.err[-3:])
    log = state / "events.log"
    text = log.read_text() if log.exists() else ""
    mine = [ln for ln in text.splitlines() if re.match(rf"^\d{{4}}-\d\d-\d\dT[\d:]{{8}} pid={pid} ", ln)]
    for event, what in (("start", "the start is logged"), ("shown", "the pictures shown are logged"),
                        ("quit", "the quit is logged")):
        n = sum(1 for ln in mine if ln.split(" ")[2] == event)
        check(f"H174 events {tag}: {what} ({n})", n >= 1, mine[-3:])
    check(f"H174 events {tag}: the log holds no path ({text.count('/')} slashes)", "/" not in text, None)
    d = subprocess.run([sys.executable, "-I", str(ROOT / "scripts" / "events-digest.py")], env=env,
                       capture_output=True, text=True, timeout=30)
    check(f"H174 events {tag}: the digest prints (rc {d.returncode}, {len(d.stdout.splitlines())} lines)",
          d.returncode == 0 and bool(d.stdout.strip()), d.stderr[-300:])


def socat_lines(path, lines, secs=1.0):
    """`printf LINES | socat -t 1 - UNIX-CONNECT:path`, as h176-hdr.sh sends them: one connection, every line,
    then the replies until `secs` pass with nothing more (socat's -t)."""
    import socket  # noqa: PLC0415
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.connect(str(path))
    s.sendall("".join(f"{ln}\n" for ln in lines).encode())
    s.shutdown(socket.SHUT_WR)
    s.settimeout(secs)
    got = b""
    try:
        while chunk := s.recv(65536):
            got += chunk
    except TimeoutError:
        pass
    s.close()
    return [ln for ln in got.decode(errors="replace").splitlines() if ln]


def route_h176_hdr(rig, kb, env, read, tag, h="h176"):
    """h176-hdr.sh's blik start (h177-hdr.sh's on 0.6.133 is the same, `h`): `blik --verbose --config hdr.toml --input-ipc-server=b.sock hlg.mkv` from its
    run folder, hlg.mkv a link to the CC0 HLG clip; the script's route reads tone-mapping over the socket (hable,
    D-384), then sends the script's pause and seek to 10 s and reads them back, then q; the minimal route q at
    once. The mpv half of the script is the owner's own mpv, not replayed."""
    H = h.upper()
    src = next((c for c in (ROOT / "bench/scratch/hdr-look/sets/public-videos-1/v4k-crewe-train-hevc10.mkv",
                            ROOT / "bench/images/public-videos-1/v4k-crewe-train-hevc10.mkv") if c.is_file()), None)
    if src is None:
        check(f"{H} hdr {tag}: the CC0 HLG clip is staged", False, "run bench/hdr-look.py --only hlg-crewe-train")
        return
    run = SCRATCH / "rig" / h / tag
    if run.exists():
        rig.scratch_rmtree(run)
    run.mkdir(parents=True)
    (run / "hlg.mkv").symlink_to(src)
    (run / "hdr.toml").write_text(MINIMAL)
    # the script's shell `cd`s first, which sets PWD: libmpv resolves a relative file against $PWD before the
    # real cwd (mpv misc/path_utils.c mp_getcwd), so the replay's start carries it too (T-407)
    r = Script(rig, kb, {**env, "PWD": str(run)}, run, "--config", "hdr.toml", "--input-ipc-server=b.sock", "hlg.mkv",
               ready="blik: video load ")
    try:
        if read:
            ipc = Ipc(run / "b.sock")
            wait_for(lambda: ipc.get("tone-mapping"), 10)  # the video core is up
            # the curve as the script reads it: one-shot socat, its grep on the reply (T-408: blik had
            # dropped this reply, and the replay read the curve over its own open connection instead)
            shot = socat_lines(run / "b.sock", ['{"command":["get_property","tone-mapping"]}'])
            m = next((re.search(r'"data":"([^"]*)"', x) for x in shot if re.search(r'"data":"([^"]*)"', x)), None)
            curve = m.group(1) if m else None
            # the script's two lines as its socat sends them: one connection, both lines, replies read for 1 s
            replies = socat_lines(run / "b.sock", ['{"command":["set_property","pause",true]}',
                                                   '{"command":["seek",10,"absolute+exact"]}'])
            seen = [None]

            def near():
                seen[0] = ipc.get("time-pos")
                return seen[0] is not None and abs(seen[0] - 10) < 0.5
            at = wait_for(near, 10)
            paused = ipc.get("pause")
            ipc.s.close()
            check(f"{H} hdr {tag} 1. : the video core tone-maps with hable, read as the script's socat reads it",
                  curve == "hable", shot)
            check(f"{H} hdr {tag} 1. : paused near 10 s", paused is True and bool(at),
                  (paused, seen[0], replies, [x for x in r.b.out + r.b.err if "video" in x or "libmpv" in x][-5:]))
    finally:
        check(f"{H} hdr {tag} 1. q: quits", bool(r.quit()), r.b.err[-3:])


H181_ALERT = "blik: alert screenshot: HDR is not tone-mapped (mpv's software path)"


def route_h181_shot(rig, kb, env, keys, tag):
    """h181-hdr-shot.sh: `blik --verbose --config shot.toml hlg.mkv sdr.mkv` from its run folder, the two
    links to the CC0 HLG clip and the CC0 bt.709 clip of the same codec and size; each key in `keys` (s a
    screenshot, shift+period the next file) once the file shows, then q. A screenshot on hlg.mkv puts the
    plate's alert and `, not tone-mapped` in its verbose line, on sdr.mkv neither (T-409, D-387); each s
    writes one file in the run folder (mpv's screenshot folder is the cwd)."""
    imgs = ROOT / "bench" / "images" / "public-videos-1"
    hlg, sdr = imgs / "v4k-crewe-train-hevc10.mkv", imgs / "v4k-drachenberg-morning-hevc10.mkv"
    if not (hlg.is_file() and sdr.is_file()):
        check(f"H181 shot {tag}: the CC0 clips are there", False, "python -I bench/make-sets.py")
        return
    run = SCRATCH / "rig" / "h181" / tag
    if run.exists():
        rig.scratch_rmtree(run)
    run.mkdir(parents=True)
    (run / "hlg.mkv").symlink_to(hlg)
    (run / "sdr.mkv").symlink_to(sdr)
    (run / "shot.toml").write_text(MINIMAL)
    # the script's shell cds first, which sets PWD (T-407): the replay's start carries it too
    r = Script(rig, kb, {**env, "PWD": str(run)}, run, "--config", "shot.toml", "hlg.mkv", "sdr.mkv",
               ready="blik: shown index=0 kind=video")
    on = "hlg"
    try:
        for k, key in enumerate(keys, 1):
            if key == "shift+period":
                got = r.said(key, r"^blik: shown index=1 kind=video", 20)
                check(f"H181 shot {tag} {k}. >: sdr.mkv shows", bool(got), r.b.out[-3:])
                on = "sdr"
                continue
            n0 = len(r.b.out)
            line = r.said(key, r"^blik: video screenshot, ", 20)
            alert = H181_ALERT in r.b.out[n0:]
            hdr = on == "hlg"
            check(f"H181 shot {tag} {k}. s on {on}.mkv: the plate says "
                  f"{'HDR is not tone-mapped' if hdr else 'nothing of it'}",
                  bool(line) and alert == hdr and line.endswith(", not tone-mapped") == hdr, (line, alert))
    finally:
        check(f"H181 shot {tag} q: quits", bool(r.quit()), r.b.err[-3:])
    shots = sorted(p.name for p in run.iterdir() if p.name.startswith("mpv-shot"))
    check(f"H181 shot {tag}: one file per s in the run folder ({len(shots)})", len(shots) == keys.count("s"), shots)


# T-467: a RAF whose JPEG offset (the u32 at byte 84) lies past its 88 bytes
H182_RAF = b"FUJIFILMCCD-RAW" + bytes(84 - 15) + b"\xff\xff\xff\xff"


def route_h182_raw(rig, kb, env, tag):
    """h182-raw-crash.sh: `blik --verbose --config plain.toml a.jpg b.raf c.jpg` from its run folder, two CC0
    pictures around the 88-byte RAF of T-467. Up to 0.6.137 the RAF's preview walk panicked in the
    picture-loading thread (it prefetches b.raf while a.jpg shows), so b.raf never said why and c.jpg never
    showed; from 0.6.138 b.raf's line says it cannot be opened, and c.jpg shows (T-467, T-468)."""
    riffle = ROOT / "bench" / "images" / "public-riffle"
    if not (riffle / "riffle-000.jpg").is_file():
        check(f"H182 raw {tag}: the CC0 pictures are there", False, "python -I bench/make-sets.py")
        return
    run = SCRATCH / "rig" / "h182" / tag
    if run.exists():
        rig.scratch_rmtree(run)
    run.mkdir(parents=True)
    (run / "a.jpg").symlink_to(riffle / "riffle-000.jpg")
    (run / "c.jpg").symlink_to(riffle / "riffle-001.jpg")
    (run / "b.raf").write_bytes(H182_RAF)
    (run / "plain.toml").write_text(MINIMAL)
    r = Script(rig, kb, {**env, "PWD": str(run)}, run, "--config", "plain.toml", "a.jpg", "b.raf", "c.jpg",
               ready="blik: shown index=0 kind=picture")
    try:
        ok = r.said("Right", r"^blik: alert cannot open: b\.raf - decode error: a RAW file without an embedded JPEG preview", 20)
        check(f"H182 raw {tag} 1. Right: b.raf says it cannot be opened", bool(ok), (r.b.out[-3:], r.b.err[-3:]))
        ok = r.said("Right", r"^blik: shown index=2 kind=picture", 20)
        check(f"H182 raw {tag} 2. Right: c.jpg shows", bool(ok), (r.b.out[-3:], r.b.err[-3:]))
    finally:
        check(f"H182 raw {tag} q: quits", bool(r.quit()), r.b.err[-3:])


# h184-tile-strip.sh's controller, written into its run folder as ctl.py: rate up answers at once, the new
# playlist (`slow=5`) after 3 s, as the media library organizer's would (T-481, D-404); the script's text
H184_CTL = """import json
import socket
import sys
import threading

s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(10)
s.connect(sys.argv[1])
f = s.makefile("rb")
lock = threading.Lock()


def send(words, rid=0):
    with lock:
        s.sendall(json.dumps({"command": words, "request_id": rid}).encode() + b"\\n")


ok = 0
for k, words in enumerate((["blik", "button_add", "rate", "tile", "U+E48E", "Rate up", "h184 rate"],
                           ["blik", "button_add", "list", "tile", "U+E6AA", "New playlist", "h184 list",
                            "slow=5"]), 1):
    send(words, k)
    while True:
        msg = json.loads(f.readline())
        if msg.get("request_id") == k:
            break
    ok += msg.get("error") == "success"
print(f"blik: h184 added {ok} of 2", flush=True)
s.settimeout(None)


def answer(button, text):
    send(["blik", "button_done", button, text])
    print(f"blik: h184 answered {button}", flush=True)


for raw in f:
    msg = json.loads(raw)
    if msg.get("event") != "client-message":
        continue
    if msg.get("args") == ["h184", "rate"]:
        answer("rate", "rating 4")
    elif msg.get("args") == ["h184", "list"]:
        # the organizer's new playlist takes seconds
        threading.Timer(3.0, answer, ("list", "214 videos")).start()
"""
H184_STEP = {"pause": r"^blik: tile \d+ button pause$", "band": r"^blik: tile \d+ seek ",
             "slider": r"^blik: tile \d+ volume ", "info": r"^blik: tile \d+ lit info",
             "rate": r"^blik: tile \d+ plate rate rating 4$", "list": r"^blik: tile \d+ plate list 214 videos$",
             "narrow": r"^blik: tile \d+ more open$"}
STRIP_LINE = re.compile(r"blik: tile (\d+) strip (.*)$")
SLIDER_LINE = re.compile(r"blik: tile (\d+) slider at ([\d.,]+)$")


def h184_strip(w, r):
    """The last strip line of the tile whose rect is `r`: {name: (x, y, w, h)}, or None after a hide."""
    for x in reversed(w.out):
        if x == "blik: tile strip hidden":
            return None
        m = STRIP_LINE.match(x)
        if m:
            got = {}
            for part in m.group(2).split("; "):
                name, at = part.split(" at ")
                got[name] = tuple(int(float(v)) for v in at.split(","))
            band = got.get("band")
            return got if band and r[0] <= band[0] < r[0] + r[2] else None
    return None


def route_h184(rig, kb, ptr, env, order, tag):
    """h184-tile-strip.sh: two plain tiles with tones, `python -I ctl.py t1.sock` (rate up and
    a slow new playlist on the left tile), the window floated to 1400 x 800. `order` names the script's steps
    (pause held half a second, band, slider dragged, info, rate, list), then "narrow": the window at 900 x 500,
    the strip without back and forward, the row's more opened. Each step's check is the script's line."""
    run = SCRATCH / "rig" / "h184" / tag[0]  # short: a socket path has 108 bytes
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "tone", 2)
    (run / "ts.toml").write_text('[ui]\nchrome = "minimal"\n')
    (run / "ctl.py").write_text(H184_CTL)
    drv = rig.driver_env()
    w = Blik(env, "--config", "ts.toml", "--tiles", "--input-ipc-server=w.sock", cwd=run)
    helpers, ctl = [], None
    try:
        up = wait_for(lambda: (run / "w.sock").is_socket(), 15)
        for k in (1, 2):
            helpers.append(Blik(env, "--tile-into=w.sock", "--config", "ts.toml", f"--input-ipc-server=t{k}.sock",
                                f"clips/tone-{k}.mkv", cwd=run))
            up = up and wait_for(lambda k=k: (run / f"t{k}.sock").is_socket(), 20)
        up = up and wait_for(lambda: len(tile_rects(w)) == 2, 20)
        check(f"H184 {tag}: the tiles window and two tiles up", bool(up), h168_why(w, helpers))
        if not up:
            return
        with (run / "ctl.out").open("w") as out:
            ctl = subprocess.Popen(["python", "-I", "ctl.py", "t1.sock"], cwd=run, stdout=out,
                                   stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        added = wait_for(lambda: "blik: h184 added" in (run / "ctl.out").read_text(), 10)
        check(f"H184 {tag}: ctl.py added its two buttons", bool(added)
              and "blik: h184 added 2 of 2" in (run / "ctl.out").read_text(), (run / "ctl.out").read_text())
        check(f"H184 {tag}: the window floated to 1400 x 800", h171_float(rig, w, (1400, 800)),
              sway_rect(drv, w.proc.pid))
        wait_for(lambda: cht.blik_focused(drv), 10)
        wait_for(lambda: len(tile_rects(w)) == 2 and max(r[0] + r[2] for r in tile_rects(w)) <= 1400, 5)
        mouse = Mouse(rig, ptr, w)
        for step in order:
            r = tile_rects(w)[0]
            if step == "narrow":
                check(f"H184 {tag}: the window shrunk to 900 x 500", h171_float(rig, w, (900, 500)),
                      sway_rect(drv, w.proc.pid))
                wait_for(lambda: len(tile_rects(w)) == 2 and max(x[0] + x[2] for x in tile_rects(w)) <= 900, 5)
                r = tile_rects(w)[0]
            n0 = len(w.out)
            mouse.hover(0)
            strip = wait_for(lambda r=r: h184_strip(w, r), 3)
            if not strip:
                check(f"H184 {tag} {step}: the left tile's strip shows", False, w.out[-4:])
                continue
            if step == "narrow":
                check(f"H184 {tag} narrow: the strip has no back and forward",
                      "back" not in strip and "forward" not in strip and {"prev", "pause", "next"} <= set(strip),
                      sorted(strip))
                mouse.row_click(0, "more")
            elif step == "pause":
                bx, by, bw, bh = strip["pause"]
                mouse.move(bx + bw / 2, by + bh / 2)
                if not cht.blik_focused(drv):
                    raise RuntimeError("H184: blik is not focused - click not sent")
                ptr.click("left", hold=0.5)  # the script's slow click, the button down half a second
            elif step == "band":
                bx, by, bw, bh = strip["band"]
                mouse.click(bx + bw * 0.6, by + bh / 2)
            elif step == "slider":
                sx, sy, sw, sh = strip["sound"]
                mouse.move(sx + sw / 2, sy + sh / 2)
                col = wait_for(lambda: next((m.group(2) for m in map(SLIDER_LINE.match, reversed(w.out)) if m), None), 3)
                if not col:
                    check(f"H184 {tag} slider: the slider rose over the sound", False, w.out[-4:])
                    continue
                cx, cy, cw, ch = (float(v) for v in col.split(","))
                ox, oy = mouse.origin()
                mouse.move(cx + cw / 2, cy + ch / 2)
                if not cht.blik_focused(drv):
                    raise RuntimeError("H184: blik is not focused - drag not sent")
                with ptr.held("left"):  # the script's drag, up then down
                    for y in (cy + ch * 0.3, cy + ch * 0.7):
                        f0 = len(w.out)
                        ptr.move_to(int(ox + cx + cw / 2), int(oy + y))
                        suite_waits.frames_after(w, f0, 1, 1.0)
            else:
                mouse.row_click(0, {"info": "info", "rate": "ctl:rate", "list": "ctl:list"}[step])
            wait = 5 if step == "list" else 3  # the controller answers the list after 3 s
            got = wait_for(lambda n0=n0, step=step: any(re.match(H184_STEP[step], x) for x in w.out[n0:]), wait)
            check(f"H184 {tag} {step}: {H184_STEP[step]}", bool(got),
                  [x for x in w.out[n0:] if x.startswith("blik: tile") and " at " not in x][-6:])
            if step == "list":
                rang = [x for x in w.out[n0:] if re.match(r"blik: tile \d+ ring list (start|done)$", x)]
                check(f"H184 {tag} list: the ring started and ended at the answer", len(rang) == 2, rang)
    finally:
        if ctl:
            ctl.kill()
            ctl.wait(5)
        for h in helpers:
            h.stop()
        w.stop()


def route_h185(rig, ptr, env, order, tag):
    """h185-tile-sound.sh: two plain tiles with tones under the defaults (no `tile_sound`,
    `tile_focus`), the window floated to 1400 x 800. `order` names the script's steps on the left tile 1:
    "hover" (its strip shows), "speaker" (a click on its sound button: mute or unmute by its own mute so far),
    "right" (the pointer to tile 2, which takes the sound), "left" (back to tile 1, its own mute kept), "band"
    (a click at 60 % of its band seeks). After each, the script's line and both helpers' `mute` as a model of
    the defaults says: the tile under the pointer has the sound unless its own mute is on (T-488, D-406)."""
    run = SCRATCH / "rig" / "h185" / tag[0]  # short: a socket path has 108 bytes
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "tone", 2)
    (run / "ts.toml").write_text('[ui]\nchrome = "minimal"\n')
    w = Blik(env, "--config", "ts.toml", "--tiles", "--input-ipc-server=w.sock", cwd=run)
    helpers = []
    try:
        up = wait_for(lambda: (run / "w.sock").is_socket(), 15)
        for k in (1, 2):
            helpers.append(Blik(env, "--tile-into=w.sock", "--config", "ts.toml", f"--input-ipc-server=t{k}.sock",
                                f"clips/tone-{k}.mkv", cwd=run))
            up = up and wait_for(lambda k=k: (run / f"t{k}.sock").is_socket(), 20)
        up = up and wait_for(lambda: len(tile_rects(w)) == 2, 20)
        check(f"H185 {tag}: the tiles window and two tiles up", bool(up), h168_why(w, helpers))
        if not up:
            return
        own = [Ipc(run / f"t{k}.sock") for k in (1, 2)]
        drv = rig.driver_env()
        check(f"H185 {tag}: the window floated to 1400 x 800", h171_float(rig, w, (1400, 800)),
              sway_rect(drv, w.proc.pid))
        wait_for(lambda: cht.blik_focused(drv), 10)
        wait_for(lambda: len(tile_rects(w)) == 2 and max(r[0] + r[2] for r in tile_rects(w)) <= 1400, 5)
        mouse = Mouse(rig, ptr, w)
        own1, focus = False, 1  # tile 1's own mute; the tile with the sound
        for step in order:
            r = tile_rects(w)[0]
            n0 = len(w.out)
            if step == "right":
                mouse.hover(1)
                focus, want = 2, r"^blik: tile 2 sound$"
            elif step == "left":
                mouse.hover(0)
                focus, want = 1, r"^blik: tile 1 sound$"
            else:
                mouse.hover(0)
                focus = 1
                strip = wait_for(lambda r=r: h184_strip(w, r), 3)
                if not strip:
                    check(f"H185 {tag} {step}: the left tile's strip shows under the defaults", False, w.out[-4:])
                    continue
                if step == "hover":
                    want = r"^blik: tile 1 strip prev at "
                elif step == "speaker":
                    sx, sy, sw, sh = strip["sound"]
                    mouse.click(sx + sw / 2, sy + sh / 2)
                    want = rf"^blik: tile 1 sound button {'unmute' if own1 else 'mute'}$"
                    own1 = not own1
                else:  # band
                    bx, by, bw, bh = strip["band"]
                    mouse.click(bx + bw * 0.6, by + bh / 2)
                    want = r"^blik: tile 1 seek "
            mutes = (own1 if focus == 1 else True, focus != 2)
            got = wait_for(lambda n0=n0, want=want: any(re.match(want, x) for x in w.out[n0:]), 3)
            heard = wait_for(lambda m=mutes: (own[0].get("mute"), own[1].get("mute")) == m, 2.4)
            check(f"H185 {tag} {step}: {want}, the tiles' mutes {mutes}", bool(got) and bool(heard),
                  ((own[0].get("mute"), own[1].get("mute")),
                   [x for x in w.out[n0:] if x.startswith("blik: tile") and " at " not in x][-6:]))
    finally:
        for h in helpers:
            h.stop()
        w.stop()


def route_h192(rig, kb, ptr, env, order, tag):
    """h192-volume-bar.sh: two tiles with tones under the defaults, the window floated to 1400 x 700 (at 800 the tiles
    stack once their bar hides, T-525), the pointer at rest on the left picture. `order`: "wheel" (three notches down)
    and "key" (9 twice), each with the strip away: the slider at the speaker rises and goes again (T-524)."""
    run = SCRATCH / "rig" / "h192" / tag[0]  # short: a socket path has 108 bytes
    if run.exists():
        rig.scratch_rmtree(run)
    h168_clips(run, "tone", 2)
    (run / "vb.toml").write_text('[ui]\nchrome = "minimal"\n')
    w = Blik(env, "--config", "vb.toml", "--tiles", "--input-ipc-server=w.sock", cwd=run)
    helpers = []
    try:
        wait_for(lambda: (run / "w.sock").is_socket(), 15)
        for k in (1, 2):
            helpers.append(Blik(env, "--tile-into=w.sock", "--config", "vb.toml", f"--input-ipc-server=t{k}.sock",
                                f"clips/tone-{k}.mkv", cwd=run))
            wait_for(lambda k=k: (run / f"t{k}.sock").is_socket(), 20)
        up = wait_for(lambda: len(tile_rects(w)) == 2, 20)
        check(f"H192 {tag}: the tiles window and two tiles up", bool(up), h168_why(w, helpers))
        if not up:
            return
        own = Ipc(run / "t1.sock")
        check(f"H192 {tag}: the window floated to 1400 x 700", h171_float(rig, w, (1400, 700)),
              sway_rect(rig.driver_env(), w.proc.pid))
        wait_for(lambda: cht.blik_focused(rig.driver_env()) and max(r[0] + r[2] for r in tile_rects(w)) <= 1400, 10)
        Mouse(rig, ptr, w).hover(0)
        for step in order:
            away = wait_for(lambda: next((x for x in reversed(w.out) if re.match(r"blik: tile (1 )?strip ", x)), "")
                            == "blik: tile strip hidden", 5)
            n0, was = len(w.out), own.get("volume")
            for turn in [lambda: ptr.scroll(1)] * 3 if step == "wheel" else [lambda: kb.tap("9")] * 2:
                turn()
            rose = wait_for(lambda n0=n0: any(x.startswith("blik: tile 1 slider at ") for x in w.out[n0:]), 2)
            lower = wait_for(lambda was=was: own.get("volume") < was, 2)
            gone = wait_for(lambda: next((x for x in reversed(w.out) if re.match(r"blik: tile (1 )?strip ", x)), "")
                            == "blik: tile strip hidden", 5)
            check(f"H192 {tag} {step}: the strip was away, the bar rose at the speaker, the volume fell, both went again",
                  bool(away and rose and lower and gone), (away, bool(rose), was, own.get("volume"), gone, w.out[-4:]))
        script_counts(f"H192 {tag}", "h192-volume-bar.sh", {"step": w.out})
    finally:
        for b in [*helpers, w]:
            b.stop()


def route_h195(rig, kb, ptr, env, order, tag):
    """h195-bar-and-zoom.sh: six bare tiles of four shapes in a window of 1600 x 900, then a comic of eight pages.
    `order` names the script's steps: "over" (the mouse over the videos, no bar), "edge" (the bar comes and goes),
    "zoom" (alt+PageUp three times and back), "mosaic" (alt+l three times), "top" (the palette's `tiles bar top`)."""
    run = SCRATCH / "rig" / "h195" / tag[0]  # short: a socket path has 108 bytes
    if run.exists():
        rig.scratch_rmtree(run)
    (run / "clips").mkdir(parents=True)
    (run / "pages").mkdir()
    for k, size in enumerate(("640x360", "360x640", "480x480", "640x360", "360x640", "640x272"), 1):
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"testsrc2=size={size}:rate=30:duration=120", "-c:v",
                        "libx264", "-preset", "ultrafast", str(run / "clips" / f"clip-{k}.mkv")],
                       stdin=subprocess.DEVNULL, check=True)
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=size=800x1240:rate=1:duration=8",
                    str(run / "pages" / "p%d.png")], stdin=subprocess.DEVNULL, check=True)
    with zipfile.ZipFile(run / "book.cbz", "w") as z:
        for k in range(1, 9):
            z.write(run / "pages" / f"p{k}.png", f"p{k}.png")
    (run / "bz.toml").write_text('[ui]\nchrome = "minimal"\n')
    w = Blik(env, "--config", "bz.toml", "--tiles", "--input-ipc-server=w.sock", cwd=run)
    helpers, comic = [], None

    def said(rx, n0, t=5):
        return bool(wait_for(lambda: any(re.match(rx, x) for x in w.out[n0:]), t))
    try:
        wait_for(lambda: (run / "w.sock").is_socket(), 15)
        floated = h171_float(rig, w, (1600, 900))
        for k in range(1, 7):
            helpers.append(Blik(env, "--tile-into=w.sock", "--config", "bz.toml", f"--input-ipc-server=t{k}.sock",
                                f"clips/clip-{k}.mkv", cwd=run))
            wait_for(lambda k=k: (run / f"t{k}.sock").is_socket(), 20)
        up = wait_for(lambda: len(tile_rects(w)) == 6, 20)
        check(f"H195 {tag}: the window floated to 1600 x 900, six tiles up", floated and bool(up), h168_why(w, helpers))
        if not up:
            return
        mouse = Mouse(rig, ptr, w)
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        away = said("blik: tiles bar away", 0, 8) or not said("blik: tiles bar shown", 0, 0.1)
        for step in order:
            n0 = len(w.out)
            if step == "over":
                for i in range(6):
                    mouse.hover(i)
                n1 = len([x for x in w.out[n0:] if x == "blik: tiles bar shown"])
                check(f"H195 {tag} over: the bar was away and stayed away over six tiles", away and n1 == 0, w.out[-4:])
            elif step == "edge":
                mouse.move(800, 896)
                came = said("blik: tiles bar shown", n0)
                mouse.move(800, 300)
                check(f"H195 {tag} edge: the bar came at the bottom edge and went", came and said("blik: tiles bar away", n0, 6),
                      w.out[-4:])
            elif step == "zoom":
                for k in (4, 3, 2):
                    kb.tap("alt+Page_Up")
                    said(f"blik: tiles zoom {k} of 6", n0)
                fewer = said("blik: tiles zoom 2 of 6", n0)
                n1 = len(w.out)
                for k in (3, 4, 6):
                    kb.tap("alt+Page_Down")
                    said(f"blik: tiles zoom {k} of 6", n1)
                check(f"H195 {tag} zoom: down to two and back to six", fewer and said("blik: tiles zoom 6 of 6", n1), w.out[-4:])
            elif step == "mosaic":
                for name in ("centre", "best", "mosaic"):
                    kb.tap("alt+l")
                    said(f"blik: tiles 6 {name} ", n0)
                check(f"H195 {tag} mosaic: three times alt+l", said("blik: tiles 6 mosaic ", n0), w.out[-4:])
            elif step == "top":
                kb.tap("shift+semicolon")
                said("blik: palette opens in ", n0)
                for ch in "tiles bar top":
                    kb.tap("space" if ch == " " else ch)
                kb.tap("Return")
                moved = said("blik: tile toolbar: at the top", n0)
                n1 = len(w.out)
                mouse.move(800, 4)
                check(f"H195 {tag} top: the palette's line moves the bar, the top edge has it",
                      moved and (said("blik: tiles bar shown", n1, 2) or "blik: tiles bar shown" in w.out[n0:]), w.out[-6:])
        for h in helpers:
            h.stop()
        w.stop()
        comic = Blik(env, "--config", "bz.toml", "book.cbz", cwd=run)
        drawn = wait_for(lambda: any(x.startswith("blik: shown ") for x in comic.out), 15)
        wait_for(lambda: cht.blik_focused(rig.driver_env()), 10)
        kb.tap("s")
        x, y, ww, wh = sway_rect(rig.driver_env(), comic.proc.pid)
        ptr.move_to(x + ww // 2, y + wh // 3)

        def lines():
            scr = Screen(rig.driver_env())
            scr.grab()
            row = lambda up: [scr.img.getpixel((x + c, y + wh - up)) for c in range(0, ww, 8)]  # noqa: E731
            amber = sum(1 for q in row(5) if q[0] > 200 and 120 < q[1] < 210 and q[2] < 80)
            white = sum(1 for q in row(1) if min(q[:3]) > 225)
            return amber > 0 and white > 0 and (amber, white)
        both = wait_for(lines, 8)
        check(f"H195 {tag} comic: s, then an amber line and a white one at the bottom", bool(drawn and both), (drawn, both, comic.out[-4:]))
        kb.tap("q")
        check(f"H195 {tag} comic: q quits", wait_for(lambda: comic.proc.poll() is not None, 5), comic.out[-3:])
        script_counts(f"H195 {tag}", "h195-bar-and-zoom.sh", {"tiles": w.out})
    finally:
        for b in [*helpers, w, *([comic] if comic else [])]:
            b.stop()


def route_h186(rig, kb, ptr, env, order, tag):
    """h186-look.sh: ten public pictures in the grey theme from the grid, `order` naming the script's steps:
    "hover" (the pointer over the first cells), "open" (Enter: a picture alone), "steps" (+ four times), "hold"
    (+ held to its end), "fit" (f), "help" (?, then Esc), "dark" (the palette's `theme dark`), "quit" (q).
    The script's own counts are read at the end, over the whole output, as the script reads them."""
    run = SCRATCH / "rig" / "h186" / tag[0]
    if run.exists():
        rig.scratch_rmtree(run)
    (run / "pics").mkdir(parents=True)
    for p in sorted(CAM.glob("*.jpg")):
        shutil.copy(p, run / "pics" / p.name)
    (run / "look.toml").write_text('[ui]\nchrome = "full"\ntheme = "grey"\n')
    b = Blik(env, "--config", "look.toml", "--grid", "pics", cwd=run)
    drv = rig.driver_env()

    def key(k, **kw):
        if not cht.blik_focused(drv):
            raise RuntimeError(f"H186: blik is not focused - {k} not sent")
        kb.tap(k, **kw)

    def halves(since=0):
        return [int(m.group(3)) for x in b.out[since:] if (m := DRAWN.match(x))]

    def said(n0, pattern, timeout=5):
        return wait_for(lambda: any(re.match(pattern, x) for x in b.out[n0:]), timeout)
    try:
        up = wait_for(lambda: any(SETTLED.match(x) for x in b.out), 20) and wait_for(lambda: cht.blik_focused(drv), 10)
        check(f"H186 {tag}: the grid of ten pictures settled", bool(up), b.out[-3:])
        if not up:
            return
        for step in order:
            suite_waits.drawing_stopped(b, 0.3, 5)
            n0 = len(b.out)
            if step == "hover":
                s = Screen(drv)
                cells = suite_waits.grid_places(b.out)
                for i in range(3):
                    f0 = len(b.out)
                    x, y, w, h = cells[i]
                    ptr.move_to(s.x + x + w // 2, s.y + y + h // 2)
                    suite_waits.frames_after(b, f0, 1, 1.0)
                ok, why = b.proc.poll() is None, b.out[-3:]
            elif step == "open":
                key("Return")
                ok, why = wait_for(lambda n0=n0: halves(n0), 10), b.out[-3:]
            elif step in ("steps", "hold"):
                was = halves()[-1]
                for _ in range(4 if step == "steps" else 1):
                    f0 = len(b.out)
                    key("shift+equal", hold=0.05 if step == "steps" else 1.6)
                    wait_for(lambda f0=f0: halves(f0), 5)
                suite_waits.drawing_stopped(b, 0.3, 5)
                got = halves(n0)
                # four presses are x1.5 each; the held key goes past the end and comes back to it
                ok = (abs(got[-1] / was - 1.5 ** 4) < 0.02) if step == "steps" else max(got) > got[-1] > was
                why = (was, got[-6:])
            elif step == "fit":
                key("f")
                ok, why = wait_for(lambda n0=n0: halves(n0), 5), b.out[-3:]
            elif step == "help":
                key("shift+slash")
                ok, why = said(n0, r"blik: help \d+ rows"), b.out[-3:]
                suite_waits.drawing_stopped(b, 0.3, 5)
                key("Escape")
                suite_waits.drawing_stopped(b, 0.3, 5)
                ok = ok and b.proc.poll() is None  # Esc closed the list, not blik
            elif step == "dark":
                key("shift+semicolon")
                said(n0, r"blik: palette opens")
                for c in "theme dark":
                    key("space" if c == " " else c)
                said(n0, r"blik: palette 'theme dark' ")
                key("Return")
                ok, why = said(n0, r"blik: theme dark "), [x for x in b.out[n0:] if "palette" in x][-4:]
            else:
                key("q")
                ok, why = wait_for(lambda: b.proc.poll() is not None, 5), b.out[-3:]
            check(f"H186 {tag} {step}", bool(ok), why)
        # the script's own CHECKs
        for what, rx, least in (("the grid showed", r"^blik: grid layout ", 1), ("the list of keys showed",
                                r"^blik: help [0-9]+ rows", 1), ("the dark theme came", r"^blik: theme dark ", 1)):
            n = sum(1 for x in b.out if re.match(rx, x))
            check(f"H186 {tag}: the script's count: {what} ({n})", n >= least)
        check(f"H186 {tag}: the script's count: different sizes ({len(set(halves()))})", len(set(halves())) >= 6)
    finally:
        b.stop()


def route_h187(rig, kb, ptr, env, order, tag):
    """h187-pictures.sh: two folders of public pictures in the grey theme, `order` naming the script's steps:
    "colon" (`:` and Esc five times, shift up before the key), "strip" (the pointer to the bottom), "band" (a
    drag to the band's end), "card" (Right on the last picture), "on" (Right again), "panel", "lens", "off"
    (shift+z), "quit" (q). The script's own counts are read at the end."""
    from bench_kit.vkbd import CODES  # noqa: PLC0415
    run = SCRATCH / "rig" / "h187" / tag[0]
    if run.exists():
        rig.scratch_rmtree(run)
    for name, few in (("1-first", None), ("2-second", 4)):
        (run / name).mkdir(parents=True)
        for p in sorted(CAM.glob("*.jpg"))[:few]:
            shutil.copy(p, run / name / p.name)
    (run / "look.toml").write_text('[ui]\nchrome = "minimal"\ntheme = "grey"\n')
    b = Blik(env, "--config", "look.toml", "1-first", cwd=run)
    drv = rig.driver_env()

    def key(k, **kw):
        if not cht.blik_focused(drv):
            raise RuntimeError(f"H187: blik is not focused - {k} not sent")
        kb.tap(k, **kw)

    def said(n0, pattern, timeout=5):
        return wait_for(lambda: next((m for x in b.out[n0:] if (m := re.match(pattern, x))), None), timeout)

    def to(x, y):
        s, f0 = Screen(drv), len(b.out)
        ptr.move_to(int(s.x + x), int(s.y + y))
        suite_waits.frames_after(b, f0, 1, 1.0)
        return s

    def band():
        return next(m for x in reversed(b.out) if (m := re.match(r"blik: picture strip at .*band at (\d+),(\d+),(\d+),(\d+)", x)))
    try:
        up = wait_for(lambda: any(DRAWN.match(x) for x in b.out), 20) and wait_for(lambda: cht.blik_focused(drv), 10)
        check(f"H187 {tag}: the first of ten pictures is drawn", bool(up), b.out[-3:])
        if not up:
            return
        for step in order:
            suite_waits.drawing_stopped(b, 0.35, 5)
            n0 = len(b.out)
            if step == "colon":
                for _ in range(5):
                    f0 = len(b.out)
                    with kb.held("shift"):
                        kb._key(CODES["semicolon"], True)
                    kb._key(CODES["semicolon"], False)
                    kb.roundtrip()
                    said(f0, r"blik: palette opens")
                    key("Escape")
                    suite_waits.frames_after(b, len(b.out), 1, 0.5)
                n = sum(x.startswith("blik: palette opens") for x in b.out[n0:])
                ok, why = n == 5 and b.proc.poll() is None, n
            elif step == "strip":
                s = Screen(drv)
                to(s.w / 2, s.h - 60)
                ok, why = said(n0, r"blik: picture strip at "), b.out[-3:]
            elif step == "band":
                x, y, w, h = (int(v) for v in band().groups())
                to(x + w * 0.05, y + h / 2)
                with ptr.held():
                    for share in (0.2, 0.4, 0.6, 0.8, 0.98):
                        to(x + w * share, y + h / 2)
                    ok = said(n0, r"blik: picture strip goes to 10 of 10")
                why = b.out[-3:]
            elif step == "card":
                if not any(x.startswith("blik: picture strip goes to 10 ") for x in b.out):
                    key("shift+g")
                    suite_waits.drawing_stopped(b, 0.35, 5)
                key("Right")
                ok, why = said(n0, r"blik: list end card at .*Press right again for 2-second, 4 pictures"), b.out[-3:]
            elif step == "on":
                key("Right")
                ok, why = said(n0, r"blik: load_dir .*2-second"), b.out[-3:]
            elif step in ("panel", "lens"):
                key("shift+z")
                s = Screen(drv)
                to(s.w * 0.45, s.h * 0.4)
                to(s.w * 0.5, s.h * 0.45)
                ok, why = said(n0, rf"blik: loupe {step} at .*#[0-9a-f]{{6}}"), b.out[-3:]
            elif step == "off":
                key("shift+z")
                ok, why = said(n0, r"blik: magnifying lens off"), b.out[-3:]
            else:
                key("q")
                ok, why = wait_for(lambda: b.proc.poll() is not None, 5), b.out[-3:]
            check(f"H187 {tag} {step}", bool(ok), why)
        script = (ROOT / "h187-pictures.sh").read_text()
        for rx, what, least in re.findall(r"""count "\$run/step.out" '([^']+)' "([^"]+)"(?: (\d+))?""", script):
            n = sum(1 for x in b.out if re.search(rx, x))
            if tag == "script" or n:
                check(f"H187 {tag}: the script's count: {what} ({n})", n >= int(least or 1))
    finally:
        b.stop()


def route_h189(rig, kb, ptr, env, order, tag):
    """h189-screens.sh: ten public pictures, `order` naming the script's steps: "info" (i twice), "menu" (ctrl +
    right click), "crop" (alt+c and a drag), "formats" (alt+x), "names" (F2), "open" (ctrl+o, Enter, Down twice),
    "compare" (d), each left with Esc, "quit" (q). Nothing in the folder may have changed at the end; the
    script's own counts are read then."""
    run = SCRATCH / "rig" / "h189" / tag[0]
    if run.exists():
        rig.scratch_rmtree(run)
    for name in ("pictures", "coast", "garden", "state/blik"):
        (run / name).mkdir(parents=True)
    for p in sorted(CAM.glob("*.jpg")):
        shutil.copy(p, run / "pictures" / p.name)
    (run / "look.toml").write_text('[ui]\nchrome = "minimal"\n')
    (run / "state/blik/recent.toml").write_text(f'dirs = ["{run / "coast"}", "{run / "garden"}"]\n')
    before = sorted((p.name, p.stat().st_size) for p in (run / "pictures").iterdir())
    b = Blik(dict(env, XDG_STATE_HOME=str(run / "state")), "--config", "look.toml", "pictures", cwd=run)
    drv = rig.driver_env()

    def key(k):
        if not cht.blik_focused(drv):
            raise RuntimeError(f"H189: blik is not focused - {k} not sent")
        kb.tap(k)

    def said(n0, pattern, timeout=5):
        return wait_for(lambda: next((m for x in b.out[n0:] if (m := re.match(pattern, x))), None), timeout)

    def still():
        suite_waits.drawing_stopped(b, 0.35, 5)
    try:
        up = wait_for(lambda: any(DRAWN.match(x) for x in b.out), 20) and wait_for(lambda: cht.blik_focused(drv), 10)
        check(f"H189 {tag}: the first of ten pictures is drawn", bool(up), b.out[-3:])
        if not up:
            return
        for step in order:
            still()
            n0 = len(b.out)
            s = Screen(drv)
            if step == "info":
                key("i")
                ok = said(n0, r"blik: picture info: ")
                still()
                key("i")
            elif step == "menu":
                ptr.move_to(int(s.x + s.w * 0.5), int(s.y + s.h * 0.4))
                suite_waits.frames_after(b, n0, 1, 1.0)
                with kb.held("ctrl"):
                    ptr.click("right")
                    ok = said(n0, r"blik: menu at ")
                key("Escape")
            elif step == "crop":
                key("alt+c")
                said(n0, r"blik: crop on")
                ptr.drag(int(s.x + s.w * 0.3), int(s.y + s.h * 0.3), int(s.x + s.w * 0.6), int(s.y + s.h * 0.6))
                ok = said(n0, r"blik: crop line: crop; \d+ x \d+; ")
                key("Escape")
            elif step == "formats":
                key("alt+x")
                ok = said(n0, r"blik: list Convert to: ")
                key("Escape")
            elif step == "names":
                key("F2")
                ok = said(n0, r"blik: rename line \S+ \| \[\d+_\d+_\]\S+ \| Enter renames 1 picture ")
                key("Escape")
            elif step == "open":
                key("ctrl+o")
                said(n0, r"blik: dialog path line ready")
                still()
                key("Return")
                still()
                key("Down")
                key("Down")
                ok = said(n0, r"blik: dialog preview \S+: picture at .*; \d+ x \d+, [\d.]+ MiB; 20") \
                    and any(x == "blik: dialog recent: coast, garden" for x in b.out[n0:])
                key("Escape")
            elif step == "compare":
                key("d")
                ok = said(n0, r"blik: compare strip at .*: active ")
                key("Escape")
            else:
                key("q")
                ok = wait_for(lambda: b.proc.poll() is not None, 5)
            check(f"H189 {tag} {step}", bool(ok), [x for x in b.out[n0:] if " frame " not in x][-4:])
        after = sorted((p.name, p.stat().st_size) for p in (run / "pictures").iterdir())
        check(f"H189 {tag}: no file changed, none added", after == before, after)
        script = (ROOT / "h189-screens.sh").read_text()
        for rx, what, least in re.findall(r"""count "\$run/step.out" '([^']+)' "([^"]+)"(?: (\d+))?""", script):
            n = sum(1 for x in b.out if re.search(rx, x))
            check(f"H189 {tag}: the script's count: {what} ({n})", n >= int(least or 1))
    finally:
        b.stop()


def route_h189_first(rig, kb, picks, tag):
    """h189-first.sh: a blik that never ran, `picks` tried with their digits, Enter keeps the last one, q quits.
    The config is written into the run's own folder and nowhere else."""
    run = SCRATCH / "rig" / "h189-first" / tag[0]
    if run.exists():
        rig.scratch_rmtree(run)
    for name in ("config", "state", "pictures"):
        (run / name).mkdir(parents=True)
    for p in sorted(CAM.glob("*.jpg")):
        shutil.copy(p, run / "pictures" / p.name)
    env = dict(rig.env_for("blik-h189-first", fresh=True), BLIK_CONFIG_HOME=str(run / "config"), XDG_STATE_HOME=str(run / "state"))
    b = Blik(env, "pictures", cwd=run)
    drv = rig.driver_env()
    names = {"1": "minimal", "2": "menus", "3": "toolbar", "4": "full"}
    try:
        up = wait_for(lambda: "blik: first-run: asking the chrome mode" in b.out, 20) and wait_for(lambda: cht.blik_focused(drv), 10)
        check(f"H189 first {tag}: the question is up", bool(up), b.out[-3:])
        if not up:
            return
        for k in (*picks, "Return", "q"):
            suite_waits.drawing_stopped(b, 0.35, 5)
            if not cht.blik_focused(drv):
                raise RuntimeError(f"H189 first: blik is not focused - {k} not sent")
            n0 = len(b.out)
            kb.tap(k)
            want = f"blik: first-run: showing {names[k]}" if k in names else f"blik: first-run: chrome {names[picks[-1]]} written"
            ok = wait_for(lambda: b.proc.poll() is not None, 5) if k == "q" else wait_for(lambda: want in b.out[n0:], 5)
            check(f"H189 first {tag} {k}", bool(ok), b.out[-3:])
        check(f"H189 first {tag}: the config is in the run's folder", (run / "config" / "config.toml").is_file())
    finally:
        b.stop()


def route_h188(rig, ptr, env, order, tag):
    """h188-single.sh: a video alone in the window, blik's strip left, uosc right, the script's own configs and
    window places; `order` names its steps: "band" (the pointer along the time), "wheel" (over the speaker),
    "files" (the list, its second line), "sound" (the music note, the line under the amber one), "right" (along
    uosc's timeline, then a click halfway). The script's own counts are read at the end."""
    run = SCRATCH / "rig" / "h188" / tag[0]
    if run.exists():
        rig.scratch_rmtree(run)
    for d in ("videos", "mpv-L", "mpv-R"):
        (run / d).mkdir(parents=True)
    vids = ROOT / "bench" / "images" / "public-videos-2"
    names = {"1-chapters.mkv": "chapters", "2-two-sounds.mkv": "2audio", "3-subtitles.mkv": "srt"}
    for name, clip in names.items():
        (run / "videos" / name).symlink_to(vids / f"vhd-gull-rain-{clip}.mkv")
    plug = Path.home() / ".local" / "share" / "mpvtender" / "plugins"
    (run / "mpv-L" / "mpv.conf").write_text("[h188]\nloop-file=inf\nvolume=40\n")
    (run / "mpv-R" / "mpv.conf").write_text(
        f"[h188]\nloop-file=inf\nmute=yes\nosc=no\nscripts-append={plug / 'uosc' / 'src' / 'uosc'}\n"
        f"scripts-append={plug / 'thumbfast' / 'thumbfast.lua'}\n")
    drv = rig.driver_env()
    wins = {}
    out = json.loads(subprocess.run(["swaymsg", "-t", "get_outputs"], env=drv, capture_output=True, text=True,
                                    check=True).stdout)[0]["rect"]
    ww, hh = out["width"] // 2 - 15, out["height"] - 240

    def node(b):
        tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                         check=True).stdout)
        nodes = [tree]
        while nodes:
            n = nodes.pop()
            if n.get("pid") == b.proc.pid:
                return n
            nodes += n["nodes"] + n["floating_nodes"]
        raise RuntimeError("H188: no such window")

    def rect(b):
        r, w = node(b)["rect"], node(b)["window_rect"]
        return r["x"] + w["x"], r["y"] + w["y"], w["width"], w["height"]
    try:
        for s, ui, side, x in (("L", "blik", "left", 10), ("R", "uosc", "right", ww + 20)):
            (run / f"{s}.toml").write_text(f'[ui]\nchrome = "minimal"\n\n[video]\nsingle_ui = "{ui}"\n')
            b = wins[s] = Blik(env, "--config", f"{s}.toml", f"--mpv-config=mpv-{s}", "--mpv-profile=h188",
                               *(f"videos/{n}" for n in names), cwd=run)
            up = wait_for(lambda b=b: any("shown index=0 kind=video" in x for x in b.out), 20)
            check(f"H188 {tag}: the {side} window plays the first video", bool(up), b.out[-3:])
            if not up:
                return

            # as the script does, one after the other: floating the first makes sway stretch a second one
            def placed(b=b, x=x):
                subprocess.run(["swaymsg", f"[pid={b.proc.pid}] floating enable, resize set {ww} {hh}, "
                                f"move position {x} 10"], env=drv, capture_output=True, check=True)
                return wait_for(lambda: node(b)["rect"]["width"] == ww, 0.3)
            wait_for(placed, 5)
        left, right = wins["L"], wins["R"]

        def to(b, x, y):
            wx, wy, _, _ = rect(b)
            f0 = len(b.out)
            ptr.move_to(int(wx + x), int(wy + y))
            suite_waits.frames_after(b, f0, 1, 1.0)

        def said(b, n0, pattern, timeout=4):
            return wait_for(lambda: next((m for x in b.out[n0:] if (m := re.search(pattern, x))), None), timeout)

        def part(name):
            """A part of the left strip as last drawn, the pointer over the window's bottom first."""
            _, _, w, h = rect(left)
            to(left, w * 0.45, h - 60)
            to(left, w * 0.5, h - 60)
            m = said(left, 0, r"video strip at ")
            line = next((x for x in reversed(left.out) if x.startswith("blik: video strip at ")), "") if m else ""
            at = re.search(rf"; {name} at (\d+),(\d+),(\d+),(\d+)", line)
            return tuple(int(v) for v in at.groups()) if at else (0, 0, 0, 0)

        def list_line(k):
            """The middle of line `k` of the open list."""
            m = [m for x in left.out if (m := re.match(
                r"blik: video strip list .*; line (\d+) at (\d+),(\d+),(\d+),(\d+); lines \d+; on (\S+)", x))][-1]
            first, x, y, w, h = (int(v) for v in m.groups()[:5])
            k = int(m[6]) + 1 if k == "under" else k
            return x + w * 0.4, y + (k - first + 0.5) * h
        for step in order:
            b = right if step == "right" else left
            n0 = len(b.out)
            if step == "band":
                x, y, w, h = part("band")
                for share in (0.1, 0.3, 0.5, 0.7, 0.9):
                    to(left, x + w * share, y + h / 2)
                ok = said(left, n0, r"strip plate .*, frame at ")
            elif step == "wheel":
                x, y, w, h = part("sound")
                to(left, x + w / 2, y + h / 2)
                ptr.scroll(-1)
                ok = said(left, n0, r"video strip volume 45")
            elif step == "files":
                x, y, w, h = part("list")
                to(left, x + w / 2, y + h / 2)
                ptr.click("left")
                ok = said(left, n0, r"strip list files .*lines 3; on ")
                if ok:
                    to(left, *list_line(1))
                    ptr.click("left")
                    ok = said(left, n0, r"shown index=1 kind=video")
            elif step == "sound":
                x, y, w, h = part("audio")
                to(left, x + w / 2, y + h / 2)
                ptr.click("left")
                ok = said(left, n0, r"strip list audio .*lines 4; on 1")
                if ok:
                    to(left, *list_line("under"))
                    ptr.click("left")
                    ok = said(left, n0, r"video strip sets aid 2")
            else:
                _, _, w, h = rect(right)
                for share in (0.2, 0.4, 0.5):
                    to(right, w * share, h - 14)
                n0 = len(right.out)
                ok = None
                for k in range(4):  # as a hand does while uosc is still starting: again until the video jumps
                    to(right, w * 0.5 + k, h - 14)
                    ptr.click("left")
                    ok = said(right, n0, r"vpass seek ", 1)
                    if ok:
                        break
            check(f"H188 {tag} {step}", bool(ok), [x for x in b.out[n0:] if "frame unix" not in x][-4:])
        places = [(n["rect"]["x"], n["rect"]["y"], n["rect"]["width"]) for n in (node(left), node(right))]
        check(f"H188 {tag}: both windows still have the script's places at the end", places == [(10, 10, ww), (ww + 20, 10, ww)], places)
        script = (ROOT / "h188-single.sh").read_text()
        for s, rx, what in re.findall(r'''count "\$run/([LR]).out" '([^']+)' "([^"]+)"''', script):
            n = sum(1 for x in wins[s].out if re.search(rx, x))
            check(f"H188 {tag}: the script's count: {what} ({n})", n >= 1)
    finally:
        for b in wins.values():
            b.stop()


def grid_cell(b, k, n0=0):
    """The middle of the grid's cell of picture `k`, in the window."""
    at = wait_for(lambda: suite_waits.grid_places(b.out[n0:]).get(k), 10) or (0, 0, 0, 0)
    return at[0] + at[2] / 2, at[1] + at[3] / 2


def script_counts(tag, script, outs):
    """The owner script's own counts, read in the lines its blik printed here."""
    for s, rx, what in re.findall(r"""count "\$run/(\w+).out" '([^']+)' "([^"]+)\"""", (ROOT / script).read_text()):
        n = sum(1 for x in outs[s] if re.search(rx, x))
        check(f"{tag}: the script's count: {what} ({n})", n >= 1)


def route_h190(rig, kb, ptr, env, order, tag):
    """h190-grid-tree.sh: the grid twice, side by side: the defaults left, filled rows and the tree from / right.
    `order` has (window, step): "names" (shift+n twice), "size" (+ + - -), "tree" (t, left also an arrow)."""
    # below the home folder, as the script's: the tree's places start with it
    run = Path(env["HOME"]) / "tmp" / "blik_test" / "h190" / "grid-tree" / f"run-{tag}"
    if run.exists():
        rig.scratch_rmtree(run)
    (run / "pictures").mkdir(parents=True)
    sets = ROOT / "bench" / "images"
    for i in range(30):
        shutil.copy(sets / "public-riffle" / f"riffle-{i:03d}.jpg", run / "pictures" / f"{i + 1:02d}.jpg")
    for name, of in (("03-panorama.jpg", "public-sizes/f-pano-79mp.jpg"), ("05-square.png", "public-formats/12-png-alpha.png"),
                     ("08-tall.gif", "public-formats/14-gif-anim-big.gif")):
        shutil.copy(sets / of, run / "pictures" / name)
    (run / "L.toml").write_text('[ui]\nchrome = "toolbar"\n')
    (run / "R.toml").write_text('[ui]\nchrome = "toolbar"\n\n[grid]\nshape = "rows"\n\n[tree]\nstart = "root"\n')
    drv, wins = rig.driver_env(), {}

    def sway(*args):
        return subprocess.run(["swaymsg", *args], env=drv, capture_output=True, text=True, check=True).stdout

    def node(b):
        nodes = [json.loads(sway("-t", "get_tree"))]
        while nodes:
            n = nodes.pop()
            if n.get("pid") == b.proc.pid:
                return n
            nodes += n["nodes"] + n["floating_nodes"]
        return {"rect": {"width": 0}, "focused": False}
    out = json.loads(sway("-t", "get_outputs"))[0]["rect"]
    ww, hh = out["width"] // 2 - 15, out["height"] - 240

    def to(b, x, y):
        n, f0 = node(b), len(b.out)
        ptr.move_to(int(n["rect"]["x"] + n["window_rect"]["x"] + x), int(n["rect"]["y"] + n["window_rect"]["y"] + y))
        suite_waits.frames_after(b, f0, 1, 1.0)

    def key(b, k):
        if not node(b)["focused"]:
            raise RuntimeError(f"H190: the window is not focused - {k} not sent")
        kb.tap(k)
    try:
        for s, x in (("L", 10), ("R", ww + 20)):
            b = wins[s] = Blik(env, "--config", f"{s}.toml", "--grid", "pictures", cwd=run)
            up = wait_for(lambda b=b: any(x.startswith("blik: grid shape ") for x in b.out), 20)
            check(f"H190 {tag}: window {s} has its grid", bool(up), b.out[-3:])
            if not up:
                return

            # as the script does: until it keeps the width, a frame drawn before in the old size takes it back
            kept = False
            for _ in range(10):
                subprocess.run(["swaymsg", f"[pid={b.proc.pid}] floating enable, resize set {ww} {hh}, "
                                f"move position {x} 10"], env=drv, capture_output=True)
                kept = wait_for(lambda b=b: node(b)["rect"]["width"] == ww, 0.5) and suite_waits.never(
                    lambda b=b: node(b)["rect"]["width"] != ww, 0.6, "measured: how long the script watches the width")
                if kept:
                    break
            check(f"H190 {tag}: window {s} keeps its place", bool(kept), node(b)["rect"])
            suite_waits.drawing_stopped(b, 0.35, 10)
            said = [x for x in b.out if x.startswith("blik: grid bursts: ")]
            check(f"H190 {tag}: the copied pictures have no burst's line", not [x for x in said if "dashed" in x], said[-1:])
        for s, step in order:
            b = wins[s]
            suite_waits.drawing_stopped(b, 0.35, 10)
            if step != "tree" or not node(b)["focused"]:  # as the script says: a picture first, the tree keeps the keys
                to(b, *grid_cell(b, 0))
                ptr.click("left")
                wait_for(lambda: node(b)["focused"], 3)
            n0 = len(b.out)

            def said(words, t=5):
                return wait_for(lambda: next((x for x in b.out[n0:] if re.match(words, x)), None), t)
            if step == "names":
                key(b, "shift+n")
                ok = said("blik: grid names from ")
                key(b, "shift+n")
                ok = ok and said("blik: grid names off")
            elif step == "size":
                ok = True
                for k, cell in (("shift+equal", 200), ("shift+equal", 250), ("minus", 200), ("minus", 160)):
                    n0 = len(b.out)
                    key(b, k)
                    ok = ok and said(f"blik: grid cell {cell} px")
            else:
                key(b, "t")
                said("blik: tree row at ")
                suite_waits.drawing_stopped(b, 0.5, 10)
                key(b, "Home")
                ok = said("blik: tree row at .* name=" + ("Home" if s == "L" else "/") + "$")
                suite_waits.drawing_stopped(b, 0.5, 10)
                rows = [m for x in b.out[n0:] if (m := re.match(r"blik: tree row at (-?\d+),(-?\d+),(\d+),(\d+): depth=(\d+) arrow=closed .* name=(.+)$", x))]
                rows = [m for m in rows if 100 < int(m[2]) < hh - 100]
                if s == "L" and ok and rows:
                    x, y, _, h, depth = map(int, rows[-1].groups()[:5])
                    to(b, x + 12 + 16 * depth, y + h / 2)
                    n0 = len(b.out)
                    ptr.click("left")
                    ok = said("blik: tree row at .* arrow=open .* name=" + re.escape(rows[-1][6]) + "$")
            check(f"H190 {tag} {s} {step}", bool(ok), [x[:90] for x in b.out[n0:] if "frame unix" not in x][-4:])
        script_counts(f"H190 {tag}", "h190-grid-tree.sh", {s: b.out for s, b in wins.items()})
    finally:
        for b in wins.values():
            b.stop()


def route_h196(rig, kb, ptr, order, tag):
    """h196-views-and-details.sh: ten photos and two clips under the toolbar; `order` names the first start's steps:
    "details", "size" (its heading twice), "kinds" (videos, all), "views" (rows, grid, details), "compare" (a double
    click, d, the held button), "quit" (done, q). Then a start with no config: the cat, 3, Enter, Enter, q."""
    run = SCRATCH / "rig" / "h196" / tag
    if run.exists():
        rig.scratch_rmtree(run)
    pics = run / "pictures"
    pics.mkdir(parents=True)
    for i in range(1, 11):
        shutil.copy(CAM / f"cc0-camera-{i:02d}.jpg", pics / f"photo-{i:02d}.jpg")
    for i in (1, 2):
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=20", "-c:v", "libx264",
                        "-preset", "ultrafast", str(pics / f"video-{i}.mkv")], check=True, timeout=60)
    (run / "look.toml").write_text('[ui]\nchrome = "toolbar"\n')
    env = rig.env_for(f"blik-h196-{tag}", fresh=True)
    shared = run / "usr-share"  # the package's menu entry, for the question about the icon
    (shared / "applications").mkdir(parents=True)
    (shared / "applications" / "blik.desktop").write_text("[Desktop Entry]\nType=Application\nName=blik\nExec=blik %F\nIcon=blik\n")
    env["XDG_DATA_DIRS"] = f"{shared}:/usr/local/share:/usr/share"
    drv, outs = rig.driver_env(), {}

    def play(b, steps, part):
        def said(n0, pattern, timeout=5):
            return wait_for(lambda: next((m for x in b.out[n0:] if (m := re.search(pattern, x))), None), timeout)

        def key(k):
            if not cht.blik_focused(drv):
                raise RuntimeError(f"H196: blik is not focused - {k} not sent")
            kb.tap(k)

        def over(at):
            x, y, w, h = map(int, at)
            s, f0 = Screen(drv), len(b.out)
            ptr.move_to(int(s.x + x + w / 2), int(s.y + y + h / 2))
            suite_waits.frames_after(b, f0, 1, 1.0)

        def button(name):
            suite_waits.drawing_stopped(b, 0.35, 5)
            return [m.groups() for x in b.out if (m := re.match(rf"blik: toolbar {name} at (-?\d+),(-?\d+),(\d+),(\d+)$", x))][-1]

        def click(name):
            n0 = len(b.out)
            over(button(name))
            ptr.click("left")
            return said(n0, rf"^blik: chrome picked {name}$")

        def heading(name):
            line = [x for x in b.out if x.startswith("blik: details headings: ")][-1]
            return re.search(rf"{name}(?: up| down)? (-?\d+),(-?\d+),(\d+),(\d+)", line).groups()
        for step in steps:
            suite_waits.drawing_stopped(b, 0.35, 5)
            n0 = len(b.out)
            if step == "details":
                ok = click("view_details") and said(n0, r"^blik: details headings: ") and said(n0, r"^blik: details from 0: ")
            elif step == "size":
                ok = True
                for way in ("down", "up"):
                    suite_waits.drawing_stopped(b, 0.35, 5)
                    n1 = len(b.out)
                    over(heading("Size"))
                    ptr.click("left")
                    ok = ok and said(n1, rf"^blik: details headings: .*Size {way}")
            elif step == "kinds":
                ok = click("filter_videos") and said(n0, r", 2 of 12$") and click("filter_any_kind") and said(n0, r"^blik: filter: all, 12$")
            elif step == "views":
                ok = all(click(f"view_{v}") and said(n0, rf"^blik: view {v if v != 'grid' else 'folder'}$") for v in ("rows", "grid", "details"))
            elif step == "compare":
                over(heading("Name"))
                ptr.click("left")
                got = [said(n0, r"^blik: details headings: .*Name up")]
                suite_waits.drawing_stopped(b, 0.35, 5)
                x, y, _, h = map(int, heading("Name"))
                over((x + 100, y + h + 28, 2, 2))  # the first line, 56 high
                ptr.click("left")
                ptr.click("left")
                got.append(said(n0, r"^blik: grid off$"))  # the picture is the one from the start: no new `showing`
                suite_waits.drawing_stopped(b, 0.35, 5)
                key("d")
                got.append(said(n0, r"^blik: compare on"))
                over(button("compare_blink"))
                with ptr.held():
                    got.append(said(n0, r"^blik: compare: the other one held$"))
                got.append(said(n0, r"^blik: compare: the other one let go$"))
                ok = all(got)
            elif step == "quit":
                ok = click("compare") and said(n0, r"^blik: compare off$")
                key("q")
                ok = ok and wait_for(lambda: b.proc.poll() is not None, 5)
            elif step == "cat":
                over(said(0, r"^blik: first-run: icon blik at (-?\d+),(-?\d+),(\d+),(\d+)$").groups())
                ptr.click("left")
                ok = said(n0, r"^blik: first-run: the cat winks$")
                key("3")
                key("Return")
                ok = ok and said(n0, r"^blik: first-run: chrome toolbar written$")
            else:
                key("Return")
                ok = said(n0, r"^blik: details headings: ")
                key("q")
                ok = ok and wait_for(lambda: b.proc.poll() is not None, 5)
            check(f"H196 {tag} {part} {step}", bool(ok), [x[:140] for x in b.out[n0:] if not re.match(r"blik: (frame|toolbar) ", x)][:12])
    for part, args, steps in (("first", ["--config", "look.toml"], order), ("second", [], ["cat", "list"])):
        b = Blik(env, *args, "pictures/photo-01.jpg", cwd=run)
        outs[part] = b.out
        try:
            up = wait_for(lambda: any(suite_waits.FRAME_MS.match(x) for x in b.out) and cht.blik_focused(drv), 20)
            check(f"H196 {tag}: blik is up, the {part} time", bool(up), b.out[-3:])
            if not up:
                return
            play(b, steps, part)
        finally:
            b.stop()
    script_counts(f"H196 {tag}", "h196-views-and-details.sh", outs)


def route_h191(rig, kb, ptr, env, order, tag):
    """h191-filter-bursts.sh: 15 pictures, six of them one burst. `order` names the script's steps: "stars" (ctrl+f,
    the fourth star), "word" (walk, Enter), "all" (ctrl+f twice), "plate" (a click on it), "keys" (alt+g twice),
    "cull" (m, Right, m, ctrl+g, 1), "undo" (u), "quit" (q)."""
    run = SCRATCH / "rig" / "h191" / tag[0]
    if run.exists():
        rig.scratch_rmtree(run)
    for name in ("pictures", "bad"):
        (run / name).mkdir(parents=True)
    pics = run / "pictures"
    for i in (1, 2, 3, 4, 5, 7, 8, 9, 10):
        shutil.copy(CAM / f"cc0-camera-{i:02d}.jpg", pics / f"{i:02d}-walk.jpg")
    for c in "abcdef":
        shutil.copy(CAM / "cc0-camera-06.jpg", pics / f"06-burst-{c}.jpg")
    for n, name in ((5, "02-walk"), (4, "06-burst-b"), (4, "09-walk")):
        (pics / f"{name}.jpg.xmp").write_text(
            '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description '
            f'xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="{n}"/></rdf:RDF></x:xmpmeta>\n')
    (run / "look.toml").write_text(f'[ui]\nchrome = "minimal"\n\n[cull]\narm_on_start = true\n\n[targets]\n1 = "{run / "bad"}"\n')
    b = Blik(env, "--config", "look.toml", "--grid", "pictures", cwd=run)
    drv = rig.driver_env()

    def key(k):
        if not cht.blik_focused(drv):
            raise RuntimeError(f"H191: blik is not focused - {k} not sent")
        kb.tap(k)

    def said(n0, pattern, timeout=5):
        return wait_for(lambda: next((m for x in b.out[n0:] if (m := re.search(pattern, x))), None), timeout)

    def click(x, y):
        s, f0 = Screen(drv), len(b.out)
        ptr.move_to(int(s.x + x), int(s.y + y))
        suite_waits.frames_after(b, f0, 1, 1.0)
        ptr.click("left")
    try:
        up = said(0, r"^blik: grid bursts: 6-11 line .* plate \"6\"", 20) and wait_for(lambda: cht.blik_focused(drv), 10)
        check(f"H191 {tag}: the grid has the burst's line and its plate", bool(up), b.out[-3:])
        if not up:
            return
        for step in order:
            suite_waits.drawing_stopped(b, 0.35, 5)
            n0 = len(b.out)
            if step == "stars":
                key("ctrl+f")
                m = said(n0, r"^blik: filter bar at .* stars=(\d+),(\d+),(\d+),(\d+)")
                x, y, _, h = map(int, m.groups())
                click(x + 4 + 19 * 3 + 9, y + h / 2)
                ok = said(n0, r"^blik: filter: rating:>=4, 3 of 15$")
            elif step == "word":
                for c in (*"walk", "Return"):
                    key(c)
                ok = said(n0, r"^blik: filter: rating:>=4 walk, 2 of 15$")
            elif step == "all":
                key("ctrl+f")
                key("ctrl+f")
                ok = said(n0, r"^blik: filter: all, 15$") and said(n0, r"^blik: filter bar hidden")
            elif step == "plate":
                m = [m for x in b.out if (m := re.search(r'6-11 plate "6" (\d+),(\d+),(\d+),(\d+)', x))][-1]
                x, y, w, h = map(int, m.groups())
                click(x + w / 2, y + h / 2)
                ok = said(n0, r'^blik: grid bursts: .*6-11 folded "6"')
            elif step == "keys":
                key("alt+g")
                key("alt+g")
                ok = said(n0, r"^blik: bursts folded false") and said(n0, r"^blik: grid bursts: 6-11 line")
            elif step == "cull":
                click(*grid_cell(b, 5))
                for k in ("m", "Right", "m", "ctrl+g"):
                    key(k)
                ok = said(n0, r"^blik: burst marks: 4 of 6$")
                key("1")
                ok = ok and said(n0, r"^blik: cull ") and len(list((run / "bad").glob("*.jpg"))) == 4
            elif step == "undo":
                key("u")
                ok = said(n0, r"^blik: grid bursts: 6-11 line") and len(list(pics.glob("*.jpg"))) == 15 and not list((run / "bad").iterdir())
            else:
                key("q")
                ok = wait_for(lambda: b.proc.poll() is not None, 5)
            check(f"H191 {tag} {step}", bool(ok), [x[:140] for x in b.out[n0:] if " frame " not in x][-4:])
        script_counts(f"H191 {tag}", "h191-filter-bursts.sh", {"step": b.out})
    finally:
        b.stop()


def main():
    ct.launch_ledger.part("replay")
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: give BLIK=", file=sys.stderr)
        return 2
    print(f"replaying h164's routes and h165's / h167's / h168's / h169's / h170's / h171's / h172's scripts (ROUTES=all|h164|h165|h167|h168|h169|h170|h171|h172|h173|h174|h176|h177|h181|h182|h184|h185|h186|h187|h188|h189|h190|h191|h192|h195|h196) on {subprocess.run([str(BLIK), '--version'], capture_output=True, text=True).stdout.split(' (')[0]}")
    sys.path.insert(0, str(KIT))
    import bench_kit  # noqa: PLC0415
    bench_kit.require("0.4")  # vkbd.VirtualPointer
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard, VirtualPointer  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-replay", SCRATCH / "rig")
    rig.up(gui=True)
    kb = None
    try:
        for sub in ("a", "b"):
            if (SCRATCH / "rig" / sub).exists():
                rig.scratch_rmtree(SCRATCH / "rig" / sub)
        kb = VirtualKeyboard(rig.driver_env())
        ptr = VirtualPointer(rig.driver_env())
        env = rig.env_for("blik-replay", fresh=True)
        if os.environ.get("ROUTES", "all") in ("all", "h164"):
            route_a(rig, kb, env)
            route_b(rig, kb, env)
        if os.environ.get("ROUTES", "all") in ("all", "h165"):
            route_h165(rig, kb, env)
        if os.environ.get("ROUTES", "all") in ("all", "h167"):
            route_h167_satty(rig, kb, env)
            route_h167_fill(rig, kb, env)
        # each h168 script's route, then a minimal one: each feature once, in another order;
        # H168=bar,reorder,buttons,svg picks the scripts (all by default)
        h168 = os.environ.get("H168", "bar,reorder,buttons,svg").split(",")
        if os.environ.get("ROUTES", "all") not in ("all", "h168"):
            h168 = []
        if "bar" in h168:
            route_h168_bar(rig, kb, ptr, env, ["centre", "best", "pause_all", "pause_all", "sound", "grow",
                                               "shrink"], "script")
            route_h168_bar(rig, kb, ptr, env, ["sound", "grow", "shrink", "pause_all", "best"], "minimal")
        if "reorder" in h168:
            route_h168_reorder(rig, kb, ptr, env, ["bar", ("pick", 2), ("pick", 0), ("pick", 3), "key",
                                                   ("pick", 3), ("undo", 3), "esc"], "script")
            route_h168_reorder(rig, kb, ptr, env, ["key", ("pick", 1), ("undo", 1), "esc", "bar", ("pick", 3),
                                                   ("pick", 2), ("pick", 1)], "minimal")
        if "buttons" in h168:
            route_h168_buttons(rig, kb, ptr, env, [(0, "pause"), (0, "pause"), (1, "next"), (1, "pause"),
                                                   (1, "maximize"), (1, "maximize"), "still", (1, "close")], "script")
            route_h168_buttons(rig, kb, ptr, env, [(1, "maximize"), (1, "maximize"), (1, "next"), "still",
                                                   (0, "pause"), (1, "close")], "minimal")
        if "svg" in h168:
            route_h168_svg(rig, kb, env, ["Right"], "script")
            route_h168_svg(rig, kb, env, ["Right", "Left"], "minimal")
        # h169's two scripts, then a minimal route each; H169=reorder,close picks them
        h169 = os.environ.get("H169", "reorder,close").split(",")
        if os.environ.get("ROUTES", "all") not in ("all", "h169"):
            h169 = []
        if "reorder" in h169:
            route_h168_reorder(rig, kb, ptr, env, ["key", ("pick", 2), ("undo", 2), ("pick", 0), ("undo", "gap"),
                                                   ("none", 3), "esc"], "script", "H169")
            route_h168_reorder(rig, kb, ptr, env, ["bar", ("none", 1), ("pick", 3), ("undo", "gap"), "esc"],
                               "minimal", "H169")
        if "close" in h169:
            route_h168_buttons(rig, kb, ptr, env, [(1, "close")], "script", "H169")
            route_h168_buttons(rig, kb, ptr, env, [(0, "close")], "minimal", "H169")
        # h170-bar.sh, then a minimal route: Right takes the video at once
        if os.environ.get("ROUTES", "all") in ("all", "h170"):
            route_h170_bar(rig, kb, env, [], "script")
            route_h170_bar(rig, kb, env, ["Right"], "minimal")
        # h171's two scripts, then a minimal route each: each feature once, in another order
        if os.environ.get("ROUTES", "all") in ("all", "h171"):
            route_h171_buttons(rig, kb, ptr, env, [("forward", 0), ("back", 0), ("more", 0), ("list", 0),
                                                   ("big", 1)], "script")
            route_h171_buttons(rig, kb, ptr, env, [("big", 1), ("more", 0), ("list", 0), ("back", 0),
                                                   ("forward", 0)], "minimal")
            route_h171_bar(rig, kb, ptr, env, ["away", "edge", "click", "esc", "alt+q", "click"], "script")
            route_h171_bar(rig, kb, ptr, env, ["away", "edge", "alt+q", "esc", "click", "alt+q"], "minimal")
        # h172-bar.sh (0.6.129): h171's bar route with step 4's hold, then a minimal route holding on alt+q's
        if os.environ.get("ROUTES", "all") in ("all", "h172"):
            route_h171_bar(rig, kb, ptr, env, ["away", "edge", "click", "hold", "esc", "alt+q", "click"], "script",
                           "H172")
            route_h171_bar(rig, kb, ptr, env, ["away", "edge", "alt+q", "esc", "click", "hold", "alt+q"],
                           "minimal", "H172")
        # h173's two scripts (0.6.130): the bar's shrink, then a minimal route ending hidden; the stars in the
        # script's order, then the other
        if os.environ.get("ROUTES", "all") in ("all", "h173"):
            route_h173_bar(rig, kb, ptr, env, ["away", "edge"], "script")
            route_h173_bar(rig, kb, ptr, env, ["away", "edge", "away"], "minimal")
            route_h173_stars(rig, kb, ptr, env, "toast,panel", "script")
            route_h173_stars(rig, kb, ptr, env, "panel,toast", "minimal")
        # h174's script (0.6.131): Right five times and q, then the minimal route: Right once and q
        if os.environ.get("ROUTES", "all") in ("all", "h174"):
            route_h174_events(rig, kb, env, ["Right"] * 5, "script")
            route_h174_events(rig, kb, env, ["Right"], "minimal")
        # h176's script (0.6.132) and h177's (0.6.133, the same blik start): blik paused at 10 s on the HLG clip,
        # its curve read as the script's socat reads it, q; the minimal route q at once
        if os.environ.get("ROUTES", "all") in ("all", "h176", "h177"):
            h = "h176" if os.environ.get("ROUTES") == "h176" else "h177"
            route_h176_hdr(rig, kb, env, True, "script", h)
            route_h176_hdr(rig, kb, env, False, "minimal", h)
        # h181's script (0.6.137): s on the HLG clip, > to the bt.709 clip, s, q; the minimal route > first
        if os.environ.get("ROUTES", "all") in ("all", "h181"):
            route_h181_shot(rig, kb, env, ["s", "shift+period", "s"], "script")
            route_h181_shot(rig, kb, env, ["shift+period", "s"], "minimal")
        # h182's script (0.6.138): Right onto the crafted RAF, Right onto the picture after it, q
        if os.environ.get("ROUTES", "all") in ("all", "h182"):
            route_h182_raw(rig, kb, env, "script")
        # h184's script (0.6.142): the strip, the presses and the controller's answers, then a minimal route
        if os.environ.get("ROUTES", "all") in ("all", "h184"):
            route_h184(rig, kb, ptr, env, ["pause", "band", "slider", "info", "rate", "list", "narrow"], "script")
            route_h184(rig, kb, ptr, env, ["list", "info", "slider", "rate", "band", "pause", "narrow"], "minimal")
        # h185's script (0.6.144): the defaults' strip and the speaker (T-476, T-488), then a minimal route
        if os.environ.get("ROUTES", "all") in ("all", "h185"):
            route_h185(rig, ptr, env, ["hover", "speaker", "speaker", "speaker", "right", "left", "speaker", "band"],
                       "script")
            route_h185(rig, ptr, env, ["right", "left", "speaker", "band", "right", "left", "speaker"], "minimal")
        # h186's script (0.6.145): the look tour (T-443, T-452, T-454, T-455), then a minimal route
        if os.environ.get("ROUTES", "all") in ("all", "h186"):
            route_h186(rig, kb, ptr, env, ["hover", "open", "steps", "hold", "fit", "help", "dark", "quit"], "script")
            route_h186(rig, kb, ptr, env, ["open", "dark", "help", "steps", "hold", "quit"], "minimal")
        # h187's script (0.6.146): pictures by hand (T-492, T-493, T-483, T-458, T-461), then another order
        if os.environ.get("ROUTES", "all") in ("all", "h187"):
            route_h187(rig, kb, ptr, env, ["colon", "strip", "band", "card", "on", "panel", "lens", "off", "quit"], "script")
            route_h187(rig, kb, ptr, env, ["panel", "lens", "off", "card", "on", "strip", "colon", "quit"], "other")
        # h190's script (0.6.149): the grid and the tree in two windows; h191's: the filter and a burst; then another order
        if os.environ.get("ROUTES", "all") in ("all", "h190"):
            both = [("L", "names"), ("L", "size"), ("L", "tree"), ("R", "size"), ("R", "tree")]
            route_h190(rig, kb, ptr, env, both, "script")
            route_h190(rig, kb, ptr, env, both[::-1], "other")
        if os.environ.get("ROUTES", "all") in ("all", "h191"):
            route_h191(rig, kb, ptr, env, ["stars", "word", "all", "plate", "keys", "cull", "undo", "quit"], "script")
            route_h191(rig, kb, ptr, env, ["keys", "plate", "keys", "cull", "undo", "stars", "word", "all", "quit"], "other")
        # h192's script (0.6.150): the volume's bar at the speaker, by the wheel and by 9; then 9 first
        if os.environ.get("ROUTES", "all") in ("all", "h192"):
            route_h192(rig, kb, ptr, env, ["wheel", "key"], "script")
            route_h192(rig, kb, ptr, env, ["key", "wheel"], "other")
        # h195's script (0.8.0): the tiles window's bar, the zoom, mosaic, then a comic; then another order
        if os.environ.get("ROUTES", "all") in ("all", "h195"):
            route_h195(rig, kb, ptr, env, ["over", "edge", "zoom", "mosaic", "top"], "script")
            route_h195(rig, kb, ptr, env, ["top", "mosaic", "zoom"], "other")
        # h196's script (0.8.2): the views, the details list, the kinds, compare's bar, the cat; then another order
        if os.environ.get("ROUTES", "all") in ("all", "h196"):
            route_h196(rig, kb, ptr, ["details", "size", "kinds", "views", "compare", "quit"], "script")
            route_h196(rig, kb, ptr, ["details", "views", "kinds", "size", "compare", "quit"], "other")
        # h188's script (0.6.147): a single video in both designs (T-495 to T-498), then another order
        if os.environ.get("ROUTES", "all") in ("all", "h189"):
            route_h189(rig, kb, ptr, env, ["info", "menu", "crop", "formats", "names", "open", "compare", "quit"], "script")
            route_h189(rig, kb, ptr, env, ["compare", "open", "names", "formats", "crop", "menu", "info", "quit"], "other")
            route_h189_first(rig, kb, ("2", "3", "4"), "script")
            route_h189_first(rig, kb, ("4", "1"), "other")
        if os.environ.get("ROUTES", "all") in ("all", "h188"):
            route_h188(rig, ptr, env, ["band", "wheel", "files", "sound", "right"], "script")
            route_h188(rig, ptr, env, ["right", "files", "sound", "wheel", "band"], "other")
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, the rig still goes down
        check("the replay ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        rig.down(quiet=True)
    results = ct.RESULTS
    failed = [n for n, ok in results if not ok]
    ct.launch_ledger.report("replay")
    print(f"\n{len(results) - len(failed)}/{len(results)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
