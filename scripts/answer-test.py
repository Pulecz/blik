#!/usr/bin/env python
"""T-601 (D-499) acceptance test: no key is silent. Headless, in bench_kit's private sway.

Every command of blik's table (`crates/blik-core/src/input/command.rs`) goes to a blik by its name, over its socket, in
each place a key can be pressed: the viewer, the end of its list, an empty folder, a video, the tiles, the collage, compare, the
grid, the grid with the tree. `--verbose` says for each how it answered: `blik: answer NAME words | shown | unchanged |
silent`. `silent` is the fault: nothing changed and nothing was said. After a command that left its place or opened a box
comes a new blik, so that the others meet the place they are asked in. Then `[view] key_answers = false`: no plain
words, but still the warnings and what was done to a file.

BLIK=<a blik> picks the binary (default target/release/blik); PLACES=grid,video runs those only.
usage: python -I scripts/answer-test.py
"""

import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True  # importing suite_waits leaves no __pycache__ in scripts/
import suite_waits  # noqa: E402
from suite_waits import wait_for  # noqa: E402
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SCRATCH = ROOT / "bench" / "scratch" / "answer"
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
TABLE = (ROOT / "crates/blik-core/src/input/command.rs").read_text()
NAMES = re.findall(r'^    \w+(?:\([^"]*\))?\s+"(\w+)"\s+"[^"]+"\s+"[^"]+";', TABLE, re.M)
# these end the program
NEVER = {"quit"}
# these can leave the place or open a box over it: a new blik after each that did
LEAVES = {"toggle_grid", "compare", "collage", "collage_open", "tiles", "tile_close", "tiles_close_all", "crop", "convert",
          "shrink_prompt", "video_tools", "palette", "filter_bar", "help", "recent", "open_file", "open_folder", "leave_book",
          "open_with", "toggle_tree", "stats_report", "trash", "delete_permanent", "rename_marked", "datefolders_marked",
          "tree_new_folder", "tree_open", "tree_open_recursive", "optimize_marked", "strip_marked", "orient_marked",
          "recompress_marked", "toggle_fullscreen", "fullscreen_off", "reload", "undo", "redo", "menu_bar"}
RESULTS = []
LOCK = threading.Lock()


def check(name, ok, detail=""):
    with LOCK:
        RESULTS.append((name, bool(ok)))
        print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + detail) if detail and not ok else ''}", flush=True)
    return ok


class Blik:
    """A blik with a socket and its own pictures; stopped by its recorded pid."""

    def __init__(self, rig, name, config, enter, video):
        home = SCRATCH / name
        shutil.copytree(SCRATCH / "pics", home / "pics")
        files = [str(home / "pics")]
        if video:
            files = [str(p) for p in sorted((home / "pics").glob("*.mp4"))]
        if video is None:
            (home / "none").mkdir()
            files = [str(home / "none")]
        conf = home / "config.toml"
        conf.write_text('[ui]\nchrome = "minimal"\n' + config)
        self.sock = Path(tempfile.mkdtemp(prefix="blik-", dir=os.environ.get("XDG_RUNTIME_DIR"))) / name
        self.out = []
        self.proc = subprocess.Popen([str(BLIK), "--verbose", "--config", str(conf), f"--input-ipc-server={self.sock}",
                                      *files], env=rig.env_for(f"answer-{name}", fresh=True), cwd=home, text=True,
                                     stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        threading.Thread(target=self._pump, daemon=True).start()
        self.s = wait_for(self._connect, 15)
        wait_for(lambda: any(x.startswith(("blik: showing", "blik: t_first_frame")) for x in self.out), 15)
        for name in enter:
            self.send(name)

    def _pump(self):
        for line in self.proc.stdout:
            self.out.append(line.rstrip("\n"))

    def _connect(self):
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            s.connect(str(self.sock))
            return s
        except OSError:
            s.close()
            return None

    def send(self, name):
        """(how it answered, the lines since)"""
        n0 = len(self.out)
        self.s.sendall(json.dumps({"command": ["blik", name]}).encode() + b"\n")
        want = f"blik: answer {name} "
        line = wait_for(lambda: next((x for x in self.out[n0:] if x.startswith(want)), None), 10)
        if not line:
            raise RuntimeError(f"no answer to {name} in 10 s; blik's last lines: {self.out[-6:]}")
        words = [x.split(": ", 2)[2] for x in self.out[n0:] if x.startswith("blik: status line")]
        with LOCK, (SCRATCH / "said.txt").open("a") as f:  # what each one said where, to read when words change
            f.write(f"{self.sock.name}: {name}: {line.removeprefix(want)} {words}\n")
        return line.removeprefix(want)

    def stop(self):
        if self.s:
            self.s.close()
        self.proc.terminate()
        try:
            self.proc.wait(3)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait(3)
        shutil.rmtree(self.sock.parent)


PLACES = {
    "viewer": ([], False),
    "empty": ([], None),
    "last": (["last"], False),
    "video": ([], True),
    "tiles": (["tiles"], True),
    "collage": (["collage"], False),
    "compare": (["compare"], False),
    "grid": (["toggle_grid"], False),
    "tree": (["toggle_tree"], False),
}


def run_place(rig, place, names, tag="", config=""):
    """{name: the answers of two presses} in one blik."""
    enter, video = PLACES[place]
    b = Blik(rig, f"{place}{tag}", config, enter, video)
    try:
        return {n: [b.send(n), b.send(n)] for n in names} | {"": b.out}
    finally:
        b.stop()


def run_leaves(rig, place, names, tag):
    """The same for the commands that can leave the place: a new blik after each that changed the screen."""
    enter, video = PLACES[place]
    got, b, k = {}, None, 0
    try:
        for n in names:
            if b is None:
                k += 1
                b = Blik(rig, f"{place}-{tag}{k}", "", enter, video)
            got[n] = [b.send(n), b.send(n)]
            if "shown" in got[n]:
                b.stop()
                b = None
    finally:
        if b:
            b.stop()
    return got


def make_pictures():
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    d = SCRATCH / "pics"
    d.mkdir(parents=True)
    (d / "sub").mkdir()
    for i, (size, rgb) in enumerate((((900, 600), (180, 60, 60)), ((600, 900), (60, 160, 80)), ((640, 640), (70, 90, 190)))):
        Image.new("RGB", size, rgb).save(d / f"{i + 1}.jpg")
        Image.new("RGB", size, rgb).save(d / "sub" / f"s{i + 1}.png")
    for i in (1, 2):
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
                        f"testsrc2=size=320x180:rate=10:duration={50 + i}", "-pix_fmt", "yuv420p",
                        str(d / f"clip{i}.mp4")], check=True, stdin=subprocess.DEVNULL)


def run(rig, pool, places, stay):
    jobs = {(p, ""): pool.submit(run_place, rig, p, stay) for p in places}
    leaves = sorted(LEAVES)
    jobs |= {(p, k): pool.submit(run_leaves, rig, p, leaves[k::3], "abc"[k]) for p in places for k in range(3)}
    for p in places:
        got = {}
        for k in ("", 0, 1, 2):
            got |= jobs[(p, k)].result()
        got.pop("")
        bad = [f"{n}: {' then '.join(a)}" for n, a in sorted(got.items())
               if "silent" in a]
        check(f"{p}: all {len(got)} commands answer", not bad, "\n      ".join(["", *bad]))
    off = "[view]\nkey_answers = false\n"
    quiet = pool.submit(run_place, rig, "viewer", ["next", "last", "last", "slideshow_faster", "copy_path"], "-off", off)
    a = quiet.result()
    said = [x for x in a[""] if x.startswith("blik: status line")]
    check("key_answers = false: a plain key says nothing", a["last"][1] == "unchanged" and
          not any("already" in x or "slideshow" in x for x in said), str(said))
    check("key_answers = false: what a copy did is still said", a["copy_path"][0] == "words", str(a["copy_path"]))


def main():
    if os.environ.get("SELFTEST"):
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: run `just bench-build` first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    if SCRATCH.exists():
        shutil.rmtree(SCRATCH)
    make_pictures()
    check("the table's commands are read", len(NAMES) > 200 and LEAVES <= set(NAMES), str(sorted(LEAVES - set(NAMES))))
    places = os.environ.get("PLACES", ",".join(PLACES)).split(",")
    stay = [n for n in NAMES if n not in LEAVES | NEVER]
    rig = kit_rig.Rig("blik-answer", SCRATCH / "rig")
    rig.up(gui=True)
    try:
        with ThreadPoolExecutor(max(4, min(12, (os.cpu_count() or 8) // 2))) as pool:
            try:
                run(rig, pool, places, stay)
            finally:
                pool.shutdown(cancel_futures=True)
    finally:
        rig.down(quiet=True)
    failed = [n for n, ok in RESULTS if not ok]
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
