#!/usr/bin/env python
"""T-063 / T-074 acceptance test: blik's mpv-style IPC socket and its http:// pictures.

Runs blik (target/release/blik) in bench_kit's private headless sway - its own Wayland socket on
the GPU, never the owner's screen - and drives it the way the controller drives mpv:

  python -I scripts/ipc-test.py            (or: just ipc-test)

Checks (D-132, D-135 done-whens): every command gets the right reply; the events come in order
(playlist-next -> a playlist-pos change, a bound key -> a client-message); two windows with two
sockets never cross; after `quit` the socket is gone; a stale socket (blik killed) is replaced on
the next start and a live one is refused; a loopback http server that demands an Authorization
header serves a JPEG and a PNG (shown, each request carrying the header), a 404, a non-picture and
a 201 MB reply (errors, blik keeps running); an https:// line to a closed port is a connection
error (https itself: scripts/url-test.py, T-064); `--version` names the features, `[plugins] ipc =
false` refuses the flag and `[ipc] server = "auto"` opens a socket per pid (T-066); `loadlist ...
compare-pairs` opens pairs, next / prev / a jump move one pair, an odd list and `loadfile` are
refused, an append ends the pairs (T-159); a comic archive (T-086, DESIGN 26): its page count, the
pages in natural order named BOOK:PAGE, next, the cull keys and Delete refused with blik's line, the
grid's thumbnails drawn, the book unchanged; books in a folder's list (T-182, D-237): beside the
pictures in natural order, the cover's line, Enter opens one (viewer and grid, the mode kept), alt+Up
back at it, alt+r refused, c then 1 moves the book and u brings it back; the book's mark (T-183,
D-238): a plate in the cover's corner in the viewer and on the books' grid cells, none on a picture of
the same colour, and the book line on screen until it fades; an opened book's line names alt+up
back (T-189, D-239), from the command line and by Enter; a held Right over pictures slower to read
than the key repeat shows each one in turn, none skipped (T-185, D-240); nothing is written under
the scratch HOME; a list with `#BLIK-VIEW` lines shows its pictures turned alone, in the grid, a collage, a
compare and a view tile, and a write takes the turn over once (T-553; IPC=turned runs only this); a list, a crop and
a mark keep to their pictures when another program renames or takes the files (T-621; IPC=outside); a quit waits for the
copies that are being written, a second one for those that are begun (T-622; IPC=quitting); the
window answers while thousands of files are moved, named and turned back (T-623; IPC=many); the screen shows the file as it is
now, and stars, times and sharpness stay with their file (T-624; IPC=fresh); a video that cannot play or is very short
holds up nothing, and one with any name plays (T-625; IPC=videos); a link in a web page, clicked in Chromium and in Firefox,
shows its file in the file manager, and one that leads elsewhere a notice (T-620; IPC=links). Prints PASS / FAIL per check and exits non-zero on any
FAIL.

Every blik is started here and stopped by its recorded pid; the rig stops what it started.
"""

import hashlib
import http.server
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True  # importing suite_waits leaves no __pycache__ in scripts/
import launch_ledger  # noqa: E402 - T-241's inventory
import suite_waits  # noqa: E402
from suite_waits import drawing_stopped, frames_after, hold, key_done  # noqa: E402

sys.path.insert(0, str(ROOT / "bench"))
from mpv_ipc import one_shot  # noqa: E402
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
# two suites in one script: `ipc`, and `window` (scripts/window-test.py), each with its own rig and folder (T-631)
SUITE = os.environ.get("IPC_SUITE", "ipc")
SCRATCH = ROOT / "bench" / "scratch" / SUITE
# BLIK=/usr/bin/blik tests the installed package instead (the owner's package test).
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik"))
TOKEN = "Bearer t0k-ipc-test"
WAIT = 10.0

RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    launch_ledger.check()
    print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + detail) if detail and not ok else ''}", flush=True)
    return ok


def wait_for(pred, timeout=WAIT, step=0.02):
    return suite_waits.wait_for(pred, timeout, step)


class Blik:
    """One blik process: its socket, its stdout / stderr lines collected in threads."""

    def __init__(self, env, sock, *extra, verbose=True):
        self.sock = sock
        argv = [str(BLIK)] + (["--verbose"] if verbose else [])
        argv += [f"--input-ipc-server={sock}", *extra]
        self.out, self.err = [], []
        self.proc = subprocess.Popen(argv, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                     text=True, start_new_session=True)
        launch_ledger.started(self.proc.pid, "blik")
        for stream, sink in ((self.proc.stdout, self.out), (self.proc.stderr, self.err)):
            threading.Thread(target=self._pump, args=(stream, sink), daemon=True).start()

    @staticmethod
    def _pump(stream, sink):
        for line in stream:
            sink.append(line.rstrip("\n"))

    def showing(self, location):
        return any(line.startswith(f"blik: showing {location} ") for line in self.out)

    def failed(self, location):
        return next((line for line in self.err if line.startswith(f"blik: cannot decode {location}:")), None)

    def stop(self):
        """By the recorded pid only (never by name): SIGTERM, then SIGKILL."""
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(3)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(3)


class Client:
    """A controller connection: replies matched by request_id, events kept in arrival order."""

    def __init__(self, path):
        # Retry while refused: a stale file is there before the new blik has replaced it.
        self.s = wait_for(lambda: self._connect(path), WAIT)
        if not self.s:
            raise ConnectionRefusedError(f"no blik answers at {path} in {WAIT:.0f} s")
        self.rid = 0
        self.replies, self.events = {}, []
        self.lock = threading.Lock()
        threading.Thread(target=self._read, daemon=True).start()

    @staticmethod
    def _connect(path):
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            s.connect(str(path))
            return s
        except (FileNotFoundError, ConnectionRefusedError):
            s.close()
            return None

    def _read(self):
        buf = b""
        while True:
            try:
                chunk = self.s.recv(65536)
            except OSError:
                return
            if not chunk:
                return
            buf += chunk
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                msg = json.loads(line)
                with self.lock:
                    if "event" in msg:
                        self.events.append(msg)
                    else:
                        self.replies[msg.get("request_id")] = msg

    def raw(self, line):
        self.s.sendall(line.encode() + b"\n")

    def cmd(self, *args):
        self.rid += 1
        rid = self.rid
        self.raw(json.dumps({"command": list(args), "request_id": rid}))
        got = wait_for(lambda: self.replies.get(rid))
        return got or {"error": "no reply"}

    def ok(self, name, *args):
        r = self.cmd(*args)
        return check(name, r.get("error") == "success", json.dumps(r)), r.get("data")

    def mark(self):
        with self.lock:
            return len(self.events)

    def event(self, pred, since=0, timeout=WAIT):
        def find():
            with self.lock:
                return next((e for e in self.events[since:] if pred(e)), None)
        return wait_for(find, timeout)

    def prop(self, name, value, since=0, timeout=WAIT):
        return self.event(lambda e: e.get("event") == "property-change" and e.get("name") == name
                          and e.get("data") == value, since, timeout)

    def close(self):
        self.s.close()


def make_pictures(d):
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    d.mkdir(parents=True, exist_ok=True)
    out = []
    for i, rgb in enumerate([(200, 40, 40), (40, 200, 40), (40, 40, 200), (200, 200, 40), (40, 200, 200)]):
        p = d / f"pic{i}.jpg"
        Image.new("RGB", (320 + 40 * i, 240), rgb).save(p, quality=90)
        out.append(p)
    png = d / "pic.png"
    Image.new("RGBA", (300, 200), (255, 0, 255, 128)).save(png)
    return out, png


class Pictures(http.server.BaseHTTPRequestHandler):
    """The loopback server (T-074): every route demands the Authorization header."""
    files = {}
    log = []

    def do_GET(self):
        auth = self.headers.get("Authorization") == TOKEN
        Pictures.log.append((self.path, auth))
        if not auth:
            return self._send(401, b"", "text/plain")
        if self.path in Pictures.files:
            body, ctype = Pictures.files[self.path]
            return self._send(200, body, ctype)
        if self.path.startswith("/slow/"):
            # T-185: a read slower than the key repeat, so the read-ahead cannot keep up
            hold(0.15, "measured: the slow server's read time, slower than the key repeat")
            body, ctype = Pictures.files["/blob/a"]
            return self._send(200, body, ctype)
        if self.path == "/text":
            return self._send(200, b"this is not a picture\n", "text/plain")
        if self.path == "/big":
            self.send_response(200)
            self.send_header("Content-Type", "image/jpeg")
            self.send_header("Content-Length", str(201 * 1024 * 1024))
            self.end_headers()
            try:
                self.wfile.write(b"\xff\xd8\xff" + b"\0" * 1021)
            except OSError:
                pass
            return None
        return self._send(404, b"no such blob\n", "text/plain")

    def _send(self, code, body, ctype):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


def files_under(home):
    return sorted(str(p.relative_to(home)) for p in Path(home).rglob("*") if p.is_file())


def sway_title(rig_env, app_id="blik"):
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=rig_env, capture_output=True,
                                     text=True, check=True).stdout)
    found = []

    def walk(n):
        if n.get("app_id") == app_id:
            found.append((n.get("name"), n.get("focused")))
        for c in n.get("nodes", []) + n.get("floating_nodes", []):
            walk(c)
    walk(tree)
    return found


def sway_node(rig_env, pid):
    """The sway tree node of the window owned by `pid`, or None."""
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=rig_env, capture_output=True,
                                     text=True, check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("pid") == pid:
            return n
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def fullscreen(rig_env, pid):
    n = sway_node(rig_env, pid)
    return bool(n and n.get("fullscreen_mode"))


def grab(rig_env, r):
    """A window's pixels from grim's PPM: (width, height, RGB bytes)."""
    out = subprocess.run(["grim", "-t", "ppm", "-g", f"{r['x']},{r['y']} {r['width']}x{r['height']}", "-"],
                         env=rig_env, capture_output=True, check=True).stdout
    _, size, _, px = out.split(b"\n", 3)
    w, h = (int(x) for x in size.split())
    return w, h, px


def colour_boxes(shot, rgb, tol=40):
    """The bounding box of each run of columns holding `rgb` (a cover in the viewer, one per thumbnail in
    a grid row), sampled every 2nd pixel."""
    w, h, px = shot
    tops, bottoms = {}, {}
    for y in range(0, h, 2):
        row = y * w * 3
        for x in range(0, w, 2):
            i = row + x * 3
            if all(abs(px[i + c] - rgb[c]) <= tol for c in range(3)):
                tops.setdefault(x, y)
                bottoms[x] = y
    boxes = []
    for x in sorted(tops):
        if boxes and x - boxes[-1][2] <= 4:
            b = boxes[-1]
            boxes[-1] = (b[0], min(b[1], tops[x]), x, max(b[3], bottoms[x]))
        else:
            boxes.append((x, tops[x], x, bottoms[x]))
    return boxes


def corner_counts(shot, box, fw=0.35, fh=0.3):
    """Dark (a plate) and light (its text) pixels in the bottom-right corner of `box`."""
    w, _, px = shot
    x0, y0, x1, y1 = box
    dark = light = 0
    for y in range(int(y1 - (y1 - y0) * fh), y1 + 1):
        for x in range(int(x1 - (x1 - x0) * fw), x1 + 1):
            i = (y * w + x) * 3
            p = px[i:i + 3]
            dark += max(p) < 70
            light += min(p) > 180
    return dark, light


def light_in(shot, x0, y0, x1, y1):
    """Light pixels (text on a plate) in a region."""
    w, h, px = shot
    n = 0
    for y in range(max(0, y0), min(h, y1)):
        for x in range(max(0, x0), min(w, x1)):
            i = (y * w + x) * 3
            n += min(px[i:i + 3]) > 180
    return n


def run(rig, kb):
    env = rig.env_for("blik", fresh=True)
    drv = rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    pics, png = make_pictures(SCRATCH / "pics")
    started = []

    def start(sock, *extra, verbose=True):
        b = Blik(env, sock, *extra, verbose=verbose)
        started.append(b)
        return b

    try:
        # ---- window A: an idle start, driven like the controller drives mpv ----
        sock_a = rt / "blik-a.sock"
        a = start(sock_a, "--image-display-duration=inf", f"--http-header-fields=Authorization: {TOKEN}")
        check("A: the socket appears (idle start, nothing named)", wait_for(lambda: sock_a.exists()))
        check("A: the socket is owner-only", sock_a.exists() and (sock_a.stat().st_mode & 0o077) == 0)
        ca = Client(sock_a)
        for i, name in enumerate(["time-pos", "playlist-pos", "playlist-count", "focused", "pause", "path"], 1):
            ca.ok(f"A: observe_property {name}", "observe_property", i, name)
        check("A: first events carry the idle values (playlist-pos -1, count 0, pause false)",
              ca.prop("playlist-pos", -1) and ca.prop("playlist-count", 0) and ca.prop("pause", False))
        check("A: time-pos is observed and stays null",
              ca.event(lambda e: e.get("name") == "time-pos" and "data" not in e))
        _, pos = ca.ok("A: get_property playlist-pos", "get_property", "playlist-pos")
        check("A: playlist-pos is -1 while empty", pos == -1, str(pos))

        pl = SCRATCH / "a.pl"
        pl.write_text("#EXTM3U\n" + "\n".join(str(p) for p in pics[:3]) + "\n")
        m = ca.mark()
        ca.ok("A: loadlist replace", "loadlist", str(pl), "replace")
        check("A: loadlist -> playlist-pos 0, count 3", ca.prop("playlist-pos", 0, m) and ca.prop("playlist-count", 3, m))
        check("A: the first picture is shown", wait_for(lambda: a.showing(pics[0])))
        check("A: the window is focused (guard before keys)", ca.prop("focused", True)
              and wait_for(lambda: any(f for _, f in sway_title(drv))))

        m = ca.mark()
        ca.ok("A: playlist-next", "playlist-next")
        check("A: next -> a playlist-pos 1 event", ca.prop("playlist-pos", 1, m))
        check("A: the second picture is shown", wait_for(lambda: a.showing(pics[1])))
        m = ca.mark()
        ca.ok("A: playlist-prev", "playlist-prev")
        check("A: prev -> playlist-pos 0", ca.prop("playlist-pos", 0, m))
        m = ca.mark()
        ca.ok("A: set_property playlist-pos 2", "set_property", "playlist-pos", 2)
        check("A: set -> playlist-pos 2, path follows", ca.prop("playlist-pos", 2, m) and ca.prop("path", str(pics[2]), m))
        r = ca.cmd("playlist-next")
        check("A: playlist-next at the end is an error (no wrap)", r.get("error") not in (None, "success", "no reply"), json.dumps(r))
        r = ca.cmd("set_property", "playlist-pos", 9)
        check("A: playlist-pos out of range is an error", r.get("error") not in (None, "success", "no reply"), json.dumps(r))
        _, n = ca.ok("A: get_property playlist-count", "get_property", "playlist-count")
        check("A: playlist-count 3", n == 3, str(n))
        _, path = ca.ok("A: get_property path", "get_property", "path")
        check("A: path is the third picture", path == str(pics[2]), str(path))
        got, closed = one_shot(sock_a, ['{"command":["get_property","path"],"request_id":7}'])
        check("A: a client that closes its sending side (`echo ... | socat -`) gets its reply, then the close (T-408)",
              closed and [r.get("data") for r in got if r.get("request_id") == 7] == [str(pics[2])], (closed, got))

        m = ca.mark()
        ca.ok("A: loadfile append", "loadfile", str(pics[3]), "append")
        ca.ok("A: loadfile append-play", "loadfile", str(pics[4]), "append-play")
        check("A: appends -> count 5, the shown picture stays", ca.prop("playlist-count", 5, m)
              and ca.cmd("get_property", "playlist-pos").get("data") == 2)

        m = ca.mark()
        ca.ok("A: set_property pause true", "set_property", "pause", True)
        check("A: pause -> event true", ca.prop("pause", True, m))
        m = ca.mark()
        ca.ok("A: set_property pause false", "set_property", "pause", False)
        check("A: pause -> event false", ca.prop("pause", False, m))

        # The slideshow: mpv's image-display-duration; loop-file inf holds it (the controller's GIF
        # rule).
        m = ca.mark()
        ca.ok("A: image-display-duration 1", "set_property", "image-display-duration", 1)
        check("A: the slideshow moves on by itself (2 -> 3)", ca.prop("playlist-pos", 3, m, timeout=4))
        ca.ok("A: loop-file inf", "set_property", "loop-file", "inf")
        m = ca.mark()
        hold(2.5, "measured: 2.5 s, past two 1 s slideshow intervals, in which the picture must stay")
        check("A: loop-file inf holds the picture", not ca.event(lambda e: e.get("name") == "playlist-pos", m, timeout=0.1))
        ca.ok("A: loop-file no", "set_property", "loop-file", "no")
        check("A: loop-file no lets it move on (3 -> 4)", ca.prop("playlist-pos", 4, m, timeout=4))
        m = ca.mark()
        hold(2.5, "measured: 2.5 s, past two 1 s slideshow intervals, in which the last picture must stay")
        check("A: the last picture stays (no wrap, no stop)", not ca.event(lambda e: e.get("name") == "playlist-pos", m, timeout=0.1))
        ca.ok("A: image-display-duration inf", "set_property", "image-display-duration", "inf")
        _, d = ca.ok("A: get_property image-display-duration", "get_property", "image-display-duration")
        check("A: image-display-duration reads inf", d == "inf", str(d))

        ca.ok("A: force-media-title", "set_property", "force-media-title", "keep 3/40: a.jpg")
        check("A: the window title is the forced one",
              wait_for(lambda: any(t == "keep 3/40: a.jpg" for t, _ in sway_title(drv))), str(sway_title(drv)))
        ca.ok("A: force-media-title cleared", "set_property", "force-media-title", "")
        ca.ok("A: show-text", "show-text", "playing 3 of someone", 4000)
        # T-392 (D-379): the controller's rating, U+2605 filled and U+2606 empty stars, in its toast and
        # its panel; from eframe 0.37 (0.6.103) to 0.6.129 blik's text font had no glyph for either
        # (boxes)
        stars = "\u2605\u2605\u2605\u2606\u2606"
        n0 = len(a.out)
        ca.ok("A: show-text with stars", "show-text", "Title  " + stars, 4000)
        ca.ok("A: osd-overlay ass-events", "osd-overlay", 42, "ass-events", "{\\b1}Title{\\b0}\\N" + stars + " 3.5")
        glyphs = lambda: [x for x in a.out[n0:] if " glyphs missing " in x]  # noqa: E731
        wait_for(lambda: len(glyphs()) >= 2, 3)
        check("A: show-text and osd-overlay draw the controller's stars (no glyph missing)",
              len(glyphs()) >= 2 and all(" glyphs missing 0 " in x for x in glyphs()), glyphs())
        ca.ok("A: osd-overlay none", "osd-overlay", 42, "none", "")
        ca.ok("A: blik toggle_info", "blik", "toggle_info")
        ca.ok("A: blik toggle_info again", "blik", "toggle_info")
        r = ca.cmd("blik", "no_such_command")
        check("A: an unknown blik command is an error", r.get("error") not in (None, "success", "no reply"), json.dumps(r))
        ca.raw("this is not json")
        check("A: a bad line gets an error reply with request_id 0",
              wait_for(lambda: ca.replies.get(0)) and ca.replies[0].get("error") != "success")
        r = ca.cmd("set_property", "playlist-count", 3)
        check("A: a read-only property refuses", r.get("error") == "property unavailable", json.dumps(r))

        # Keys: the controller's keybind -> script-message comes back as a client-message, in order
        # after a next.
        ca.ok("A: keybind j", "keybind", "j", "script-message ctl ocount")
        ca.ok("A: keybind Tab", "keybind", "Tab", "script-message ctl info")
        ca.ok("A: keybind B (shift+b)", "keybind", "B", "script-message ctl shiftb")
        ca.ok("A: keybind 1 (over blik's own cull key)", "keybind", "1", "script-message ctl rate 1")
        if not check("A: focus guard before keys", ca.cmd("get_property", "focused").get("data") is True):
            raise RuntimeError("blik A is not focused - no key sent")
        m = ca.mark()
        ca.ok("A: playlist-prev before the keys", "playlist-prev")
        kb.tap("j")
        kb.tap("Tab")
        kb.tap("shift+b")
        kb.tap("1")
        got = [ca.event(lambda e, w=w: e.get("event") == "client-message" and e.get("args") == w, m)
               for w in (["ctl", "ocount"], ["ctl", "info"], ["ctl", "shiftb"], ["ctl", "rate", "1"])]
        check("A: each bound key sent its client-message", all(got), str(ca.events[m:]))
        with ca.lock:
            seq = [e for e in ca.events[m:] if e.get("event") == "client-message"
                   or (e.get("event") == "property-change" and e.get("name") == "playlist-pos")]
        check("A: events in order: playlist-pos change, then the key messages",
              len(seq) >= 5 and seq[0].get("name") == "playlist-pos"
              and [e.get("args") for e in seq[1:5]] == [["ctl", "ocount"], ["ctl", "info"], ["ctl", "shiftb"], ["ctl", "rate", "1"]],
              str(seq))
        ca.ok("A: keybind n -> playlist-next (a non-message command)", "keybind", "n", "playlist-next")
        m = ca.mark()
        kb.tap("n")
        check("A: the bound n moved the list", ca.prop("playlist-pos", 4, m))

        # ---- window B: a second socket never crosses with A ----
        sock_b = rt / "blik-b.sock"
        b = start(sock_b, f"--http-header-fields=Authorization: {TOKEN}")
        cb = Client(sock_b)
        cb.ok("B: observe playlist-pos", "observe_property", 2, "playlist-pos")
        cb.ok("B: observe focused", "observe_property", 4, "focused")
        cb.ok("B: keybind j", "keybind", "j", "script-message b-only")
        ma = ca.mark()
        mb = cb.mark()
        cb.ok("B: loadfile replace", "loadfile", str(pics[0]), "replace")
        cb.ok("B: loadfile append", "loadfile", str(pics[1]), "append")
        cb.ok("B: playlist-next", "playlist-next")
        check("B: its own playlist-pos 1", cb.prop("playlist-pos", 1, mb))
        if check("B: focus guard before its key", wait_for(lambda: cb.cmd("get_property", "focused").get("data") is True)):
            kb.tap("j")
            check("B: its key came to B", cb.event(lambda e: e.get("args") == ["b-only"], mb))
        hold(0.5, "measured: 0.5 s after B's key in which A must see none of B's events")
        with ca.lock:
            leaked = [e for e in ca.events[ma:] if not (e.get("event") == "property-change" and e.get("name") == "focused")]
        check("A <-> B: A saw nothing of B (only its own focus change)", not leaked, str(leaked))
        check("A <-> B: A still at 4 with 5 items", ca.cmd("get_property", "playlist-pos").get("data") == 4
              and ca.cmd("get_property", "playlist-count").get("data") == 5)
        live = start(sock_b)
        check("a live socket is refused (exit 1, B untouched)", wait_for(lambda: live.proc.poll() == 1)
              and any("in use" in line for line in live.err) and cb.cmd("get_property", "playlist-count").get("data") == 2,
              str(live.err))

        # ---- T-159 (D-217): loadlist ... compare-pairs, the controller's source / copy pairs ----
        sock_p = rt / "blik-p.sock"
        pw = start(sock_p)
        cp = Client(sock_p)
        cp.ok("P: observe playlist-pos", "observe_property", 1, "playlist-pos")
        ppl = SCRATCH / "pairs.txt"
        ppl.write_text("\n".join(str(p) for p in pics[:4]) + "\n")
        m = cp.mark()
        cp.ok("P: loadlist compare-pairs", "loadlist", str(ppl), "compare-pairs")
        check("P: compare on with 2 pairs, the active pane the pair's second (pos 1)",
              wait_for(lambda: "blik: compare on (pairs 2)" in pw.out) and cp.prop("playlist-pos", 1, m))
        m = cp.mark()
        cp.ok("P: playlist-next", "playlist-next")
        check("P: next moves one pair (pos 3)", cp.prop("playlist-pos", 3, m))
        m = cp.mark()
        cp.ok("P: playlist-prev", "playlist-prev")
        check("P: prev moves one pair back (pos 1)", cp.prop("playlist-pos", 1, m))
        m = cp.mark()
        cp.ok("P: set_property playlist-pos 2", "set_property", "playlist-pos", 2)
        check("P: a jump lands on the pair holding it (pos 3)", cp.prop("playlist-pos", 3, m))
        odd = SCRATCH / "pairs-odd.txt"
        odd.write_text("\n".join(str(p) for p in pics[:3]) + "\n")
        r = cp.cmd("loadlist", str(odd), "compare-pairs")
        check("P: an odd list is refused, saying why", "even count of pictures, got 3" in str(r.get("error")), json.dumps(r))
        check("P: the refused list left the pairs as they were (4 items, pos 3)",
              cp.cmd("get_property", "playlist-count").get("data") == 4
              and cp.cmd("get_property", "playlist-pos").get("data") == 3)
        r = cp.cmd("loadfile", str(pics[0]), "compare-pairs")
        check("P: loadfile compare-pairs is refused (a list only)", r.get("error") not in (None, "success", "no reply"),
              json.dumps(r))
        cp.ok("P: loadfile append (the list turns odd)", "loadfile", str(pics[4]), "append")
        m = cp.mark()
        cp.ok("P: playlist-prev after the append", "playlist-prev")
        check("P: the pairs ended, compare stays: prev moves the active pane alone (pos 1, the reference skipped)",
              wait_for(lambda: "blik: compare pairs ended" in pw.out) and cp.prop("playlist-pos", 1, m)
              and "blik: compare off" not in pw.out)
        cp.close()
        pw.stop()

        # ---- T-074: http:// pictures from a loopback server that demands the header ----
        Pictures.files = {"/blob/a": (pics[0].read_bytes(), "image/jpeg"), "/blob/b": (png.read_bytes(), "image/png")}
        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Pictures)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{srv.server_address[1]}"
        home_before = files_under(env["HOME"])
        # D-474: a list of two servers gives the login to neither, and says so
        two = [f"{base}/two-servers", "https://127.0.0.1:1/two-servers"]
        upl = SCRATCH / "urls.pl"
        upl.write_text("\n".join(two) + "\n")
        cb.ok("B: loadlist of two servers", "loadlist", str(upl), "replace")
        line = wait_for(lambda: b.failed(two[0]))
        check("B: a list of two servers: the picture is asked for without the login (401)",
              line and "401" in line and set(Pictures.log) == {("/two-servers", False)}, f"{line} {Pictures.log}")
        check("B: and blik says that nobody got it", wait_for(
            lambda: any("header fields go to nobody: the list names 2 servers" in x for x in b.out)), str(b.out[-3:]))
        Pictures.log.clear()
        # a list of one server gets it; the address of another one added to it does not
        urls = [f"{base}/blob/a", f"{base}/blob/b", f"{base}/missing", f"{base}/text", f"{base}/big",
                "https://127.0.0.1:1/blob/x"]
        upl.write_text("\n".join(urls[:5]) + "\n")
        cb.ok("B: loadlist of URLs", "loadlist", str(upl), "replace")
        cb.ok("B: another server's address appended", "loadfile", urls[5], "append")
        check("B: a JPEG over http is shown", wait_for(lambda: b.showing(urls[0])), str(b.err[-3:]))
        for i, (u, want) in enumerate(zip(urls, [None, None, "404", "", "200 MB cap", "refused"])):
            if i == 0:
                continue
            cb.ok(f"B: go to URL {i}", "set_property", "playlist-pos", i)
            if want is None:
                check(f"B: URL {i} (a PNG) is shown", wait_for(lambda u=u: b.showing(u)), str(b.err[-3:]))
            else:
                line = wait_for(lambda u=u: b.failed(u))
                check(f"B: URL {i} is an error on the canvas ({want or 'not a picture'})",
                      line and want in line, str(line))
        check("B: blik keeps running after the bad URLs", cb.cmd("get_property", "playlist-count").get("data") == 6)
        pic_reqs = [(p, ok) for p, ok in Pictures.log if p.startswith("/blob/")]
        check("every picture request carried the Authorization header",
              pic_reqs and all(ok for _, ok in Pictures.log), str(Pictures.log))
        check("nothing written under the scratch HOME by the URL pictures",
              files_under(env["HOME"]) == home_before, str(set(files_under(env["HOME"])) - set(home_before)))

        # URLs on the command line: `blik http://...`
        sock_c = rt / "blik-c.sock"
        c = start(sock_c, f"--http-header-fields=Authorization: {TOKEN}", urls[1], urls[0])
        check("blik URL URL: the first one is shown", wait_for(lambda: c.showing(urls[1])), str(c.err[-3:]))
        cc = Client(sock_c)
        check("blik URL URL: a list of two", cc.cmd("get_property", "playlist-count").get("data") == 2)

        # ---- T-185 (D-240): a held Right waits for each picture when the reads are slow ----
        slow = [f"{base}/slow/{i}" for i in range(30)]
        sock_r = rt / "blik-r.sock"
        r = start(sock_r, f"--http-header-fields=Authorization: {TOKEN}", *slow)
        cr = Client(sock_r)
        check("riffle: the first slow picture is shown", wait_for(lambda: r.showing(slow[0]), timeout=10),
              str(r.err[-3:]))
        if not check("riffle: focus guard before keys", wait_for(
                lambda: cr.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("the riffle window is not focused - no key sent")
        kb.tap("Right", hold=3.0)
        frames_after(r, len(r.out), 2, 4.5)  # two frames after the key up: the repeats ended
        places = [int(x.split("(", 1)[1].split("/", 1)[0]) for x in r.out
                  if x.startswith(f"blik: showing {base}/slow/")]
        pos = cr.cmd("get_property", "playlist-pos").get("data")
        waits = sum(x == "blik: held next waits for the picture" for x in r.out)
        check("riffle: a held Right over slow reads showed several pictures (>= 5)", len(places) >= 5, str(places))
        check("riffle: every shown place follows the last (none skipped)",
              places == list(range(1, len(places) + 1)), str(places))
        check("riffle: at key up the cursor is on the last shown picture or one past it",
              isinstance(pos, int) and places and pos + 1 in (places[-1], places[-1] + 1), f"pos {pos}, {places[-3:]}")
        check("riffle: repeats waited for the picture", waits > 0, f"{waits} waits")
        cr.ok("riffle: quit", "quit")
        check("riffle: exits", wait_for(lambda: r.proc.poll() is not None, timeout=5))

        # ---- quit: reply, shutdown event, exit, socket gone ----
        for name, cl, proc, sock in (("A", ca, a, sock_a), ("C", cc, c, sock_c)):
            m = cl.mark()
            cl.ok(f"{name}: quit", "quit")
            check(f"{name}: a shutdown event", cl.event(lambda e: e.get("event") == "shutdown", m))
            check(f"{name}: blik exits", wait_for(lambda p=proc: p.proc.poll() is not None, timeout=5))
            check(f"{name}: the socket is gone after quit", not sock.exists())

        # ---- a stale socket (blik killed) is replaced on the next start ----
        os.killpg(b.proc.pid, signal.SIGKILL)  # B's own process group, recorded at start
        b.proc.wait(5)
        check("B killed: its socket file stays behind (stale)", sock_b.exists())
        d = start(sock_b)
        cd = Client(sock_b)
        check("a stale socket is replaced on the next start", cd.cmd("get_property", "playlist-count").get("data") == 0)
        cd.ok("D: quit", "quit")
        check("D: exits and removes the socket", wait_for(lambda: d.proc.poll() is not None, timeout=5) and not sock_b.exists())

        # ---- T-080: --keys=mpv, mpv's keys where they show on a picture (D-154) ----
        sock_k = rt / "blik-k.sock"
        k = start(sock_k, "--keys=mpv", *map(str, pics[:3]))
        ck = Client(sock_k)
        ck.ok("K: observe playlist-pos", "observe_property", 1, "playlist-pos")
        ck.ok("K: observe pause", "observe_property", 2, "pause")
        check("K: the first picture is shown", wait_for(lambda: k.showing(pics[0])))
        if not check("K: focus guard before keys", wait_for(
                lambda: ck.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("blik K is not focused - no key sent")
        m = ck.mark()
        kb.tap("shift+period")
        check("K: > -> next (playlist-pos 1)", ck.prop("playlist-pos", 1, m))
        m = ck.mark()
        kb.tap("Return")
        check("K: Enter -> next (playlist-pos 2)", ck.prop("playlist-pos", 2, m))
        m = ck.mark()
        kb.tap("shift+comma")
        check("K: < -> previous (playlist-pos 1)", ck.prop("playlist-pos", 1, m))
        m = ck.mark()
        kb.tap("space")
        check("K: Space -> pause true", ck.prop("pause", True, m))
        m = ck.mark()
        kb.tap("space")
        check("K: Space again -> pause false", ck.prop("pause", False, m))
        kb.tap("f")
        check("K: f -> fullscreen", wait_for(lambda: fullscreen(drv, k.proc.pid)))
        kb.tap("Escape")
        check("K: Esc -> windowed again", wait_for(lambda: not fullscreen(drv, k.proc.pid)))
        n0 = len(k.out)
        kb.tap("Escape")
        key_done(k, n0, 1.5)  # the frame after Esc's began: a quit would have closed the window
        check("K: Esc while windowed does not quit", k.proc.poll() is None
              and ck.cmd("get_property", "playlist-count").get("data") == 3)
        n0 = len(k.out)
        kb.tap("Delete")
        kb.tap("alt+BackSpace")
        suite_waits.keys_done(k, n0, 2, 1.5)
        hold(0.5, "measured: 0.5 s after the keys in which no trash may happen (the trash runs on a worker, D-107)")
        check("K: Delete trashes nothing (the shown file stays)", pics[1].exists() and k.proc.poll() is None)
        kb.tap("shift+Return")
        check("K: Shift+Enter opens the grid (D-155)", wait_for(lambda: "blik: grid on" in k.out))
        kb.tap("F8")
        check("K: F8 closes it", wait_for(lambda: "blik: grid off" in k.out))
        kb.tap("q")
        check("K: q quits, the socket is gone",
              wait_for(lambda: k.proc.poll() is not None, timeout=5) and not sock_k.exists())

        # Without the flag, Enter is still blik's grid: no playlist change.
        sock_l = rt / "blik-l.sock"
        lw = start(sock_l, *map(str, pics[:3]))
        cl = Client(sock_l)
        cl.ok("L: observe playlist-pos", "observe_property", 1, "playlist-pos")
        check("L: the first picture is shown", wait_for(lambda: lw.showing(pics[0])))
        if not check("L: focus guard before keys", wait_for(
                lambda: cl.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("blik L is not focused - no key sent")
        m = cl.mark()
        n0 = len(lw.out)
        kb.tap("Return")
        key_done(lw, n0, 3.0)  # Enter's frame ran
        cl.cmd("get_property", "playlist-pos")  # a fence: an event from that frame comes before this reply
        with cl.lock:
            moved = [e for e in cl.events[m:] if e.get("name") == "playlist-pos"]
        check("L: without --keys, Enter does not move the list", not moved, str(moved))
        cl.ok("L: quit", "quit")
        check("L: exits", wait_for(lambda: lw.proc.poll() is not None, timeout=5))
        r = subprocess.run([str(BLIK), "--keys=vim"], env=env, capture_output=True, text=True, timeout=10)
        check("--keys=vim is refused (exit 2, names the profiles)",
              r.returncode == 2 and "unknown key profile 'vim'" in r.stderr and "mpv" in r.stderr, r.stderr[:200])

        # ---- T-081 (DESIGN 19): a big JPEG paints first from the scaled decode, zoom brings the full ----
        from PIL import Image  # noqa: PLC0415 (only the test needs it)
        big = SCRATCH / "pics" / "big-40mp.jpg"
        Image.radial_gradient("L").resize((8000, 5000)).convert("RGB").save(big, quality=90)
        sock_z = rt / "blik-z.sock"
        z = start(sock_z, str(big))
        cz = Client(sock_z)
        check("Z: the big JPEG is shown", wait_for(lambda: z.showing(big), timeout=20))
        first = next((x for x in z.out if x.startswith(f"blik: showing {big} ")), "")
        m_tex = re.search(r" texture (\d+)x(\d+) (fit|full)", first)
        check("Z: first paint is a scaled texture, not the full 8000x5000",
              bool(m_tex) and m_tex.group(3) == "fit" and int(m_tex.group(1)) < 8000, first)
        if not check("Z: focus guard before keys", wait_for(
                lambda: cz.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("blik Z is not focused - no key sent")
        kb.tap("equal")
        kb.tap("equal")
        check("Z: zooming in brings the full frame (texture 8000x5000)",
              wait_for(lambda: any(x.startswith(f"blik: full {big} texture 8000x5000") for x in z.out), timeout=20),
              str([x for x in z.out if x.startswith("blik: full")][-1:]))
        cz.ok("Z: quit", "quit")
        check("Z: exits", wait_for(lambda: z.proc.poll() is not None, timeout=5))

        # ---- T-086 (DESIGN 26): a comic archive, its pages over the socket, view-only, the grid ----
        src = SCRATCH / "book" / "src"
        src.mkdir(parents=True, exist_ok=True)
        # Stored out of order with a ComicInfo.xml; the pages are p1, p2, p10 (red, green, blue).
        for name, pic in (("p1.jpg", pics[0]), ("p2.jpg", pics[1]), ("p10.jpg", pics[2])):
            (src / name).write_bytes(pic.read_bytes())
        (src / "ComicInfo.xml").write_text("<ComicInfo/>\n")
        book = SCRATCH / "book" / "book.cbz"
        book.unlink(missing_ok=True)
        subprocess.run(["bsdtar", "-c", "-f", str(book), "--format", "zip", "p10.jpg", "p2.jpg", "p1.jpg",
                        "ComicInfo.xml"], cwd=src, check=True)
        book_sum = hashlib.sha256(book.read_bytes()).hexdigest()
        sock_k = rt / "blik-k.sock"
        k = start(sock_k, str(book))
        ck = Client(sock_k)
        _, n = ck.ok("book: get_property playlist-count", "get_property", "playlist-count")
        check("book: a book of 3 pictures and a ComicInfo.xml has 3 pages", n == 3, str(n))
        want = [f"{book}:{x}" for x in ("p1.jpg", "p2.jpg", "p10.jpg")]
        check("book: the first page is shown", wait_for(lambda: k.showing(want[0]), timeout=20), str(k.out[-3:]))
        check("book: the line names its pages and the key back (T-189)",
              "blik: book opened book.cbz: 3 pages - alt+up goes back" in k.out, str(k.out[-3:]))
        order = []
        for i in range(3):
            ck.cmd("set_property", "playlist-pos", i)
            order.append(ck.cmd("get_property", "path").get("data"))
        check("book: the pages in natural order, each path BOOK:PAGE", order == want, str(order))
        ck.ok("book: back to page 1", "set_property", "playlist-pos", 0)
        m = ck.mark()
        ck.ok("book: observe playlist-pos", "observe_property", 1, "playlist-pos")
        ck.ok("book: playlist-next", "playlist-next")
        check("book: next -> page 2 (playlist-pos 1, shown)", ck.prop("playlist-pos", 1, m)
              and wait_for(lambda: k.showing(want[1])))
        if not check("book: focus guard before keys", wait_for(
                lambda: ck.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("the book window is not focused - no key sent")
        line = "a page inside a comic archive is view-only"
        for key in ("1", "Delete"):
            before = sum(line in x for x in k.out)
            kb.tap(key)
            check(f"book: {key} on a page is refused with blik's line",
                  wait_for(lambda b=before: sum(line in x for x in k.out) > b, timeout=5), str(k.out[-3:]))
        for key, pos in (("Right", 2), ("Left", 1)):
            m = ck.mark()
            kb.tap(key)
            check(f"book: {key} -> page {pos + 1} (playlist-pos {pos})", ck.prop("playlist-pos", pos, m, timeout=5))
        check("book: still 3 pages, page 2 shown", ck.cmd("get_property", "playlist-count").get("data") == 3
              and ck.cmd("get_property", "path").get("data") == want[1])
        kb.tap("Return")
        check("book: Enter opens the grid", wait_for(lambda: "blik: grid on" in k.out, timeout=5), str(k.out[-3:]))
        node = sway_node(drv, k.proc.pid)
        r = node["rect"] if node else {"x": 0, "y": 0, "width": 0, "height": 0}

        def shares():
            img = subprocess.run(["grim", "-t", "ppm", "-g", f"{r['x']},{r['y']} {r['width']}x{r['height']}", "-"],
                                 env=drv, capture_output=True, check=True).stdout.split(b"\n", 3)[3]
            out = []
            for rgb in ((200, 40, 40), (40, 200, 40), (40, 40, 200)):
                n_px = hit = 0
                for i in range(0, len(img) - 2, 3 * 7):
                    n_px += 1
                    hit += all(abs(img[i + c] - rgb[c]) <= 40 for c in range(3))
                out.append(hit / max(1, n_px))
            return out
        got = wait_for(lambda: (lambda s: s if min(s) > 0.002 else None)(shares()), timeout=10) or shares()
        check("book: the grid draws each page's thumbnail (red, green, blue each on screen)",
              min(got) > 0.002, " ".join(f"{x:.4f}" for x in got))
        ck.ok("book: quit", "quit")
        check("book: exits", wait_for(lambda: k.proc.poll() is not None, timeout=5))
        check("book: the book is unchanged", hashlib.sha256(book.read_bytes()).hexdigest() == book_sum)
        for bad, words in ((SCRATCH / "book" / "junk.cbz", "blik cannot read this comic archive"),
                           (SCRATCH / "book" / "none.cbz", "no pictures in")):
            if "junk" in bad.name:
                bad.write_bytes(b"not an archive, only words\n")
            else:
                bad.unlink(missing_ok=True)
                subprocess.run(["bsdtar", "-c", "-f", str(bad), "--format", "zip", "ComicInfo.xml"], cwd=src,
                               check=True)
            r2 = subprocess.run([str(BLIK), str(bad)], env=env, capture_output=True, text=True, timeout=10)
            check(f"{bad.name}: refused at the start (exit 1, blik's words)",
                  r2.returncode == 1 and words in r2.stderr, r2.stderr.strip()[:200])
        r2 = subprocess.run([str(BLIK), str(book), str(pics[0])], env=env, capture_output=True, text=True,
                            timeout=10)
        check("a book among other files is refused (exit 2)",
              r2.returncode == 2 and "a comic archive opens alone" in r2.stderr, r2.stderr.strip()[:200])

        # ---- T-182 (D-237): books in a folder's list - Enter opens, alt+Up back, the cull keys move it ----
        shelf, shelf_t = SCRATCH / "shelf", SCRATCH / "shelf-target"
        for d in (shelf, shelf_t):
            if d.exists():
                for f in d.iterdir():
                    f.unlink()
                d.rmdir()
            d.mkdir(parents=True)
        (shelf / "a1.jpg").write_bytes(pics[0].read_bytes())
        (shelf / "a10.jpg").write_bytes(pics[1].read_bytes())
        (shelf / "a2.cbz").write_bytes(book.read_bytes())
        (shelf / "a3.cbr").write_bytes(book.read_bytes())  # a zip named .cbr, as two of the owner's are
        shelf_cfg = SCRATCH / "shelf.toml"
        shelf_cfg.write_text(f'[targets]\n1 = "{shelf_t}"\n')
        sock_s = rt / "blik-shelf.sock"
        sh = start(sock_s, "--config", str(shelf_cfg), str(shelf))
        cs = Client(sock_s)
        names = ["a1.jpg", "a2.cbz", "a3.cbr", "a10.jpg"]
        check("shelf: the list holds 2 pictures and 2 books", wait_for(
            lambda: cs.cmd("get_property", "playlist-count").get("data") == 4, timeout=20))
        order = []
        for i in range(4):
            cs.cmd("set_property", "playlist-pos", i)
            order.append(cs.cmd("get_property", "path").get("data"))
        check("shelf: books beside the pictures in natural order", order == [str(shelf / x) for x in names],
              str(order))
        cs.ok("shelf: to the .cbz", "set_property", "playlist-pos", 1)
        check("shelf: the book is shown by its cover (page 1)",
              wait_for(lambda: sh.showing(shelf / "a2.cbz"), timeout=20), str(sh.out[-3:]))
        check("shelf: the book's line names it and its pages",
              wait_for(lambda: "blik: book line a2.cbz: a comic book, 3 pages - Enter opens it" in sh.out,
                       timeout=5), str(sh.out[-3:]))
        # T-183 (D-238): the mark on the cover, the line on screen (H-102 did not see it), none on a picture
        RED = (200, 40, 40)  # the book's cover (p1) and a1.jpg alike
        node_s = sway_node(drv, sh.proc.pid)
        rs = node_s["rect"] if node_s else {"x": 0, "y": 0, "width": 0, "height": 0}

        def cover_corner():
            shot = grab(drv, rs)
            boxes = colour_boxes(shot, RED)
            return (corner_counts(shot, boxes[0]) if len(boxes) == 1 else None), shot
        def mark_shown():
            c = cover_corner()
            return c if c[0] and c[0][0] >= 150 and c[0][1] >= 10 else None
        got = wait_for(mark_shown, timeout=5) or cover_corner()
        check("shelf: the book's mark sits in its cover's corner in the viewer (dark plate, light text)",
              bool(got[0]) and got[0][0] >= 150 and got[0][1] >= 10, f"dark, light {got[0]}")
        sw, shh, _ = got[1]
        line_px = light_in(got[1], 0, shh - 45, min(sw, 900), shh)
        check("shelf: the book line is on screen (bottom left)", line_px >= 30, f"{line_px} light px")
        check("shelf: the line fades (5 s)", wait_for(lambda: "blik: status faded" in sh.out, timeout=9))
        after = wait_for(lambda: (c := cover_corner()) and light_in(c[1], 0, shh - 45, min(sw, 900), shh) < 5 and c,
                         0.9) or cover_corner()
        faded_px = light_in(after[1], 0, shh - 45, min(sw, 900), shh)
        check("shelf: after the fade the line is gone, the mark stays",
              faded_px < 5 and bool(after[0]) and after[0][0] >= 150, f"line {faded_px} px, mark {after[0]}")
        cs.ok("shelf: to a1.jpg (a picture of the cover's colour)", "set_property", "playlist-pos", 0)
        wait_for(lambda: sh.showing(shelf / "a1.jpg"), timeout=10)
        pic = wait_for(lambda: (c := cover_corner()) and c[0] and c[0][0] < 10 and c[0][1] < 3 and c, 0.9) \
            or cover_corner()
        check("shelf: no mark on a picture", bool(pic[0]) and pic[0][0] < 10 and pic[0][1] < 3, f"dark, light {pic[0]}")
        cs.ok("shelf: back to the .cbz", "set_property", "playlist-pos", 1)
        wait_for(lambda: cs.cmd("get_property", "path").get("data") == str(shelf / "a2.cbz"), timeout=5)
        if not check("shelf: focus guard before keys", wait_for(
                lambda: cs.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("the shelf window is not focused - no key sent")

        def path_now():
            return cs.cmd("get_property", "path").get("data")

        def count_now():
            return cs.cmd("get_property", "playlist-count").get("data")
        kb.tap("Return")
        check("shelf: Enter on a book opens it (3 pages, page 1)", wait_for(
            lambda: count_now() == 3 and path_now() == f"{shelf / 'a2.cbz'}:p1.jpg", timeout=10),
            str(sh.out[-3:]))
        check("shelf: Enter on a book does not toggle the grid", "blik: grid on" not in sh.out)
        check("shelf: the opened book's line names the key back (T-189)",
              "blik: book opened a2.cbz: 3 pages - alt+up goes back" in sh.out, str(sh.out[-3:]))
        kb.tap("alt+Up")
        check("shelf: alt+Up leaves the book, the cursor on it", wait_for(
            lambda: count_now() == 4 and path_now() == str(shelf / "a2.cbz"), timeout=10), str(sh.out[-3:]))
        cs.ok("shelf: to the last picture", "set_property", "playlist-pos", 3)
        kb.tap("Return")
        check("shelf: Enter on a picture still toggles the grid",
              wait_for(lambda: "blik: grid on" in sh.out, timeout=5), str(sh.out[-3:]))

        def grid_corners():
            shot = grab(drv, rs)
            boxes = colour_boxes(shot, RED)
            return [corner_counts(shot, b) for b in boxes] if len(boxes) == 3 else None
        def cells_marked():
            g = grid_corners()
            return g if g and min(g[1][0], g[2][0]) >= 60 else None
        cells = wait_for(cells_marked, timeout=10) or grid_corners()
        check("shelf: the grid marks both books' cells (a1.jpg, a2.cbz, a3.cbr: none, mark, mark)",
              bool(cells) and cells[0][0] < 10 and cells[0][1] < 3
              and all(c[0] >= 60 and c[1] >= 4 for c in cells[1:]), str(cells))
        m = cs.mark()
        cs.ok("shelf: observe playlist-pos", "observe_property", 1, "playlist-pos")
        kb.tap("Left")
        check("shelf: the grid's Left to the .cbr", cs.prop("playlist-pos", 2, m, timeout=5))
        kb.tap("Return")
        check("shelf: Enter on a book in the grid opens it, the grid kept", wait_for(
            lambda: count_now() == 3 and path_now() == f"{shelf / 'a3.cbr'}:p1.jpg", timeout=10)
            and "blik: grid off" not in sh.out, str(sh.out[-3:]))
        kb.tap("alt+Up")
        check("shelf: alt+Up from the grid lands on the .cbr", wait_for(
            lambda: count_now() == 4 and path_now() == str(shelf / "a3.cbr"), timeout=10)
            and "blik: grid off" not in sh.out, str(sh.out[-3:]))
        kb.tap("alt+Up")
        check("shelf: alt+Up outside a book says so",
              wait_for(lambda: "blik: leave_book: not inside a comic book" in sh.out, timeout=5), str(sh.out[-3:]))
        kb.tap("Right")
        kb.tap("Return")
        check("shelf: Enter on the picture leaves the grid", wait_for(lambda: "blik: grid off" in sh.out, timeout=5))
        cs.ok("shelf: to the .cbz again", "set_property", "playlist-pos", 1)
        wait_for(lambda: path_now() == str(shelf / "a2.cbz"), timeout=5)
        before = sum("is a comic book, not a picture" in x for x in sh.out)
        kb.tap("alt+r")
        check("shelf: alt+r (write rotate) on a book is refused with blik's line", wait_for(
            lambda: sum("blik: write_rotate_cw: a2.cbz is a comic book, not a picture" in x for x in sh.out) > before,
            timeout=5), str(sh.out[-3:]))
        kb.tap("c")
        kb.tap("1")
        check("shelf: c then 1 moves the book into target 1", wait_for(
            lambda: (shelf_t / "a2.cbz").exists() and not (shelf / "a2.cbz").exists(), timeout=10))
        check("shelf: the list holds 3 after the move", wait_for(lambda: count_now() == 3, timeout=5))
        kb.tap("u")
        check("shelf: u brings the book back", wait_for(
            lambda: (shelf / "a2.cbz").exists() and not (shelf_t / "a2.cbz").exists(), timeout=10))
        check("shelf: the book is unchanged after the round trip",
              hashlib.sha256((shelf / "a2.cbz").read_bytes()).hexdigest() == book_sum)
        cs.ok("shelf: quit", "quit")
        check("shelf: exits", wait_for(lambda: sh.proc.poll() is not None, timeout=5))

        # ---- T-180 (D-233, D-241): two-page spreads on b, in a book and in a folder ----
        from PIL import Image  # noqa: PLC0415 (only the test needs it)
        sp_src = SCRATCH / "spread" / "src"
        sp_src.mkdir(parents=True, exist_ok=True)
        # 9 pages: portraits, page 5 landscape. By D-233 from the cover: 1, 2-3, 4 (before a landscape),
        # 5, 6-7, 8 (before the last), 9.
        COLS = [(200, 40, 40), (40, 200, 40), (40, 40, 200), (200, 200, 40), (200, 40, 200), (40, 200, 200),
                (230, 130, 30), (130, 30, 230), (30, 230, 130)]
        sp_names = []
        for i, rgb in enumerate(COLS):
            name = f"p{i + 1:02d}.jpg"
            Image.new("RGB", (900, 600) if i == 4 else (600, 900), rgb).save(sp_src / name, quality=95)
            sp_names.append(name)
        sp_book = SCRATCH / "spread" / "spreads.cbz"
        sp_book.unlink(missing_ok=True)
        subprocess.run(["bsdtar", "-c", "-f", str(sp_book), "--format", "zip", *sp_names], cwd=sp_src, check=True)
        sock_p = rt / "blik-p.sock"
        sp = start(sock_p, str(sp_book))
        cp = Client(sock_p)
        check("spread: the book's first page is shown",
              wait_for(lambda: sp.showing(f"{sp_book}:p01.jpg"), timeout=20), str(sp.out[-3:]))
        if not check("spread: focus guard before keys", wait_for(
                lambda: cp.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("the spread window is not focused - no key sent")

        def pos():
            return cp.cmd("get_property", "playlist-pos").get("data")

        def press(key, want):
            kb.tap(key)
            return wait_for(lambda: pos() == want, timeout=5)

        kb.tap("b")
        check("spread: b turns spreads on", wait_for(lambda: any(x.startswith("blik: double pages on") for x in sp.out),
                                                     timeout=5), str(sp.out[-2:]))
        walk = []
        for want in (1, 3, 4, 5, 7, 8):
            press("Right", want)
            walk.append(pos())
        check("spread: Right moves by a spread: 1, 2-3, 4, 5, 6-7, 8, 9 (playlist-pos 1 3 4 5 7 8)",
              walk == [1, 3, 4, 5, 7, 8], str(walk))
        said = [x for x in sp.out if x.startswith("blik: spread ")]
        check("spread: the pairs named with both pages (2-3/9, 6-7/9), none other",
              said == ["blik: spread 2-3/9", "blik: spread 6-7/9"], str(said))
        back = []
        for want in (7, 5, 4, 3, 1, 0):
            press("Left", want)
            back.append(pos())
        check("spread: Left goes back by the pairs seen: 8, 6-7, 5, 4, 2-3, 1 (playlist-pos 7 5 4 3 1 0)",
              back == [7, 5, 4, 3, 1, 0], str(back))
        press("Right", 1)
        node_p = sway_node(drv, sp.proc.pid)
        rp = node_p["rect"] if node_p else {"x": 0, "y": 0, "width": 0, "height": 0}

        def two_pages():
            shot = grab(drv, rp)
            a, b = colour_boxes(shot, COLS[1]), colour_boxes(shot, COLS[2])
            return (a, b) if len(a) == 1 and len(b) == 1 else None
        got = wait_for(two_pages, timeout=5)
        if got:
            (_, ay0, ax1, ay1), (bx0, by0, _, by1) = got[0][0], got[1][0]
            side = ax1 < bx0 and bx0 - ax1 <= 6 and abs((ay1 - ay0) - (by1 - by0)) <= 6
        else:
            side = False
        check("spread: pages 2 and 3 side by side, 2 on the left, one height", side, str(got))
        kb.tap("shift+b")
        check("spread: shift+b on 2-3 shows page 2 alone",
              wait_for(lambda: "blik: spread_shift: page 2 shows alone, the pairing after it moves by one page"
                       in sp.out, timeout=5), str(sp.out[-2:]))
        moved = press("Right", 2) and wait_for(lambda: "blik: spread 3-4/9" in sp.out, timeout=5)
        check("spread: after the shift Right goes to 3-4", bool(moved), str(sp.out[-3:]))
        press("Left", 1)
        kb.tap("shift+b")
        check("spread: shift+b on the page shifted pairs it again",
              wait_for(lambda: "blik: spread_shift: page 2 pairs again" in sp.out, timeout=5), str(sp.out[-2:]))
        press("Left", 0)
        kb.tap("shift+b")
        check("spread: shift+b on the cover says why it shows alone",
              wait_for(lambda: "blik: spread_shift: page 1 shows alone: the cover" in sp.out, timeout=5),
              str(sp.out[-2:]))
        kb.tap("b")
        check("spread: b turns spreads off", wait_for(lambda: "blik: double pages off" in sp.out, timeout=5))
        check("spread: off, Right moves by one page", press("Right", 1) and press("Right", 2), str(pos()))
        cp.ok("spread: quit", "quit")
        check("spread: exits", wait_for(lambda: sp.proc.poll() is not None, timeout=5))
        # a folder: a pair refuses Delete and the cull keys with the line (a page alone culls as ever)
        sp_dir = SCRATCH / "spread" / "folder"
        shutil.rmtree(sp_dir, ignore_errors=True)
        sp_dir.mkdir(parents=True)
        for name in sp_names[:4]:
            shutil.copy(sp_src / name, sp_dir / name)
        sock_q = rt / "blik-q.sock"
        sq = start(sock_q, str(sp_dir / sp_names[0]))
        cq = Client(sock_q)
        check("spread: the folder's first picture is shown",
              wait_for(lambda: sq.showing(sp_dir / sp_names[0]), timeout=20), str(sq.out[-3:]))
        if not check("spread: focus guard before keys (folder)", wait_for(
                lambda: cq.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("the folder window is not focused - no key sent")
        kb.tap("b")
        wait_for(lambda: any(x.startswith("blik: double pages on") for x in sq.out), timeout=5)
        kb.tap("Right")
        check("spread: in a folder, two portraits pair (2-3/4)",
              wait_for(lambda: "blik: spread 2-3/4" in sq.out, timeout=5), str(sq.out[-3:]))
        line = "not on double pages - b turns them off"
        for key in ("Delete", "shift+Delete"):
            before = sum(line in x for x in sq.out)
            kb.tap(key)
            check(f"spread: {key} on a pair is refused with the line",
                  wait_for(lambda b=before: sum(line in x for x in sq.out) > b, timeout=5), str(sq.out[-2:]))
        check("spread: the folder still holds its 4 pictures", len(list(sp_dir.iterdir())) == 4)
        cq.ok("spread: quit (folder)", "quit")
        check("spread: exits (folder)", wait_for(lambda: sq.proc.poll() is not None, timeout=5))

        # ---- T-181 (D-234, D-242): a manga book reads right to left; alt+b flips it ----
        mg_src = SCRATCH / "manga" / "src"
        mg_src.mkdir(parents=True, exist_ok=True)
        mg_names = sp_names[:5]
        for name in mg_names:
            shutil.copy(sp_src / name, mg_src / name)
        (mg_src / "ComicInfo.xml").write_text("<?xml version=\"1.0\"?>\n<ComicInfo>\n  <Manga>YesAndRightToLeft</Manga>\n"
                                              "</ComicInfo>\n")
        mg_book = SCRATCH / "manga" / "manga.cbz"
        mg_book.unlink(missing_ok=True)
        subprocess.run(["bsdtar", "-c", "-f", str(mg_book), "--format", "zip", *mg_names, "ComicInfo.xml"],
                       cwd=mg_src, check=True)
        sock_m = rt / "blik-m.sock"
        mg = start(sock_m, str(mg_book))
        cm = Client(sock_m)
        check("manga: the opening line says right to left",
              wait_for(lambda: "blik: book opened manga.cbz: 5 pages, right to left - alt+up goes back" in mg.out,
                       timeout=20), str(mg.out[-3:]))
        check("manga: the first page is shown", wait_for(lambda: mg.showing(f"{mg_book}:p01.jpg"), timeout=20))
        if not check("manga: focus guard before keys", wait_for(
                lambda: cm.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("the manga window is not focused - no key sent")

        def mpos():
            return cm.cmd("get_property", "playlist-pos").get("data")

        def mpress(key, want):
            kb.tap(key)
            return wait_for(lambda: mpos() == want, timeout=5)

        check("manga: Left goes to the next page (playlist-pos 1)", mpress("Left", 1), str(mpos()))
        check("manga: Right goes back (playlist-pos 0)", mpress("Right", 0), str(mpos()))
        cm.ok("manga: playlist-next", "playlist-next")
        check("manga: the socket's playlist-next keeps its direction (playlist-pos 1)",
              wait_for(lambda: mpos() == 1, timeout=5), str(mpos()))
        cm.ok("manga: back to the cover", "set_property", "playlist-pos", 0)
        wait_for(lambda: mpos() == 0, timeout=5)
        kb.tap("b")
        wait_for(lambda: any(x.startswith("blik: double pages on") for x in mg.out), timeout=5)
        ok_pair = mpress("Left", 1) and wait_for(lambda: "blik: spread 2-3/5" in mg.out, timeout=5)
        check("manga: with spreads, Left goes to the pair 2-3", bool(ok_pair), str(mg.out[-3:]))
        node_m = sway_node(drv, mg.proc.pid)
        rm = node_m["rect"] if node_m else {"x": 0, "y": 0, "width": 0, "height": 0}

        def sides():
            shot = grab(drv, rm)
            a, b = colour_boxes(shot, COLS[1]), colour_boxes(shot, COLS[2])
            return (a, b) if len(a) == 1 and len(b) == 1 else None
        got = wait_for(sides, timeout=5)
        check("manga: right to left, page 2 on the right of page 3",
              bool(got) and got[1][0][2] < got[0][0][0], str(got))
        kb.tap("alt+b")
        check("manga: alt+b flips the order to left to right",
              wait_for(lambda: "blik: manga mode off: left to right" in mg.out, timeout=5), str(mg.out[-2:]))
        check("manga: then Right goes on (playlist-pos 3)", mpress("Right", 3), str(mpos()))
        cm.ok("manga: quit", "quit")
        check("manga: exits", wait_for(lambda: mg.proc.poll() is not None, timeout=5))
        # a damaged ComicInfo.xml reads as missing: left to right, the reason under --verbose
        (mg_src / "ComicInfo.xml").write_text("<ComicInfo><Manga>Yes")
        bad_book = SCRATCH / "manga" / "damaged.cbz"
        bad_book.unlink(missing_ok=True)
        subprocess.run(["bsdtar", "-c", "-f", str(bad_book), "--format", "zip", *mg_names[:3], "ComicInfo.xml"],
                       cwd=mg_src, check=True)
        sock_d = rt / "blik-d.sock"
        dm = start(sock_d, str(bad_book))
        cd = Client(sock_d)
        check("manga: a damaged ComicInfo.xml reads left to right, its reason named",
              wait_for(lambda: "blik: book ComicInfo.xml: not a whole ComicInfo document (no closing </ComicInfo>);"
                       " left to right" in dm.out, timeout=20)
              and "blik: book opened damaged.cbz: 3 pages - alt+up goes back" in dm.out, str(dm.out[-3:]))
        cd.ok("manga: quit (damaged)", "quit")
        check("manga: exits (damaged)", wait_for(lambda: dm.proc.poll() is not None, timeout=5))

        # ---- T-066: --version names the features; [plugins] ipc = false; [ipc] server = "auto" ----
        ver = subprocess.run([str(BLIK), "--version"], env=env, capture_output=True, text=True, timeout=10).stdout
        check("--version names the build's features", "features:" in ver and " ipc" in ver and " comics" in ver,
              ver.strip())
        off = SCRATCH / "ipc-off.toml"
        off.write_text("[plugins]\nipc = false\n")
        sock_off = rt / "blik-off.sock"
        r = subprocess.run([str(BLIK), "--config", str(off), f"--input-ipc-server={sock_off}"], env=env,
                           capture_output=True, text=True, timeout=10)
        check("[plugins] ipc = false: the flag is refused (exit 2, the line), no socket",
              r.returncode == 2 and "[plugins] ipc = false" in r.stderr and not sock_off.exists(), r.stderr.strip())
        auto = SCRATCH / "ipc-auto.toml"
        auto.write_text('[ipc]\nserver = "auto"\n')
        e = subprocess.Popen([str(BLIK), "--verbose", "--single", "--config", str(auto), str(pics[0])], env=env,
                             stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, start_new_session=True)
        launch_ledger.started(e.pid, "blik")
        e_out = []
        threading.Thread(target=Blik._pump, args=(e.stdout, e_out), daemon=True).start()
        try:
            auto_sock = rt / "blik" / f"blik-{e.pid}.sock"
            check('[ipc] server = "auto": a socket at $XDG_RUNTIME_DIR/blik/blik-<pid>.sock',
                  wait_for(lambda: auto_sock.exists()))
            check("auto: the socket folder is owner-only", (auto_sock.parent.stat().st_mode & 0o077) == 0)
            ce = Client(auto_sock)
            check("auto: it answers (one picture, not an idle start)",
                  ce.cmd("get_property", "playlist-count").get("data") == 1)
            # T-056: an idle window draws no frame, so --verbose prints no `blik: why:` line
            drawing_stopped(e_out, 0.5, 6.0)  # idle: no frame for 0.5 s (the old fixed 2 s x 3 the timeout)
            before = list(e_out)
            hold(3.0, "measured: 3 s in which an idle window prints no repaint cause")
            new = [x for x in e_out[len(before):] if x.startswith("blik: why:")]
            check("idle: no repaint causes in 3 s (T-056)", not new, str(new[:3]))
            for _ in range(15):  # IPC requests, each its own wake, until a cause is named (1.5 s at most)
                ce.cmd("get_property", "playlist-count")
                if wait_for(lambda: any(x.startswith("blik: why:") for x in e_out), timeout=0.1):
                    break
            check("--verbose names repaint causes while frames come (T-056)",
                  wait_for(lambda: any(x.startswith("blik: why:") for x in e_out), timeout=3), str(e_out[-3:]))
            ce.ok("auto: quit", "quit")
            check("auto: blik exits and the socket is gone",
                  wait_for(lambda: e.poll() is not None, timeout=5) and not auto_sock.exists())
        finally:
            if e.poll() is None:
                e.terminate()
                e.wait(5)

        # ---- T-399 (D-380, DESIGN 43): the event log, a riffle of 5 pictures and a quit; off by itself since 0.7.0 (T-555) ----
        log = Path(env["XDG_STATE_HOME"]) / "blik" / "events.log"

        def own_lines(pid):
            text = log.read_text() if log.exists() else ""
            return [x.split(" ") for x in text.splitlines() if f" pid={pid} " in x]

        sock_ev = rt / "blik-ev.sock"
        ev_on = SCRATCH / "events-on.toml"
        ev_on.write_text("[log]\nevents = true\n")
        ev = start(sock_ev, "--config", str(ev_on), *[str(x) for x in pics[:5]])
        cev = Client(sock_ev)
        check("events: the first picture is shown", wait_for(lambda: ev.showing(pics[0])))
        for i in range(1, 5):
            cev.ok(f"events: playlist-next {i}", "playlist-next")
            check(f"events: picture {i + 1} is shown", wait_for(lambda: ev.showing(pics[i])))
        cev.ok("events: quit", "quit")
        check("events: exits", wait_for(lambda: ev.proc.poll() is not None, timeout=5))
        kinds = [x[2] for x in own_lines(ev.proc.pid)]
        check("events: one start, 5 shown and one quit line",
              kinds.count("start") == 1 and kinds.count("shown") == 5 and kinds.count("quit") == 1, str(kinds))
        shown = [dict(f.split("=", 1) for f in x[3:]) for x in own_lines(ev.proc.pid) if x[2] == "shown"]
        check("events: each shown line has its ms, format word and megapixels",
              len(shown) == 5 and all(int(d["ms"]) >= 0 and d["fmt"] in ("jpeg", "png") and float(d["mp"]) > 0
                                      for d in shown), str(shown))
        text = log.read_text() if log.exists() else ""
        check("events: no / anywhere in the log (no path, no URL)", text and "/" not in text,
              f"{text.count('/')} slashes")
        ev_off = SCRATCH / "events-off.toml"
        ev_off.write_text("[perf]\ncache_mb = 64\n")
        sock_eo = rt / "blik-eo.sock"
        eo = start(sock_eo, "--config", str(ev_off), str(pics[0]))
        ceo = Client(sock_eo)
        check("events off: the picture is shown", wait_for(lambda: eo.showing(pics[0])))
        ceo.ok("events off: quit", "quit")
        check("events off: exits", wait_for(lambda: eo.proc.poll() is not None, timeout=5))
        check("no [log] events in the config: no line of its own", not own_lines(eo.proc.pid),
              str(own_lines(eo.proc.pid)[:2]))
    finally:
        for b in started:
            b.stop()


# ---- T-553: a list that shows its pictures turned ----
CORNERS = [(200, 40, 40), (40, 200, 40), (40, 40, 200), (200, 200, 40)]
TURNS = [(mirror, turn) for mirror in (0, 1) for turn in (0, 90, 180, 270)]


def turned_corners(mirror, turn):
    """The corners' numbers, top left, top right, bottom left, bottom right: mirrored first, then clockwise."""
    a, b, c, d = 0, 1, 2, 3
    if mirror:
        a, b, c, d = b, a, d, c
    for _ in range(turn // 90):
        a, b, c, d = c, a, d, b
    return a, b, c, d


def corners_seen(shot, box):
    """The corners' numbers of the four-coloured picture inside `box`; None where it is not all there."""
    w, h, px = shot
    x0, y0, x1, y1 = (round(v) for v in box)
    # 40 looks across the shorter side: every sixth pixel of a whole screen took a third of a second
    step = max(4, min(x1 - x0, y1 - y0) // 40)

    def which(x, y):
        i = (y * w + x) * 3
        return next((n for n, c in enumerate(CORNERS) if all(abs(px[i + k] - c[k]) <= 30 for k in range(3))), None)
    hits = [(x, y) for y in range(max(0, y0), min(h, y1), step) for x in range(max(0, x0), min(w, x1), step) if which(x, y) is not None]
    if not hits:
        return None
    l, r = min(x for x, _ in hits), max(x for x, _ in hits)
    t, b = min(y for _, y in hits), max(y for _, y in hits)
    at = [which(l + (r - l) * i // 5, t + (b - t) * j // 5) for j in (1, 4) for i in (1, 4)]
    return tuple(at) if None not in at else None


def turned(rig):
    """One list with all eight positions, right in each place a picture is shown: alone, grid, collage, compare, a view tile."""
    from PIL import Image  # noqa: PLC0415
    env, drv = rig.env_for("blik-turned", fresh=True), rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    folder = SCRATCH / "turned"
    folder.mkdir(parents=True, exist_ok=True)
    img = Image.new("RGB", (900, 600))
    for i, c in enumerate(CORNERS):
        img.paste(c, (450 * (i % 2), 300 * (i // 2), 450 * (i % 2) + 450, 300 * (i // 2) + 300))
    pics, lines = [], ["#EXTM3U"]
    for i, (mirror, turn) in enumerate(TURNS):
        p = folder / f"t{i}.png"
        img.save(p)
        pics.append(p)
        lines += [f"#BLIK-VIEW turn={turn} mirror={mirror}", p.name]
    want = [turned_corners(*t) for t in TURNS]
    check("turned: the eight positions differ", len(set(want)) == 8, str(want))
    listing = folder / "eight.txt"
    listing.write_text("\n".join(lines) + "\n")
    before = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in pics}
    started, clients = [], []

    def start(sock, *extra):
        started.append(Blik(env, sock, *extra))
        clients.append(Client(sock))
        return started[-1], clients[-1]

    def seen(b, places, good):
        """The corners in each of `places` (x, y, w, h in the window), once they are `good` or 5 s are over."""
        node = wait_for(lambda: sway_node(drv, b.proc.pid))

        def look():
            shot = grab(drv, node["rect"])
            return [corners_seen(shot, (x, y, x + w, y + h)) for x, y, w, h in places]
        return suite_waits.grab_until(look, lambda got: got == good, 5)

    try:
        b, c = start(rt / "blik-t.sock", f"--playlist={listing}")
        check("turned: --playlist opens the list, paths beside it", wait_for(lambda: b.showing(pics[0]))
              and c.cmd("get_property", "playlist-count").get("data") == 8, str(b.err[-3:]))
        size = sway_node(drv, b.proc.pid)["rect"]
        whole = [(0, 0, size["width"], size["height"])]
        got = []
        for i in range(8):
            if i:
                c.cmd("set_property", "playlist-pos", i)
            wait_for(lambda i=i: b.showing(pics[i]))
            got += seen(b, whole, [want[i]])
        check("turned: alone, each picture as its line says", got == want, str(got))
        n0 = len(b.out)
        c.ok("turned: r", "blik", "rotate_cw")
        check("turned: r goes on from there", seen(b, whole, [turned_corners(1, 0)]) == [turned_corners(1, 0)])
        check("turned: nothing was written", {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in pics} == before)
        n0 = len(b.out)
        c.ok("turned: the grid", "blik", "toggle_grid")
        places = wait_for(lambda: (g := suite_waits.grid_places(b.out[n0:])) and len(g) >= 8 and g) or {}
        cells = [places[i] for i in sorted(places)[:8]]
        got = seen(b, cells, want)
        check("turned: the grid", got == want, str(got))
        c.ok("turned: the grid again", "blik", "toggle_grid")
        c.cmd("set_property", "playlist-pos", 0)
        c.ok("turned: the collage", "blik", "collage")

        def page():
            line = next((x for x in reversed(b.out) if x.startswith("blik: collage ") and " cells cursor " in x), "")
            return [tuple(map(float, r.split(","))) for r in line.split(": ")[-1].split()]
        for _ in range(8):
            if len(page()) >= 8:
                break
            n = len(page())
            c.cmd("blik", "collage_more")
            wait_for(lambda n=n: len(page()) != n, 3)
        got = seen(b, page()[:8], want)
        check("turned: the collage", got == want, str(got))
        c.ok("turned: the collage off", "blik", "collage")

        pairs = []
        c.ok("turned: loadlist compare-pairs", "loadlist", str(listing), "compare-pairs")
        half = size["width"] // 2
        for i in range(0, 8, 2):
            c.cmd("set_property", "playlist-pos", i)
            pairs += seen(b, [(0, 0, half, size["height"]), (half, 0, half, size["height"])], want[i:i + 2][::-1])
        # the pair's second is the active pane, at the left
        check("turned: a compare, both panes", pairs == [want[i ^ 1] for i in range(8)], str(pairs))
        bad = folder / "bad.txt"
        bad.write_text(f"#BLIK-VIEW turn=45\n{pics[0]}\n")
        r = c.cmd("loadlist", str(bad), "replace")
        check("turned: a wrong line is refused with its number, the list stays", "line 1: #BLIK-VIEW turn=45" in str(r.get("error"))
              and c.cmd("get_property", "playlist-count").get("data") == 8, json.dumps(r))

        # a write puts what is seen into the file, once; undo and redo follow
        c.ok("turned: the list again", "loadlist", str(listing), "replace")
        c.cmd("set_property", "playlist-pos", 5)
        wait_for(lambda: b.showing(pics[5]))
        seen(b, whole, [want[5]])
        for what, action, corners in (("alt+r writes the turn and the key's", "write_rotate_cw", turned_corners(1, 180)),
                                      ("u gives both back", "undo", want[5]), ("U does it again", "redo", turned_corners(1, 180)),
                                      ("u once more", "undo", want[5])):
            c.ok(f"turned: {action}", "blik", action)
            got = seen(b, whole, [corners])
            stored = Image.open(pics[5]).convert("RGB")
            w, h = stored.size
            file = tuple(CORNERS.index(stored.getpixel((x, y))) for y in (h // 4, 3 * h // 4) for x in (w // 4, 3 * w // 4))
            file_want = corners if "write" in action or action == "redo" else (0, 1, 2, 3)
            check(f"turned: {what}, on screen and in the file", got == [corners] and file == file_want, f"{got} file {file}")
        c.ok("turned: quit", "quit")

        # a tile that is a whole blik view, then a plain one, libmpv's own
        win = rt / "blik-tw.sock"
        tw, cw = start(win, "--tiles")

        def tile(sock, *view):
            h = subprocess.Popen([str(BLIK), f"--tile-into={win}", *view, f"--input-ipc-server={sock}"], env=env,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            launch_ledger.started(h.pid, "blik")
            wait_for(sock.exists)
            clients.append(Client(sock))
            return h, clients[-1]
        helper, ct = tile(rt / "blik-t1.sock", "--tile-view")
        ct.ok("turned: loadlist on a view tile's socket", "loadlist", str(listing), "replace")
        got = []
        for i in range(8):
            ct.cmd("set_property", "playlist-pos", i)
            got += seen(tw, whole, [want[i]])
        check("turned: a view tile", got == want, str(got))
        plain, cp = tile(rt / "blik-t0.sock")
        cp.ok("turned: loadlist on a plain tile", "loadlist", str(listing), "replace")
        check("turned: a plain tile says that it does not turn", wait_for(lambda: "blik: tile 2: 7 picture(s) not turned: only a --tile-view tile does" in tw.out),
              str([x for x in tw.out if "turned" in x]))
        cp.ok("turned: the plain tile closes", "quit")
        plain.wait(10)
        cw.ok("turned: the tiles window quits", "quit")
        helper.wait(10)
    finally:
        for x in clients:
            x.close()
        for x in started:
            x.stop()


MENU = "\tOn this file\n7\tRed Car\t12\n9\tBlue car\t340\n\tAll tags\n3\tHarbour\t5\n8\tred boat\t1\n"


def menu(rig, kb):
    """A menu a controller opens on a tile (T-552, D-454): what its keys, clicks and words do, and one event for each."""
    from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
    env, drv = rig.env_for("blik-menu", fresh=True), rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    folder = SCRATCH / "menu"
    folder.mkdir(parents=True, exist_ok=True)
    clip = folder / "clip.mp4"
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=60", "-c:v", "libx264",
                    "-preset", "ultrafast", "-pix_fmt", "yuv420p", str(clip)], check=True, timeout=60)
    make_pictures(folder)
    pic = sorted(folder.glob("*.png"))[0]
    lines = folder / "tags.menu"
    lines.write_text(MENU)
    many = folder / "many.menu"
    many.write_text("".join(f"k{i}\tTag number {i}\t{5000 - i}\n" for i in range(5000)))
    win = rt / "blik-mw.sock"
    w = Blik(env, win, "--tiles")
    ptr = VirtualPointer(drv)
    clients, helpers = [Client(win)], []
    opened = {}  # socket: how many menus it accepted

    def tile(name, *args):
        sock = rt / name
        h = subprocess.Popen([str(BLIK), f"--tile-into={win}", *args, f"--input-ipc-server={sock}"], env=env,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        launch_ledger.started(h.pid, "blik")
        helpers.append(h)
        wait_for(sock.exists)
        clients.append(Client(sock))
        opened[clients[-1]] = 0
        return clients[-1]

    def said():
        """The menu as last said: (id, box, shown, of, marked key, its line), None when it closed since."""
        for x in reversed(w.out):
            m = re.match(r"blik: tile \d+ menu (\S+) at (\S+), (\d+) of (\d+), on (\S+) at (\S+)$", x)
            if m:
                box = tuple(int(v) for v in m[2].split(","))
                line = None if m[6] == "none" else tuple(int(v) for v in m[6].split(","))
                return m[1], box, int(m[3]), int(m[4]), m[5], line
            if re.match(r"blik: tile \d+ menu \S+ (picked|closed)", x):
                return None
        return None

    def answers(c):
        with c.lock:
            return [e["args"][2:] for e in c.events if e.get("event") == "client-message" and e["args"][:2] == ["ctl", "menu"]]

    def show(c, ident, path=lines, title="A new tile from a tag"):
        r = c.cmd("blik", "menu_open", ident, title, str(path))
        opened[c] += r.get("error") == "success"
        return r.get("error") == "success" and wait_for(lambda: (said() or [None])[0] == ident)

    def typed(keys, some, key):
        for k in keys:
            kb.tap(k)
        return wait_for(lambda: said() is not None and (said()[2], said()[4]) == (some, key), 3)

    def ends(c, answer):
        return wait_for(lambda: said() is None and answers(c)[-1:] == [answer] and len(answers(c)) == opened[c], 3)

    def inside(box, r):
        return box[0] >= r[0] and box[1] >= r[1] and box[0] + box[2] <= r[0] + r[2] and box[1] + box[3] <= r[1] + r[3]

    def tiles():
        x = next(x for x in reversed(w.out) if re.match(r"blik: tiles \d+ .*focus", x))
        return [tuple(int(float(v)) for v in r.split(",")) for r in x.rsplit(": ", 1)[1].split(" ")]

    def click(x, y):
        node = sway_node(drv, w.proc.pid)["rect"]
        ptr.move_to(node["x"] + x, node["y"] + y)
        ptr.click("left")

    try:
        version = subprocess.run([str(BLIK), "--version"], env=env, capture_output=True, text=True, timeout=20).stdout
        check("menu: --version lists tile-menu", " tile-menu" in version)
        a = tile("blik-m1.sock", str(clip))
        wait_for(lambda: (a.cmd("get_property", "time-pos").get("data") or 0) > 0.2)
        a.ok("menu: a slow button on the tile", "blik", "button_add", "ctl-tag", "tile", "U+E3D4", "A tag", "ctl tag", "slow=5")
        whole = tiles()[0]

        # under its button, whose row shows although the pointer is elsewhere
        t0 = time.monotonic()
        r = a.cmd("blik", "menu_open", "ctl-tag", "A new tile from a tag", str(lines))
        ms = (time.monotonic() - t0) * 1000
        opened[a] += 1
        check("menu: the reply comes at once", r.get("error") == "success" and ms < 500, f"{r} {ms:.0f} ms")
        up = wait_for(lambda: said() is not None)
        row = next((x for x in reversed(w.out) if x.startswith("blik: tile 1 buttons ")), "")
        m = re.search(r"ctl:ctl-tag at (\d+),(\d+),(\d+),(\d+)", row)
        bx, by, bw, bh = (int(v) for v in m.groups()) if m else (0, 0, 0, 0)
        box = said()[1] if up else (0, 0, 0, 0)
        check("menu: under its button, inside the tile", up and m and by + bh <= box[1] <= by + bh + 12 and inside(box, whole)
              and box[0] <= bx + bw and box[0] + box[2] >= bx, f"{said()} button {bx},{by},{bw},{bh} tile {whole}")
        check("menu: all entries, the first one marked", up and said()[2:5] == (4, 4, "7"), str(said()))
        check("menu: no event before it ends", answers(a) == [])
        check("menu: Down and Up step over the heading and stop at the ends",
              typed(["Down"], 4, "9") and typed(["Down"], 4, "3") and typed(["Up"], 4, "9") and typed(["Page_Down", "Page_Down"], 4, "8")
              and typed(["Down"], 4, "8") and typed(["Page_Up", "Page_Up"], 4, "7"), str(said()))
        at = a.cmd("get_property", "time-pos").get("data")
        check("menu: a letter leaves the lines with it, the first marked", typed(["Down", "r", "e", "d"], 2, "7"), str(said()))
        check("menu: every word counts, case does not, order stays", typed(["space", "b"], 1, "8"), str(said()))
        check("menu: the box keeps its size while the list shrinks", said() is not None and said()[1] == box, str(said()))
        check("menu: no line with these words, Enter does nothing", typed(["x", "Return"], 0, "none") and answers(a) == [], str(said()))
        check("menu: the video plays on, no key reached it", a.cmd("get_property", "pause").get("data") is False
              and wait_for(lambda: a.cmd("get_property", "time-pos").get("data") > at + 0.3), str(at))
        n0 = len(w.out)
        check("menu: Enter picks", typed(["BackSpace"], 1, "8") and (kb.tap("Return") or ends(a, ["ctl-tag", "8"])), str(answers(a)))
        check("menu: the slow button rings from the pick", wait_for(lambda: "blik: tile 1 ring ctl-tag start" in w.out[n0:], 2))
        a.ok("menu: its answer", "blik", "button_done", "ctl-tag", "12 files")

        check("menu: Esc ends it with an empty KEY", show(a, "ctl-tag") and (kb.tap("Escape") or ends(a, ["ctl-tag", ""])), str(answers(a)))
        n1 = len(w.out)
        up = show(a, "ctl-tag")
        box = said()[1]
        click(whole[0] + 40, whole[1] + whole[3] - 60)
        check("menu: a click beside it ends it, the tile does not see the click", up and ends(a, ["ctl-tag", ""])
              and a.cmd("get_property", "pause").get("data") is False and not [x for x in w.out[n1:] if "ring" in x or "tile fill" in x], str(answers(a)))
        up = show(a, "ctl-tag") and typed(["Down", "Down"], 4, "3")
        x, y, lw, lh = said()[5]
        click(x + lw // 2, y + lh // 2)
        check("menu: a click on a line picks it", up and ends(a, ["ctl-tag", "3"]), str(answers(a)))
        a.cmd("blik", "button_done", "ctl-tag", "x")

        # an ID that is no button: the middle; a second menu takes its place
        up = show(a, "ctl-tag-key")
        box = said()[1]
        mid = [box[0] + box[2] / 2 - whole[0] - whole[2] / 2, box[1] + box[3] / 2 - whole[1] - whole[3] / 2]
        check("menu: no such button, the middle of the tile", up and max(abs(v) for v in mid) <= 3, f"{box} {mid}")
        up = show(a, "ctl-tag", many)
        check("menu: another menu ends the first without a pick", up and answers(a)[-1] == ["ctl-tag-key", ""], str(answers(a)))
        n2 = len(w.out)
        first = said()
        page = first[1][3] // 28 - 4  # at least: the box without its title, search and last line
        for _ in range(3):
            kb.tap("Page_Down")
        paged = wait_for(lambda: said()[4] != "k0" and int(said()[4][1:]) >= 3 * page and int(said()[4][1:]) % 3 == 0, 3)
        check("menu: 5,000 lines, PageDown three times, the marked line in the box", first[2:5] == (5000, 5000, "k0") and paged
              and inside(said()[5], said()[1]), f"{first} {page} {said()}")
        check("menu: 5,000 lines, searched", typed(["4", "9", "9", "9"], 1, "k4999"), str(said()))
        gaps = sorted(float(m[1]) for x in w.out[n2:] if (m := re.search(r"since_ms=([\d.]+) keys=", x)))
        print(f"NOTE  5,000 lines: {len(gaps)} frames, median {gaps[len(gaps) // 2]:.1f} ms, longest {gaps[-1]:.1f} ms")
        check("menu: 5,000 lines, Enter picks the last", (kb.tap("Return") or True) and ends(a, ["ctl-tag", "k4999"]), str(answers(a)))
        a.cmd("blik", "button_done", "ctl-tag", "x")

        # a view tile, and tiles too small for the whole box
        b = tile("blik-m2.sock", "--tile-view", str(pic))
        wait_for(lambda: len(tiles()) == 2)
        up = show(b, "ctl-pic")
        check("menu: on a view tile, inside it", up and inside(said()[1], tiles()[1]), f"{said()} {tiles()}")
        check("menu: a view tile\x27s keys go to the search", typed(["h", "a"], 1, "3"), str(said()))
        up = show(a, "ctl-tag")
        check("menu: one menu a window, the other tile\x27s ends", up and answers(b) == [["ctl-pic", ""]], str(answers(b)))
        kb.tap("Escape")
        ends(a, ["ctl-tag", ""])
        for i in range(3, 13):
            tile(f"blik-m{i}.sock", str(clip))
        wait_for(lambda: len(tiles()) == 12)
        small = tiles()
        got = []
        for c, r in ((a, small[0]), (b, small[1]), (clients[-1], small[-1])):
            for ident in ("ctl-tag", "ctl-none"):
                up = show(c, ident, many)
                got.append((up, bool(up) and inside(said()[1], r), said() and said()[1], r))
        check("menu: twelve tiles, never past a small tile\x27s edges", all(x[0] and x[1] for x in got), str(got))
        kb.tap("Escape")
        wait_for(lambda: said() is None)

        # refusals: a reason, no menu, no event
        bad = folder / "bad.menu"
        bad.write_text("7\tRed\n8\n")
        counts = {c: len(answers(c)) for c in opened}
        got = [c.cmd(*words).get("error") for c, *words in (
            (a, "blik", "menu_open", "ctl-tag", "T"), (a, "blik", "menu_open", "ctl-tag", "T", str(folder / "none.menu")),
            (a, "blik", "menu_open", "ctl-tag", "T", str(folder)), (b, "blik", "menu_open", "ctl-tag", "T", str(bad)),
            (clients[0], "blik", "menu_open", "ctl-tag", "T", str(lines)))]
        want = ("ID TITLE FILE, got 2 words", "No such file", "not a regular file", "line 2: KEY, TEXT and NOTE", "send it to a tile\x27s socket")
        check("menu: a refusal says why, no menu opens", all(str(e).startswith("invalid parameter: menu_open: ") and x in str(e)
              for e, x in zip(got, want)) and said() is None and counts == {c: len(answers(c)) for c in opened}, str(got))

        up = show(b, "ctl-pic")
        b.cmd("quit")
        check("menu: its tile closes, the event still comes", up and wait_for(lambda: answers(b)[-1] == ["ctl-pic", ""]
              and len(answers(b)) == opened[b], 3), str(answers(b)))
        check("menu: one event for each accepted menu, on its own socket", all(wait_for(lambda c=c: len(answers(c)) == opened[c], 3) for c in opened),
              str([(len(answers(c)), opened[c]) for c in opened]))
        clients[0].cmd("quit")
        for h in helpers:
            h.wait(10)
    finally:
        ptr.close()
        for x in clients:
            x.close()
        w.stop()


def outside(rig, kb):
    """What another program does to the files, or the controller to the list, reaches no other picture than the one meant
    (T-621, the audit's entries 3, 6, 7 and 28)."""
    from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
    from PIL import Image  # noqa: PLC0415
    env, drv = rig.env_for("blik-outside", fresh=True), rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    ptr = VirtualPointer(drv)
    windows = []

    def folder(name, count):
        d = SCRATCH / "rig" / f"outside-{name}"
        if d.exists():
            rig.scratch_rmtree(d)
        d.mkdir(parents=True)
        for i in range(1, count + 1):
            Image.new("RGB", (400, 300), (40 * i, 90, 200 - 30 * i)).save(d / f"{i}.png")
        return d, {i: (d / f"{i}.png").read_bytes() for i in range(1, count + 1)}

    def start(name, first):
        b = Blik(env, rt / f"blik-{name}.sock", str(first))
        windows.append(b)
        c = Client(b.sock)
        wait_for(lambda: b.showing(first) and any(x.startswith("blik: watch ready") for x in b.out))
        wait_for(lambda: any(f for _, f in sway_title(drv)))
        drawing_stopped(b, 0.3, 5)
        return b, c

    def count(c):
        return c.cmd("get_property", "playlist-count").get("data")

    def trashed():
        return [p.read_bytes() for p in Path(env["HOME"]).rglob("Trash/files/*")]

    def press(b, key):
        n0 = len(b.out)
        kb.tap(key)
        return key_done(b, n0, 3) and frames_after(b, n0, 2, 3)

    try:
        # 3: a filter and a rename that wait for Enter belong to the list they were made for
        (a, _), (other, _) = folder("a", 4), folder("b", 2)
        (a / "1.png.xmp").write_text('<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
                                     '<rdf:Description xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="5"/></rdf:RDF></x:xmpmeta>')
        dated = Image.Exif()
        dated.get_ifd(0x8769)[0x9003] = "2026:10:07 14:32:05"  # the name it is planned to get
        dated_one = a / "dated.jpg"
        Image.new("RGB", (400, 300), (90, 40, 160)).save(dated_one, exif=dated)
        listing = other / "b.pl"
        listing.write_text("1.png\n2.png\n")
        b, c = start("list", a / "1.png")
        c.ok("list: the filter", "blik", "filter_rated")
        check("list: the filter shows the rated one", wait_for(lambda: count(c) == 1), str(count(c)))
        c.ok("list: loadlist", "loadlist", str(listing), "replace")
        c.ok("list: the filter off", "blik", "filter_all")
        frames_after(b, len(b.out), 2, 2)
        check("list: a new list has nothing of the one before, whose filter goes off", count(c) == 2, str(count(c)))
        c.ok("list: the first list again", "loadfile", str(dated_one), "replace")
        wait_for(lambda: b.showing(dated_one))
        n0 = len(b.out)
        c.ok("list: a rename is planned", "blik", "rename_marked")
        waits = wait_for(lambda: any(x.startswith("blik: rename line ") for x in b.out[n0:]), 5)
        c.ok("list: loadlist", "loadlist", str(listing), "replace")
        press(b, "Return")
        drawing_stopped(b, 0.3, 5)
        check("list: a rename planned for the list before is not carried out", waits and dated_one.exists(), str(sorted(p.name for p in a.iterdir())))
        b.stop()

        # 6: the picture under the crop's frame is taken away
        d, _ = folder("crop", 3)
        b, c = start("crop", d / "1.png")
        n0 = len(b.out)
        press(b, "alt+c")
        r = wait_for(lambda: sway_node(drv, b.proc.pid))["rect"]
        x, y = r["x"] + r["width"] // 2, r["y"] + r["height"] // 2
        with kb.held("shift"):
            ptr.drag(x - 60, y - 60, x + 60, y + 60)
        framed = wait_for(lambda: any(line.startswith("blik: crop frame ") for line in b.out[n0:]), 3)
        os.rename(d / "1.png", d / "1.gone")
        left = wait_for(lambda: count(c) == 2, 5)
        press(b, "Return")
        c.cmd("get_property", "pid")
        drawing_stopped(b, 0.5, 5)
        check("crop: the frame goes with its picture, and Enter does not cut the next one",
              framed and left and Image.open(d / "2.png").size == (400, 300), str((framed, left, Image.open(d / "2.png").size)))
        b.stop()

        # 7: names move up by one, the marked picture's too
        d, was = folder("names", 4)
        b, c = start("names", d / "1.png")
        c.cmd("set_property", "playlist-pos", 2)
        wait_for(lambda: b.showing(d / "3.png"))
        c.ok("names: 3.png is marked", "blik", "mark_toggle")
        n0 = len(b.out)
        for i in (4, 3, 2):
            os.rename(d / f"{i}.png", d / f"{i + 1}.png")
        wait_for(lambda: any(x.startswith("blik: watch joined ") for x in b.out[n0:]), 5)
        drawing_stopped(b, 0.3, 5)
        c.ok("names: the marked to the trash", "blik", "trash")
        gone = wait_for(trashed, 5) or []
        check("names: Delete takes the picture that was marked, under the name it has now", gone == [was[3]] and not (d / "4.png").exists(),
              str(([next((i for i in was if was[i] == g), None) for g in gone], sorted(p.name for p in d.iterdir()))))
        n0 = len(b.out)
        c.ok("names: undo", "blik", "undo")
        back = wait_for(lambda: (d / "4.png").exists() and count(c) == 4, 5)
        check("names: undo brings it back", back and (d / "4.png").read_bytes() == was[3] and not trashed())

        # 28: two keys while the window stands still
        for key, what in (("shift+semicolon", "the palette"), ("ctrl+f", "the filter's line")):
            n0 = len(b.out)
            os.kill(b.proc.pid, signal.SIGSTOP)
            kb.tap(key)
            kb.tap("Delete")
            os.kill(b.proc.pid, signal.SIGCONT)
            both = wait_for(lambda: any(re.search(r"^blik: frame .* keys=([2-9])", x) for x in b.out[n0:]), 5)
            drawing_stopped(b, 0.5, 5)
            check(f"keys: Delete in the frame that opens {what} trashes nothing", both and not trashed() and count(c) == 4,
                  str((both, len(trashed()), count(c))))
            press(b, "Escape")
            c.cmd("blik", "filter_all")
        c.cmd("quit")
        b.stop()

        # D-529: a link that leads out of its folder is asked about before the file it leads to changes
        d, _ = folder("asks", 2)
        away, was = folder("asks-away", 1)
        there = away / "1.png"
        (d / "3.png").symlink_to(there)
        size = lambda p: Image.open(p).size  # noqa: E731
        b, c = start("asks", d / "3.png")

        def edit(what, how):
            n0 = len(b.out)
            what()
            return wait_for(lambda: any(x.startswith(f"blik: edit {how}") for x in b.out[n0:]), 10)
        turn = lambda: c.cmd("blik", "write_rotate_cw")  # noqa: E731
        asks = edit(turn, "RotateCW: asks about another folder")
        kept = there.read_bytes() == was[1]
        c.cmd("blik", "zoom_in")
        again = edit(turn, "RotateCW: asks about another folder")
        check("asks: the first press turns nothing, and another command in between ends the question", asks and kept and again and there.read_bytes() == was[1],
              str((asks, kept, again)))
        check("asks: the second press turns the file there, the link stays", edit(turn, "RotateCW: written") and size(there) == (300, 400)
              and (d / "3.png").is_symlink(), str(size(there)))
        c.ok("asks: undo", "blik", "undo")
        check("asks: undo asks nothing", wait_for(lambda: there.read_bytes() == was[1], 5))
        c.cmd("blik", "scale_fit")
        press(b, "alt+c")
        r = wait_for(lambda: sway_node(drv, b.proc.pid))["rect"]
        x, y = r["x"] + r["width"] // 2, r["y"] + r["height"] // 2
        with kb.held("shift"):
            ptr.drag(x - 60, y - 60, x + 60, y + 60)
        asks = edit(lambda: kb.tap("Return"), "crop: asks about another folder")
        kept = there.read_bytes() == was[1]
        check("asks: Enter in the crop asks too, a second one cuts", asks and kept and edit(lambda: kb.tap("Return"), "crop: written")
              and size(there) != (400, 300), str((asks, kept, size(there))))
        c.ok("asks: undo", "blik", "undo")
        wait_for(lambda: there.read_bytes() == was[1], 5)

        # many: one question; an answer while other pictures are being turned waits for them (T-639)
        noise = Image.effect_noise((3000, 2200), 60).convert("RGB")
        noise.save(d / "4.png", compress_level=1)
        many = [d / f"{i}.png" for i in range(4, 16)]
        for p in many[1:]:
            shutil.copy(many[0], p)
        wait_for(lambda: count(c) == 15, 10)
        drawing_stopped(b, 0.3, 10)
        for i in (1, 2):
            c.cmd("set_property", "playlist-pos", i)
            c.cmd("blik", "mark_toggle")
        n0 = len(b.out)
        turn()
        frames_after(b, n0, 3, 5)
        drawing_stopped(b, 0.5, 5)
        kept = size(d / "2.png") == (400, 300) and there.read_bytes() == was[1]
        c.cmd("blik", "mark_invert")
        turn()
        busy = wait_for(lambda: any(size(p) == (2200, 3000) for p in many if p.exists()), 20)
        kb.tap("Return")
        done = wait_for(lambda: all(p.exists() and size(p) == (2200, 3000) for p in many), 60)
        waits = size(d / "2.png") == (400, 300)
        drawing_stopped(b, 0.5, 10)
        kb.tap("Return")
        both = wait_for(lambda: size(d / "2.png") == (300, 400) and size(there) == (300, 400), 10)
        check("asks: many get one question, and its answer waits for the write that runs", kept and busy and done and waits and both,
              str((kept, busy, done, waits, both)))
        for _ in range(2):
            c.cmd("blik", "undo")
        back = wait_for(lambda: size(d / "2.png") == (400, 300) and there.read_bytes() == was[1]
                        and all(p.exists() and size(p) == (3000, 2200) for p in many), 60)
        check("asks: undo gives both back", back)
        c.cmd("quit")
    finally:
        ptr.close()
        for w in windows:
            w.stop()


def quitting(rig, kb):
    """A quit waits for the copies that are being written, a second one for those that are begun (T-622, the audit's
    entry 8): no cut file is left either way."""
    from PIL import Image  # noqa: PLC0415
    env, drv = rig.env_for("blik-quitting", fresh=True), rig.driver_env()
    d = SCRATCH / "rig" / "quitting"
    if d.exists():
        rig.scratch_rmtree(d)
    d.mkdir(parents=True)
    # noise, so that each takes a while to read and to write
    count = 3 * (os.cpu_count() or 8)
    picture = Image.effect_noise((3000, 2200), 60).convert("RGB")
    picture.save(d / "01.jpg", quality=92)
    for i in range(2, count + 1):
        shutil.copy(d / "01.jpg", d / f"{i:02}.jpg")

    def whole(p):
        try:
            with Image.open(p) as im:
                im.load()
            return True
        except OSError:
            return False

    for name, quits in (("once", 1), ("twice", 2)):
        b = Blik(env, Path(env["XDG_RUNTIME_DIR"]) / f"blik-quit-{name}.sock", str(d / "01.jpg"))
        try:
            c = Client(b.sock)
            wait_for(lambda: b.showing(d / "01.jpg") and any(f for _, f in sway_title(drv)))
            n0 = len(b.out)
            c.ok(f"quit {name}: all are marked", "blik", "mark_invert")
            c.ok(f"quit {name}: smaller copies of all", "blik", "shrink")
            begun = wait_for(lambda: (d / "export").is_dir() and any((d / "export").iterdir()), 20)
            for _ in range(quits):
                c.raw('{"command": ["quit"]}')
            t0 = time.monotonic()
            ended = wait_for(lambda: b.proc.poll() is not None, 60)
            took = time.monotonic() - t0
            made = sorted((d / "export").iterdir()) if begun else []
            cut = [p.name for p in made if p.name.startswith(".") or not whole(p)]
            said = [x for x in b.out[n0:] if "export" in x]
            check(f"quit {name}: blik ends by itself and leaves no cut copy", begun and ended and b.proc.returncode == 0 and not cut,
                  str((bool(begun), b.proc.poll(), len(made), cut[:4])))
            right = len(made) == count if quits == 1 else 0 < len(made) < count
            check(f"quit {name}: {'every copy is there' if quits == 1 else 'only the begun ones are there'}", right, f"{len(made)} of {count}; {said}")
            print(f"NOTE  quit {name}: {len(made)} of {count} copies, {took:.1f} s after the quit")
        finally:
            b.stop()
        if (d / "export").is_dir():
            rig.scratch_rmtree(d / "export")


class Pulse:
    """Asks blik for its pid without a break on a connection of its own: how long the longest answer took."""

    def __init__(self, sock):
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.s.connect(str(sock))
        self.longest, self.ended = 0.0, threading.Event()
        self.thread = threading.Thread(target=self._ask, daemon=True)
        self.thread.start()

    def _ask(self):
        while not self.ended.wait(0.002):
            t0 = time.monotonic()
            self.s.sendall(b'{"command": ["get_property", "pid"], "request_id": 1}\n')
            got = b""
            while b'"request_id"' not in got:
                more = self.s.recv(65536)
                if not more:
                    return
                got += more
            self.longest = max(self.longest, time.monotonic() - t0)

    def end(self):
        """The longest answer in s, the one that is still out included."""
        self.ended.set()
        self.thread.join(60)
        self.s.close()
        return self.longest


def many(rig):
    """The window answers while thousands of marked files are trashed, named and brought back (the audit's entry 15), while an
    undo of many turned pictures writes (29), and it draws nothing while a clipboard program stays (30); T-623."""
    from PIL import Image  # noqa: PLC0415
    env, drv = rig.env_for("blik-many", fresh=True), rig.driver_env()
    conf = Path(env["XDG_CONFIG_HOME"]) / "blik"
    conf.mkdir(parents=True, exist_ok=True)
    # as wl-copy --foreground: it stays as long as the clipboard is its own
    stays = "cat > /dev/null; touch copied; until [ -e go ]; do sleep 0.02; done"
    root = SCRATCH / "rig" / "many"
    if root.exists():
        rig.scratch_rmtree(root)
    root.mkdir(parents=True)
    stays = stays.replace("copied", str(root / "copied")).replace("[ -e go ]", f"[ -e {root / 'go'} ]")
    (conf / "config.toml").write_text(f"[clipboard]\ntext_command = {json.dumps(['sh', '-c', stays])}\n"
                                      '[organize]\nrename_pattern = "%Y-%m-%d"\n')
    dated = Image.Exif()
    dated.get_ifd(0x8769)[0x9003] = "2026:10:07 14:32:05"

    def folder(name, count, size, noise):
        d = root / name
        d.mkdir()
        im = Image.effect_noise(size, noise).convert("RGB")
        im.save(d / "00000.jpg", quality=90, exif=dated)
        data = (d / "00000.jpg").read_bytes()
        for i in range(1, count):
            (d / f"{i:05}.jpg").write_bytes(data)
        return d

    def start(name, d):
        b = Blik(env, Path(env["XDG_RUNTIME_DIR"]) / f"blik-many-{name}.sock", str(d / "00000.jpg"))
        c = Client(b.sock)
        wait_for(lambda: b.showing(d / "00000.jpg") and any(f for _, f in sway_title(drv)))
        drawing_stopped(b, 0.3, 5)
        return b, c

    def timed(b, c, what, command, landed, limit=0.25):
        """The longest answer from `command` until `landed()`: a frame of a few files' work, not a frozen window."""
        n0 = len(b.out)
        pulse = Pulse(b.sock)
        t0 = time.monotonic()
        c.raw(json.dumps({"command": ["blik", command]}))
        done = wait_for(lambda: landed(b.out[n0:]), 60)
        took = time.monotonic() - t0
        longest = pulse.end()
        check(f"many: {what}: the window answers all the time", done and longest < limit, f"done {bool(done)}, longest {longest:.2f} s")
        print(f"NOTE  many: {what}: {took:.2f} s, the longest answer {longest * 1000:.0f} ms")
        drawing_stopped(b, 0.3, 5)

    def said(text):
        return lambda lines: any(text in x for x in lines)

    b = None
    try:
        count = 10_000
        d = folder("small", count, (32, 24), 10)
        b, c = start("small", d)
        c.ok("many: one is marked", "blik", "mark_toggle")
        c.ok("many: and then all others", "blik", "mark_invert")
        timed(b, c, f"{count - 1} trashed", "trash", said(f"blik: cull trashing {count - 1}: "))
        check("many: one is left", len(list(d.iterdir())) == 1, str(len(list(d.iterdir()))))
        timed(b, c, f"{count - 1} back", "undo", said(f"blik: cull undoing {count - 1}: "))
        check("many: all are back", len(list(d.iterdir())) == count, str(len(list(d.iterdir()))))
        c.ok("many: none is marked", "blik", "mark_clear")
        c.ok("many: all are marked", "blik", "mark_invert")
        timed(b, c, f"{count} get one name", "rename_marked", said("blik: rename line "))
        n0 = len(b.out)
        c.cmd("blik", "mark_clear")
        c.ok("many: a path is copied", "blik", "copy_path")
        there = wait_for(lambda: (root / "copied").exists(), 5)
        n0 = len(b.out)
        # what the window drew in the second in which nothing happens
        t0 = time.time() * 1000
        wait_for(lambda: time.time() * 1000 > t0 + 1200, 2)
        drawn = sum(1 for x in b.out[n0:] if (m := re.match(r"blik: frame unix_ms=(\d+) ", x)) and int(m.group(1)) > t0 + 200)
        n0 = len(b.out)
        (root / "go").touch()
        told = wait_for(lambda: any(x.startswith("blik: frame unix_ms=") for x in b.out[n0:]), 5)
        check("many: no frame is drawn while the clipboard's program stays, one is when it ends", there and drawn < 5 and told,
              str((bool(there), drawn, bool(told))))
        print(f"NOTE  many: {drawn} frames in a second beside the clipboard's program")
        b.stop()

        turned = 40
        d = folder("turned", turned, (3200, 2400), 40)
        b, c = start("turned", d)
        c.ok("many: all pictures are marked", "blik", "mark_invert")
        timed(b, c, f"{turned} turned", "write_rotate_cw", lambda _: Image.open(d / f"{turned - 1:05}.jpg").size == (2400, 3200), 1.0)
        wait_for(lambda: any("u to undo all" in x for x in b.out), 10)
        timed(b, c, f"{turned} turned back", "undo", said(f"blik: undo edits: {turned}/{turned} back"))
    finally:
        if b:
            b.stop()
        (root / "go").touch()


def soft(shot, x0, x1, y):
    """How many pixels of the row `y` between `x0` and `x1` are neither dark nor light: the width of a picture's edge."""
    w, _, px = shot
    row = [px[(y * w + x) * 3 + 1] for x in range(round(x0), round(x1))]
    return sum(48 < v < 208 for v in row) if min(row) <= 48 and max(row) >= 208 else 99


def fresh(rig):
    """What is on screen is what the file holds, and what was read of a file stays with it (T-624): the turn undone at once
    (the audit's entry 10), stars after another program's rename and for a new file (16), a folder that goes while the
    kernel loses events (18), and pictures beside the current one once a small window grew (19)."""
    from PIL import Image  # noqa: PLC0415
    env, drv = rig.env_for("blik-fresh", fresh=True), rig.driver_env()
    root = SCRATCH / "rig" / "fresh"
    if root.exists():
        rig.scratch_rmtree(root)
    root.mkdir(parents=True)
    running = []

    def start(name, first, *more):
        b = Blik(env, Path(env["XDG_RUNTIME_DIR"]) / f"blik-fresh-{name}.sock", str(first), *map(str, more))
        running.append(b)
        c = Client(b.sock)
        wait_for(lambda: b.showing(first))
        return b, c

    def size(b, w, h):
        subprocess.run(["swaymsg", f"[pid={b.proc.pid}] floating enable, resize set {w} {h}, move position 0 0"], env=drv,
                       capture_output=True, check=True)
        wait_for(lambda: (n := sway_node(drv, b.proc.pid)) and (n["rect"]["width"], n["rect"]["height"]) == (w, h))
        drawing_stopped(b, 0.4, 10)

    def rated(path, stars):
        Path(f"{path}.xmp").write_text(
            '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
            f'<rdf:Description xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="{stars}"/></rdf:RDF></x:xmpmeta>')

    def count(c):
        return c.cmd("get_property", "playlist-count").get("data")

    try:
        # --- 19: a page of cells and two panes, made for a small window that grows
        d = root / "edges"
        d.mkdir()
        half = Image.new("RGB", (2000, 3000))
        half.paste((255, 255, 255), (1000, 0, 2000, 3000))
        half.save(d / "00.png", compress_level=1)
        for i in range(1, 78):
            shutil.copyfile(d / "00.png", d / f"{i:02}.png")
        for i in (78, 79):
            half.resize((600, 900)).save(d / f"{i}.png")
        b, c = start("edges", d / "00.png")

        def far(i):
            """Picture `i` in a small window, nowhere near one that was decoded for a large one."""
            size(b, 320, 240)
            c.cmd("set_property", "playlist-pos", i)
            wait_for(lambda: b.showing(d / f"{i:02}.png"))
            return next(x for x in b.out if x.startswith(f"blik: showing {d / f'{i:02}.png'} ")).split(" texture ")[-1].split()[0]
        first = far(40)
        check("fresh: decoded for the small window", first == "160x240", first)
        c.ok("fresh: the collage in a small window", "blik", "collage")
        drawing_stopped(b, 0.4, 10)
        size(b, 1600, 900)
        line = next((x for x in reversed(b.out) if x.startswith("blik: collage ") and " cells cursor " in x), "")
        cells = [tuple(map(float, r.split(","))) for r in line.split(": ")[-1].split()]

        def widths(places):
            shot = grab(drv, sway_node(drv, b.proc.pid)["rect"])
            return [soft(shot, x + w * 0.2, x + w * 0.8, round(y + h * 0.5)) for x, y, w, h in places]
        got = suite_waits.grab_until(lambda: widths(cells), lambda g: max(g) <= 2, 5)
        check("fresh: each cell is sharp after the window grew", len(cells) >= 4 and max(got) <= 2, f"edges of {got} px, cells {cells}")
        c.ok("fresh: the collage closed", "blik", "collage")
        first = far(70)
        check("fresh: decoded for the small window again", first == "160x240", first)
        c.ok("fresh: compare in a small window", "blik", "compare")
        drawing_stopped(b, 0.4, 10)
        size(b, 1600, 900)
        panes = [(0, 0, 800, 800), (800, 0, 800, 800)]
        got = suite_waits.grab_until(lambda: widths(panes), lambda g: max(g) <= 2, 5)
        check("fresh: both panes are sharp after the window grew", max(got) <= 2, f"edges of {got} px")
        c.ok("fresh: compare closed", "blik", "compare")
        c.cmd("set_property", "playlist-pos", 78)
        wait_for(lambda: b.showing(d / "78.png"))
        c.ok("fresh: two whole pictures compared", "blik", "compare")
        drawing_stopped(b, 0.4, 10)
        for _ in range(6):
            c.cmd("blik", "zoom_in")
        got = suite_waits.grab_until(lambda: widths(panes), lambda g: max(g) == 0, 5)
        check("fresh: past 200 % both panes have hard pixels", max(got) == 0, f"edges of {got} px")
        b.stop()

        # --- 10: a turn undone while the turned file is decoded
        d = root / "turn"
        d.mkdir()
        big = Image.effect_noise((3600, 2400), 60).convert("RGB")
        for i, colour in enumerate(CORNERS):
            big.paste(colour, (1800 * (i % 2), 1200 * (i // 2) + 200, 1800 * (i % 2) + 1800, 1200 * (i // 2) + 1200))
        big.save(d / "big.png", compress_level=1)
        b, c = start("turn", d / "big.png")
        c.ok("fresh: the picture is turned in its file", "blik", "write_rotate_cw")

        def size():
            try:
                return Image.open(d / "big.png").size
            except FileNotFoundError:  # the original goes to the trash, then the turned one gets its name
                return None
        turned_now = wait_for(lambda: size() == (2400, 3600), 60)
        back = wait_for(lambda: c.cmd("blik", "undo") and size() == (3600, 2400), 30)
        drawing_stopped(b, 1.0, 30)
        rect = sway_node(drv, b.proc.pid)["rect"]
        want = turned_corners(0, 0)

        def corners():
            return corners_seen(grab(drv, rect), (0, 0, rect["width"], rect["height"]))
        got = suite_waits.grab_until(corners, lambda g: g == want, 3)
        check("fresh: the turn undone at once is undone on screen", turned_now and back and got == want, f"corners {got}, not {want}")
        b.stop()

        # --- 10 again: the turned file in its cell of the collage
        d = root / "cells"
        d.mkdir()
        img = Image.new("RGB", (900, 600))
        for i, colour in enumerate(CORNERS):
            img.paste(colour, (450 * (i % 2), 300 * (i // 2), 450 * (i % 2) + 450, 300 * (i // 2) + 300))
        for i in range(2):
            img.save(d / f"{i}.png")
        b, c = start("cells", d / "0.png")
        rect = sway_node(drv, b.proc.pid)["rect"]

        def cells_now():
            line = next((x for x in reversed(b.out) if x.startswith("blik: collage ") and " cells cursor " in x), "")
            return [tuple(map(float, r.split(","))) for r in line.split(": ")[-1].split()]

        def cell_corners():
            shot = grab(drv, rect)
            return [corners_seen(shot, (x, y, x + w, y + h)) for x, y, w, h in cells_now()]
        flat, turned_one = turned_corners(0, 0), turned_corners(0, 90)
        c.ok("fresh: one of two is turned in its file", "blik", "write_rotate_cw")
        wait_for(lambda: Image.open(d / "0.png").size == (600, 900))
        c.ok("fresh: a collage of the two", "blik", "collage")
        got = suite_waits.grab_until(cell_corners, lambda g: g == [turned_one, flat], 5)
        check("fresh: the turned one in its cell", got == [turned_one, flat], str(got))
        c.ok("fresh: undone in the collage", "blik", "undo")
        got = suite_waits.grab_until(cell_corners, lambda g: g == [flat, flat], 5)
        check("fresh: turned back in its cell", got == [flat, flat], f"{got}, the file {Image.open(d / '0.png').size}")
        b.stop()

        # --- 16: stars and the time order after what another program did
        d = root / "stars"
        d.mkdir()
        small = Image.new("RGB", (300, 200), (90, 120, 150))

        def taken(name, hour):
            exif = Image.Exif()
            exif.get_ifd(0x8769)[0x9003] = f"2026:10:07 {hour:02}:00:00"
            small.save(d / f".{name}", "JPEG", exif=exif)
            os.rename(d / f".{name}", d / name)
        for i in range(4):
            if i < 2:
                rated(d / f"{i}.jpg", 3)
            taken(f"{i}.jpg", 10 + i)
        b, c = start("stars", d / "0.jpg")
        wait_for(lambda: any(x.startswith("blik: watch ready") for x in b.out))
        c.ok("fresh: by time", "blik", "order_time")
        c.ok("fresh: the grid, with its stars", "blik", "toggle_grid")
        wait_for(lambda: any("sidecars read 4 files, 2 with" in x for x in b.out))
        os.rename(d / "1.jpg.xmp", d / "z.jpg.xmp")
        os.rename(d / "1.jpg", d / "z.jpg")
        rated(d / "new.jpg", 4)
        taken("new.jpg", 9)
        check("fresh: the list follows the folder", wait_for(lambda: count(c) == 5, 5), str(count(c)))
        c.cmd("blik", "toggle_grid")
        c.cmd("blik", "first")
        check("fresh: the new picture has its place in the order by time", wait_for(lambda: b.showing(d / "new.jpg"), 3), str(b.out[-3:]))
        c.ok("fresh: only the rated ones", "blik", "filter_stars")
        got = wait_for(lambda: count(c) == 3 and 3, 3) or count(c)
        check("fresh: the renamed and the new picture have their stars", got == 3, f"{got} of 3 rated")
        b.stop()

        # --- 16 again: sharpness and near duplicates of what came after the pass
        d = root / "sharp"
        d.mkdir()
        for i in range(3):
            Image.effect_noise((12, 8), 90).resize((600, 400), Image.Resampling.BICUBIC).convert("RGB").save(d / f"{i}.png")
        b, c = start("sharp", d / "0.png")
        wait_for(lambda: any(x.startswith("blik: watch ready") for x in b.out))
        c.ok("fresh: near duplicates, of which there are none", "blik", "mark_dupes_keep_sharpest")
        wait_for(lambda: any("mark_dupes_keep_sharpest 0 marked" in x for x in b.out), 20)
        c.ok("fresh: the sharpest first", "blik", "order_sharpest")
        Image.effect_noise((600, 400), 90).convert("RGB").save(d / ".new.png")
        os.rename(d / ".new.png", d / "new.png")
        wait_for(lambda: count(c) == 4)
        wait_for(lambda: sum(x.startswith("blik: sharpness pass") for x in b.out) == 2, 3)
        c.cmd("blik", "first")
        check("fresh: the new picture has its place in the order by sharpness", wait_for(lambda: b.showing(d / "new.png"), 3), str(b.out[-3:]))
        Image.open(d / "0.png").save(d / ".same.jpg", quality=80)
        os.rename(d / ".same.jpg", d / "same.jpg")
        wait_for(lambda: count(c) == 5)
        c.ok("fresh: near duplicates, of which there is one", "blik", "mark_dupes_keep_sharpest")
        got = wait_for(lambda: next((x for x in b.out if "mark_dupes_keep_sharpest 1 marked in 1 groups" in x), None), 5)
        check("fresh: the new near duplicate is found", got, str([x for x in b.out if "dupes" in x]))
        b.stop()

        # --- a file of a given list that is gone: one pass tries it, and no second one comes for it (T-639)
        d = root / "tried"
        d.mkdir()
        for i in range(3):
            small.save(d / f"{i}.jpg")
        b, c = start("tried", d / "0.jpg", d / "1.jpg", d / "2.jpg")
        wait_for(lambda: b.showing(d / "0.jpg"))
        (d / "2.jpg").unlink()
        c.ok("fresh: a list with a file that is gone, the sharpest first", "blik", "order_sharpest")
        passes = lambda: sum(x.startswith("blik: sharpness pass") for x in b.out)
        wait_for(passes, 10)
        for i in range(12):  # each has frames of its own, and every frame looks for what no pass has read
            c.cmd("blik", "next" if i % 2 else "first")
            wait_for(lambda: b.showing(d / f"{i % 2}.jpg") or b.showing(d / f"{1 - i % 2}.jpg"), 3)
        check("fresh: one pass is enough for a file that is gone", passes() == 1, f"{passes()} passes")
        b.stop()

        # --- 18: the folder goes while blik is held and the kernel's queue runs over; an empty one has its name then
        d = root / "gone"
        d.mkdir()
        for i in range(3):
            small.save(d / f"{i}.jpg")
        b, c = start("gone", d / "0.jpg")
        wait_for(lambda: any(x.startswith("blik: watch ready") for x in b.out))
        c.ok("fresh: a picture is marked", "blik", "mark_toggle")
        events = int(Path("/proc/sys/fs/inotify/max_queued_events").read_text())
        if events > 70_000:
            print(f"NOTE  fresh: the kernel queues {events} events here, too many to lose one")
        else:
            os.kill(b.proc.pid, signal.SIGSTOP)
            for i in range(events // 3 + 100):
                (d / f"{i}.tmp").write_bytes(b"")
                (d / f"{i}.tmp").unlink()
            os.rename(d, root / "gone.away")
            d.mkdir()
            os.kill(b.proc.pid, signal.SIGCONT)
            n0 = len(b.out)
            wait_for(lambda: any("watch stopped" in x or "watch joined" in x or "alert" in x for x in b.out[n0:]), 3)
            check("fresh: a folder that is gone keeps its list", count(c) == 3, f"{count(c)} of 3 left")
        b.stop()
    finally:
        for b in running:
            b.stop()


def videos(rig, kb):
    """A video that cannot play, one that is over at once and one with an odd name hold up nothing (T-625, the audit's
    entries 11, 24, 25 and 27)."""
    from PIL import Image  # noqa: PLC0415
    env, drv = rig.env_for("blik-videos", fresh=True), rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    root = SCRATCH / "rig" / "videos"
    if root.exists():
        rig.scratch_rmtree(root)
    root.mkdir(parents=True)
    running = []

    def clip(path, frames, rate=25):
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"testsrc2=size=320x240:rate={rate}", "-frames:v", str(frames),
                        "-c:v", "libx264", "-pix_fmt", "yuv420p", "-y", os.fsencode(path)], check=True)
        return path

    def picture(path, i):
        Image.new("RGB", (320, 240), (60 * i % 256, 90, 200)).save(path)
        return path

    def folder(name):
        d = root / name
        d.mkdir()
        return d

    def start(name, *args):
        b = Blik(env, rt / f"blik-videos-{name}.sock", *map(str, args))
        running.append(b)
        return b, Client(b.sock)

    def said(b, text, since=0):
        return any(text in x for x in b.out[since:] + b.err)

    long, short, one = clip(root / "long.mp4", 250), clip(root / "short.mp4", 8), clip(root / "one.mp4", 1)
    broken = root / "broken.mp4"
    broken.write_bytes(b"no video at all\n" * 4000)
    try:
        # --- 11: the slideshow goes on past a broken video and a list that is refused
        d = folder("slides")
        first, last = picture(d / "1.png", 1), picture(d / "5.png", 5)
        shutil.copyfile(broken, d / "2.mp4")
        middle = picture(d / "3.png", 3)
        (d / "4.edl").write_text("# mpv EDL v0\nhttp://h/a\n")
        b, c = start("slides", "--image-display-duration=1", first)
        check("videos: the slideshow goes on past a broken video", wait_for(lambda: b.showing(middle), 12))
        c.cmd("set_property", "playlist-pos", 3)
        check("videos: and past a list that is refused", wait_for(lambda: b.showing(last), 12))
        b.stop()

        # --- 11: a broken video is left by the viewer's keys, and says why it does not play
        b, c = start("keys", d / "2.mp4")
        why = wait_for(lambda: said(b, "cannot play 2.mp4: "), 5)
        check("videos: a broken video says so", why, str([x for x in b.out if "video" in x][-3:]))
        wait_for(lambda: any(f for _, f in sway_title(drv)))
        drawing_stopped(b, 0.3, 5)
        kb.tap("Right")
        check("videos: Right goes on from it", wait_for(lambda: b.showing(middle), 5))
        b.stop()

        # --- 11: at a video's end the list goes on, past a broken one too, and stays on the last
        d = folder("end")
        shutil.copyfile(short, d / "1.mp4")
        shutil.copyfile(broken, d / "2.mp4")
        after = picture(d / "3.png", 3)
        b, c = start("end", d / "1.mp4")
        check("videos: the list goes on by itself past a broken video", wait_for(lambda: b.showing(after), 15))
        b.stop()
        d = folder("last")
        shutil.copyfile(short, d / "1.mp4")
        shutil.copyfile(broken, d / "2.mp4")
        b, c = start("last", "--image-display-duration=1", d / "1.mp4")
        there = wait_for(lambda: said(b, "cannot play 2.mp4: "), 8)
        stays = there and suite_waits.never(lambda: b.proc.poll() is not None, 3, "measured: three times a slide's second, blik stays open")
        check("videos: a broken last file does not close blik", stays, str((bool(there), b.proc.poll())))
        b.stop()

        # --- 25: a name that is not UTF-8
        d = folder("names")
        odd = os.path.join(os.fsencode(d), b"caf\xe9.mp4")
        shutil.copyfile(long, odd)
        b, c = start("names", d)
        c.cmd("blik", "viewer")
        got = wait_for(lambda: c.cmd("get_property", "duration").get("data"), 6)
        check("videos: a name that is not UTF-8 plays", got and abs(got - 10) < 0.5, str(got))
        b.stop()

        # --- 24 and 11: a collage's slideshow waits for one play of a video, however short, and for no broken one
        for name, video in (("short", short), ("one", one), ("broken", broken)):
            d = folder(f"cells-{name}")
            for i in range(9):
                if i == 1:
                    shutil.copyfile(video, d / f"{i}.mp4")
                else:
                    picture(d / f"{i}.png", i)
            b, c = start(f"cells-{name}", "--image-display-duration=1", d / "0.png")
            n0 = len(b.out)
            c.ok(f"videos: a collage with the {name} video", "blik", "collage")
            wait_for(lambda: said(b, "collage cell plays", n0) or said(b, "cannot play", n0), 5)
            pages = {x.split(": ", 2)[-1].split(" cells")[0] for x in b.out[n0:] if x.startswith("blik: collage ")}
            at = c.cmd("get_property", "playlist-pos").get("data")
            moved = wait_for(lambda: c.cmd("get_property", "playlist-pos").get("data") != at, 12)
            check(f"videos: the collage goes on past the {name} video", moved, str((at, sorted(pages)[:2])))
            b.stop()

        # --- 27: a tile's list from its socket is the list its events tell of
        d = folder("list")
        pic = picture(d / "p.png", 2)
        b, c = start("tiles", "--tiles")
        since = c.mark()
        c.ok("videos: a tile", "blik-tile-open", str(rt / "blik-videos-tile.sock"), str(long))
        shown = c.event(lambda e: e.get("event") == "blik-shown", since)
        check("videos: its video is shown", shown and shown.get("kind") == "video", str(shown))
        t = Client(rt / "blik-videos-tile.sock")
        since = c.mark()
        t.ok("videos: a picture for it", "loadfile", str(pic))
        shown = c.event(lambda e: e.get("event") == "blik-shown", since)
        check("videos: its event tells of the picture", shown and shown.get("kind") == "picture", str(shown))
        n0 = len(b.out)
        t.ok("videos: a broken file for it", "loadfile", str(broken))
        check("videos: the tile says it cannot play it", wait_for(lambda: said(b, "tile 1: cannot play broken.mp4: ", n0), 6))
        b.stop()

        # --- 11: a clip screen goes on without a clip that is broken, the reference too
        for name, order in (("clip", (long, broken, long)), ("reference", (broken, long, long))):
            listing = root / f"{name}.txt"
            listing.write_text("".join(f"{p}\t{i}\n" for i, p in enumerate(order)))
            b, c = start(f"screens-{name}", f"--clip-screens={listing}")
            line = wait_for(lambda: next((x for x in b.out if x.startswith("blik: clip transport show: ")), None), 14)
            check(f"videos: a clip screen begins without its broken {name}", line and "not met" not in line, str(line))
            t0 = wait_for(lambda: c.cmd("get_property", "time-pos").get("data"), 4)
            later = t0 and wait_for(lambda: (c.cmd("get_property", "time-pos").get("data") or 0) > t0 + 0.2, 4)
            check(f"videos: and plays without its {name}", later, str(t0))
            c.cmd("set_property", "pause", True)
            check(f"videos: and rests when paused without its {name}", drawing_stopped(b, 1, 5))
            b.stop()
        # --- D-519: an enlarged HDR video has no black line beside a bright edge
        grey = root / "grey.mkv"
        tags = ("bt2020", "smpte2084", "bt2020nc")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "color=gray:size=640x360:rate=25", "-frames:v", "50", "-vf",
                        "format=yuv420p10le,geq=lum='if(between(X\\,200\\,440)*between(Y\\,100\\,260)\\,850\\,327)':cb=512:cr=512,"
                        f"setparams=color_primaries={tags[0]}:color_trc={tags[1]}:colorspace={tags[2]}:range=tv", "-c:v", "ffv1",
                        "-color_primaries", tags[0], "-color_trc", tags[1], "-colorspace", tags[2], "-y", str(grey)], check=True)
        b, c = start("grey", grey)
        wait_for(lambda: c.cmd("get_property", "time-pos").get("data"))
        wait_for(lambda: any(f for _, f in sway_title(drv)))
        c.cmd("set_property", "pause", True)
        drawing_stopped(b, 0.5, 5)
        w, h, px = grab(drv, sway_node(drv, b.proc.pid)["rect"])
        row = [px[(h // 2 * w + x) * 3 + 1] for x in range(w)]
        edge = next(x for x in range(1, w) if row[x] > max(row) / 2)
        plain, darkest = row[edge - w // 20], min(row[edge - 12:edge])
        check("videos: no black line beside a bright edge in HDR", plain > 20 and darkest > plain - 8, f"grey {plain}, darkest {darkest}")
    finally:
        for b in running:
            b.stop()


def hands(rig, kb):
    """What the keyboard and the mouse do (T-626): signs as keys (the audit's entry 23), a right or middle press that pulls at
    nothing, a large folder read beside the window, and tiles that rest while they are put in order."""
    from PIL import Image  # noqa: PLC0415
    from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
    env, drv = rig.env_for("blik-hands", fresh=True), rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    root = SCRATCH / "rig" / "hands"
    if root.exists():
        rig.scratch_rmtree(root)
    here, into, deep = root / "here", root / "into", root / "deep"
    for d in (here, into, deep):
        d.mkdir(parents=True)
    pics = [here / f"{i}.png" for i in range(5)]
    for i, p in enumerate(pics):
        Image.new("RGB", (640, 480), (50 * i, 90, 200)).save(p)
    clip = root / "clip.mp4"
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=60", "-c:v", "libx264",
                    "-preset", "ultrafast", "-pix_fmt", "yuv420p", str(clip)], check=True, timeout=60)
    conf = root / "hands.toml"
    conf.write_text('[tree]\nstart = "folder"\n\n[keys.viewer]\n"-" = "last"\n"\'" = "first"\n"\\\\" = "next"\n"`" = "prev"\n'
                    '"shift+?" = "mark_toggle"\n"#" = "next"\n')
    ptr = VirtualPointer(drv)
    running, helpers = [], []

    def start(name, *args):
        b = Blik(env, rt / f"blik-hands-{name}.sock", "--config", str(conf), *map(str, args))
        running.append(b)
        c = Client(b.sock)
        wait_for(lambda: any(f for _, f in sway_title(drv)))
        return b, c

    def at(b, x, y):
        node = sway_node(drv, b.proc.pid)["rect"]
        return round(node["x"] + x), round(node["y"] + y)

    def last(b, pattern):
        return next((m for x in reversed(b.out) if (m := re.match(pattern, x))), None)

    def rests(b, what):
        """Frames drawn in a second in which nothing happens."""
        drawing_stopped(b, 0.3, 4)
        n0, t0 = len(b.out), time.monotonic()
        wait_for(lambda: time.monotonic() > t0 + 1, 2)
        drawn = sum(x.startswith("blik: frame unix_ms=") for x in b.out[n0:])
        check(f"hands: {what}: the window rests", drawn < 5, f"{drawn} frames in a second")

    try:
        # --- signs as keys
        b, c = start("keys", pics[0])
        wait_for(lambda: b.showing(pics[0]))
        drawing_stopped(b, 0.3, 5)

        def place():
            return c.cmd("get_property", "playlist-pos").get("data")
        for key, sign, want in (("minus", "-", 4), ("grave", "`", 3), ("backslash", "\\", 4), ("apostrophe", "'", 0)):
            kb.tap(key)
            check(f"hands: the key {sign} does what its line says", wait_for(lambda want=want: place() == want, 2), str(place()))
        n0 = len(b.out)
        kb.tap("shift+slash")
        check("hands: shift+? is ?", wait_for(lambda: any(x.startswith("blik: marked 1") for x in b.out[n0:]), 2), str(b.out[n0:][-3:]))
        check("hands: a sign that never comes is said at the start",
              any("'#'" in x and "never fires" in x for x in b.out + b.err), str([x for x in b.err if "config" in x]))
        r = c.cmd("keybind", "SHARP", "playlist-next")
        check("hands: and refused to a program that binds it", r.get("error") != "success", str(r))
        b.stop()

        # --- the mouse: a right drag from the grid onto a folder moves nothing, a left one does
        b, c = start("mouse", pics[0])
        wait_for(lambda: b.showing(pics[0]))
        c.cmd("blik", "toggle_grid")
        c.cmd("blik", "toggle_tree")
        row = wait_for(lambda: last(b, r"blik: tree row at (-?\d+),(-?\d+),(\d+),(\d+): .* name=into$"), 5)
        drawing_stopped(b, 0.3, 5)
        x, y, w, h = (int(row[i]) for i in range(1, 5)) if row else (0, 0, 200, 20)
        cell, target = at(b, x + w + 90, 110), at(b, x + w / 2, y + h / 2)
        n0 = len(b.out)
        ptr.drag(*cell, *target, button="right")
        drawing_stopped(b, 0.4, 5)
        suite_waits.never(lambda: any(into.iterdir()), 0.5, "measured: a drop lands within 0.1 s")
        check("hands: a right drag onto a folder moves no picture", not any(into.iterdir()) and len(list(here.iterdir())) == 5,
              str([p.name for p in into.iterdir()]))
        c.cmd("blik", "mark_clear")
        ptr.drag(*cell, *target)
        check("hands: a left drag moves it", wait_for(lambda: any(into.iterdir()), 5), str(b.out[n0:][-3:]))
        b.stop()

        # --- a folder with 300,000 other files: read beside the window
        with (deep / "one.png").open("wb") as f:
            f.write(pics[4].read_bytes())
        for i in range(300):
            d = deep / f"d{i:03}"
            d.mkdir()
            for k in range(1000):
                os.close(os.open(d / f"{k}.txt", os.O_CREAT | os.O_WRONLY))
        b, c = start("deep", deep / "one.png")
        wait_for(lambda: b.showing(deep / "one.png"))
        c.cmd("blik", "toggle_tree")
        wait_for(lambda: last(b, r"blik: tree row at .* name=deep$"), 5)
        drawing_stopped(b, 0.3, 10)
        n0, pulse = len(b.out), Pulse(b.sock)
        c.raw(json.dumps({"command": ["blik", "tree_open_recursive"]}))
        read = wait_for(lambda: next((m for x in b.out[n0:] if (m := re.search(r"load_dir .* recursive=true, scan ([\d.]+) ms", x))), None), 60)
        longest = pulse.end() * 1000
        ms = float(read[1]) if read else 0
        # a fast disk cache reads them in 80 ms; below 50 a third of it is a frame, and would say nothing
        check("hands: the window answers while a large folder is read", read and longest < ms / 3 and ms > 50,
              f"the longest answer {longest:.0f} ms, the read {ms:.0f} ms")
        print(f"NOTE  hands: 300,000 files read in {ms:.0f} ms, the longest answer {longest:.0f} ms")
        drawing_stopped(b, 0.3, 10)
        n0 = len(b.out)
        c.raw(json.dumps({"command": ["blik", "tree_open_recursive"]}))
        wait_for(lambda: any(x.startswith("blik: frame unix_ms=") for x in b.out[n0:]), 5)
        kb.tap("Escape")
        check("hands: Esc stops the read", wait_for(lambda: any("folder read stopped" in x for x in b.out[n0:]), 5)
              and b.proc.poll() is None and not any("load_dir" in x for x in b.out[n0:]), str(b.out[n0:][-4:]))
        b.stop()
        rig.scratch_rmtree(deep)

        # --- a video's timeline: a right and a middle press go nowhere, a left one does
        b, c = start("band", clip)
        wait_for(lambda: (c.cmd("get_property", "time-pos").get("data") or 0) > 0.2)
        c.cmd("set_property", "pause", True)
        node = sway_node(drv, b.proc.pid)["rect"]
        ptr.move_to(*at(b, node["width"] * 0.5, node["height"] - 60))
        up = wait_for(lambda: last(b, r"blik: video strip at .*band at (\d+),(\d+),(\d+),(\d+)"), 5)
        x, y, w, h = (int(up[i]) for i in range(1, 5)) if up else (0, 0, 100, 10)
        there = at(b, x + w * 0.7, y + h / 2)
        for button, goes in (("right", False), ("middle", False), ("left", True)):
            n0 = len(b.out)
            ptr.move_to(*there)
            ptr.click(button)
            drawing_stopped(b, 0.4, 3)
            sought = any(x.startswith("blik: video strip seek") for x in b.out[n0:])
            check(f"hands: a {button} press on the timeline {'goes there' if goes else 'goes nowhere'}", up and sought == goes, str(b.out[n0:][-3:]))
        check("hands: and blik goes on", b.proc.poll() is None)
        b.stop()

        # --- the tiles' order: nothing moves, nothing is drawn
        w = Blik(env, rt / "blik-hands-w.sock", "--config", str(conf), "--tiles")
        running.append(w)
        c = Client(w.sock)
        for i in range(2):
            sock = rt / f"blik-hands-t{i}.sock"
            h = subprocess.Popen([str(BLIK), f"--tile-into={w.sock}", str(clip), f"--input-ipc-server={sock}"], env=env,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            launch_ledger.started(h.pid, "blik")
            helpers.append(h)
            wait_for(sock.exists)
            t = Client(sock)
            t.cmd("set_property", "pause", True)
            wait_for(lambda t=t: t.cmd("get_property", "pause").get("data") is True)
        rests(w, "two tiles that are paused")
        c.ok("hands: the tiles are put in order", "blik", "tiles_reorder")
        rests(w, "the order mode")
        w.stop()
    finally:
        for h in helpers:
            if h.poll() is None:
                h.terminate()
        for b in running:
            b.stop()


class Desk:
    """The desktop's two services that blik asks, on the rig's own bus: what they were asked, in order."""

    FILES = ("org.freedesktop.FileManager1", "/org/freedesktop/FileManager1",
             "<node><interface name='org.freedesktop.FileManager1'><method name='ShowItems'><arg type='as' direction='in'/>"
             "<arg type='s' direction='in'/></method></interface></node>")
    NOTES = ("org.freedesktop.Notifications", "/org/freedesktop/Notifications",
             "<node><interface name='org.freedesktop.Notifications'><method name='Notify'><arg type='s' direction='in'/>"
             "<arg type='u' direction='in'/><arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='s' direction='in'/>"
             "<arg type='as' direction='in'/><arg type='a{sv}' direction='in'/><arg type='i' direction='in'/>"
             "<arg type='u' direction='out'/></method><method name='GetServerInformation'><arg type='s' direction='out'/>"
             "<arg type='s' direction='out'/><arg type='s' direction='out'/><arg type='s' direction='out'/></method>"
             "<method name='GetCapabilities'><arg type='as' direction='out'/></method></interface></node>")

    def __init__(self, address):
        from gi.repository import Gio, GLib  # noqa: PLC0415
        self.shown, self.notes = [], []
        self.flags, self.lib, self.gio = {}, GLib, Gio
        context = GLib.MainContext.new()
        self.loop = GLib.MainLoop.new(context, False)
        ready = threading.Event()

        def serve():
            context.push_thread_default()
            how = Gio.DBusConnectionFlags
            self.bus = Gio.DBusConnection.new_for_address_sync(
                address, how.AUTHENTICATION_CLIENT | how.MESSAGE_BUS_CONNECTION, None, None)
            for name, path, xml in (self.FILES, self.NOTES):
                about = Gio.DBusNodeInfo.new_for_xml(xml).interfaces[0]
                self.bus.register_object(path, about, self.asked, None, None)
                self.bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName",
                                   GLib.Variant("(su)", (name, 4)), None, Gio.DBusCallFlags.NONE, 5000, None)
            ready.set()
            self.loop.run()

        threading.Thread(target=serve, daemon=True).start()
        if not ready.wait(10):
            raise RuntimeError("the desktop's services did not come up")

    def asked(self, _bus, _sender, _path, _interface, method, args, call):
        reply = None
        if method == "ShowItems":
            self.shown.append(args.unpack()[0])
        elif method == "Notify":
            self.notes.append(args.unpack()[4])
            reply = self.lib.Variant("(u)", (len(self.notes),))
        elif method == "GetServerInformation":
            reply = self.lib.Variant("(ssss)", ("blik's test", "blik", "1", "1.2"))
        else:
            reply = self.lib.Variant("(as)", (["body"],))
        call.return_value(reply)

    def close(self):
        self.loop.quit()
        self.bus.close_sync(None)


def links(rig, kb):
    """A link in a web page shows a file in the file manager (T-620): the entry that the package installs, clicked in Chromium and
    in Firefox with a new profile each, as a person does it, the browser's own question included."""
    from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
    env, drv = rig.env_for("blik-links", fresh=True), rig.driver_env()
    root = SCRATCH / "rig" / "links"
    if root.exists():
        rig.scratch_rmtree(root)
    pics, out, bin_ = root / "my pics", root / "out", root / "bin"
    for d in (pics, out, bin_):
        d.mkdir(parents=True)
    name = "Pr\u00e1zdniny, 'l\u00e9to' & 100%.jpg"
    for f in (pics / name, out / "secret.jpg"):
        f.write_bytes(b"")
    (bin_ / "blik").symlink_to(BLIK)
    env["PATH"] = f"{bin_}:{env['PATH']}"
    apps = Path(env["XDG_DATA_HOME"]) / "applications"
    apps.mkdir(parents=True, exist_ok=True)
    package = BLIK.resolve().parent.parent / "share/applications/blik-link.desktop"
    shutil.copy(package if package.is_file() else ROOT / "pkg/blik-link.desktop", apps)
    subprocess.run(["update-desktop-database", str(apps)], check=True, timeout=20)
    conf = Path(env["XDG_CONFIG_HOME"]) / "blik" / "config.toml"
    conf.parent.mkdir(parents=True, exist_ok=True)

    def link(path):
        return "blik://show?path=" + urllib.parse.quote(str(path), safe="/-._~")

    def direct(url, **other):
        r = subprocess.run([str(BLIK), "link", url], env={**env, **other}, capture_output=True, text=True, timeout=30)
        return r.returncode, r.stderr

    # the page's upper half is the good link, the lower one leads out
    page = ("<!doctype html><title>links</title><style>*{margin:0}a{display:block;height:50vh;background:#246;color:#fff}"
            f"a+a{{background:#642}}</style><a href=\"{link(pics / name)}\">in</a><a href=\"{link(out / 'secret.jpg')}\">out</a>")
    asked = []

    class Page(http.server.BaseHTTPRequestHandler):
        def do_GET(self):  # noqa: N802 - the module's name for it
            asked.append(self.path)
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(page.encode())

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    address = f"http://127.0.0.1:{server.server_port}/"
    desk, ptr = Desk(env["DBUS_SESSION_BUS_ADDRESS"]), VirtualPointer(drv)
    want = [["file://" + urllib.parse.quote(str(pics / name), safe="/-._~")]]
    try:
        conf.write_text("")
        code, said = direct(link(pics / name))
        check("links: without named folders nothing is shown, and the notice says where they are named",
              code == 1 and not desk.shown and len(desk.notes) == 1 and "Settings, External programs" in desk.notes[0], f"{code} {said} {desk.notes}")
        code, said = direct(link(pics / name))
        check("links: a second refusal within ten seconds shows no second notice", code == 1 and len(desk.notes) == 1, f"{desk.notes}")
        check("links: neither line says what the link said", name not in said and str(pics) not in desk.notes[0], said)
        conf.write_text(f'[links]\nfolders = ["{pics}"]\n')
        code, said = direct("blik://open?path=/etc/passwd")
        check("links: another command does nothing", code == 2 and not desk.shown and len(desk.notes) == 1, f"{code} {said}")
        stamp = Path(env["XDG_RUNTIME_DIR"]) / "blik" / "link-notice.last"
        # a desktop with gdbus alone, then one where no file manager answers
        (bare := root / "bare").mkdir()
        (bare / "gdbus").symlink_to(shutil.which("gdbus"))
        stamp.unlink()
        for path in (pics / name, pics / "gone.jpg"):
            direct(link(path), PATH=str(bare))
        check("links: without dbus-send and notify-send gdbus asks both services", desk.shown == want and len(desk.notes) == 2 and
              desk.notes[1].endswith("is not there."), f"{desk.shown} {desk.notes}")
        opened = root / "opened"
        with open(os.open(bare / "xdg-open", os.O_CREAT | os.O_WRONLY, 0o755), "w") as f:
            f.write(f"#!/bin/sh\nprintf %s \"$*\" > '{opened}.part'\n/usr/bin/mv '{opened}.part' '{opened}'\n")
        wait_for(lambda: float((stamp.parent / "link.last").read_text()) / 1000 + 1 < time.time(), 3)
        code, said = direct(link(pics / name), PATH=str(bare), DBUS_SESSION_BUS_ADDRESS="unix:path=/nowhere")
        check("links: where no file manager answers, the folder alone opens", code == 0 and wait_for(opened.exists, 5) and
              opened.read_text() == str(pics), f"{code} {said}")
        chromium = ["chromium", f"--user-data-dir={root / 'chromium'}", "--no-first-run", "--no-default-browser-check", "--ozone-platform=wayland",
                    "--password-store=basic", "--disable-background-networking", "--disable-component-update", "--disable-sync", address]
        profile = root / "firefox"
        profile.mkdir()
        (profile / "user.js").write_text("".join(f'user_pref("{k}", {v});\n' for k, v in {
            "browser.aboutwelcome.enabled": "false", "browser.shell.checkDefaultBrowser": "false", "datareporting.policy.dataSubmissionEnabled": "false",
            "app.normandy.enabled": "false", "toolkit.telemetry.reportingpolicy.firstRun": "false", "browser.startup.homepage_override.mstone": '"ignore"',
            "termsofuse.bypassNotification": "true", "security.dialog_enable_delay": "0", "browser.sessionstore.resume_from_crash": "false"}.items()))
        firefox = ["firefox", "--no-remote", "--profile", str(profile), address]
        for browser, argv in (("Chromium", chromium), ("Firefox", firefox)):
            follow_links(browser, argv, {**env, "MOZ_ENABLE_WAYLAND": "1"}, drv, kb, ptr, desk, want, asked, stamp, root)
    finally:
        ptr.close()
        desk.close()
        server.shutdown()


def follow_links(browser, argv, env, drv, kb, ptr, desk, want, asked, stamp, root):
    """The two links of the page clicked in one browser: the first shows its file, the second is refused with a notice."""
    desk.shown.clear()
    desk.notes.clear()
    asked.clear()
    stamp.unlink(missing_ok=True)
    proc = subprocess.Popen(argv, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    launch_ledger.started(proc.pid, "browser")
    shots = []

    def rect():
        node = sway_node(drv, proc.pid)
        return node and "links" in (node.get("name") or "") and node["rect"]

    def page_is(dark):
        """Whether the page is drawn, in its own colour or darkened under the question of the browser."""
        shots.append(grab(drv, rect()))
        w, h, px = shots[-1]
        r, g, b = px[(at := (h // 3 * w + w // 20) * 3) : at + 3]
        return abs(r * 2 - g) < 12 and abs(r * 3 - b) < 18 and (8 < g < 50 if dark else abs(g - 0x44) < 6)

    def click(share):
        r = rect()
        wait_for(lambda: page_is(dark=False), 15, 0.1)
        ptr.move_to(round(r["x"] + r["width"] / 2), round(r["y"] + r["height"] * share))
        ptr.click()
        if not wait_for(lambda: page_is(dark=True), 15, 0.1):
            return
        # a browser takes no answer in the first moment, so that nobody says yes by accident
        *first, yes = ACCEPTS[browser]
        for key in first:
            kb.tap(key)
        wait_for(lambda: kb.tap(yes) or wait_for(lambda: not page_is(dark=True), 0.5, 0.1), 10)

    try:
        if not check(f"links: {browser}: the page is there", wait_for(lambda: rect() and asked, 40)):
            return
        click(0.4)
        check(f"links: {browser}: the click shows the file, its folder's blank, the comma, the quotes and the accents whole",
              wait_for(lambda: desk.shown, 15) and desk.shown == want, f"{desk.shown} {desk.notes}")
        click(0.9)
        check(f"links: {browser}: a link that leads out shows a notice and no file",
              wait_for(lambda: desk.notes, 15) and desk.shown == want and "outside" in desk.notes[0], f"{desk.shown} {desk.notes}")
        check(f"links: {browser}: the page hears nothing", [a for a in asked if a not in ("/", "/favicon.ico")] == [], f"{asked}")
    finally:
        if os.environ.get("SHOTS"):
            from PIL import Image  # noqa: PLC0415
            for i, (w, h, px) in enumerate(shots[-12:]):
                Image.frombytes("RGB", (w, h), px).save(root / f"{browser}-{i}.png")
        os.killpg(proc.pid, signal.SIGTERM)
        try:
            proc.wait(10)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait(5)


# the keys that say yes to the browser's own question
ACCEPTS = {"Chromium": ["Tab", "Return"], "Firefox": ["Tab", "Tab", "Tab", "Return"]}


def main():
    launch_ledger.part(SUITE)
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
    rig = kit_rig.Rig(f"blik-{SUITE}", SCRATCH / "rig")
    rig.up(gui=True)
    kb = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        # IPC=PART[,PART] runs those parts alone, whichever suite they belong to
        parts = {"run": lambda: run(rig, kb), "turned": lambda: turned(rig), "menu": lambda: menu(rig, kb),
                 "outside": lambda: outside(rig, kb), "quitting": lambda: quitting(rig, kb),
                 "many": lambda: many(rig), "fresh": lambda: fresh(rig),
                 "videos": lambda: videos(rig, kb), "hands": lambda: hands(rig, kb), "links": lambda: links(rig, kb)}
        window = ("many", "fresh", "videos", "hands")
        own = [p for p in parts if (p in window) == (SUITE == "window")]
        for name in os.environ["IPC"].split(",") if os.environ.get("IPC") else own:
            t0 = time.monotonic()
            parts[name]()
            print(f"NOTE  part {name}: {time.monotonic() - t0:.1f} s")
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, the rig still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        rig.down(quiet=True)
    failed = [n for n, ok in RESULTS if not ok]
    launch_ledger.report(SUITE)
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
