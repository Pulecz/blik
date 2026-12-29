#!/usr/bin/env python
"""The settings window in the real window (T-627, DESIGN 63; ../standard_desktop/settings-window.md rule 49).

Runs blik (BLIK, default target/release/blik) in bench_kit's private headless sway - never the owner's screen - with the kit's
virtual keyboard and pointer, on pictures made here:

  python -I scripts/settings-test.py            (SET=every,ways runs those parts only)

Parts: `every` (each setting on each page turned by keys, saved, read from the file by another TOML reader, read again by the
window, given back with Delete, and the file as it was, byte for byte); `ways` (the keys and what they say: a list, a refused
number, the search, only what is not the default, Esc and its second time, a changed page's defaults, a close of blik with
changes); `mouse` (every kind of control by a click, a drag, a click beside the window); `door` (the editor gets the file, never
over unsaved changes, and its change is seen on the way back); `file` (an editor saved the
file meanwhile; a file blik cannot write); `whole` (the four settings that belong to the whole program, each seen to work
before it is saved). Prints PASS / FAIL per check, exits non-zero on a FAIL.
"""
import http.server
import importlib.util
import json
import os
import re
import signal
import subprocess
import sys
import threading
import time
import tomllib
from pathlib import Path

LANE = f"-settings{os.environ.get('SET_LANE', '')}"
os.environ["LOOK_LANE"] = LANE  # look-test's folder, by a name of its own
sys.dont_write_bytecode = True
_spec = importlib.util.spec_from_file_location("look_test", Path(__file__).with_name("look-test.py"))
lt = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(lt)
check, wait_for, suite_waits = lt.check, lt.wait_for, lt.suite_waits
ROOT, BLIK, SCRATCH, pixel = lt.ROOT, lt.BLIK, lt.SCRATCH, lt.pixel

TEMPLATE = ROOT / "crates/blik-core/default-config.toml"
STATE = re.compile(r"blik: settings page=(?P<page>\S+) at=(?P<at>\S+) is=(?P<is>\".*?\") marks=(?P<marks>\".*?\") unsaved=(?P<unsaved>\d+) "
                   r"list=(?P<list>\S+) typed=(?P<typed>-|\".*?\") search=(?P<search>\".*?\") only=(?P<only>\w+) loud=(?P<loud>\w+) line=(?P<line>\".*\")$")
PLACES = re.compile(r"blik: settings places (.*)$")
DOORS = ("colors", "icon", "targets", "keys", "open_with")
# what is typed where Left and Right change nothing, and how the file has it
TYPED = {
    "info.fields": ("name", ["name"]), "info.full_fields": ("name", ["name"]), "info.video_fields": ("name", ["name"]),
    "collage.layouts": ("grid", ["grid"]), "edit.crop_aspect_ratios": ("5:4", ["5:4"]), "cull.companion_exts": ("xmp", ["xmp"]),
    "links.folders": ("/a, /b c", ["/a", "/b c"]), "links.program": ("ds --reveal {path}", ["ds", "--reveal", "{path}"]),
    "clipboard.image_command": ("xclip -i", ["xclip", "-i"]), "clipboard.text_command": ("xclip -i", ["xclip", "-i"]),
    "batch.export_dir": ("/tmp/out", "/tmp/out"), "view.slideshow_progress_color": ("#123456", "#123456"),
    "sheet.background": ("#123456", "#123456"), "sheet.ink": ("#123456", "#123456"),
}
SIGN = {" ": "space", ",": "comma", ".": "period", "/": "slash", "-": "minus", ":": "shift+semicolon", "#": "shift+3", "_": "shift+minus",
        "{": "shift+bracketleft", "}": "shift+bracketright"}


class Window:
    """One blik with its settings window, by its `--verbose` lines."""

    def __init__(self, k, name, text, *args, before=None):
        self.k = k
        self.file = SCRATCH / f"{name}.toml"
        self.b = k.start(name, text, *args, before=before)
        self.quick = False  # no look at the focus before each key, and none is held: 700 of them in a rig of its own

    def last(self, rx, since=0):
        return lt.last(self.b, rx, since)

    def state(self):
        """What the window says of itself, or None while there is none."""
        out = self.b.out
        for i in range(len(out) - 1, -1, -1):
            if out[i].startswith(("blik: settings closed", "blik: settings saved")):
                return None
            if m := STATE.match(out[i]):
                said = m.groupdict()
                return {k: json.loads(v) if v.startswith('"') else v for k, v in said.items()}
        return None

    def keys(self, *names):
        for name in names:
            n0 = len(self.b.out)
            if self.quick:
                self.k.kb.tap(name, hold=0)
            else:
                self.k.key(name)
            suite_waits.key_done(self.b, n0, 5, 0.003)

    def type(self, text):
        self.keys(*(SIGN.get(c, c) for c in text))

    def opened(self):
        self.keys("ctrl+comma")
        return wait_for(self.state)

    def to_page(self, page):
        """By the keys, from wherever its pages are."""
        for key in ["Down"] * 15 + ["Up"] * 15:
            if self.state()["page"] == page:
                return
            self.keys(key)
        raise RuntimeError(f"no page {page}")

    def tab_to(self, at, key="Tab"):
        for _ in range(9):
            if self.state()["at"] == at:
                return
            self.keys(key)
        raise RuntimeError(f"no way to {at}: {self.state()}")

    def saved(self):
        self.keys("ctrl+s")
        return wait_for(lambda: self.state() is None)

    def places(self):
        m = self.last(PLACES)
        found = {}
        for part in m[1].split(" ") if m else []:
            name, _, at = part.rpartition("=")
            found[name] = tuple(int(v) for v in at.split(","))
        return found

    def at(self, name, across=0.5):
        """The middle of a part, in window pixels; `across`: how far along it."""
        x, y, w, h = wait_for(lambda: self.places().get(name)) or self.places()[name]
        return x + w * across, y + h / 2

    def click(self, ptr, name, across=0.5):
        x, y = self.at(name, across)
        self.k.move(self.b, ptr, x, y)
        n0 = len(self.b.out)
        ptr.click()
        lt.frames_after(self.b, n0, 2, 1)
        lt.drawing_stopped(self.b, 0.1, 3)

    def read(self):
        return tomllib.loads(self.file.read_text())

    def stop(self):
        self.k.stop(self.b)


def picture(k, name):
    """A square one, so that the window's own ground is beside it."""
    return lt.picture(lt.fresh(k.rig, name) / "a.png", (400, 400), (90, 140, 170))


def in_file(key, conf):
    table, _, name = key.partition(".")
    return conf.get(table, {}).get(name)


def every(k):
    """Each setting by keys, there and back."""
    shipped = TEMPLATE.read_text()
    w = Window(k, "every", shipped, picture(k, "every"))
    w.opened()
    w.quick = True
    pages, turned, wrong = [], {}, []
    # what a page has: its rows from the first one down
    while True:
        page = w.state()["page"]
        if page in pages:
            break
        pages.append(page)
        w.keys("Right")
        seen = None
        while (s := w.state())["at"] != seen:
            seen, was = s["at"], s["is"]
            if seen not in DOORS:
                for key in ("Right", "Left"):
                    if w.state()["is"] == was:
                        w.keys(key)
                if w.state()["is"] == was:
                    text = TYPED.get(seen, ("{name}_x", "{name}_x"))[0]
                    w.keys("Return")
                    w.type(text)
                    w.keys("Return")
                now = w.state()
                if now["is"] == was or "changed" not in now["marks"] or now["typed"] != "-" or now["loud"] != "false":
                    wrong.append(f"{seen}: {was} stays, or {now}")
                turned[seen] = now["is"]
            w.keys("Down")
        # back to the pages, and on
        w.tab_to("Pages", "shift+Tab")
        w.keys("Down")
    check(f"every: {len(turned)} settings on {len(pages)} pages change by keys, each marked", len(turned) > 100 and not wrong, "; ".join(wrong[:5]))
    said = w.state()["unsaved"]
    check("every: as many changes as were made", said == str(len(turned)), said)
    w.saved()
    conf, off = w.read(), []
    for key, words in turned.items():
        v = in_file(key, conf)
        if key in TYPED:
            ok = v == TYPED[key][1]
        elif isinstance(v, bool):
            ok = words == ("on" if v else "off")
        elif isinstance(v, (int, float)):
            ok = re.match(r"[-\d.]+", words) is None or float(re.match(r"[-\d.]+", words)[0]) == v
        else:
            ok = v is not None
        if not ok:
            off.append(f"{key}: {words} is {v!r}")
    check("every: the saved file has each one as its table, its name and its value", not off, "; ".join(off[:5]))
    # a table's own head is a comment until something stands under it
    now = {x.removeprefix("# ") if x.startswith("# [") else x for x in w.file.read_text().splitlines()}
    lost = [x for x in shipped.splitlines() if (x.removeprefix("# ") if x.startswith("# [") else x) not in now]
    check("every: no line of the file is lost", not lost, f"{lost[:3]}")
    # the file again, by the window, and every setting back by its own key
    w.opened()
    other = []
    for page in pages:
        w.to_page(page)
        w.keys("Right")
        seen = None
        while (s := w.state())["at"] != seen:
            seen = s["at"]
            if seen in turned:
                if s["is"] != turned[seen] or "not the default" not in s["marks"]:
                    other.append(f"{seen}: {s['is']} for {turned[seen]}")
                w.keys("Delete")
                if "not the default" in w.state()["marks"]:
                    other.append(f"{seen}: Delete leaves {w.state()['is']}")
            w.keys("Down")
        w.tab_to("Pages", "shift+Tab")
    check("every: the window reads each one again as it was saved, and Delete gives the default", not other, "; ".join(other[:5]))
    w.saved()
    check("every: the file is what it was, byte for byte", w.file.read_text() == shipped,
          subprocess.run(["diff", str(TEMPLATE), str(w.file)], capture_output=True, text=True).stdout[:400])
    check("every: blik lives and complains of nothing", w.b.proc.poll() is None and not [x for x in w.b.err if "panick" in x], f"{w.b.err[-3:]}")
    w.stop()


def ways(k):
    text = '# mine\n[view]\nslideshow_secs = 6 # six\n[grid]\nnames = true\n'
    w = Window(k, "ways", text, picture(k, "ways"))
    plain = pixel(k.shot(), 4, 300)
    s = w.opened()
    check("ways: ctrl+, opens it on the first page, the keys on the pages", s and (s["page"], s["at"]) == ("look", "Pages"), f"{s}")
    # a theme is seen at once behind the window, and Esc twice takes it back
    w.keys("Right")
    before = pixel(k.shot(), 4, 300)
    w.keys("Right", "Right")
    lt.drawing_stopped(w.b, 0.2, 3)
    grey = pixel(k.shot(), 4, 300)
    w.keys("Escape")
    s = w.state()
    check("ways: a theme shows at once, and Esc asks first", before != grey and s["loud"] == "true" and s["line"].startswith("1 change is not saved. Esc again"),
          f"{before} {grey} {s}")
    w.keys("Escape")
    wait_for(lambda: w.state() is None)
    lt.drawing_stopped(w.b, 0.2, 3)
    after = pixel(k.shot(), 4, 300)
    check("ways: Esc again closes it and all is as before", w.state() is None and after == plain and w.file.read_text() == text, f"{after} {plain}")
    # the first key that comes right after the one that opens it is not lost, and none of them reaches the picture
    n0 = len(w.b.out)
    w.b.proc.send_signal(signal.SIGSTOP)  # so that all three come in one frame
    try:
        for key in ("ctrl+comma", "Down", "Down"):
            k.kb.tap(key, hold=0)
    finally:
        w.b.proc.send_signal(signal.SIGCONT)
    wait_for(lambda: (w.state() or {}).get("page") == "slideshow")
    s = w.state()
    check("ways: keys typed right after ctrl+, are its own", s and s["page"] == "slideshow" and not [x for x in w.b.out[n0:] if "answer" in x and "settings" not in x],
          f"{s} {w.b.out[n0:][:6]}")
    w.to_page("slideshow")
    w.keys("Right")
    s = w.state()
    check("ways: Right goes to the first setting, its name in the file below", (s["at"], s["is"], s["line"]) == ("view.slideshow_secs", "6 s", "[view] slideshow_secs"), f"{s}")
    w.type("0")
    w.keys("Return")
    s = w.state()
    check("ways: a digit begins a number, and a refused one stays with its reason", s["typed"] == "0" and s["loud"] == "true" and "from 0.1 to 86400" in s["line"], f"{s}")
    w.keys("ctrl+s")
    check("ways: ctrl+s does not save past a refused text", (w.state() or {}).get("typed") == "0" and w.file.read_text() == text, f"{w.state()}")
    w.keys("BackSpace")
    w.type("9 s")
    w.keys("Down")
    s = w.state()
    check("ways: Down keeps what was typed, with its unit", s["at"] != "view.slideshow_secs" and s["unsaved"] == "1", f"{s}")
    w.keys("Up")
    check("ways: and it is 9 s", w.state()["is"] == "9 s", f"{w.state()}")
    # the list
    w.keys("Tab", "Tab", "Tab", "Tab", "Tab")
    w.type("full screen")
    s = w.state()
    check("ways: a letter begins the search over all pages", s["search"] == "full screen" and s["at"] == "Search", f"{s}")
    w.keys("Return", "Return")
    first = w.state()
    w.keys("Down", "Return")
    s = w.state()
    check("ways: Enter opens a list, Down and Enter pick from it", first["list"] == "0" and s["list"] == "-" and s["is"] != first["is"] and s["unsaved"] == "2", f"{first} {s}")
    w.keys("Escape")
    s = w.state()
    check("ways: Esc ends the search on the page of the setting that was picked", s["search"] == "" and s["page"] == "pictures" and s["at"] == "view.fullscreen_fit", f"{s}")
    # only what is not the default
    w.tab_to("Only")
    w.keys("Return", "Tab", "Tab")
    rows = [w.state()["at"]]
    for _ in range(4):
        w.keys("Down")
        rows.append(w.state()["at"])
    check("ways: only what is not blik's default: three settings of three pages", list(dict.fromkeys(rows)) == ["view.fullscreen_fit", "view.slideshow_secs", "grid.names"], f"{rows}")
    w.keys("Escape")
    # defaults of a page: what came from the file too
    w.tab_to("Pages")
    w.to_page("slideshow")
    w.tab_to("PageDefaults")
    said = w.state()["line"]
    w.keys("Return")
    s = w.state()
    check("ways: the defaults of a page, and the line says what they leave alone", said.startswith("Your keys, folders") and s["unsaved"] == "2", f"{said} {s}")
    # blik is asked to close
    n0 = len(w.b.out)
    subprocess.run(["swaymsg", "[app_id=blik] kill"], env=k.drv, check=True, capture_output=True)
    held = wait_for(lambda: "Closing blik again drops them" in (w.state() or {}).get("line", ""), 5)
    check("ways: a close with unsaved changes says so and waits", held and w.b.proc.poll() is None, f"{w.state()} {w.b.out[n0:][-3:]}")
    w.saved()
    now = w.file.read_text()
    check("ways: ctrl+s writes both, the comments stay", now.startswith("# mine\n") and "slideshow_secs = 6" not in now and w.read()["grid"]["names"] is True
          and w.read()["view"].get("fullscreen_fit"), now)
    status = [x for x in w.b.out if x.startswith("blik: settings saved")]
    check("ways: it says how many", status == ["blik: settings saved 2"], f"{status}")
    w.opened()
    w.keys("ctrl+comma")
    check("ways: ctrl+, closes it too", w.state() is None, f"{w.state()}")
    subprocess.run(["swaymsg", "[app_id=blik] kill"], env=k.drv, check=True, capture_output=True)
    check("ways: with nothing unsaved blik closes at once", wait_for(lambda: w.b.proc.poll() is not None, 5) is not None, "")
    w.stop()


def mouse(k):
    w = Window(k, "mouse", "", picture(k, "mouse"))
    ptr = k.pointer()
    try:
        w.opened()
        w.click(ptr, "page:pictures")
        check("mouse: a click on a page", w.state()["page"] == "pictures", f"{w.state()}")
        for name, across, key, want in (
                ("control:view.sort_reverse", 0.8, "view.sort_reverse", "on"),
                ("part1:view.zoom_memory", 0.5, "view.zoom_memory", None),
                ("part2:view.loupe", 0.5, "view.loupe", "A lens"),
        ):
            if name not in w.places():
                name = next((p for p in w.places() if p.startswith(name.split(":")[0]) and p not in ("part2:view.loupe",)), name)
                key = name.split(":")[1]
            w.click(ptr, name, across)
            s = w.state()
            check(f"mouse: a click on {name}", s["at"] == key and (want is None or s["is"] == want), f"{s}")
        w.click(ptr, "control:view.sort")
        n = w.state()["list"]
        w.click(ptr, "line3")
        s = w.state()
        check("mouse: a list opens at a click and a line of it is picked", n == "0" and (s["at"], s["is"], s["list"]) == ("view.sort", "size", "-"), f"{n} {s}")
        w.click(ptr, "back:view.sort")
        s = w.state()
        check("mouse: the arrow gives the default back", s["is"] == "name, 2 before 10" and s["marks"] == "", f"{s}")
        w.click(ptr, "control:view.sort")
        w.click(ptr, "row:view.sort", 0.1)
        check("mouse: a click beside the list closes it alone", w.state() and w.state()["list"] == "-", f"{w.state()}")
        w.click(ptr, "page:slideshow")
        x, y, wide, high = w.places()["slider:view.slideshow_secs"]
        s0 = k.shot()
        ptr.drag(s0.x + x + 9, s0.y + y + high // 2, s0.x + x + wide // 2, s0.y + y + high // 2)
        lt.drawing_stopped(w.b, 0.2, 3)
        s = w.state()
        secs = float(s["is"].split()[0]) if s["at"] == "view.slideshow_secs" else 0
        check("mouse: a slider follows the drag", 4 < secs and s["at"] == "view.slideshow_secs", f"{s}")
        # the wheel over a slider moves the page, not the value
        top = w.places()["row:view.slideshow_secs"][1]
        ptr.scroll(3)
        lt.drawing_stopped(w.b, 0.2, 3)
        moved = w.places().get("row:view.slideshow_secs", (0, -99, 0, 0))[1]
        check("mouse: the wheel over a slider moves the page, not the value", moved != top and w.state()["is"] == s["is"], f"{top} {moved} {w.state()}")
        ptr.scroll(-6)
        lt.drawing_stopped(w.b, 0.2, 3)
        w.click(ptr, "field:view.slideshow_secs", 0.9)
        w.keys("BackSpace", "BackSpace", "BackSpace", "BackSpace", "BackSpace", "BackSpace", "BackSpace")
        w.type("7")
        w.click(ptr, "field:view.slideshow_step_secs" if "field:view.slideshow_step_secs" in w.places() else next(
            p for p in w.places() if p.startswith("field:") and p != "field:view.slideshow_secs"))
        s = w.state()
        w.keys("Up")
        check("mouse: a text counts when another field is clicked", s["at"] != "view.slideshow_secs" and w.state()["is"] == "7 s", f"{s} {w.state()}")
        w.click(ptr, "search")
        w.type("wheel")
        check("mouse: the search field takes the keys at a click", w.state()["search"] == "wheel", f"{w.state()}")
        w.keys("Escape")
        # beside the window: asks, then takes back
        box = w.places()["box"]
        k.move(w.b, ptr, box[0] // 2, box[1] + 50)
        ptr.click()
        asked = wait_for(lambda: "not saved" in (w.state() or {}).get("line", ""), 5)
        ptr.click()
        check("mouse: a click beside the window asks, and a second one takes back", asked and wait_for(lambda: w.state() is None, 5) and w.file.read_text() == "", "")
        w.opened()
        w.click(ptr, "page:grid")
        name = next(p for p in w.places() if p.startswith("control:grid.names") or p.startswith("control:grid.name"))
        w.click(ptr, name, 0.8)
        w.click(ptr, "button:Save")
        check("mouse: Save writes and closes", w.state() is None and w.file.read_text() != "", w.file.read_text())
    finally:
        ptr.close()
    w.stop()


def door(k):
    """The editor: a program of the test's that `xdg-open` is, which says what it was given and changes the file."""
    said = SCRATCH / "door-said"
    said.unlink(missing_ok=True)

    def editor(env):
        d = lt.fresh(k.rig, "door-bin")
        with open(os.open(d / "xdg-open", os.O_CREAT | os.O_WRONLY, 0o755), "w") as f:
            f.write(f"#!/bin/sh\nprintf '%s\\n' \"$#\" \"$1\" > '{said}.part'\n/usr/bin/mv '{said}.part' '{said}'\n")
        env["PATH"] = f"{d}:{env['PATH']}"
    w = Window(k, "door", '[keys.viewer]\n"x" = "next"\n', picture(k, "door"), before=editor)
    w.opened()
    w.type("one of your own")
    w.keys("Down")
    s = w.state()
    check("door: what is behind it is counted", (s["at"], s["is"]) == ("keys", "1 key of your own"), f"{s}")
    w.keys("Return")
    wait_for(said.exists, 5)
    got = said.read_text().splitlines() if said.exists() else []
    check("door: the editor gets the file and nothing else", got == ["1", str(w.file)] and "look for [keys]" in w.state()["line"], f"{got} {w.state()}")
    said.unlink(missing_ok=True)
    # another window comes and goes: the file is read again
    w.file.write_text('[keys.viewer]\n"x" = "next"\n"y" = "prev"\n')
    subprocess.run(["swaymsg", "workspace 9"], env=k.drv, check=True, capture_output=True)
    wait_for(lambda: not k.focused(), 5)
    subprocess.run(["swaymsg", "workspace back_and_forth"], env=k.drv, check=True, capture_output=True)
    wait_for(k.focused, 5)
    check("door: back from the editor the new count stands there", wait_for(lambda: (w.state() or {}).get("is") == "2 keys of your own", 5), f"{w.state()}")
    w.keys("Escape")
    w.tab_to("Pages", "shift+Tab")
    w.to_page("keys")
    w.keys("Right", "Down", "Return", "Up", "Return")
    s = w.state()
    check("door: with a change not saved it stays shut and says why", s["loud"] == "true" and s["line"].startswith("Save or cancel first") and not said.exists(), f"{s}")
    w.stop()


def file(k):
    """Somebody else has the file too."""
    w = Window(k, "file", "[view]\nsort = \"size\"\n", picture(k, "file"))
    w.opened()
    w.to_page("pictures")
    w.keys("Right", "Left")
    theirs = "# theirs\n[view]\nsort = \"size\"  # by size\n\n[grid]\nnames = true\n"
    w.file.write_text(theirs)
    w.saved()
    want = theirs.replace("\"size\"", json.dumps(w.read()["view"]["sort"]))
    check("file: what an editor saved meanwhile stays, with the change in it", w.file.read_text() == want != theirs, w.file.read_text())
    w.opened()
    w.tab_to("view.sort")
    w.keys("Left")
    closed = "view = { sort_reverse = true }\n"  # a table in one line has no place for another one
    w.file.write_text(closed)
    w.keys("ctrl+s")
    s = w.state()
    check("file: where blik cannot write it says why, stays open and keeps the change", s and s["loud"] == "true" and "[view] sort" in s["line"] and s["unsaved"] == "1"
          and w.file.read_text() == closed, f"{s} {w.file.read_text()}")
    w.keys("Escape", "Escape")
    check("file: and Esc twice still ends it", w.state() is None, f"{w.state()}")
    w.stop()


class Pictures(http.server.BaseHTTPRequestHandler):
    body = b""
    asked = []

    def do_GET(self):  # noqa: N802
        self.asked.append(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "image/png")
        self.send_header("Content-Length", str(len(self.body)))
        self.end_headers()
        try:
            self.wfile.write(self.body)
        except ConnectionError:
            pass  # blik hangs up over its limit

    def log_message(self, *_):
        pass


def whole(k):
    """The settings of the whole program: each one changed in the window and seen on the next picture, nothing saved."""
    from PIL import Image  # noqa: PLC0415
    d = lt.fresh(k.rig, "whole")
    p3 = d / "a.png"
    p3.write_bytes((ROOT / "crates/blik-core/testdata/colour-p3.png").read_bytes())
    big = d / "b.png"
    Image.new("RGB", (8300, 8300), (60, 60, 60)).save(big, compress_level=1)
    small = lt.picture(d / "c.png", (300, 200))
    Pictures.body = small.read_bytes() + b"\0" * 1_500_000  # what follows a PNG's end is nothing to its reader
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Pictures)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_port}/p.png"
    env = k.rig.env_for("blik-look-whole", fresh=True)
    sock = Path(env["XDG_RUNTIME_DIR"]) / "blik-whole.sock"
    # a picture is read anew each time: nothing kept
    w = Window(k, "whole", '[perf]\ncache_mb = 32\ndecode_max_mb = 256\n', f"--input-ipc-server={sock}", p3)
    sys.path.insert(0, str(ROOT / "bench"))
    from mpv_ipc import one_shot  # noqa: PLC0415

    def ask(*words):
        return one_shot(sock, [json.dumps({"command": [str(x) for x in words]})])[0]

    def load(what):
        """The line that says what became of it."""
        n0, e0 = len(w.b.out), len(w.b.err)
        ask("loadfile", what, "replace")
        said = wait_for(lambda: next((x for x in w.b.out[n0:] if x.startswith(f"blik: showing {what} ")), None)
                        or next((x for x in w.b.err[e0:] if x.startswith(f"blik: cannot decode {what}")), None), 30)
        lt.drawing_stopped(w.b, 0.2, 3)
        return said or "neither shown nor refused"

    def turn(search, *keys, typed=None):
        w.opened()
        w.type(search)
        w.keys("Down", *keys)
        if typed:
            w.type(typed)
            w.keys("Return")
        return w.state()

    try:
        def middle():
            lt.drawing_stopped(w.b, 0.3, 5)
            shot = k.shot()
            return pixel(shot, shot.w // 2, shot.h // 2)
        with_profile = middle()
        s = turn("colour profile", "Left")
        w.keys("Escape", "Escape", "Escape")
        wait_for(lambda: w.state() is None)
        check("whole: taken back, the colour profile counts as before", s["at"] == "view.colour_management" and s["is"] == "off" and middle() == with_profile, f"{s} {middle()} {with_profile}")
        turn("colour profile", "Left")
        w.saved()
        check("whole: without it the same picture has other colours", middle() != with_profile, f"{middle()} {with_profile}")
        first = load(big)
        turn("largest single picture", typed="512")
        w.saved()
        second = load(big)
        check("whole: a picture over the limit is refused, and shown with a higher one", "cannot" in first and second.startswith("blik: showing"), f"{first} | {second}")
        first = load(url)
        s = turn("http.max_mb", typed="1")
        w.saved()
        load(small)
        second = load(url)
        check("whole: a picture from the web over the limit is refused", s["at"] == "http.max_mb" and first.startswith("blik: showing") and "cannot" in second, f"{s} {first} | {second}")
        load(small)
        s = turn("open http and https", "Left")
        w.saved()
        asked = len(Pictures.asked)
        reply = ask("loadfile", url, "replace")
        lt.drawing_stopped(w.b, 0.3, 3)
        check("whole: with http off no address is asked", s["at"] == "plugins.http" and s["is"] == "off" and len(Pictures.asked) == asked, f"{s} {reply}")
        check("whole: all of it stands in the file", w.read() == {"perf": {"cache_mb": 32, "decode_max_mb": 512}, "view": {"colour_management": False},
                                                                 "http": {"max_mb": 1}, "plugins": {"http": False}}, w.file.read_text())
    finally:
        server.shutdown()
    w.stop()


PARTS = {"every": every, "ways": ways, "mouse": mouse, "door": door, "file": file, "whole": whole}
# side by side, as near in time as the parts allow
HALVES = (("every",), ("ways", "mouse", "door", "file", "whole"))


def halves():
    """Every part, in two rigs side by side; each half's lines after it ended, and one count for both."""
    assert sorted(sum(HALVES, ())) == sorted(PARTS), "HALVES: every part once"
    runs = []
    for i, half in enumerate(HALVES):
        env = {**os.environ, "SET": ",".join(half), "SET_LANE": f"-{i}"}
        runs.append(subprocess.Popen([sys.executable, "-I", "-u", __file__], env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT))
    good = every_one = 0
    bad = []
    for half, run in zip(HALVES, runs):
        out = run.communicate()[0]
        print(out, end="", flush=True)
        m = re.search(r"^(\d+)/(\d+) checks PASS", out, re.M)
        good, every_one = good + int(m[1] if m else 0), every_one + int(m[2] if m else 1)
        if run.returncode and not (m and m[1] != m[2]):
            bad.append(f"FAIL  settings: {half[0]} .. {half[-1]} ended with {run.returncode}")
    print("".join(f"\n{x}" for x in bad) + f"\n{good}/{every_one} checks PASS" + (f"; FAIL: {every_one - good}" if good < every_one else ""))
    return 1 if bad or good < every_one else 0


def main():
    lt.ct.launch_ledger.part("settings")
    if os.environ.get("SELFTEST"):
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: run `just bench-build` first", file=sys.stderr)
        return 2
    wanted = [p for p in os.environ.get("SET", "").split(",") if p]
    if not wanted:
        return halves()
    sys.path.insert(0, str(lt.KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig(f"blik{LANE}", SCRATCH / "rig")
    rig.up(gui=True, mode="1280x800")
    kb = look = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        look = lt.Look(rig, kb)
        for name in wanted:
            t0 = time.monotonic()
            try:
                PARTS[name](look)
            except Exception as e:  # noqa: BLE001 - reported as a FAIL, the next part still runs
                check(f"{name} ran to its end", False, f"{type(e).__name__}: {e} at line {e.__traceback__.tb_next.tb_lineno if e.__traceback__.tb_next else 0}")
                for b in list(look.started):
                    print("NOTE ", [x for x in b.out if x.startswith("blik: settings") and "places" not in x][-2:], b.err[-2:])
                    look.stop(b)
            print(f"NOTE  part {name}: {time.monotonic() - t0:.1f} s")
    finally:
        for b in list(look.started if look else []):
            look.stop(b)
        if kb:
            kb.close()
        rig.down(quiet=True)
    results = lt.ct.RESULTS
    bad = [n for n, ok in results if not ok]
    lt.ct.launch_ledger.report("settings")
    print(f"\n{len(results) - len(bad)}/{len(results)} checks PASS" + (f"; FAIL: {len(bad)}" if bad else ""))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
