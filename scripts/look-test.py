#!/usr/bin/env python
"""The look on a real window (T-441 to T-459, D-407 to D-411): what a unit test cannot see.

Runs blik (BLIK, default target/release/blik) in bench_kit's private headless sway - never the owner's
screen - with the kit's virtual keyboard and pointer, on pictures made here:

  python -I scripts/look-test.py            (LOOK=zoom,margins runs those parts only; LOOK_KEEP=1 keeps pictures)

Parts: `margins` (T-442: the grid's left and right margin equal at three window widths, the columns where
the `grid layout` line says they are); `cells` (T-512: the cells of a folder of landscapes, of
portraits, of both, of drawings no header tells the shape of; the cursor's cell on screen when the shape comes,
and down goes to the one below); `rows` (T-513: `shape = "rows"`: each row filled to the
edge, each picture its own shape and whole, Up to the nearest above); `names` (T-514: the names under
the cells, the line below the grid, the grid's own toolbar; the minimal mode keeps its plate); `hover` (T-454: the cell under the pointer lifted, its neighbour
not); `trash` (T-445: the toolbar's trash in the alert colour, undo beside it not); `waiting` (T-450,
T-444: a picture a loopback server holds back shows nothing for a second, then its line, with no frame
drawn while it stands, and never when it takes 0.4 s; a held grid cell a gradient, then its mark);
`failed` (T-459, T-443: a broken file's two buttons, the box on `i` with its shadow, c copies the error,
a click on Reload reads again, F5 opens the file once it is whole); `zoom` (T-452: a key x1.5, its
repeats x1.1, a wheel's detent x1.3, a stretch past 20 screen pixels a pixel and back to it, 16 px at
the other end, a double click to 2.5x and back); `keys` (T-492: `:`, `?` and `+` typed fast, shift up
before the key, work each time, and shift+1 copies to target 1); `themes` (T-494: a file in themes/ picked
in `:`, edited and picked again, broken and picked again); `strip` (T-483: a picture's strip near the
bottom, its band pressed and dragged, its plate's thumbnail, the seconds' wheel, no click on the picture
under it, gone 2 s after the pointer stops and off with `picture_strip = false`; `strip_height` 24 and 64, every part in
its place: T-505); `loupe` (T-461: the pixel
under the pointer named and drawn, as a panel and as a lens, on a picture larger than the window and on
the same one turned, and nothing drawn once off); `tone` (T-554: contrast and brightness by alt+1 to alt+4 on a picture,
both panes of a compare, a tall strip and a video, off at the next picture; the panel and a copy as the file is); `end` (T-458: the card at a folder's last and first
picture, what goes on past it and what does not, under each `list_end`; the neighbour's plate over `<` with
`strip_neighbour_preview`); `info` (T-506: the `i` panel's rows by name, the taken date before the file's, one
plate under the words, the histogram, the colours and the loupe); `menus` (T-507: ctrl + right click on a
picture and on a grid cell, a plain right click with `click_navigates = false`, what the rows do, whose picture
they act on, and the tree's menu with its nine targets); `menubar` (T-611: the six menus of the bar, each whole in the
window, a mode's rows grey until it is open, a click on one); `views` (T-612, T-613: the view selector by click, in a
wide window and in a narrow one; the details list's headings over their columns, each sorting both ways; the switch
between pictures and videos; the view picked last after a restart, and the config's line before it); `modebars` (T-614: the toolbar's own buttons in
compare and in the collage, each clicked, the other picture while its button is held, the words gone in a narrow window,
none in minimal, the picture's own after); `cats` (T-589: the icon in the first start's question, by key and by click, the
first one winking, the menu entry it writes, View > Icon after it, and no such question without a menu entry); `tree` (T-515: its three starts, arrows, numbers, targets); `bar` (T-462: the
filter by typed words, icons and keys, over the grid and a picture); `burst` (T-463: a burst's
line and plate, folded by click, Enter and alt+g, ctrl+g and a move); `crop` (T-508: alt+c before the picture is decoded waits
and starts by itself, Esc ends the wait; the line's size, shape and place are the written file's; the thirds);
`lists` (T-509: the export formats by arrows, click and letter; F2's old and new name, in the grid too and longer than the
window; the recent folders by digit and click, one of them gone). Prints PASS / FAIL per check, exits non-zero on a FAIL.

The whole suite runs in two rigs side by side (`HALVES`), each a run of this file with its parts named.
Every blik is started here and stopped by its recorded pid; the rig stops what it started.
"""
import http.server
import importlib.util
import io
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.dont_write_bytecode = True  # importing compare-test's helpers leaves no __pycache__ in scripts/
_spec = importlib.util.spec_from_file_location("compare_test", Path(__file__).with_name("compare-test.py"))
ct = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ct)
check, wait_for, Blik, Screen = ct.check, ct.wait_for, ct.Blik, ct.Screen
suite_waits = ct.suite_waits
from suite_waits import FRAME_MS, drawing_stopped, frames_after, grid_places, hold  # noqa: E402 (compare-test put scripts/ on the path)

ROOT, KIT, BLIK = ct.ROOT, ct.KIT, ct.BLIK
LANE = os.environ.get("LOOK_LANE", "")  # set by `lanes` in the runs it starts: a folder and a rig of their own
SCRATCH = ROOT / "bench" / "scratch" / f"look{LANE}"
ct.SCRATCH = SCRATCH
DRAWN = re.compile(r"blik: picture drawn centre (-?\d+),(-?\d+) half (\d+)x(\d+) quarters (\d+)$")
LAYOUT = re.compile(r"blik: grid layout first cell at (-?\d+),(-?\d+), (\d+) columns, pitch ([\d.]+)$")
SETTLED = re.compile(r"blik: grid settled, cell (\d+) px")
BUTTONS = re.compile(r"blik: cannot open: reload (\d+),(\d+),(\d+),(\d+); toggle_info (\d+),(\d+),(\d+),(\d+)$")
BOX = re.compile(r"blik: failure box at (-?\d+),(-?\d+),(\d+),(\d+): (.+)$")
TOOL = re.compile(r"blik: toolbar (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$")
# the dark theme's roles the checks compare with (crates/blik-core/themes/dark.toml)
GRID, TEXT, ALERT = (0x16, 0x16, 0x1a), (0xeb, 0xeb, 0xeb), (0xff, 0xb0, 0x00)
MINIMAL = '[ui]\nchrome = "minimal"\n'
LIST = re.compile(r"blik: list ([^:]+): (.+)$")
LIST_LINE = re.compile(r"(\*?\S?) (.+) at (-?\d+),(-?\d+),(\d+),(\d+)$")
ACCENT = (0x54, 0xa0, 0xf0)
MARK = (0xf0, 0xc0, 0x40)
MENU = re.compile(r"blik: (menu(?: \w+)?|tree menu) at (-?\d+),(-?\d+),(\d+),(\d+): (.+)$")


def blend(ground, ink, share):
    """blik-core's `config::blend`: `ground` moved toward `ink`."""
    return tuple(round(g + (i - g) * share) for g, i in zip(ground, ink))


def near(a, b, by=3):
    return all(abs(x - y) <= by for x, y in zip(a, b))


class Held(http.server.BaseHTTPRequestHandler):
    """`/held-N.png` waits for `free[N]`; `/late.png` takes 0.4 s; every other path answers at once."""
    body = b""
    free = {}

    def do_GET(self):
        name = self.path.rsplit("/", 1)[-1]
        if name in Held.free:
            Held.free[name].wait(20)
        elif name == "late.png":
            hold(0.4, "measured: a read of 0.4 s, under the silent second")
        try:
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(Held.body)))
            self.end_headers()
            self.wfile.write(Held.body)
        except OSError:
            pass  # blik went away while the picture was held

    def log_message(self, *a):
        pass


class Look:
    """What each part needs: the rig, its keyboard, a way to start a blik and to stop it."""

    def __init__(self, rig, kb):
        self.rig, self.kb, self.drv = rig, kb, rig.driver_env()
        self.started = []

    def start(self, name, text, *args, before=None, fresh=True):
        """`before(env)`: what is put into the fresh folders of its environment first; `fresh=False` keeps what the
        last blik of that name left there."""
        conf = SCRATCH / f"{name}.toml"
        conf.write_text(text)
        env = self.rig.env_for(f"blik-look-{name}", fresh=fresh)
        if before:
            before(env)
        b = Blik(env, "--config", str(conf), *map(str, args))
        self.started.append(b)
        wait_for(lambda: any(FRAME_MS.match(x) for x in b.out))
        wait_for(self.focused)
        return b

    def stop(self, b):
        b.stop()
        self.started.remove(b)

    def focused(self):
        try:
            return bool(Screen(self.drv).focused)
        except IndexError:  # no blik window yet
            return False

    def key(self, name, **kw):
        if not self.focused():
            raise RuntimeError(f"blik is not focused - {name} not sent")
        self.kb.tap(name, **kw)

    def key_shift_first(self, name):
        """shift+`name` as fast fingers type it: shift comes up before the key does."""
        from bench_kit.vkbd import CODES, MODS  # noqa: PLC0415
        if not self.focused():
            raise RuntimeError(f"blik is not focused - shift+{name} not sent")
        with self.kb.held("shift"):
            self.kb._key(CODES[name], True)
        self.kb._key(CODES[name], False)
        self.kb.roundtrip()

    def pointer(self):
        from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
        return VirtualPointer(self.drv)

    def shot(self):
        s = Screen(self.drv)
        s.grab()
        return s

    def mode(self, w, h):
        """The rig's screen, and with it blik's window, `w` x `h`."""
        out = subprocess.run(["swaymsg", "-t", "get_outputs"], env=self.drv, capture_output=True, text=True, check=True).stdout
        output = re.search(r'"name": "([^"]+)"', out).group(1)
        # one argument: swaymsg would take --custom for its own option
        subprocess.run(["swaymsg", f"output {output} mode --custom {w}x{h}"], env=self.drv, check=True, capture_output=True)

    def keep(self, name):
        """With LOOK_KEEP=1 the window as it is now, for a person's eyes: bench/scratch/look/kept/NAME.png."""
        if os.environ.get("LOOK_KEEP"):
            d = SCRATCH / "kept"
            d.mkdir(exist_ok=True)
            self.shot().img.save(d / f"{name}.png")

    def move(self, b, pointer, x, y):
        """The pointer at window pixel `x`,`y`, the window's frame after it begun."""
        s = Screen(self.drv)
        n0 = len(b.out)
        pointer.move_to(s.x + round(x), s.y + round(y))
        frames_after(b, n0, 2, 0.45)


def pixel(s, x, y):
    return s.img.getpixel((s.x + round(x), s.y + round(y)))


def last(b, rx, since=0):
    return next((m for x in reversed(b.out[since:]) if (m := rx.match(x))), None)


def picture(path, size=(600, 400), rgb=(200, 40, 40)):
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    Image.new("RGB", size, rgb).save(path)
    return path


def fresh(rig, name):
    d = SCRATCH / "rig" / name
    if d.exists():
        rig.scratch_rmtree(d)
    d.mkdir(parents=True)
    return d


def many(rig, name, n):
    """`n` pictures in one folder, hard links to one file."""
    d = fresh(rig, name)
    seed = picture(d / "0000.png")
    for i in range(1, n):
        os.link(seed, d / f"{i:04d}.png")
    return d


def margins(k):
    d = many(k.rig, "margins", 200)
    b = k.start("margins", MINIMAL, "--grid", d)
    for w, h in ((1280, 720), (1130, 700), (930, 700)):
        n0 = 0 if w == 1280 else len(b.out)
        if n0:
            k.mode(w, h)
        cells = wait_for(lambda: grid_places(b.out[n0:]))
        lay = last(b, LAYOUT, n0)
        if not (lay and cells):
            check(f"margins at {w} px: the grid's layout line", False, b.out[-3:])
            continue
        drawing_stopped(b, 0.3, 5)
        s = k.shot()
        n, (x0, y0, cell, tall) = int(lay[3]), cells[0]
        lefts = [cells[i][0] for i in range(n)]
        right = s.w - (lefts[-1] + cell)
        mid = y0 + tall // 2
        shown = all(near(pixel(s, x + cell // 2, mid), (200, 40, 40)) for x in lefts)
        gaps = all(near(pixel(s, a + cell + (b0 - a - cell) // 2, mid), GRID) for a, b0 in zip(lefts, lefts[1:]))
        check(f"margins at {s.w} px: {n} columns, {x0} px left and {right} px right, each column where the line says (T-442)",
              s.w == w and abs(x0 - right) <= 1 and shown and gaps, f"{lay[0]} shown {shown} gaps {gaps}")
    k.mode(1280, 720)
    k.stop(b)


def cells(k):
    def folder(name, *sizes):
        d = fresh(k.rig, f"cells-{name}")
        for n, (w, h) in enumerate(sizes):
            if name == "drawings":
                (d / f"{n:04d}.svg").write_text(
                    f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="#c82828"/></svg>')
            else:
                picture(d / f"{n:04d}.png", (w, h))
        return d
    wide, tall = (400, 300), (300, 400)
    for name, sizes, cell, by in (
            ("landscapes", [wide] * 60, (160, 123), "headers"), ("portraits", [tall] * 60, (123, 160), "headers"),
            ("both", [wide, tall] * 30, (160, 160), "headers"), ("drawings", [(400, 240)] * 12, (160, 101), "thumbnails")):
        d = folder(name, *sizes)
        start = d / "0045.png" if name == "landscapes" else d
        b = k.start(f"cells-{name}", MINIMAL, "--grid", start)
        at = wait_for(lambda b=b: grid_places(b.out)) or {}
        drawing_stopped(b, 0.3, 5)
        s = k.shot()
        said = [x for x in b.out if x.startswith("blik: grid shape ")]
        check(f"cells: {name}: every cell is {cell[0]} x {cell[1]}, by the {by} (T-512)",
              at and {p[2:] for p in at.values()} == {cell} and len(said) == 1 and by in said[0], f"{said} {at}")
        if name != "both":
            x, y, w, h = next(p for p in at.values() if p[1] >= 0 and p[1] + p[3] <= s.h)
            corners = [pixel(s, i, j) for i in (x + 8, x + w - 9) for j in (y + 8, y + h - 9)]
            check(f"cells: {name}: the picture fills its cell to the padding", all(near(c, (200, 40, 40)) for c in corners), corners)

        def ringed():
            shot = k.shot()
            # a cell cut by the window's edge has its ring where its middle is on screen
            return [i for i, (x, y, _, h) in grid_places(b.out).items()
                    if 0 <= y + h // 2 < shot.h and near(pixel(shot, x + 3, y + h // 2), ACCENT)]
        if name == "landscapes":
            cols = int(last(b, LAYOUT)[3])
            check("cells: the picture blik started on is on screen, with the cursor on it", ringed() == [45], f"{ringed()} of {sorted(at)}")
            for key, to in (("Up", 45 - cols), ("Down", 45)):
                n0 = len(b.out)
                k.key(key)
                frames_after(b, n0, 1, 2)
                drawing_stopped(b, 0.3, 5)
                now = ringed()
                check(f"cells: {key} goes to the cell {'above' if key == 'Up' else 'below'}", now == [to], f"{now} for {to}, {cols} columns")
        k.stop(b)


def rows(k):
    from PIL import Image, ImageDraw  # noqa: PLC0415 (only the test needs it)
    d = fresh(k.rig, "rows")
    sizes = [(600, 400), (400, 300), (300, 400), (400, 400), (640, 360), (360, 640), (1600, 400)]
    sizes = [sizes[(i * 5 + i // 7) % 7] for i in range(150)]
    for n, (w, h) in enumerate(sizes):
        im = Image.new("RGB", (w, h), (200, 40, 40))
        ImageDraw.Draw(im).rectangle((0, 0, w - 1, h - 1), outline=(40, 40, 220), width=max(w, h) // 25)
        im.save(d / f"{n:04d}.png")
    b = k.start("rows", MINIMAL + '[grid]\nshape = "rows"\n', "--grid", d / "0070.png")
    at = wait_for(lambda: grid_places(b.out)) or {}
    drawing_stopped(b, 0.3, 5)
    s = k.shot()

    def lines(at):
        out = {}
        for i, p in at.items():
            out.setdefault(p[1], []).append((i, p))
        return list(out.values())
    said = [x for x in b.out if x.startswith(("blik: grid shape", "blik: grid sizes", "blik: grid layout"))]
    check(f"rows: every row ends at the scroll bar's place ({len(lines(at))} rows, T-513)",
          len(lines(at)) > 3 and all(r[-1][1][0] + r[-1][1][2] == s.w - 16 for r in lines(at)), f"{said} {at}")
    check("rows: every picture has its own shape", at and all(
        abs((w - 12) / (h - 12) / min(2.5, sizes[i][0] / sizes[i][1]) - 1) < 0.06 for i, (_, _, w, h) in at.items()), at)
    # not the cell under the plate at the bottom left ("71 / 150"): which one that is hangs on how fast the box reads
    whole = {i: p for i, p in at.items() if p[1] >= 0 and p[1] + p[3] <= s.h and sizes[i][0] < 1600
             and not (p[0] == 0 and p[1] + p[3] > s.h - 40)}
    edges = {i: [pixel(s, *q) for q in ((x + 8, y + h // 2), (x + w - 9, y + h // 2), (x + w // 2, y + 8), (x + w // 2, y + h - 9))]
             for i, (x, y, w, h) in whole.items()}
    bad = {i: e for i, e in edges.items() if not all(near(c, (40, 40, 220), 60) for c in e)}
    check(f"rows: nothing is cut, {len(edges)} pictures show their frame on all four sides",
          len(edges) > 10 and not bad, {i: (at[i], e) for i, e in bad.items()})

    def ringed():
        shot = k.shot()
        return [i for i, (x, y, _, h) in grid_places(b.out).items()
                if 0 <= y + h // 2 < shot.h and near(pixel(shot, x + 3, y + h // 2), ACCENT)]
    check("rows: the picture blik started on has the cursor", ringed() == [70], f"{ringed()} of {sorted(at)}")
    n0 = len(b.out)
    k.key("Up")
    frames_after(b, n0, 1, 2)
    drawing_stopped(b, 0.3, 5)
    now, middle = ringed(), at[70][0] + at[70][2] / 2
    above = [r for r in lines(grid_places(b.out)) if r[-1][0] < 70]
    want = min(above[-1], key=lambda c: abs(c[1][0] + c[1][2] / 2 - middle))[0] if above else None
    check("rows: Up goes to the nearest cell above", now == [want], f"{now} for {want}")
    n0 = len(b.out)
    for key in ("Return", "End", "Return"):  # the viewer, its last picture, the grid
        k.key(key)
        drawing_stopped(b, 0.3, 5)
    at = grid_places(b.out[n0:])
    check("rows: back from the viewer the grid is where the viewer went", ringed() == [149] and 149 in at, f"{ringed()} of {sorted(at)}")
    # a picture turned in the grid gets a cell of its new shape, on screen as it is
    k.key("Left")
    wait_for(lambda: ringed() == [148])
    (_, _, w, h), n0 = grid_places(b.out)[148], len(b.out)
    k.key("alt+r")
    now = wait_for(lambda: next((p for p in [grid_places(b.out[n0:]).get(148)] if p and (p[2] > p[3]) != (w > h)), None), 5)
    check("rows: a picture turned there has a cell of its new shape", w != h and now and abs(
        (now[2] - 12) / (now[3] - 12) * (w - 12) / (h - 12) - 1) < 0.12, f"{(w, h)} then {now} {b.out[-3:]}")
    k.stop(b)


def names(k):
    top = fresh(k.rig, "names")
    pics, keep = top / "pics", top / "_keep"
    for d in (pics, keep):
        d.mkdir()
    long = "a-name-far-too-long-for-the-cell-it-stands-under-in-the-grid"
    files = [f"{n:02d}.png" for n in range(30)]
    files[2] = f"02-{long}.png"
    for f in files:
        picture(pics / f, (600, 400))
    for f, stars, label in (("01.png", 4, "Blue"), ("03.png", 3, "Red")):
        (pics / f"{f}.xmp").write_text(
            '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description '
            f'xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="{stars}" xmp:Label="{label}"/></rdf:RDF></x:xmpmeta>')
    conf = f'[ui]\nchrome = "toolbar"\n[cull]\narm_on_start = true\n[targets]\n1 = "{keep}"\n'
    b = k.start("names", conf, "--grid", pics)

    def line(n0=0):
        return next((x[len("blik: grid line: "):].split(" | ") for x in reversed(b.out[n0:]) if x.startswith("blik: grid line: ")), None)

    def said(words, n0=0, t=3):
        return wait_for(lambda: any(x.startswith(words) for x in b.out[n0:]), t)

    def buttons(n0=0):
        return {m[1]: tuple(map(int, m.groups()[1:])) for x in b.out[n0:] if (m := re.match(r"blik: toolbar (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$", x))}
    before = wait_for(lambda: grid_places(b.out))
    wait_for(lambda: "move_to" in buttons())
    drawing_stopped(b, 0.3, 5)
    s, bar = k.shot(), buttons()
    check(f"names: the grid's toolbar has its own set ({len(bar)} buttons, T-514)",
          list(bar) == ["view_picture", "view_grid", "view_rows", "view_details", "toggle_tree", "grid_smaller", "grid_larger", "grid_names", "sort_next", "filter_bar", "burst_fold",
                        "mark_invert", "move_to", "undo", "trash", "toggle_slideshow", "toggle_info", "help"], list(bar))
    check("names: the line says the place, the name, the order and the cells' size", line() == ["1 of 30", "00.png", "by name", "cells 160"], line())
    # the line: 24 px of the panel's colour at the bottom, the grid's above it
    panel = [pixel(s, s.w // 2, s.h - y) for y in (3, 20)]
    grid = pixel(s, 3, s.h - 30)
    check("names: the line is 24 px high and no cell lies under it", panel[0] == panel[1] != grid and not near(panel[0], grid, 2), (panel, grid))
    row = [max(pixel(s, x, y)) for x in range(8, 70) for y in range(s.h - 20, s.h - 4)]
    check("names: its words are on it", max(row) > max(panel[0]) + 90, max(row))

    n0 = len(b.out)
    k.key("shift+n")
    said("blik: grid names from 0: 00.png | 01.png", n0)
    drawing_stopped(b, 0.3, 5)
    s, after = k.shot(), grid_places(b.out[n0:])
    check("names: shift+n makes each cell 18 px higher and no picture smaller",
          after and all(after[i][2:] == (before[i][2], before[i][3] + 18) for i in range(6)), (before.get(0), after.get(0)))

    def ink(i, at):
        """Where the words under cell `i` start and end, None for none."""
        x, y, w, h = at[i]
        ground = pixel(s, x + 1, y + h - 1)
        cols = [c for c in range(x - 20, x + w + 20) if 0 <= c < s.w and any(
            not near(pixel(s, c, r), ground, 40) for r in range(y + h - 19, y + h - 3))]
        return (cols[0] - x, cols[-1] - x, w) if cols else None
    got = ink(1, after)
    check("names: a name stands in the middle under its picture", got and abs(got[0] + got[1] - got[2]) <= 4 and got[1] - got[0] < 60, got)
    # its neighbours' names start 60 px further in, so what is found within 6 px of the edges is its own
    got = ink(2, after)
    check("names: a long one is cut inside its cell", got and got[0] >= 5 and got[1] <= got[2] - 5, got)

    n0 = len(b.out)
    k.key("m")
    k.key("Right")
    k.key("m")
    size = (pics / files[0]).stat().st_size + (pics / files[1]).stat().st_size
    want = f"2 marked, {size} B" if size < 1024 else f"2 marked, {size / 1024:.1f} KiB"
    wait_for(lambda: line(n0) and want in line(n0), 3)
    check("names: the line counts the marked ones and their size", line(n0) and want in line(n0), (want, line(n0)))

    # each button acts on the cells: larger, then Move to with its list
    pointer = k.pointer()
    n0 = len(b.out)
    x, y, w, h = bar["grid_larger"]
    k.move(b, pointer, x + w // 2, y + h // 2)
    pointer.click("left")
    check("names: + on the toolbar makes the cells larger", said("blik: grid cell 200 px", n0), b.out[n0:][-3:])
    drawing_stopped(b, 0.3, 5)
    x, y, w, h = bar["move_to"]
    k.move(b, pointer, x + w // 2, y + h // 2)
    pointer.click("left")
    drawing_stopped(b, 0.3, 5)
    n0 = len(b.out)
    k.move(b, pointer, x + 20, y + h + 16)
    pointer.click("left")
    ok = wait_for(lambda: sorted(p.name for p in keep.iterdir()) == ["00.png", "01.png", "01.png.xmp"], 3)
    check("names: Move to moves the marked ones to the folder picked", ok, (sorted(p.name for p in keep.iterdir()), b.out[n0:][-4:]))
    drawing_stopped(b, 0.3, 5)
    got = line(n0)
    check("names: the message stands in the line", got and got[0] == "1 of 28" and "moved 2" in got[1], got)
    k.stop(b)

    b = k.start("names-minimal", MINIMAL + '[grid]\nnames = true\nname_format = "{name} {dims} {rating} {label}"\n', "--grid", pics)
    wait_for(lambda: grid_places(b.out))
    ok = said("blik: grid names from 0: " + files[2] + " 600x400 | 03.png 600x400 3 stars Red | 04.png 600x400")
    check("names: name_format's facts are read and written", ok, [x for x in b.out if "grid names" in x][-1:])
    drawing_stopped(b, 0.3, 5)
    check("names: the minimal mode has no line", line() is None, line())
    n0 = len(b.out)
    k.key("m")
    check("names: there it comes with the first mark", said("blik: grid line: 1 of 28 | 1 marked", n0), b.out[n0:][-3:])
    n0 = len(b.out)
    k.key("m")
    check("names: and goes with the last one", said("blik: grid line hidden", n0), b.out[n0:][-3:])
    k.stop(b)


def hover(k):
    d = many(k.rig, "hover", 6)
    b = k.start("hover", MINIMAL, "--grid", d)
    cells = wait_for(lambda: grid_places(b.out))
    pointer = k.pointer()
    try:
        # above the picture, inside the cell and its thin line: the padding (the cell has the picture's shape, T-512)
        def band(s, i):
            return pixel(s, mid(i)[0], cells[i][1] + 4)

        def mid(i):
            x, y, w, h = cells[i]
            return x + w // 2, y + h // 2
        k.move(b, pointer, *mid(2))
        drawing_stopped(b, 0.3, 5)
        s = k.shot()
        want = blend(GRID, TEXT, 0.17)
        check(f"hover: the cell under the pointer is lifted ({band(s, 2)}), the one beside it is the grid (T-454)",
              near(band(s, 2), want) and near(band(s, 3), GRID), f"want {want} and {GRID}, got {band(s, 3)}")
        k.move(b, pointer, *mid(3))
        drawing_stopped(b, 0.3, 5)
        s = k.shot()
        check("hover: it goes with the pointer", near(band(s, 3), want) and near(band(s, 2), GRID),
              f"{band(s, 2)} {band(s, 3)}")
    finally:
        pointer.close()
    k.stop(b)


def trash(k):
    d = fresh(k.rig, "trash")
    picture(d / "a.png")
    b = k.start("trash", '[ui]\nchrome = "toolbar"\n', d)
    tools = wait_for(lambda: (lambda t: t if {"trash", "undo"} <= set(t) else None)(
        {m[1]: tuple(map(int, m.groups()[1:])) for x in b.out if (m := TOOL.match(x))}))
    drawing_stopped(b, 0.3, 5)
    s = k.shot()

    def amber(name):
        x, y, w, h = tools[name]
        return sum(near(pixel(s, i, j), ALERT, 40) for i in range(x, x + w) for j in range(y, y + h))
    check(f"trash: the toolbar's trash is in the alert colour ({amber('trash')} px), undo is not (T-445)",
          amber("trash") >= 10 and amber("undo") == 0, f"undo {amber('undo')}")
    k.stop(b)


def frame_ms(b, at):
    """The unix ms of the frame that wrote output line `at`."""
    return next(int(m.group(1)) for x in reversed(b.out[:at]) if (m := FRAME_MS.match(x)))


def waiting(k):
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    body = io.BytesIO()
    Image.new("RGB", (600, 400), (40, 200, 40)).save(body, "PNG")
    Held.body = body.getvalue()
    Held.free = {f"held-{n}.png": threading.Event() for n in (1, 2)}
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Held)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_port}"

    def said(b, since=0):
        return next((i for i, x in enumerate(b.out) if i >= since and x.startswith("blik: waiting line of item ")), None)
    try:
        b = k.start("waiting", MINIMAL, f"{url}/held-1.png", f"{url}/late.png")
        at = wait_for(lambda: said(b), 5)
        first = next(int(m.group(1)) for x in b.out if (m := FRAME_MS.match(x)))
        after = frame_ms(b, at) - first if at is not None else -1
        check(f"waiting: a held picture says nothing for a second, then its line ({after} ms) (T-450)",
              950 <= after <= 1500 and b.out[at].endswith(f"fetching 1/2 from {url.removeprefix('http://')} ..."), b.out[-2:])
        drawing_stopped(b, 0.3, 3)
        n0 = len(b.out)
        hold(1.0, "measured: a second in which the standing line may draw no frame")
        drawn = sum(1 for x in b.out[n0:] if FRAME_MS.match(x))
        check("waiting: the line stands without a frame loop", drawn == 0, f"{drawn} frames in 1 s")
        Held.free["held-1.png"].set()
        check("waiting: the picture replaces the line when it comes", wait_for(lambda: last(b, DRAWN, n0)), b.out[-2:])
        k.stop(b)

        b = k.start("late", MINIMAL, f"{url}/late.png")
        came = wait_for(lambda: last(b, DRAWN))
        check("waiting: a picture that takes 0.4 s never shows the line", bool(came) and said(b) is None, b.out[-2:])
        k.stop(b)

        # the grid: the held cell is the second one, the first one's thumbnail tells where the cells are
        d = fresh(k.rig, "waiting")
        picture(d / "a.png")
        b = k.start("cells", MINIMAL, "--grid", d / "a.png", f"{url}/held-2.png")
        drawing_stopped(b, 0.3, 5)
        s = suite_waits.grab_until(k.shot, lambda s: s.img.getpixel((s.x + 88, s.y + 88)) != GRID, 5)
        x0, y0, cell = 8, 0, 160
        # the second column: the first cell pixel right of the first cell that is not the grid's ground
        row = y0 + 10
        x1 = next((x for x in range(x0 + cell, 2 * cell + 60) if not near(pixel(s, x, row), GRID)), None)
        if check("waiting: the held cell shows as a gradient's top (T-444)", x1 is not None, "no cell found"):
            # the cell has the folder's shape (T-512): its picture ends where the ground begins
            tall = next(y for y in range(row, cell + 1) if near(pixel(s, x1 + 60, y), GRID, 2))
            top, low = pixel(s, x1 + 60, row), pixel(s, x1 + 60, tall - 3)
            check(f"waiting: it goes from light {top} to dark {low}",
                  near(top, blend(GRID, TEXT, 0.14), 4) and near(low, blend(GRID, TEXT, 0.04), 4), f"{top} {low}")

            def mark(s):
                """the lightest pixel in the cell's middle"""
                cx, cy = x1 + (cell - 12) // 2, y0 + tall // 2
                return max(pixel(s, cx + dx, cy + dy)[0] for dx in range(-12, 13, 2) for dy in range(-16, 17, 2))
            s = suite_waits.grab_until(k.shot, lambda s: mark(s) > 120, 3)
            check(f"waiting: after its second the cell has its mark ({mark(s)})", mark(s) > 120)
            Held.free["held-2.png"].set()
            s = suite_waits.grab_until(k.shot, lambda s: near(pixel(s, x1 + 70, y0 + cell // 2), (40, 200, 40)), 5)
            check("waiting: the thumbnail replaces it", near(pixel(s, x1 + 70, y0 + cell // 2), (40, 200, 40)),
                  pixel(s, x1 + 70, y0 + cell // 2))
        k.stop(b)
    finally:
        for e in Held.free.values():
            e.set()
        server.shutdown()
        server.server_close()


def failed(k):
    d = fresh(k.rig, "failed")
    broken = d / "damaged.jpg"
    broken.write_bytes(b"\xff\xd8\xff\xe0" + bytes(64))
    copied = SCRATCH / "copied.txt"
    copied.unlink(missing_ok=True)
    b = k.start("failed", f'[ui]\nchrome = "minimal"\ntheme = "grey"\n[clipboard]\ntext_command = ["tee", "{copied}"]\n', broken)
    drawing_stopped(b, 0.3, 5)
    at = last(b, BUTTONS)
    if not check("failed: a broken file has Reload and More information above its line (T-459)", at, b.out[-3:]):
        k.stop(b)
        return
    s = k.shot()
    n0 = len(b.out)
    k.key("i")
    wait_for(lambda: last(b, BOX, n0))
    drawing_stopped(b, 0.3, 5)
    box = last(b, BOX, n0)
    if check("failed: i opens the box with the decoder's error", box and "decode error" in box[5], b.out[-3:]):
        s = k.shot()
        x, y, w, h = map(int, box.groups()[:4])
        far = pixel(s, x + w // 2, y + h + 150)[1]
        below, left, right = (pixel(s, *p)[1] for p in ((x + w // 2, y + h + 5), (x - 5, y + h // 2), (x + w + 5, y + h // 2)))
        check(f"failed: the box floats: darker under it ({below}) and at both sides ({left}, {right}) than the ground ({far}) (T-443)",
              below < far - 15 and left < far - 8 and right < far - 8 and abs(left - right) <= 2)
        k.key("c")
        text = wait_for(lambda: copied.exists() and copied.read_text())
        check("failed: c copies the place and the whole error",
              bool(text) and text.startswith(f"{broken}\n") and "decode error" in text, repr(text))
        n0 = len(b.out)
        k.key("Escape")
        check("failed: Esc closes the box and blik keeps running",
              wait_for(lambda: last(b, BUTTONS, n0)) and b.proc.poll() is None, b.out[-3:])
    pointer = k.pointer()
    try:
        x, y, w, h = map(int, at.groups()[:4])
        k.move(b, pointer, x + w // 2, y + h // 2)
        n0 = len(b.out)
        pointer.click()
        again = wait_for(lambda: any(x.startswith("blik: alert cannot open: damaged.jpg") for x in b.out[n0:]))
        check("failed: a click on Reload reads the file again, still broken",
              again and "blik: reload damaged.jpg" in b.out[n0:], b.out[n0:][-4:])
    finally:
        pointer.close()
    picture(d / "whole.jpg", rgb=(40, 40, 200))
    (d / "whole.jpg").replace(broken)
    n0 = len(b.out)
    k.key("F5")
    shown = wait_for(lambda: last(b, DRAWN, n0))
    drawing_stopped(b, 0.3, 5)
    s = k.shot()
    mid = pixel(s, s.w // 2, s.h // 2)
    check("failed: F5 opens the file once it is whole", bool(shown) and near(mid, (40, 40, 200), 6), f"{mid} {b.out[-3:]}")
    k.stop(b)


def halves(b, since=0):
    """The drawn picture's half widths since line `since`."""
    return [int(m[3]) for x in b.out[since:] if (m := DRAWN.match(x))]


def zoom(k):
    d = fresh(k.rig, "zoom")
    picture(d / "a.png", (900, 600))
    b = k.start("zoom", MINIMAL + "[mouse]\nclick_navigates = false\n", d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    fit = halves(b)[-1]

    def after(do):
        """The half widths `do` led to, the last one the still picture's."""
        n0 = len(b.out)
        do()
        wait_for(lambda: halves(b, n0))
        drawing_stopped(b, 0.3, 5)
        return halves(b, n0) or [0]
    got = after(lambda: k.key("equal"))
    check(f"zoom: one press of = is x{got[-1] / fit:.3f} (T-452)", abs(got[-1] / fit - 1.5) < 0.01, f"{fit} {got}")
    was = got[-1]
    got = after(lambda: k.key("minus"))
    check(f"zoom: - goes back (x{got[-1] / was:.3f})", abs(got[-1] - fit) <= 1, f"{fit} {got}")
    got = after(lambda: k.key("shift+equal"))
    check(f"zoom: + as a US keyboard types it, with shift, is x{got[-1] / fit:.3f} too (T-491)", abs(got[-1] / fit - 1.5) < 0.01,
          f"{fit} {got} {b.out[-2:]}")
    after(lambda: k.key("minus"))
    got = after(lambda: k.key("equal", hold=0.75))
    steps = [b0 / a for a, b0 in zip([fit, *got], got)]
    check(f"zoom: a held = is x{steps[0]:.3f}, then x1.1 a repeat ({len(steps) - 1} of them)",
          abs(steps[0] - 1.5) < 0.01 and len(steps) >= 3 and all(abs(x - 1.1) < 0.01 for x in steps[1:3]), steps)
    after(lambda: k.key("f"))
    pointer = k.pointer()
    try:
        k.move(b, pointer, 700, 300)
        got = after(lambda: pointer.scroll(-1))
        check(f"zoom: a wheel's detent is x{got[-1] / fit:.3f}", abs(got[-1] / fit - 1.3) < 0.01, f"{fit} {got}")
        got = after(lambda: pointer.scroll(1))
        check(f"zoom: a detent back is fit again ({got[-1]} of {fit})", abs(got[-1] - fit) <= 1, f"{fit} {got}")
        # the limits: 20 screen pixels a picture pixel, 16 px of the short side
        got = after(lambda: [k.key("equal") for _ in range(9)])
        most = 900 * 20 / 2
        check(f"zoom: in stops at 20 px a pixel ({got[-1]}), stretched past it on the way ({max(got)})",
              abs(got[-1] - most) <= 1 and most * 1.02 < max(got) <= most * 2.01, f"{most} {got[-6:]}")
        after(lambda: k.key("f"))
        got = after(lambda: [k.key("minus") for _ in range(12)])
        least = 16 * 1.5 / 2
        check(f"zoom: out stops at 16 px of the short side ({got[-1]} of half the long one)",
              abs(got[-1] - least) <= 1 and min(got) < least, f"{least} {got[-6:]}")
        after(lambda: k.key("f"))

        def double():
            pointer.click(hold=0.02)
            pointer.click(hold=0.02)
        got = after(double)
        check(f"zoom: a double click is x{got[-1] / fit:.3f} with click_navigates off", abs(got[-1] / fit - 2.5) < 0.01,
              f"{fit} {got}")
        got = after(double)
        check("zoom: a second one is fit again", got[-1] == fit, f"{fit} {got}")
    finally:
        pointer.close()
    k.stop(b)


def keys(k):
    d, to = fresh(k.rig, "keys"), fresh(k.rig, "keys-target")
    picture(d / "a.png", (900, 600))
    b = k.start("keys", MINIMAL + f'[cull]\narm_on_start = true\n[targets]\n1 = "{to}"\n', d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)

    def lines(what, since=0):
        return [x for x in b.out[since:] if x.startswith(what)]
    for name, key, opened in ((":", "semicolon", "blik: palette opens in"), ("?", "slash", "blik: help viewer")):
        for turn in ("first", "second", "third"):
            n0 = len(b.out)
            k.key_shift_first(key)
            check(f"keys: {name} typed fast opens its window, the {turn} time (T-492)",
                  wait_for(lambda: lines(opened, n0), 1.5), b.out[n0:][-3:])
            drawing_stopped(b, 0.2, 5)
            k.key("Escape")
            drawing_stopped(b, 0.2, 5)
            if b.proc.poll() is not None:  # Escape met no window, so it quit blik
                b = k.start("keys", (SCRATCH / "keys.toml").read_text(), d)
                drawing_stopped(b, 0.3, 5)
    was = halves(b)[-1]
    for turn in ("first", "second"):
        n0 = len(b.out)
        k.key_shift_first("equal")
        wait_for(lambda: halves(b, n0), 1.5)
        drawing_stopped(b, 0.3, 5)
        got = (halves(b, n0) or [0])[-1]
        check(f"keys: + typed fast is a full step, the {turn} time (x{got / was:.3f})", abs(got / was - 1.5) < 0.01, got)
        was = got or was
    k.key("shift+1")
    check("keys: shift+1 copies the picture to target 1", wait_for(lambda: (to / "a.png").exists(), 3), b.out[-3:])
    check("keys: and leaves it where it is", (d / "a.png").exists())
    k.stop(b)


def themes(k):
    d = fresh(k.rig, "themes")
    picture(d / "a.png", (300, 200))
    own = SCRATCH / "themes"
    own.mkdir(exist_ok=True)
    text = subprocess.run([BLIK, "theme", "grey"], capture_output=True, text=True, check=True).stdout
    file = own / "mine.toml"
    file.write_text(text)
    b = k.start("themes", MINIMAL, d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)

    def pick(says):
        """`:`, `theme mine`, Enter; the canvas's colour once the line `says` came and the drawing stopped."""
        n0 = len(b.out)
        k.key("shift+semicolon")
        wait_for(lambda: any("palette opens" in x for x in b.out[n0:]), 3)
        for c in ["t", "h", "e", "m", "e", "space", "m", "i", "n", "e"]:
            k.key(c)
        wait_for(lambda: any("palette 'theme mine'" in x for x in b.out[n0:]), 3)
        k.key("Return")
        said = wait_for(lambda: [x for x in b.out[n0:] + b.err if says in x], 3)
        drawing_stopped(b, 0.3, 5)
        return said, pixel(k.shot(), 40, 360)
    said, at = pick("blik: theme mine (")
    check(f"themes: a file in themes/ is picked in : and drawn {at} (T-494)", said and near(at, (0x60,) * 3), b.out[-3:])
    file.write_text(text.replace("#606060", "#404040"))
    said, at = pick("blik: theme mine (")
    check(f"themes: edited and picked again, the new colour {at}", said and near(at, (0x40,) * 3), b.out[-3:])
    file.write_text(text.replace("#606060", "#40404"))
    said, at = pick("mine.toml) line ")
    check(f"themes: a broken file says its line and changes nothing {at}", said and near(at, (0x40,) * 3), b.out[-3:] + b.err[-2:])
    k.stop(b)


STRIP = re.compile(r"blik: picture strip at (.+)$")


def strip_parts(b, since=0):
    """The picture's strip as last drawn since line `since`: {part: (x, y, w, h)}, the strip itself under ""."""
    m = last(b, STRIP, since)
    if not m:
        return {}
    first, *rest = m[1].split("; ")
    parts = [("", first)] + [tuple(x.split(" at ")) for x in rest]
    return {name: tuple(int(v) for v in at.split(",")) for name, at in parts}


def strip(k):
    d = fresh(k.rig, "strip")
    for i in range(20):
        picture(d / f"{i:02d}.png", (900, 600), (10 * i, 40, 250 - 10 * i))
    b = k.start("strip", MINIMAL + "[view]\nslideshow_secs = 4\n", d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    pointer = k.pointer()
    says = lambda what, n0, t=2: wait_for(lambda: [x for x in b.out[n0:] if x.startswith(what)], t)  # noqa: E731
    try:
        n0 = len(b.out)
        k.move(b, pointer, 400, 200)
        drawing_stopped(b, 0.2, 3)
        check("strip: the pointer high on the picture shows no strip (T-483)", not strip_parts(b, n0), b.out[-2:])
        k.move(b, pointer, 640, 600)
        says("blik: picture strip at", n0)
        at = strip_parts(b, n0)
        s = k.shot()
        x, y, w, high = at.get("", (0, 0, 0, 0))
        check(f"strip: near the bottom it shows, 32 px high over the whole width {at.get('')}",
              (x, w, high) == (0, s.w, 32) and y == s.h - 32, at)
        bx, by, bw, bh = at["band"]
        filled, empty = pixel(s, bx + bw * 0.04, by + 4), pixel(s, bx + bw * 0.5, by + 4)
        check(f"strip: the band is filled to the first of 20 and no further ({filled} {empty})",
              filled[0] > empty[0] + 30, at)
        n0 = len(b.out)
        spot = lambda n: (bx + bw * (n - 0.5) / 20, by + bh / 2)  # noqa: E731
        k.move(b, pointer, *spot(8))
        got = says("blik: picture strip plate 8, thumbnail at", n0)
        check("strip: the plate over the band has the thumbnail of the picture there", got, b.out[n0:][-3:])
        if got:
            tx, ty, tw, th = (int(v) for v in got[-1].rsplit(" at ", 1)[1].split(","))
            drawing_stopped(b, 0.2, 3)
            ink = pixel(k.shot(), tx + tw / 2, ty + th / 2)
            check(f"strip: and it is that picture's colour {ink}", near(ink, (70, 40, 180), 6), got[-1])
        n0 = len(b.out)
        with pointer.held():
            k.move(b, pointer, *spot(8))
            one = says("blik: picture strip goes to 8 of 20", n0)
            k.move(b, pointer, *spot(12))
            two = says("blik: picture strip goes to 12 of 20", n0)
        drawing_stopped(b, 0.3, 3)
        went = [x for x in b.out[n0:] if "goes to" in x or "strip runs" in x]
        ink = pixel(k.shot(), 640, 250)
        check(f"strip: a press goes to the picture there and a drag on to the 12th {ink}",
              one and two and near(ink, (110, 40, 140)), went)
        n0 = len(b.out)
        k.move(b, pointer, at["next"][0] + 16, at["next"][1] + 16)
        pointer.click()
        ran = says("blik: picture strip runs next", n0)
        drawing_stopped(b, 0.3, 3)
        ink = pixel(k.shot(), 640, 250)
        check(f"strip: > is one step, the press no click on the picture under it {ink}", ran and near(ink, (120, 40, 130)), b.out[-3:])
        n0 = len(b.out)
        k.move(b, pointer, at["secs"][0] + 24, at["secs"][1] + 16)
        pointer.scroll(-1)
        got = says("blik: slideshow_secs=4.5", n0)
        drawing_stopped(b, 0.3, 3)
        check("strip: the wheel on the seconds is half a second each, and zooms nothing", got and len(set(halves(b, n0))) <= 1,
              b.out[n0:][-3:])
        k.move(b, pointer, 640, 600)
        n0 = len(b.out)
        gone = says("blik: picture strip hidden", n0, 3)
        drawing_stopped(b, 0.3, 3)
        check("strip: gone 2 s after the pointer stops, the window still then", gone, b.out[-3:])
    finally:
        k.stop(b)
    b = k.start("strip-off", MINIMAL + "[view]\npicture_strip = false\n", d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    try:
        k.move(b, pointer, 640, 620)
        k.move(b, pointer, 600, 690)
        drawing_stopped(b, 0.3, 3)
        check("strip: picture_strip = false draws none", not strip_parts(b), b.out[-3:])
    finally:
        k.stop(b)
    for high in (24, 64):
        b = k.start(f"strip-{high}", MINIMAL + f"[view]\nstrip_height = {high}\n", d)
        wait_for(lambda b=b: halves(b))
        drawing_stopped(b, 0.3, 5)
        try:
            k.move(b, pointer, 640, 600)
            wait_for(lambda b=b: strip_parts(b), 2)
            at, s = strip_parts(b), k.shot()
            x, y, w, h = at.pop("", (0, 0, 0, 0))
            band, secs = at["band"], at["secs"]
            check(f"strip: strip_height = {high} is {high} px at the bottom, its buttons {high} wide and in a video's places, "
                  "the band from them to the seconds, those to the edge (T-505)",
                  (x, w, h) == (0, s.w, high) and y == s.h - high and all(a[1] == y and a[3] == high for a in at.values())
                  and [at[n][::2] for n in ("prev", "pause", "next")] == [(high * i, high) for i in (0, 2, 4)]
                  and band[0] == high * 5 and band[0] + band[2] == secs[0] and secs[0] + secs[2] == s.w, (x, y, w, h, at))
        finally:
            k.stop(b)
    pointer.close()


SAYS = re.compile(r"blik: picture strip says (.+), ([0-9.]+) read$")


def bookbar(k):
    """T-603 (D-502): the bar on a page that is read down and on a double page, and a comic's two lines without it."""
    import io  # noqa: PLC0415
    import zipfile  # noqa: PLC0415
    from PIL import Image  # noqa: PLC0415
    d = fresh(k.rig, "bookbar")
    ground = (40, 90, 160)
    with zipfile.ZipFile(d / "book.cbz", "w") as z:
        for i in range(8):
            page = io.BytesIO()
            Image.new("RGB", (800, 1240), ground).save(page, "PNG")
            z.writestr(f"p{i}.png", page.getvalue())
    conf = ("[view]\nslideshow_secs = 40\nslideshow_scroll_secs = 20\n"
            '[keys.viewer]\nw = "scale_width"\ns = "toggle_slideshow"\ne = "scroll_bottom"\n')
    b = k.start("bookbar", MINIMAL + conf, d / "book.cbz")
    pointer = k.pointer()

    def told(want, n0, t=3):
        """The strip's words since line `n0` once they fit `want`, else its last ones: (matched, words, share read)."""
        got = wait_for(lambda: (m := last(b, SAYS, n0)) and re.fullmatch(want, m[1]) and m, t)
        m = got or last(b, SAYS)
        return bool(got), m and m[1], float(m[2]) if m else -1.0

    try:
        wait_for(lambda: halves(b))
        k.key("w")
        drawing_stopped(b, 0.3, 5)
        n0 = len(b.out)
        k.move(b, pointer, 640, 600)
        got = told("1 / 8, 20 s", n0)
        at = strip_parts(b, n0)
        check("bookbar: a page taller than the window has the bar: its place, a step's seconds, and what is read of the book",
              got[0] and 0.02 < got[2] < 0.12 and at.get("band"), (got, at))
        bx, by, bw, bh = at["band"]
        spot = lambda n: (bx + bw * (n - 0.5) / 8, by + bh / 2)  # noqa: E731
        n0 = len(b.out)
        k.move(b, pointer, *spot(1))
        k.key("s")
        left = lambda: [int(m[1]) for x in b.out[n0:] if (m := re.match(r"blik: picture strip says 1 / 8, (\d+) s,", x))]  # noqa: E731
        wait_for(lambda: left() and min(left()) <= 18, 5)
        run = left()
        check("bookbar: the slideshow on, the seconds that are left count down", 18 in run and 19 in run and run == sorted(run, reverse=True), run)
        n0 = len(b.out)
        k.move(b, pointer, at["secs"][0] + 24, at["secs"][1] + 16)
        got = told("1 / 8, 20 s", n0)
        pointer.scroll(-1)
        more = told("1 / 8, 20.5 s", n0)
        check("bookbar: the pointer on them shows what is set, and the wheel changes the time that runs: a step's",
              got[0] and more[0] and "blik: slideshow_scroll_secs=20.5" in b.out[n0:], (got, more, b.out[-3:]))
        n0 = len(b.out)
        k.move(b, pointer, *spot(1))
        k.key("e")
        got = told(r"1 / 8, (40|39|38) s", n0)
        check("bookbar: on the page's last screen the page's own time runs, and the page is read", got[0] and abs(got[2] - 0.125) < 0.002, got)
        n0 = len(b.out)
        with pointer.held():
            k.move(b, pointer, *spot(5))
        got = told(r"5 / 8, \d+ s", n0)
        check("bookbar: a press on the band goes to the page there, at its top",
              got[0] and "blik: picture strip goes to 5 of 8" in b.out[n0:] and 0.51 < got[2] < 0.6, (got, b.out[-3:]))
        read = got[2]
        n0 = len(b.out)
        k.move(b, pointer, 640, 100)
        wait_for(lambda: "blik: picture strip hidden" in b.out[n0:], 4)
        # the white line is drawn at most 30 times a second and has begun at the press
        white = lambda s: pixel(s, 6, s.h - 1)  # noqa: E731
        s = wait_for(lambda: (s := k.shot()) and min(white(s)) > 230 and s, 4) or k.shot()
        amber, dark = pixel(s, s.w * read - 20, s.h - 5), pixel(s, s.w * read + 20, s.h - 5)
        check(f"bookbar: the pointer away, an amber line has the place in the book {amber} {dark}",
              near(amber, (255, 176, 0), 12) and max(dark) < 60, (read, amber, dark))
        white, track, over = white(s), pixel(s, s.w - 20, s.h - 1), pixel(s, s.w - 20, s.h - 9)
        check(f"bookbar: under it a white one the time, the page above both {white} {track} {over}",
              min(white) > 230 and max(track) < 60 and near(over, ground, 6), (white, track, over))
        k.key("s")
        k.key("b")
        drawing_stopped(b, 0.3, 5)
        n0 = len(b.out)
        k.move(b, pointer, 640, 600)
        two = told(r"\d-\d / 8, [0-9.]+ s", 0)
        first = int(two[1][0]) if two[0] else 0
        check("bookbar: a double page has the bar with both its numbers and is read to its end",
              two[0] and two[1].startswith(f"{first}-{first + 1} / 8") and abs(two[2] - (first + 1) / 8) < 0.002, two)
        n0 = len(b.out)
        k.move(b, pointer, *spot(first + 1))
        with pointer.held():
            frames_after(b, len(b.out), 2, 0.45)
        frames_after(b, len(b.out), 2, 0.45)
        check("bookbar: a press on the second page's place stays", not [x for x in b.out[n0:] if "goes to" in x], b.out[-3:])
        with pointer.held():
            k.move(b, pointer, *spot(1))
        got = told(r"1 / 8, [0-9.]+ s", n0)
        check("bookbar: and on the first one goes there", got[0], got)
    finally:
        k.stop(b)
    t = fresh(k.rig, "bookbar-tall")
    picture(t / "a.png", (600, 4000), ground)
    picture(t / "b.png", (900, 600), ground)
    b = k.start("bookbar-tall", MINIMAL, t)
    try:
        wait_for(lambda: halves(b))
        drawing_stopped(b, 0.3, 5)
        k.move(b, pointer, 640, 640)
        got = told("1 / 2, 2.5 s", 0)
        check("bookbar: a tall picture has the bar too", got[0] and 0.0 < got[2] < 0.5, got)
    finally:
        k.stop(b)
        pointer.close()


LOUPE = re.compile(r"blik: loupe (\w+) at (-?\d+),(-?\d+), squares from (-?\d+),(-?\d+): x (\d+)  y (\d+); "
                   r"(\d+) (\d+) (\d+)  #([0-9a-f]{6})$")


def loupe(k):
    from PIL import Image  # noqa: PLC0415
    d = fresh(k.rig, "loupe")
    # every pixel says where it is: red x, green y, blue both past 255
    size = (2560, 1600)
    of = lambda x, y: (x % 256, y % 256, x // 256 * 16 + y // 256)  # noqa: E731
    img = Image.new("RGB", size)
    img.putdata([of(x, y) for y in range(size[1]) for x in range(size[0])])
    img.save(d / "a.png", compress_level=1)
    b = k.start("loupe", MINIMAL + "[view]\npicture_strip = false\n", d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 8)
    pointer = k.pointer()
    try:
        for turned in (0, 1):
            if turned:
                k.key("r")
                drawing_stopped(b, 0.3, 5)
            for form, px in (("panel", 700), ("lens", 610)):
                k.key("shift+z")
                n0 = len(b.out)
                k.move(b, pointer, px, 300)
                wait_for(lambda: last(b, LOUPE, n0), 5)
                drawing_stopped(b, 0.2, 3)
                m, at = last(b, LOUPE), last(b, DRAWN)
                if not m:
                    check(f"loupe: the {form} names the pixel", False, b.out[n0:][-3:])
                    continue
                x, y = int(m[6]), int(m[7])
                # the picture's pixel under the pointer's pixel, from where the picture is drawn
                cx, cy, hw, hh = (int(v) for v in at.groups()[:4])  # the halves are the picture's own, unturned
                hw, hh = (hh, hw) if turned else (hw, hh)
                dx, dy = (px - cx) / (2 * hw) + 0.5, (300 - cy) / (2 * hh) + 0.5
                want = (dy * size[0], (1 - dx) * size[1]) if turned else (dx * size[0], dy * size[1])
                how = "turned" if turned else "upright"
                check(f"loupe: the {form} names the pixel under the pointer, {how} ({x},{y} of {want[0]:.0f},{want[1]:.0f}; T-461)",
                      m[1] == form and abs(x - want[0]) <= 5 and abs(y - want[1]) <= 5, m[0])
                check(f"loupe: and its colour ({m[8]} {m[9]} {m[10]})",
                      tuple(int(m[i]) for i in (8, 9, 10)) == of(x, y) and m[11] == "%02x%02x%02x" % of(x, y), m[0])
                s, ox, oy = k.shot(), int(m[4]) + 8, int(m[5]) + 8
                mid, right, below = (pixel(s, ox + 16 * i, oy + 16 * j) for i, j in ((5, 5), (7, 5), (5, 7)))
                # two squares right and two below: the neighbours the turned picture shows there
                hop = ((0, -2), (2, 0)) if turned else ((2, 0), (0, 2))
                wants = [of(x, y), of(x + hop[0][0], y + hop[0][1]), of(x + hop[1][0], y + hop[1][1])]
                check(f"loupe: the squares are those pixels, {how} {mid} {right} {below}", [mid, right, below] == wants, wants)
            k.key("shift+z")
            n0 = len(b.out)
            k.move(b, pointer, 660, 320)
            drawing_stopped(b, 0.2, 3)
            check("loupe: off, it draws nothing under a moving pointer", not last(b, LOUPE, n0) and "blik: loupe off" in b.out, b.out[-2:])
    finally:
        pointer.close()
        k.stop(b)
    # 17.7 MP pictures: the cache goes back to the fitted copy once the full decode was shown, so the loupe keeps
    # its own; it asked again on every frame that found the copy, a decode of 80 ms each, without an end
    big = fresh(k.rig, "loupe-big")
    for p in sorted((ROOT / "bench" / "images" / "public-camera").glob("*.jpg"))[:4]:
        shutil.copy(p, big / p.name)
    b = k.start("loupe-big", MINIMAL + "[view]\npicture_strip = false\n", big)
    wait_for(lambda: halves(b))
    pointer = k.pointer()
    try:
        drawing_stopped(b, 0.3, 8)
        n0 = len(b.out)
        k.key("shift+z")
        k.move(b, pointer, 600, 300)
        named = wait_for(lambda: last(b, LOUPE, n0), 5)
        quiet = drawing_stopped(b, 0.3, 3)
        f0 = len(b.out)
        for x in (620, 640, 660):
            k.move(b, pointer, x, 300)
        quiet = drawing_stopped(b, 0.3, 3) and quiet
        again = [x for x in b.out[f0:] if x.startswith("blik: landed") or "reading the picture" in x]
        check("loupe: a 17.7 MP picture is decoded in full once, and moving on asks for nothing", named and quiet and not again,
              (bool(named), quiet, again[:4]))
    finally:
        pointer.close()
        k.stop(b)


def tone(k):
    from PIL import Image  # noqa: PLC0415
    d = fresh(k.rig, "tone")
    grey = lambda v: (v, v, v)  # noqa: E731
    for name, v, size in (("a", 100, (300, 900)), ("b", 60, (300, 900)), ("c", 80, (300, 20000))):
        Image.new("RGB", size, grey(v)).save(d / f"{name}.png")
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "color=0x646464:s=320x240:r=10:d=30", "-c:v", "libx264",
                    "-pix_fmt", "yuv420p", str(d / "d.mp4")], check=True, timeout=60)
    b = k.start("tone", MINIMAL + "[view]\npicture_strip = false\n", d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)

    def seen(at, want, by=1):
        """The pixel at `at` of the window once it is the grey `want`."""
        def look():
            return pixel(k.shot(), *at)
        return near(suite_waits.grab_until(look, lambda p: near(p, grey(want), by), 5), grey(want), by)

    def told(words, n0):
        return wait_for(lambda: f"blik: tone {words}" in b.out[n0:], 3)

    def press(name, times=1):
        n0 = len(b.out)
        for _ in range(times):
            k.key(name)
        return n0
    try:
        mid = tuple(int(v) for v in last(b, DRAWN).groups()[:2])
        check("tone: the picture as it is", seen(mid, 100))
        # the panel over the black beside the narrow picture: what it shows is the file's
        k.key("i")
        wait_for(lambda: any(x.startswith("blik: plugin histogram") for x in b.out))
        drawing_stopped(b, 0.3, 5)
        panel = last(b, INFO)
        box = tuple(int(panel[i]) for i in (1, 2, 3, 4)) if panel else (0, 0, 1, 1)
        crop = lambda: (lambda s: s.img.crop((s.x + box[0], s.y + box[1], s.x + box[0] + box[2], s.y + box[1] + box[3])).tobytes())(k.shot())  # noqa: E731
        plain = crop()
        n0 = press("alt+2", 4)
        check("tone: alt+2 four times, contrast +20, 100 is 120 on screen", told("brightness +0, contrast +20", n0) and seen(mid, 120))
        n0 = press("alt+1", 8)
        check("tone: alt+1 takes it back and goes below, 100 is 80", told("brightness +0, contrast -20", n0) and seen(mid, 80))
        n0 = press("alt+4", 2)
        check("tone: alt+4 twice adds 26 of 255", told("brightness +10, contrast -20", n0) and seen(mid, 106))
        n0 = press("alt+3", 4)
        check("tone: alt+3 darkens", told("brightness -10, contrast -20", n0) and seen(mid, 55))
        check("tone: the panel and its histogram stay the file's", box[2] > 50 and crop() == plain, box)
        k.key("alt+x")
        wait_for(lambda: last(b, LIST))
        k.key("p")
        copy = d / "export" / "a.png"
        wait_for(copy.exists, 5)
        whole = wait_for(lambda: whole_grey(copy), 5)
        check("tone: a copy has the file's colours", whole == grey(100), whole)
        press("alt+0")
        check("tone: alt+0, as the file is", seen(mid, 100))
        k.key("i")

        press("alt+2", 10)
        check("tone: contrast +50 before the next picture", seen(mid, 150))
        k.key("Right")
        check("tone: the next picture has none", seen(mid, 60))
        k.key("Left")
        check("tone: nor has this one again", seen(mid, 100))

        # in compare both panes have it, and keep it while candidates go by, as the zoom does
        k.key("d")
        wide = mid[0] * 2
        left, right = (wide // 4, mid[1]), (3 * wide // 4, mid[1])
        def panes():
            s = k.shot()  # one look for both panes: asked one grey at a time, each wrong one waits its 5 s
            return sorted((pixel(s, *at)[0], at) for at in (left, right))
        is_both = lambda p: near([v for v, _ in p], (60, 100), 1)  # noqa: E731
        both = suite_waits.grab_until(panes, is_both, 5)
        check("tone: compare, both pictures", is_both(both), both)
        press("alt+2", 10)
        check("tone: compare, both panes at +50", all(seen(at, v * 3 // 2) for v, (_, at) in zip((60, 100), both)))
        press("alt+0")
        k.key("d")

        # a strip past the graphics card's limit goes up in tiles
        k.key("Home")
        for _ in range(2):
            k.key("Right")
        check("tone: a tall strip", seen(mid, 80))
        press("alt+4", 4)
        check("tone: a tall strip, brightness +20", seen(mid, 131))

        k.key("Right")
        check("tone: a video as it is", seen(mid, 100, 3))
        n0 = press("alt+4", 4)
        check("tone: a video brighter, by mpv", told("brightness +20, contrast +0", n0) and seen(mid, 151, 6))
        k.key("shift+comma")  # the arrows seek in a video
        check("tone: the picture before it has none", seen(mid, 80))
        k.key("Right")
        check("tone: and the video none again", seen(mid, 100, 3))
        k.key("Return")
        n0 = press("alt+2")
        drawing_stopped(b, 0.2, 3)
        check("tone: nothing in the grid", not any(x.startswith("blik: tone") for x in b.out[n0:]))
    finally:
        k.stop(b)


def whole_grey(path):
    """A picture's one colour; None while it is not whole yet."""
    from PIL import Image  # noqa: PLC0415
    try:
        return Image.open(path).convert("RGB").getpixel((150, 450))
    except (OSError, SyntaxError):
        return None


CARD = re.compile(r"blik: list end card at (-?\d+),(-?\d+),(\d+),(\d+): (.*)$")


def end(k):
    d = fresh(k.rig, "end")
    inks = {"a": [(200, 40, 40), (200, 120, 40), (200, 200, 40)], "b": [], "c": [(40, 200, 40), (40, 60, 200)]}
    for name, colours in inks.items():
        (d / name).mkdir()
        for i, rgb in enumerate(colours):
            picture(d / name / f"{i}.png", (900, 600), rgb)

    def says(b, n0, text, t=3):
        """The card saying `text`, newer than line `n0`."""
        return wait_for(lambda: next((m for m in map(CARD.match, b.out[n0:]) if m and text in m[5]), None), t)

    def card_of(b, text):
        """A card by the right key and its words, its last press more than a riffle's pace ago."""
        n0 = len(b.out)
        k.key("Right")
        got = says(b, n0, text)
        drawing_stopped(b, 0.35, 3)
        return got

    shown = lambda: pixel(k.shot(), 640, 250)  # noqa: E731
    b = k.start("end", MINIMAL + "[view]\nstrip_neighbour_preview = true\n", d / "a")
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    pointer = k.pointer()
    try:
        k.key("Right")
        k.key("Right")
        drawing_stopped(b, 0.3, 5)
        text = "Last of 3. Press right again for c, 2 pictures. g: the first one"
        m = card_of(b, text)
        check("end: next on the last picture says so and names the next folder with pictures (T-458)", m, b.out[-3:])
        x, y, w, high = (int(m[i]) for i in (1, 2, 3, 4)) if m else (0, 0, 9, 9)
        s = k.shot()
        inside, mid = pixel(s, x + 2, y + high / 2), abs(x + w / 2 - s.w / 2)
        check(f"end: the card is a plate at the bottom's middle {inside}",
              m and mid <= 1 and y + high > s.h - 40 and not near(inside, inks["a"][2], 30), m and m[0])
        n0 = len(b.out)
        k.key("Escape")
        gone = wait_for(lambda: "blik: list end card gone" in b.out[n0:], 2)
        check("end: Esc takes the card away and quits nothing", gone and b.proc.poll() is None and near(shown(), inks["a"][2]), b.out[-2:])
        n0 = len(b.out)
        k.key("Right", hold=1.2)
        drawing_stopped(b, 0.35, 3)
        check("end: a held key puts the card up and goes no further", says(b, n0, text)
              and any("repeats=1" in x for x in b.out[n0:]) and not any("load_dir" in x for x in b.out[n0:]), b.out[-3:])
        k.key("i")
        n0 = len(b.out)
        k.key("Right")
        k.key("Right")
        drawing_stopped(b, 0.35, 3)
        check("end: another key drops it, and two fast presses only bring it back",
              says(b, n0, text) and not any("load_dir" in x for x in b.out[n0:]), b.out[-3:])
        k.key("i")
        card_of(b, text)
        n0 = len(b.out)
        k.key("Right")
        went = wait_for(lambda: any(x.startswith("blik: load_dir ") and x.split(" (")[0].endswith("/c") for x in b.out[n0:]), 3)
        drawing_stopped(b, 0.35, 5)
        check(f"end: the second press goes to that folder's first picture {shown()}", went and near(shown(), inks["c"][0]), b.out[-3:])
        n0 = len(b.out)
        k.key("Left")
        text = "First of 2. Press left again for a, 3 pictures. shift+g: the last one"
        back = says(b, n0, text)
        drawing_stopped(b, 0.35, 3)
        k.key("Left")
        wait_for(lambda: any("load_dir" in x for x in b.out[n0:]), 3)
        drawing_stopped(b, 0.35, 5)
        check(f"end: and previous on its first goes back, to the last picture {shown()}", back and near(shown(), inks["a"][2]), b.out[-3:])
        n0 = len(b.out)
        k.move(b, pointer, 640, 400)  # the part before may have left the pointer at the next place: no motion, no strip
        k.move(b, pointer, 640, 690)
        wait_for(lambda: strip_parts(b, n0), 3)
        at = strip_parts(b, n0)
        k.move(b, pointer, at["prev"][0] + 16, at["prev"][1] + 16)
        got = wait_for(lambda: [x for x in b.out[n0:] if x.startswith("blik: picture strip plate 2, thumbnail at")], 3)
        ink = None
        if got:
            tx, ty, tw, th = (int(v) for v in got[-1].rsplit(" at ", 1)[1].split(","))
            drawing_stopped(b, 0.2, 3)
            ink = pixel(k.shot(), tx + tw / 2, ty + th / 2)
        check(f"end: strip_neighbour_preview shows the picture < goes to {ink}", ink and near(ink, inks["a"][1], 6), b.out[-3:])
    finally:
        pointer.close()
        k.stop(b)
    for how, text, then in (("first", "Last of 3. Press right again for the first one", inks["a"][0]), ("stop", "Last of 3", inks["a"][2])):
        b = k.start(f"end-{how}", MINIMAL + f'[view]\nlist_end = "{how}"\n', d / "a")
        try:
            wait_for(lambda: halves(b))
            k.key("shift+g")
            drawing_stopped(b, 0.3, 5)
            m = card_of(b, text)
            k.key("Right")
            drawing_stopped(b, 0.35, 5)
            check(f'end: list_end = "{how}" says "{text}" and does it {shown()}', m and m[5] == text and near(shown(), then), b.out[-3:])
        finally:
            k.stop(b)


INFO = re.compile(r"blik: info panel at (-?\d+),(-?\d+),(\d+),(\d+): (.+)$")


def info(k):
    from PIL import Image, TiffImagePlugin  # noqa: PLC0415
    d = fresh(k.rig, "info") / "2026"
    d.mkdir()
    exif = Image.Exif()
    exif[0x010F], exif[0x0110] = "Panasonic", "DMC-FZ1000"
    sub = exif.get_ifd(0x8769)
    sub[0x829A], sub[0x829D] = TiffImagePlugin.IFDRational(1, 250), TiffImagePlugin.IFDRational(28, 10)
    sub[0x8827], sub[0x9003] = 200, "2026:10:07 14:32:05"
    Image.new("RGB", (900, 600), (60, 90, 200)).save(d / "a.jpg", exif=exif.tobytes())
    Image.new("RGB", (900, 600), (60, 90, 200)).save(d / "b.jpg")
    os.utime(d / "b.jpg", (1790000000, 1790000000))
    b = k.start("info", MINIMAL + "[view]\npicture_strip = false\n", d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    pointer = k.pointer()

    def panel(n0, has):
        """The panel as last drawn once its rows hold `has`: (x, y, w, h), {name: value}, its first two lines."""
        def got():
            m = last(b, INFO, n0)
            return m if m and has in m[5] else None
        m = wait_for(got, 5)
        if not m:
            return (0, 0, 0, 0), {}, []
        parts = m[5].split("; ")
        rows = dict(p.split(": ", 1) for p in parts if ": " in p)
        return tuple(int(m[i]) for i in (1, 2, 3, 4)), rows, [p for p in parts if ": " not in p]
    try:
        n0 = len(b.out)
        k.move(b, pointer, 700, 360)
        k.key("i")
        _, rows, head = panel(n0, "light: ")
        want = {"taken": "2026-10-07 14:32:05", "camera": "Panasonic DMC-FZ1000", "exposure": "1/250 s, f/2.8, ISO 200"}
        check(f"info: i is the full panel: the name, its place, the shot's facts by name, no file date (T-506) {head}",
              head == ["a.jpg", "1 of 2 in info / 2026"] and {n: rows.get(n) for n in want} == want and "file date" not in rows,
              rows)
        check("info: then the file's: its size on one row, how large it is shown", rows.get("size", "").startswith("900 x 600, ")
              and rows["size"].endswith(", JPG") and "% (" in rows.get("shown at", ""), rows)
        drawing_stopped(b, 0.3, 5)
        (x, y, w, h), _, _ = panel(n0, "light: ")
        s = k.shot()
        edge = [pixel(s, x + 3, y + h * p) for p in (0.1, 0.5, 0.95)]
        out = pixel(s, x + w + 6, y + h / 2)
        check(f"info: all of it on one plate, the picture beside it {edge} {out}",
              w == 328 and near(edge[0], edge[1], 4) and near(edge[1], edge[2], 4) and not near(edge[1], out, 20), (x, y, w, h))
        n0 = len(b.out)
        k.key("shift+z")
        k.move(b, pointer, 702, 362)
        wait_for(lambda: last(b, LOUPE, n0), 5)
        drawing_stopped(b, 0.3, 5)
        m, (x, y, w, tall), = last(b, LOUPE, n0), panel(n0, "light: ")[0]
        check(f"info: the loupe is a part of that plate, which grew from {h} to {tall}",
              m and w == 328 and tall >= h + 176 and x < int(m[4]) < x + w and y + h - 12 <= int(m[5]) <= y + tall - 176, m and m[0])
        n0 = len(b.out)
        k.key("Right")
        _, rows, _ = panel(n0, "file date: ")
        check(f"info: a picture without a taken date shows the file's ({rows.get('file date')})",
              rows.get("file date", "").startswith("2026-09-2") and "taken" not in rows, rows)
        n0 = len(b.out)
        k.key("i")
        check("info: i again hides it", wait_for(lambda: "blik: info off" in b.out[n0:], 2), b.out[-3:])
    finally:
        pointer.close()
        k.stop(b)


CROP_ON = re.compile(r"blik: crop on, (\d+)x(\d+), grid (\d+)x(\d+)$")
CROP_FRAME = re.compile(r"blik: crop frame (\d+)x(\d+) at (\d+),(\d+), drawn (-?\d+),(-?\d+),(\d+),(\d+)$")
CROP_LINE = re.compile(r"blik: crop line: crop; (.+)$")


def crop(k):
    from PIL import Image  # noqa: PLC0415
    d = fresh(k.rig, "crop")
    for i in range(20):
        picture(d / f"{i:02d}.png", (1600, 900), (60, 90, 120))
    # as far from the picture in the middle as the list allows, so nothing decodes it ahead, and it takes long
    Image.effect_noise((8000, 5000), 50).convert("RGB").save(d / "z.png", compress_level=1)
    conf = MINIMAL + "[view]\npicture_strip = false\n"
    b = k.start("crop", conf, d / "10.png")
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    pointer = k.pointer()
    has = lambda line, n0, t=2: wait_for(lambda: any(line in x for x in b.out[n0:]), t)  # noqa: E731

    def drag(*at):
        """A frame from one window point to the other with shift held: (its line of numbers, the words)."""
        n0 = len(b.out)
        s = Screen(k.drv)
        k.move(b, pointer, at[0], at[1])
        with k.kb.held("shift"):
            pointer.drag(s.x + at[0], s.y + at[1], s.x + at[2], s.y + at[3])
            wait_for(lambda: last(b, CROP_FRAME, n0), 2)
            drawing_stopped(b, 0.3, 5)
        m, w = last(b, CROP_FRAME, n0), last(b, CROP_LINE, n0)
        return [int(x) for x in m.groups()] if m else [0] * 8, w[1] if w else ""
    try:
        n0 = len(b.out)
        k.key("End")
        k.kb.tap("alt+c")  # no focus check between: the picture is there in a third of a second
        k.kb.tap("Escape")
        ended = has("crop wait ended", n0) and has("showing", n0, 15)
        drawing_stopped(b, 0.3, 5)
        check("crop: alt+c before the picture is decoded waits; Esc ends the wait, and no crop starts (T-508)",
              has("crop waits for the picture", n0) and ended and not last(b, CROP_ON, n0) and b.proc.poll() is None,
              [x for x in b.out[n0:] if " frame " not in x][-6:])
        k.stop(b)
        b = k.start("crop", conf, d / "10.png")
        wait_for(lambda: halves(b))
        n0 = len(b.out)
        k.key("End")
        k.kb.tap("alt+c")
        m = wait_for(lambda: last(b, CROP_ON, n0), 15)
        check("crop: left alone it starts by itself once the picture is there",
              has("crop waits for the picture", n0) and m and (m[1], m[2]) == ("8000", "5000"), b.out[n0:][-4:])
        k.key("Escape")
        k.key("Home")
        drawing_stopped(b, 0.3, 5)
        n0 = len(b.out)
        k.key("alt+c")
        check("crop: on a decoded picture it starts at once, its line says what to do",
              has("crop line: crop; drag a frame", n0), b.out[n0:][-3:])
        s0 = Screen(k.drv)
        (w, h, x, y, sx, sy, sw, sh), words = drag(300, 150, 900, 480)
        check(f"crop: the line has the size, the shape and the place ({words})",
              words == f"{w} x {h}; 16:9; at {x}, {y}", (w, h, x, y))
        z = max(1600 / s0.w, 900 / s0.h)  # the picture is fitted into the window
        want = (600 * z, 800 + (300 - s0.w / 2) * z, 450 + (150 - s0.h / 2) * z)
        check("crop: the frame goes from where the button went down to where it came up",
              all(abs(a - e) <= 2 for a, e in zip((w, x, y), want)), ((w, x, y), want))
        s = k.shot()
        third = [pixel(s, sx + sw * p, sy + sh * 0.5) for p in (1 / 3, 2 / 3)]
        beside, out = pixel(s, sx + sw * 0.4, sy + sh * 0.5), pixel(s, sx - 30, sy + sh * 0.5)
        lit = [max(pixel(s, sx + sw * p + i, sy + sh * 0.5)[0] for i in (-1, 0, 1)) - beside[0] for p in (1 / 3, 2 / 3)]
        check(f"crop: lines at the thirds, the rest of the picture dimmed ({lit} {beside} {out})",
              min(lit) >= 20 and out[0] < beside[0] - 15, third)
        k.key("Return")
        done = wait_for(lambda: Image.open(d / "00.png").size == (w, h), 5)
        check("crop: Enter writes a file of that size", done, Image.open(d / "00.png").size)
        drawing_stopped(b, 0.3, 5)
        k.key("u")
        check("crop: u brings the whole picture back", wait_for(lambda: Image.open(d / "00.png").size == (1600, 900), 5))
        k.stop(b)
        b = k.start("crop-plain", conf + "[edit]\ncrop_thirds = false\n", d / "00.png")
        wait_for(lambda: halves(b))
        k.key("alt+c")
        (w, h, x, y, sx, sy, sw, sh), _ = drag(300, 150, 900, 500)
        s = k.shot()
        row = {pixel(s, sx + sw * 0.2 + i, sy + sh * 0.6) for i in range(round(sw * 0.6))}
        check("crop: crop_thirds = false draws none", w > 600 and len(row) == 1, len(row))
    finally:
        pointer.close()
        for w in [x for x in k.started if x is b]:
            k.stop(w)


def lists(k):
    from PIL import Image  # noqa: PLC0415
    top = fresh(k.rig, "lists")
    pics, second, gone = top / "pics", top / "second", top / "gone"
    long = "z-name-" + "that-goes-on-" * 12 + "end"  # 170 letters: wider than the window
    for d, names in ((pics, ("a", "b", long)), (second, ("s",))):
        d.mkdir()
        for i, n in enumerate(names):
            exif = Image.Exif()
            exif.get_ifd(0x8769)[0x9003] = f"2026:10:07 14:32:0{i}"  # DateTimeOriginal
            Image.new("RGB", (900, 600), (70, 90, 60)).save(d / f"{n}.jpg", exif=exif.tobytes())
    b = k.start("lists", MINIMAL + "[view]\npicture_strip = false\n", pics)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    pointer = k.pointer()

    def has(line, n0, t=2):
        return wait_for(lambda: any(line in x for x in b.out[n0:]), t)

    def listed(n0, title):
        """The list `title` as last said since `n0`: [(key, words, (x, y, w, h))] and the line below; the
        one the keyboard is on has a key with a `*` before it."""
        m = wait_for(lambda: last(b, LIST, n0), 3)
        if not m or m[1] != title:
            return [], ""
        *lines, below = m[2].split(" | ")
        got = [LIST_LINE.match(x) for x in lines]
        return [(g[1], g[2], tuple(int(v) for v in g.groups()[2:])) for g in got], below

    def click(at):
        s = Screen(k.drv)
        x, y, w, h = at
        k.move(b, pointer, x + w / 2, y + h / 2)
        pointer.move_to(s.x + x + w // 2, s.y + y + h // 2)
        pointer.click()

    def exported():
        out = pics / "export"
        return sorted(f.name for f in out.iterdir() if not f.name.startswith(".")) if out.is_dir() else []

    def plate_ends(s):
        """The accent letters of the rename plate at the bottom left: (leftmost, rightmost) x, or None."""
        xs = [x for x in range(s.w) for y in range(s.h - 60, s.h - 12, 3) if near(pixel(s, x, y), ACCENT, 40)]
        return (min(xs), max(xs)) if xs else None
    try:
        n0 = len(b.out)
        k.key("alt+x")
        rows, below = listed(n0, "Copy in another format")
        check(f"lists: alt+x lists five formats, each with its key and a phrase ({[r[0] for r in rows]})",
              [r[0] for r in rows] == ["*j", "p", "w", "W", "a"] and all(len(r[1].split("; ")[1]) > 8 for r in rows), rows)
        check(f"lists: it says how many and where to, and no line at the bottom says it again ({below})",
              below == "1 picture into export/, beside it" and not has("convert to:", n0, 0.1), b.out[n0:][-3:])
        k.key("Down")
        k.key("Return")
        check("lists: down and Enter write the second, a PNG", wait_for(lambda: exported() == ["a.png"], 5), exported())
        drawing_stopped(b, 0.3, 5)
        n0 = len(b.out)
        k.key("alt+x")
        rows, _ = listed(n0, "Copy in another format")
        click(rows[2][2])
        check("lists: a click on the third writes a WebP", wait_for(lambda: exported() == ["a.png", "a.webp"], 5), exported())
        drawing_stopped(b, 0.3, 5)
        k.key("alt+x")
        k.key("j")
        check("lists: j writes a JPEG", wait_for(lambda: exported() == ["a.jpg", "a.png", "a.webp"], 5), exported())
        drawing_stopped(b, 0.3, 5)

        n0 = len(b.out)
        k.key("F2")
        said = "blik: rename line a.jpg | [20261007_143200_]a.jpg | Enter renames 1 picture | "
        check("lists: F2 says the old name, the new one with what is added, and what Enter does", has(said, n0, 3),
              b.out[n0:][-3:])
        drawing_stopped(b, 0.3, 5)
        ends = plate_ends(k.shot())
        check(f"lists: the added part is in the accent ({ends})", ends and ends[0] < 40 and 90 < ends[1] - ends[0] < 160)
        k.key("Escape")
        has("rename cancelled", n0)
        n0 = len(b.out)
        k.key("Return")  # the grid
        wait_for(lambda: last(b, LAYOUT, n0), 3)
        k.key("F2")
        has(said, n0, 3)
        drawing_stopped(b, 0.3, 5)
        grid = plate_ends(k.shot())
        check(f"lists: the same plate over the grid ({grid})", grid == ends)
        k.key("Escape")
        has("rename cancelled", n0)
        k.key("Return")
        k.key("End")
        drawing_stopped(b, 0.3, 5)
        n0 = len(b.out)
        k.key("F2")
        has("blik: rename line ", n0, 3)
        drawing_stopped(b, 0.3, 5)
        s = k.shot()
        right = [x for x in range(s.w) for y in range(s.h - 60, s.h - 12, 2) if min(pixel(s, x, y)) > 190]
        check(f"lists: a name longer than the window leaves the keys their place (words to {max(right, default=0)} of {s.w})",
              right and s.w - 60 < max(right) < s.w - 14)
        k.key("Return")
        check("lists: Enter renames it", wait_for(lambda: (pics / f"20261007_143202_{long}.jpg").exists(), 3),
              b.out[n0:][-3:])
        k.stop(b)

        # b's folder is put in front of these by its start
        b = k.start("lists-r", MINIMAL + "[view]\npicture_strip = false\n", pics, before=lambda env: recent(env, [second, gone]))
        wait_for(lambda: halves(b))
        n0 = len(b.out)
        k.key("ctrl+r")
        rows, below = listed(n0, "Recent folders")
        names = [(key, words.split("; ")[0], words.split("; ")[2]) for key, words, _ in rows]
        check("lists: the recent folders by name, the gone one says so",
              names == [("*1", "pics", ""), ("2", "second", ""), ("3", "gone", "not there now")], names)
        n1 = len(b.out)
        k.key("3")
        drawing_stopped(b, 0.3, 5)
        k.key("2")
        opened = has("/s.jpg (1/1)", n1, 5)
        check("lists: 3 opens nothing (it is gone), 2 opens its folder at once", opened, b.out[n1:][-4:])
        drawing_stopped(b, 0.3, 5)
        n0 = len(b.out)
        k.key("ctrl+r")
        rows, _ = listed(n0, "Recent folders")
        check("lists: the opened one is first now", [r[1].split("; ")[0] for r in rows] == ["second", "pics", "gone"], rows)
        click(rows[1][2])
        check("lists: a click opens a folder", has(f"showing {pics}/", n0, 5), b.out[n0:][-4:])
    finally:
        pointer.close()
        for w in [x for x in k.started if x is b]:
            k.stop(w)


def recent(env, dirs):
    """blik's recent folders in `env`, before it starts."""
    state = Path(env["XDG_STATE_HOME"]) / "blik"
    state.mkdir(parents=True, exist_ok=True)
    (state / "recent.toml").write_text("dirs = [" + ", ".join(f'"{d}"' for d in dirs) + "]\n")


def menus(k):
    top = fresh(k.rig, "menus")
    pics, keep, other = top / "pics", top / "_keep", top / "_other"
    for d in (pics, keep, other):
        d.mkdir()
    for i, n in enumerate("abcdef"):
        picture(pics / f"{n}.png", (900, 600), (40 * i, 60, 200 - 30 * i))
    conf = MINIMAL + f"[view]\npicture_strip = false\nslideshow_secs = 1\n[cull]\narm_on_start = true\n[targets]\n1 = \"{keep}\"\n"
    b = k.start("menus", conf, pics)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    pointer = k.pointer()

    def has(line, n0, t=2):
        return wait_for(lambda: any(line in x for x in b.out[n0:]), t)

    def rows(n0, what="menu", want=None):
        """The menu as last drawn since `n0`, once it stands (and holds a row starting with `want`):
        its place and {words: (x, y, w, h)}, a greyed row's words end with " off"."""
        def got():
            m = last(b, MENU, n0)
            return m if m and m[1] == what and (want is None or f"{want}" in m[6]) else None
        m = wait_for(got, 3)
        if not m:
            return (0, 0, 0, 0), {}
        drawing_stopped(b, 0.15, 3)
        m = last(b, MENU, n0)
        out = {}
        for part in m[6].split("; "):
            words, at = part.rsplit(" at ", 1)
            at, _, off = at.partition(" ")
            out[words + (" off" if off else "")] = tuple(map(int, at.split(",")))
        return tuple(int(m[i]) for i in (2, 3, 4, 5)), out

    def shown():
        m = next((m for x in reversed(b.out) if (m := re.match(r"blik: showing .*?(\w+)\.png \((\d+/\d+)\)", x))), None)
        return m.groups() if m else ("", "")

    def right(x, y, ctrl=True):
        k.move(b, pointer, x, y)
        if ctrl:
            with k.kb.held("ctrl"):
                pointer.click("right")
        else:
            pointer.click("right")

    def click(at):
        x, y, w, h = at
        k.move(b, pointer, x + w / 2, y + h / 2)
        pointer.click()
    try:
        n0 = len(b.out)
        k.key("Right")
        has("showing", n0)
        n0 = len(b.out)
        right(300, 300, ctrl=False)
        check("menus: with click_navigates a right click is still the previous picture, no menu (T-507)",
              has("a.png (1/6)", n0) and not last(b, MENU, n0), b.out[n0:])
        n0 = len(b.out)
        right(300, 300)
        (x, y, w, h), at = rows(n0)
        want = ["Next", "Previous", "Mark", "Move to", "Copy to", "Edit", "Copy the picture", "Open with...", "Information",
                "Move to the trash"]
        check("menus: ctrl + right click opens the menu at the pointer, its ten rows in order, and steps nowhere",
              list(at) == want and abs(x - 300) <= 2 and abs(y - 300) <= 2 and not has("showing", n0, 0.1), (x, y, w, h, list(at)))
        s = k.shot()
        rx, ry, rw, rh = at["Move to the trash"]
        amber = sum(near(pixel(s, i, j), ALERT, 40) for i in range(rx, rx + rw) for j in range(ry, ry + rh))
        check(f"menus: its trash row is in the alert colour ({amber} px)", amber >= 10)
        n0 = len(b.out)
        k.move(b, pointer, 900, 200)
        pointer.click()
        check("menus: a left click beside it closes it and is no step", has("menu closed", n0) and not has("showing", n0, 0.3),
              b.out[n0:])
        n0 = len(b.out)
        right(300, 300)
        _, at = rows(n0)
        k.key("Escape")
        check("menus: Esc closes it and quits nothing", has("menu closed", n0) and b.proc.poll() is None, b.out[n0:][-3:])

        # the submenu names the folder of a target; an unset one is no row
        n0 = len(b.out)
        right(1100, 600)
        (x, y, w, h), at = rows(n0)
        check("menus: near the window's corner it stays whole inside the window", x >= 0 and y >= 0 and x + w <= 1280 and y + h <= 720,
              (x, y, w, h))
        n0 = len(b.out)
        mx, my, mw, mh = at.get("Move to", (0, 0, 0, 0))
        k.move(b, pointer, mx + mw / 2, my + mh / 2)
        _, at = rows(n0, want="1  _keep")
        check("menus: Move to lists the set target by its folder's name, then Choose a folder...",
              "1  _keep" in at and "Choose a folder..." in at and not any("no target" in t for t in at), list(at))
        n0 = len(b.out)
        click(at.get("1  _keep", (0, 0, 0, 0)))
        check("menus: that row moves the picture there", wait_for(lambda: (keep / "a.png").exists(), 3) and has("b.png (1/5)", n0),
              b.out[n0:])

        # a slideshow's step takes the menu away: a row never acts on a picture that was not clicked
        n0 = len(b.out)
        k.key("s")
        right(300, 300)
        check("menus: a slideshow's step closes the menu", has("menu closed: another picture", n0, 4), b.out[n0:][-4:])
        k.key("s")
        drawing_stopped(b, 0.3, 5)

        # Choose a folder...
        n0 = len(b.out)
        name = shown()[0]
        right(300, 300)
        _, at = rows(n0)
        mx, my, mw, mh = at.get("Move to", (0, 0, 0, 0))
        n0 = len(b.out)
        k.move(b, pointer, mx + mw / 2, my + mh / 2)
        _, at = rows(n0, want="Choose a folder...")
        n0 = len(b.out)
        click(at.get("Choose a folder...", (0, 0, 0, 0)))
        ready = has("dialog 'Move to a folder'", n0) and has("dialog path line ready", n0)
        frames_after(b, len(b.out), 2, 1.2)
        k.key("ctrl+a")
        for ch in str(other):
            k.key({"/": "slash", "-": "minus", "_": "shift+minus", ".": "period"}.get(ch, f"shift+{ch.lower()}" if ch.isupper() else ch))
        k.key("Return")
        drawing_stopped(b, 0.3, 3)
        k.key("Return")
        check(f"menus: Choose a folder... asks for one and moves {name}.png there", ready and
              wait_for(lambda: (other / f"{name}.png").exists(), 3), [x for x in b.out[n0:] if "frame ms" not in x][-6:])
        k.key("u")
        check("menus: u brings it back", wait_for(lambda: (pics / f"{name}.png").exists(), 3), b.out[-3:])

        # the grid: a right click still marks; ctrl + right click opens the menu, for the marked ones when there are any
        n0 = len(b.out)
        k.key("Return")
        cells = wait_for(lambda: grid_places(b.out[n0:]))
        mid = lambda i: (cells[i][0] + cells[i][2] // 2, cells[i][1] + cells[i][3] // 2)  # noqa: E731
        n0 = len(b.out)
        right(*mid(1), ctrl=False)
        check("menus: in the grid a right click marks, no menu", has("marked 1", n0) and not last(b, MENU, n0), b.out[n0:][-3:])
        n0 = len(b.out)
        right(*mid(3))
        _, at = rows(n0)
        check("menus: ctrl + right click on another cell: Open first, and the move says it takes the marked one",
              list(at)[:2] == ["Open", "Mark"] and "Move the 1 marked to" in at and "Move the 1 marked to the trash" in at
              and not has("blik: marked ", n0, 0.1), list(at))
        n0 = len(b.out)
        click(at.get("Open", (0, 0, 0, 0)))
        check("menus: Open shows that picture", wait_for(lambda: shown()[1] == "4/5", 3), b.out[n0:][-3:])

        # the tree's menu, on the row of the open folder once the tree knows that nothing is below it
        n0 = len(b.out)
        k.key("t")

        def open_row():
            got = [m for x in b.out[n0:] if (m := TREE_ROW.match(x)) and m[10] == "pics"]
            return got[-1] if got and got[-1][6] == "none" else None
        row = wait_for(open_row)
        n0, at = len(b.out), {}
        if row:
            x, y, w, h = map(int, row.groups()[:4])
            right(x + w // 2, y + h // 2, ctrl=False)
            _, at = rows(n0, "tree menu")
        want = ["Open", "Open with its folders", "1  now _keep", *"23456789", "New folder..."]
        check("menus: the tree's menu has the nine targets as rows of its own, each with the folder it holds; no Expand, nothing is below",
              list(at) == want, list(at))
        n0 = len(b.out)
        click(at.get("4", (0, 0, 0, 0)))
        check("menus: a row sets that target", has("target 4 = ", n0), b.out[n0:][-4:])
        k.stop(b)

        b = k.start("menus-free", MINIMAL + "[mouse]\nclick_navigates = false\n", pics)
        wait_for(lambda: halves(b))
        drawing_stopped(b, 0.3, 5)
        n0 = len(b.out)
        right(300, 300, ctrl=False)
        _, at = rows(n0)
        check("menus: with click_navigates = false a plain right click opens it; no target set leaves only Choose a folder...",
              "Next" in at, b.out[n0:][-3:])
        n0 = len(b.out)
        click(at.get("Information", (0, 0, 0, 0)))
        check("menus: Information shows the i panel", wait_for(lambda: last(b, INFO, n0), 3), b.out[n0:][-3:])
    finally:
        pointer.close()
        for w in [x for x in k.started if x is b]:
            k.stop(w)


def menu_of(b, n0, title):
    """The menu bar's `title` ("titles": the bar itself) as last drawn since `n0`: {words: (x, y, w, h)}, a grey row's
    words end with " off"; empty when it is not there."""
    m = next((m for x in reversed(b.out[n0:]) if (m := MENU.match(x)) and m[1] == f"menu {title}"), None)
    out = {}
    for part in m[6].split("; ") if m else ():
        words, at = part.rsplit(" at ", 1)
        at, _, off = at.partition(" ")
        out[words + (" off" if off else "")] = tuple(map(int, at.split(",")))
    return out


HEADING = re.compile(r"(Name|Type|Pixels|Size|Date|Rating)(?: (up|down))? (-?\d+),(-?\d+),(\d+),(\d+)$")


def headings(b, n0=0):
    """{heading: (sorted, x, y, w, h)} as last said since line `n0`; `sorted` is "up", "down" or None."""
    said = next((x for x in reversed(b.out[n0:]) if x.startswith("blik: details headings: ")), None)
    each = [HEADING.match(x) for x in said.split(": ", 2)[2].split("; ")] if said else []
    return {m[1]: (m[2], *map(int, m.groups()[2:])) for m in each}


def details(b, n0=0):
    """The details list's lines on screen as last said since line `n0`, each a list of its columns' words."""
    said = next((x for x in reversed(b.out[n0:]) if x.startswith("blik: details from ")), None)
    return [x.split(" | ") for x in said.split(": ", 2)[2].split(" / ")] if said else []


def views(k):
    import random  # noqa: PLC0415
    from PIL import Image  # noqa: PLC0415
    d = fresh(k.rig, "views")
    # by name a-2, a-10, b, clip; by pixels a-10, a-2, clip, b; by size a-10, a-2 (noise of fewer pixels), then the rest
    rng = random.Random(1)
    for name, size in (("a-2.png", (300, 300)), ("a-10.png", (600, 400))):
        Image.frombytes("RGB", size, rng.randbytes(size[0] * size[1] * 3)).save(d / name)
    picture(d / "b.jpg", (120, 200), (60, 160, 90))
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=d=1:s=320x240:r=5", "-pix_fmt", "yuv420p",
                    str(d / "clip.mp4")], check=True, timeout=60)
    for f, stars in (("a-2.png", 2), ("b.jpg", 5)):
        (d / f"{f}.xmp").write_text(
            '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description '
            f'xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="{stars}"/></rdf:RDF></x:xmpmeta>')
    toolbar = '[ui]\nchrome = "toolbar"\n'
    b = k.start("views", toolbar, "--grid", d)
    pointer = k.pointer()

    def bar(n0=0):
        return {m[1]: tuple(map(int, m.groups()[1:])) for x in b.out[n0:] if (m := TOOL.match(x))}

    def said(words, n0=0, t=3):
        return wait_for(lambda: any(x.startswith(words) for x in b.out[n0:]), t)

    def click(place):
        x, y, w, h = place
        n0 = len(b.out)
        k.move(b, pointer, x + w / 2, y + h / 2)
        pointer.click()
        return n0

    def order(n0, *want):
        """The list's names came to stand in this order after line `n0`."""
        got = lambda: [x[0] for x in details(b, n0)]  # noqa: E731
        return bool(wait_for(lambda: got() == list(want), 5)), got()
    try:
        tools = wait_for(lambda: (lambda t: t if "help" in t else None)(bar())) or {}
        drawing_stopped(b, 0.3, 5)
        k.keep("views-grid")
        ways, kinds = ["view_picture", "view_grid", "view_rows", "view_details"], ["filter_any_kind", "filter_pictures", "filter_videos"]
        check("views: the selector's four buttons begin the bar, the switch is there with pictures and a video in the folder",
              list(tools)[:4] == ways and all(x in tools for x in kinds), list(tools))
        n0 = click(tools["view_rows"])
        check("views: a click on Rows shows rows", said("blik: view rows", n0), b.out[n0:][-3:])
        drawing_stopped(b, 0.3, 5)
        wide = {i: p[2] for i, p in grid_places(b.out[n0:]).items()}
        check("views: and each picture has its own shape there", len(set(wide.values())) > 1, wide)
        k.keep("views-rows")

        n0 = click(tools["view_details"])
        check("views: a click on Details shows the list", said("blik: view details", n0), b.out[n0:][-3:])
        full = lambda: (lambda x: x if len(x) == 4 and all(y[2] and y[3] for y in x) else None)(details(b, n0))  # noqa: E731
        lines = wait_for(full, 5) or details(b, n0)
        drawing_stopped(b, 0.3, 5)
        k.keep("views-details")
        want = [["a-2.png", "PNG", "300 x 300"], ["a-10.png", "PNG", "600 x 400"], ["b.jpg", "JPG", "120 x 200"], ["clip.mp4", "MP4", "320 x 240"]]
        check("details: a line a file with its name, type and pixels", [x[:3] for x in lines] == want, lines)
        stars = lambda: [x[5] for x in details(b, n0) if len(x) == 6]  # noqa: E731
        check("details: and its rating", wait_for(lambda: stars() == ["2", "", "5", ""], 5), stars())
        heads = headings(b, n0)
        places = grid_places(b.out[n0:])
        check("details: six headings, the list by name from its first", list(heads) == ["Name", "Type", "Pixels", "Size", "Date", "Rating"]
              and [h for h, x in heads.items() if x[0]] == ["Name"] and heads["Name"][0] == "up", heads)
        end = heads["Rating"][1] + heads["Rating"][3]
        line = places.get(0, (0, 0, 0, 0))
        check("details: the headings end where the lines do and stand right above the first",
              abs(end - (line[0] + line[2])) <= 1 and abs(heads["Name"][2] + heads["Name"][4] - line[1]) <= 1, (heads, line))

        def sort(name):
            return click(headings(b)[name][1:])
        n0 = sort("Pixels")
        ok, got = order(n0, "a-10.png", "a-2.png", "clip.mp4", "b.jpg")
        check("details: a click on Pixels: the most first", ok and wait_for(lambda: headings(b, n0).get("Pixels", (0,))[0] == "down"), (got, headings(b, n0)))
        n0 = sort("Pixels")
        ok, got = order(n0, "b.jpg", "clip.mp4", "a-2.png", "a-10.png")
        check("details: a second click turns it round", ok and wait_for(lambda: headings(b, n0).get("Pixels", (0,))[0] == "up"), (got, headings(b, n0)))
        n0 = sort("Size")
        sizes = sorted(("a-2.png", "a-10.png", "b.jpg", "clip.mp4"), key=lambda f: -(d / f).stat().st_size)
        ok, got = order(n0, *sizes)
        check("details: Size: the largest first", ok, (got, sizes))
        n0 = sort("Rating")
        ok, got = order(n0, "b.jpg", "a-2.png", "a-10.png", "clip.mp4")
        check("details: Rating: the best first, the unrated at the end", ok, got)
        n0 = sort("Rating")
        ok, got = order(n0, "a-2.png", "b.jpg", "a-10.png", "clip.mp4")
        check("details: turned round the unrated stay at the end", ok, got)
        n0 = sort("Type")
        ok, got = order(n0, "b.jpg", "clip.mp4", "a-2.png", "a-10.png")
        check("details: Type", ok, got)
        n0 = sort("Name")
        ok, got = order(n0, "a-2.png", "a-10.png", "b.jpg", "clip.mp4")
        check("details: Name, 2 before 10", ok, got)
        n0 = sort("Name")
        ok, got = order(n0, "clip.mp4", "b.jpg", "a-10.png", "a-2.png")
        check("details: and from the last", ok, got)
        n0 = sort("Name")
        order(n0, "a-2.png", "a-10.png", "b.jpg", "clip.mp4")

        n0 = click(tools["filter_videos"])
        ok, got = order(n0, "clip.mp4")
        check("views: the switch on videos leaves the video", ok, got)
        drawing_stopped(b, 0.3, 5)
        k.keep("views-videos")
        n0 = click(bar()["filter_pictures"])
        ok, got = order(n0, "a-2.png", "a-10.png", "b.jpg")
        check("views: on pictures the pictures", ok, got)
        n0 = click(bar()["filter_any_kind"])
        ok, got = order(n0, "a-2.png", "a-10.png", "b.jpg", "clip.mp4")
        check("views: on all everything", ok, got)

        drawing_stopped(b, 0.3, 5)
        x, y, w, h = grid_places(b.out)[1]
        n0 = len(b.out)
        k.move(b, pointer, x + 200, y + h / 2)
        pointer.click()
        check("details: a click on a line goes to its file", wait_for(lambda: "2 of 4" in (line_of(b, n0) or ())), line_of(b))
        k.key("m")
        wait_for(lambda: "1 marked" in " ".join(line_of(b, n0) or ()))
        drawing_stopped(b, 0.3, 5)
        s = k.shot()
        check("details: the marked line has the mark's strip, its neighbour none",
              near(pixel(s, x + 1, y + 6), MARK, 6) and not near(pixel(s, x + 1, y + h + 6), MARK, 40), (pixel(s, x + 1, y + 6), pixel(s, x + 1, y + h + 6)))
        k.keep("views-marked")
        n0 = len(b.out)
        k.key("equal")
        check("details: + makes the lines higher", said("blik: grid cell 76 px", n0), b.out[n0:][-3:])
        n0 = len(b.out)
        k.key("Return")
        check("views: Enter goes to the picture", wait_for(lambda: halves(b, n0)), b.out[n0:][-3:])
        drawing_stopped(b, 0.3, 5)
        k.keep("views-picture")
        n0 = len(b.out)
        k.key("Return")
        check("views: and back to the list", said("blik: grid on", n0) and not said("blik: view", n0, 0.2), b.out[n0:][-3:])

        n0 = len(b.out)
        k.mode(700, 500)
        drawing_stopped(b, 0.3, 5)
        pointer.close()
        pointer = k.pointer()  # it is told the screen's size when it is made
        low = bar(n0)
        check("views: a narrow window has one button for the views", "views" in low and "view_grid" not in low, list(low))
        out = {n: p for n, p in low.items() if p[0] < 0 or p[0] + p[2] > 700}
        check("views: every button is in the narrow window, in two rows", {"undo", "trash", "help"} <= set(low) and not out
              and len({p[1] // 20 for p in low.values()}) == 2, low)
        check("details: and fewer columns, the name and the size among them", {"Name", "Size"} <= set(headings(b, n0)) and "Type" not in headings(b, n0), headings(b, n0))
        k.keep("views-narrow")
        n0 = click(low.get("views", (0, 0, 0, 0)))
        rows = wait_for(lambda: menu_of(b, n0, "views"), 3) or {}
        drawing_stopped(b, 0.3, 5)
        k.keep("views-narrow-open")
        check("views: a click on it opens the four views", list(rows) == ["Picture", "Grid", "Rows", "Details"], rows)
        n0 = click(rows["Grid"])
        check("views: a click on Grid shows the grid", said("blik: view folder", n0), b.out[n0:][-3:])
        n0 = len(b.out)
        k.mode(1280, 720)
        drawing_stopped(b, 0.3, 5)
        pointer.close()
        pointer = k.pointer()
        n0 = click(bar(n0).get("view_details", tools["view_details"]))
        check("views: and wide again, Details", said("blik: view details", n0), b.out[n0:][-3:])
        k.key("q")
        check("views: blik ends", wait_for(lambda: b.proc.poll() is not None, 5))
    finally:
        pointer.close()
    k.stop(b)

    b = k.start("views", toolbar, "--grid", d, fresh=False)
    check("views: a new start has the view picked last", wait_for(lambda: details(b)), b.out[-3:])
    k.stop(b)
    b = k.start("views", toolbar + '[grid]\nshape = "rows"\n', "--grid", d, fresh=False)
    wait_for(lambda: grid_places(b.out))
    drawing_stopped(b, 0.3, 5)
    check("views: a line in the config goes before it", grid_places(b.out) and not details(b), b.out[-3:])
    k.stop(b)


def modebars(k):
    d = fresh(k.rig, "modebars")
    inks = [(200, 40, 40), (40, 160, 60), (50, 80, 200), (200, 180, 40), (150, 60, 170), (40, 170, 170)]
    for i, rgb in enumerate(inks):
        picture(d / f"{i + 1}.png", (600, 400), rgb)
    b = k.start("modebars", '[ui]\nchrome = "toolbar"\n[collage]\ncount = 4\n', d)
    pointer = k.pointer()

    def bar(n0=0):
        """The buttons of the toolbar said last since line `n0`."""
        at = next((i for i in reversed(range(n0, len(b.out))) if b.out[i].startswith("blik: chrome toolbar: ")), None)
        return {} if at is None else {m[1]: tuple(map(int, m.groups()[1:])) for x in b.out[at:] if (m := TOOL.match(x))}

    def button(name):
        return bar().get(name, (0, 0, 0, 0))

    def over(name):
        x, y, w, h = button(name)
        k.move(b, pointer, x + w / 2, y + h / 2)

    def click(name):
        n0 = len(b.out)
        over(name)
        pointer.click()
        ok = wait_for(lambda: f"blik: chrome picked {name}" in b.out[n0:], 3)
        drawing_stopped(b, 0.15, 5)
        return ok

    def inside(tools, w):
        return all(x >= 0 and x + bw <= w for x, _, bw, _ in tools.values())
    compare = ["compare", "compare_swap", "compare_blink", "compare_flip", "compare_link", "compare_pin", "compare_unpin",
               "prev", "next", "undo", "trash", "toggle_info", "help"]
    collage = ["collage", "collage_layout_justified", "collage_layout_grid", "collage_layout_masonry", "collage_layout_featured",
               "collage_fewer", "collage_more", "collage_page_prev", "collage_page_next", "toggle_slideshow", "collage_slideshow_mode",
               "toggle_info", "help"]
    try:
        wait_for(lambda: "help" in bar())
        drawing_stopped(b, 0.15, 5)
        own = list(bar())
        k.key("d")
        wait_for(lambda: list(bar()) == compare, 3)
        drawing_stopped(b, 0.15, 5)
        k.keep("bar-compare")
        check("modebars: compare has its own thirteen buttons, all in the window", list(bar()) == compare and inside(bar(), 1280), bar())
        middle = lambda i: near(pixel(k.shot(), 320 if i == 0 else 960, 360), inks[0], 6)  # noqa: E731
        sides = (middle(0), middle(1))
        check("modebars: the reference is on one side", sides in ((True, False), (False, True)), sides)
        other = 1 if sides[0] else 0
        n0 = len(b.out)
        over("compare_blink")
        with pointer.held():
            wait_for(lambda: "blik: compare: the other one held" in b.out[n0:], 3)
            drawing_stopped(b, 0.15, 5)
            k.keep("bar-compare-held")
            check("modebars: while the button is held the reference is in the other place too", middle(other))
            n0 = len(b.out)
        wait_for(lambda: "blik: compare: the other one let go" in b.out[n0:], 3)
        drawing_stopped(b, 0.15, 5)
        check("modebars: let go, and the picture is back", not middle(other))
        ok = click("compare_swap")
        check("modebars: swap swaps the pictures", ok and middle(other), b.out[-3:])
        click("compare_swap")
        ok = click("compare_flip")
        s = k.shot()
        rows = [near(pixel(s, 640, y), inks[0], 6) for y in (180, 520)]
        check("modebars: stacked puts them over each other", ok and rows[0] != rows[1], rows)
        k.keep("bar-compare-stacked")
        click("compare_flip")
        n0 = len(b.out)
        ok = click("compare_pin")
        s = k.shot()
        seen = {i for i, rgb in enumerate(inks) for x in range(40, 1280, 40) if near(pixel(s, x, 300), rgb, 6)}
        check("modebars: keep as a pane makes a third", ok and len(seen) == 3, seen)
        k.mode(700, 500)
        drawing_stopped(b, 0.15, 5)
        k.keep("bar-compare-narrow")
        check("modebars: in a narrow window the words go and every button is in it", list(bar()) == compare and inside(bar(), 700)
              and bar()["compare_blink"][2] < 40 and len({y // 20 for _, y, _, _ in bar().values()}) == 1, bar())
        k.mode(1280, 720)
        drawing_stopped(b, 0.15, 5)
        pointer.close()
        pointer = k.pointer()  # it is told the screen's size when it is made
        ok = click("compare")
        check("modebars: done closes compare and the picture's buttons are back", ok and list(bar()) == own, list(bar()))

        k.key("w")
        wait_for(lambda: list(bar()) == collage, 3)
        drawing_stopped(b, 0.15, 5)
        k.keep("bar-collage")
        check("modebars: the collage has its own thirteen, all in the window", list(bar()) == collage and inside(bar(), 1280), bar())
        ok = click("collage_layout_featured")
        check("modebars: one large", ok and "blik: collage layout featured" in b.out, b.out[-3:])
        k.keep("bar-collage-large")

        def shown():
            s = k.shot()
            seen = {pixel(s, x, y) for x in range(20, 1280, 30) for y in range(60, 700, 40)}
            return {i for i, rgb in enumerate(inks) if any(near(c, rgb, 6) for c in seen)}
        click("collage_layout_grid")
        check("modebars: four pictures", (now := shown()) == {0, 1, 2, 3}, now)
        now = None
        ok = click("collage_page_next")
        check("modebars: the next page has the last two", ok and (now := shown()) == {4, 5}, now)
        k.keep("bar-collage-page2")
        ok = click("collage_page_prev") and click("collage_fewer")
        check("modebars: one picture fewer", ok and (now := shown()) == {0, 1, 2}, now)
        ok = click("collage_more")
        check("modebars: and one more", ok and (now := shown()) == {0, 1, 2, 3}, now)
        ok = click("collage")
        check("modebars: done closes the collage and the picture's buttons are back", ok and list(bar()) == own, list(bar()))
    finally:
        pointer.close()
    k.stop(b)
    b = k.start("modebars-minimal", MINIMAL, d)
    drawing_stopped(b, 0.15, 5)
    for key in ("d", "d", "w"):
        k.key(key)
        drawing_stopped(b, 0.15, 5)
    check("modebars: minimal has no bar in compare or the collage", not any(TOOL.match(x) for x in b.out), [x for x in b.out if TOOL.match(x)][:2])
    k.stop(b)


def cats(k):
    d = fresh(k.rig, "cats")
    picture(d / "1.png", (600, 400), (200, 40, 40))
    row = re.compile(r"blik: first-run: (?:icon )?([\w-]+) at (-?\d+),(-?\d+),(\d+),(\d+)$")
    entry = "[Desktop Entry]\nType=Application\nName=blik\nExec=blik %F\nIcon=blik\nMimeType=image/png;\n"

    def begin(name, package=True, fresh=True, asked=True):
        """blik with no config file of its own, and with or without a package's menu entry."""
        env = k.rig.env_for(f"blik-look-{name}", fresh=fresh)
        shared = Path(env["HOME"]) / "usr-share"
        (shared / "applications").mkdir(parents=True, exist_ok=True)
        if package:
            (shared / "applications" / "blik.desktop").write_text(entry)
        env["XDG_DATA_DIRS"] = str(shared)
        b = Blik(env, str(d))
        k.started.append(b)
        wait_for(lambda: any(FRAME_MS.match(x) for x in b.out))
        wait_for(k.focused)
        if asked:
            wait_for(lambda: any(row.match(x) for x in b.out))
        drawing_stopped(b, 0.3, 5)
        return b, Path(env["XDG_DATA_HOME"]) / "applications" / "blik.desktop", Path(env["XDG_CONFIG_HOME"]) / "blik" / "config.toml"

    def rows(b):
        return {m[1]: tuple(map(int, m.groups()[1:])) for x in b.out if (m := row.match(x))}

    def said(b, text, n0=0):
        return wait_for(lambda: any(x.startswith(text) for x in b.out[n0:]), 3)
    names = ["minimal", "menus", "toolbar", "full", "blik", "blik-wink", "blik-one-eye"]
    b, own, conf = begin("cats")
    k.keep("cats")
    at = rows(b)
    check("cats: the question has four rows and three cats, all in the window",
          list(at) == names and all(x >= 0 and y >= 0 and x + w <= 1280 and y + h <= 720 for x, y, w, h in at.values()), at)
    pointer = k.pointer()
    try:
        x, y, w, h = at["blik"]

        def cat():
            s = k.shot()
            return s.img.crop((s.x + x + 24, s.y + y + 6, s.x + x + w - 24, s.y + y + 78)).tobytes()
        k.move(b, pointer, x + w / 2, y + h / 2)
        drawing_stopped(b, 0.3, 5)
        still = cat()
        n0 = len(b.out)
        pointer.click()
        winked = wait_for(lambda: cat() != still, 2)
        check("cats: a click makes the first one wink", winked and said(b, "blik: first-run: the cat winks", n0))
        check("cats: and its eye opens again", wait_for(lambda: cat() == still, 2))
        k.key("3")
        k.key("6")
        said(b, "blik: first-run: showing icon blik-wink")
        drawing_stopped(b, 0.3, 5)
        k.keep("cats-picked")
        check("cats: nothing is written before the answer", not own.exists() and not conf.exists())
        k.key("Return")
        ok = said(b, "blik: icon blik-wink written to ") and said(b, "blik: first-run: chrome toolbar written")
        text = own.read_text() if own.exists() else ""
        check("cats: Enter writes the bars, and a menu entry with the cat that winks",
              ok and "\nIcon=blik-wink\n" in text and "\nMimeType=image/png;\n" in text and conf.exists(), text)
        kinds = own.with_name("mimeinfo.cache")
        check("cats: and the list that keeps blik under Open with", kinds.exists() and "image/png=blik.desktop;" in kinds.read_text())
    finally:
        pointer.close()
    k.stop(b)
    b, own, conf = begin("cats", fresh=False, asked=False)
    check("cats: the next start does not ask", not rows(b))
    k.stop(b)
    b, own, conf = begin("cats-esc")
    k.key("6")
    k.key("Escape")
    check("cats: Esc leaves the icon as it is", said(b, "blik: first-run: chrome minimal written") and not own.exists())
    k.stop(b)
    b, own, conf = begin("cats-none", package=False)
    k.key("6")
    k.key("Return")
    check("cats: without a menu entry the icon is not asked", list(rows(b)) == names[:4]
          and said(b, "blik: first-run: chrome ") and not own.exists(), rows(b))
    k.stop(b)
    k.mode(640, 400)
    b, own, conf = begin("cats-low")
    k.keep("cats-low")
    k.key("Return")
    check("cats: in a low window too", said(b, "blik: first-run: chrome minimal written"))
    k.stop(b)
    k.mode(1280, 720)


def line_of(b, n0=0):
    """The words of the line below the grid, as last said since line `n0`."""
    return next((x[len("blik: grid line: "):].split(" | ") for x in reversed(b.out[n0:]) if x.startswith("blik: grid line: ")), None)


def menubar(k):
    """The menu bar (T-611): every action in it by a click, grey where it cannot act."""
    d = fresh(k.rig, "menubar")
    for i, n in enumerate("abc"):
        picture(d / f"{n}.png", (900, 600), (60 * i, 60, 160))
    b = k.start("menubar", '[ui]\nchrome = "menus"\n', d)
    wait_for(lambda: halves(b))
    drawing_stopped(b, 0.3, 5)
    titles = menu_of(b, 0, "titles")
    pointer = k.pointer()

    def at(place, click=True):
        x, y, w, h = place
        k.move(b, pointer, x + w / 2, y + h / 2)
        if click:
            pointer.click()

    def opened(title, sub=None, has=None):
        """The menu `title`, opened by a click, its submenu `sub` by the pointer on it, once it holds `has`."""
        n0 = len(b.out)
        at(titles[title])
        rows = wait_for(lambda: menu_of(b, n0, title), 3) or {}
        if sub:
            at(rows[sub], click=False)
            rows = wait_for(lambda: (lambda m: m if any(w.startswith(has) for w in m) else None)(menu_of(b, n0, title)), 3) or {}
        drawing_stopped(b, 0.15, 3)
        return menu_of(b, n0, title)
    try:
        check("menubar: six menus", list(titles) == ["File", "Edit", "View", "Go", "Tools", "Help"], list(titles))
        for title in titles:
            rows = opened(title)
            k.keep(f"menu-{title}")
            whole = all(x >= 0 and y >= 0 and x + w <= 1280 and y + h <= 720 for x, y, w, h in rows.values())
            tops = sorted((y, h) for _, y, _, h in rows.values())
            apart = all(y1 + h1 <= y2 for (y1, h1), (y2, _) in zip(tops, tops[1:]))
            check(f"menubar: {title} has its {len(rows)} rows whole in the window, none over another", rows and whole and apart, rows)
            k.key("Escape")
            drawing_stopped(b, 0.15, 3)
        rows = opened("Tools", "Compare", "Compare on")
        k.keep("menu-Tools-Compare")
        check("menubar: compare's rows are grey while it is off, only its switch acts",
              "Compare on / off" in rows and "Swap the pictures off" in rows, list(rows))
        n0 = len(b.out)
        at(rows.get("Swap the pictures off", (0, 0, 0, 0)))
        frames_after(b, n0, 2, 0.45)
        k.keep("menu-reason")
        check("menubar: a click on a grey row runs nothing", not any("chrome picked" in x for x in b.out[n0:]), b.out[n0:][-3:])
        at(rows["Compare on / off"])
        check("menubar: that row opens compare", wait_for(lambda: "blik: chrome picked compare" in b.out[n0:]), b.out[n0:][-3:])
        drawing_stopped(b, 0.3, 5)
        rows = opened("Tools", "Compare", "Compare on")
        check("menubar: in compare its rows act", "Swap the pictures" in rows, list(rows))
        n0 = len(b.out)
        at(rows.get("Swap the pictures", (0, 0, 0, 0)))
        check("menubar: and a click runs one", wait_for(lambda: "blik: chrome picked compare_swap" in b.out[n0:]), b.out[n0:][-3:])
        k.key("d")
        drawing_stopped(b, 0.3, 5)
        k.mode(800, 400)
        drawing_stopped(b, 0.3, 5)
        pointer.close()
        pointer = k.pointer()  # it is told the screen's size when it is made
        rows = opened("View")
        last_row = lambda m: next(((x, y, w, h) for t, (x, y, w, h) in m.items() if t == "Bars"), (0, 0, 0, 999))  # noqa: E731
        under = last_row(rows)[1]
        n0 = len(b.out)
        at(rows.get("Zoom", (0, 0, 0, 0)), click=False)
        for _ in range(12):
            pointer.scroll(1)
            frames_after(b, len(b.out), 1, 0.2)
        drawing_stopped(b, 0.3, 5)
        k.keep("menu-View-low")
        end = last_row(menu_of(b, n0, "View"))
        check("menubar: in a window lower than the menu the wheel brings its last row up", under > 400 and end[1] + end[3] <= 400, (under, end))
        first = rows.get("Grid", (0, 0, 0, 0))
        check("menubar: and the menu starts below the bar", first[1] >= titles["View"][1] + titles["View"][3], (first, titles["View"]))
        k.key("Escape")
    finally:
        pointer.close()
        k.mode(1280, 720)
        k.stop(b)


TREE_ROW = re.compile(r"blik: tree row at (-?\d+),(-?\d+),(\d+),(\d+): depth=(\d+) arrow=(\w+) icon=(\S*) target=(\S*) count=(\S*) name=(.+)$")


def bar(k):
    """The filter's bar (T-462): typed words, icons and keys are one filter."""
    d = fresh(k.rig, "bar")
    names = [f"{n:02d}-{'coast' if n < 5 else 'hill'}.png" for n in range(9)]
    for n, f in enumerate(names):
        picture(d / f, (400, 600) if n in (3, 6) else (600, 400))
        when = time.mktime((2024 if n < 2 else 2026, 6, 1, 12, 0, 0, 0, 0, -1))
        os.utime(d / f, (when, when))
    for n, label in ((1, ""), (2, "Red"), (3, ""), (4, "Blue"), (5, "Yellow")):
        (d / f"{names[n]}.xmp").write_text(
            '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description '
            f'xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="{n}" xmp:Label="{label}"/></rdf:RDF></x:xmpmeta>')
    signs = {" ": "space", ":": "shift+semicolon", ">": "shift+period", "=": "equal", "-": "minus", ".": "period", "|": "shift+backslash"}
    b = k.start("bar", MINIMAL, "--grid", d)
    before = wait_for(lambda: grid_places(b.out))
    pointer = k.pointer()

    def filters(n0=0):
        return [x[len("blik: filter: "):] for x in b.out[n0:] if x.startswith("blik: filter: ")]

    def says(want, n0=0, t=5):
        return wait_for(lambda: filters(n0)[-1:] == [want], t)

    def typed(text):
        for c in text:
            k.key(signs.get(c, c))

    def parts():
        got = next((x for x in reversed(b.out) if x.startswith("blik: filter bar at ")), "")
        return {m[1]: tuple(map(int, m.groups()[1:])) for m in re.finditer(r"(\w+)=(-?\d+),(-?\d+),(\d+),(\d+)", got)}

    def offers(n0=0):
        got = next((x for x in reversed(b.out[n0:]) if x.startswith("blik: filter list ")), "")
        return got.split(": ", 2)[-1].split(" | ")[0].split() if " at " in got else []

    def click(at, dx, dy=None):
        x, y, w, h = at
        k.move(b, pointer, x + dx, y + (h // 2 if dy is None else dy))
        pointer.click("left")

    def now_at():
        return grid_places(b.out) or {}

    def ringed():
        s = k.shot()
        return [i for i, (x, y, _, h) in now_at().items() if near(pixel(s, x + 3, y + h // 2), ACCENT)]

    def stars_lit():
        """How many of the five are full, by the colour in their middle."""
        drawing_stopped(b, 0.3, 5)
        s, (x, y, _, h) = k.shot(), parts()["stars"]
        return [near(pixel(s, x + 4 + 19 * i + 9, y + h // 2), MARK, 8) for i in range(5)]

    k.key("ctrl+f")
    ok = wait_for(lambda: offers() and parts())
    drawing_stopped(b, 0.3, 5)
    s, after = k.shot(), grid_places(b.out)
    check("bar: ctrl+f opens 40 px over the grid, the list under its line has the fourteen words",
          ok and len(offers()) == 14 and after[0][1] == before[0][1] + 40 and near(pixel(s, s.w // 2, 2), pixel(s, s.w // 2, 38)) and not near(pixel(s, s.w // 2, 2), GRID, 2), (offers(), before[0], after[0]))
    n0 = len(b.out)
    typed("rating:>=3")
    says("rating:>=3, 3 of 9", n0)
    check("bar: rating:>=3 typed letter by letter shows three, and nothing else on the way", filters(n0) == ["rating:>=3, 3 of 9"], filters(n0))
    check("bar: the typed word lights three stars", stars_lit() == [True] * 3 + [False] * 2, stars_lit())
    n0 = len(b.out)
    typed(" la")
    wait_for(lambda: offers(n0) == ["label:"])
    k.key("Tab")
    ok = wait_for(lambda: offers(n0) == ["red", "yellow", "green", "blue", "purple"])
    k.key("Down")
    k.key("Down")
    k.key("Return")
    got = says("rating:>=3 label:yellow, 1 of 9", n0)
    check("bar: Tab takes the word, Down and Enter one of its values", ok and got, (offers(n0), filters(n0)))
    n0 = len(b.out)
    dots = parts()["dots"]
    click(dots, 4 + 19 * 3 + 9)
    check("bar: a click on the blue dot writes it beside the yellow one", says("rating:>=3 label:yellow|blue, 2 of 9", n0), filters(n0))
    wait_for(lambda: len(now_at()) == 2)
    k.key("Return")
    drawing_stopped(b, 0.3, 5)
    was = ringed()
    k.key("Right")
    check("bar: after Enter the keys are the grid's again", was == [0] and wait_for(lambda: ringed() == [1]), (was, ringed()))
    n0 = len(b.out)
    click(parts()["stars"], 4 + 19 * 2 + 9)
    check("bar: a click on the last lit star takes the stars out", says("label:yellow|blue, 2 of 9", n0), filters(n0))
    n0 = len(b.out)
    k.key("ctrl+f")
    typed("rating:4 ")
    says("rating:4, 1 of 9", n0)
    click(parts()["stars"], 4 + 19 * 2 + 9)
    says("rating:>=3, 3 of 9", n0)
    typed("coast")
    k.key("Return")
    check("bar: a star clicked while the line is typed leaves the keyboard there, and the next word stands beside it",
          says("rating:>=3 coast, 2 of 9", n0) and not any(x == "blik: grid off" for x in b.out[n0:]), filters(n0))
    n0 = len(b.out)
    k.key("ctrl+f")
    typed("rating:9 hill")
    k.key("Return")
    says("rating:9 hill, 4 of 9; rating:9: stars go from 0 to 5", n0)
    drawing_stopped(b, 0.3, 5)
    s, (x, y, w, h) = k.shot(), parts()["line"]
    check("bar: a word that cannot be read filters nothing, the next one does, and the line's edge is the alert's",
          filters(n0)[-1:] == ["rating:9 hill, 4 of 9; rating:9: stars go from 0 to 5"] and near(pixel(s, x + w // 2, y), ALERT, 12),
          (filters(n0), pixel(s, x + w // 2, y)))
    for line, want in (("orient:portrait", 2), ("date:2024", 2), ("size:>1gb", 0), ("-coast", 4), ("kind:video", 0), ("res:>=400 -label:red", 8)):
        n0 = len(b.out)
        k.key("ctrl+f")
        typed(line)
        k.key("Return")
        check(f"bar: {line} shows {want} of 9", says(f"{line}, {want} of 9", n0), filters(n0))
    # a picture turned under the filter is read again
    n0 = len(b.out)
    k.key("ctrl+f")
    typed("orient:portrait")
    k.key("Return")
    says("orient:portrait, 2 of 9", n0)
    k.key("alt+r")
    check("bar: a picture turned to landscape leaves orient:portrait", says("orient:portrait, 1 of 9", n0), filters(n0))
    n0 = len(b.out)
    k.key("ctrl+f")
    typed("hi")
    k.key("Escape")
    check("bar: Esc puts back the line it began with", says("orient:portrait, 1 of 9", n0), filters(n0))
    n0 = len(b.out)
    click(parts()["x"], 13)
    ok = says("all, 9", n0)
    check("bar: x shows all again and the bar goes", ok and wait_for(lambda: "blik: filter bar hidden" in b.out[n0:]), b.out[n0:][-3:])
    n0 = len(b.out)
    k.key("m")
    k.key("ctrl+f")
    wait_for(lambda: parts() and offers(n0))
    click(parts()["marked"], 16)
    ok = says("marked:yes, 1 of 9", n0)
    k.key("Return")
    k.key("m")
    check("bar: the tick shows the marked one, and unmarked it leaves", ok and says("marked:yes, 0 of 9", n0), filters(n0))
    k.key("ctrl+f")
    k.key("ctrl+f")
    check("bar: ctrl+f twice shows all again", says("all, 9", n0), filters(n0))
    k.stop(b)

    # over a picture; a filter that hides it and goes again comes back to it
    b = k.start("bar-picture", MINIMAL, d / names[6])
    shown = [x for x in b.out if x.startswith("blik: showing ")]
    n0 = len(b.out)
    k.key("alt+f")
    ok = says("rating:>=1, 5 of 9", n0)
    drawing_stopped(b, 0.3, 5)
    check("bar: alt+f asks for one star, over the picture too", ok and parts()["stars"][1] == 7, (filters(n0), parts(), shown))
    n0 = len(b.out)
    for _ in range(5):
        k.key("alt+f")
    says("all, 9", n0)
    got = [f.split(",")[0] for f in filters(n0)]
    check("bar: five more go to five stars, then to all", got == [f"rating:>={n}" for n in range(2, 6)] + ["all"], got)
    ok = wait_for(lambda: names[6] in ([x for x in b.out[n0:] if x.startswith("blik: showing ")] or [""])[-1])
    check("bar: and the picture it hid is shown again", ok, [x for x in b.out if x.startswith("blik: showing ")][-2:])
    n0 = len(b.out)
    k.key("F11")
    drawing_stopped(b, 0.3, 5)
    k.key("alt+f")
    ok = says("rating:>=1, 5 of 9", n0)
    check("bar: in full screen a picture keeps the whole screen", ok and not any("filter bar at" in x for x in b.out[n0:]), b.out[n0:][-4:])
    k.key("ctrl+f")
    check("bar: but while the line is typed", wait_for(lambda: any("filter bar at" in x for x in b.out[n0:])), b.out[n0:][-4:])
    k.stop(b)


def languages(k):
    """`subs:` and `audio:` (T-528): made videos by the languages of their tracks and of the files beside them."""
    d = fresh(k.rig, "languages")
    words = d.parent / "languages-words.srt"
    words.write_text("1\n00:00:00,000 --> 00:00:01,000\nwords\n")
    # name, its sound tracks, its subtitle tracks ("" names no language)
    for name, audio, subs in (("a-both", ["jpn", "eng"], ["ger"]), ("b-beside", ["eng"], []), ("c-silent", [], []), ("d-unnamed", [""], ["por"])):
        tags = [x for kind, l in (("a", audio), ("s", subs)) for i, code in enumerate(l) if code
                for x in (f"-metadata:s:{kind}:{i}", f"language={code}")]
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=d=1:s=320x240:r=5", "-f", "lavfi", "-i", "sine=d=1", "-i", str(words),
             "-map", "0:v", *["-map", "1:a"] * len(audio), *["-map", "2:s"] * len(subs), *tags, str(d / f"{name}.mkv")], check=True, stdin=subprocess.DEVNULL)
    (d / "b-beside.de.forced.srt").write_text(words.read_text())
    (d / "e-broken.mkv").write_text("no video")
    picture(d / "f-photo.png", (600, 400))
    signs = {" ": "space", ":": "shift+semicolon", "-": "minus", "|": "shift+backslash"}
    b = k.start("languages", MINIMAL, "--grid", d)
    wait_for(lambda: len(grid_places(b.out) or {}) == 6)

    def filters(n0=0):
        return [x[len("blik: filter: "):] for x in b.out[n0:] if x.startswith("blik: filter: ")]

    def typed(text):
        for c in text:
            k.key(signs.get(c, c))

    def offers(n0):
        got = next((x for x in reversed(b.out[n0:]) if x.startswith("blik: filter list ")), "")
        return got.split(": ", 2)[-1].split(" | ")[0].split() if " at " in got else []

    n0 = len(b.out)
    k.key("ctrl+f")
    typed("subs:")
    ok = wait_for(lambda: offers(n0) == ["any", "none", "und", "unread"])
    typed("germ")
    named = wait_for(lambda: offers(n0) == ["de"])
    k.key("Tab")
    k.key("Return")
    check("languages: the bar offers any, none, und, unread, then the language whose name is typed; Tab takes it",
          ok and named and wait_for(lambda: filters(n0)[-1:] == ["subs:de, 2 of 6"], 10), (offers(n0), filters(n0)))
    # one line for each thing read from a file; what a word means for each kind of video is the unit tests' (query.rs, tracks.rs)
    for line, want in (("audio:ja|und", 2), ("subs:unread", 1), ("-subs:any", 3), ("audio:english subs:de", 2)):
        n0 = len(b.out)
        k.key("ctrl+f")
        typed(line)
        k.key("Return")
        head = f"{line}, {want} of 6"
        check(f"languages: {line} shows {want} of 6", wait_for(lambda: any(f == head or f.startswith(head + ";") for f in filters(n0)[-1:]), 10), filters(n0))
    n0 = len(b.out)
    k.key("ctrl+f")
    typed("subs:klingon")
    k.key("Return")
    check("languages: a language nobody knows hides nothing and says so",
          wait_for(lambda: filters(n0)[-1:] and filters(n0)[-1].startswith("subs:klingon, 6 of 6; ") or filters(n0)[-1:] and "no language" in filters(n0)[-1], 5), filters(n0))
    k.stop(b)


def burst(k):
    """Bursts (T-463): the line, the plate, folding by click, Enter and alt+g, and the marks inside one."""
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    top = fresh(k.rig, "burst")
    pics, bad = top / "pics", top / "_bad"
    for d in (pics, bad):
        d.mkdir()
    # 28 pictures, seven in a row: 3 to 7, 12 to 23 and 25 to 27 are bursts, the last by file time; 9 and 10 are only two
    day, at = 43200, []
    for n in range(28):
        at.append(day + 60 * n)
    for run in (range(2, 7), range(8, 10), range(11, 23), range(24, 27)):
        for i in run:
            at[i] = at[run[0]] + (i - run[0]) // 2
    for i, t in enumerate(at):
        im = Image.new("RGB", (600, 400), (40 + 6 * i, 90, 200 - 6 * i))
        clock = f"{t // 3600:02d}:{t // 60 % 60:02d}:{t % 60:02d}"
        if i >= 23:
            f = pics / f"P{i + 1:02d}.png"
            im.save(f)
            when = time.mktime(time.strptime(f"2026-10-07 {clock}", "%Y-%m-%d %H:%M:%S"))
            os.utime(f, (when, when))
        else:
            exif = Image.Exif()
            exif.get_ifd(0x8769)[0x9003] = f"2026:10:07 {clock}"  # DateTimeOriginal
            im.save(pics / f"P{i + 1:02d}.jpg", exif=exif.tobytes())
    conf = MINIMAL + f'[cull]\narm_on_start = true\n[targets]\n1 = "{bad}"\n'
    pointer = k.pointer()

    def bursts(b, n0=0):
        """{what: (kind, words or lines)} of blik's last line on them: "3-7" -> ("line", [(x, y, w)]), "3-7 plate" -> ..."""
        got = next((x[len("blik: grid bursts: "):] for x in reversed(b.out[n0:]) if x.startswith("blik: grid bursts: ")), "")
        lines, plates = {}, {}
        for one in got.split("; "):
            if m := re.match(r'(\d+-\d+) (plate|folded) "([^"]*)" (-?\d+),(-?\d+),(\d+),(\d+)$', one):
                plates[m[1]] = (m[2], m[3], tuple(map(int, m.groups()[3:])))
            elif m := re.match(r"(\d+-\d+) (line|dashed) (.+)$", one):
                lines[m[1]] = (m[2], [tuple(map(int, p.split(","))) for p in m[3].split()])
        return lines, plates

    def folded(b, n0=0):
        return sorted((r for r, p in bursts(b, n0)[1].items() if p[0] == "folded"), key=lambda r: int(r.split("-")[0]))

    def said(b, words, n0=0, t=5):
        return wait_for(lambda: any(x.startswith(words) for x in b.out[n0:]), t)

    def ringed(b):
        drawing_stopped(b, 0.3, 5)
        s = k.shot()
        return [i for i, (x, y, _, h) in grid_places(b.out).items() if near(pixel(s, x + 3, y + h // 2), ACCENT)]

    def amber(s, line):
        """The share of a line's pixels in the marks' colour."""
        x, y, w = line
        return sum(near(pixel(s, x + i, y + 1), MARK, 12) for i in range(w)) / w

    def click(b, at):
        x, y, w, h = at
        k.move(b, pointer, x + w // 2, y + h // 2)
        pointer.click("left")

    try:
        b = k.start("burst", conf, "--grid", pics)
        wait_for(lambda: len(bursts(b)[0]) == 3 and grid_places(b.out))
        before = grid_places(b.out)
        drawing_stopped(b, 0.3, 5)
        s, (lines, plates) = k.shot(), bursts(b)
        check("burst: three runs have a line, by EXIF or by the file's time, the pair has none",
              {r: v[0] for r, v in lines.items()} == {"3-7": "line", "12-23": "line", "25-27": "dashed"}, lines)
        check("burst: a line goes on in each row its burst has", [len(v[1]) for v in lines.values()] == [1, 3, 1], lines)
        ends = [(x - before[a][0], before[z][0] + before[z][2] - x - w) for (x, _, w), (a, z) in zip([lines["3-7"][1][0], *lines["12-23"][1]], ((2, 6), (11, 13), (14, 20), (21, 22)))]
        check("burst: from its first picture's edge to its last one's", ends == [(6, 6)] * 4, ends)
        full, dashed = [amber(s, p) for v in ("3-7", "12-23") for p in lines[v][1]], amber(s, lines["25-27"][1][0])
        check(f"burst: whole in the marks' colour, dashed by the file's time ({dashed:.0%})", min(full) > 0.97 and 0.45 < dashed < 0.8, (full, dashed))
        check("burst: a plate on the first one has the number", {r: p[:2] for r, p in plates.items()} == {
            "3-7": ("plate", "5"), "12-23": ("plate", "12"), "25-27": ("plate", "3 by file time")}, plates)

        n0 = len(b.out)
        click(b, plates["12-23"][2])
        wait_for(lambda: folded(b, n0) == ["12-23"] and len(grid_places(b.out[n0:])) == 17)
        after = grid_places(b.out)
        check("burst: a click on the plate folds that one into one cell, and nothing before it moves",
              folded(b, n0) == ["12-23"] and len(after) == 17 and all(after[i] == before[i] for i in range(12)), (bursts(b, n0), len(after)))
        for _ in range(11):
            k.key("Right")
        was = ringed(b)
        k.key("Right")
        check("burst: the arrows take the folded one in one step", was == [11] and ringed(b) == [12], (was, ringed(b)))
        k.key("Left")
        n0 = len(b.out)
        k.key("m")
        ok = wait_for(lambda: bursts(b, n0)[1].get("12-23", ("", ""))[1] == "12, 1 marked")
        check("burst: a key acts on the picture in its cell alone, and the plate counts the marked", ok, bursts(b, n0)[1])
        n0 = len(b.out)
        k.key("ctrl+g")
        check("burst: ctrl+g swaps the marks inside it", said(b, "blik: burst marks: 11 of 12", n0), b.out[n0:][-3:])
        k.key("shift+m")
        n0 = len(b.out)
        k.key("Return")
        ok = wait_for(lambda: "12-23" in bursts(b, n0)[0])
        check("burst: Enter opens it and stays in the grid", ok and len(wait_for(lambda: len(g := grid_places(b.out[n0:])) == 28 and g) or {}) == 28
              and not any(x == "blik: grid off" for x in b.out[n0:]), b.out[n0:][-4:])

        # the way a burst is culled: mark the two to keep, swap, move the others away
        k.key("m")
        k.key("Right")
        k.key("m")
        n0 = len(b.out)
        k.key("ctrl+g")
        said(b, "blik: burst marks: 10 of 12", n0)
        k.key("1")
        # u is not heard while the move runs, so wait for its end, not for the files
        gone = said(b, "blik: cull ", n0, 10) and len(list(bad.iterdir())) == 10
        left = sorted(p.name for p in pics.iterdir())[9:14]
        check("burst: two marked, ctrl+g and 1 move the other ten away", gone and left == ["P10.jpg", "P11.jpg", "P12.jpg", "P13.jpg", "P24.png"], (len(list(bad.iterdir())), left))
        n0 = len(b.out)
        k.key("u")
        ok = wait_for(lambda: "12-23" in bursts(b, n0)[0], 10)
        check("burst: u brings them back into one burst", ok and len(list(pics.iterdir())) == 28, bursts(b, n0)[0])

        n0 = len(b.out)
        k.key("alt+g")
        wait_for(lambda: len(folded(b, n0)) == 3)
        drawing_stopped(b, 0.3, 5)
        n1, at = len(b.out), grid_places(b.out)
        check("burst: alt+g folds all three", folded(b, n0) == ["3-7", "12-23", "25-27"] and len(at) == 11 and not bursts(b, n0)[0], (bursts(b, n0), len(at)))
        k.key("Home")
        k.key("m")
        k.key("End")
        n1 = len(b.out)
        k.key("alt+shift+m")
        check("burst: a range over folded ones marks the pictures it shows", said(b, "blik: marked 11 (range +10)", n1), b.out[n1:][-3:])
        k.key("shift+m")
        n1 = len(b.out)
        k.key("alt+g")
        ok = wait_for(lambda: len(bursts(b, n1)[0]) == 3)
        check("burst: alt+g again opens all", ok and not folded(b, n1), bursts(b, n1))
        # in the picture too, whose neighbours' times are read for it
        k.key("Home")
        for _ in range(3):
            k.key("Right")
        k.key("Return")
        said(b, "blik: grid off")
        n1 = len(b.out)
        k.key("ctrl+g")
        check("burst: ctrl+g works over a picture", said(b, "blik: burst marks: 5 of 5", n1), b.out[n1:][-3:])
        k.key("shift+m")
        k.key("Home")
        n1 = len(b.out)
        k.key("ctrl+g")
        check("burst: and says so where there is none", said(b, "blik: alert no burst here", n1), b.out[n1:][-3:])
        k.stop(b)

        b = k.start("burst-folded", conf + '[grid]\nbursts = "folded"\nshape = "rows"\n', "--grid", pics)
        wait_for(lambda: len(folded(b)) == 3)
        drawing_stopped(b, 0.3, 5)
        check("burst: bursts = \"folded\" starts so, in filled rows too", folded(b) == ["3-7", "12-23", "25-27"] and len(grid_places(b.out)) == 11, (bursts(b), len(grid_places(b.out))))
        k.stop(b)

        b = k.start("burst-off", conf + '[grid]\nbursts = "off"\n', "--grid", pics)
        said(b, "blik: grid settled")
        k.key("alt+g")
        check("burst: \"off\" draws none and the key says why", said(b, "blik: alert bursts are off") and not any(x.startswith("blik: grid bursts") for x in b.out), b.out[-3:])
        k.stop(b)
        b = k.start("burst-size", conf + '[view]\nsort = "size"\n', "--grid", pics)
        said(b, "blik: grid settled")
        k.key("alt+g")
        check("burst: nor does an order by size", said(b, "blik: alert bursts: in the order by name or by time only") and not any(x.startswith("blik: grid bursts") for x in b.out), b.out[-3:])
        k.stop(b)
    finally:
        pointer.close()


def tree(k):
    folders = {"2024": 3, "2025/snow": 2, "2025/harvest": 1, "2025/.thumbs": 4, "2026/coast": 4, "2026/garden": 2, "_keep": 1, "_print": 0, "mixed": 0}

    def home(env):
        pics = Path(env["HOME"]) / "Pictures"
        for name, n in folders.items():
            (pics / name).mkdir(parents=True)
            for i in range(n):
                picture(pics / name / f"{i}.png")
        for name in ("clip.mp4", "raw.cr2", "raw.jpg", "alone.dng", "notes.txt"):
            (pics / "mixed" / name).write_bytes(b"")
        (Path(env["HOME"]) / "docs").mkdir()

    def begin(start, more=""):
        pics = Path(k.rig.env_for(f"blik-look-tree-{start}", fresh=True)["HOME"]) / "Pictures"
        conf = (f'[ui]\nchrome = "minimal"\n[cull]\narm_on_start = true\n[tree]\nstart = "{start}"\nopen_on_start = true\n{more}'
                f'[targets]\n1 = "{pics}/_keep"\n2 = "{pics}/_print"\n4 = "{pics}/_keep"\n')
        return k.start(f"tree-{start}", conf, "--grid", pics / "2026" / "coast", before=home), pics

    def drawn(b, n0=0):
        """The header last said and its rows: name -> (place, depth, arrow, icon, targets, count). This box's disks are left out."""
        head = next((i for i in range(len(b.out) - 1, n0 - 1, -1) if b.out[i].startswith("blik: tree head ")), None)
        if head is None:
            return "", []
        got = [m for x in b.out[head:] if (m := TREE_ROW.match(x))]
        return b.out[head][len("blik: tree head "):], [
            (m[10], tuple(map(int, m.groups()[:4])), int(m[5]), m[6], m[7], m[8], m[9]) for m in got if (m[7], m[5]) != ("hard-drive", "0")]

    def when(b, want, n0=0):
        """What is drawn once `want(header, rows)` holds, or after 5 s."""
        wait_for(lambda: want(*drawn(b, n0)), 5)
        return drawn(b, n0)

    def names(rows):
        return [r[0] for r in rows]

    pointer = k.pointer()

    def click(b, at, dx=None):
        x, y, w, h = at
        k.move(b, pointer, x + (w // 2 if dx is None else dx), y + h // 2)
        pointer.click("left")

    try:
        b, pics = begin("places")
        head, rows = when(b, lambda _, r: {"1", "3"} <= {x[6] for x in r if x[0] in ("_keep", "mixed")})
        by = {r[0]: r[1:] for r in rows}
        want = ["Pictures", "2024", "2025", "2026", "coast", "garden", "_keep", "_print", "mixed", "Home", "Computer"]
        check("tree: places: the pictures are open down to the open folder, every other place is one row (T-515)",
              names(rows) == want and [r[2] for r in rows] == [0, 1, 1, 1, 2, 2, 1, 1, 1, 0, 0], rows)
        check("tree: the header has the open folder, how many and where", head == "coast | 4 pictures in Pictures / 2026", head)
        arrows = {r[0]: r[3] for r in rows if r[3] != "none"}
        check("tree: an arrow stands only where a branch can open",
              arrows == {"Pictures": "open", "2025": "closed", "2026": "open", "Home": "closed", "Computer": "closed"}, arrows)
        counts = {r[0]: r[6] for r in rows if r[6]}
        check("tree: a number only where there is one; a video, a lone RAW and a RAW with its JPEG count as the list has them",
              counts == {"2024": "3", "coast": "4", "garden": "2", "_keep": "1", "mixed": "3"}, counts)
        digits = {r[0]: r[5] for r in rows if r[5]}
        check("tree: a target folder has its digits", digits == {"_keep": "1+4", "_print": "2"}, digits)
        icons = {r[0]: r[4] for r in rows if r[4]}
        check("tree: the places have their icons", icons == {"Pictures": "image", "Home": "house", "Computer": "folder"}, icons)
        drawing_stopped(b, 0.3, 5)
        s = k.shot()

        def plate(name):
            """The mark's colour along the row, 5 px below its top: above the words, on the plate."""
            x, y, w, _ = by[name][0]
            return sum(near(pixel(s, i, y + 5), MARK, 12) for i in range(x, x + w))
        check(f"tree: the digits stand on a plate in the marks' colour ({plate('_keep')} px)", plate("_keep") >= 16 and not plate("2024"),
              (plate("_keep"), plate("2024")))
        check("tree: rows are 24 px high", {r[1][3] for r in rows} == {24}, rows[:2])

        # T-539: every move, delete and undo, and another program's file, reaches the numbers
        coast = pics / "2026" / "coast"
        cell = grid_places(b.out)[0]
        n0 = len(b.out)
        click(b, (cell[0], cell[1], cell[2], cell[3]), dx=cell[2] // 2)  # the keys are the grid's now, not the tree's
        wait_for(lambda: len(b.out) > n0, 3)

        def numbers(do, want):
            """The numbers of coast and _keep after `do`, and what the disk holds."""
            n0 = len(b.out)
            do()
            wait_for(lambda: any(TREE_ROW.match(x) for x in b.out[n0:]), 5)
            got = {r[0]: r[6] for r in when(b, lambda _, r: {x[0]: x[6] for x in r}.items() >= want.items(), n0)[1]}
            disk = {d.name: str(sum(1 for f in d.iterdir() if f.suffix == ".png")) for d in (coast, pics / "_keep")}
            return {n: got.get(n) for n in want} == want == disk, got, disk
        for what, do, want in (("a digit", lambda: k.key("1"), {"coast": "3", "_keep": "2"}), ("its undo", lambda: k.key("u"), {"coast": "4", "_keep": "1"}),
                               ("Delete", lambda: k.key("Delete"), {"coast": "3", "_keep": "1"}), ("its undo", lambda: k.key("u"), {"coast": "4", "_keep": "1"}),
                               ("another program's copy", lambda: shutil.copy(coast / "1.png", coast / "9.png"), {"coast": "5", "_keep": "1"}),
                               ("its delete by that program", lambda: (coast / "9.png").unlink(), {"coast": "4", "_keep": "1"})):
            good, *seen = numbers(do, want)
            check(f"tree: after {what} the numbers are what the folders hold", good, seen)

        # the arrow opens a branch and loads nothing; a folder clicked there opens and no row moves
        n0 = len(b.out)
        click(b, by["2025"][0], dx=28)
        head, rows = when(b, lambda _, r: "snow" in names(r), n0)
        check("tree: a click on the arrow opens the branch, dot-folders left out, and loads no folder",
              names(rows)[2:5] == ["2025", "harvest", "snow"] and not any(x.startswith("blik: load_dir") for x in b.out[n0:]), names(rows))
        n0, snow = len(b.out), rows[4][1]
        click(b, snow)
        head, rows = when(b, lambda h, _: h.startswith("snow"), n0)
        check("tree: a click on a folder opens it and its row stays under the pointer",
              head == "snow | 2 pictures in Pictures / 2025" and rows[4][:2] == ("snow", snow), (head, snow, rows))

        # home below it: the pictures are in there once more, closed
        n0 = len(b.out)
        click(b, {r[0]: r[1] for r in rows}["Home"], dx=14)
        head, rows = when(b, lambda _, r: "docs" in names(r), n0)
        at = names(rows).index("Home")
        check("tree: Home opened below shows its folders, the pictures in it closed",
              [(r[0], r[3]) for r in rows[at:at + 3]] == [("Home", "open"), ("docs", "none"), ("Pictures", "closed")], rows[at:])
        n0, docs = len(b.out), rows[at + 1][1]
        click(b, docs)
        head, rows = when(b, lambda h, _: h.startswith("docs"), n0)
        check("tree: a folder in it opens in place", rows and rows[at + 1][:2] == ("docs", docs), (head, rows))
        # hidden and shown again: the same rows; then a folder no row shows brings its place to the top
        for key in ("t", "t"):
            n0 = len(b.out)
            k.key(key)
            drawing_stopped(b, 0.3, 5)
        check("tree: hidden and shown again it has the same rows", [r[:4] for r in drawn(b)[1]] == [r[:4] for r in rows], drawn(b))
        k.stop(b)

        b, _ = begin("root", "count_below = true\n")
        head, rows = when(b, lambda _, r: any(x[0] == "2025" and x[6] for x in r) and any(x[0] == "2024" and x[6] for x in r))
        by = {r[0]: r[1:] for r in rows}
        check("tree: count_below: a closed folder without pictures says how many lie below, dot-folders left out",
              by["2025"][5] == "3-below" and by["2026"][5] == "" and by["2024"][5] == "3", (by["2025"], by["2026"], by["2024"]))
        n0, depth = len(b.out), by["coast"][1]
        k.key("Home")
        head, rows = when(b, lambda _, r: r and r[0][0] == "/", n0)
        check(f"tree: root: one tree from /, the open folder {depth} steps in; the key Home goes to /",
              rows and rows[0][0] == "/" and depth > 4 and not any(r[4] in ("house", "image") for r in rows), rows[:2])
        k.stop(b)

        b, pics = begin("folder")
        head, rows = when(b, lambda _, r: any(x[0] == "_keep" and x[6] for x in r))
        check("tree: folder: the neighbours of the open one, and the targets at the bottom",
              head.startswith("Pictures / 2026 | at ") and names(rows) == ["coast", "garden", "_keep", "_print", "_keep"]
              and rows[2][1][1] > rows[1][1][1] + 300, (head, rows))
        n0 = len(b.out)
        click(b, tuple(map(int, head.split(" at ")[1].split(","))))
        head, rows = when(b, lambda _, r: "2024" in names(r), n0)
        check("tree: folder: a click on the way up lists the folders above",
              names(rows)[:6] == ["2024", "2025", "2026", "_keep", "_print", "mixed"], (head, names(rows)))
        n0 = len(b.out)
        k.key("k")
        k.key("l")
        head, rows = when(b, lambda _, r: "snow" in names(r), n0)
        check("tree: folder: l goes into the folder under the cursor",
              head.startswith("Pictures / 2025 |") and names(rows)[:2] == ["harvest", "snow"], (head, names(rows)))
        drawing_stopped(b, 0.3, 5)
        cell, drop = grid_places(b.out)[0], next(r[1] for r in rows if r[5] == "2")
        k.move(b, pointer, cell[0] + cell[2] // 2, cell[1] + cell[3] // 2)
        with pointer.held("left"):
            k.move(b, pointer, cell[0] + 20, cell[1] + 40)
            k.move(b, pointer, drop[0] + 60, drop[1] + 12)
        check("tree: folder: a picture dropped on a target at the bottom goes there",
              wait_for(lambda: (pics / "_print" / "0.png").exists(), 3), b.out[-4:])
        k.stop(b)
    finally:
        pointer.close()


PARTS = {f.__name__: f for f in (tree, margins, cells, rows, names, views, modebars, cats, hover, trash, waiting, failed, zoom, keys, themes, strip, bookbar, loupe, tone, end, info, menus, menubar, crop, lists, bar, languages, burst)}

# the whole suite's two halves, as near in time as the parts allow (their seconds alone, 2026-12-22, desktop)
HALVES = (("end", "strip", "keys", "margins", "hover", "info", "crop", "themes", "trash", "cells", "zoom", "tone", "views", "cats", "burst"), ("modebars", "waiting", "tree", "loupe", "failed", "menus", "menubar", "lists", "rows", "names", "bar", "languages", "bookbar"))


def lanes():
    """Every part, in two rigs side by side; each half's lines after it ended, and one count for both."""
    assert sorted(sum(HALVES, ())) == sorted(PARTS), "HALVES: every part once"
    runs = []
    for i, half in enumerate(HALVES):
        env = {**os.environ, "LOOK": ",".join(half), "LOOK_LANE": f"-{i}"}
        runs.append(subprocess.Popen([sys.executable, "-I", __file__], env=env, text=True,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT))
    good = every = 0
    bad = []
    for half, run in zip(HALVES, runs):
        out = run.communicate()[0]
        print(out, end="", flush=True)
        m = re.search(r"^(\d+)/(\d+) checks PASS", out, re.M)
        good, every = good + int(m[1] if m else 0), every + int(m[2] if m else 1)
        if run.returncode and not (m and m[1] != m[2]):
            bad.append(f"FAIL  look: {half[0]} .. {half[-1]} ended with {run.returncode}")
    print("".join(f"\n{x}" for x in bad) + f"\n{good}/{every} checks PASS" + (f"; FAIL: {every - good}" if good < every else ""))
    return 1 if bad or good < every else 0


def main():
    ct.launch_ledger.part("look")
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: run `just bench-build` first", file=sys.stderr)
        return 2
    wanted = [p for p in os.environ.get("LOOK", "").split(",") if p]
    if not wanted:
        return lanes()
    if unknown := [p for p in wanted if p not in PARTS]:
        print(f"LOOK: no part {', '.join(unknown)}; the parts: {', '.join(PARTS)}", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    import bench_kit  # noqa: PLC0415
    bench_kit.require("0.4")  # vkbd.VirtualPointer
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig(f"blik-look{LANE}", SCRATCH / "rig")
    rig.up(gui=True, mode="1280x720")
    kb = look = None
    took = []  # each part's seconds, what HALVES is balanced by
    try:
        kb = VirtualKeyboard(rig.driver_env())
        look = Look(rig, kb)
        for name in wanted:
            t0 = time.monotonic()
            try:
                PARTS[name](look)
            except Exception as e:  # noqa: BLE001 - reported as a FAIL, the next part still runs
                check(f"{name} ran to its end", False, f"{type(e).__name__}: {e}")
                for b in list(look.started):
                    look.stop(b)
            took.append(f"{name} {time.monotonic() - t0:.1f}")
    finally:
        for b in list(look.started if look else []):
            look.stop(b)
        if kb:
            kb.close()
        rig.down(quiet=True)
    results = ct.RESULTS
    bad = [n for n, ok in results if not ok]
    ct.launch_ledger.report("look")
    print(f"look parts, seconds: {', '.join(took)}")
    print(f"\n{len(results) - len(bad)}/{len(results)} checks PASS" + (f"; FAIL: {len(bad)}" if bad else ""))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
