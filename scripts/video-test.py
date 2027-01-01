#!/usr/bin/env python
"""T-116 acceptance test: videos inside blik through libmpv (D-179, D-180), headless.

Runs blik in bench_kit's private headless sway with its private PipeWire (never the owner's screen or
sound), on the glow renderer, with scratch config folders. The list mixes CC0 pictures (public-camera)
and spike S22's generated clips (testsrc2 + a tone, `sh spikes/libmpv_embed/make-clips.sh`). Keys go
through the kit's virtual keyboard and the right click through its virtual pointer, each after a focus
guard; what each did is read back over blik's own mpv JSON socket, which passes a video's properties to
libmpv. A second part plays the 4K60 clips in blik and in mpv (`--vo=gpu`, the renderer libmpv uses) for
dropped frames and CPU; a third starts with `[plugins] video = false`.

BLIK=<a blik> picks the binary (default target/release/blik). RIGS=N runs the parts on N headless rigs
at once (T-236; default one rig per 8 CPU threads: 4 on desktop, 2 on testpc, D-294), RIGS=1 on one. usage: python -I scripts/video-test.py
"""

import hashlib
import json
import math
import os
import re
import select
import shutil
import signal
import statistics
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SCRATCH = ROOT / "bench" / "scratch" / "video"
CLIPS = ROOT / "bench" / "scratch" / "s22" / "clips"
# T-397: the clips the parts generate (lit_clip, sound_clip), made once per box and kept by their ffmpeg
# arguments; the parts link them into their own folders (`just clean-scratch yes` empties it)
CLIP_CACHE = ROOT / "bench" / "scratch" / "video-clips"
# D-298: bench/images is the NAS through a symlink; the parts read local copies, staged by bench_sets.stage
# (a hard link from the NAS into the scratch cannot exist). public-camera is staged once a run, in main().
STAGE = SCRATCH / "sets"
PICS = STAGE / "public-camera"
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
RESULTS = []
PLAY_S = 12.0
TICK = os.sysconf("SC_CLK_TCK")
sys.path.insert(0, str(ROOT / "bench"))
import mpv_ipc  # noqa: E402
from mpv_ipc import Ipc, cpu_ticks, one_shot  # noqa: E402
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True  # importing suite_waits leaves no __pycache__ in scripts/
import launch_ledger  # noqa: E402 - T-241's inventory
import suite_waits  # noqa: E402
from suite_waits import FRAME, frames_after, hold, key_done, key_taken, never, wait_for  # noqa: E402,F401
import bench_sets  # noqa: E402


# H-127 (D-295): a speed bar per box, in scripts/speed-bars.txt (box, check, ms), as the suites' budgets are per
# box; BARS=name=ms[,name=ms] sets one for a run (the watched failure). D-186's 150 ms for the grid stays the
# design bar: a box whose row is looser prints a NOTE when its median misses it.
HOST = os.uname().nodename
GRID_DESIGN_MS = 150


def speed_bar(name, host=HOST):
    """This box's bar for `name` in ms (BARS first, then scripts/speed-bars.txt); None with no row."""
    for kv in filter(None, os.environ.get("BARS", "").split(",")):
        k, _, v = kv.partition("=")
        if k == name:
            return float(v)
    for line in (ROOT / "scripts" / "speed-bars.txt").read_text().splitlines():
        f = line.split()
        if len(f) == 3 and f[0] == host and f[1] == name:
            return float(f[2])
    return None


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    launch_ledger.check()
    print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + str(detail)) if detail != '' else ''}", flush=True)
    return ok


# the current part's processes, so a part that raises names how each of them ended (0.6.141's mute part on
# testpc: a bare "BrokenPipeError", nothing to tell a blik that quit from a socket it closed)
PART_PROCS = []


class Proc(mpv_ipc.Proc):
    def __init__(self, argv, env, cwd=SCRATCH):
        super().__init__(argv, env, cwd=cwd)
        launch_ledger.started(self.proc.pid, Path(argv[0]).name)
        PART_PROCS.append(self)


def part_procs_said():
    """Each of the current part's processes: its exit code (None while it runs) and its last 12 lines."""
    for p in PART_PROCS:
        print(f"NOTE  {Path(p.proc.args[0]).name} pid {p.proc.pid}: exit {p.proc.poll()}, its last lines:", flush=True)
        for line in p.out[-12:]:
            print(f"NOTE    {line[:200]}", flush=True)


# D-290: a check waits on the event it reads, never a fixed sleep standing in for it; the waits are
# scripts/suite_waits.py's (T-237), shared with the other suites: key_taken (the window frame that took a
# key), key_done, frames_after, and the grabs below; `hold` is the one plain sleep, for a duration the
# check itself measures, its reason a required argument (the guard at the start and in SELFTEST).


def pixels_until(drv, box, ok, timeout):
    """Grab `box` until `ok(grab)` holds or `timeout` s pass; the last grab either way."""
    return suite_waits.grab_until(lambda: pixels(drv, *box), ok, timeout)



def tile_layout(b):
    """The layout named in the last `blik: tiles N LAYOUT focus K...` line (None before one)."""
    lines = [x for x in b.lines("blik: tiles ") if " focus " in x]
    return lines[-1].split()[3] if lines else None


def last_index(b, prefix):
    """The index in b.out of the last line starting with `prefix` (0 if none)."""
    return max((i for i, x in enumerate(b.out) if x.startswith(prefix)), default=0)


def settled(drv, region, timeout, step=0.1, near=60):
    """The first grab of `region` that matches the one before it (moved <= near) within `timeout` s."""
    return suite_waits.settled(lambda: pixels(drv, *region), lambda a, b: moved(a, b) <= near, timeout, step)


def window_rect(drv, pid):
    """The window of `pid` in the rig's sway: x, y, width, height."""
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


def resized(drv, b, w, h, more=""):
    """The window of `b` floats at w x h: asked again until it has that size and still has it two frames later. sway takes a
    late picture in the old size as the window's new size (journals 0497, 0520), so one request can come to nothing."""
    cmd = ["swaymsg", f"[pid={b.proc.pid}] floating enable, resize set {w} {h}{more}"]

    def there():
        return window_rect(drv, b.proc.pid)[2:] == (w, h)

    def asked():
        # sway refuses while blik has no window yet: its lines about the tiles can come before it
        if subprocess.run(cmd, env=drv, capture_output=True).returncode or not wait_for(there, 0.3):
            return False
        frames_after(b, len(b.out), 2, 0.4)
        return there()
    ok = wait_for(asked, 6)
    if not ok:
        print(f"NOTE  the window is {window_rect(drv, b.proc.pid)}, not {w} x {h}")
    return bool(ok)


def bar_current(drv, ptr, w):
    """T-391 (D-371): a tiles window's bottom bar as it is now, before a test reads a button's place from its
    `tiles bar NAME at` lines: the window at its workspace's size (sway sizes a new window after its first
    frames), then the pointer moved into the bar's strip, so a bar hidden by `tiles_bar_hide_secs` shows and
    logs its buttons at the window's present size. A bar hidden while sway sized the window keeps the first
    size's lines (0.6.128's testpc runs: a click there missed the bar, nothing was asked or closed)."""
    def sized():
        ws = next(x for x in json.loads(subprocess.run(["swaymsg", "-t", "get_workspaces"], env=drv,
                                                       capture_output=True, text=True, check=True).stdout)
                  if x["focused"])["rect"]
        _, _, cw, ch = window_rect(drv, w.proc.pid)
        return cw >= ws["width"] - 50 and ch >= ws["height"] - 50
    wait_for(sized, 5)
    x0, y0, cw, ch = window_rect(drv, w.proc.pid)
    if not has_focus(drv, w):
        raise RuntimeError("bar_current: blik is not focused - the pointer not moved")
    for dx in (0, 1):  # a second motion: egui sees the pointer in the strip
        ptr.move_to(x0 + cw // 2 + dx, y0 + ch - 12)
        frames_after(w, len(w.out), 1, 1.0)
    frames_after(w, len(w.out), 2, 1.0)  # the bar shown and its lines printed at this size


def mapped_rect(drv, pid, timeout):
    """`window_rect` once sway has mapped the window (polled), None after `timeout` s."""
    got = []

    def ok():
        try:
            got.append(window_rect(drv, pid))
            return True
        except RuntimeError:
            return False

    return got[0] if wait_for(ok, timeout) else None


def pixels(drv, x, y, w, h):
    """RGB bytes of a screen region (grim's PPM, header dropped)."""
    out = subprocess.run(["grim", "-t", "ppm", "-g", f"{x},{y} {w}x{h}", "-"], env=drv, capture_output=True,
                         check=True).stdout
    return out.split(b"\n", 3)[3]


def differ(a, b):
    """Mean absolute difference of two equal regions, every 5th byte."""
    n = min(len(a), len(b))
    return sum(abs(a[i] - b[i]) for i in range(0, n, 5)) / max(1, len(range(0, n, 5)))


def moved(a, b):
    """How many bytes of two equal regions differ by more than 40 (a moving detail in a small cell,
    which a mean over the whole region misses)."""
    return sum(1 for x, y in zip(a, b) if abs(x - y) > 40)


def window_fullscreen(drv, pid):
    """Sway's fullscreen mode of the window of `pid` (0 none, 1 its output); None without a window."""
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    nodes = [tree]
    while nodes:
        n = nodes.pop()
        if n.get("pid") == pid:
            return n.get("fullscreen_mode")
        nodes += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def rig_windows(drv):
    """Every window in the rig's sway: (pid, app_id, width x height), to name a neighbour that re-tiled one."""
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    out, stack = [], [tree]
    while stack:
        n = stack.pop()
        if n.get("pid") is not None:
            r = n["rect"]
            out.append((n["pid"], n.get("app_id"), f"{r['width']}x{r['height']}"))
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return sorted(out)


def focused_pid(drv):
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("focused"):
            return n.get("pid")
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def mpv_at_least(version, want):
    """`mpv-version` ("mpv v0.42.0" or "mpv 0.42.0-...") as a tuple, compared with want; False when unreadable."""
    m = re.search(r"(\d+)\.(\d+)", version or "")
    return bool(m) and (int(m.group(1)), int(m.group(2))) >= want


def has_focus(drv, b):
    """Whether blik's window `b` has sway's focus, waiting up to 5 s for it: sway may focus a new window
    after blik has logged its first picture or video (the installed run of 2026-11-05 sent no alt+x)."""
    return wait_for(lambda: focused_pid(drv) == b.proc.pid, 5)


def config(name, extra="", renderer="glow"):
    # T-393 (D-376): a tiles window's bar shows at the open and hides 3 s later by default, and each show
    # and hide reshapes the tiles; a part that does not test that gets the bar's strip of its own (0), so its
    # tiles keep one shape (the pre-0.6.128 layout); tilebar names the setting where it tests the hide
    if "tiles_bar_hide_secs" not in extra:
        if "[video]\n" in extra:
            extra = extra.replace("[video]\n", "[video]\ntiles_bar_hide_secs = 0\n", 1)
        else:
            extra += "\n[video]\ntiles_bar_hide_secs = 0\n"
    c = SCRATCH / f"{name}.toml"
    c.write_text(f'[ui]\nchrome = "minimal"\n\n[perf]\nrenderer = "{renderer}"\n\n'
                 f'[targets]\n1 = "{SCRATCH / "target1"}"\n' + extra)
    return c


# T-504 (D-419): mpv's own controls and scripts, for the parts that test them
UOSC_UI = '\n[video]\nsingle_ui = "uosc"\n'


def make_mix():
    """a-photo.jpg, b-clip.mkv (1080p60 H.264), c-photo.jpg: copies, so a move never touches the sources."""
    mix = SCRATCH / "mix"
    shutil.rmtree(mix, ignore_errors=True)
    shutil.rmtree(SCRATCH / "target1", ignore_errors=True)
    mix.mkdir(parents=True)
    (SCRATCH / "target1").mkdir()
    shutil.copy(PICS / "cc0-camera-01.jpg", mix / "a-photo.jpg")
    shutil.copy(CLIPS / "h264-1080p60.mkv", mix / "b-clip.mkv")
    shutil.copy(PICS / "cc0-camera-02.jpg", mix / "c-photo.jpg")
    return mix


def keys_part(rig, kb, ptr):
    drv = rig.driver_env()
    mix = make_mix()
    sock = SCRATCH / "blik.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("keys", UOSC_UI + "at_end = \"stay\"\n")), f"--input-ipc-server={sock}",
              str(mix / "a-photo.jpg")], rig.env_for("blik-video", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        check("the list holds the video between the pictures (playlist-count 3)",
              wait_for(lambda: ipc.get("playlist-count") == 3, 5), ipc.get("playlist-count"))
        wait_for(lambda: b.lines("blik: showing "), 10)

        def tap(k, settle=0.4):
            if not has_focus(drv, b):
                raise RuntimeError(f"blik is not focused - {k} not sent")
            n0 = len(b.out)
            kb.tap(k)
            key_taken(b, n0, settle * 3)

        tap("Right")
        loaded = wait_for(lambda: b.lines("blik: video load "), 8)
        check("Right on the picture before it opens the video", loaded, b.out[-3:])
        playing = wait_for(lambda: (ipc.get("time-pos") or 0) > 0.5, 10)
        check("the video plays (time-pos over IPC moves)", playing, ipc.get("time-pos"))
        # the status line draws over a video (T-124): the first video's hint, then it fades (5 s)
        ipc.cmd("set_property", "pause", True)
        wait_for(lambda: ipc.get("pause") is True, 1.2)
        wx, wy, ww, wh = window_rect(drv, b.proc.pid)
        status_box = (wx + 4, wy + wh - 44, min(900, ww - 8), 40)
        with_hint = pixels(drv, *status_box)
        faded = wait_for(lambda: b.lines("blik: status faded"), 8)
        hint = differ(with_hint, pixels_until(drv, status_box, lambda g: differ(with_hint, g) > 1.0, 1.2))
        check("the first video's hint draws over the video, then fades", faded and hint > 1.0,
              f"hint against faded {hint:.1f}")
        ipc.cmd("set_property", "pause", False)
        hw = ipc.get("hwdec-current")
        check("hardware decoding (hwdec-current)", hw not in (None, "no"), hw)
        check("it plays with sound (mute no, an audio track)", ipc.get("mute") is False
              and ipc.get("current-ao") not in (None, ""), (ipc.get("mute"), ipc.get("current-ao")))
        tap("space")
        check("space pauses (mpv's key)", wait_for(lambda: ipc.get("pause") is True, 1.2), ipc.get("pause"))
        tap("space")
        check("space resumes", wait_for(lambda: ipc.get("pause") is False, 1.2), ipc.get("pause"))
        ipc.cmd("set_property", "pause", True)
        check("IPC set_property pause reaches the video", wait_for(lambda: ipc.get("pause") is True, 1.2),
              ipc.get("pause"))
        ipc.cmd("seek", 10, "absolute+exact")
        wait_for(lambda: abs((ipc.get("time-pos") or 0) - 10) < 0.2, 1.2)
        # The controller observes time-pos (its watch progress): property-change events follow the
        # video
        ipc.cmd("set_property", "pause", False)
        ipc.cmd("observe_property", 7, "time-pos")
        v0 = len(b.lines("blik: vframe "))
        hold(1.0, "measured: the vframe lines and time-pos events of 1 s of playback")
        vlines = b.lines("blik: vframe ")[v0:]
        # T-184: --verbose prints one line per video frame drawn, with the unix ms and the render's own ms
        vok = [ln for ln in vlines if re.fullmatch(r"blik: vframe unix_ms=\d+ render_ms=\d+\.\d\d", ln)]
        check("--verbose: a vframe line per video frame drawn (>= 10 a second, unix_ms + render_ms) (T-184)",
              len(vlines) >= 10 and len(vok) == len(vlines), f"{len(vok)} of {len(vlines)}: {vlines[:1]}")
        with ipc.lock:
            seen = [e.get("data") for e in ipc.events if e.get("id") == 7]
        nums = [x for x in seen if isinstance(x, (int, float))]
        check("observe_property time-pos: events follow the video (>= 10 a second, rising)",
              len(nums) >= 10 and nums[-1] > nums[0], f"{len(nums)} events, {nums[:1]} .. {nums[-1:]}")
        ipc.cmd("unobserve_property", 7)
        ipc.cmd("set_property", "pause", True)
        ipc.cmd("seek", 10, "absolute+exact")
        check("IPC seek reaches the video", wait_for(lambda: abs((ipc.get("time-pos") or 0) - 10) < 0.2, 1.2),
              ipc.get("time-pos"))
        # T-188: a short seek while paused starts and ends between two of blik's polls; mpv sends
        # seeking true then false, and so must blik (video-bench's seek rows wait on the false)
        # (B-51: keyframe seeks in a playing video, some over before blik's next frame)
        ipc.cmd("set_property", "pause", False)
        # T-192 (D-243): from here through the key seeks, nothing on blik's window thread (libmpv's
        # render thread) waits on libmpv's core; only the socket's own requests may (a written limit)
        w0 = len(b.lines("blik: mpv wait "))
        ipc.cmd("observe_property", 8, "seeking")

        def seeking_since(n0):
            with ipc.lock:
                return [e.get("data") for e in ipc.events[n0:] if e.get("id") == 8]

        def true_false(seen):
            return sum(1 for x, y in zip(seen, seen[1:]) if x is True and y is False)

        wait_for(lambda: seeking_since(0), 0.9)  # the observe's first event, before the count starts
        with ipc.lock:
            n0 = len(ipc.events)
        for i in range(10):
            ipc.cmd("seek", 2 + (i % 2), "absolute")
            wait_for(lambda: true_false(seeking_since(n0)) > i, 1.2)
        seen = seeking_since(n0)
        pairs = true_false(seen)
        check("observe_property seeking: each of 10 keyframe seeks sends true, then false (T-188)", pairs == 10,
              f"{pairs} pairs: {seen}")
        ipc.cmd("unobserve_property", 8)
        ipc.cmd("set_property", "pause", True)
        ipc.cmd("seek", 10, "absolute+exact")
        wait_for(lambda: abs((ipc.get("time-pos") or 0) - 10) < 0.2, 1.2)

        def near(want):
            pos = ipc.get("time-pos")
            return pos is not None and abs(pos - want) < 2.1

        for key, want in (("Right", 15), ("Left", 10), ("Up", 28), ("Down", 0)):
            tap(key)
            check(f"{key} seeks (mpv's binding)", wait_for(lambda: near(want), 3.0), ipc.get("time-pos"))
        waits = [ln for ln in b.lines("blik: mpv wait ")[w0:]
                 if not ln.startswith(("blik: mpv wait get_json ", "blik: mpv wait set "))]
        check("no wait on libmpv's core in the frame loop or a key during 14 seeks (T-192)", not waits,
              waits[:3])
        ipc.cmd("seek", 10, "absolute+exact")
        wait_for(lambda: abs((ipc.get("time-pos") or 0) - 10) < 0.05, 0.9)
        f0 = wait_for(lambda: ipc.get("estimated-frame-number"), 0.9)
        tap("period")
        f1 = wait_for(lambda: ipc.get("estimated-frame-number") == f0 + 1, 1.2) and f0 + 1
        check(". steps one frame", f0 is not None and f1 == f0 + 1, (f0, ipc.get("estimated-frame-number")))
        tap("comma")
        check(", steps one back", wait_for(lambda: ipc.get("estimated-frame-number") == f0, 1.2),
              ipc.get("estimated-frame-number"))
        tap("m")
        check("m mutes (mpv's key on a video)", wait_for(lambda: ipc.get("mute") is True, 1.2), ipc.get("mute"))
        tap("m")
        check("m unmutes", wait_for(lambda: ipc.get("mute") is False, 1.2), ipc.get("mute"))
        v0 = ipc.get("volume")
        tap("9")
        check("9 lowers the volume by 2", wait_for(lambda: ipc.get("volume") == v0 - 2, 1.2), (v0, ipc.get("volume")))
        tap("0")
        check("0 raises it back", wait_for(lambda: ipc.get("volume") == v0, 1.2), ipc.get("volume"))
        tap("l")
        check("l sets A of the A-B loop", wait_for(lambda: ipc.get("ab-loop-a") not in (None, "no"), 1.2),
              ipc.get("ab-loop-a"))
        tap("l")
        tap("l")  # A, B, then cleared
        tap("1")
        check("1 unarmed is mpv's (contrast -1), nothing moves",
              wait_for(lambda: ipc.get("contrast") == -1, 1.2) and (mix / "b-clip.mkv").exists(), ipc.get("contrast"))
        tap("2")
        n = len(b.lines("blik: marked "))
        ipc.cmd("set_property", "pause", True)
        wait_for(lambda: ipc.get("pause") is True, 1.2)
        wx, wy, ww, wh = window_rect(drv, b.proc.pid)
        status_box = (wx + 4, wy + wh - 44, min(900, ww - 8), 40)
        before = pixels(drv, *status_box)
        tap("ctrl+m")
        check("Ctrl+M marks the video", wait_for(lambda: len(b.lines("blik: marked ")) > n, 3), b.out[-2:])
        line = differ(before, pixels_until(drv, status_box, lambda g: differ(before, g) > 1.0, 0.9))
        check("its \"1 selected\" line draws over the video", line > 1.0, f"{line:.1f}")
        ipc.cmd("set_property", "pause", False)
        tap("ctrl+m")
        # the right click goes to mpv as MBTN_RIGHT (D-337, normal mode follows mpv): mpv 0.42 opens its context
        # menu there, 0.41 paused; the core's own mpv-version says which
        ipc.cmd("set_property", "pause", False)
        x, y = ptr.size[0] // 2, ptr.size[1] // 2
        if not has_focus(drv, b):
            raise RuntimeError("blik is not focused - right click not sent")
        ptr.move_to(x, y)
        ptr.click("right")
        if mpv_at_least(ipc.get("mpv-version"), (0, 42)):
            menu = "user-data/mpv/context-menu/open"
            opened = wait_for(lambda: ipc.get(menu) is True, 1.2)
            check("right click opens mpv's context menu (mpv 0.42's binding, D-337), the video plays on",
                  opened and ipc.get("pause") is False, (ipc.get(menu), ipc.get("pause"), ipc.get("mpv-version")))
            ipc.cmd("keypress", "ESC")
            check("Esc to the core closes mpv's menu", wait_for(lambda: ipc.get(menu) is False, 1.2), ipc.get(menu))
        else:
            check("right click pauses (mpv 0.41's binding)", wait_for(lambda: ipc.get("pause") is True, 1.2),
                  ipc.get("pause"))
            ptr.click("right")
            check("right click resumes", wait_for(lambda: ipc.get("pause") is False, 1.2), ipc.get("pause"))
        # the wheel: mpv 0.41's WHEEL_UP / WHEEL_DOWN add volume 2 / -2
        ipc.cmd("set_property", "volume", 50)
        wait_for(lambda: ipc.get("volume") == 50, 0.9)
        ptr.scroll(-1)
        check("wheel up raises the volume by 2 (mpv's binding)", wait_for(lambda: ipc.get("volume") == 52, 1.5),
              ipc.get("volume"))
        ptr.scroll(1)
        check("wheel down lowers it back", wait_for(lambda: ipc.get("volume") == 50, 1.5), ipc.get("volume"))
        ipc.cmd("set_property", "volume", 100)
        # Enter: blik's grid, the video stops; Enter again plays it again
        loads = len(b.lines("blik: video load "))
        tap("Return", settle=0.8)
        tap("Return", settle=0.8)
        again = wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        check("Enter to the grid and back plays the video again", again, b.out[-3:])
        wait_for(lambda: ipc.get("time-pos") is not None, 8)
        # The controller's osd-overlay panel (its rating line) shows over a video as over a picture;
        # the panel is small in the region: 2.8 with it, 0.0 without (0.6.43 before the fix drew
        # none)
        ipc.cmd("set_property", "pause", True)
        wait_for(lambda: ipc.get("pause") is True, 1.2)
        wx, wy, _, _ = window_rect(drv, b.proc.pid)
        panel = (wx + 10, wy + 10, 360, 70)
        before = pixels(drv, *panel)
        ipc.cmd("osd-overlay", 42, "ass-events", "{\\b1}Title{\\b0}\\N3 stars")
        shown = differ(before, pixels_until(drv, panel, lambda g: differ(before, g) > 1.0, 1.5))
        ipc.cmd("osd-overlay", 42, "none", "")
        gone = differ(before, pixels_until(drv, panel, lambda g: differ(before, g) < 0.5, 1.5))
        check("osd-overlay (the controller's panel) draws over the video and goes", shown > 1.0 and gone < 0.5,
              f"with {shown:.1f}, after none {gone:.1f}")
        ipc.cmd("set_property", "pause", False)
        # this part runs with at_end = "stay" (mpv's Up seeks past the end); the end there holds the
        # last frame and Right goes on (end_part checks the default, "next")
        ipc.cmd("seek", 100, "absolute")
        at_end = wait_for(lambda: ipc.get("eof-reached") is True, 8)
        hold(1.0, "measured: 1 s at the end in which blik must not move on")
        check("at_end = stay: the video holds its last frame", at_end and not b.lines("blik: video end, next"),
              ipc.get("eof-reached"))
        shown = len(b.lines("blik: showing "))
        tap("Right")
        nxt = wait_for(lambda: [x for x in b.lines("blik: showing ")[shown:] if "c-photo" in x], 8)
        check("at_end = stay: Right at the end goes to the next picture", nxt, b.out[-3:])
        # on a picture Left is blik's previous; on the video `<` (blik's, reserved) leaves it
        loads = len(b.lines("blik: video load "))
        tap("Left")
        back = wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        check("Left on the picture after it goes back into the video", back, b.out[-3:])
        wait_for(lambda: ipc.get("time-pos") is not None, 8)
        shown = len(b.lines("blik: showing "))
        tap("shift+comma")
        prev = wait_for(lambda: [x for x in b.lines("blik: showing ")[shown:] if "a-photo" in x], 8)
        check("< on the video goes to the picture before it", prev, b.out[-3:])
        loads = len(b.lines("blik: video load "))
        tap("Right")
        back = wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        check("Right on that picture opens the video again", back, b.out[-3:])
        wait_for(lambda: ipc.get("time-pos") is not None, 8)
        shown = len(b.lines("blik: showing "))
        tap("shift+period")
        nxt = wait_for(lambda: [x for x in b.lines("blik: showing ")[shown:] if "c-photo" in x], 8)
        check("> on the video goes to the picture after it", nxt, b.out[-3:])
        loads = len(b.lines("blik: video load "))
        tap("Left")
        wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        wait_for(lambda: ipc.get("time-pos") is not None, 8)
        # armed, 1 moves the video into target 1; u undoes it
        tap("c")
        tap("1", settle=1.0)
        moved = wait_for(lambda: (SCRATCH / "target1" / "b-clip.mkv").exists(), 5)
        check("armed, 1 moves the video into target 1", moved and not (mix / "b-clip.mkv").exists())
        tap("u", settle=1.0)
        check("u brings it back", wait_for(lambda: (mix / "b-clip.mkv").exists(), 5))
        tap("q")
        try:
            b.proc.wait(8)
            check("q quits blik", True)
        except subprocess.TimeoutExpired:
            check("q quits blik", False, "still running")
    finally:
        if ipc:
            ipc.close()
        b.stop()
    errs = [x for x in b.out if "panicked" in x or "video render:" in x]
    check("no panic and no render error", not errs, errs[-3:])


def play(argv, env, sock, clip):
    """Play `clip` PLAY_S seconds; dropped + delayed frames and the CPU of the process."""
    p = Proc(argv, env)
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or 0) > 1.0, 15)
        d0 = (ipc.get("frame-drop-count") or 0) + (ipc.get("vo-delayed-frame-count") or 0)
        c0, t0 = cpu_ticks(p.proc.pid), time.monotonic()
        hold(PLAY_S, "measured: PLAY_S s of playback, its drops and CPU")
        c1, t1 = cpu_ticks(p.proc.pid), time.monotonic()
        d1 = (ipc.get("frame-drop-count") or 0) + (ipc.get("vo-delayed-frame-count") or 0)
        fps = ipc.get("container-fps") or 60
        hw = ipc.get("hwdec-current")
        ipc.close()
        return {"drops": d1 - d0, "frames": round(fps * PLAY_S), "cpu": (c1 - c0) / TICK / (t1 - t0) * 100,
                "hwdec": hw, "clip": clip.name}
    finally:
        p.stop()


def load_part(rig):
    """D-179's bars on the 4K60 clips: dropped frames at most 1 %; CPU within 1.5x mpv --vo=gpu's (on OpenGL,
    D-190) or at most 2 points of a core over it (D-187)."""
    for name in ("hevc-2160p60", "av1-2160p60", "h264-1080p60"):
        clip = CLIPS / f"{name}.mkv"
        sock = SCRATCH / "load.sock"
        sock.unlink(missing_ok=True)
        conf = config("load")
        # three alternating pairs, medians compared: one 12 s run of each swung 1.2x-1.6x on mpv's own
        # 3-4 % of a core (journal 0172)
        blik, mpv = [], []
        for _ in range(3):
            sock.unlink(missing_ok=True)
            blik.append(play([str(BLIK), "--config", str(conf), f"--input-ipc-server={sock}", "--single",
                              str(clip)], rig.env_for(f"blik-video-{name}", fresh=True), sock, clip))
            sock.unlink(missing_ok=True)
            # --gpu-api=opengl: blik's own API (D-190); on Vulkan mpv decoded through `vulkan`, and a Vulkan layer
            # (lsfg-vk) hung it at 0.2 % of a core (journal 0174)
            mpv.append(play(["mpv", "--no-config", "--vo=gpu", "--gpu-api=opengl", "--hwdec=auto-safe",
                             f"--input-ipc-server={sock}",
                             "--keep-open=yes", "--osc=yes", "--terminal=no", str(clip)],
                            rig.env_for(f"mpv-video-{name}", fresh=True), sock, clip))
        bar = 0.01 if "2160" in name else 0.005
        frames, drops = sum(r["frames"] for r in blik), sum(r["drops"] for r in blik)
        check(f"{name}: dropped + delayed frames at most {bar:.1%} of {frames}", drops <= bar * frames,
              f"blik {drops}, mpv {sum(r['drops'] for r in mpv)}")
        b_cpu = sorted(r["cpu"] for r in blik)[1]
        m_cpu = sorted(r["cpu"] for r in mpv)[1]
        ratio = b_cpu / max(m_cpu, 0.1)
        # D-187: 1.5x, or at most 2 points of a core over mpv (blik's own frame is ~1.6 points; T-126 cuts it)
        check(f"{name}: CPU within 1.5x mpv --vo=gpu's or 2 points over it (medians of 3)",
              ratio <= 1.5 or b_cpu - m_cpu <= 2.0,
              f"blik {b_cpu:.1f} %, mpv {m_cpu:.1f} % of a core = {ratio:.2f}x, +{b_cpu - m_cpu:.1f} points, "
              f"hwdec {blik[0]['hwdec']}")


def quiet_part(rig):
    """D-195: blik prints no "Cannot load libcuda.so.1". mpv 0.41's CUDA interop writes it to stderr past
    `terminal=no` on a box without NVIDIA's driver; mpv itself is run too, to say whether this box would."""
    clip = CLIPS / "h264-1080p60.mkv"
    sock = SCRATCH / "quiet.sock"
    out = {}
    for who, argv in (("blik", [str(BLIK), "--config", str(config("quiet")), f"--input-ipc-server={sock}",
                                "--single", str(clip)]),
                      ("mpv", ["mpv", "--no-config", "--vo=gpu", "--gpu-api=opengl", "--hwdec=auto-safe",
                               "--terminal=no", f"--input-ipc-server={sock}", str(clip)])):
        sock.unlink(missing_ok=True)
        p = Proc(argv, rig.env_for(f"{who}-video-quiet", fresh=True))
        try:
            ipc = Ipc(sock)
            wait_for(lambda ipc=ipc: (ipc.get("time-pos") or 0) > 1.0, 15)
            ipc.close()
        finally:
            p.stop()
        out[who] =[x for x in p.out if "libcuda" in x]
    check("blik prints no libcuda line (D-195)", not out["blik"],
          f"blik {out['blik'][:1]}; mpv --terminal=no on this box: {out['mpv'][:1] or 'none'}")


def off_part(rig):
    """`[plugins] video = false`: the list holds the pictures only."""
    mix = make_mix()
    sock = SCRATCH / "off.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--config", str(config("off", "\n[plugins]\nvideo = false\n")),
              f"--input-ipc-server={sock}", str(mix / "a-photo.jpg")], rig.env_for("blik-video-off", fresh=True))
    try:
        ipc = Ipc(sock)
        check("video = false: the list holds the two pictures only",
              wait_for(lambda: ipc.get("playlist-count") == 2, 5), ipc.get("playlist-count"))
        ipc.close()
    finally:
        b.stop()


def profile_part(rig, kb):
    """`--mpv-config=DIR --mpv-profile=NAME` (the controller's flags): the folder's input.conf, the
    profile's options and the script the profile adds all reach the video (a made-up folder, not the
    owner's)."""
    mix = make_mix()
    mpv = SCRATCH / "mpv-dir"
    shutil.rmtree(mpv, ignore_errors=True)
    (mpv / "lua").mkdir(parents=True)
    (mpv / "lua" / "blik-test.lua").write_text('mp.set_property("user-data/blik-test", "loaded")\n')
    (mpv / "mpv.conf").write_text(f"[blik-test]\nvolume=37\nscripts-append={mpv / 'lua' / 'blik-test.lua'}\n")
    (mpv / "input.conf").write_text("k cycle pause\n")
    sock = SCRATCH / "prof.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("prof", UOSC_UI)), f"--input-ipc-server={sock}",
              f"--mpv-config={mpv}", "--mpv-profile=blik-test", str(mix / "b-clip.mkv")],
             rig.env_for("blik-video-prof", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or -1) > 0, 15)
        check("--mpv-profile: the profile's option (volume 37)", ipc.get("volume") == 37, ipc.get("volume"))
        check("--mpv-profile: the script it adds runs",
              wait_for(lambda: ipc.get("user-data/blik-test") == "loaded", 5), ipc.get("user-data/blik-test"))
        drv = rig.driver_env()
        if not has_focus(drv, b):
            raise RuntimeError("blik is not focused - k not sent")
        ipc.cmd("set_property", "pause", False)
        kb.tap("k")
        check("--mpv-config: the folder's input.conf (k pauses)", wait_for(lambda: ipc.get("pause") is True, 1.2),
              ipc.get("pause"))
    finally:
        if ipc:
            ipc.close()
        b.stop()


def riffle_part(rig, kb):
    """D-185: `>` / `<` held riffle pictures and videos alike; Left held a second at a video's
    start goes to the file before, a short Left there stays (mpv's seek)."""
    mix = make_mix()
    sock = SCRATCH / "riffle.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("riffle")), f"--input-ipc-server={sock}",
              str(mix / "a-photo.jpg")], rig.env_for("blik-video-riffle", fresh=True))
    ipc = None
    drv = rig.driver_env()

    def press(k, secs):
        """`k` held `secs` s, then released; back once a window frame took it."""
        if not has_focus(drv, b):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        n0 = len(b.out)
        kb.tap(k, hold=secs)
        key_taken(b, n0, 1.5)

    def showing(name, since):
        return [x for x in b.lines("blik: showing ")[since:] if name in x]

    try:
        ipc = Ipc(sock)
        wait_for(lambda: b.lines("blik: showing "), 10)
        shown, loads = len(b.lines("blik: showing ")), len(b.lines("blik: video load "))
        press("shift+period", 1.5)
        check("> held from a picture riffles through the video to the last picture",
              wait_for(lambda: showing("c-photo", shown), 5) and len(b.lines("blik: video load ")) > loads,
              b.out[-3:])
        shown, loads = len(b.lines("blik: showing ")), len(b.lines("blik: video load "))
        press("shift+comma", 1.5)
        check("< held riffles back through the video to the first picture",
              wait_for(lambda: showing("a-photo", shown), 5) and len(b.lines("blik: video load ")) > loads,
              b.out[-3:])
        loads = len(b.lines("blik: video load "))
        press("Right", 0.05)
        wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        wait_for(lambda: ipc.get("time-pos") is not None, 8)
        # paused at 0: "the start" holds through the presses (a playing clip leaves 0.5 s in a moment)
        ipc.cmd("set_property", "pause", True)
        ipc.cmd("seek", 0, "absolute+exact")
        wait_for(lambda: (at := ipc.get("time-pos")) is not None and at < 0.1, 5)
        shown = len(b.lines("blik: showing "))
        press("Left", 0.3)
        hold(0.5, "measured: 0.5 s after a short Left in which blik must stay on the video")
        check("a short Left at a video's start stays on the video",
              not showing("a-photo", shown) and not b.lines("blik: video start held, prev"), b.out[-2:])
        press("Left", 1.6)
        # the picture shown before prints no second "showing" line: the path over IPC tells
        check("Left held a second at a video's start goes to the picture before",
              wait_for(lambda: str(ipc.get("path") or "").endswith("a-photo.jpg"), 5)
              and b.lines("blik: video start held, prev"),
              b.out[-3:])
    finally:
        if ipc:
            ipc.close()
        b.stop()
        (SCRATCH / "riffle.out").write_text("\n".join(b.out) + "\n")


def loadlist_part(rig):
    """The controller's way in (T-063): blik started empty on a socket, the list by `loadlist` - a /blob-like
    picture path, a local video, a picture - and `playlist-pos` onto the video plays it; a one-shot socket
    client reads libmpv's answer (T-408); then a relative video from a start whose PWD is not its cwd (T-407)."""
    mix = make_mix()
    lst = SCRATCH / "ctl.list"
    lst.write_text("".join(f"{mix / n}\n" for n in ("a-photo.jpg", "b-clip.mkv", "c-photo.jpg")))
    sock = SCRATCH / "loadlist.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("loadlist")), f"--input-ipc-server={sock}"],
             rig.env_for("blik-video-loadlist", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        r = ipc.cmd("loadlist", str(lst), "replace")
        check("loadlist takes a list with a video (playlist-count 3)",
              r.get("error") == "success" and wait_for(lambda: ipc.get("playlist-count") == 3, 5), r)
        ipc.cmd("set_property", "playlist-pos", 1)
        check("playlist-pos onto the video plays it (time-pos moves)",
              wait_for(lambda: b.lines("blik: video load "), 8)
              and wait_for(lambda: (ipc.get("time-pos") or 0) > 0.5, 8), b.out[-3:])
        # T-408: libmpv's answer, to a client that closed its sending side (`echo ... | socat -`)
        got, closed = one_shot(sock, ['{"command":["get_property","duration"],"request_id":5}'])
        dur = [r.get("data") for r in got if r.get("request_id") == 5]
        check("a one-shot client (`echo ... | socat -`) gets libmpv's duration, then the close (T-408)",
              closed and len(dur) == 1 and isinstance(dur[0], (int, float)) and dur[0] > 0, (closed, got))
    finally:
        if ipc:
            ipc.close()
        b.stop()
    # T-418: the media library organizer's start (B-95's replay: no file, `--image-display-duration=inf`,
    # `--keys=mpv`), its list of a picture, an animated picture, a video and a picture by `loadlist`, then
    # `playlist-pos` 0 and `playlist-next` to each: one `blik: shown` line per item, its index and kind, the ask
    # before the frame, both unix ms
    anim = SCRATCH / "shown-anim.gif"
    cached_clip(anim, ["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                       "testsrc=size=320x240:rate=5:d=1"])
    items = [(mix / "a-photo.jpg", "picture"), (anim, "animated"), (mix / "b-clip.mkv", "video"),
             (mix / "c-photo.jpg", "picture")]
    lst2 = SCRATCH / "shown.list"
    lst2.write_text("".join(f"{p}\n" for p, _ in items))
    sock2 = SCRATCH / "shown.sock"
    sock2.unlink(missing_ok=True)
    b3 = Proc([str(BLIK), "--verbose", "--config", str(config("shown")), f"--input-ipc-server={sock2}",
               "--image-display-duration=inf", "--keys=mpv"], rig.env_for("blik-video-shown", fresh=True))
    line = re.compile(r"^blik: shown index=(\d+) kind=(\w+) asked_unix_ms=(\d+) shown_unix_ms=(\d+) ms=(\d+)$")

    def shown():
        return [m.groups() for m in (line.match(x) for x in b3.out) if m]

    ipc3 = None
    try:
        ipc3 = Ipc(sock2)
        r = ipc3.cmd("loadlist", str(lst2), "replace")
        ipc3.cmd("set_property", "playlist-pos", 0)
        steps = [r.get("error") == "success" and bool(wait_for(lambda: len(shown()) >= 1, 8))]
        for i in range(1, len(items)):
            ipc3.cmd("playlist-next")
            steps.append(bool(wait_for(lambda i=i: len(shown()) > i, 8)))
        got = shown()
        want = [(str(i), kind) for i, (_, kind) in enumerate(items)]
        check("each item of the controller's list prints one `blik: shown` line on its first frame: its index and "
              "kind, asked before shown, `ms` their difference (T-418)",
              all(steps) and [g[:2] for g in got] == want
              and all(int(g[2]) <= int(g[3]) and int(g[4]) == int(g[3]) - int(g[2]) for g in got),
              {"steps": steps, "want": want, "got": got})
        print("loadlist: shown ms " + " ".join(f"{g[1]}={g[4]}" for g in got), flush=True)
    finally:
        if ipc3:
            ipc3.close()
        b3.stop()
    # T-407 (D-385): started with a cwd and an old PWD (a launcher, a test harness), a relative video;
    # libmpv resolved it against PWD, where it is not, until blik corrected PWD at its start
    rel = SCRATCH / "relpwd"
    shutil.rmtree(rel, ignore_errors=True)
    rel.mkdir()
    os.link(mix / "b-clip.mkv", rel / "rel.mkv")
    env = {**rig.env_for("blik-video-relpwd", fresh=True), "PWD": str(SCRATCH)}
    b2 = Proc([str(BLIK), "--verbose", "--config", str(config("relpwd")), "--input-ipc-server=r.sock", "rel.mkv"],
              env, cwd=rel)
    ipc2 = None
    try:
        ipc2 = Ipc(rel / "r.sock")
        dur = wait_for(lambda: ipc2.get("duration"), 8)
        check("a relative video plays from a start whose PWD is not its cwd (its duration reads, T-407)",
              isinstance(dur, (int, float)) and dur > 0, (dur, b2.out[-3:]))
    finally:
        if ipc2:
            ipc2.close()
        b2.stop()


def grid_part(rig):
    """D-186: the grid shows a frame of every S22 clip (libmpv in software, the keyframe before 10 %),
    not the X of a failed thumbnail and not black, in at most this box's bar a video (median; D-295,
    scripts/speed-bars.txt: D-186's 150 ms on desktop). It runs alone on rig 1 (SOLO_PARTS, D-303): beside
    another rig's videos the median FAILed 2 of 10 (121-154 ms), alone 0 of 10 (journal 0313)."""
    folder = SCRATCH / "gridclips"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = sorted(CLIPS.glob("*.mkv"))
    for c in clips:
        os.link(c, folder / c.name)  # the scan skips symlinks; a hard link costs no space
    shutil.copy(PICS / "cc0-camera-01.jpg", folder / "a-photo.jpg")
    b = Proc([str(BLIK), "--verbose", "--grid", "--config", str(config("grid")), str(folder)],
             rig.env_for("blik-video-grid", fresh=True))
    try:
        got = wait_for(lambda: len(b.lines("blik: video thumb ")) >= len(clips), 30)
        rows = b.lines("blik: video thumb ")
        failed = [x for x in rows if " failed: " in x]
        check(f"the grid makes a frame of each of the {len(clips)} S22 clips",
              got and not failed and len(rows) == len(clips), failed[:2] or rows[-2:])
        levels = [float(m.group(1)) for x in rows if (m := re.search(r" level (\d+)", x))]
        check("no grid frame is black (mean level >= 8 of 255)",
              len(levels) == len(clips) and min(levels) >= 8, levels)
        ms = sorted(float(x.split()[3]) for x in rows if " failed: " not in x)
        med = ms[len(ms) // 2] if ms else 999.0
        bar = speed_bar("grid_frame")
        check("a video's grid frame takes at most this box's bar (median)", bar is not None and med <= bar,
              f"median {med:.0f} ms, bar {bar:.0f} ms on {HOST}, {ms}" if bar is not None
              else f"median {med:.0f} ms; no grid_frame row for {HOST} in scripts/speed-bars.txt (D-295)")
        if bar is not None and bar > GRID_DESIGN_MS and med > GRID_DESIGN_MS:
            print(f"NOTE  grid frame median {med:.0f} ms is over D-186's {GRID_DESIGN_MS} ms "
                  f"(this box's bar {bar:.0f} ms, D-295)", flush=True)
        frames_after(b, last_index(b, "blik: video thumb "), 2, 1.0)  # the last thumb on screen
        x, y, w, h = window_rect(rig.driver_env(), b.proc.pid)
        img = pixels(rig.driver_env(), x, y, min(w, 1600), min(h, 400))
        (SCRATCH / "grid.rgb").write_bytes(img)
        # the failed cell's cross is (0xb0, 0x40, 0x40) on (0x3a, 0x22, 0x22)
        red = sum(1 for i in range(0, len(img) - 2, 3) if (img[i], img[i + 1], img[i + 2]) == (0x3a, 0x22, 0x22))
        check("the grid draws no failed cell (no X)", red == 0, f"{red} pixels of the failed cell's colour")
    finally:
        b.stop()
        (SCRATCH / "grid.out").write_text("\n".join(b.out) + "\n")


def slideshow_threads(pid):
    """How many `blik-slideshow` threads (one per active grid cell, T-139) the process has."""
    n = 0
    for t in Path(f"/proc/{pid}/task").iterdir():
        try:
            n += (t / "comm").read_text().strip() == "blik-slideshow"
        except OSError:
            pass  # a thread that ended while listed
    return n


def gridshow_part(rig, kb):
    """T-139, D-224: the selected video cell flips through its keyframes (>= 5 different frames in 5 s,
    the first change on the 4K HEVC clip within 0.6 s) and stops when the cursor leaves it; no worker,
    no core and no repaint while no video cell is selected; `video_slideshow = "off"` starts none."""
    folder = SCRATCH / "gridshow"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    shutil.copy(PICS / "cc0-camera-01.jpg", folder / "a-photo.jpg")
    os.link(CLIPS / "hevc-2160p60.mkv", folder / "b-hevc-2160p60.mkv")
    drv = rig.driver_env()

    def tap(b, k):
        if not has_focus(drv, b):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)

    for mode in ("selected", "off"):
        extra = f'\n[grid]\nvideo_slideshow = "{mode}"\n'
        b = Proc([str(BLIK), "--verbose", "--grid", "--config", str(config(f"gridshow-{mode}", extra)),
                  str(folder)], rig.env_for(f"blik-video-gridshow-{mode}", fresh=True))
        try:
            wait_for(lambda b=b: b.lines("blik: video thumb "), 15)
            frames_after(b, last_index(b, "blik: video thumb "), 2, 1.0)  # the clip's thumb on screen
            if mode == "off":
                tap(b, "Right")
                hold(2.0, "measured: 2 s on the video cell in which no slideshow may start")
                check('video_slideshow = "off": the selected video cell starts no slideshow',
                      not b.lines("blik: slideshow") and slideshow_threads(b.proc.pid) == 0, b.out[-2:])
                continue
            check("the cursor on a picture: no slideshow worker",
                  not b.lines("blik: slideshow") and slideshow_threads(b.proc.pid) == 0, b.out[-2:])
            x, y, _, _ = window_rect(drv, b.proc.pid)
            # the clip is the second cell of the first row (160-point cells; inside the cursor ring)
            region = (x + 160 + 12, y + 12, 136, 136)
            base = pixels(drv, *region)
            tap(b, "Right")
            t0 = time.monotonic()
            seen, first, threads = [base], None, 0
            while time.monotonic() - t0 < 5.0:
                img = pixels(drv, *region)
                if first is None and moved(img, base) > 60:
                    first = time.monotonic() - t0
                if all(moved(img, s) > 60 for s in seen):
                    seen.append(img)
                threads = max(threads, slideshow_threads(b.proc.pid))
                hold(0.1, "measured: the step of the 5 s sample")
            starts = b.lines("blik: slideshow frame ")
            margin = min((moved(p, q) for i, p in enumerate(seen) for q in seen[:i]), default=0)
            check("the selected 4K HEVC cell takes >= 5 different frames in 5 s", len(seen) >= 5,
                  f"{len(seen)} frames (the closest two {margin} bytes apart), keyframes "
                  f"{[x.split(' at ')[1] for x in starts]}")
            check("its first change comes within 0.6 s", first is not None and first <= 0.6,
                  f"{first if first is None else round(first, 2)} s; {starts[:1]}")
            # libmpv's and the decoder's threads inherit the worker's name, so count the starts
            check("one slideshow for the one cell, its worker running",
                  len(b.lines("blik: slideshow start ")) == 1 and threads >= 1, f"{threads} named threads")
            # the cycle draws one frame a switch (0.7 s), not a frame a refresh: <= 3 a second, judged on the
            # whole seconds after the worker's `done` line (T-396: under the full suite's load the 6th keyframe
            # came at 0.81 s, inside a tally the check judged; alone every keyframe is in within the first second)
            pat = re.compile(r"\(frames (\d+),")
            fps = [int(m.group(1)) for x in b.lines("blik: why:") if (m := pat.search(x))]
            done = next((i for i, x in enumerate(b.out) if x.startswith("blik: slideshow worker done")), None)
            after = [] if done is None else [int(m.group(1)) for x in b.out[done + 1:]
                                             if x.startswith("blik: why:") and (m := pat.search(x))]
            # the first tally after `done` holds the second it came in: the seconds after that one are judged
            judged = after[1:]
            whys = [i for i, x in enumerate(b.out) if x.startswith("blik: why:")]
            tail = [x for x in b.out[whys[-3] if len(whys) >= 3 else 0:]
                    if x.startswith(("blik: why:", "blik: slideshow"))]
            check("the cycle draws at most 3 frames a second once its keyframes are in",
                  bool(judged) and max(judged) <= 3, (fps, judged, tail))
            tap(b, "Left")
            gone = wait_for(lambda b=b: slideshow_threads(b.proc.pid) == 0, 3)
            check("the cursor back on the picture: the slideshow stops, its worker ends",
                  b.lines("blik: slideshow stop ") and gone, b.out[-3:])
            still = settled(drv, region, 3.0)  # the slideshow's last frame drawn
            whys = len(b.lines("blik: why:"))
            hold(2.0, "measured: 2 s in which the cell stays still and blik draws no frame")
            check("then the cell stays still and blik draws no frame for 2 s",
                  moved(pixels(drv, *region), still) <= 60 and len(b.lines("blik: why:")) == whys,
                  b.lines("blik: why:")[whys:][:2])
        finally:
            b.stop()
            (SCRATCH / f"gridshow-{mode}.out").write_text("\n".join(b.out) + "\n")


def end_part(rig, kb, ptr):
    """The default `[video] at_end = "next"` (D-184): the end of a video goes on by itself; on the list's last
    item blik quits, as `mpv --no-config` does, unless a controller's socket started it (T-193, D-244)."""
    mix = make_mix()
    sock = SCRATCH / "end.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("end")), f"--input-ipc-server={sock}",
              str(mix / "b-clip.mkv")], rig.env_for("blik-video-end", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or -1) > 0, 15)
        check("at_end = next: the video plays first, nothing moves on at the start",
              not b.lines("blik: video end, next"), b.out[-2:])
        ipc.cmd("seek", 28, "absolute")  # 2 s before the end of the 30 s clip (D-231's budget)
        nxt = wait_for(lambda: [x for x in b.lines("blik: showing ") if "c-photo" in x], 12)
        check("at_end = next: the end of the video goes to the next picture by itself",
              nxt and b.lines("blik: video end, next"), b.out[-3:])
    finally:
        if ipc:
            ipc.close()
        b.stop()
    end_last_part(rig, kb)


def end_last_part(rig, kb):
    """T-193 (D-244): a video on the list's last item. No socket: its end, or a seek past it, quits blik (exit
    0) as `mpv --no-config` does; `at_end = "stay"` holds; a controller's socket holds the last frame."""
    drv = rig.driver_env()
    last = SCRATCH / "endlast"
    shutil.rmtree(last, ignore_errors=True)
    last.mkdir(parents=True)
    shutil.copy(PICS / "cc0-camera-01.jpg", last / "a-photo.jpg")
    shutil.copy(CLIPS / "h264-1080p60.mkv", last / "z-clip.mkv")
    short = SCRATCH / "endshort"
    shutil.rmtree(short, ignore_errors=True)
    short.mkdir(parents=True)
    shutil.copy(PICS / "cc0-camera-01.jpg", short / "a-photo.jpg")
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                    "testsrc2=size=320x180:rate=30:duration=2", "-f", "lavfi", "-i", "sine=duration=2",
                    "-c:v", "libx264", "-c:a", "aac", "-shortest", str(short / "z-short.mkv")],
                   check=True, stdin=subprocess.DEVNULL)

    def exits(b, secs):
        try:
            return b.proc.wait(timeout=secs)
        except subprocess.TimeoutExpired:
            return None

    def up_when_playing(b, label):
        """Up (mpv's +60 s) once the clip plays; the focus guard first (a stray key lands elsewhere). Returns the
        time just before the key, as mpv's below is timed."""
        wait_for(lambda: b.lines("blik: video load "), 10)
        if not wait_for(lambda: has_focus(drv, b), 8):
            raise RuntimeError(f"{label}: blik is not focused - Up not sent")
        wait_for(lambda: len(b.lines("blik: vframe ")) >= 10, 2.4)  # playing: ten frames drawn
        if not has_focus(drv, b):
            raise RuntimeError(f"{label}: blik lost the focus - Up not sent")
        t0 = time.monotonic()
        kb.tap("Up")
        return t0

    b = Proc([str(BLIK), "--verbose", "--config", str(config("endshort")), str(short / "z-short.mkv")],
             rig.env_for("blik-video-endshort", fresh=True))
    try:
        rc = exits(b, 12)
        check("no socket: the last item's 2 s video plays to its end and blik quits, exit 0 (T-193)",
              rc == 0 and b.lines("blik: video end, last file, quit"), (rc, b.out[-3:]))
    finally:
        b.stop()
    # T-197: mpv's own time from Up to its exit, measured beside blik's (keep-open=no ends at once)
    msock = SCRATCH / "endlast-mpv.sock"
    msock.unlink(missing_ok=True)
    m = Proc(["mpv", "--no-config", "--gpu-api=opengl", "--terminal=no", f"--input-ipc-server={msock}",
              str(last / "z-clip.mkv")], rig.env_for("mpv-video-endlast", fresh=True))
    mipc = None
    try:
        if not wait_for(lambda: has_focus(drv, m), 8):
            raise RuntimeError("endlast mpv: not focused - Up not sent")
        mipc = Ipc(msock)
        wait_for(lambda: (mipc.get("time-pos") or 0) > 0.2, 4.5)  # playing, as blik's ten frames
        mipc.close()
        mipc = None
        if not has_focus(drv, m):
            raise RuntimeError("endlast mpv: lost the focus - Up not sent")
        t0 = time.monotonic()
        kb.tap("Up")
        mpv_rc = exits(m, 4)
        mpv_ms = round((time.monotonic() - t0) * 1000)
    finally:
        if mipc:
            mipc.close()
        m.stop()
    b = Proc([str(BLIK), "--verbose", "--config", str(config("endlast")), str(last / "z-clip.mkv")],
             rig.env_for("blik-video-endlast", fresh=True))
    try:
        t0 = up_when_playing(b, "endlast")
        rc = exits(b, 4)
        ms = round((time.monotonic() - t0) * 1000)
        check(f"no socket: Up (a seek past the end) on the last item quits blik within 150 ms, exit 0 (T-197; "
              f"blik {ms} ms, mpv --no-config {mpv_ms} ms, exit {mpv_rc})",
              rc == 0 and ms <= 150 and b.lines("blik: video seek past the end, UP")
              and b.lines("blik: video end, last file, quit"),
              (rc, ms, [x for x in b.out if x.startswith(("blik: video", "blik: mpv wait"))][-6:]))
    finally:
        b.stop()
    mid = make_mix()
    b = Proc([str(BLIK), "--verbose", "--config", str(config("endmid")), str(mid / "b-clip.mkv")],
             rig.env_for("blik-video-endmid", fresh=True))
    try:
        t0 = up_when_playing(b, "endmid")
        nxt = wait_for(lambda: [x for x in b.lines("blik: showing ") if "c-photo" in x], 4)
        ms = round((time.monotonic() - t0) * 1000)
        check(f"no socket: Up (a seek past the end) mid-list shows the next picture within 150 ms, blik runs on "
              f"(T-197; {ms} ms)", nxt and ms <= 150 and b.proc.poll() is None
              and b.lines("blik: video seek past the end, UP"),
              [x for x in b.out if x.startswith(("blik: video", "blik: showing"))][-4:])
    finally:
        b.stop()
    b = Proc([str(BLIK), "--verbose", "--config", str(config("endstay", "\n[video]\nat_end = \"stay\"\n")),
              str(last / "z-clip.mkv")], rig.env_for("blik-video-endstay", fresh=True))
    try:
        up_when_playing(b, "endstay")
        rc = exits(b, 3)
        check("at_end = stay: Up past the end of the last item holds the last frame (blik still runs 3 s on)",
              rc is None and not b.lines("blik: video end"), (rc, b.out[-3:]))
    finally:
        b.stop()
    sock = SCRATCH / "endlast.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("endsock")), f"--input-ipc-server={sock}",
              str(last / "z-clip.mkv")], rig.env_for("blik-video-endsock", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or -1) > 0, 15)
        ipc.cmd("seek", 100, "absolute")
        ended = wait_for(lambda: b.lines("blik: video end, next"), 8)
        rc = exits(b, 1.5)  # the end is logged already: a quit would follow in that frame
        check("--input-ipc-server: the last item's end holds the last frame for the controller (T-193)",
              ended and rc is None and str(ipc.get("path") or "").endswith("z-clip.mkv"),
              (rc, ipc.get("path"), b.out[-3:]))
    finally:
        if ipc:
            ipc.close()
        b.stop()


def hint_part(rig, kb):
    """T-128 (D-245): the video hint shows once per list, again for another list, never with `[video] hint =
    "help"`; `?` lists mpv's keys wherever the list holds a video, pictures included."""
    drv = rig.driver_env()
    mix = SCRATCH / "hint"
    other = SCRATCH / "hint2"
    pics = SCRATCH / "hintpics"
    for d in (mix, other, pics):
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True)
    shutil.copy(PICS / "cc0-camera-01.jpg", mix / "a-photo.jpg")
    shutil.copy(CLIPS / "h264-1080p60.mkv", mix / "b-clip.mkv")
    shutil.copy(CLIPS / "h264-1080p60.mkv", mix / "c-clip.mkv")
    shutil.copy(CLIPS / "h264-1080p60.mkv", other / "e-clip.mkv")
    shutil.copy(PICS / "cc0-camera-02.jpg", pics / "p-photo.jpg")

    def help_modes(b):
        """blik's `blik: help MODE[, video section]` lines, without T-305's `blik: help N rows, ...` layout line
        or T-321's `blik: help frame N WxH at x,y` lines."""
        return [x for x in b.lines("blik: help") if not HELP_LAYOUT.match(x)]

    def help_key(b, label):
        """`?` (shift+slash) on blik's window; the focus guard first (a stray key lands elsewhere)."""
        if not has_focus(drv, b):
            raise RuntimeError(f"{label}: blik is not focused - ? not sent")
        n0 = len(b.out)
        kb.tap("shift+slash")
        key_taken(b, n0, 0.9)

    def showing(b, name):
        return wait_for(lambda: [x for x in b.lines("blik: showing ") if name in x], 8)

    sock = SCRATCH / "hint.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("hint")), f"--input-ipc-server={sock}",
              str(mix / "b-clip.mkv")], rig.env_for("blik-video-hint", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        first = wait_for(lambda: b.lines("blik: video hint"), 10)
        ipc.cmd("playlist-next")
        wait_for(lambda: "c-clip" in str(ipc.get("path") or "") and (ipc.get("time-pos") or -1) > 1.0, 10)
        check("hint = once: the first video of the list shows the hint, the second video of that list does not",
              first and len(b.lines("blik: video hint")) == 1 and "c-clip" in str(ipc.get("path")),
              (len(b.lines("blik: video hint")), ipc.get("path")))
        ipc.cmd("playlist-prev")
        ipc.cmd("playlist-prev")
        shown = showing(b, "a-photo")
        help_key(b, "hint picture")
        sect = wait_for(lambda: b.lines("blik: help viewer, video section"), 4)
        check("? on a picture of a list that holds a video lists mpv's keys too", shown and sect,
              b.lines("blik: help") or b.out[-3:])
        help_key(b, "hint close")  # ? closes the help again; nothing else runs while it is up
        ipc.cmd("loadfile", str(other / "e-clip.mkv"), "replace")
        again = wait_for(lambda: len(b.lines("blik: video hint")) == 2, 10)
        check("hint = once: another list shows the hint again on its first video", again,
              (len(b.lines("blik: video hint")), ipc.get("path")))
        ipc.cmd("loadfile", str(pics / "p-photo.jpg"), "replace")
        shown = showing(b, "p-photo")
        n = len(help_modes(b))
        help_key(b, "hint pictures")
        opened = wait_for(lambda: len(help_modes(b)) > n, 4)
        check("? in a list of pictures only lists no mpv keys", shown and opened
              and help_modes(b)[-1] == "blik: help viewer", help_modes(b))
    finally:
        if ipc:
            ipc.close()
        b.stop()
    b = Proc([str(BLIK), "--verbose", "--config", str(config("hinthelp", "\n[video]\nhint = \"help\"\n")),
              str(mix / "b-clip.mkv")], rig.env_for("blik-video-hinthelp", fresh=True))
    try:
        wait_for(lambda: b.lines("blik: video load "), 10)
        wait_for(lambda: len(b.lines("blik: vframe ")) >= 10, 6)  # on screen: a hint would print by now
        help_key(b, "hinthelp")
        sect = wait_for(lambda: b.lines("blik: help video, video section"), 4)
        check("hint = help: no hint on the video, ? lists mpv's keys", sect and not b.lines("blik: video hint")
              and not b.lines("blik: config:"), (b.lines("blik: help"), b.lines("blik: video hint")))
    finally:
        b.stop()


def fullscreen_part(rig, kb):
    """T-196: mpv's f on a video fullscreens blik's window and f again leaves it, as in mpv; after sway's own
    fullscreen (as F11's) one f leaves it, so libmpv's f cycles from the window's state."""
    drv = rig.driver_env()
    mix = make_mix()
    sock = SCRATCH / "blik-fs.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("fs")), f"--input-ipc-server={sock}",
              str(mix / "b-clip.mkv")], rig.env_for("blik-video-fs", fresh=True))
    ipc = None

    def key_f(label):
        if not has_focus(drv, b):
            raise RuntimeError(f"fullscreen {label}: blik is not focused - f not sent")
        n0 = len(b.out)
        kb.tap("f")
        key_taken(b, n0, 1.2)

    def mode(want):
        return wait_for(lambda: window_fullscreen(drv, b.proc.pid) == want, 3)

    try:
        wait_for(lambda: b.lines("blik: video load "), 10)
        wait_for(lambda: len(b.lines("blik: vframe ")) >= 10 and has_focus(drv, b), 4.5)  # playing, focused
        start = window_fullscreen(drv, b.proc.pid)
        key_f("on")
        on = mode(1)
        key_f("off")
        off = mode(0)
        check("f on a video fullscreens blik's window, f again leaves it, as mpv's f (T-196)",
              start == 0 and on and off, (start, b.lines("blik: video fullscreen")))
        subprocess.run(["swaymsg", f"[pid={b.proc.pid}]", "fullscreen", "enable"], env=drv, check=True,
                       capture_output=True)
        sway_on = mode(1)
        # f only once the core itself reads the window's state: blik tells it through its calls thread
        # (T-264), so frames drawn after the configure prove nothing (0.6.116's release run: f reached
        # libmpv first, cycled its `fullscreen` no -> yes, and the window stayed); a socket get of
        # `fullscreen` on a video is the core's (D-307) and queues behind blik's set
        ipc = Ipc(sock)
        told = wait_for(lambda: ipc.get("fullscreen") is True, 3)
        key_f("after sway")
        left = mode(0)
        check("after the window's own fullscreen one f leaves it (libmpv hears the window, T-196)",
              sway_on and told and left,
              (window_fullscreen(drv, b.proc.pid), told, b.lines("blik: video fullscreen")))
    finally:
        if ipc:
            ipc.close()
        b.stop()


def mpvkeys_part(rig, kb, ptr):
    """T-195 (D-247): `--keys=mpv` reaches a video too. Delete reaches mpv (nothing trashed), mpv's f fullscreens
    the window (T-196), Esc leaves fullscreen and blik runs on, Enter shows the next file (not the grid). The mouse
    in the controller's mode (D-337): a right click pauses the video and the slideshow, a middle click is the
    previous file."""
    drv = rig.driver_env()
    mix = make_mix()
    sock = SCRATCH / "blik-mpvkeys.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--keys=mpv", "--config", str(config("mpvkeys")), f"--input-ipc-server={sock}",
              str(mix / "b-clip.mkv")], rig.env_for("blik-video-mpvkeys", fresh=True))
    ipc = None

    def click(button):
        if not has_focus(drv, b):
            raise RuntimeError(f"mpvkeys: blik is not focused - {button} click not sent")
        ptr.move_to(ptr.size[0] // 2, ptr.size[1] // 2)
        ptr.click(button)

    def key(k):
        if not has_focus(drv, b):
            raise RuntimeError(f"mpvkeys: blik is not focused - {k} not sent")
        n0 = len(b.out)
        kb.tap(k)
        key_taken(b, n0, 1.2)

    def mode(want):
        return wait_for(lambda: window_fullscreen(drv, b.proc.pid) == want, 3)

    try:
        ipc = Ipc(sock)
        wait_for(lambda: b.lines("blik: video load "), 10)
        wait_for(lambda: len(b.lines("blik: vframe ")) >= 10 and has_focus(drv, b), 4.5)  # playing, focused
        # D-337: the right click is blik's `cycle pause` here, never mpv 0.42's context menu
        click("right")
        paused = wait_for(lambda: ipc.get("pause") is True, 1.2)
        menu = ipc.get("user-data/mpv/context-menu/open")
        click("right")
        resumed = wait_for(lambda: ipc.get("pause") is False, 1.2)
        check("--keys=mpv: a right click pauses a video and resumes it, no mpv menu (D-337)",
              paused and resumed and menu is not True, (paused, resumed, menu, b.lines("blik: video mouse")[-2:]))
        key("Delete")
        check("--keys=mpv: Delete on a video trashes nothing, it reaches mpv (T-195)",
              wait_for(lambda: b.lines("blik: video key DEL"), 1.8) and (mix / "b-clip.mkv").exists()
              and b.proc.poll() is None,
              [x for x in b.out if x.startswith(("blik: video key", "blik: trash"))][-3:])
        key("shift+w")
        check("--keys=mpv: Shift+W on a video reaches mpv and opens no tiles (D-543)",
              wait_for(lambda: b.lines("blik: video key W"), 1.8) and not b.lines("blik: tiles open"),
              [x for x in b.out if x.startswith(("blik: video key", "blik: tiles"))][-3:])
        key("f")
        on = mode(1)
        key("Escape")
        off = mode(0)
        hold(0.5, "measured: 0.5 s after Esc in which blik must not quit")
        check("--keys=mpv: Esc on a fullscreen video leaves fullscreen, blik runs on (T-195)",
              on and off and b.proc.poll() is None, (on, off, b.proc.poll(), b.lines("blik: video fullscreen")))
        # T-207 (D-259): the grid on a video, by Shift+Enter and by F8, and back to the video
        key("shift+Return")
        g_on = wait_for(lambda: len(b.lines("blik: grid on")) == 1, 3)
        key("F8")
        g_off = wait_for(lambda: len(b.lines("blik: grid off")) == 1, 3)
        key("F8")
        g_on2 = wait_for(lambda: len(b.lines("blik: grid on")) == 2, 3)
        key("shift+Return")
        g_off2 = wait_for(lambda: len(b.lines("blik: grid off")) == 2, 3)
        check("--keys=mpv: Shift+Enter and F8 open the grid on a video and close it again (T-207)",
              g_on and g_off and g_on2 and g_off2 and b.proc.poll() is None,
              [x for x in b.out if x.startswith("blik: grid")][-4:])
        frames_after(b, last_index(b, "blik: grid off"), 2, 1.5)  # the video back on screen
        key("Return")
        nxt = wait_for(lambda: [x for x in b.lines("blik: showing ") if "c-photo" in x], 4)
        check("--keys=mpv: Enter on a video shows the next file, not the grid (T-195)",
              nxt and b.proc.poll() is None, [x for x in b.out if x.startswith(("blik: showing", "blik: grid"))][-3:])
        # D-337 on a picture: right pauses the slideshow (space's toggle), middle is the previous file
        p0 = ipc.get("pause")
        click("right")
        flipped = wait_for(lambda: ipc.get("pause") is (not p0), 1.2)
        click("right")
        back = wait_for(lambda: ipc.get("pause") is p0, 1.2)
        check("--keys=mpv: a right click on a picture pauses the slideshow and resumes it (D-337)",
              p0 is not None and flipped and back, (p0, flipped, back, ipc.get("pause")))
        loads = len(b.lines("blik: video load "))
        click("middle")
        prev = wait_for(lambda: len(b.lines("blik: video load ")) > loads, 4)
        check("--keys=mpv: a middle click on a picture shows the previous file (D-337)",
              prev and b.proc.poll() is None, [x for x in b.out if x.startswith(("blik: showing", "blik: video load"))][-2:])
    finally:
        if ipc:
            ipc.close()
        b.stop()


PARITY_KEYS = ["space", "space", "m", "m", "9", "0", "bracketright", "bracketleft", "period", "comma",
               "space", "Right", "Left", "shift+Right", "shift+Left", "Down", "Home", "Page_Up", "Page_Down",
               "l", "l", "l", "f", "f", "Up"]
# "window" is sway's fullscreen mode of the player's window, not a socket property: blik's socket answers
# `fullscreen` from libmpv, which has no window of its own inside blik
PARITY_PROPS = ["time-pos", "pause", "mute", "volume", "speed", "ab-loop-a", "ab-loop-b", "window"]


def parity_part(rig, kb):
    """T-194: one CC0 clip alone in a folder, in `mpv --no-config` and in blik, each with a socket; each key of
    PARITY_KEYS on the focused window (the guard first), then the state read from its socket. A row per key:
    the time moved (after - before) and the other properties after it, mpv's beside blik's; then q in each."""
    drv = rig.driver_env()
    folder = SCRATCH / "parity"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clip = folder / "snow.mp4"
    shutil.copy(bench_sets.stage("public-videos-1", STAGE, ["vhd-granvia-snow-h264.mp4"]) / "vhd-granvia-snow-h264.mp4",
                clip)
    sock = SCRATCH / "parity.sock"
    players = {
        "mpv": lambda extra: ["mpv", "--no-config", "--gpu-api=opengl", "--terminal=no",
                              f"--input-ipc-server={sock}", *extra, str(clip)],
        "blik": lambda extra: [str(BLIK), "--verbose", "--config", str(config("parity")),
                               f"--input-ipc-server={sock}", *extra, str(clip)],
    }

    def start(name):
        sock.unlink(missing_ok=True)
        p = Proc(players[name]([]), rig.env_for(f"{name}-parity", fresh=True))
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or 0) > 1.5, 15)
        if not has_focus(drv, p):
            raise RuntimeError(f"parity {name}: not focused - no key sent")
        return p, ipc

    def state(ipc, p):
        """The properties after a key; an A-B point as set / no (its time depends on the moment of the key)."""
        st = {k: ipc.get(k) for k in PARITY_PROPS if k != "window"}
        st["window"] = window_fullscreen(drv, p.proc.pid)
        for k in ("ab-loop-a", "ab-loop-b"):
            st[k] = st[k] if st[k] in ("no", None) else "set"
        if isinstance(st["speed"], float):
            st["speed"] = round(st["speed"], 3)
        return st

    rows = {}
    keys = [k for k in os.environ.get("PARITY_KEYS", "").split(",") if k] or PARITY_KEYS
    for name in players:
        p, ipc = start(name)
        out = []
        try:
            for k in keys:
                if out and isinstance(out[-1][1], str):
                    out.append((k, "not sent", {}))  # it exited: the rows stay in step with the other's
                    continue
                before = ipc.get("time-pos")
                if not has_focus(drv, p):
                    raise RuntimeError(f"parity {name}: lost the focus before {k} - not sent")
                kb.tap(k)
                hold(0.8, "measured: 0.8 s after each key, the same for both players, so time-pos's move compares")
                if p.proc.poll() is not None:
                    out.append((k, f"exited {p.proc.returncode}", {}))
                    continue
                after = state(ipc, p)
                moved = (after["time-pos"] - before) if None not in (after["time-pos"], before) else None
                out.append((k, moved, after))
        finally:
            ipc.close()
            p.stop()
        rows[name] = out
    for name in players:
        p, ipc = start(name)
        try:
            kb.tap("q")
            try:
                rc = p.proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                rc = None
            rows[name].append(("q", f"exited {rc}" if rc is not None else "runs", {}))
        finally:
            ipc.close()
            p.stop()

    def cell(r):
        k, moved, after = r
        if isinstance(moved, str):
            return moved
        t = "-" if moved is None else f"{moved:+.2f}"
        rest = " ".join(f"{n}={after[n]}" for n in PARITY_PROPS[1:])
        return f"t {t} {rest}"

    def same_row(m, b):
        """The same exit, or the same properties and a time moved within 0.5 s of each other."""
        if isinstance(m[1], str) or isinstance(b[1], str):
            return m[1] == b[1]
        if m[1] is None or b[1] is None:
            return False
        return all(m[2][n] == b[2][n] for n in PARITY_PROPS[1:]) and abs(m[1] - b[1]) < 0.5

    same = 0
    for i, m in enumerate(rows["mpv"]):
        k = m[0]
        b = rows["blik"][i]
        ok = same_row(m, b)
        same += ok
        print(f"parity {'same' if ok else 'DIFF'} {k:13} mpv: {cell(m)}", flush=True)
        print(f"parity {'same' if ok else 'DIFF'} {'':13} blik: {cell(b)}", flush=True)
    check("parity: every key read in both players (the table above; T-194 lists each DIFF)",
          len(rows["mpv"]) > 1 and len(rows["blik"]) > 1, f"{same} of {len(rows['mpv'])} the same")


def vulkan_part(rig):
    """`renderer = "vulkan"`: a video cannot play there; blik says why and stays up."""
    mix = make_mix()
    sock = SCRATCH / "vk.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("vk", renderer="vulkan")),
              f"--input-ipc-server={sock}", str(mix / "b-clip.mkv")], rig.env_for("blik-video-vk", fresh=True))
    try:
        said = wait_for(lambda: b.lines("blik: videos play on the OpenGL renderer"), 8)
        check("renderer = vulkan: a video says it needs glow", said, b.out[-3:])
        ipc = Ipc(sock)
        check("renderer = vulkan: blik stays up on the video", ipc.get("playlist-count") == 3
              and b.proc.poll() is None, ipc.get("playlist-count"))
        ipc.close()
    finally:
        b.stop()


def slideshow_part(rig):
    """mpv's image-display-duration counts on pictures only (the media library organizer's handoff
    2026-10-17: the controller starts blik with `--image-display-duration=5` and every video moved on after 5
    s): a picture moves on after its seconds, a video plays on past them."""
    mix = make_mix()
    sock = SCRATCH / "slideshow.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("slideshow")), f"--input-ipc-server={sock}",
              "--image-display-duration=2", str(mix / "a-photo.jpg")], rig.env_for("blik-video-slideshow", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        on_clip = wait_for(lambda c=ipc: str(c.get("path") or "").endswith("b-clip.mkv"), 6)
        check("--image-display-duration=2: the picture moves on to the video by itself", on_clip, b.out[-2:])
        wait_for(lambda c=ipc: (c.get("time-pos") or -1) > 0, 10)
        wait_for(lambda c=ipc: (c.get("time-pos") or 0) > 2.5, 10.5)  # past the picture's 2 s
        pos = ipc.get("time-pos") or 0
        check("the video plays on past the picture's 2 s (still current, time-pos > 2.5)",
              str(ipc.get("path") or "").endswith("b-clip.mkv") and pos > 2.5, f"time-pos {pos}, {b.out[-2:]}")
    finally:
        if ipc:
            ipc.close()
        b.stop()


def slideshow_video_part(rig):
    """The media library organizer's handoff 2026-10-17, items 1 + 2: a slideshow move onto a video loads
    it, draws it and plays it with no input at all. Nothing touches the window or its socket until the
    checks, because any IPC request wakes the window and hides a missing repaint (slideshow_part polls, so
    it passed on 0.6.45). A slideshow paused before the move keeps the video paused."""
    mix = make_mix()
    sock = SCRATCH / "slidevideo.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("slidevideo")), f"--input-ipc-server={sock}",
              "--image-display-duration=2", str(mix / "a-photo.jpg")],
             rig.env_for("blik-video-slidevideo", fresh=True))
    ipc = None
    try:
        wait_for(lambda: b.lines("blik: showing "), 10)
        t_show = time.monotonic()
        loaded = wait_for(lambda: b.lines("blik: video load "), 8, 0.01)
        t_load = time.monotonic()
        gap = t_load - t_show
        check("no input: the slideshow loads the video within 2.6 s of the picture", loaded and gap < 2.6,
              f"{gap:.2f} s, {b.out[-2:]}")
        ipc = Ipc(sock)
        # the deadline is the check: past 1.5 s of the video within 2.5 s of its load
        wait_for(lambda: ipc.get("pause") is False and (ipc.get("time-pos") or 0) > 1.5,
                 max(0.1, 2.5 - (time.monotonic() - t_load)))
        pos, paused = ipc.get("time-pos") or 0, ipc.get("pause")
        check("no input: the video plays by itself (pause false, time-pos > 1.5 s at 2.5 s after its load)",
              paused is False and pos > 1.5, f"pause {paused}, time-pos {pos}")
    finally:
        if ipc:
            ipc.close()
        b.stop()
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("slidevideo")), f"--input-ipc-server={sock}",
              "--image-display-duration=2", str(mix / "a-photo.jpg")],
             rig.env_for("blik-video-slidevideo", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        wait_for(lambda: b.lines("blik: showing "), 10)
        ipc.cmd("set_property", "pause", True)
        ipc.cmd("playlist-next")
        wait_for(lambda: b.lines("blik: video load "), 5)
        hold(1.5, "measured: 1.5 s in which the paused slideshow's video must stay paused")
        pos, paused = ipc.get("time-pos") or 0, ipc.get("pause")
        check("a paused slideshow keeps the video it moves to paused", paused is True and pos < 0.5,
              f"pause {paused}, time-pos {pos}")
        ipc.cmd("set_property", "pause", False)
        wait_for(lambda: (ipc.get("time-pos") or 0) > 1.0, 4.5)
        pos = ipc.get("time-pos") or 0
        check("unpaused, the video plays", pos > 1.0, f"time-pos {pos}")
    finally:
        if ipc:
            ipc.close()
        b.stop()
    # keep-open pauses the core at a video's end; the next video in the slideshow must not inherit it
    shutil.copy(CLIPS / "h264-1080p60.mkv", mix / "d-clip.mkv")
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("slidevideo")), f"--input-ipc-server={sock}",
              "--image-display-duration=1", str(mix / "b-clip.mkv")],
             rig.env_for("blik-video-slidevideo", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or -1) > 0, 15)
        ipc.cmd("seek", 25, "absolute")
        on_d = wait_for(lambda: str(ipc.get("path") or "").endswith("d-clip.mkv"), 15)
        wait_for(lambda: ipc.get("pause") is False and (ipc.get("time-pos") or 0) > 0.8, 4.5)
        pos, paused = ipc.get("time-pos") or 0, ipc.get("pause")
        check("the video after one that played to its end plays (keep-open's pause is not carried)",
              on_d and paused is False and pos > 0.8, f"on d {bool(on_d)}, pause {paused}, time-pos {pos}")
    finally:
        if ipc:
            ipc.close()
        b.stop()


# uosc 5.13.0 (public, LGPL-2.1) from mpvtender's plugin folder, never the owner's mpv config; BLIK_UOSC names
# another copy (a fleet box gets one shipped, D-299)
UOSC = Path(os.environ.get("BLIK_UOSC", Path.home() / ".local" / "share" / "mpvtender" / "plugins" / "uosc" / "src"
                           / "uosc"))


def stray_checks(rig):
    """T-353 (D-352): the core loading a file by itself at its first start, before blik's neighbours are in, as
    uosc's prev / next do on a one-entry playlist (`loadfile PATH`). A scratch mpv script does it at the first
    `start-file`, so the race is decided: a file blik's list holds moves the list to it, adopted without a second
    open, and its neighbours join; a file outside the list gets blik's own file loaded again. T-465: `late` loads
    the outside file only once the core's playlist holds blik's three, the race decided the other way."""
    for case in ("in", "out", "late"):
        mix = make_mix()
        shutil.copy(CLIPS / "h264-1080p60.mkv", mix / "bb-clip.mkv")
        away = SCRATCH / "stray-away"
        shutil.rmtree(away, ignore_errors=True)
        away.mkdir(parents=True)
        shutil.copy(CLIPS / "h264-1080p60.mkv", away / "x-clip.mkv")
        target = mix / "bb-clip.mkv" if case == "in" else away / "x-clip.mkv"
        mpv = SCRATCH / "mpv-stray"
        shutil.rmtree(mpv, ignore_errors=True)
        mpv.mkdir(parents=True)
        lua = mpv / "stray.lua"
        if case == "late":
            # after blik's neighbours went in: the playlist reads 3 only once both are there
            lua.write_text('local done = false\n'
                           'mp.observe_property("playlist-count", "number", function(_, n)\n'
                           '    if done or n ~= 3 then return end\n'
                           '    done = true\n'
                           f'    mp.commandv("loadfile", "{target}")\n'
                           'end)\n')
        else:
            lua.write_text('local done = false\n'
                           'mp.register_event("start-file", function()\n'
                           '    if done then return end\n'
                           '    done = true\n'
                           f'    mp.commandv("loadfile", "{target}")\n'
                           'end)\n')
        (mpv / "mpv.conf").write_text(f"[blik-stray]\nosc=no\nscripts-append={lua}\n")
        sock = SCRATCH / "stray.sock"
        sock.unlink(missing_ok=True)
        b = Proc([str(BLIK), "--verbose", "--config", str(config("stray", UOSC_UI + "at_end = \"stay\"\n")),
                  f"--input-ipc-server={sock}", f"--mpv-config={mpv}", "--mpv-profile=blik-stray",
                  str(mix / "b-clip.mkv")], rig.env_for("blik-video-stray", fresh=True))
        ipc = None
        try:
            ipc = Ipc(sock)
            want = target.name if case == "in" else "b-clip.mkv"
            strayed = wait_for(lambda bb=b: bb.lines("blik: video core strayed to "), 10)
            settled_on = wait_for(lambda ip=ipc, w=want: str(ip.get("path") or "").endswith(w)
                                  and str(ip.get("filename") or "") == w
                                  and (ip.get("time-pos") or 0) > 0, 10)
            near = wait_for(lambda ip=ipc: ip.get("playlist/count") == 3, 5)
            loads = [x for x in b.lines("blik: video load ") if want in x]
            if case == "in":
                check("T-353: the core's own load of a file in blik's list moves the list to it, adopted (no "
                      "second open), its neighbours in the core",
                      bool(strayed) and "(in the list)" in strayed[0] and bool(settled_on) and bool(near)
                      and bool(b.lines("blik: video adopted ")) and not loads,
                      f"{strayed}; blik's path {ipc.get('path')}, the core's {ipc.get('filename')}, playlist/count "
                      f"{ipc.get('playlist/count')}; {[x for x in b.out if x.startswith('blik: video ')][:8]}")
            else:
                check("T-353: the core's own load of a file outside blik's list: blik's own file plays again, its "
                      "neighbours in the core" if case == "out" else
                      "T-465: the core's own load of a file outside blik's list after its neighbours went in: "
                      "blik's own file plays again, its neighbours in the core",
                      bool(strayed) and "not in the list" in strayed[0] and bool(settled_on) and bool(near),
                      f"{strayed}; blik's path {ipc.get('path')}, the core's {ipc.get('filename')}, playlist/count "
                      f"{ipc.get('playlist/count')}; {[x for x in b.out if x.startswith('blik: video ')][:8]}")
        finally:
            if ipc:
                ipc.close()
            b.stop()
            sock.unlink(missing_ok=True)


def uosc_part(rig):
    """T-129: uosc's prev / next buttons inside blik (the controller's `[player]` profile shows them). A
    scratch mpv folder whose profile adds uosc the way mpv_tweaking's does (read from mpvtender's plugin
    folder, never the owner's mpv config); each button runs `script-binding uosc/<name>`, sent here over IPC as
    the click would. Then T-353's checks: the core's own load before blik's neighbours (`stray_checks`, no uosc
    needed), and uosc's next at the first `time-pos`."""
    stray_checks(rig)
    if not UOSC.is_dir():
        print(f"NOTE  uosc part skipped, its checks not run: no {UOSC} (T-244)", flush=True)
        return
    mix = make_mix()
    shutil.copy(CLIPS / "h264-1080p60.mkv", mix / "bb-clip.mkv")  # a video next to the video: the bar stays
    mpv = SCRATCH / "mpv-uosc"
    shutil.rmtree(mpv, ignore_errors=True)
    mpv.mkdir(parents=True)
    (mpv / "mpv.conf").write_text(f"[blik-uosc]\nosc=no\nscripts-append={UOSC}\n")
    sock = SCRATCH / "uosc.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("uosc", UOSC_UI + "at_end = \"stay\"\n")),
              f"--input-ipc-server={sock}", f"--mpv-config={mpv}", "--mpv-profile=blik-uosc", str(mix / "b-clip.mkv")],
             rig.env_for("blik-video-uosc", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or -1) > 0, 15)
        pos0 = ipc.get("playlist-pos")
        # the bar (and its buttons) shows on videos only: next to the second clip, back, back to the photo
        for name, want in (("next", "bb-clip.mkv"), ("prev", "b-clip.mkv"), ("prev", "a-photo.jpg")):
            before = ipc.get("playlist-pos")
            # the core's own list (`playlist/count`, forwarded; blik answers `playlist-count` from its list) holds
            # blik's previous and next items before a button: uosc moves in a playlist of more than one entry,
            # else it loads the folder's next file itself (T-353). On testpc the button came before blik's two
            # inserts (0.6.113's run), so the check waits for them, and the wait is in the detail.
            t_in = time.monotonic()
            near_in = wait_for(lambda: ipc.get("playlist/count") == 3, 5)
            near_ms = (time.monotonic() - t_in) * 1000
            n0 = len(b.out)
            ipc.cmd("script-binding", f"uosc/{name}")
            moved = wait_for(lambda w=want: str(ipc.get("path") or "").endswith(w), 5)
            # T-280: on a FAIL, blik's own lines since the click and whether its window painted
            check(f"uosc's {name} moves blik's list (to {want})", near_in and moved,
                  f"the core's playlist/count 3 {'after' if near_in else 'NOT within'} {near_ms:.0f} ms; "
                  f"playlist-pos {before} -> {ipc.get('playlist-pos')}, blik's path {ipc.get('path')}, "
                  f"the core's filename {ipc.get('filename')}; "
                  f"{[x for x in b.out[n0:] if 'video load' in x or 'core moved' in x][:4]}; {painting(b, n0)}")
            if not moved:
                break
            if want.endswith(".mkv"):
                wait_for(lambda: (ipc.get("time-pos") or -1) > 0, 10)
        check("uosc: the list started on the clip", pos0 == 1,
              f"{pos0} {[x for x in b.out if 'video load' in x or 'core moved' in x]}")
    finally:
        if ipc:
            ipc.close()
        b.stop()
    # T-353: uosc's next at the first `time-pos`, before blik's neighbours may be in the core: with one entry
    # uosc loads the folder's next file itself, and blik's list must follow it (`core strayed`), as it follows a
    # move in the core's playlist (`core moved`); fresh starts, so the race is taken both ways
    took = []
    for k in range(4):
        b = Proc([str(BLIK), "--verbose", "--config", str(config("uosc", UOSC_UI + "at_end = \"stay\"\n")),
                  f"--input-ipc-server={sock}", f"--mpv-config={mpv}", "--mpv-profile=blik-uosc",
                  str(mix / "b-clip.mkv")], rig.env_for("blik-video-uosc", fresh=True))
        ipc = None
        try:
            ipc = Ipc(sock)
            first = wait_for(lambda ip=ipc: (ip.get("time-pos") or -1) > 0, 15)
            count = ipc.get("playlist/count")
            ipc.cmd("script-binding", "uosc/next")
            moved = wait_for(lambda ip=ipc: str(ip.get("path") or "").endswith("bb-clip.mkv")
                             and str(ip.get("filename") or "") == "bb-clip.mkv", 5)
            near = wait_for(lambda ip=ipc: ip.get("playlist/count") == 3, 5)
            way = ("strayed" if any("video core strayed" in x for x in b.out)
                   else "moved" if any("video core moved" in x for x in b.out) else "neither")
            took.append(way)
            check(f"T-353: uosc's next at the first time-pos moves blik's list too (start {k + 1}: the core held "
                  f"{count} entries, blik {way})",
                  bool(first) and bool(moved) and bool(near) and way != "neither",
                  f"blik's path {ipc.get('path')}, the core's filename {ipc.get('filename')}, playlist/count "
                  f"{ipc.get('playlist/count')}; {[x for x in b.out if 'video ' in x and ('load' in x or 'core' in x or 'adopted' in x)][:6]}")
        finally:
            if ipc:
                ipc.close()
            b.stop()
            sock.unlink(missing_ok=True)
    print(f"  note: T-353's four starts: {took}", flush=True)


GREY_BG = '\n[colors]\nbackground = "#808080"\ngrid_background = "#808080"\npanel_background = "#808080"\n'


def bar_rows(drv, x, y, w, h, scan=40):
    """The bottom progress bar inside the window region (x, y, w, h): the region's lowest `scan` rows grabbed,
    the bar's bottom row found as the lowest row whose white run from the left edge is 3 px or longer; then
    (white run, rows) with rows = [the row 3 above it, 2 above, 1 above, the bottom row] as lists of RGB
    tuples. (0, []) when no row has such a run."""
    top = max(y, y + h - scan)
    rows_h = y + h - top
    raw = pixels(drv, x, top, w, rows_h)

    def row(r):
        return [tuple(raw[(r * w + c) * 3:(r * w + c) * 3 + 3]) for c in range(w)]

    def white_run(px):
        n = 0
        while n < len(px) and min(px[n]) >= 200:
            n += 1
        return n

    for r in range(rows_h - 1, 2, -1):
        bottom = row(r)
        run = white_run(bottom)
        if run >= 3:
            return run, [row(r - 3), row(r - 2), row(r - 1), bottom]
    return 0, []


def bar_look(run, rows, w, above_grey):
    """D-369's look in four rows: the bottom two white up to the run's end and dark past it, the row above
    them dark across (the track one pixel taller than the fill), and with `above_grey` the row above that
    the grey background (the track no taller). Returns (ok, detail)."""
    if not rows or w <= 0:
        return False, "no bar found"
    dark = lambda p: max(p) <= 45  # black at 90 % over anything
    white = lambda p: min(p) >= 200
    grey = lambda p: all(abs(c - 128) <= 30 for c in p)
    cols_fill = range(1, max(1, run - 2), 5)
    cols_past = range(min(w, run + 4), w - 2, 5)
    cols_all = range(1, w - 2, 5)
    fill_ok = all(white(rows[2][c]) and white(rows[3][c]) for c in cols_fill)
    past = [rows[3][c] for c in cols_past]
    past_ok = len(past) >= 4 and sum(dark(p) for p in past) >= 0.95 * len(past)
    top = [rows[1][c] for c in cols_all]
    top_ok = sum(dark(p) for p in top) >= 0.95 * len(top)
    above = [rows[0][c] for c in cols_all]
    above_ok = not above_grey or sum(grey(p) for p in above) >= 0.95 * len(above)
    detail = (f"fill {run}/{w} px white {fill_ok}, past it dark {past_ok} ({sum(dark(p) for p in past)}/{len(past)}),"
              f" the row above the fill dark {top_ok}, the row above the track grey {above_ok}"
              f" (samples {rows[3][min(w - 1, run + 6)]}, {rows[1][w // 2]}, {rows[0][w // 2]})")
    return fill_ok and past_ok and top_ok and above_ok, detail


def tile_box(wx, wy, r):
    """A tile's fractional rect (blik's points) as whole screen pixels that hold all of it: the top-left
    floored, the bottom-right ceiled. Truncating x, y, w and h apart lost the tile's last pixel row, where the
    bar's bottom row is (the first testpc run of `progressbar`)."""
    x0, y0 = math.floor(wx + r[0]), math.floor(wy + r[1])
    return x0, y0, math.ceil(wx + r[0] + r[2]) - x0, math.ceil(wy + r[1] + r[3]) - y0


def edge_profile(drv, box, win):
    """The colours down one column 5 px in from the box's left edge, from 6 rows above the box's bottom to 3
    below it (clamped to the window `win`), each as `dy:(r,g,b)` with dy 0 the box's last row: where a bar
    sits against the box, for a FAIL's detail."""
    x = box[0] + 5
    bottom = box[1] + box[3] - 1
    lo, hi = bottom - 6, min(bottom + 3, win[1] + win[3] - 1)
    raw = pixels(drv, x, lo, 1, hi - lo + 1)
    return " ".join(f"{y - bottom}:{tuple(raw[(y - lo) * 3:(y - lo) * 3 + 3])}" for y in range(lo, hi + 1))


def progressbar_part(rig):
    """T-370 (D-369, DESIGN 41): one progress bar on pictures and videos, a white fill from the left over a dark
    track one pixel taller, read from the screen at the bottom edge. A grey background (`[colors]`) and grey
    pictures, so the bottom edge is grey wherever the picture letterboxes. The single view in a slideshow of a
    picture and a video (`--image-display-duration`): the picture's bar (blik's), then the video's (uosc's,
    `timeline_style=bar` set by blik), paused at half its time. The cores' `script-opts`: blik's entry with no
    uosc.conf, none when the mpv folder's uosc.conf names `timeline_style`, the user's value from an mpv.conf
    `script-opts-append`. Then a tiles window: a picture view tile's bar, and a plain video tile's HDR curve."""
    drv = rig.driver_env()
    folder = SCRATCH / "progressbar"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    grey = [folder / "g1.png", folder / "g2.png"]
    for g in grey:
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i", "color=c=0x808080:s=800x600",
                        "-frames:v", "1", str(g)], check=True, stdin=subprocess.DEVNULL)
    clip = folder / "v.mkv"
    sound_clip(clip, "1280x720", secs=20)
    cfg = str(config("progressbar", UOSC_UI + 'at_end = "stay"\n' + GREY_BG))
    has_uosc = UOSC.is_dir()
    mpv = folder / "mpv-uosc"
    mpv.mkdir()
    (mpv / "mpv.conf").write_text(f"[blik-uosc]\nosc=no\nscripts-append={UOSC}\n" if has_uosc else "")
    sock = folder / "pb.sock"

    def fill_between(lo, hi, box, timeout):
        """bar_rows of `box` once the white run is between lo and hi of its width; the last read either way."""
        got = []

        def ok():
            got[:] = [bar_rows(drv, *box)]
            return lo * box[2] <= got[0][0] <= hi * box[2]
        wait_for(ok, timeout, 0.05)
        return got[0] if got else (0, [])

    # ---- the single view: a slideshow of a picture and a video ----
    b = Proc([str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={sock}", f"--mpv-config={mpv}",
              *(["--mpv-profile=blik-uosc"] if has_uosc else []), "--image-display-duration=4", str(grey[0]),
              str(clip)], rig.env_for("blik-video-progressbar", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        wait_for(lambda: b.lines("blik: first-paint"), 15)
        box = mapped_rect(drv, b.proc.pid, 10)
        if box is None:
            check("progressbar: blik's window mapped", False)
            return
        run, rows = fill_between(0.25, 0.8, box, 6)
        ok, detail = bar_look(run, rows, box[2], True)
        check("progressbar: a picture's slideshow bar is a white fill over a dark track one pixel taller", ok, detail)
        if has_uosc:
            on_clip = wait_for(lambda: ipc.get("playlist-pos") == 1 and (ipc.get("time-pos") or -1) > 0, 15)
            ipc.cmd("set", "pause", "yes")
            ipc.cmd("seek", "50", "absolute-percent")
            run, rows = fill_between(0.4, 0.6, box, 5)
            ok, detail = bar_look(run, rows, box[2], False)
            check("progressbar: the slideshow's video then shows uosc's bar in the same look, half filled at half its"
                  " time", on_clip and ok, detail)
        else:
            print(f"NOTE  progressbar: the video bars skipped, their checks not run: no {UOSC} (T-244)", flush=True)
        opts = ipc.get("script-opts") or {}
        check("progressbar: blik's cores tell uosc timeline_style=bar", opts.get("uosc-timeline_style") == "bar", opts)
    finally:
        if ipc:
            ipc.close()
        b.stop()
        sock.unlink(missing_ok=True)

    # ---- the user's own style wins: a uosc.conf, an mpv.conf script-opts-append ----
    # D-384 (T-404): the same two starts read the HDR curve, hable without an mpv.conf, the user's line with one
    for name, files, want, curve in (
            ("uosc.conf", {"script-opts/uosc.conf": "timeline_style=line\n"}, None, "hable"),
            ("mpv.conf", {"mpv.conf": "script-opts-append=uosc-timeline_style=line\ntone-mapping=bt.2390\n"}, "line",
             "bt.2390")):
        d = folder / f"mpv-{name}"
        for rel, text in files.items():
            (d / rel).parent.mkdir(parents=True, exist_ok=True)
            (d / rel).write_text(text)
        b = Proc([str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={sock}", f"--mpv-config={d}",
                  str(clip)], rig.env_for("blik-video-progressbar", fresh=True))
        ipc = None
        try:
            ipc = Ipc(sock)
            up = wait_for(lambda ip=ipc: (ip.get("time-pos") or -1) > 0, 15)
            opts = ipc.get("script-opts") or {}
            check(f"progressbar: with a {name} naming timeline_style the user's style stays "
                  f"({'no blik entry' if want is None else want})", up and opts.get("uosc-timeline_style") == want, opts)
            tm = ipc.get("tone-mapping")
            check(f"progressbar: with a {name} the cores tone-map HDR with {curve} "
                  f"({'blik' if curve == 'hable' else 'the mpv.conf line'}, D-384)", up and tm == curve, tm)
        finally:
            if ipc:
                ipc.close()
            b.stop()
            sock.unlink(missing_ok=True)

    # ---- tiles: a picture view tile and a plain video tile ----
    win = folder / "w.sock"
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}", f"--mpv-config={mpv}",
              *(["--mpv-profile=blik-uosc"] if has_uosc else [])], rig.env_for("blik-video-progressbar", fresh=True))
    helpers, ipcs = [], []
    try:
        ipcs.append(Ipc(win, timeout=10))
        t1 = folder / "t1.sock"
        helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, f"--input-ipc-server={t1}", str(clip)],
                            rig.env_for("blik-video-progressbar")))
        wait_for(lambda: len(tile_rects(w)[2]) == 1, 20)
        helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--config", cfg,
                             f"--input-ipc-server={folder / 't2.sock'}", "--image-display-duration=4",
                             *[str(g) for g in grey]], rig.env_for("blik-video-progressbar")))
        up = wait_for(lambda: len(tile_rects(w)[2]) == 2, 20)
        own = Ipc(t1, timeout=10)
        ipcs.append(own)
        tm = own.get("tone-mapping")
        check("progressbar: a plain video tile's core tone-maps HDR with hable (D-384)", tm == "hable", tm)
        win_rect = mapped_rect(drv, w.proc.pid, 10) or (0, 0, 0, 0)
        wx, wy = win_rect[0], win_rect[1]
        rects = tile_rects(w)[2]
        if not (up and len(rects) == 2):
            check("progressbar: the tiles window with a video tile and a picture tile", False, rects)
            return
        box = tile_box(wx, wy, rects[1])
        run, rows = fill_between(0.25, 0.8, box, 6)
        ok, detail = bar_look(run, rows, box[2], True)
        check("progressbar: a picture tile's slideshow bar in the same look", ok,
              detail if ok else f"{detail}; tile {rects[1]}, window {win_rect}, edge {edge_profile(drv, box, win_rect)}")
    finally:
        for i in ipcs:
            i.close()
        w.stop()
        for h in helpers:
            h.stop()


def cc0_part(rig):
    """T-127 (D-189): every clip of a public-videos set plays in blik, a seek to 10 s lands, and the grid makes
    a frame of each. Only by name (PARTS=cc0; VIDEO_SET=public-videos-1 the default): the set is built on
    demand. Drops and CPU are printed, not judged - those are bench_kit's run. VIDEO_SET=public-videos-2 adds
    T-131's checks: the chapters, the second audio track and the SRT and VobSub tracks libmpv sees."""
    name = os.environ.get("VIDEO_SET", "public-videos-1")
    try:
        folder = bench_sets.stage(name, STAGE)
    except FileNotFoundError:
        folder = bench_sets.SETS / name
    clips = sorted(p for p in folder.iterdir() if p.suffix in (".webm", ".mp4", ".mkv")) if folder.is_dir() else []
    check(f"{folder.name} holds clips", bool(clips), str(folder))
    conf = config("cc0")
    for clip in clips:
        sock = SCRATCH / "cc0.sock"
        sock.unlink(missing_ok=True)
        b = Proc([str(BLIK), "--verbose", "--config", str(conf), f"--input-ipc-server={sock}", "--single",
                  str(clip)], rig.env_for("blik-video-cc0", fresh=True))
        ipc = None
        try:
            ipc = Ipc(sock)
            plays = wait_for(lambda c=ipc: (c.get("time-pos") or 0) > 1.0, 15)
            d0 = (ipc.get("frame-drop-count") or 0) + (ipc.get("vo-delayed-frame-count") or 0)
            hold(3.0, "measured: 3 s of the clip playing, its drops")
            d1 = (ipc.get("frame-drop-count") or 0) + (ipc.get("vo-delayed-frame-count") or 0)
            info = (f"{ipc.get('video-codec')} {ipc.get('width')}x{ipc.get('height')} "
                    f"{ipc.get('container-fps') or 0:.2f} fps, hwdec {ipc.get('hwdec-current')}, "
                    f"{d1 - d0} dropped + delayed in 3 s")
            check(f"{clip.name} plays", plays, info)
            # T-131: the media-server variants carry what their names say, as libmpv reads them
            tracks = ipc.get("track-list") or []
            kinds = [(x.get("type"), x.get("codec")) for x in tracks]
            want = {"-chapters.mkv": lambda: ipc.get("chapters") == 3,
                    "-2audio.mkv": lambda: sum(k == "audio" for k, _ in kinds) == 2,
                    "-srt.mkv": lambda: ("sub", "subrip") in kinds,
                    "-dvdsub.mkv": lambda: ("sub", "dvd_subtitle") in kinds}
            for tail, ok in want.items():
                if clip.name.endswith(tail):
                    check(f"{clip.name}: libmpv sees its {tail[1:-4]}", ok(),
                          f"chapters {ipc.get('chapters')}, tracks {kinds}")
            ipc.cmd("seek", 10, "absolute")
            t = time.monotonic()
            landed = wait_for(lambda c=ipc: 10.0 <= (c.get("time-pos") or 0) < 12.0, 5)
            check(f"{clip.name}: a seek to 10 s lands", landed, f"{(time.monotonic() - t) * 1000:.0f} ms")
        finally:
            if ipc:
                ipc.close()
            b.stop()
        errs = [x for x in b.out if "panicked" in x or "video render:" in x]
        check(f"{clip.name}: no panic and no render error", not errs, errs[-3:])
    b = Proc([str(BLIK), "--verbose", "--grid", "--config", str(config("cc0grid")), str(folder)],
             rig.env_for("blik-video-cc0grid", fresh=True))
    try:
        wait_for(lambda: len(b.lines("blik: video thumb ")) >= len(clips), 60)
        rows = b.lines("blik: video thumb ")
        failed = [x for x in rows if " failed: " in x]
        ms = sorted(float(x.split()[3]) for x in rows if " failed: " not in x)
        check(f"the grid makes a frame of each of the {len(clips)} clips", len(rows) == len(clips) and not failed,
              failed[:2] or f"median {ms[len(ms) // 2] if ms else 0:.0f} ms, max {ms[-1] if ms else 0:.0f} ms")
    finally:
        b.stop()


def probe(path, *args):
    """One ffprobe answer for `path`, as text (one value a line)."""
    r = subprocess.run(["ffprobe", "-v", "error", *args, "-of", "default=nw=1:nk=1", str(path)],
                       capture_output=True, text=True, check=False)
    return r.stdout.strip()


def rgb_frame(*args):
    """RGB bytes of one picture through ffmpeg; `args` are its input side and filters."""
    r = subprocess.run(["ffmpeg", "-v", "error", "-nostdin", *args, "-frames:v", "1", "-f", "rawvideo",
                        "-pix_fmt", "rgb24", "-"], capture_output=True, check=False)
    return r.stdout


def rotated_part(rig, kb):
    """Phone clips carry a rotation flag: the grid and the contact sheet show them turned and stay up
    (libmpv 0.41's software renderer asserts on a 90-degree flag: `mp_image_crop` in mp_image.c)."""
    folder = SCRATCH / "rotated"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for deg in (90, 180, 270):
        # ffmpeg's flag is counter-clockwise; the name says the clockwise turn, as blik's r writes it
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-n", "-display_rotation:v:0", str((360 - deg) % 360),
                        "-i", str(CLIPS / "h264-1080p60.mkv"), "-t", "4", "-map", "0", "-c", "copy",
                        str(folder / f"rot{deg}.mkv")], check=True)
    b = Proc([str(BLIK), "--verbose", "--grid", "--config", str(config("rotated")), str(folder)],
             rig.env_for("blik-video-grid", fresh=True))
    try:
        got = wait_for(lambda: len(b.lines("blik: video thumb ")) >= 3 or b.proc.poll() is not None, 30)
        hold(0.5, "measured: 0.5 s after the thumbs in which the grid must not abort (D-198)")
        rows = b.lines("blik: video thumb ")
        dims = [m.group(1, 2) for x in rows if (m := re.search(r" (\d+)x(\d+) level", x))]
        check("the grid stays up on clips flagged 90 / 180 / 270 and makes a frame of each",
              got and b.proc.poll() is None and len(dims) == 3, (b.proc.poll(), rows, b.out[-2:]))
        tall = sorted(int(w) < int(h) for w, h in dims)
        check("the 90 and 270 frames stand upright (taller than wide), the 180 one wide",
              tall == [False, True, True], dims)
    finally:
        b.stop()
    # alt+x r on the 90 clip turns from the file's own flag: ffprobe 180 (or -180); the name says the
    # turn pressed (T-134)
    drv = rig.driver_env()
    sock = SCRATCH / "blik.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("rotated", "\n[video]\nat_end = \"stay\"\n")),
              f"--input-ipc-server={sock}", str(folder / "rot90.mkv")], rig.env_for("blik-video", fresh=True))
    try:
        Ipc(sock)
        wait_for(lambda: b.lines("blik: video load "), 10)
        for k in ("alt+x", "r"):
            if not has_focus(drv, b):
                raise RuntimeError(f"blik is not focused - {k} not sent")
            n0 = len(b.out)
            kb.tap(k)
            key_taken(b, n0, 1.2)
        wait_for(lambda: any(" made " in x or " failed: " in x or " refused: " in x
                             for x in b.lines("blik: video tool rotate")), 30)
        made = folder / "rot90-rot-right.mkv"
        rot = probe(made, "-select_streams", "v:0", "-show_entries", "stream_side_data=rotation")
        check("r on a clip flagged 90 writes -rot-right, turned from the file's own flag: ffprobe 180",
              made.exists() and rot.lstrip("-") == "180", (b.lines("blik: video tool rotate"), rot))
    finally:
        b.stop()
        sock.unlink(missing_ok=True)
    out = folder / "sheets"
    r = subprocess.run([str(BLIK), "sheet", "-o", str(out), *(str(folder / f"rot{d}.mkv") for d in (90, 180, 270))],
                       env=rig.env_for("blik-video", fresh=True), capture_output=True, text=True,
                       stdin=subprocess.DEVNULL, timeout=120)
    sizes = [probe(out / f"rot{d}-sheet.jpg", "-show_entries", "stream=width,height").split() for d in (90, 180, 270)]
    check("blik sheet on the turned clips: 3 sheets, the 90 / 270 ones of upright frames (taller pages)",
          r.returncode == 0 and all(sizes) and int(sizes[0][1]) > int(sizes[1][1])
          and sizes[0] == sizes[2], (r.returncode, r.stdout.strip(), r.stderr.strip()[-200:], sizes))


def tools_part(rig, kb):
    """D-197: alt+x on a video opens the tools chooser; each tool's file is checked with ffprobe, the
    contact sheet against ffmpeg's own frames; a taken name refuses, `u` trashes the last file; `blik
    sheet VIDEO` on the command line."""
    drv = rig.driver_env()
    for clip in ("h264-1080p60", "hevc-1080p60", "av1-1080p60"):
        work = SCRATCH / "tools" / clip
        shutil.rmtree(work, ignore_errors=True)
        work.mkdir(parents=True)
        src = work / "clip.mkv"
        shutil.copy(CLIPS / f"{clip}.mkv", src)
        sock = SCRATCH / "blik.sock"
        sock.unlink(missing_ok=True)
        b = Proc([str(BLIK), "--verbose", "--config", str(config("tools", "\n[video]\nat_end = \"stay\"\n")),
                  f"--input-ipc-server={sock}", str(src)], rig.env_for("blik-video", fresh=True))
        try:
            ipc = Ipc(sock)
            wait_for(lambda: b.lines("blik: video load "), 10)
            wait_for(lambda: (ipc.get("time-pos") or 0) > 0.2, 10)
            ipc.cmd("set_property", "pause", True)

            def tap(k, settle=0.4):
                if not has_focus(drv, b):
                    raise RuntimeError(f"blik is not focused - {k} not sent")
                n0 = len(b.out)
                kb.tap(k)
                key_taken(b, n0, settle * 3)

            def tool(key, wait=90, during=None):
                """alt+x then `key`: the file the tool made, or the line that says why not; `during(n)` runs
                once the key is taken, `n` the lines said before it."""
                n = len(b.lines("blik: video tool "))
                tap("alt+x")
                tap(key)
                if during:
                    during(n)
                ok = wait_for(lambda: any(" made " in x or " failed: " in x or " refused: " in x
                                          for x in b.lines("blik: video tool ")[n:]), wait)
                done = [x for x in b.lines("blik: video tool ")[n:]
                        if " made " in x or " failed: " in x or " refused: " in x]
                if not ok or not done:
                    return None, "no answer"
                line = done[-1]
                return (Path(line.split(" made ", 1)[1]), line) if " made " in line else (None, line)

            # before A-B: the chooser opens, c refuses with the reason, Esc closes it
            _, line = tool("c", wait=5)
            check(f"{clip}: c without A-B refuses with a line", "refused: set A and B" in line, line)
            n = len(b.lines("blik: video tools "))
            tap("alt+x")
            tap("Escape")
            closed = wait_for(lambda: b.lines("blik: video tools ")[n:]
                              == ["blik: video tools chooser up", "blik: video tools cancelled"], 1.2)
            check(f"{clip}: Esc closes the chooser, blik stays up", closed and b.proc.poll() is None,
                  b.lines("blik: video tools ")[n:])

            ipc.cmd("set_property", "ab-loop-a", 2.0)
            ipc.cmd("set_property", "ab-loop-b", 5.0)
            check(f"{clip}: A-B set over IPC (2 s, 5 s)",
                  wait_for(lambda: (ipc.get("ab-loop-a"), ipc.get("ab-loop-b")) == (2, 5), 0.9),
                  (ipc.get("ab-loop-a"), ipc.get("ab-loop-b")))

            def duration(p):
                try:
                    return float(probe(p, "-show_entries", "format=duration"))
                except ValueError:
                    return None

            out, line = tool("c")
            d = out and duration(out)
            # the S22 clips have a keyframe every 2 s, so the one at A: 180 frames at 60 fps (ffmpeg's own
            # seek alone would start the H.264 / HEVC copies at 0, D-197)
            frames = out and probe(out, "-select_streams", "v:0", "-count_packets", "-show_entries",
                                   "stream=nb_read_packets")
            check(f"{clip}: c cuts A-B fast: 3 s or a little more, from the keyframe at A (180 frames +3)",
                  d is not None and 2.95 <= d <= 3.2 and out.suffix == ".mkv" and frames
                  and 180 <= int(frames) <= 183, (line, d, frames))
            out, line = tool("shift+c")
            d = out and duration(out)
            check(f"{clip}: C cuts A-B exact: within 0.1 s of 3.0 s, H.264 in an MP4",
                  d is not None and abs(d - 3.0) <= 0.1 and out.suffix == ".mp4"
                  and probe(out, "-select_streams", "v:0", "-show_entries", "stream=codec_name") == "h264",
                  (line, d))
            for key, ext in (("w", ".webp"), ("g", ".gif")):
                out, line = tool(key)
                frames = out and probe(out, "-count_frames", "-select_streams", "v:0",
                                       "-show_entries", "stream=nb_read_frames")
                size = out and probe(out, "-select_streams", "v:0", "-show_entries", "stream=width,height")
                wh = [int(x) for x in size.split()] if size else []
                check(f"{clip}: {key} makes the A-B range a {ext}: 45 frames (+-1), long side at most 640",
                      out is not None and out.suffix == ext and frames and abs(int(frames) - 45) <= 1
                      and wh and max(wh) <= 640, (line, frames, wh))
            for key, want, name in (("r", "-90", "clip-rot-right.mkv"), ("shift+r", "90", "clip-rot-left.mkv")):
                out, line = tool(key)
                rot = out and probe(out, "-select_streams", "v:0", "-show_entries", "stream_side_data=rotation")
                check(f"{clip}: {key} turns the rotation flag 90 degrees (ffprobe {want}) into {name}",
                      out is not None and rot == want and out.name == name, (line, rot))
            types = probe(src, "-show_entries", "stream=codec_type").split()
            codecs = probe(src, "-show_entries", "stream=codec_name").split()
            out, line = tool("m")
            check(f"{clip}: m remuxes the MKV into an MP4 with the same video and audio",
                  out is not None and out.suffix == ".mp4"
                  and probe(out, "-show_entries", "stream=codec_name").split() == codecs, (line, codecs))
            out, line = tool("a")
            check(f"{clip}: a makes a copy without audio",
                  out is not None and "audio" in types
                  and probe(out, "-show_entries", "stream=codec_type").split() == ["video"], line)

            n_pct = len(b.lines("blik: video tool sheet at "))
            out, line = tool("s", wait=120)
            steps = b.lines("blik: video tool sheet at ")[n_pct:]
            check(f"{clip}: s says each of its 16 frames (T-133), the last at 100 %",
                  len(steps) == 16 and steps[-1].endswith(" 100 %"), steps[-3:])
            ok = out is not None and out.exists()
            diffs = []
            if ok:
                # blik's layout for 1920x1080 frames: 4 a row, 256 x 144 boxes, pad 16, a 26 px label
                dur = float(probe(src, "-show_entries", "format=duration"))
                times = [dur * (i + 0.5) / 16 for i in range(16)]
                # T-397: ffmpeg's 16 frames 4 at a time, and the sheet decoded once and cut here (it was 16
                # ffmpeg runs each, 32 a clip)
                with ThreadPoolExecutor(4) as pool:
                    ref = list(pool.map(lambda t: rgb_frame("-ss", f"{t:.3f}", "-i", str(src), "-vf",
                                                            "scale=256:144:in_color_matrix=bt709:flags=area"),
                                        times))
                sw = int(probe(out, "-select_streams", "v:0", "-show_entries", "stream=width"))
                whole = rgb_frame("-i", str(out))
                for i in range(16):
                    x, y = 16 + (i % 4) * 272, 16 + (i // 4) * 186
                    cell = b"".join(whole[((y + row) * sw + x) * 3:((y + row) * sw + x + 256) * 3]
                                    for row in range(144))
                    other = ref[i + 1] if i < 15 else ref[i - 1]
                    diffs.append((round(differ(cell, ref[i]), 1), round(differ(cell, other), 1)))
            near = [d for d, o in diffs if d < 12 and d < o]
            check(f"{clip}: s makes a 16-frame sheet, each cell close to ffmpeg's frame at its time "
                  "(nearer than to the next frame's)", ok and len(near) == 16,
                  (line, diffs if len(near) != 16 else f"worst {max(d for d, _ in diffs)}"))

            _, line = tool("c", wait=10)
            check(f"{clip}: a second c refuses (the name is taken)", "exists - not written over" in line, line)
            sheet = out
            n = len(b.lines("blik: undo"))
            tap("u")
            wait_for(lambda: len(b.lines("blik: undo")) > n, 5)
            check(f"{clip}: u trashes the last file made (the sheet)",
                  sheet is not None and not sheet.exists() and b.lines("blik: undo")[n:],
                  b.lines("blik: undo")[n:])
            if clip == "h264-1080p60":
                # T-133: an 18 s range as WebP and GIF: the share done about twice a second (WebP's
                # frames into its encoder, the GIF's frames read then encoded), rising, before the
                # file is made; the status line carries it (and the bar on its plate)
                ipc.cmd("set_property", "ab-loop-a", 2.0)
                ipc.cmd("set_property", "ab-loop-b", 20.0)
                wait_for(lambda: (ipc.get("ab-loop-a"), ipc.get("ab-loop-b")) == (2, 20), 0.9)
                # the bar on the status plate (D-200): accent-blue pixels along the bottom left while
                # w runs, none once its line says "made" (the video stays paused: the same frame)
                wx, wy, ww, wh = window_rect(drv, b.proc.pid)
                region = (wx, wy + wh - 48, min(ww, 1000), 48)
                running = []

                def accent_px():
                    px = pixels(drv, *region)
                    return sum(1 for i in range(0, len(px) - 2, 3)
                               if abs(px[i] - 0x54) <= 16 and abs(px[i + 1] - 0xa0) <= 16
                               and abs(px[i + 2] - 0xf0) <= 16)

                def bar(n):
                    wait_for(lambda: any(" webp at " in x and 10 <= int(x.rsplit(" at ", 1)[1].split()[0]) <= 80
                                         for x in b.lines("blik: video tool ")[n:]), 30)
                    running.append(wait_for(lambda: (c := accent_px()) >= 60 and c, 0.3) or accent_px())

                for key, name in (("w", "webp"), ("g", "gif")):
                    n = len(b.lines("blik: video tool "))
                    made, line = tool(key, wait=180, during=bar if key == "w" else None)
                    if key == "w":
                        wait_for(lambda: accent_px() <= running[0] // 10, 0.9)
                        after = accent_px()
                        check(f"{clip}: the bar shows on the status plate while w runs, gone after",
                              running[0] >= 60 and after <= running[0] // 10, (running[0], after))
                    said = b.lines("blik: video tool ")[n:]
                    pct = [int(x.rsplit(" at ", 1)[1].split()[0]) for x in said if f" {name} at " in x]
                    at_made = next((i for i, x in enumerate(said) if " made " in x), -1)
                    last_pct = max((i for i, x in enumerate(said) if f" {name} at " in x), default=-1)
                    check(f"{clip}: {key} over 18 s reports its progress: 3 or more rising steps, the last "
                          ">= 90 %, before the file is made", made is not None and len(pct) >= 3
                          and pct == sorted(pct) and pct[-1] >= 90 and -1 < last_pct < at_made,
                          (line, len(pct), pct[:3], pct[-3:]))
                    if made:
                        made.unlink()
                # T-575: q while a video is made waits and says so; q again stops ffmpeg, and nothing of it stays
                before = sorted(p.name for p in work.iterdir())
                n = len(b.lines("blik: video tool "))
                tap("alt+x")
                tap("w")
                wait_for(lambda: any(" webp at " in x for x in b.lines("blik: video tool ")[n:]), 30)
                hidden = [p.name for p in work.iterdir() if p.name.startswith(".blik-")]
                kb.tap("q")
                waits = "blik: alert blik closes when the video is done; quit again to stop it"
                said = wait_for(lambda: b.lines(waits), 2) and b.proc.poll() is None
                kb.tap("q")
                ended = wait_for(lambda: b.proc.poll() is not None, 5)
                after = sorted(p.name for p in work.iterdir())
                check(f"{clip}: q while w runs waits, a second q ends blik, no half video stays",
                      said and ended and len(hidden) == 1 and after == before, (bool(said), ended, hidden, after))
        finally:
            b.stop()
            sock.unlink(missing_ok=True)
    # the command line (T-120): `blik sheet VIDEO -o DIR`, never over a file
    work = SCRATCH / "tools" / "cli"
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    env = rig.env_for("blik-video", fresh=True)
    argv = [str(BLIK), "sheet", "-o", str(work), str(CLIPS / "h264-1080p60.mkv")]
    r = subprocess.run(argv, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=120)
    made = work / "h264-1080p60-sheet.jpg"
    size = probe(made, "-show_entries", "stream=width,height").split()
    check("blik sheet VIDEO -o DIR writes the 16-frame sheet", r.returncode == 0 and made.exists()
          and size == ["1104", "760"] and "16 frames" in r.stdout, (r.returncode, r.stdout.strip(), size))
    r = subprocess.run(argv, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=120)
    check("blik sheet VIDEO again refuses (exit 1, not written over)", r.returncode == 1
          and "not written over" in r.stderr, (r.returncode, r.stderr.strip()))
    r = subprocess.run([*argv[:-1], "--every", "5", str(CLIPS / "h264-1080p60.mkv")], env=env, capture_output=True,
                       text=True, stdin=subprocess.DEVNULL, timeout=120)
    check("--every 5 on a taken name still refuses; its usage parses", r.returncode == 1, r.stderr.strip())
    made.unlink()
    r = subprocess.run([*argv[:-1], "--every", "5", str(CLIPS / "h264-1080p60.mkv")], env=env, capture_output=True,
                       text=True, stdin=subprocess.DEVNULL, timeout=120)
    check("blik sheet --every 5 on a 30 s clip: 6 frames", r.returncode == 0 and "(6 frames)" in r.stdout,
          r.stdout.strip())


# T-155 (D-208): a 3 s clip in each older container ffmpeg writes (dv and mxf take PAL sizes); the avi
# stands for the containers blik listed before, whose turned copy came out unturned
CONTAINERS = (
    ("rmvb", "320x240", ["-c:v", "rv20", "-b:v", "500k", "-c:a", "ac3", "-f", "rm"]),
    ("rm", "320x240", ["-c:v", "rv10", "-b:v", "500k", "-c:a", "ac3", "-f", "rm"]),
    ("asf", "320x240", ["-c:v", "wmv2", "-c:a", "wmav2", "-f", "asf"]),
    ("divx", "320x240", ["-c:v", "mpeg4", "-vtag", "DX50", "-c:a", "libmp3lame", "-f", "avi"]),
    ("vob", "320x240", ["-c:v", "mpeg2video", "-c:a", "mp2", "-f", "vob"]),
    ("ogm", "320x240", ["-c:v", "libtheora", "-c:a", "libvorbis", "-f", "ogg"]),
    ("dv", "720x576", ["-c:v", "dvvideo", "-pix_fmt", "yuv420p", "-c:a", "pcm_s16le", "-ac", "2", "-f", "dv"]),
    ("mxf", "720x576", ["-c:v", "mpeg2video", "-pix_fmt", "yuv422p", "-b:v", "20M", "-c:a", "pcm_s16le",
                        "-f", "mxf"]),
    ("avi", "320x240", ["-c:v", "mpeg4", "-c:a", "libmp3lame", "-f", "avi"]),
)


def tile_rects(b):
    """The last `blik: tiles N LAYOUT focus K[ filled]: x,y,w,h ...` line: (focus, filled, rects)."""
    lines = [x for x in b.lines("blik: tiles ") if " focus " in x]
    if not lines:
        return None, False, []
    m = re.match(r"blik: tiles \d+ \w+ focus (\d+)( filled)?: (.*)$", lines[-1])
    rects = [tuple(float(v) for v in r.split(",")) for r in m.group(3).split()]
    return int(m.group(1)), bool(m.group(2)), rects


def tile_lines(b, pattern):
    """blik's verbose lines matching `pattern` (a regular expression from the line's start)."""
    return [x for x in b.out if re.match(pattern, x)]


def tiles_drawn(b):
    """The tiles that drew their first video frame (`blik: tile N first video frame`; T-318: a core hung in
    libmpv's pipewire audio start drew none and its cell stayed black)."""
    return sorted({int(m.group(1)) for x in b.out if (m := re.match(r"blik: tile (\d+) first video frame$", x))})


def tile_clips():
    """The 8 tile clips (h264, hevc, av1 1080p60 in turn, hard links) in a fresh SCRATCH/tiles."""
    folder = SCRATCH / "tiles"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    names = []
    for i, src in enumerate(["h264-1080p60", "hevc-1080p60", "av1-1080p60"] * 3):
        if i == 8:
            break
        n = folder / f"t{i + 1}-{src}.mkv"
        os.link(CLIPS / f"{src}.mkv", n)
        names.append(n)
    return names


def tiles_part(rig, kb, ptr):
    """T-161, D-226: `--tiles` opens the videos as tiles, each its own mpv with its own list (8 files
    over 6 tiles: tiles 1 and 2 play two each), laid out by the grid; every tile plays on a hardware
    decoder with no dropped frame; the sound follows the focus; Tab / alt+arrows / the pointer (T-271)
    / a click move the focus, a double click fills and returns; the window socket answers for the
    focused tile; q closes tiles until the last quits blik. One launch, alone after the other parts
    (SOLO_PARTS): its drops over 10 s and the close's vo and free times are timing bars; the settings
    are tilesettings_part's, beside the others (T-241)."""
    names = tile_clips()
    drv = rig.driver_env()
    sock = SCRATCH / "tiles.sock"
    sock.unlink(missing_ok=True)

    def tap(b, k):
        if not has_focus(drv, b):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)

    def focus_is(b, n):
        return wait_for(lambda: tile_rects(b)[0] == n, 3)

    b = Proc([str(BLIK), "--verbose", "--tiles", "--config", str(config("tiles")),
              f"--input-ipc-server={sock}"] + [str(n) for n in names],
             rig.env_for("blik-video-tiles", fresh=True))
    ipc = None
    try:
        up = wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) >= 6, 15)
        ups = tile_lines(b, r"blik: tile \d+ up")
        check("--tiles with 8 videos opens 6 tiles", up and len(ups) == 6
              and b.lines("blik: tiles open 6 for 8 files"), ups)
        check("every tile draws its first video frame (T-318)",
              wait_for(lambda: len(tiles_drawn(b)) == 6, 15), tiles_drawn(b))
        files = [int(re.search(r"up, (\d+) files", x).group(1)) for x in ups]
        check("the 8 files are dealt as the controller deals: tiles 1 and 2 hold 2, tiles 3-6 hold 1",
              files == [2, 2, 1, 1, 1, 1], files)
        mutes = [x.rsplit(" ", 1)[-1] for x in ups]
        check('tile_sound "focused": only tile 1 starts unmuted', mutes == ["no"] + ["yes"] * 5, mutes)
        has_focus(drv, b)
        x, y, ww, wh = window_rect(drv, b.proc.pid)
        # the first frame lays out for eframe's first window size; the next ones for the window's own
        wait_for(lambda: len(tile_rects(b)[2]) == 6 and max(r[0] + r[2] for r in tile_rects(b)[2]) > ww * 0.9, 5)
        focus, filled, rects = tile_rects(b)
        inside = all(r[0] >= 0 and r[1] >= 0 and r[0] + r[2] <= ww + 1 and r[1] + r[3] <= wh + 1 for r in rects)
        apart = all(a[0] + a[2] <= c[0] + 1 or c[0] + c[2] <= a[0] + 1 or a[1] + a[3] <= c[1] + 1
                    or c[1] + c[3] <= a[1] + 1 for i, a in enumerate(rects) for c in rects[i + 1:])
        rows = sorted({round(r[1]) for r in rects})
        check("the grid lays 6 tiles out 3 x 2, inside the window, none overlapping, 16:9 each",
              focus == 1 and len(rows) == 2 and inside and apart
              and all(abs(r[2] / r[3] - 16 / 9) < 0.02 for r in rects), (rects, ww, wh))
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or 0) > 1.2, 6.0)  # the tiles started together: past 1 s
        # every tile through the window socket (it answers for the focused tile), Tab by Tab
        seen = []
        for k in range(6):
            if k:
                tap(b, "Tab")
                focus_is(b, k + 1)
            t0 = ipc.get("time-pos") or 0
            seen.append({"tile": tile_rects(b)[0], "path": ipc.get("path"), "hwdec": ipc.get("hwdec-current"),
                         "mute": ipc.get("mute"), "drops": ipc.get("frame-drop-count"), "t0": t0})
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ sound$")) >= 5, 1.8)  # the last Tab's sound line
        check("Tab moves the focus through tiles 1 .. 6", [s_["tile"] for s_ in seen] == [1, 2, 3, 4, 5, 6],
              [s_["tile"] for s_ in seen])
        check("the socket answers for the focused tile: its own file (tile k plays file k)",
              [Path(s_["path"] or "").name for s_ in seen] == [n.name for n in names[:6]],
              [s_["path"] for s_ in seen])
        check("every tile decodes on the hardware (hwdec-current not no)",
              all(s_["hwdec"] not in (None, "no", "") for s_ in seen), [s_["hwdec"] for s_ in seen])
        check("the sound follows the focus: the focused tile unmuted each time",
              all(s_["mute"] is False for s_ in seen) and len(tile_lines(b, r"blik: tile \d+ sound$")) >= 5,
              [s_["mute"] for s_ in seen])
        check("every tile plays (time-pos past 1 s)", all(s_["t0"] > 1.0 for s_ in seen),
              [round(s_["t0"], 2) for s_ in seen])
        hold(10.0, "measured: 10 s of six tiles playing, their drops")
        drops = []
        for k in range(6):
            tap(b, "Tab")
            focus_is(b, k + 1)
            drops.append(ipc.get("frame-drop-count"))
        # Tab from tile 6 went to 1, then 2 .. 6
        before = [s_["drops"] for s_ in seen]
        check("no tile dropped a frame over 10 s", None not in drops and None not in before
              and all(a - c == 0 for a, c in zip(drops, before)), (before, drops))
        # Space is the focused tile's mpv's pause (every key blik does not keep goes there)
        tap(b, "Tab")
        focus_is(b, 1)
        tap(b, "space")
        paused = wait_for(lambda: ipc.get("pause") is True, 2)
        tap(b, "space")
        check("Space pauses and resumes the focused tile (mpv's key)",
              paused and wait_for(lambda: ipc.get("pause") is False, 2), ipc.get("pause"))

        # T-340: the tiles' sound for the session through the palette. Tiles 2-6 started muted; under
        # "focused" a Tab gives the tile it reaches the sound (its `tile N sound` line), under "all" a Tab
        # sets no mute, so no sound line and each core unmuted is the switch's own work
        def sound_to(words, line):
            n0 = len(b.out)
            tap(b, "shift+semicolon")
            wait_for(lambda: any(ln.startswith("blik: palette opens in tiles") for ln in b.out[n0:]), 3)
            for ch in words:
                tap(b, "space" if ch == " " else ch)
            wait_for(lambda: any(ln.startswith(f"blik: palette '{words}' ") for ln in b.out[n0:]), 3)
            n1 = len(b.out)
            tap(b, "Return")
            return wait_for(lambda: line in b.out[n1:], 3), n1
        said, n_all = sound_to("tile sound every", "blik: tile sound: all tiles (this session) (tile_sound_all)")
        heard = []
        for k in range(2, 7):
            tap(b, "Tab")
            focus_is(b, k)
            wait_for(lambda: ipc.get("mute") is False, 2)
            heard.append(ipc.get("mute"))  # the core's own value, True if the switch left it muted
        tap(b, "Tab")
        focus_is(b, 1)
        set_by_tab = [ln for ln in b.out[n_all:] if re.fullmatch(r"blik: tile \d+ sound", ln)]
        check(f"`tile sound every` + Enter: every tile plays its sound for the session, no Tab set a mute "
              f"(tiles 2-6 {heard})", bool(said) and heard == [False] * 5 and not set_by_tab,
              (said, heard, set_by_tab))
        said, n1 = sound_to("tile sound focused",
                            "blik: tile sound: active tile only (this session) (tile_sound_focused)")
        again = wait_for(lambda: "blik: tile 1 sound" in b.out[n1:], 2)
        check("`tile sound focused` + Enter: the sound follows the focus again (tile 1's sound line)",
              bool(said) and bool(again) and ipc.get("mute") is False, (said, again, ipc.get("mute")))
        # alt+arrows: tile 1 (top left) -> right is tile 2 -> down is tile 5
        tap(b, "alt+Right")
        right = focus_is(b, 2)
        tap(b, "alt+Down")
        down = focus_is(b, 5)
        check("alt+Right from tile 1 focuses tile 2, alt+Down from it tile 5", right and down,
              b.lines("blik: tile focus")[-2:])
        # T-271 (D-313): by default the pointer moving into a tile focuses it, no click; two moves, as
        # the first one into the window is its enter, which focuses nothing
        _, _, rects = tile_rects(b)
        r2 = rects[1]
        if not has_focus(drv, b):
            raise RuntimeError("blik is not focused - pointer not moved")
        ptr.move_to(x + r2[0] + r2[2] * 0.4, y + r2[1] + r2[3] * 0.4)
        ptr.move_to(x + r2[0] + r2[2] / 2, y + r2[1] + r2[3] / 2)
        hovered = focus_is(b, 2)
        check("the pointer moving into tile 2 focuses it, no click; the socket answers for it (T-271)",
              hovered and any(ln.endswith("(pointer)") for ln in b.lines("blik: tile focus 2"))
              and Path(ipc.get("path") or "").name == names[1].name,
              (tile_rects(b)[0], b.lines("blik: tile focus")[-2:]))
        # a double click on tile 3 focuses and fills it; again returns
        _, _, rects = tile_rects(b)
        cx, cy = x + rects[2][0] + rects[2][2] / 2, y + rects[2][1] + rects[2][3] / 2
        if not has_focus(drv, b):
            raise RuntimeError("blik is not focused - double click not sent")
        ptr.move_to(cx, cy)
        ptr.click("left")
        hold(0.08, "measured: the gap between a double click's two clicks")
        ptr.click("left")
        fill = wait_for(lambda: tile_rects(b)[:2] == (3, True), 3)
        check("a double click on tile 3 focuses it and fills the window", fill, tile_rects(b)[:2])
        check("filled: the socket answers for tile 3", Path(ipc.get("path") or "").name == names[2].name,
              ipc.get("path"))
        # apart from the first pair by more than egui's double-click time, or it counts a triple click
        hold(0.6, "measured: more than egui's double-click time (0.3 s) since the last pair")
        ptr.move_to(x + ww / 2, y + wh / 2)
        ptr.click("left")
        hold(0.08, "measured: the gap between a double click's two clicks")
        ptr.click("left")
        check("a double click again returns to the grid", wait_for(lambda: tile_rects(b)[:2] == (3, False), 3),
              tile_rects(b)[:2])
        # T-207 (D-259): Esc never quits the tiles window; on a filled tile it returns it to its cell
        tap(b, "alt+Return")
        refill = wait_for(lambda: tile_rects(b)[:2] == (3, True), 3)
        tap(b, "Escape")
        unfill = wait_for(lambda: tile_rects(b)[:2] == (3, False), 3)
        check("Esc on a filled tile returns it to its cell, blik runs on (T-207)",
              refill and unfill and b.proc.poll() is None, (refill, tile_rects(b)[:2], b.proc.poll()))
        tap(b, "Escape")
        hold(0.5, "measured: 0.5 s after Esc in which nothing may close")
        check("Esc over the tiles, none filled, windowed: nothing closes (T-207)",
              b.proc.poll() is None and len(tile_rects(b)[2]) == 6, (b.proc.poll(), tile_rects(b)))
        # a move and a click on tile 6 focus it (the click alone in tile_focus "click", below)
        cx, cy = x + rects[5][0] + rects[5][2] / 2, y + rects[5][1] + rects[5][3] / 2
        hold(0.5, "measured: more than egui's double-click time since the last click")
        ptr.move_to(cx, cy)
        ptr.click("left")
        check("a move and a click on tile 6 focus it", focus_is(b, 6), tile_rects(b)[0])
        # q closes the focused tile; the rest lay out again
        tap(b, "q")
        closed = wait_for(lambda: b.lines("blik: tile 6 closed") and len(tile_rects(b)[2]) == 5, 3)
        check("q closes the focused tile (6), five tiles laid out again", closed, tile_rects(b))
        # T-267: the close waited for no render: mpv let the vo go while blik took its frames, then the free
        vo_lines = b.lines("blik: video close vo ")
        freed = b.lines("blik: video render context freed in ")
        vo_ms = [int(m) for m in re.findall(r"in ([0-9]+) ms", vo_lines[-1])] if vo_lines else []
        free_ms = [int(m) for m in re.findall(r"in ([0-9]+) ms", freed[-1])] if freed else []
        check("tile 6's close while five play: its vo gone within 150 ms, then the free within 50 ms (T-267)",
              bool(vo_lines) and " gone " in vo_lines[-1] and vo_ms and vo_ms[0] < 150 and free_ms
              and free_ms[0] < 50, (vo_lines[-1:], freed[-1:]))
        for i in range(5):
            tap(b, "q")
            wait_for(lambda i=i: b.proc.poll() is not None or len(tile_rects(b)[2]) <= 4 - i, 0.9)
        try:
            code = b.proc.wait(5)
        except subprocess.TimeoutExpired:
            code = None
        check("the last tile's q quits blik (exit 0)",
              code == 0 and len(tile_lines(b, r"blik: tile \d+ closed$")) == 6, (code, b.out[-3:]))
        # the six tiles' cores print "video core up" too; the viewer's would load a file of blik's list
        check("and starts no viewer core on the way out",
              len(b.lines("blik: video core up")) == 6 and not b.lines("blik: video load "),
              b.lines("blik: video load ")[:2])
    finally:
        if ipc:
            ipc.close()
        b.stop()
        (SCRATCH / "tiles.out").write_text("\n".join(b.out) + "\n")


def tilesettings_part(rig, kb, ptr):
    """T-161, D-226: the tiles' settings, each its own launch: `tile_sound = "all"` with `tile_focus =
    "click"` (T-271, a click focuses, a move does not), `--tile-sound` over the config, the layouts
    (`--tiles=best`, alt+l and its name on the plate, the window socket's `blik-tiles-layout`, the
    config key), shift+w from the viewer and back; wgpu refuses. No timing bar: beside the other parts
    (split from tiles_part, T-241)."""
    names = tile_clips()
    drv = rig.driver_env()

    def tap(b, k):
        if not has_focus(drv, b):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)

    def focus_is(b, n):
        return wait_for(lambda: tile_rects(b)[0] == n, 3)

    # tile_sound "all": every tile starts unmuted; tile_focus "click" (T-271, D-313) in the same launch:
    # a move into a tile focuses nothing, a click does
    b = Proc([str(BLIK), "--verbose", "--tiles", "--config",
              str(config("tiles-all-click", '\n[video]\ntile_sound = "all"\ntile_focus = "click"\n'))]
             + [str(n) for n in names[:3]], rig.env_for("blik-video-tiles-all", fresh=True))
    try:
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) >= 3, 15)
        ups = tile_lines(b, r"blik: tile \d+ up")
        check('tile_sound "all": three tiles, all unmuted', len(ups) == 3
              and all(x.endswith("mute no") for x in ups), ups)
        has_focus(drv, b)
        x, y, ww, wh = window_rect(drv, b.proc.pid)
        wait_for(lambda: len(tile_rects(b)[2]) == 3 and max(r[0] + r[2] for r in tile_rects(b)[2]) > ww * 0.9, 5)
        _, _, rects = tile_rects(b)
        r2, r3 = rects[1], rects[2]
        if not has_focus(drv, b):
            raise RuntimeError("blik is not focused - pointer not moved")
        ptr.move_to(x + r2[0] + r2[2] * 0.4, y + r2[1] + r2[3] * 0.4)
        ptr.move_to(x + r2[0] + r2[2] / 2, y + r2[1] + r2[3] / 2)
        # Tab after the moves: from tile 1 it reaches 2; had a move focused 2, it would reach 3
        tap(b, "Tab")
        tabbed = focus_is(b, 2) and not b.lines("blik: tile focus 2 (pointer)")
        ptr.move_to(x + r3[0] + r3[2] / 2, y + r3[1] + r3[3] / 2)
        ptr.click("left")
        clicked = focus_is(b, 3)
        check('tile_focus "click": a move focuses no tile, a click does (T-271)',
              tabbed and clicked and not any(ln.endswith("(pointer)") for ln in b.lines("blik: tile focus")),
              (tabbed, clicked, b.lines("blik: tile focus")[-3:]))
    finally:
        b.stop()
    # T-176, D-230: --tile-sound over the config's tile_sound; a word outside the two exits 2
    b = Proc([str(BLIK), "--verbose", "--tiles", "--tile-sound=focused", "--config",
              str(config("tiles-all", '\n[video]\ntile_sound = "all"\n'))] + [str(n) for n in names[:3]],
             rig.env_for("blik-video-tiles-all", fresh=True))
    try:
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) >= 3, 15)
        mutes = [x.rsplit(" ", 1)[-1] for x in tile_lines(b, r"blik: tile \d+ up")]
        bad = Proc([str(BLIK), "--tiles", "--tile-sound=loud", str(names[0])], rig.env_for("blik-video-tiles-all"))
        code = exit_code(bad.proc, 5)
        bad.stop()
        check('--tile-sound=focused over a config "all": only tile 1 unmuted; --tile-sound=loud exits 2',
              mutes == ["no", "yes", "yes"] and code == 2, (mutes, code, bad.out[:1]))
    finally:
        b.stop()

    # T-170, D-229: `--tiles=best`, alt+l's cycle, the window socket's `blik-tiles-layout`, the config key
    lsock = SCRATCH / "tiles-layout.sock"
    lsock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--tiles=best", "--config", str(config("tiles-best")),
              f"--input-ipc-server={lsock}"] + [str(n) for n in names[:3]],
             rig.env_for("blik-video-tiles-best", fresh=True))
    ipc = None

    def laid(b, layout):
        """The last layout line names `layout` and holds 3 rects past 90 % of the window's width."""
        lines = [x for x in b.lines("blik: tiles 3 ") if " focus " in x]
        return lines and lines[-1].split()[3] == layout and len(tile_rects(b)[2]) == 3 \
            and max(r[0] + r[2] for r in tile_rects(b)[2]) > b.ww * 0.9

    try:
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) >= 3, 15)
        has_focus(drv, b)
        b.ww = window_rect(drv, b.proc.pid)[2]
        wait_for(lambda: laid(b, "best"), 5)
        _, _, r = tile_rects(b)
        stacked = abs(r[1][0] - r[2][0]) < 1 and r[1][0] >= r[0][0] + r[0][2] - 1 and r[1][1] < r[2][1]
        check("--tiles=best with 3 videos: tile 1 big, tiles 2 and 3 stacked on its right, 16:9 each",
              b.lines("blik: tiles open 3 for 3 files (best)") and stacked
              and r[0][2] > 1.4 * r[1][2] and all(abs(x[2] / x[3] - 16 / 9) < 0.02 for x in r), r)
        ipc = Ipc(lsock)
        check("the window socket's blik-tiles-layout reads best", ipc.get("blik-tiles-layout") == "best",
              ipc.get("blik-tiles-layout"))
        # T-177: the layout's name goes on blik's status plate (bottom left, below the tiles in
        # centre and best). The start hint fades first, so a lit plate after alt+l is the name's.
        wx, wy, ww, wh = window_rect(drv, b.proc.pid)
        wait_for(lambda: b.lines("blik: status faded"), 8)
        # the line prints in the frame that drops it; the next frame shows that
        frames_after(b, last_index(b, "blik: status faded"), 2, 0.9)
        # T-364: the plate sits on the tiles' area, above the window bar's strip (its buttons 4 px
        # inside it); with no bar line the area is the whole window
        tops = [int(m.group(1)) for x in b.lines("blik: tiles bar ")
                if (m := re.match(r"blik: tiles bar \w+ at \d+,(\d+),", x))]
        floor = tops[-1] - 4 if tops else wh  # the last line: the window's size now, not its first frame's
        dark = pixels(drv, wx, wy + floor - 40, 400, 40)
        names_seen = []
        for want in ["mosaic", "grid", "centre", "best"]:
            tap(b, "alt+l")
            ok = wait_for(lambda: laid(b, want), 3)
            names_seen.append(want if ok else tile_rects(b))
            if want == "centre":
                _, _, rc = tile_rects(b)
        check("alt+l cycles the layout: best -> mosaic -> grid -> centre -> best",
              names_seen == ["mosaic", "grid", "centre", "best"]
              and [x.split()[-1] for x in b.lines("blik: tiles layout ")] == names_seen,
              (names_seen, b.lines("blik: tiles layout ")))
        frames_after(b, last_index(b, "blik: tiles layout "), 2, 0.9)  # the last name on the plate
        lit = pixels(drv, wx, wy + floor - 40, 400, 40)
        bright = (sum(1 for v in dark if v > 150), sum(1 for v in lit if v > 150))
        check("alt+l puts the layout's name on the status plate (bottom left, dark before it)",
              bright[0] < 20 and bright[1] > 200, bright)
        middle = rc[0][0] + rc[0][2] <= rc[1][0] + 1 and rc[1][0] + rc[1][2] <= rc[2][0] + 1
        check("centre: tile 2 in the middle at twice a side tile's width, tiles 1 and 3 at the top corners",
              middle and abs(rc[1][2] - 2 * rc[0][2]) < 2 and abs(rc[0][1] - rc[2][1]) < 1, rc)
        r_set = ipc.cmd("set_property", "blik-tiles-layout", "centre")
        r_bad = ipc.cmd("set_property", "blik-tiles-layout", "masonry")
        check("set_property blik-tiles-layout on the window socket lays the tiles out; masonry is refused",
              r_set.get("error") == "success" and wait_for(lambda: laid(b, "centre"), 3)
              and r_bad.get("error") == "invalid parameter" and ipc.get("blik-tiles-layout") == "centre",
              (r_set, r_bad, ipc.get("blik-tiles-layout")))
    finally:
        if ipc:
            ipc.close()
        b.stop()
    b = Proc([str(BLIK), "--verbose", "--tiles", "--config",
              str(config("tiles-centre", '\n[video]\ntiles_layout = "centre"\n'))] + [str(n) for n in names[:3]],
             rig.env_for("blik-video-tiles-centre", fresh=True))
    try:
        check('[video] tiles_layout = "centre" opens the tiles in centre',
              wait_for(lambda: b.lines("blik: tiles open 3 for 3 files (centre)"), 10), b.lines("blik: tiles open"))
    finally:
        b.stop()

    # shift+w from the viewer on the first picture: the folder's videos from the cursor on (all three,
    # the two pictures stay out), and shift+w goes back
    mixed = SCRATCH / "tiles-mixed"
    shutil.rmtree(mixed, ignore_errors=True)
    mixed.mkdir(parents=True)
    shutil.copy(PICS / "cc0-camera-01.jpg", mixed / "a-photo.jpg")
    shutil.copy(PICS / "cc0-camera-02.jpg", mixed / "b-photo.jpg")
    for i, n in enumerate(names[:3]):
        os.link(n, mixed / f"c{i}-clip.mkv")
    b = Proc([str(BLIK), "--verbose", "--config", str(config("tiles-viewer")), str(mixed / "a-photo.jpg")],
             rig.env_for("blik-video-tiles-viewer", fresh=True))
    try:
        wait_for(lambda: b.lines("blik: first-paint "), 10)
        wait_for(lambda: has_focus(drv, b), 3)
        tap(b, "shift+w")
        opened = wait_for(lambda: b.lines("blik: tiles open 3 for 3 files")
                          and len(tile_lines(b, r"blik: tile \d+ up")) == 3, 10)
        check("shift+w in the viewer opens the folder's 3 videos as tiles (the pictures stay out)", opened,
              b.lines("blik: tiles open"))
        frames_after(b, last_index(b, "blik: tile "), 2, 3.0)  # the three tiles on screen
        tap(b, "shift+w")
        back = wait_for(lambda: b.lines("blik: tiles off"), 3)
        hold(0.5, "measured: 0.5 s after the tiles close in which blik must stay up")
        check("shift+w again closes the tiles, blik stays up", back and b.proc.poll() is None, b.out[-3:])
    finally:
        b.stop()

    # shift+w from a playing video (D-543): the video and the ones after it, and shift+w goes back to it
    b = Proc([str(BLIK), "--verbose", "--config", str(config("tiles-video")), str(mixed / "c1-clip.mkv")],
             rig.env_for("blik-video-tiles-video", fresh=True))
    try:
        wait_for(lambda: len(b.lines("blik: vframe ")) >= 5 and has_focus(drv, b), 10)
        tap(b, "shift+w")
        opened = wait_for(lambda: b.lines("blik: tiles open 2 for 2 files")
                          and len(tile_lines(b, r"blik: tile \d+ up")) == 2, 10)
        check("shift+w on a playing video opens it and the one after it as tiles", opened and not b.lines("blik: video key W"),
              b.lines("blik: tiles open"))
        frames_after(b, last_index(b, "blik: tile "), 2, 3.0)  # the two tiles on screen
        tap(b, "shift+w")
        off = wait_for(lambda: b.lines("blik: tiles off"), 3)
        at = last_index(b, "blik: tiles off")
        again = wait_for(lambda: any(x.startswith("blik: vframe ") for x in b.out[at:]), 5)
        check("shift+w again closes the tiles, and the video plays", off and again and b.proc.poll() is None, b.out[-3:])
    finally:
        b.stop()

    # wgpu refuses before a window opens
    b = Proc([str(BLIK), "--tiles", "--config", str(config("tiles-vulkan", renderer="vulkan")), str(names[0])],
             rig.env_for("blik-video-tiles-vulkan", fresh=True))
    try:
        code = b.proc.wait(10)
    except subprocess.TimeoutExpired:
        code = None
    wait_for(lambda: any("--tiles: tiles play on the OpenGL renderer" in x for x in b.out), 0.6)  # the pump's last lines
    check("--tiles on wgpu refuses with a line (exit 2)",
          code == 2 and any("--tiles: tiles play on the OpenGL renderer" in x for x in b.out), (code, b.out[-2:]))
    b.stop()


def own_window_pids(sock):
    """The pids of tiles windows serving `sock`: this run's own scratch path proves they are its own."""
    want = f"--input-ipc-server={sock}".encode()
    pids = []
    for d in Path("/proc").iterdir():
        if not d.name.isdigit():
            continue
        try:
            argv = (d / "cmdline").read_bytes().split(b"\0")
        except OSError:
            continue
        if want in argv and b"--tiles" in argv:
            pids.append(int(d.name))
    return pids


def session_of(pid):
    """Field 6 of /proc/PID/stat, the session id (the fields after the name in parentheses)."""
    return int(Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[3])


def first_child(pid):
    """The pid of `pid`'s first child as /proc lists it ("" while none, or once `pid` is gone)."""
    try:
        return Path(f"/proc/{pid}/task/{pid}/children").read_text().split()[0]
    except (OSError, IndexError):
        return ""


def proc_state(pid):
    """Field 3 of /proc/PID/stat, the state letter (Z a zombie); None when the pid is gone."""
    try:
        return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0]
    except (OSError, IndexError):
        return None


def rss_kb(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            return int(line.split()[1])
    return None


def exit_code(proc, secs):
    try:
        return proc.wait(secs)
    except subprocess.TimeoutExpired:
        return None


def values(ipc, name):
    """Every value an observer got for `name` on this socket, in order."""
    with ipc.lock:
        return [e.get("data") for e in ipc.events if e.get("name") == name]


def last_focused(ipc, name="focused"):
    """The last `focused` (or `name`) value an observer got on this socket (None before the first)."""
    with ipc.lock:
        ev = [e for e in ipc.events if e.get("name") == name]
    return ev[-1].get("data") if ev else None


def tilesock_part(rig, kb):
    """T-169, D-227: a socket per tile. `blik --tile-into=WINDOW --input-ipc-server=OWN` asks the tiles
    window for a tile: `loadlist` over OWN plays it, `focused` is true only on the outlined tile's socket,
    its `keybind` acts only while it has the focus, an EDL with a URL is refused, `quit` closes only that
    tile (its `shutdown`, its socket gone, its helper exits 0), as do q and its helper's end (SIGTERM
    or SIGKILL); a plain
    viewer refuses; the refused flags exit 2. Six helpers started at once into no window: one window in
    a session of its own, six tiles; the window quits at its last tile's close. A helper SIGKILLed
    before its tile opens: the window it started quits (T-251). The helpers' memory.
    Helpers with `--tile-sound=all` (T-176): every tile unmuted, and a controller's mute holds."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilesock"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = []
    for i, src in enumerate(["h264-1080p60", "hevc-1080p60", "av1-1080p60", "h264-1080p60"]):
        n = folder / f"s{i + 1}-{src}.mkv"
        os.link(CLIPS / f"{src}.mkv", n)
        clips.append(n)
    (folder / "list.txt").write_text(f"{clips[0].name}\n{clips[1].name}\n")  # relative to the list
    (folder / "url.edl").write_text("# mpv EDL v0\nhttps://example.invalid/a.mkv,0,2\n")
    (folder / "bad.txt").write_text("url.edl\n")
    env = rig.env_for("blik-video-tilesock", fresh=True)
    cfg = str(config("tilesock"))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in range(1, 7)]
    procs, ipcs = [], []

    def helper(k, *files, into=win):
        h = Proc([str(BLIK), f"--tile-into={into}", "--config", cfg, f"--input-ipc-server={socks[k - 1]}"]
                 + [str(f) for f in files], env)
        procs.append(h)
        return h

    def dial(path):
        ip = Ipc(path, timeout=10)
        ipcs.append(ip)
        return ip

    def tap(b, k):
        if not has_focus(drv, b):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)

    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    procs.append(w)
    try:
        wipc = dial(win)
        # the window's line first (a slow start under load, journal 0310), then the 1.5 s it must stay idle
        wait_for(lambda: w.lines("blik: tiles open 0 for 0 files"), 10)
        hold(1.5, "measured: 1.5 s in which a window waiting for tiles draws no frame loop")
        frames = [int(m.group(1)) for x in w.lines("blik: why: ") for m in [re.search(r"frames (\d+)", x)] if m]
        check("--tiles with a socket and no file opens a window that waits for tiles, idle (no frame loop)",
              w.proc.poll() is None and w.lines("blik: tiles open 0 for 0 files")
              and max(frames, default=0) < 20, (frames, w.out[-2:]))
        h1 = helper(1)
        t1 = dial(socks[0])
        r = t1.cmd("loadlist", str(folder / "list.txt"), "replace")
        plays = wait_for(lambda: (t1.get("time-pos") or 0) > 0.5, 8)
        check("a helper adds tile 1 with its own socket; loadlist over it plays (paths relative to the list)",
              r.get("error") == "success" and plays and Path(t1.get("path") or "").name == clips[0].name
              and t1.get("playlist-count") == 2, (r, t1.get("path"), t1.get("playlist-count")))
        h2 = helper(2, clips[2])
        t2 = dial(socks[1])
        check("a helper with a file adds tile 2, playing that file",
              wait_for(lambda: Path(t2.get("path") or "").name == clips[2].name, 8)
              and wait_for(lambda: len(tile_rects(w)[2]) == 2, 5), (t2.get("path"), tile_rects(w)))
        # `focused`: observed per tile, true only on the outlined tile's socket
        t1.cmd("observe_property", 4, "focused")
        t2.cmd("observe_property", 4, "focused")
        has_focus(drv, w)
        first = wait_for(lambda: last_focused(t1) is True and last_focused(t2) is False, 3)
        before = (last_focused(t1), last_focused(t2))
        tap(w, "Tab")
        moved = wait_for(lambda: last_focused(t1) is False and last_focused(t2) is True, 3)
        check("`focused` is true only on the outlined tile's socket and follows Tab (observed)",
              first and moved, (before, last_focused(t1), last_focused(t2)))
        check("the window's socket keeps the window's `focused`", wipc.get("focused") is True,
              wipc.get("focused"))
        # T-170, D-229: blik-tiles-layout set on one tile's socket lays out the whole window; another
        # tile's observer sees it; a name outside the four is refused there too
        t2.cmd("observe_property", 9, "blik-tiles-layout")
        wait_for(lambda: last_focused(t2, "blik-tiles-layout") == "grid", 3)
        r_set = t1.cmd("set_property", "blik-tiles-layout", "best")
        r_bad = t1.cmd("set_property", "blik-tiles-layout", "wall")
        check("set_property blik-tiles-layout on tile 1's socket lays the window out; tile 2 observes it",
              r_set.get("error") == "success" and wait_for(lambda: w.lines("blik: tiles layout best"), 3)
              and wait_for(lambda: last_focused(t2, "blik-tiles-layout") == "best", 3)
              and wipc.get("blik-tiles-layout") == "best" and r_bad.get("error") == "invalid parameter",
              (r_set, r_bad, last_focused(t2, "blik-tiles-layout"), wipc.get("blik-tiles-layout")))
        t1.cmd("set_property", "blik-tiles-layout", "grid")
        # tile 2 (focused) binds x; x reaches tile 2's socket only, and only while tile 2 has the focus
        t2.cmd("keybind", "x", "script-message tile2 x")
        t0 = time.monotonic()
        tap(w, "x")
        got2 = t2.event_after(t0, "client-message", 3)
        got1 = t1.event_after(t0, "client-message", 0.5)
        # auditer 8860a733 (T-585): a key's track with mpv's words after it is looked at as one without them
        (folder / "own.srt").write_text("1\n00:00:00,000 --> 00:00:09,000\nown\n")
        t2.cmd("keybind", "x", "audio-add av://lavfi:sine auto")
        t2.cmd("keybind", "y", f"sub-add {folder / 'own.srt'} auto named")
        tap(w, "x")
        tap(w, "y")
        added = wait_for(lambda: [t_ for t_ in t2.get("track-list") or [] if t_.get("external")], 5) or []
        check("a key's sub-add with words after the file adds the file, and one that names no file adds nothing",
              [(t_.get("type"), t_.get("title")) for t_ in added] == [("sub", "named")], added)
        t2.cmd("keybind", "x", "script-message tile2 x")
        tap(w, "Tab")
        wait_for(lambda: tile_rects(w)[0] == 1, 3)
        t3 = time.monotonic()
        tap(w, "x")
        again = t2.event_after(t3, "client-message", 0.8)
        check("a tile's keybind fires on its own socket only, while that tile has the focus",
              got2 is not None and got1 is None and again is None, (got2, got1, again))
        # an EDL naming a URL stays out of a tile's list (D-211), on its socket and on the window's
        r1 = t1.cmd("loadlist", str(folder / "bad.txt"), "append")
        rw = wipc.cmd("loadlist", str(folder / "bad.txt"), "append")
        check("a URL EDL in a tile's loadlist is refused (its socket and the window's)",
              r1.get("error") != "success" and rw.get("error") != "success" and t1.get("playlist-count") == 2
              and len(tile_lines(w, r"blik: tile 1: 1 EDL file\(s\) refused")) == 2, (r1, rw, t1.get("playlist-count")))
        # quit on tile 2's socket: only tile 2 closes
        t0 = time.monotonic()
        r = t2.cmd("quit")
        shut = t2.event_after(t0, "shutdown", 3)
        code2 = exit_code(h2.proc, 5)
        check("quit on tile 2's socket closes only it: its shutdown, its socket gone, its helper exits 0",
              r.get("error") == "success" and shut is not None and wait_for(lambda: not socks[1].exists(), 3)
              and code2 == 0 and w.proc.poll() is None and wait_for(lambda: len(tile_rects(w)[2]) == 1, 3),
              (r, shut, code2, tile_rects(w)[2]))
        # a helper killed by its recorded pid: its tile closes
        h3 = helper(3, clips[3])
        t3s = dial(socks[2])
        wait_for(lambda: t3s.get("path"), 8)
        h3.stop()
        check("a helper killed by its pid closes its tile, and its socket goes",
              wait_for(lambda: w.lines("blik: tile 3 owner gone") and not socks[2].exists(), 5)
              and wait_for(lambda: len(tile_rects(w)[2]) == 1, 3), tile_lines(w, r"blik: tile 3 "))
        # q on the focused tile ends its helper
        h4 = helper(4, clips[0])
        t4 = dial(socks[3])
        wait_for(lambda: t4.get("path"), 8)
        tap(w, "Tab")
        wait_for(lambda: tile_rects(w)[0] == 4, 3)
        tap(w, "q")
        code4 = exit_code(h4.proc, 5)
        check("q on the focused tile (4) closes it and its helper exits 0",
              code4 == 0 and not socks[3].exists() and w.proc.poll() is None, (code4, tile_rects(w)))
        # a helper SIGKILLed by its recorded pid (no handler runs): the window reads its connection's end,
        # and its tile closes as on SIGTERM (the controller's slow-start kill, handoff of 2026-11-12)
        h6 = helper(6, clips[1])
        t6 = dial(socks[5])
        wait_for(lambda: t6.get("path"), 8)
        h6.proc.kill()
        code6 = exit_code(h6.proc, 5)
        check("a helper SIGKILLed by its pid closes its tile (5), and its socket goes",
              code6 == -signal.SIGKILL and wait_for(lambda: w.lines("blik: tile 5 owner gone")
                                                    and not socks[5].exists(), 5)
              and wait_for(lambda: len(tile_rects(w)[2]) == 1, 3), (code6, tile_lines(w, r"blik: tile 5 ")))
        # the last tile's quit: the window quits too
        t1.cmd("quit")
        code1, codew = exit_code(h1.proc, 5), exit_code(w.proc, 8)
        check("quit on the last tile: its helper exits 0, the window quits (exit 0)",
              code1 == 0 and codew == 0 and not win.exists(), (code1, codew))
    finally:
        for ip in ipcs:
            ip.close()
        ipcs.clear()
        for pr in procs:
            pr.stop()
        procs.clear()
        (SCRATCH / "tilesock.out").write_text("\n".join(w.out) + "\n")

    # a plain viewer refuses; the refused flags exit 2 before anything starts
    vsock = folder / "v.sock"
    v = Proc([str(BLIK), "--config", cfg, f"--input-ipc-server={vsock}", str(PICS / "cc0-camera-01.jpg")], env)
    try:
        Ipc(vsock).close()
        h = helper(5, clips[0], into=vsock)
        code = exit_code(h.proc, 8)
        wait_for(lambda: any("this window shows no tiles" in x for x in h.out), 0.6)  # the pump's last lines
        check("a plain viewer refuses blik-tile-open: the helper exits 1 with its line",
              code == 1 and any("this window shows no tiles" in x for x in h.out), (code, h.out[-2:]))
        codes = []
        for flag in ("--tiles", "--grid", "--compare-pairs", "--single"):
            pr = Proc([str(BLIK), f"--tile-into={win}", flag, str(clips[0])], env)
            codes.append(exit_code(pr.proc, 5))
            pr.stop()
        check("--tile-into with --tiles / --grid / --compare-pairs / --single exits 2", codes == [2] * 4, codes)
    finally:
        for pr in procs:
            pr.stop()
        procs.clear()
        v.stop()

    # six helpers at once into no window: one window (the others' bind refused), six tiles, each its socket
    win2 = folder / "w2.sock"
    socks2 = [folder / f"r{k}.sock" for k in range(1, 7)]
    racers = [Proc([str(BLIK), f"--tile-into={win2}", "--config", cfg, f"--input-ipc-server={socks2[k]}",
                    str(clips[k % 4])], env) for k in range(6)]
    rips = []
    try:
        ok = wait_for(lambda: all(s_.exists() for s_ in socks2), 20)
        wait_for(lambda: len(own_window_pids(win2)) == 1, 3.0)  # the race settled on one window
        pids = own_window_pids(win2)
        alive = [r_.proc.poll() is None for r_ in racers]
        rips = [Ipc(s_, timeout=10) for s_ in socks2] if ok else []
        playing = bool(rips) and wait_for(lambda: all((ip.get("time-pos") or 0) > 0.3 for ip in rips), 10)
        check("six helpers at once into no window: one window, six tiles, each playing on its own socket",
              ok and len(pids) == 1 and all(alive) and playing, (ok, pids, alive))
        check("the window a helper starts runs in a session of its own (it outlives the helper)",
              len(pids) == 1 and session_of(pids[0]) == pids[0], [(p_, session_of(p_)) for p_ in pids])
        rss = sorted(rss_kb(r_.proc.pid) or 0 for r_ in racers)
        print(f"note  the helpers' memory (VmRSS, kB): {rss}", flush=True)
        check("each helper is small: VmRSS under 64 MB", all(0 < x < 65536 for x in rss), rss)
        for ip in rips:
            ip.cmd("quit")
        codes = [exit_code(r_.proc, 8) for r_ in racers]
        check("quit on every tile: every helper exits 0, then the window quits",
              codes == [0] * 6 and wait_for(lambda: not own_window_pids(win2), 8), (codes, own_window_pids(win2)))
    finally:
        for ip in rips:
            ip.close()
        for r_ in racers:
            r_.stop()
        # a window left by a failed run: its pid, proven this run's own by its scratch socket path
        for pid in own_window_pids(win2):
            os.kill(pid, signal.SIGTERM)

    # T-251: a helper SIGKILLed by its recorded pid as soon as it has forked the window it starts, before
    # its tile opens (the controller's kill of a helper slow to show its socket): that window had no tile
    # and will get none, so it quits, within 1 s of the later of the helper's end and its own socket's
    # start
    win4 = folder / "w4.sock"
    own4 = folder / "k1.sock"
    k1 = Proc([str(BLIK), f"--tile-into={win4}", "--config", cfg, f"--input-ipc-server={own4}", str(clips[0])],
              env)
    try:
        forked = wait_for(lambda: first_child(k1.proc.pid), 10, period=0.005)  # the fork, before its exec
        k1.proc.kill()
        t_kill = time.monotonic()
        code_k = exit_code(k1.proc, 5)
        wpid = int(forked) if forked else None
        seen = {}

        def window_gone():
            if "up" not in seen and win4.exists():
                seen["up"] = time.monotonic()
            st = proc_state(wpid)
            return st is None or st in ("Z", "X")

        gone = wpid is not None and wait_for(window_gone, 10)
        t_gone = time.monotonic()
        late = round(t_gone - max(t_kill, seen.get("up", t_kill)), 2)
        check("a helper SIGKILLed before its tile opens: the window it started quits (no tile), "
              "within 1 s of the later of that end and the window's start",
              code_k == -signal.SIGKILL and gone and late <= 1.0 and not own4.exists()
              and wait_for(lambda: not win4.exists(), 2),
              (code_k, wpid, gone, late, "up seen" if "up" in seen else "up not seen", win4.exists()))
    finally:
        k1.stop()
        # a window left by 0.6.88 or a failed run: its pid, proven this run's own by its scratch socket path
        for pid in own_window_pids(win4):
            os.kill(pid, signal.SIGTERM)

    # T-176, D-230: helpers with --tile-sound=all start a window whose tiles all play their sound;
    # blik leaves `mute` alone over Tab, so a controller's own mute holds
    win3 = folder / "w3.sock"
    socks3 = [folder / f"a{k}.sock" for k in range(1, 3)]
    alls = [Proc([str(BLIK), f"--tile-into={win3}", "--tile-sound=all", "--config", cfg,
                  f"--input-ipc-server={socks3[k]}", str(clips[k])], env) for k in range(2)]
    aips = []
    try:
        ok = wait_for(lambda: all(s_.exists() for s_ in socks3), 20)
        aips = [Ipc(s_, timeout=10) for s_ in socks3] if ok else []
        pids = own_window_pids(win3)
        up = bool(aips) and wait_for(lambda: all((ip.get("time-pos") or 0) > 0.3 for ip in aips), 10)
        start = [ip.get("mute") for ip in aips]
        focused = len(pids) == 1 and wait_for(lambda: focused_pid(drv) == pids[0], 5)
        if focused:
            kb.tap("Tab")
        hold(0.5, "measured: 0.5 s after Tab in which neither tile may be muted")
        after_tab = [ip.get("mute") for ip in aips]
        check("helpers with --tile-sound=all: one window, both tiles unmuted, still unmuted after Tab",
              up and focused and start == [False, False] and after_tab == [False, False],
              (ok, pids, focused, start, after_tab))
        aips[0].cmd("set_property", "mute", "yes")
        for _ in range(2):
            if focused_pid(drv) == pids[0]:
                kb.tap("Tab")
            hold(0.4, "measured: 0.4 s after each Tab in which tile 1's mute must hold")
        held = [ip.get("mute") for ip in aips]
        check("--tile-sound=all: a `mute yes` on tile 1's socket holds over two Tabs", held == [True, False], held)
        for ip in aips:
            ip.cmd("quit")
        for a_ in alls:
            exit_code(a_.proc, 8)
        wait_for(lambda: not own_window_pids(win3), 8)
    finally:
        for ip in aips:
            ip.close()
        for a_ in alls:
            a_.stop()
        for pid in own_window_pids(win3):
            os.kill(pid, signal.SIGTERM)


def thumbnames_part(rig):
    """T-202, D-254: every libmpv core of one blik gets thumbfast names of its own (thumbfast keys its
    helper's socket and thumbnail file by the pid, which the tiles share): a script in the mpv folder's
    scripts/ (loaded at the core's start) and one a profile adds both read two values in two view tiles (a video
    tile's own core runs no scripts, T-477); a profile that names the socket keeps its own. Made-up scripts that
    read the options, not thumbfast."""
    folder = SCRATCH / "thumbnames"
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "clips").mkdir(parents=True)
    names = []
    for i, src in enumerate(["h264-1080p60", "hevc-1080p60"]):
        n = folder / "clips" / f"t{i + 1}-{src}.mkv"
        os.link(CLIPS / f"{src}.mkv", n)
        names.append(n)
    mpv = folder / "mpv"
    (mpv / "scripts").mkdir(parents=True)
    (mpv / "lua").mkdir()
    out = folder / "opts.txt"
    read = ('local f = io.open("{out}", "a")\n'
            'f:write(string.format("{tag} %s %s\\n", mp.get_opt("thumbfast-socket") or "-",\n'
            '                      mp.get_opt("thumbfast-thumbnail") or "-"))\n'
            'f:close()\n')
    (mpv / "scripts" / "auto.lua").write_text(read.format(out=out, tag="auto"))
    (mpv / "lua" / "prof.lua").write_text(read.format(out=out, tag="prof"))
    prof = mpv / "lua" / "prof.lua"
    (mpv / "mpv.conf").write_text(f"[blik-names]\nscripts-append={prof}\n\n"
                                  f"[blik-own]\nscript-opts-append=thumbfast-socket=/tmp/own-\nscripts-append={prof}\n")

    def run(profile):
        out.unlink(missing_ok=True)
        env, cfg, win = rig.env_for("blik-video-thumbnames", fresh=True), str(config("thumbnames", UOSC_UI)), folder / "w.sock"
        b = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}",
                  f"--mpv-config={mpv}", f"--mpv-profile={profile}"], env)
        helpers = []
        try:
            Ipc(win, timeout=10).close()
            helpers += [Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--config", cfg,
                              f"--input-ipc-server={folder / f't{i}.sock'}", str(n)], env) for i, n in enumerate(names)]
            wait_for(lambda: out.exists() and len(out.read_text().splitlines()) >= 4, 15)
            hold(0.5, "measured: 0.5 s for a stray fifth line the counts below would catch")
            rows = [x.split(" ") for x in out.read_text().splitlines()] if out.exists() else []
        finally:
            b.stop()
            for h in helpers:
                h.stop()
        return {tag: [r[1:] for r in rows if r[0] == tag] for tag in ("auto", "prof")}, env["XDG_RUNTIME_DIR"]

    got, session = run("blik-names")
    auto, prof = got["auto"], got["prof"]
    check("2 view tiles: a scripts/ script reads two thumbfast sockets and two thumbnails of blik's",
          len(auto) == 2 and len({a[0] for a in auto}) == 2 and len({a[1] for a in auto}) == 2
          and all(a[0].startswith(f"{session}/blik/thumbfast-blik") for a in auto), auto)
    check("2 view tiles: a script the profile adds reads the same two", sorted(prof) == sorted(auto), (prof, auto))
    prof = run("blik-own")[0]["prof"]
    check("a profile's own thumbfast-socket stays; the thumbnails stay two",
          len(prof) == 2 and all(p[0] == "/tmp/own-" for p in prof) and len({p[1] for p in prof}) == 2, prof)


def logfile_part(rig):
    """T-203, D-255: `--log-file=PATH` is libmpv's own log: the viewer's core writes PATH (mpv
    truncates it), the window's own tiles PATH-tileN, a `--tile-into` helper's tile the helper's
    path, the grid's previews nothing; `--version` names it. T-416: the 10th, 11th and 12th helpers join the
    same window (the cap is 99)."""
    folder = SCRATCH / "logfile"
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "logs").mkdir(parents=True)
    (folder / "grid").mkdir()
    clips = []
    for i, src in enumerate(["h264-1080p60", "hevc-1080p60", "av1-1080p60"]):
        n = folder / f"l{i + 1}-{src}.mkv"
        os.link(CLIPS / f"{src}.mkv", n)
        clips.append(n)
    os.link(CLIPS / "h264-1080p60.mkv", folder / "grid" / "b-clip.mkv")
    shutil.copy(PICS / "cc0-camera-01.jpg", folder / "grid" / "a-photo.jpg")
    logs = folder / "logs"
    env = rig.env_for("blik-video-logfile", fresh=True)
    cfg = str(config("logfile"))

    def mpv_lines(path):
        """The lines of libmpv's own log (mpv's `[time][level][module]` lines) in `path`."""
        if not path.exists():
            return []
        return [x for x in path.read_text(errors="replace").splitlines() if "][cplayer]" in x]

    v = subprocess.run([str(BLIK), "--version"], env=env, capture_output=True, text=True).stdout
    check("--version names log-file among the features", " log-file" in v.split("(", 1)[-1], v.strip())

    vlog = logs / "viewer.log"
    vlog.write_text("a line from before\n")
    sock = folder / "v.sock"
    b = Proc([str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={sock}", f"--log-file={vlog}",
              str(clips[0])], env)
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or 0) > 0.3, 10)
        ipc.cmd("quit")
        b.proc.wait(10)
        ipc.close()
    finally:
        b.stop()
    text = vlog.read_text(errors="replace") if vlog.exists() else ""
    check("the viewer's core writes libmpv's log to PATH, truncated first",
          len(mpv_lines(vlog)) > 10 and "a line from before" not in text, (len(mpv_lines(vlog)), text[:100]))

    win = folder / "w.sock"
    wlog = logs / "window.log"
    hlog = logs / "helper.log"
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}",
              f"--log-file={wlog}", str(clips[0]), str(clips[1])], env)
    procs = [w]
    try:
        wipc = Ipc(win)
        h = Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, f"--log-file={hlog}", str(clips[2])], env)
        procs.append(h)
        wait_for(lambda: len(tile_lines(w, r"blik: tile \d+ up")) >= 3, 15)
        wait_for(lambda: all(mpv_lines(p) for p in (Path(f"{wlog}-tile1"), Path(f"{wlog}-tile2"), hlog)), 10)
        check("the window's own tiles log to PATH-tile1 and PATH-tile2, the helper's tile to the helper's path; "
              "no PATH itself (no viewer core)",
              all(mpv_lines(p) for p in (Path(f"{wlog}-tile1"), Path(f"{wlog}-tile2"), hlog)) and not wlog.exists(),
              sorted(x.name for x in logs.iterdir()))
        # T-416 (D-389): the cap is 99, so the 10th, 11th and 12th helpers join this window (the media library
        # organizer's 12 on 3440x1440), each staying up; the refusal at 100 is tiles::room's unit test
        rs = [wipc.cmd("blik-tile-open", "", str(clips[k % 3])).get("error") for k in range(6)]
        wait_for(lambda: len(tile_lines(w, r"blik: tile \d+ up")) >= 9, 15)
        late = [Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, str(clips[k % 3])], env) for k in range(3)]
        procs += late
        joined = wait_for(lambda: len(tile_lines(w, r"blik: tile \d+ up")) >= 12, 20)
        check("12 tiles in one window: 9 open, then the 10th, 11th and 12th helpers join it and stay up (T-416)",
              rs == ["success"] * 6 and joined and all(h.proc.poll() is None for h in late),
              (rs, len(tile_lines(w, r"blik: tile \d+ up")), [(h.proc.poll(), h.out[-1:]) for h in late]))
        check("--version names tiles-most-99 (T-416)", " tiles-most-99" in v.split("(", 1)[-1], v.strip()[-120:])
        wipc.close()
    finally:
        for p in procs:
            p.stop()

    glog = logs / "grid.log"
    g = Proc([str(BLIK), "--verbose", "--grid", "--config", cfg, f"--log-file={glog}", str(folder / "grid")], env)
    try:
        thumb = wait_for(lambda: g.lines("blik: video thumb"), 15)
    finally:
        g.stop()
    check("the grid's video preview writes no log", thumb and not any(x.name.startswith("grid.log") for x in logs.iterdir()),
          (g.lines("blik: video thumb")[:1], sorted(x.name for x in logs.iterdir())))


def frame_gaps(b, since_unix_ms):
    """The window's `since_ms` between frames drawn after `since_unix_ms` (its T-187 frame lines)."""
    gaps = []
    for x in b.lines("blik: frame unix_ms="):
        m = re.match(r"blik: frame unix_ms=(\d+) since_ms=([\d.]+)", x)
        if m and int(m.group(1)) > since_unix_ms:
            gaps.append(float(m.group(2)))
    return gaps


def viewtile_part(rig, kb, ptr):
    """T-208, D-260: view tiles. `blik --tile-into=WINDOW --tile-view --input-ipc-server=OWN` adds a tile that is
    a whole blik view: OWN speaks as a blik window's socket (path, playlist-pos, blik-collage), a mixed list plays
    its clip in blik's core, `focused` and the clip's sound follow Tab, the keys reach only the focused view (Right,
    Shift+Enter and F8 the grid, w the collage), a duration runs its slideshow, the window's frames keep their pace
    while a view plays, Esc closes nothing, q closes the focused view and its helper exits 0."""
    drv = rig.driver_env()
    # the words, not whitespace runs: the list ends "... view-tile)"
    words = re.findall(r"[a-z0-9-]+", subprocess.run([str(BLIK), "--version"], capture_output=True,
                                                     text=True).stdout)
    check("--version names view-tile, tiles-esc, video-grid-keys, view-tile-binds, socket-header-fields and "
          "view-tile-videos (a controller gates on them)",
          {"view-tile", "tiles-esc", "video-grid-keys", "view-tile-binds", "socket-header-fields",
           "view-tile-videos"} <= set(words),
          " ".join(words))
    folder = SCRATCH / "viewtile"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    pics = []
    for i in range(1, 4):
        p = folder / f"p{i}.jpg"
        os.link(PICS / f"cc0-camera-0{i}.jpg", p)
        pics.append(p)
    clip = folder / "m1-clip.mkv"
    os.link(CLIPS / "h264-1080p60.mkv", clip)
    env = rig.env_for("blik-video-viewtile", fresh=True)
    cfg = str(config("viewtile"))
    win = folder / "w.sock"
    socks = [folder / f"v{k}.sock" for k in range(1, 4)]
    procs, ipcs = [], []

    def helper(k, *args):
        h = Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--keys=mpv", "--config", cfg,
                  f"--input-ipc-server={socks[k - 1]}"] + [str(a) for a in args], env)
        procs.append(h)
        return h

    def dial(path):
        ip = Ipc(path, timeout=10)
        ipcs.append(ip)
        return ip

    def tap(k):
        if not has_focus(drv, w):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)

    def name(ip):
        return Path(ip.get("path") or "").name

    w = Proc([str(BLIK), "--verbose", "--keys=mpv", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    procs.append(w)
    try:
        dial(win)
        frames_after(w, 0, 2, 3.0)  # the tiles window drew
        h1 = helper(1, *pics)
        v1 = dial(socks[0])
        up = wait_for(lambda: v1.get("playlist-count") == 3 and name(v1) == "p1.jpg", 8)
        check("a --tile-view helper adds tile 1, a blik view: its socket holds the list and shows the first picture",
              up and w.lines("blik: tile 1 view up, 3 files")
              and [x for x in w.lines("blik: tile 1 added") if x.endswith(", view")],
              (v1.get("playlist-count"), name(v1), w.lines("blik: tile 1 ")[:2]))
        helper(2, clip, pics[0])
        v2 = dial(socks[1])
        plays = wait_for(lambda: (v2.get("time-pos") or 0) > 0.5, 10)
        check("a mixed list's view tile plays its clip in blik's core (time-pos moves)",
              plays and name(v2) == clip.name, (v2.get("time-pos"), name(v2)))
        # each view draws inside its own cell and nowhere else: its centre lit, the window's margin black
        wait_for(lambda: len(tile_rects(w)[2]) == 2, 3)
        x, y, ww, wh = window_rect(drv, w.proc.pid)
        rects = tile_rects(w)[2]

        def mean(r):
            px = pixels(drv, int(r[0]), int(r[1]), int(r[2]), int(r[3]))
            return sum(px[::7]) / max(1, len(px[::7]))
        lit = [mean((x + r[0] + r[2] / 2 - 32, y + r[1] + r[3] / 2 - 32, 64, 64)) for r in rects]
        top = min(r[1] for r in rects)
        margin = mean((x + 10, y + 2, ww - 20, max(2, top - 4))) if top > 12 else None
        check("each view tile draws in its own cell: both centres lit, the margin above the cells black",
              all(v > 12 for v in lit) and (margin is None or margin < 4), (lit, margin, rects))
        v1.cmd("observe_property", 4, "focused")
        v2.cmd("observe_property", 4, "focused")
        has_focus(drv, w)
        first = wait_for(lambda: last_focused(v1) is True and last_focused(v2) is False, 3)
        muted = wait_for(lambda: v2.get("mute") is True, 3)
        tap("Tab")
        moved = wait_for(lambda: last_focused(v1) is False and last_focused(v2) is True, 3)
        unmuted = wait_for(lambda: v2.get("mute") is False, 3)
        check("`focused` is true on the focused view's socket only and follows Tab; the clip's sound follows it",
              first and moved and muted and unmuted,
              (first, moved, muted, unmuted, last_focused(v1), last_focused(v2)))
        start = int(time.time() * 1000)
        n0 = len(w.out)
        hold(2.0, "measured: 2 s of the window's frames for their gaps' p95")
        gaps = sorted(frame_gaps(w, start))
        p95 = gaps[int(len(gaps) * 0.95) - 1] if gaps else None
        # T-280: on a FAIL, the window's repaint causes and the cores' passes over those 2 s
        check("while a view plays its clip the window's frames keep their pace (95 % of gaps under 33 ms)",
              p95 is not None and p95 < 33 and len(gaps) > 60, (len(gaps), p95, gaps[-3:], painting(w, n0)))
        tap("Tab")
        wait_for(lambda: last_focused(v1) is True, 3)
        tap("Right")
        moved1 = wait_for(lambda: v1.get("playlist-pos") == 1, 3)
        check("Right reaches the focused view only: tile 1 shows its second picture, tile 2 plays on",
              moved1 and name(v2) == clip.name, (v1.get("playlist-pos"), name(v2)))
        g_on, g_off = len(w.lines("blik: grid on")), len(w.lines("blik: grid off"))
        tap("shift+Return")
        on = wait_for(lambda: len(w.lines("blik: grid on")) == g_on + 1, 3)
        tap("F8")
        off = wait_for(lambda: len(w.lines("blik: grid off")) == g_off + 1, 3)
        check("in a view tile Shift+Enter opens blik's grid and F8 closes it (--keys=mpv)",
              on and off and w.proc.poll() is None, [x for x in w.out if x.startswith("blik: grid")][-2:])
        tap("w")
        col = wait_for(lambda: bool(v1.get("blik-collage")), 3)
        tap("w")
        uncol = wait_for(lambda: not v1.get("blik-collage"), 3)
        check("w opens the collage in the focused view (its socket's blik-collage), w again closes it",
              col and uncol, v1.get("blik-collage"))
        # T-254 (the media library organizer's round 0353): a key bound on the focused view tile's socket
        # runs its bind there, over [keys.tiles]: the controller's Tab shows its info panel and the focus
        # stays; ctrl+Tab still cycles
        v1.cmd("keybind", "Tab", "script-message ctl info")
        t0 = time.monotonic()
        tap("Tab")
        msg = v1.event_after(t0, "client-message", 3)
        moved_off = wait_for(lambda: last_focused(v1) is False, 0.6)  # must not come
        tap("ctrl+Tab")
        cycled = wait_for(lambda: last_focused(v2) is True, 3)
        check("T-254: a Tab bound on the focused view tile's socket runs its bind (the message on that socket) "
              "and the focus stays; ctrl+Tab still cycles the tiles",
              msg is not None and not moved_off and cycled, (msg, moved_off, cycled))
        # the overlay the controller draws for that panel, over a view tile's socket, inside that tile
        # only: tile 2's corner changes (its clip paused), tile 1's corner (the window's) does not
        v2.cmd("set_property", "pause", True)
        wait_for(lambda: v2.get("pause") is True, 2)
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        r1, r2 = tile_rects(w)[2][:2]
        box1 = (int(wx + r1[0] + 10), int(wy + r1[1] + 10), 300, 60)
        box2 = (int(wx + r2[0] + 10), int(wy + r2[1] + 10), 300, 60)
        before1 = pixels(drv, *box1)
        # T-289: the pause's reply can come before the paused tile's last frame reaches the screen (4 of 9
        # testpc runs read 13.2 / 0.6 against 12.8 / 0.0); `before2` is the first grab equal to the one
        # before it, the paused frame itself
        before2 = suite_waits.settled(lambda: pixels(drv, *box2), lambda a, b: a == b, 2)
        still = before2 == pixels(drv, *box2)
        v2.cmd("osd-overlay", 42, "ass-events", "{\\b1}Title{\\b0}\\N3 stars")
        shown = differ(before2, pixels_until(drv, box2, lambda g: differ(before2, g) > 1.0, 1.5))
        other = differ(before1, pixels(drv, *box1))
        v2.cmd("osd-overlay", 42, "none", "")
        gone = differ(before2, pixels_until(drv, box2, lambda g: differ(before2, g) < 0.5, 1.5))
        v2.cmd("set_property", "pause", False)
        check("T-254: osd-overlay over a view tile's socket draws inside that tile only, and goes",
              shown > 1.0 and other < 0.5 and gone < 0.5,
              f"tile 2 with {shown:.1f}, after none {gone:.1f}; tile 1 {other:.1f}; paused tile still {still}")
        # tile 2's Tab is bound nowhere: it moves the focus as [keys.tiles] says
        tap("Tab")
        back = wait_for(lambda: last_focused(v1) is True, 3)
        check("T-254: an unbound Tab on a view tile still moves the focus", back,
              (last_focused(v1), last_focused(v2)))
        helper(3, "--image-display-duration=1", pics[1], pics[2])
        v3 = dial(socks[2])
        adv = wait_for(lambda: v3.get("playlist-pos") == 1, 8)
        check("a view tile with --image-display-duration=1 runs blik's slideshow (its position moves on)",
              adv, v3.get("playlist-pos"))
        tap("Escape")
        hold(0.5, "measured: 0.5 s after Esc in which nothing may close")
        check("Esc closes nothing in the tiles window (three view tiles stay)",
              w.proc.poll() is None and len(tile_rects(w)[2]) == 3, (w.proc.poll(), tile_rects(w)))
        has_focus(drv, w)
        tap("q")
        closed = wait_for(lambda: w.lines("blik: tile 1 closed"), 3)
        try:
            code = h1.proc.wait(5)
        except subprocess.TimeoutExpired:
            code = None
        check("q closes the focused view tile: its socket goes, its helper exits 0",
              closed and code == 0 and not socks[0].exists(), (closed, code, socks[0].exists()))
    finally:
        for ip in ipcs:
            ip.close()
        for p in reversed(procs):
            p.stop()
        (SCRATCH / "viewtile.out").write_text("\n".join(w.out) + "\n")
    viewtile_beside(rig, folder, env, cfg, pics, ptr)


MAGENTA = (255, 0, 255)
ACCENT = (0x54, 0xa0, 0xf0)


def count_rgb(px, rgb, tol=40):
    """How many pixels of a PPM body are within `tol` of `rgb` on every channel."""
    return sum(1 for i in range(0, len(px) - 2, 3)
               if all(abs(px[i + k] - rgb[k]) <= tol for k in range(3)))


def palette_part(rig, kb):
    """T-332 (D-330): the command palette on a video and in the tiles. `:` opens it over a playing video and
    in a tiles window; the keys typed into it reach neither blik's video keys nor mpv (q, space: the video
    plays on, blik runs); Esc closes it and blik runs; ctrl+p is mpv's there (its menu, D-330): blik hands it
    to the core and opens no palette."""
    drv = rig.driver_env()
    folder = SCRATCH / "palette"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = []
    for k in (1, 2):
        c = folder / f"c{k}-clip.mkv"
        os.link(CLIPS / "h264-1080p60.mkv", c)
        clips.append(c)
    cfg = str(config("palette", '\n[video]\nat_end = "stay"\n'))
    procs, ipcs = [], []
    try:
        for where, argv in (("video", [str(clips[0])]), ("tiles", ["--tiles", *map(str, clips)])):
            sock = folder / f"{where}.sock"
            b = Proc([str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={sock}", *argv],
                     rig.env_for(f"blik-video-palette-{where}", fresh=True))
            procs.append(b)
            if where == "video":
                ip = Ipc(sock, timeout=10)
                ipcs.append(ip)
                up = wait_for(lambda: (ip.get("time-pos") or 0) > 0.5, 20)
            else:
                ip = None
                up = wait_for(lambda: len(b.lines("blik: tile ")) > 0
                              and sum(1 for x in b.out if x.startswith("blik: tile ")
                                      and x.endswith(" first video frame")) >= 2, 20)

            def tap(k):
                if not has_focus(drv, b):
                    raise RuntimeError(f"palette {where}: blik is not focused - {k} not sent")
                kb.tap(k)

            def opened(n0):
                return [x for x in b.out[n0:] if x.startswith("blik: palette opens in ")]
            n0 = len(b.out)
            tap("shift+semicolon")
            got = wait_for(lambda: opened(n0), 5)
            check(f"palette {where}: `:` opens the palette in the {where} (D-330)",
                  up and bool(got) and got[0].startswith(f"blik: palette opens in {where},"), (up, got, b.out[-3:]))
            n1 = len(b.out)
            tap("q")
            wait_for(lambda: any(x.startswith("blik: palette 'q' ") for x in b.out[n1:]), 5)
            tap("space")
            typed = wait_for(lambda: any(x.startswith("blik: palette 'q ' ") for x in b.out[n1:]), 5)
            handed = [x for x in b.out[n1:] if x.startswith("blik: video key ")]
            playing = ip.get("pause") is False if ip else True
            check(f"palette {where}: q and space typed into it reach neither blik nor mpv (it plays, blik runs)",
                  typed and not handed and playing and b.proc.poll() is None,
                  (typed, handed, playing, b.proc.poll()))
            n2 = len(b.out)
            tap("Escape")
            closed = wait_for(lambda: "blik: palette closed" in b.out[n2:], 5)
            drawn = frames_after(b, n2, 2, 5)
            check(f"palette {where}: Esc closes it and blik runs", closed and drawn and b.proc.poll() is None,
                  (closed, drawn, b.proc.poll(), b.out[-3:]))
            n3 = len(b.out)
            tap("ctrl+p")
            # the core's own line for a key blik hands it (video.rs), the focused tile's core in the tiles
            handed = wait_for(lambda: "blik: video key Ctrl+p" in b.out[n3:], 5)
            frames_after(b, len(b.out), 2, 5)
            check(f"palette {where}: ctrl+p is mpv's (its menu): blik hands it to the core, no palette (D-330)",
                  handed and not opened(n3), (handed, opened(n3), [x for x in b.out[n3:] if " key " in x][:3]))
            if ip:
                ip.close()
                ipcs.remove(ip)
            b.stop()
            procs.remove(b)
    finally:
        for ip in ipcs:
            ip.close()
        for p in procs:
            p.stop()


def tilefs_part(rig, kb):
    """T-341 (D-334), T-342 (D-335), the media library organizer's round 0363: a tile is windowed for its
    progress lines and its core. In a fullscreen tiles window a bare tile's core and a view tile's core
    read `fullscreen` false (uosc's `progress=windowed` bar shows there), a picture view tile's slideshow
    line is drawn along its cell's bottom edge with the focus outline on it, and that outline sits
    outside the cell (its bottom 2 rows hold no accent pixel, the row under it does); mpv's f on a bare
    tile and on a view tile's clip toggles the tiles window and the core stays windowed."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilefs"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = []
    for k in (1, 3):
        c = folder / f"c{k}-clip.mkv"
        os.link(CLIPS / "h264-1080p60.mkv", c)
        clips.append(c)
    pics = []
    for i in (1, 2):
        p = folder / f"p{i}.jpg"
        os.link(PICS / f"cc0-camera-0{i}.jpg", p)
        pics.append(p)
    env = rig.env_for("blik-video-tilefs", fresh=True)
    cfg = str(config("tilefs", '\n[view]\nslideshow_progress_color = "255,0,255"\n'))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in (1, 2, 3)]
    procs, ipcs = [], []

    def dial(path):
        ip = Ipc(path, timeout=10)
        ipcs.append(ip)
        return ip

    def tap(k):
        if not has_focus(drv, w):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)

    def focus_on(n):
        """Tab until tile `n` has the focus (three tiles: at most two steps)."""
        for _ in range(3):
            if tile_rects(w)[0] == n:
                return True
            k0 = len(w.lines("blik: tile focus"))
            tap("Tab")
            wait_for(lambda: len(w.lines("blik: tile focus")) > k0, 2)
        return tile_rects(w)[0] == n

    def fs():
        return window_fullscreen(drv, w.proc.pid)

    w = Proc([str(BLIK), "--verbose", "--keys=mpv", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    procs.append(w)
    try:
        dial(win)
        frames_after(w, 0, 2, 3.0)
        procs.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, f"--input-ipc-server={socks[0]}",
                           str(clips[0])], env))
        t1 = dial(socks[0])
        wait_for(lambda: w.lines("blik: tile 1 added"), 10)
        procs.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--keys=mpv", "--config", cfg,
                           f"--input-ipc-server={socks[1]}", "--image-display-duration=30"]
                          + [str(p) for p in pics], env))
        wait_for(lambda: w.lines("blik: tile 2 view up"), 10)
        procs.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--keys=mpv", "--config", cfg,
                           f"--input-ipc-server={socks[2]}", str(clips[1])], env))
        t3 = dial(socks[2])
        up = wait_for(lambda: (t1.get("time-pos") or 0) > 0.5 and (t3.get("time-pos") or 0) > 0.5
                      and len(tile_rects(w)[2]) == 3, 15)
        check("tilefs: a bare tile and a view tile play their clips, a picture view tile beside them",
              up, (t1.get("time-pos"), t3.get("time-pos"), tile_rects(w)[2]))
        tap("F11")
        on = wait_for(lambda: fs() == 1, 3)
        told = wait_for(lambda: t1.get("fullscreen") is False and t3.get("fullscreen") is False, 3)
        check("in a fullscreen tiles window every tile's core reads fullscreen false (D-334: uosc's windowed bar "
              "shows there)", on and told, (fs(), t1.get("fullscreen"), t3.get("fullscreen")))
        # the picture view tile focused: its slideshow line along the cell's bottom edge, the outline outside
        focused = focus_on(2)
        wait_for(lambda: len(tile_rects(w)[2]) == 3, 3)
        x, y, _, _ = window_rect(drv, w.proc.pid)
        r = tile_rects(w)[2][1]
        cx, cy, cw, ch = int(x + r[0]), int(y + r[1]), int(r[2]), int(r[3])
        line = pixels_until(drv, (cx, cy + ch - 2, cw, 2), lambda px: count_rgb(px, MAGENTA) >= 8, 6)
        under = pixels(drv, cx, cy + ch, cw, 2)
        # an outline inside the cell (before T-342) makes all 2 x cw of its bottom rows accent; a few pixels of
        # the photo itself near the accent's blue are not the outline (the first testpc run: 2 of 2546)
        inside = count_rgb(line, ACCENT, tol=12)
        check("a picture view tile's slideshow line shows in a fullscreen tiles window with the focus outline on "
              "(T-341, T-342): magenta in the cell's bottom 2 rows, the outline not there (under a tenth of a row "
              "of accent), the accent outline under the cell",
              focused and count_rgb(line, MAGENTA) >= 8 and inside < cw // 10
              and count_rgb(under, ACCENT, tol=12) >= cw // 2,
              (focused, count_rgb(line, MAGENTA), inside, count_rgb(under, ACCENT, tol=12), cw))
        # mpv's f on the bare tile: the window toggles (off), the core stays windowed
        focus_on(1)
        n0 = len(w.lines("blik: tile 1 asked for fullscreen"))
        tap("f")
        off = wait_for(lambda: fs() == 0, 3)
        check("f on a bare tile toggles the tiles window (off), its core stays windowed (D-334)",
              off and len(w.lines("blik: tile 1 asked for fullscreen")) > n0
              and wait_for(lambda: t1.get("fullscreen") is False, 3), (fs(), t1.get("fullscreen")))
        # mpv's f on the view tile's clip: the window toggles back (on), its core stays windowed
        focus_on(3)
        tap("f")
        back = wait_for(lambda: fs() == 1, 3)
        check("f on a view tile's clip toggles the tiles window (on), its core stays windowed (D-334)",
              back and wait_for(lambda: t3.get("fullscreen") is False, 3), (fs(), t3.get("fullscreen")))
    finally:
        for ip in ipcs:
            ip.close()
        for p in reversed(procs):
            p.stop()
        (SCRATCH / "tilefs.out").write_text("\n".join(w.out) + "\n")


def tileleave_part(rig, kb, ptr):
    """T-343, T-344 (D-336), the media library organizer's round 0363: the tile the pointer leaves hears
    that the mouse left (mpv's MOUSE_LEAVE, so uosc and the OSC hide their bars there): with the pointer
    on tile 1 its core's `mouse-pos` hovers, on tile 2 tile 1's does not and tile 2's does, out of the
    window (onto a neighbour window) neither does. `[video] tile_outline_secs = 1`: the outline hides
    after 1 s of a still pointer and comes back with the next move."""
    drv = rig.driver_env()
    folder = SCRATCH / "tileleave"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = []
    for k in (1, 2):
        c = folder / f"c{k}-clip.mkv"
        os.link(CLIPS / "h264-1080p60.mkv", c)
        clips.append(c)
    pic = folder / "p1.jpg"
    os.link(PICS / "cc0-camera-01.jpg", pic)
    env = rig.env_for("blik-video-tileleave", fresh=True)
    cfg = str(config("tileleave", '\n[video]\ntile_outline_secs = 1\n'))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in (1, 2)]
    procs, ipcs = [], []
    w = None

    def hover(ip):
        mp = ip.get("mouse-pos")
        return mp.get("hover") if isinstance(mp, dict) else None

    try:
        # the neighbour: the pointer leaves the tiles window onto it
        n = Proc([str(BLIK), "--config", cfg, str(pic)], env)
        procs.append(n)
        wait_for(lambda: focused_pid(drv) == n.proc.pid, 10)
        w = Proc([str(BLIK), "--verbose", "--keys=mpv", "--tiles", "--config", cfg, f"--input-ipc-server={win}"],
                 env)
        procs.append(w)
        ipcs.append(Ipc(win, timeout=10))
        ips = []
        for k in (0, 1):
            procs.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, f"--input-ipc-server={socks[k]}",
                               str(clips[k])], env))
            wait_for(lambda: w.lines(f"blik: tile {k + 1} added"), 10)
            ip = Ipc(socks[k], timeout=10)
            ipcs.append(ip)
            ips.append(ip)
        up = wait_for(lambda: all((ip.get("time-pos") or 0) > 0.5 for ip in ips) and len(tile_rects(w)[2]) == 2, 15)
        x, y, _, _ = window_rect(drv, w.proc.pid)
        nx, ny, nw, nh = window_rect(drv, n.proc.pid)
        rects = tile_rects(w)[2]
        if not has_focus(drv, w):
            raise RuntimeError("blik is not focused - pointer not moved")

        def into(r, f=0.5):
            ptr.move_to(x + r[0] + r[2] * (f - 0.1), y + r[1] + r[3] * (f - 0.1))
            ptr.move_to(x + r[0] + r[2] * f, y + r[1] + r[3] * f)
        into(rects[0])
        on1 = wait_for(lambda: hover(ips[0]) is True, 3)
        check("tileleave: the pointer on tile 1 hovers its core", up and on1, (up, hover(ips[0]), rects))
        into(rects[1])
        moved = wait_for(lambda: hover(ips[0]) is False and hover(ips[1]) is True, 3)
        check("the pointer from tile 1 onto tile 2: tile 1's core hears the leave (its mouse-pos hover false), "
              "tile 2's hovers (T-343)", moved, (hover(ips[0]), hover(ips[1])))
        # the outline: 1 s of a still pointer hides it, the next move shows it again (T-344)
        n_hidden = len(w.lines("blik: tile outline hidden"))
        hidden = wait_for(lambda: len(w.lines("blik: tile outline hidden")) > n_hidden, 3)
        n_shown = len(w.lines("blik: tile outline shown"))
        into(rects[1], 0.6)
        shown = wait_for(lambda: len(w.lines("blik: tile outline shown")) > n_shown, 3)
        check("tile_outline_secs = 1: the outline hides after 1 s of a still pointer, the next move shows it "
              "(T-344)", hidden and shown, w.lines("blik: tile outline")[-3:])
        # D-337: the tiles window runs `--keys=mpv` (the controller's), so a right click on a tile is its
        # core's pause, never mpv 0.42's context menu
        if not has_focus(drv, w):
            raise RuntimeError("blik is not focused - right click not sent")
        ptr.click("right")
        paused = wait_for(lambda: ips[1].get("pause") is True, 1.2)
        menu = ips[1].get("user-data/mpv/context-menu/open")
        ptr.click("right")
        resumed = wait_for(lambda: ips[1].get("pause") is False, 1.2)
        check("--keys=mpv: a right click on a tile pauses its video and resumes it, no mpv menu (D-337)",
              paused and resumed and menu is not True and ips[0].get("pause") is False,
              (paused, resumed, menu, ips[0].get("pause"), w.lines("blik: video mouse")[-2:]))
        # out of the window, onto the neighbour: no tile hovers
        ptr.move_to(nx + nw / 2 - 20, ny + nh / 2 - 20)
        ptr.move_to(nx + nw / 2, ny + nh / 2)
        out = wait_for(lambda: hover(ips[0]) is False and hover(ips[1]) is False, 3)
        check("the pointer out of the tiles window: neither tile's core hovers (T-343)", out,
              (hover(ips[0]), hover(ips[1])))
    finally:
        for ip in ipcs:
            ip.close()
        for p in reversed(procs):
            p.stop()
        if w is not None:
            (SCRATCH / "tileleave.out").write_text("\n".join(w.out) + "\n")


def viewtile_beside(rig, folder, env, cfg, pics, ptr):
    """H-112: with another window beside it the tiles window is half the screen and its two tiles stack;
    a view tile's clip must fill its cell. 0.6.74 rendered the view's first frames at the window's size
    (its cell not yet known) and libmpv drew broken frames for good after: a few lit rectangles, the
    rest black. Four shots of the clip's cell 1 s apart, each at least 90 % lit (the CC0 AV1 aerial of
    the owner's test when present: night, so "lit" is any channel over 12). Then T-352 (D-337): a right
    click on that view tile's video, `--keys=mpv` as the controller starts it, pauses it and the next
    resumes it, and mpv 0.42's context menu never opens."""
    drv = rig.driver_env()
    av1 = bench_sets.SETS / "public-videos-1" / "vhd-leningradskaya-aerial-av1.mkv"
    if av1.exists():
        av1 = bench_sets.stage("public-videos-1", STAGE, [av1.name]) / av1.name
    clip = folder / ("b-aerial.mkv" if av1.exists() else "b-clip.mkv")
    shutil.copy(av1 if av1.exists() else CLIPS / "h264-1080p60.mkv", clip)
    win = folder / "b.sock"
    procs = []
    try:
        # the neighbour: a plain blik on a picture splits the workspace as the owner's terminal did
        n = Proc([str(BLIK), "--config", cfg, str(pics[0])], env)
        procs.append(n)
        wait_for(lambda: focused_pid(drv) == n.proc.pid, 10)
        w = Proc([str(BLIK), "--verbose", "--keys=mpv", "--tiles", "--config", cfg, f"--input-ipc-server={win}"],
                 env)
        procs.append(w)
        wait_for(lambda: win.exists(), 5)
        procs.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--keys=mpv", "--config", cfg,
                           f"--input-ipc-server={folder / 'b1.sock'}", str(pics[1])], env))
        wait_for(lambda: w.lines("blik: tile 1 view up"), 10)  # tile 1 first, then tile 2
        procs.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--keys=mpv", "--config", cfg,
                           f"--input-ipc-server={folder / 'b2.sock'}", str(clip), str(pics[0])], env))
        up = wait_for(lambda: w.lines("blik: tile 2 view up") and len(tile_rects(w)[2]) == 2, 10)
        b2 = Ipc(folder / "b2.sock")
        wait_for(lambda: (b2.get("time-pos") or 0) > 1.0, 9)  # the view tile's clip plays
        x, y, ww, wh = window_rect(drv, w.proc.pid)
        rects = sorted(tile_rects(w)[2], key=lambda r: (r[1], r[0]))
        lit = []
        if up and len(rects) == 2:
            r = rects[1]
            for _ in range(4):
                px = pixels(drv, int(x + r[0] + 4), int(y + r[1] + 4), int(r[2] - 8), int(r[3] - 8))
                idx = range(0, len(px) - 2, 3 * 7)
                lit.append(round(sum(1 for i in idx if max(px[i], px[i + 1], px[i + 2]) > 12) / len(idx), 3))
                hold(1.0, "measured: the 1 s step between the four shots")
        check("beside another window, a view tile's clip fills its cell (each shot at least 90 % lit; H-112)",
              len(lit) == 4 and min(lit) >= 0.9, (f"{ww}x{wh}", [tuple(int(v) for v in r) for r in rects], lit))
        # T-352 (D-337): the view tile's own App reads `--keys=mpv` (main.rs App::new builds it from the
        # config after `--keys`), so a right click on its video is the pause, never mpv's context menu
        paused = resumed = menu = None
        if up and len(rects) == 2:
            r = rects[1]
            ptr.move_to(x + r[0] + r[2] * 0.4, y + r[1] + r[3] * 0.4)
            ptr.move_to(x + r[0] + r[2] * 0.5, y + r[1] + r[3] * 0.5)
            if not has_focus(drv, w):
                raise RuntimeError("blik is not focused - right click not sent")
            ptr.click("right")
            paused = wait_for(lambda: b2.get("pause") is True, 1.2)
            menu = b2.get("user-data/mpv/context-menu/open")
            ptr.click("right")
            resumed = wait_for(lambda: b2.get("pause") is False, 1.2)
        b2.close()
        check("--keys=mpv: a right click on a view tile's video pauses it and resumes it, no mpv menu (T-352)",
              bool(paused) and bool(resumed) and menu is not True,
              (paused, resumed, menu, w.lines("blik: video mouse")[-2:]))
    finally:
        for p in reversed(procs):
            p.stop()


# The aerial's four codecs, twice: every frame of it is lit (any channel over 12), so a cell under 90 %
# lit is a drawing fault, not the clip (granvia-snow's own frames read 0.90, its cells 0.86 after a
# reshape with nothing broken; H-112's broken cells read 0.03-0.05).
CV_CLIPS = ("vhd-leningradskaya-aerial-av1.mkv", "vhd-leningradskaya-aerial-h264.mp4",
            "vhd-leningradskaya-aerial-hevc10.mkv", "vhd-leningradskaya-aerial-source.webm") * 2


def collage_rects(b):
    """The rectangles of the collage's latest page line, in placement order (window coordinates)."""
    for line in reversed(b.out):
        m = re.match(r"blik: collage \S+ \d+ cells cursor \d+: (.*)$", line)
        if m:
            return [tuple(float(v) for v in r.split(",")) for r in m.group(1).split()]
    return []


def collage_cursor(b):
    """The cursor's place in the collage's latest page line (None before one)."""
    for line in reversed(b.out):
        m = re.match(r"blik: collage \S+ \d+ cells cursor (\d+): ", line)
        if m:
            return int(m.group(1))
    return None


def collage_playing(b):
    """{id: (x, y, w, h)} of the latest `blik: collage playing` line."""
    for line in reversed(b.out):
        if line.startswith("blik: collage playing"):
            out = {}
            for tok in line[len("blik: collage playing"):].split():
                i, r = tok.split(":")
                out[i] = tuple(float(v) for v in r.split(","))
            return out
    return {}


def painting(b, n0):
    """A FAIL's detail on whether `b`'s window painted since its output line `n0` (T-278 .. T-280): its frame
    lines (count, the first and last one's age now), its cores' vupdate / vpass / vframe and video load lines,
    and its `blik: why:` repaint lines (source lines and counts only)."""
    after = b.out[n0:]
    frames = [int(x.split("unix_ms=")[1].split()[0]) for x in after if suite_waits.FRAME.match(x)]
    now_ms = round(time.time() * 1000)
    return (f"{len(frames)} window frames, the first {now_ms - frames[0] if frames else None} and the last "
            f"{now_ms - frames[-1] if frames else None} ms ago; "
            + ", ".join(f"{sum(1 for x in after if x.startswith(f'blik: {k} '))} {k}"
                        for k in ("vupdate", "vpass", "vframe", "video load"))
            + f"; why: {[x[len('blik: why: '):] for x in after if x.startswith('blik: why: ')][:6]}")


def vpasses(b, n0):
    """T-279: the viewer core's loads before line `n0`, and its first passes after it as `n:new_frame/draw/
    fresh` (1 / 0), `fresh` a new or resized texture: a texture changed before libmpv's first frame is
    T-258's black (journal 0316)."""
    before = sum(1 for x in b.out[:n0] if x.startswith("blik: video load "))
    passes = []
    for x in b.out[n0:]:
        if m := re.match(r"blik: vpass unix_ms=\d+ n=(\d+) new_frame=(\w+) draw=(\w+) fresh=(\w+)", x):
            passes.append(m.group(1) + ":" + "/".join("1" if v == "true" else "0" for v in m.groups()[1:]))
    return f"{before} video loads before; passes {passes[:16]}"


def core_order(b, n0):
    """T-279: the order after output line `n0` of the cells' closes and the viewer core's start, as tokens:
    `stopN` a cell's core told to stop, `vo:gone/still Nms` a core's vo let go, `freed Nms` its render context
    freed, `UP` a core made (its hwdec interop loaded), `load` a file loaded, `ff N` a cell's first frame. Whether
    the six cells' VA teardown overlaps the viewer's interop start (a lead, UNVERIFIED)."""
    out = []
    for x in b.out[n0:]:
        if m := re.match(r"blik: collage cell (stop|first frame) (\S+)", x):
            out.append(("stop" if m.group(1) == "stop" else "ff ") + m.group(2))
        elif m := re.match(r"blik: video close vo (gone|still up) in (\d+) ms", x):
            out.append(f"vo:{m.group(1).split()[0]} {m.group(2)}ms")
        elif m := re.match(r"blik: video render context freed in (\d+) ms", x):
            out.append(f"freed {m.group(1)}ms")
        elif x.startswith("blik: video core up "):
            out.append("UP")
        elif x.startswith("blik: video load "):
            out.append("load")
    return out[:40]


def collage_plays(b):
    """[(id, position, mute)] of every `blik: collage cell plays` line so far."""
    out = []
    for line in b.lines("blik: collage cell plays "):
        m = re.match(r"blik: collage cell plays (\S+) at (\d+) mute (yes|no)", line)
        if m:
            out.append((m.group(1), int(m.group(2)), m.group(3)))
    return out


def collage_page(name):
    """SCRATCH/NAME holding T-209's page: two CC0 photos (a1, a2) and the 8 CC0 1080p clips (v1..v8), each a hard
    link from the staged sets; None after a FAIL when the clips are not there."""
    src = bench_sets.SETS / "public-videos-1"
    if not check("the CC0 videos are there (python -I bench/make-sets.py --set public-videos-1)",
                 all((src / n).exists() for n in CV_CLIPS)):
        return None
    src = bench_sets.stage("public-videos-1", STAGE, CV_CLIPS)
    folder = SCRATCH / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    os.link(PICS / "cc0-camera-01.jpg", folder / "a1.jpg")
    os.link(PICS / "cc0-camera-02.jpg", folder / "a2.jpg")
    for k, n in enumerate(CV_CLIPS, 1):
        os.link(src / n, folder / f"v{k}{Path(n).suffix}")
    return folder


def collageload_part(rig, kb):
    """T-243: the load while six collage cells play (T-209's page), the window's frame gaps and blik's CPU over
    5 s. It runs alone on rig 1 (SOLO_PARTS): beside three other rigs' videos the gaps FAILed 2 of 3 runs
    (75, 180, 122 ms), alone 6 of 6 at 8.2-8.8 ms (journal 0302)."""
    drv = rig.driver_env()
    folder = collage_page("collageload")
    if folder is None:
        return
    env = rig.env_for("blik-video-collageload", fresh=True)
    cfg = str(config("collageload", '\n[collage]\ncount = 10\n'))
    b = Proc([str(BLIK), "--verbose", "--config", cfg, str(folder)], env)
    try:
        wait_for(lambda: has_focus(drv, b), 10)
        wait_for(lambda: b.lines("blik: first-paint"), 15)
        if not has_focus(drv, b):
            raise RuntimeError("collageload: blik not focused - w not sent")
        n0 = len(b.out)
        kb.tap("w")
        key_taken(b, n0, 1.5)
        six = wait_for(lambda: sorted(p for _, p, _ in collage_plays(b)) == [2, 3, 4, 5, 6, 7], 20)
        if not check("collageload: w over 8 clips and 2 photos at count 10 plays six cells", six,
                     collage_plays(b)):
            return
        frames_after(b, last_index(b, "blik: collage cell plays "), 10, 3.0)  # the six drawn, playing
        since = int(time.time() * 1000)
        t0 = cpu_ticks(b.proc.pid)
        hold(5.0, "measured: 5 s of six cells playing, CPU and frame gaps")
        cpu = (cpu_ticks(b.proc.pid) - t0) / TICK / 5.0 * 100
        gaps = frame_gaps(b, since)
        check("while six cells play, the window's frame gaps are at most 33 ms",
              gaps and max(gaps) <= 33.0, (len(gaps), max(gaps) if gaps else None))
        print(f"  six cells: CPU {cpu:.1f} % of a core, RSS {rss_kb(b.proc.pid) // 1024} MB "
              f"(S28's six tiles, other clips: 13.1 %, 368 MB)", flush=True)
    finally:
        b.stop()

# T-285: the owner's h139 route (blik.log of H-139) up to the two keys whose first new core went black on
# 0.6.97 in 10 of 10 runs: space (page 2's one video started at 2517x1416) and the Backspace after it (page
# 1's first video, row 1 place 3)
BLACKHEAL_ROUTE = (["w"] + ["Right"] * 9 + ["Left", "Right"] + ["Left"] * 4 + ["Right"] * 4
                   + ["minus", "BackSpace", "Right", "Right", "space", "BackSpace"])
BLACKHEAL_CHECKS = {24: "space to page 2", 25: "Backspace to page 1"}


def blackheal_part(rig, kb):
    """T-285, T-529: no cell of the collage stays black. On 0.6.97 the first core started after a close did (the
    owner's route, h140), because libmpv drew with egui's blending on. The route's 26 keys on T-209's page
    with libmpv's log (each cell's `-cellN`): each key waits for its new cores' first frames and their 1 s lit
    sample, both events; after the two keys that blacked a core on 0.6.97, every playing cell must show lit on
    screen within 6 s. Then the pictures the collage held back (D-317): Right to a2.jpg, Enter shows it full size,
    lit; Enter back to the page, Left to a1.jpg, Esc closes the collage and the window shows a1, lit (Esc on a
    full-size cell would close the collage, D-262)."""
    drv = rig.driver_env()
    folder = collage_page("blackheal")
    if folder is None:
        return
    env = rig.env_for("blik-video-blackheal", fresh=True)
    cfg = str(config("blackheal", "\n[collage]\ncount = 10\n"))
    log = SCRATCH / "blackheal.log"
    for f in SCRATCH.glob("blackheal.log*"):
        f.unlink()
    b = Proc([str(BLIK), "--verbose", f"--log-file={log}", "--config", cfg, str(folder)], env)

    def cell_lit_line(n):
        f = Path(f"{log}-cell{n}")
        return f.exists() and " lit " in f.read_text(errors="replace")

    def shot(r):
        x, y, _, _ = window_rect(drv, b.proc.pid)
        return (int(x + r[0] + 4), int(y + r[1] + 4), int(r[2] - 8), int(r[3] - 8))

    try:
        wait_for(lambda: has_focus(drv, b), 10)
        wait_for(lambda: b.lines("blik: first-paint"), 15)
        for step, k in enumerate(BLACKHEAL_ROUTE):
            if not has_focus(drv, b):
                raise RuntimeError(f"blackheal: blik not focused - {k} not sent")
            n0, cores0 = len(b.out), len(b.lines("blik: collage cell plays "))
            kb.tap(k)
            key_taken(b, n0, 1.5)
            # each route key lays the collage out again (its cursor or page line); the cores it starts or
            # stops print in the frames after that line
            laid = wait_for(lambda: any(re.match(r"blik: collage \S+ \d+ cells cursor ", x) for x in b.out[n0:]), 3)
            at = max(i for i, x in enumerate(b.out) if re.match(r"blik: collage \S+ \d+ cells cursor ", x)) if laid else n0
            frames_after(b, at, 2, 3)
            new = [x.split()[4] for x in b.out[n0:] if x.startswith("blik: collage cell plays ")]
            came = wait_for(lambda: all(f"blik: collage cell first frame {i}" in b.out[n0:] for i in new), 10)
            cores = len(b.lines("blik: collage cell plays "))
            sampled = wait_for(lambda: all(cell_lit_line(n) for n in range(cores0 + 1, cores + 1)), 6)
            if step not in BLACKHEAL_CHECKS:
                if not (laid and came and sampled):
                    check(f"blackheal: key {step + 1} ({k}): laid out, its new cores drew and took their 1 s sample",
                          False, {"laid out": laid, "new": new, "came": came, "sampled": sampled})
                    return
                continue
            playing = collage_playing(b)
            lit = {}

            def all_lit():
                for i, r in playing.items():
                    lit[i] = lit_share(pixels(drv, *shot(r)))
                return bool(playing) and all(v >= 0.85 for v in lit.values())

            ok = wait_for(all_lit, 6)
            check(f"blackheal: after {BLACKHEAL_CHECKS[step]} every playing cell shows lit >= 0.85 within 6 s (T-285, "
                  f"T-529)", came and ok, {"lit": lit, "first frames": came})

        def picture_lit():
            x, y, w, h = window_rect(drv, b.proc.pid)
            return lit_share(pixels(drv, int(x + w * 0.2), int(y + h * 0.2), int(w * 0.6), int(h * 0.6)))

        # D-317: the list's current picture the collage held back goes up when a cell goes full size or the
        # collage closes; each key waits for its own line, then the window's middle is read until lit
        for keys, line, name, what in ((["Right", "Return"], "blik: collage full size", "a2.jpg",
                                        "Enter shows a2.jpg full size"),
                                       (["Return", "Left", "Escape"], "blik: collage off", "a1.jpg",
                                        "Enter back to the page, Left, Esc closes the collage onto a1.jpg")):
            n0 = len(b.out)
            for k in keys:
                if not has_focus(drv, b):
                    raise RuntimeError(f"blackheal: blik not focused - {k} not sent")
                n1 = len(b.out)
                kb.tap(k)
                key_taken(b, n1, 1.5)
            came = wait_for(lambda: any(x.startswith(line) for x in b.out[n0:]), 3)
            lit = [0.0]

            def shown():
                lit[0] = picture_lit()
                return lit[0] >= 0.5

            ok = wait_for(shown, 5)
            showing = [x[:90] for x in b.out[n0:] if x.startswith("blik: showing ") and name in x]
            check(f"blackheal: {what}, the window's middle lit >= 0.5 within 5 s (D-317)", came and ok,
                  {"line": came, "lit": lit[0], "showing": showing[:1]})
    finally:
        b.stop()
        (SCRATCH / "blackheal-blik.log").write_text("\n".join(b.out) + "\n")  # a FAIL's lines, beside the logs


def lit_share(px):
    idx = range(0, len(px) - 2, 3 * 7)
    return round(sum(1 for i in idx if max(px[i], px[i + 1], px[i + 2]) > 12) / max(1, len(idx)), 3)


def short_clip(path, secs):
    """A small generated clip of `secs` (testsrc2 + a tone), for the loop and the slideshow."""
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"testsrc2=size=640x360:rate=30:duration={secs}",
                    "-f", "lavfi", "-i", f"sine=frequency=440:duration={secs}", "-c:v", "libx264", "-pix_fmt",
                    "yuv420p", "-c:a", "aac", "-shortest", str(path)], check=True, stdin=subprocess.DEVNULL)


def collagevideo_part(rig, kb, ptr):
    """T-209, D-262: the collage's video cells. 8 CC0 1080p clips and 2 photos at count 10: six cells play
    (the cursor's first, then the page order), the other two show their still frame, the photos stay; the
    sound follows the cursor under `focused` and stays the cores' own under `--tile-sound=all`; the wheel
    over a cell sets that cell's volume; a reshape keeps every playing cell drawn; Enter plays a cell full
    size; a mark acts, Delete is refused (T-072); a clip loops in its cell; the slideshow waits for a video
    cell's one full play; w, Esc and q end every cell's core; a view tile's collage plays too."""
    drv = rig.driver_env()
    words = re.findall(r"[a-z0-9-]+", subprocess.run([str(BLIK), "--version"], capture_output=True,
                                                     text=True).stdout)
    check("--version names video-collage (a controller gates on it)", "video-collage" in words, " ".join(words))
    folder = collage_page("collagevideo")
    if folder is None:
        return
    env = rig.env_for("blik-video-collage", fresh=True)
    cfg = str(config("collagevideo", '\n[collage]\ncount = 10\n\n[view]\nslideshow_secs = 1\n'))
    procs = []

    # CV_HWDEC=no (or another hwdec) plays every core of the part under that hwdec through a profile, to set
    # T-279's black viewer beside libmpv's vaapi interop (T-258); unset, the part runs as blik's default
    hw_flags = []
    if os.environ.get("CV_HWDEC"):
        mpvdir = SCRATCH / "collagevideo-mpv"
        shutil.rmtree(mpvdir, ignore_errors=True)
        mpvdir.mkdir(parents=True)
        (mpvdir / "mpv.conf").write_text(f"[cv]\nhwdec={os.environ['CV_HWDEC']}\n")
        hw_flags = [f"--mpv-config={mpvdir}", "--mpv-profile=cv"]
    # CV_MESA=<value>: Mesa's MESA_EXTENSION_OVERRIDE for the part's bliks (T-279: `-GL_EXT_EGL_image_storage`
    # makes mpv's dmabuf interop import through GL_OES_EGL_image, its log line says which)
    if os.environ.get("CV_MESA"):
        env = dict(env, MESA_EXTENSION_OVERRIDE=os.environ["CV_MESA"])
    # libmpv's log of the first launch's viewer core (the Enter check's blik), always: T-279's signature is its
    # `blik: render ... lit` samples of blik's framebuffer (D-315); CV_LOG=1 logs every launch's (a cell's
    # goes beside it, `-cellN`)
    vlog = SCRATCH / "collagevideo-viewer-1.log"
    launches = []

    def start(*args):
        launches.append(1)
        log = ([f"--log-file={SCRATCH / f'collagevideo-viewer-{len(launches)}.log'}"]
               if os.environ.get("CV_LOG") or len(launches) == 1 else [])
        b = Proc([str(BLIK), "--verbose", "--config", cfg] + hw_flags + log + [str(a) for a in args], env)
        procs.append(b)
        wait_for(lambda: has_focus(drv, b), 10)
        return b

    def tap(b, k):
        if not has_focus(drv, b):
            raise RuntimeError(f"blik not focused - {k} not sent")
        n0 = len(b.out)
        kb.tap(k)
        key_taken(b, n0, 1.5)

    def shot(b, r):
        x, y, _, _ = window_rect(drv, b.proc.pid)
        return pixels(drv, int(x + r[0] + 4), int(y + r[1] + 4), int(r[2] - 8), int(r[3] - 8))

    plays = collage_plays

    try:
        # ---- the page: six play, two stills, two photos ----
        sock = folder / "a.sock"
        b = start(f"--input-ipc-server={sock}", folder)
        wait_for(lambda: b.lines("blik: first-paint"), 15)
        tap(b, "w")
        six = wait_for(lambda: sorted(p for _, p, _ in plays(b)) == [2, 3, 4, 5, 6, 7], 20)
        hold(0.5, "measured: 0.5 s after the six in which no seventh cell may start")
        pl = plays(b)
        check("w over 8 clips and 2 photos at count 10: six cells play, positions 2-7 (the page order)",
              six and sorted(p for _, p, _ in pl) == [2, 3, 4, 5, 6, 7], pl)
        check("the cursor is on a photo, so every playing cell starts muted (tile_sound focused)",
              pl and all(m == "yes" for _, _, m in pl), pl)
        rects = collage_rects(b)
        playing = collage_playing(b)
        a = {i: shot(b, r) for i, r in playing.items()}
        hold(2.0, "measured: 2 s over which each playing cell must change")
        z = {i: shot(b, r) for i, r in playing.items()}
        lit = {i: (lit_share(a[i]), lit_share(z[i])) for i in a}
        mov = {i: moved(a[i], z[i]) for i in a}
        check("each playing cell is at least 90 % lit in two shots 2 s apart", len(lit) == 6
              and all(min(v) >= 0.9 for v in lit.values()), lit)
        check("each playing cell changes over 2 s (its video plays)", len(mov) == 6
              and all(v > 100 for v in mov.values()), mov)
        stills = wait_for(lambda: len(collage_rects(b)) == 10
                          and all(lit_share(shot(b, collage_rects(b)[i])) >= 0.9 for i in (8, 9)), 8)
        rects = collage_rects(b)
        check("the other two video cells show their still frame, lit, and no core plays them",
              stills and not any(p in (8, 9) for _, p, _ in plays(b)),
              [lit_share(shot(b, rects[i])) for i in (8, 9)] if len(rects) == 10 else rects)
        ph_a = [shot(b, rects[i]) for i in (0, 1)] if len(rects) == 10 else []
        hold(1.5, "measured: 1.5 s over which the photo cells must not change")
        ph_z = [shot(b, rects[i]) for i in (0, 1)] if len(rects) == 10 else []
        check("the photo cells are lit and unchanged", len(ph_a) == 2
              and all(lit_share(x) >= 0.5 for x in ph_a) and all(differ(x, y) < 1.0 for x, y in zip(ph_a, ph_z)),
              [round(differ(x, y), 2) for x, y in zip(ph_a, ph_z)])
        # the load while six play (frame gaps, CPU) is its own part, alone on its rig: collageload (T-243)
        # ---- the sound follows the cursor ----
        ids = {p: i for i, p, _ in plays(b)}
        tap(b, "Right")
        tap(b, "Right")
        on2 = wait_for(lambda: b.lines(f"blik: collage cell sound {ids.get(2)} on"), 3)
        tap(b, "Right")
        moved_sound = wait_for(lambda: b.lines(f"blik: collage cell sound {ids.get(3)} on")
                               and b.lines(f"blik: collage cell sound {ids.get(2)} off"), 3)
        check("the cursor on a video cell unmutes it; Right moves the sound to the next cell",
              on2 and moved_sound, [x for x in b.out if x.startswith("blik: collage cell sound")])
        # ---- the wheel over a playing cell: its own volume ----
        r3 = collage_playing(b).get(ids.get(3))
        if r3:
            x, y, _, _ = window_rect(drv, b.proc.pid)
            n0 = len(b.out)
            ptr.move_to(int(x + r3[0] + r3[2] / 2), int(y + r3[1] + r3[3] / 2))
            frames_after(b, n0, 2, 0.9)  # the hover seen by a frame
            if not has_focus(drv, b):
                raise RuntimeError("blik not focused - wheel not sent")
            ptr.scroll(3)
        vol = wait_for(lambda: b.lines(f"blik: collage cell volume {ids.get(3)} "), 4)
        others = [x for x in b.lines("blik: collage cell volume ") if not x.startswith(
            f"blik: collage cell volume {ids.get(3)} ")]
        last = float(b.lines(f"blik: collage cell volume {ids.get(3)} ")[-1].split()[-1]) if vol else None
        check("the wheel down over a playing cell lowers that cell's volume only",
              vol and last is not None and last < 100 and not others, (last, others))
        # ---- a reshape keeps every playing cell drawn ----
        worst, late, took, gap = {}, {}, {}, {}
        n0 = len(b.out)
        for k in ("minus", "space", "BackSpace", "equal", "v"):
            n_prev, n0, t_key = n0, len(b.out), time.monotonic()  # n_prev: the key before's first line
            tap(b, k)

            def lowest():
                return min((lit_share(shot(b, r)) for r in collage_playing(b).values()), default=None)

            # the check's own bar: every playing cell at least 90 % lit within 1 s of the key
            if wait_for(lambda: (v := lowest()) is not None and v >= 0.9, 1.0):
                took[k] = round(time.monotonic() - t_key, 2)  # T-277: the margin, key to every cell lit
            worst[k] = lowest()

            def settled(n0=n0):
                """The key's page is in place: a `collage playing` line after its last layout line, so the
                pass that starts and stops the new page's cores ran. A page turn's closes take one pass
                (each core's vo first, T-267); a key sent inside it lands after cores the page started
                (T-281: Backspace inside space's pass stopped page 2's new core before its first frame)."""
                after = b.out[n0:]
                lay = [j for j, x in enumerate(after) if x.startswith("blik: collage ") and " cells cursor " in x]
                return bool(lay) and any(x.startswith("blik: collage playing") for x in after[lay[-1] + 1:])

            if not wait_for(settled, 5.0):
                late.setdefault(k, {})["page not in place after s"] = 5.0
            started = {m.group(1) for x in b.out[n0:] if (m := re.match(r"blik: collage cell plays (\S+) ", x))}
            if worst[k] is None or worst[k] < 0.9:
                # T-277: a miss names the dark cells, whether each core started after the key, and when
                # every cell was lit (looked for 5 s more); the bar stays the check's
                shares = {i: lit_share(shot(b, r)) for i, r in collage_playing(b).items()}
                lit = wait_for(lambda: (v := lowest()) is not None and v >= 0.9, 5.0)
                late[k] = {"dark": {i: (v, "started after the key" if i in started else "playing before")
                                    for i, v in shares.items() if v < 0.9},
                           "cores started": len(started),
                           "all lit after s": round(time.monotonic() - t_key, 2) if lit else None}
            if started:
                # T-277: a new core's cell keeps its still until the core drew a video frame, so from
                # all lit to every new core's first frame no sample is dark
                seen = []

                def live(n0=n0):
                    """The cores started after the key whose last line is still `plays`: a core the page turn
                    started and stopped before it drew (its cell no longer playing) has no first frame to
                    wait for (desktop p7, p9, p11: 7 cores started on Backspace, 6 play)."""
                    last = {}
                    for x in b.out[n0:]:
                        if m := re.match(r"blik: collage cell (plays|stop) (\S+)", x):
                            last[m.group(2)] = m.group(1)
                    return {i for i, s in last.items() if s == "plays"}

                def firsts(n0=n0, seen=seen):
                    seen.append(lowest())
                    return all(f"blik: collage cell first frame {i}" in b.out[n0:] for i in live(n0))

                came = wait_for(firsts, 10.0)
                dropped = [i for i in started if i not in live(n0)
                           and f"blik: collage cell first frame {i}" not in b.out[n0:]]
                if dropped:
                    # T-281: the order of the starts, stops and the layout's cursor from the key before
                    order = []
                    for j, x in enumerate(b.out[n_prev:], n_prev):
                        if j == n0:
                            order.append(f"<{k}>")
                        if m := re.match(r"blik: collage cell (plays|stop) (\S+)(?: at (\d+))?", x):
                            order.append(f"{m.group(1)} {m.group(2)}" + (f"@{m.group(3)}" if m.group(3) else ""))
                        elif x.startswith("blik: collage ") and " cells cursor " in x:
                            order.append("layout " + x.split(" cells ", 1)[0].rsplit(" ", 1)[1] + " cells cursor "
                                         + x.split(" cells cursor ", 1)[1].split(":", 1)[0])
                    print(f"NOTE  collagevideo: {k} started {len(started)} cores, {len(dropped)} stopped before "
                          f"its first frame: {order[-40:]}", flush=True)
                gap[k] = (min((v for v in seen if v is not None), default=None), len(seen),
                          f"{len(started)} new cores" + (f", {len(dropped)} stopped before a frame" if dropped
                                                         else "") + ("" if came else ", a first frame missing"))
        check("-, space, Backspace, + and v while playing: every playing cell at least 90 % lit within 1 s",
              all(v is not None and v >= 0.9 for v in worst.values()), (worst, took, late) if late else (worst, took))
        check("a cell whose core starts shows its still until the core's first frame, never dark (T-277)",
              gap and all(g[0] is not None and g[0] >= 0.9 and "missing" not in g[2] for g in gap.values()), gap)
        # ---- a mark, a refused Delete ----
        stops = len(b.lines("blik: collage cell stop "))
        tap(b, "m")
        marked = wait_for(lambda: b.lines("blik: marked 1"), 2)
        tap(b, "Delete")
        refused = wait_for(lambda: any("not in the collage" in x for x in b.lines("blik: alert ")), 2)
        hold(1.0, "measured: 1 s after Delete in which no cell may stop")
        check("m marks the cursor's cell; Delete prints the collage's refusal (T-072) and no cell stops",
              marked and refused and len(b.lines("blik: collage cell stop ")) == stops,
              (b.lines("blik: marked")[-1:], b.lines("blik: alert ")[-1:]))
        # ---- Enter: full size in the viewer's core, and back ----
        # the page turns above leave the cursor on the page's first cell, a photo (a1, a2 sort first)
        for _ in range(4):
            if (collage_cursor(b) or 0) >= 2:
                break
            tap(b, "Right")
        n_plays = len(plays(b))
        n_ret = len(b.out)
        tap(b, "Return")
        full = wait_for(lambda: len(b.lines("blik: collage cell stop ")) >= stops + 6, 4)
        x, y, ww, wh = window_rect(drv, b.proc.pid)
        middle = (x + ww // 4, y + wh // 4, ww // 2, wh // 2)
        area_lit = lit_share(pixels_until(drv, middle, lambda g: lit_share(g) >= 0.9, 6.0))
        ip = Ipc(sock, timeout=5)
        try:
            # the socket's first read only asks libmpv (D-243): None until its first event
            wait_for(lambda: ip.get("mute") is not None, 3)
            mute = ip.get("mute")
            shown = ip.get("path") or ""
            # T-279: on a FAIL, whether the viewer's clip moves and the window painted since Enter
            p0 = ip.get("time-pos")
            pos = (p0, wait_for(lambda: (v := ip.get("time-pos")) is not None and v != p0 and v, 1.0),
                   ip.get("hwdec-current"))
        finally:
            ip.close()
        # the viewer's libmpv log, its render samples (lit shares of blik's framebuffer) and VO lines
        vlines = vlog.read_text(errors="replace").splitlines() if vlog.exists() else []
        vlines = [x.split("] ", 1)[-1] for x in vlines if re.search(r"blik: render |VO: \[|Using hardware decoding", x)]
        enter = ("Enter on a video cell plays it full size with sound: the cells' cores end, the window's middle"
                " is lit, the viewer plays the clip unmuted")
        plays_ok = full and mute is False and Path(shown).name.startswith("v")
        detail = (len(b.lines("blik: collage cell stop ")) - stops, area_lit, mute, Path(shown).name,
                  f"time-pos, time-pos, hwdec {pos}", painting(b, n_ret), vpasses(b, n_ret), vlines[-12:])
        # T-283: a loop under CV_HWDEC shows the hwdec its cores took on every run, PASS or FAIL
        if os.environ.get("CV_HWDEC"):
            print(f"NOTE  collagevideo: CV_HWDEC={os.environ['CV_HWDEC']}: the viewer's hwdec-current {pos[2]}", flush=True)
        check(enter, plays_ok and area_lit >= 0.9, detail)
        # T-279: every run's order, so a PASS sets beside a FAIL
        print(f"NOTE  collagevideo: Enter's closes and start, in order: {core_order(b, n_ret)}", flush=True)
        tap(b, "Return")
        back = wait_for(lambda: len(plays(b)) >= n_plays + 6, 10)
        check("Enter again: the page and its six cells play again", back, len(plays(b)) - n_plays)
        # ---- w closes: every core ends ----
        live = len(collage_playing(b))
        stops = len(b.lines("blik: collage cell stop "))
        tap(b, "w")
        ended = wait_for(lambda: len(b.lines("blik: collage cell stop ")) >= stops + live, 4)
        check("w closes the collage and every cell's core ends", live == 6 and ended,
              (live, len(b.lines("blik: collage cell stop ")) - stops))
        # ---- w on the clip opens it again (D-264); Esc closes it too; q quits with it open ----
        on = len(b.lines("blik: collage on"))
        tap(b, "w")
        again = wait_for(lambda: len(b.lines("blik: collage on")) > on and len(collage_playing(b)) == 6, 15)
        check("w on the clip the collage closed on opens it again, six cells play (D-264)", again,
              (len(b.lines("blik: collage on")) - on, len(collage_playing(b))))
        stops = len(b.lines("blik: collage cell stop "))
        tap(b, "Escape")
        esc = wait_for(lambda: len(b.lines("blik: collage cell stop ")) >= stops + 6, 4)
        tap(b, "w")
        wait_for(lambda: len(collage_playing(b)) == 6, 15)
        qstops = len(b.lines("blik: collage cell stop "))
        tap(b, "q")
        code = exit_code(b.proc, 8)
        check("Esc closes the collage and its cores end; q with the collage open quits blik with 0",
              esc and code == 0, (esc, code))
        # T-283: q's exit closes each cell's core first (on 0.6.99 they still decoded while the process
        # ended: a SIGSEGV in vaGetImage on vaapi-copy, once in 7 runs)
        # (the reader thread may still hand over blik's last lines after the exit)
        wait_for(lambda: len(b.lines("blik: collage cell stop ")) - qstops >= 6, 2)
        atq = len(b.lines("blik: collage cell stop ")) - qstops
        check("q with the collage open stops each of its six cores before blik exits (T-283)", atq >= 6, atq)
        # ---- a folder of clips only: w opens the collage by key (D-264) ----
        only = SCRATCH / "collagevideo-only"
        shutil.rmtree(only, ignore_errors=True)
        only.mkdir(parents=True)
        for k in (1, 2, 3):
            os.link(folder / f"v{k}{Path(CV_CLIPS[k - 1]).suffix}", only / f"v{k}{Path(CV_CLIPS[k - 1]).suffix}")
        (only / "v4.edl").write_text("# mpv EDL v0\nhttp://127.0.0.1:9/a.mp4,0,1\n")
        b = start(only)
        wait_for(lambda: b.lines("blik: vframe "), 15)  # a video first: no `first-paint` line
        tap(b, "w")
        three = wait_for(lambda: len(plays(b)) >= 3, 15)
        # T-579: a list that names an address, which blik does not hand over, was given a new core in every frame
        frames_after(b, last_index(b, "blik: collage cell plays "), 30, 3.0)
        told = [x for x in b.lines("blik: alert ") if "cannot open" in x]
        check("a clip blik does not hand to libmpv is tried once, not in every frame", len(told) == 1, told[:3])
        tap(b, "w")
        shut = wait_for(lambda: len(b.lines("blik: collage cell stop ")) >= 3, 4)
        check("a folder of three clips: w on the first opens the collage, three cells play, w closes it",
              three and shut, (len(plays(b)), len(b.lines("blik: collage cell stop "))))
        tap(b, "q")
        exit_code(b.proc, 8)
        # ---- --tile-sound=all: blik mutes none ----
        b = start("--tile-sound=all", folder)
        wait_for(lambda: b.lines("blik: first-paint"), 15)
        tap(b, "w")
        wait_for(lambda: len(plays(b)) >= 6, 20)
        tap(b, "Right")
        tap(b, "Right")
        hold(1.0, "measured: 1 s after the cursor moves in which blik may set no mute")
        pl = plays(b)
        check("--tile-sound=all: every cell starts unmuted and blik sets no mute on a cursor move",
              len(pl) >= 6 and all(m == "no" for _, _, m in pl) and not b.lines("blik: collage cell sound "),
              (pl, b.lines("blik: collage cell sound ")[:2]))
        tap(b, "q")
        exit_code(b.proc, 8)
        # ---- a clip loops in its cell; the slideshow waits for its one full play ----
        loopd = folder / "loop"
        loopd.mkdir()
        os.link(PICS / "cc0-camera-03.jpg", loopd / "a.jpg")
        short_clip(loopd / "b-two.mkv", 2)
        b = start(loopd)
        wait_for(lambda: b.lines("blik: first-paint"), 15)
        tap(b, "w")
        up = wait_for(lambda: len(plays(b)) == 1, 15)
        frames_after(b, last_index(b, "blik: collage cell plays "), 10, 3.0)  # the cell drawn, playing
        r = list(collage_playing(b).values())
        a0 = shot(b, r[0]) if r else b""
        hold(5.0, "measured: 5 s, past the 2 s clip's end, after which it must still play")
        a1 = shot(b, r[0]) if r else b""
        check("a 2 s clip still plays after 5 s, on the same core (one plays line, a loop line)",
              up and len(plays(b)) == 1 and b.lines("blik: collage cell looped ") and moved(a0, a1) > 100,
              (len(plays(b)), b.lines("blik: collage cell looped ")[:1], moved(a0, a1)))
        tap(b, "q")
        exit_code(b.proc, 8)
        slided = folder / "slide"
        slided.mkdir()
        os.link(PICS / "cc0-camera-04.jpg", slided / "a.jpg")
        os.link(PICS / "cc0-camera-05.jpg", slided / "c.jpg")
        short_clip(slided / "b-three.mkv", 3)
        b = start(slided)
        wait_for(lambda: b.lines("blik: first-paint"), 15)
        tap(b, "w")
        wait_for(lambda: len(plays(b)) == 1, 15)
        tap(b, "s")
        stepped = wait_for(lambda: b.lines("blik: collage slideshow step"), 8)
        order = [x for x in b.out if x.startswith("blik: collage cell looped ") or x == "blik: collage slideshow step"]
        check("a 1 s slideshow with a 3 s clip on the page turns the page only after the clip played once",
              stepped and order and order[0].startswith("blik: collage cell looped "), order[:3])
        tap(b, "q")
        exit_code(b.proc, 8)
        # ---- a view tile's collage plays its cell (the list starts on the photo: on a video `w` is mpv's) ----
        win = folder / "w.sock"
        w = Proc([str(BLIK), "--verbose", "--keys=mpv", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
        procs.append(w)
        wait_for(lambda: win.exists(), 5)
        procs.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--keys=mpv", "--config", cfg,
                           f"--input-ipc-server={folder / 'v1.sock'}", str(folder / "a1.jpg"),
                           str(folder / "v1.mkv")], env))
        wait_for(lambda: w.lines("blik: tile 1 view up") and has_focus(drv, w), 10)
        tap(w, "w")
        vt = wait_for(lambda: len(plays(w)) == 1, 15)
        # T-278: the cell is measured where it draws at its clip's shape. No still knows the shape when the
        # collage opens, so the cell starts at the layout's 3:2 and takes the core's shape a pass or more
        # after its first frame; the `collage playing` rect is a pass older than the layout's own line, so
        # a shot taken across that reshape measured the old rect over the new cell (0.856 lit, 4 of 11
        # testpc runs on 0.6.97)
        dims = [int(v) for v in probe(folder / "v1.mkv", "-select_streams", "v:0", "-show_entries",
                                      "stream=width,height").split()]
        want = dims[0] / dims[1] if len(dims) == 2 and dims[1] else None

        def at_shape():
            got = list(collage_playing(w).values())
            lay = [x for x in w.out if x.startswith("blik: collage ") and " cells cursor " in x]
            if not (got and lay and want and got[0][3] > 0):
                return None
            cells = [[float(v) for v in t.split(",")] for t in lay[-1].rsplit(": ", 1)[1].split()]
            in_layout = any(all(abs(a - b) <= 1 for a, b in zip(got[0], c)) for c in cells)
            return got[0] if in_layout and abs(got[0][2] / got[0][3] / want - 1) < 0.02 else None

        seen_at = []

        def lit_there():
            # the photo beside it moves the cell once more when its own shape is known, late in a debug build: a
            # shot counts when the cell stood in the same place before and after it
            r = at_shape()
            share = lit_share(shot(w, r)) if r else None
            seen_at[:] = [r, share, at_shape() == r]
            return r and share >= 0.9 and seen_at[2]

        wait_for(lit_there, 9)
        r, share, still = seen_at
        k0 = next((i for i, x in enumerate(w.out) if x.startswith("blik: collage cell plays ")), len(w.out))
        check("w in a view tile with a clip: its collage cell plays at the clip's shape, lit",
              vt and r is not None and still and share is not None and share >= 0.9,
              (plays(w), r, want, still, share, [x for x in w.out if x.startswith("blik: collage cell ")][:6],
               [x for x in w.out if x.startswith("blik: collage ") and " cells cursor " in x][-2:],
               painting(w, k0)))
    finally:
        for b in reversed(procs):
            b.stop()


def viewmem_part(rig):
    """B-67 (T-208): one blik window on the ten CC0 camera photos against a tiles window with four view tiles,
    each on the same ten (only by name: PARTS=viewmem). Each once its pictures show and 3 s of rest: the
    window's VmRSS (and the helpers' together), and its CPU over 5 s of rest."""
    folder = SCRATCH / "viewmem"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    photos = sorted(PICS.glob("cc0-camera-*.jpg"))
    env = rig.env_for("blik-video-viewmem", fresh=True)
    cfg = str(config("viewmem"))

    def rss_mb(pid):
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1]) / 1024
        return 0.0

    def rest_cpu(pid):
        t0 = cpu_ticks(pid)
        hold(5.0, "measured: 5 s of CPU at rest")
        return (cpu_ticks(pid) - t0) / TICK / 5.0 * 100

    one_sock = folder / "one.sock"
    b = Proc([str(BLIK), "--config", cfg, f"--input-ipc-server={one_sock}"] + [str(p) for p in photos], env)
    try:
        ip = Ipc(one_sock, timeout=10)
        wait_for(lambda: Path(ip.get("path") or "").name == photos[0].name, 10)
        hold(3.0, "measured: 3 s after the picture shows, when the rest numbers are read")
        one = (rss_mb(b.proc.pid), rest_cpu(b.proc.pid))
        ip.close()
    finally:
        b.stop()
    win = folder / "w.sock"
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    helpers, ipcs = [], []
    try:
        Ipc(win, timeout=10).close()
        for k in range(1, 5):
            sock = folder / f"v{k}.sock"
            helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--config", cfg,
                                 f"--input-ipc-server={sock}"] + [str(p) for p in photos], env))
            ipcs.append(Ipc(sock, timeout=10))
        shown = all(wait_for(lambda i=i: Path(i.get("path") or "").name == photos[0].name, 10) for i in ipcs)
        hold(3.0, "measured: 3 s after the pictures show, when the rest numbers are read")
        four = (rss_mb(w.proc.pid), rest_cpu(w.proc.pid))
        helpers_mb = sum(rss_mb(h.proc.pid) for h in helpers)
    finally:
        for i in ipcs:
            i.close()
        for h in helpers:
            h.stop()
        w.stop()
    print(f"B-67: one window {one[0]:.0f} MB, rest CPU {one[1]:.1f} %; four view tiles {four[0]:.0f} MB "
          f"(+ helpers {helpers_mb:.0f} MB), rest CPU {four[1]:.1f} %; ratio {four[0] / max(one[0], 1):.2f}",
          flush=True)
    check("B-67: four view tiles on ten photos each hold at most 2x one window's memory, and rest at 0 %",
          shown and four[0] <= 2 * one[0] and four[1] < 1.0, (one, four, helpers_mb))


def tilehttp_part(rig, kb):
    """T-178, D-232: each tile its own header fields and duration. A local HTTP server answers a picture
    only to a token it holds (the controller's /blob/ URLs and its per-player credential, the media
    library organizer's D-166) and logs the token of each request. Two helpers on two tokens: each tile's
    requests carry only its own; after helper 1 ends and its token is revoked, tile 2 loads a new URL on
    its own; a helper with no header sends none (refused). Tile 1's `--image-display-duration=inf` holds
    picture 1 while tile 2's own 1 s moves on, and a tile with none keeps mpv's default (5 s); `loop-file
    inf` set on a tile's socket keeps a GIF on entry 1. T-252: the header set over a view tile's and a
    plain window's socket instead."""
    import http.server
    import threading

    folder = SCRATCH / "tilehttp"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for name, src in (("red.png", "color=c=red"), ("blue.png", "color=c=blue"), ("green.png", "color=c=green")):
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i", f"{src}:size=320x180",
                        "-frames:v", "1", str(folder / name)], check=True, stdin=subprocess.DEVNULL)
    gif = folder / "anim.gif"
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                    "testsrc2=size=320x180:rate=10:duration=1", str(gif)], check=True, stdin=subprocess.DEVNULL)
    # each URL name maps to a picture; the first letter names the tile it is for (a, b, c)
    blobs = {"a1": "red.png", "a2": "blue.png", "b1": "green.png", "b2": "red.png", "b3": "blue.png",
             "b9": "green.png", "c1": "red.png", "d1": "green.png", "e1": "blue.png", "q1": "red.png",
             "q2": "green.png", "q3": "blue.png", "q4": "red.png", "z1": "blue.png"}
    valid = {"Bearer tok-a", "Bearer tok-b"}
    log = []  # (monotonic s, blob name, the Authorization header or "", status)
    lock = threading.Lock()

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):  # noqa: N802 - the stdlib's name
            name = self.path.rsplit("/", 1)[-1]
            auth = self.headers.get("Authorization", "")
            with lock:
                ok = auth in valid and name in blobs
            status = 200 if ok else 401
            with lock:
                log.append((time.monotonic(), name, auth, status))
            if name == "away":
                self.send_response(302)
                self.send_header("Location", foreign + "away")
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            if not ok:
                self.send_response(401)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            body = (folder / blobs[name]).read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_args):
            pass

    asked_other = []  # what another server was asked: (path, its Authorization header or "")

    class Other(http.server.BaseHTTPRequestHandler):
        def do_GET(self):  # noqa: N802 - the stdlib's name
            with lock:
                asked_other.append((self.path, self.headers.get("Authorization", "")))
            body = (folder / "green.png").read_bytes()
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    other = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Other)
    for s in (server, other):
        threading.Thread(target=s.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_address[1]}/blob/"
    foreign = f"http://127.0.0.1:{other.server_address[1]}/"

    def seen(prefix):
        with lock:
            return [(a, st) for _t, n, a, st in log if n.startswith(prefix)]

    env = rig.env_for("blik-video-tilehttp", fresh=True)
    cfg = str(config("tilehttp"))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in range(1, 5)]
    procs, ipcs = [], []

    def helper(k, *args):
        h = Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, f"--input-ipc-server={socks[k - 1]}",
                  *args], env)
        procs.append(h)
        return h

    def dial(path):
        ip = Ipc(path, timeout=10)
        ipcs.append(ip)
        return ip

    try:
        h1 = helper(1, "--http-header-fields=Authorization: Bearer tok-a", "--image-display-duration=inf",
                    base + "a1", base + "a2")
        t1 = dial(socks[0])
        h2 = helper(2, "--http-header-fields=Authorization: Bearer tok-b", "--image-display-duration=1",
                    f"--log-file={folder / 't2.log'}",
                    base + "b1", base + "b2", base + "b3")
        t2 = dial(socks[1])
        up1 = wait_for(lambda: t1.get("width") == 320 and t1.get("playlist-pos") == 0, 10)
        up2 = wait_for(lambda: t2.get("width") == 320, 10)
        a, b = seen("a"), seen("b")
        check("two helpers on two tokens: each tile's requests carry only its own token, and both show",
              up1 and up2 and a and b and all(x == ("Bearer tok-a", 200) for x in a)
              and all(x[0] == "Bearer tok-b" for x in b) and ("Bearer tok-b", 200) in b, (up1, up2, a, b))
        # the duration: tile 1 (inf) holds picture 1, tile 2 (its own 1 s) moves on
        t0 = time.monotonic()
        moved2 = wait_for(lambda: (t2.get("playlist-pos") or 0) >= 1, 4)
        hold(max(0.0, 3.0 - (time.monotonic() - t0)), "measured: 3 s in which tile 1 (inf) must hold picture 1")
        pos1 = t1.get("playlist-pos")
        check("each tile its own duration: tile 1 (inf) holds picture 1 over 3 s, tile 2 (1 s) moves on",
              pos1 == 0 and moved2 and t1.get("playlist-count") == 2,
              (pos1, moved2, [(k, t1.get(k), t2.get(k)) for k in ("playlist-pos", "image-display-duration", "pause",
                                                                  "eof-reached", "time-pos", "duration")]))
        # helper 1 ends (quit on its tile), its token revoked as the controller does; tile 2 loads a new URL
        # on its own
        t1.cmd("quit")
        code1 = exit_code(h1.proc, 5)
        with lock:
            valid.discard("Bearer tok-a")
            revoked_at = time.monotonic()
        r = t2.cmd("loadfile", base + "b9", "replace")
        shown = wait_for(lambda: (t2.get("path") or "").endswith("/b9") and t2.get("width") == 320, 8)
        with lock:
            after = [(n, au, st) for t_, n, au, st in log if t_ >= revoked_at]
        check("after helper 1 ends and its token is revoked, tile 2 loads a new URL on its own token",
              code1 == 0 and r.get("error") == "success" and shown and after
              and all(au == "Bearer tok-b" for _n, au, _st in after), (code1, r, shown, after))
        # T-571 (D-469): a token goes to its own server alone, and stands in no log and no command line
        t2.cmd("loadfile", base + "away", "replace")
        ended = wait_for(lambda: seen("away") and t2.get("idle-active") is True, 8)
        with lock:
            followed = list(asked_other)
        t2.cmd("loadfile", foreign + "direct", "replace")
        there = wait_for(lambda: t2.get("width") == 320 and (t2.get("path") or "").endswith("/direct"), 8)
        with lock:
            direct = list(asked_other)
        check("a redirect to another server is not followed; an address there is asked without the token",
              ended and not followed and there and direct and all(x == ("/direct", "") for x in direct),
              (ended, followed, there, direct))
        r = t2.cmd("set_property", "http-header-fields", "Authorization: Bearer tok-b,X-Two: tok-b2")
        n_b2 = len(seen("b2"))
        t2.cmd("loadfile", base + "b2", "replace")
        again = wait_for(lambda: len(seen("b2")) > n_b2 and t2.get("width") == 320, 8)
        logs = sorted(folder.glob("t2.log*"))
        texts = [x.read_bytes() for x in logs]
        closed = all(x.stat().st_mode & 0o077 == 0 for x in logs)
        lines = [Path(f"/proc/{p_}/cmdline").read_bytes() for p_ in [h2.proc.pid, *own_window_pids(win)]]
        check("libmpv's log of a tile is its user's alone and holds no token, one set over the socket neither; the "
              "helper's and the window's command lines hold none",
              r.get("error") == "success" and again and len(logs) == 2 and closed and b"/blob/b2" in texts[0]
              and len(lines) == 2 and not any(b"tok-b" in x for x in texts + lines),
              (r, again, [x.name for x in logs], closed, [b"tok-b" in x for x in texts + lines]))
        # T-578 (D-474): one queue, two servers, two logins, the second set while the first list is in; each server
        # sees its own login alone, also when mpv would open the next file ahead
        with lock:
            asked_other.clear()
            valid.add("Bearer tok-q")
        n_q = len(seen("q"))
        t2.cmd("set_property", "image-display-duration", "inf")
        t2.cmd("set_property", "prefetch-playlist", "yes")
        t2.cmd("set_property", "http-header-fields", "Authorization: Bearer tok-q")
        (folder / "q.txt").write_text(base + "q1\n" + base + "q2\n" + base + "q3\n")
        t2.cmd("loadlist", str(folder / "q.txt"), "replace")
        t2.cmd("set_property", "http-header-fields", "Authorization: Bearer tok-other")
        t2.cmd("loadfile", foreign + "own", "append")
        t2.cmd("set_property", "http-header-fields", "")
        t2.cmd("loadfile", foreign + "bare", "append")
        shown = []
        for i, name in enumerate(("q1", "q2", "q3", "own", "bare")):
            if i:
                t2.cmd("playlist-next")
            shown.append(wait_for(lambda name=name: (t2.get("path") or "").endswith("/" + name)
                                  and t2.get("width") == 320, 8))
        with lock:
            own = list(asked_other)
        q = seen("q")[n_q:]
        check("one queue of two servers with a login each: every server gets its own login alone, the files queued "
              "before a change keep theirs",
              all(shown) and {a_ for a_, _s in q} == {"Bearer tok-q"} and len(q) >= 3
              and dict(own) == {"/own": "Bearer tok-other", "/bare": ""},
              (shown, q, own))
        # a list that names two servers chooses none of them for the login
        with lock:
            asked_other.clear()
        n_z = len(seen("z"))
        t2.cmd("set_property", "http-header-fields", "Authorization: Bearer tok-q")
        (folder / "z.txt").write_text(foreign + "first\n" + base + "z1\n")
        t2.cmd("loadlist", str(folder / "z.txt"), "replace")
        there = wait_for(lambda: (t2.get("path") or "").endswith("/first") and t2.get("width") == 320, 8)
        t2.cmd("playlist-next")
        refused = wait_for(lambda: len(seen("z")) > n_z, 8)
        with lock:
            first = list(asked_other)
        check("a list of two servers gives the login to neither",
              there and refused and first == [("/first", "")] and {a_ for a_, _s in seen("z")} == {""},
              (there, refused, first, seen("z")))
        # what would set, read back or go around it is refused, and says why
        t2.cmd("loadfile", base + "q4", "replace")
        up = wait_for(lambda: (t2.get("path") or "").endswith("/q4") and t2.get("width") == 320, 8)
        tries = [("get_property", "http-header-fields"), ("get_property_string", "options/http-header-fields"),
                 ("expand-text", "${http-header-fields}"), ("show-text", "${file-local-options/http-header-fields}"),
                 ("set_property", "options/http-header-fields", "A: b"),
                 ("change-list", "http-header-fields", "append", "A: b"),
                 ("no-osd", "set", "http-header-fields", "A: b"), ("sub-add", foreign + "x.srt"),
                 ("loadfile", str(folder / "q.txt"), "insert-next"), ("raw", "loadfile", str(folder / "q.txt"))]
        said = [t2.cmd(*w) for w in tries]
        still = (t2.get("path") or "").endswith("/q4") and t2.get("playlist-count") == 1
        with lock:
            asked = list(asked_other)
        check("every other way to set the login, to read it, to take it elsewhere or to load a file is refused",
              up and still and all(r_.get("error") not in (None, "success") and "tok-" not in json.dumps(r_)
                                   for r_ in said) and asked == first,
              (up, still, said, asked))
        # T-585 (D-480): what the player holds decides, whatever its queue says and however a word names the address
        with lock:
            asked_other.clear()
        marked = foreign.replace("://", "\\://")
        said = [t2.cmd("set_property", "sub-files", foreign + "l1"),
                t2.cmd("set_property", "sub-files", f"{folder / 'red.png'}:{marked}l2"),
                t2.cmd("change-list", "sub-files", "append", foreign + "l3"),
                t2.cmd("define-section", "s", f"x sub-add {foreign}l4"),
                t2.cmd("expand-properties", "sub-add", "${user-data/a}")]
        t2.cmd("loadfile", str(folder / "red.png"), "replace")
        local = wait_for(lambda: (t2.get("path") or "").endswith("/red.png") and t2.get("width") == 320, 8)
        beside = t2.cmd("video-add", foreign + "beside", "auto")
        early = t2.cmd("set_property", "external-files", marked + "early")
        t2.cmd("loadfile", base + "q4", "replace")
        back = wait_for(lambda: (t2.get("path") or "").endswith("/q4") and t2.get("width") == 320, 8)
        with lock:
            asked = set(asked_other)
        check("beside a file of this computer another server is asked without the login, and an option set there that names "
              "one is emptied before the login is back",
              local and back and all(r_.get("error") not in (None, "success") for r_ in said)
              and beside.get("error") == "success" and early.get("error") == "success" and asked == {("/beside", "")},
              (local, back, said, beside, early, asked, t2.get("external-files")))
        logs = [x.read_bytes() for x in folder.glob("t2.log*")]
        check("no login of these stands in libmpv's log", not any(b"tok-" in x for x in logs),
              [b"tok-" in x for x in logs])
        # a helper with no header: its tile sends none, so the server refuses it
        helper(3, base + "c1")
        t3 = dial(socks[2])
        wait_for(lambda: seen("c"), 8)
        hold(1.0, "measured: 1 s after the refused request in which nothing may show")
        c = seen("c")
        check("a helper with no header sends none: its picture is refused (401), nothing shown",
              c and all(x == ("", 401) for x in c) and t3.get("width") is None, (c, t3.get("width")))
        # loop-file inf on a tile's socket keeps a GIF (1 s) on entry 1; off, it moves on
        helper(4)
        t4 = dial(socks[3])
        idd4 = t4.get("image-display-duration")
        check("a tile whose helper named no duration keeps mpv's own default (5 s in mpv 0.41)",
              idd4 == 5.0, idd4)
        r_loop = t4.cmd("set_property", "loop-file", "inf")
        t4.cmd("loadfile", str(gif), "replace")
        t4.cmd("loadfile", str(folder / "red.png"), "append")
        started = wait_for(lambda: (t4.get("time-pos") or 0) > 0, 8)
        hold(2.5, "measured: 2.5 s in which loop-file inf must hold the GIF")
        pos_held = t4.get("playlist-pos")
        t4.cmd("set_property", "loop-file", "no")
        moved4 = wait_for(lambda: t4.get("playlist-pos") == 1, 4)
        check("set_property loop-file inf on a tile's socket keeps a 1 s GIF on entry 1 over 2.5 s; off, it moves on",
              r_loop.get("error") == "success" and started and pos_held == 0 and moved4,
              (r_loop, started, pos_held, t4.get("playlist-pos")))
        # T-252 (the media library organizer's T-753, the credential off argv): `set_property
        # http-header-fields` before the first loadlist on a view tile's socket and a plain window's; the
        # next http:// read carries it, and the value shows in no argv and no blik line (the detail prints
        # statuses only)
        sock_tok = f"Bearer tok-s{os.getpid()}"
        with lock:
            valid.add(sock_tok)
        (folder / "d.txt").write_text(base + "d1\n")
        (folder / "e.txt").write_text(base + "e1\n")
        vsock, psock = folder / "v5.sock", folder / "p.sock"
        hv = Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--config", cfg, f"--input-ipc-server={vsock}",
                   str(folder / "red.png")], env)
        pw = Proc([str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={psock}", str(folder / "red.png")],
                  env)
        procs.extend([hv, pw])
        res = {}
        for name, sock, lst, prefix in (("view tile", vsock, "d.txt", "d"), ("plain window", psock, "e.txt", "e")):
            wait_for(lambda: sock.exists(), 10)
            ip = dial(sock)
            r_set = ip.cmd("set_property", "http-header-fields", f"Authorization: {sock_tok}")
            r_list = ip.cmd("loadlist", str(folder / lst), "replace")
            got = wait_for(lambda: seen(prefix), 8) or []
            res[name] = (r_set.get("error"), r_list.get("error"), [(au == sock_tok, st) for au, st in got])
        argvs = [Path(f"/proc/{p_}/cmdline").read_bytes() for p_ in own_window_pids(win)]
        argvs += [Path(f"/proc/{pr.proc.pid}/cmdline").read_bytes() for pr in (hv, pw) if pr.proc.poll() is None]
        leaked = any(sock_tok.encode() in a_ for a_ in argvs) or any(sock_tok in x for pr in procs for x in pr.out)
        check("T-252: set_property http-header-fields on a view tile's and a plain window's socket answers "
              "success; the next http:// read carries it (200); the value in no argv and no blik line",
              len(res) == 2 and all(e_ == "success" and l_ == "success" and got_ and all(c_ and st == 200
                                                                                 for c_, st in got_)
                                    for e_, l_, got_ in res.values()) and not leaked,
              (res, "the value shown" if leaked else "the value nowhere"))
        for ip in ipcs:
            ip.cmd("quit")
        wait_for(lambda: not own_window_pids(win), 8)
    finally:
        for ip in ipcs:
            ip.close()
        for pr in procs:
            pr.stop()
        for pid in own_window_pids(win):
            os.kill(pid, signal.SIGTERM)
        server.shutdown()
        other.shutdown()


# The owner's three clips of 2026-11-08 (portrait, vaapi nv12; the H-115 digest).
CTL_SIZES = ("1440x2160", "1176x1764", "1248x1664")


def cached_clip(path, argv):
    """T-397: ffmpeg's `argv` (its output left out) into `path`, made once per box: kept in CLIP_CACHE under the
    hash of the arguments and hard-linked to `path`. Written to a name of this process's and renamed, so two
    rigs making the same clip at once never read a half-written one; a failed run leaves no kept file."""
    path = Path(path)
    key = hashlib.sha256("\0".join(argv).encode()).hexdigest()[:20] + path.suffix
    keep = CLIP_CACHE / key
    if not keep.exists():
        CLIP_CACHE.mkdir(parents=True, exist_ok=True)
        part = CLIP_CACHE / f".{key}.{os.getpid()}{path.suffix}"
        subprocess.run([*argv, str(part)], check=True, stdin=subprocess.DEVNULL,
                       env={**os.environ, "SVT_LOG": "1"})  # SVT-AV1: errors only
        os.replace(part, keep)
    path.unlink(missing_ok=True)
    os.link(keep, path)


def lit_clip(path, size, codec, secs=12, rate=30, sound=False):
    """A clip lit everywhere (any channel over 12 in every pixel): a blue field with moving noise, so
    every frame is new and a black or half-drawn tile cannot pass for the picture; `rate` frames a second.
    `codec` h264, hevc or av1 (SVT-AV1); `sound` adds a quiet tone (Opus), an audio clock as the owner's
    videos have (T-269)."""
    enc = {"h264": ["-c:v", "libx264", "-preset", "veryfast"],
           "hevc": ["-c:v", "libx265", "-preset", "ultrafast", "-x265-params", "log-level=error"],
           "av1": ["-c:v", "libsvtav1", "-preset", "12", "-svtav1-params", "lp=4"]}[codec]
    tone = (["-f", "lavfi", "-i", f"sine=f=440:d={secs}", "-c:a", "libopus", "-b:a", "48k", "-af", "volume=0.1"]
            if sound else [])
    cached_clip(path, ["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                       f"color=c=0x3080c0:s={size}:r={rate}:d={secs},noise=alls=30:allf=t+u,format=yuv420p",
                       *tone, *enc, "-g", "30"])


def fitted(cell, size, inset=0.05):
    """The part of `cell` (x, y, w, h) a clip of `size` WxH covers when fitted and centred, shrunk by
    `inset` of its sides (clear of the focus outline and the edge pixels)."""
    x, y, w, h = cell
    cw, ch = (int(v) for v in size.split("x"))
    s = min(w / cw, h / ch)
    vw, vh = cw * s, ch * s
    vx, vy = x + (w - vw) / 2, y + (h - vh) / 2
    return vx + vw * inset, vy + vh * inset, vw * (1 - 2 * inset), vh * (1 - 2 * inset)


# T-221's render lines in libmpv's log; a binary before them (0.6.77) has none, so the check is
# off for it (NOTES=0)
NOTES = os.environ.get("NOTES", "1") != "0"


def render_notes(log):
    """T-221: a libmpv log's `blik: render WxH (...)` sizes and `lit a b c` samples (the least of
    the three rows), as {"sizes": [...], "lit": [(size, least)]}; also when mpv's first `VO:` line
    came ("vo", s), whether blik made its texture before it ("new_before_vo": a frame drawn at a
    guessed size, the race of h132), and the ms from `VO:` to the next size change ("gap")."""
    out = {"sizes": [], "lit": [], "vo": None, "new_before_vo": False, "gap": None}
    if not log.exists():
        return out
    for line in log.read_text(errors="replace").splitlines():
        ts = re.match(r"\[\s*([0-9]+\.[0-9]+)\]", line)
        at = float(ts.group(1)) if ts else None
        if out["vo"] is None and "[cplayer] VO: [libmpv] " in line:
            out["vo"] = at
        m = re.search(r"blik: render (\d+x\d+) \((new|was \d+x\d+)\)", line)
        if m:
            out["sizes"].append(m.group(1))
            if m.group(2) == "new" and out["vo"] is None:
                out["new_before_vo"] = True
            elif out["vo"] is not None and out["gap"] is None and at is not None:
                out["gap"] = round((at - out["vo"]) * 1000)
        m = re.search(r"blik: render (\d+x\d+) lit ([0-9.]+) ([0-9.]+) ([0-9.]+)", line)
        if m:
            out["lit"].append((m.group(1), min(float(m.group(k)) for k in (2, 3, 4))))
    return out


def ctltiles_part(rig, kb):
    """T-221: the owner's tiles from the controller showed "Few lit rectangles, or only bottom 20px of video
    playing or whole tile black" (2026-11-10), the look of H-112's view tile, on PLAIN tiles. The
    controller's launch (its internal/mpv/mpv.go blikTileArgs, blikArgs, the open sequence): three helpers
    within 0.15 s with no file, each `--tile-into=WIN --tile-sound=all --input-ipc-server=OWN
    --image-display-duration=inf --keys=mpv`, then one `loadlist ... replace` on each tile's socket of a
    local `.pl` file holding the clip's local path (the media library organizer's handoff of 2026-11-12: videos go as paths, pictures
    as http:// /blob/ URLs in view tiles, `ctltiles_view`, whose server answers 0.3 s late with Range as
    Go's ServeContent), then `blik-tiles-layout best`. The controller kills a helper whose socket is not
    there in 5 s and retries into a new window: in the first combination the first helper, into a window
    of its own, is SIGKILLed at its fork, and no window of its may stay beside the tiles (T-251). A
    plain blik beside halves
    the screen (the owner's browser), then closes (the controller's retile). The window is started here
    with the helpers' flags and --verbose, so its lines give the cells; a helper starts it the same way
    otherwise. Portrait clips at the owner's three sizes, H.264 and HEVC, with and without an mpv
    profile. Each tile's clip area, four shots 1 s apart with the neighbour and four after it closes, at
    least 90 % lit (journal 0271's variants were landscape; H-112's broken cells read 0.03-0.05)."""
    import http.server
    import threading

    drv = rig.driver_env()
    folder = SCRATCH / "ctltiles"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for codec in ("h264", "hevc"):
        for k, size in enumerate(CTL_SIZES, 1):
            lit_clip(folder / f"{codec}-{k}.mkv", size, codec)
    mpvdir = folder / "mpv"
    mpvdir.mkdir()
    (mpvdir / "mpv.conf").write_text("[player]\nhwdec=vaapi\n")

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):  # noqa: N802 - the stdlib's name
            name = self.path.rsplit("/", 1)[-1]
            path = folder / name
            if not path.is_file():
                self.send_response(404)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            hold(0.3, "measured: the controller's blob answers a moment later than a local file (simulated)")
            data = path.read_bytes()
            rng = re.match(r"bytes=(\d+)-(\d*)$", self.headers.get("Range", ""))
            try:
                if rng:
                    a = int(rng.group(1))
                    b = int(rng.group(2)) if rng.group(2) else len(data) - 1
                    self.send_response(206)
                    self.send_header("Content-Range", f"bytes {a}-{b}/{len(data)}")
                    body = data[a:b + 1]
                else:
                    self.send_response(200)
                    body = data
                self.send_header("Accept-Ranges", "bytes")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass  # mpv closes a stream it has read enough of

        def log_message(self, *_args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_address[1]}/"
    pic = folder / "beside.jpg"
    os.link(PICS / "cc0-camera-01.jpg", pic)
    cfg = str(config("ctltiles"))

    def lit_row(w, cells):
        x, y, _, _ = window_rect(drv, w.proc.pid)
        row = []
        for cell, size in cells:
            fx, fy, fw, fh = fitted(cell, size)
            row.append(lit_share(pixels(drv, int(x + fx), int(y + fy), max(1, int(fw)), max(1, int(fh)))))
        return row

    def shots(w, cells):
        # first every clip drawn (lit) at its new shape, then four shots 1 s apart: a tile that goes dark
        # between them (T-221's look) fails the check
        wait_for(lambda: min(lit_row(w, cells)) >= 0.9, 6)
        out = []
        for i in range(4):
            if i:
                hold(1.0, "measured: four shots over 3 s, a tile that goes dark in between is seen")
            out.append(lit_row(w, cells))
        return out

    # two of the four by default (D-231's 5 minutes; all four read the same on 0.6.77 and 0.6.78):
    # H.264 without a profile and HEVC with vaapi; CTL_ALL=1 runs all four
    combos = ([(c, p) for c in ("h264", "hevc") for p in (False, True)]
              if os.environ.get("CTL_ALL") == "1" else [("h264", False), ("hevc", True)])
    try:
        for codec, profile in combos:
            env = rig.env_for(f"blik-video-ctltiles-{codec}-{int(profile)}", fresh=True)
            flags = ["--tile-sound=all", "--image-display-duration=inf", "--keys=mpv", "--config", cfg]
            if profile:
                flags += [f"--mpv-config={mpvdir}", "--mpv-profile=player"]
            win = folder / f"w-{codec}-{int(profile)}.sock"
            socks = [folder / f"t{k}-{codec}-{int(profile)}.sock" for k in (1, 2, 3)]
            procs, ipcs = [], []
            try:
                n = Proc([str(BLIK), "--config", cfg, str(pic)], env)
                procs.append(n)
                wait_for(lambda: focused_pid(drv) == n.proc.pid, 10)
                win0 = folder / f"w0-{codec}-{int(profile)}.sock"
                if (codec, profile) == combos[0]:
                    # The controller's slow-start kill: the play's first helper starts its window, dies
                    # before its tile opens, and the retry goes into a new window (`win`, below)
                    k0 = Proc([str(BLIK), f"--tile-into={win0}", f"--input-ipc-server={folder / 'k0.sock'}",
                               *flags], env)
                    procs.append(k0)
                    wait_for(lambda: first_child(k0.proc.pid), 10, period=0.005)
                    k0.proc.kill()
                    exit_code(k0.proc, 5)
                w = Proc([str(BLIK), "--verbose", "--tiles", f"--input-ipc-server={win}", *flags], env)
                procs.append(w)
                wait_for(lambda: win.exists(), 5)
                logs = [folder / f"t{k}-{codec}-{int(profile)}.mpv.log" for k in (1, 2, 3)]
                for k in (1, 2, 3):
                    procs.append(Proc([str(BLIK), f"--tile-into={win}", f"--input-ipc-server={socks[k - 1]}",
                                       f"--log-file={logs[k - 1]}", *flags], env))
                    hold(0.05, "measured: the controller's launch, its tiles started 50 ms apart")
                for k in (1, 2, 3):
                    wait_for(lambda: socks[k - 1].exists(), 10)
                    ip = Ipc(socks[k - 1], timeout=10)
                    ipcs.append(ip)
                    pl = folder / f"mpv-{codec}-{int(profile)}-{k}.pl"
                    pl.write_text(f"{folder / f'{codec}-{k}.mkv'}\n")
                    r = ip.cmd("loadlist", str(pl), "replace")
                    if r.get("error") != "success":
                        print(f"      loadlist on tile {k}: {r}", flush=True)
                ipcs[-1].cmd("set_property", "blik-tiles-layout", "best")
                up = wait_for(lambda: len(tile_rects(w)[2]) == 3 and tile_layout(w) == "best"
                              and all((ip.get("time-pos") or 0) > 0.5 for ip in ipcs), 20)
                sizes = [ipcs[k].get("width") for k in range(3)]
                cells = list(zip(tile_rects(w)[2], CTL_SIZES))
                beside = shots(w, cells) if up else []
                laid = tile_rects(w)[2]
                n.stop()
                wait_for(lambda: tile_rects(w)[2] != laid, 6)  # the retile once the window beside is gone
                cells2 = list(zip(tile_rects(w)[2], CTL_SIZES))
                alone = shots(w, cells2) if up else []
                _, _, ww, wh = window_rect(drv, w.proc.pid)
                name = f"{codec}, {'the controller profile (hwdec=vaapi)' if profile else 'no profile'}"
                check(f"the controller's launch, portrait {codec} clips as local paths, a window beside: every tile's "
                      f"clip area at least 90 % lit on four shots ({name})",
                      up and len(beside) == 4 and min(min(r) for r in beside) >= 0.9,
                      (up, sizes, [tuple(int(v) for v in c) for c, _ in cells], beside))
                check(f"... and after the window beside closes (a retile), at least 90 % lit ({name})",
                      up and len(alone) == 4 and min(min(r) for r in alone) >= 0.9,
                      (f"{ww}x{wh}", [tuple(int(v) for v in c) for c, _ in cells2], alone))
                if (codec, profile) == combos[0]:
                    left = own_window_pids(win0)
                    check("T-221, T-251: the helper the controller killed before its tile opened left no tiles window "
                          "beside the play (an empty one reads as a black tile)", not left, left)
                hw = [ip.get("hwdec-current") for ip in ipcs]
                print(f"      hwdec-current per tile: {hw}", flush=True)
                if NOTES:
                    notes = [render_notes(lg) for lg in logs]
                    lits = [v for n_ in notes for _sz, v in n_["lit"]]
                    check(f"T-221: each tile's --log-file names its render sizes and their lit shares, each at "
                          f"least 0.9 ({name})",
                          all(n_["sizes"] for n_ in notes) and lits and min(lits) >= 0.9,
                          [(len(n_["sizes"]), n_["lit"][-2:]) for n_ in notes])
                if not up:
                    print("      the window's last lines: " + " | ".join(w.out[-8:]), flush=True)
                for ip in ipcs:
                    ip.cmd("quit")
                wait_for(lambda: w.proc.poll() is not None, 8)
            finally:
                for ip in ipcs:
                    ip.close()
                for pr in reversed(procs):
                    pr.stop()
                # a window 0.6.88 left: its pid, proven this run's own by its scratch socket path
                for pid in own_window_pids(win0):
                    os.kill(pid, signal.SIGTERM)
        ctltiles_view(rig, folder, base, cfg, pic)
    finally:
        server.shutdown()


def onetile_part(rig, kb):
    """T-221 (h132): the owner's broken video from the controller, one portrait HEVC clip (720x1280,
    vaapi nv12) in a tiles window its helper starts, the controller's way: `--tile-into` with the
    controller's flags and `--log-file`, one `loadlist ... replace` of a local `.pl`, the controller's
    profile with hwdec=vaapi. The owner saw "only few bottom lines of video show ... the rest to top is
    black" in 3 plays of 4, fine in blik alone; the tile logs put it on the reshape from the 16:9 guess
    to the clip's cell: 1-3 ms after mpv's VO line lit, 12-24 ms black for good; T-256 put it on a
    texture reallocated before VO (journal 0316), T-529 on egui's blending. ONETILE_RUNS fresh windows (default 20): the clip area
    at least 90 % lit on four shots and in blik's own lit samples, the
    first frame on the screen within 50 ms of D-304's view tiles (median). Then ONETILE_RUNS
    // 2 runs of a two-file list, 1280x720 then 720x1280 (the held 16:9 shape, then the portrait's):
    the second clip's area after its reshape. By name only (PARTS=onetile), about 4 s a run."""
    drv = rig.driver_env()
    folder = SCRATCH / "onetile"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    portrait, wide = folder / "portrait.mkv", folder / "wide.mkv"
    lit_clip(portrait, "720x1280", "hevc")
    lit_clip(wide, "1280x720", "hevc", secs=2)
    mpvdir = folder / "mpv"
    mpvdir.mkdir()
    # ONETILE_HWDEC=no takes libmpv's vaapi interop out of the trigger (T-258), as CHURN_HWDEC does for
    # tilechurn; the controller's profile is vaapi, and a profile's hwdec wins over blik's own option
    (mpvdir / "mpv.conf").write_text(f"[player]\nhwdec={os.environ.get('ONETILE_HWDEC', 'vaapi')}\n")
    cfg = str(config("onetile"))
    flags = ["--tile-sound=all", "--image-display-duration=inf", "--keys=mpv", "--config", cfg,
             f"--mpv-config={mpvdir}", "--mpv-profile=player"]
    n = int(os.environ.get("ONETILE_RUNS", "20"))

    def run(k, files):
        """One play in a fresh window: (four lit shares of the last clip's area, its log's notes, hwdec,
        the s from the loadlist to the clip's area 90 % lit on the screen: one-clip runs only, None when
        it never lit in 8 s)."""
        env = rig.env_for(f"blik-video-onetile-{k}", fresh=True)
        win, sock, log = folder / f"w{k}.sock", folder / f"t{k}.sock", folder / f"t{k}.mpv.log"
        pl = folder / f"l{k}.pl"
        pl.write_text("".join(f"{f}\n" for f in files))
        helper = Proc([str(BLIK), f"--tile-into={win}", f"--input-ipc-server={sock}", f"--log-file={log}",
                       *flags], env)
        ip, shots, hw, first = None, [], None, None
        try:
            if wait_for(lambda: sock.exists(), 10):
                ip = Ipc(sock, timeout=10)
                # T-256: the first frame on the screen, polled 5 ms apart as viewvideo does (D-304's
                # measure); the window's one tile fills it, so the clip's box is known before the list
                box = None
                rect = (mapped_rect(drv, own_window_pids(win)[0], 5)
                        if len(files) == 1 and wait_for(lambda: own_window_pids(win), 5) else None)
                if rect is not None:
                    fx, fy, fw, fh = fitted(rect, "720x1280", inset=0.1)
                    box = (int(fx), int(fy), max(1, int(fw)), max(1, int(fh)))
                t0 = time.monotonic()
                ip.cmd("loadlist", str(pl), "replace")
                if box is not None:
                    got = suite_waits.grab_until(lambda: pixels(drv, *box), lambda g: lit_share(g) >= 0.9, 8,
                                                 period=0.005)
                    first = round(time.monotonic() - t0, 3) if lit_share(got) >= 0.9 else None
                last = len(files) - 1
                playing = wait_for(lambda: ip.get("playlist-pos") == last and (ip.get("time-pos") or 0) > 0.5, 15)
                pids = own_window_pids(win)
                hw = ip.get("hwdec-current")
                if playing and pids:
                    x, y, ww, wh = window_rect(drv, pids[0])
                    fx, fy, fw, fh = fitted((0, 0, ww, wh), "720x1280", inset=0.1)
                    for i in range(4):
                        if i:
                            hold(0.5, "measured: four shots over 1.5 s; h132's broken tiles stayed broken for good")
                        shots.append(lit_share(pixels(drv, int(x + fx), int(y + fy), max(1, int(fw)),
                                                      max(1, int(fh)))))
                # blik's own lit sample comes 1.0 s after the last size change
                wait_for(lambda: render_notes(log)["lit"], 3)
        finally:
            if ip is not None:
                ip.cmd("quit")
                ip.close()
            helper.stop()
            for pid in own_window_pids(win):
                os.kill(pid, signal.SIGTERM)
            wait_for(lambda: not own_window_pids(win), 5)
        return shots, render_notes(log), hw, first

    def dark(row):
        shots, notes, _hw, _first = row
        return len(shots) < 4 or min(shots) < 0.9 or not notes["lit"] or min(v for _s, v in notes["lit"]) < 0.9

    def lines(rows, k0=0):
        for k, (shots, notes, hw, first) in enumerate(rows, k0 + 1):
            print(f"      run {k}: shots {shots}, blik's lit {[v for _s, v in notes['lit']]}, VO to the first size "
                  f"change {notes['gap']} ms, texture before VO {notes['new_before_vo']}, hwdec {hw}, first frame "
                  f"on the screen {first} s", flush=True)

    one = [run(k, [portrait]) for k in range(1, n + 1)]
    lines(one)
    firsts = sorted(r[3] for r in one if r[3] is not None)
    print(f"      T-256: the loadlist to the first frame on the screen, {len(firsts)} of {n} lit: median "
          f"{firsts[len(firsts) // 2] if firsts else None} s, {firsts[:1] + firsts[-1:]} s (D-304's view tiles: "
          f"0.032 s)", flush=True)
    bad = [k for k, r in enumerate(one, 1) if dark(r)]
    check(f"T-221: the controller's launch, one portrait HEVC 720x1280 clip on vaapi, {n} fresh windows: the clip area "
          f"at least 90 % lit on four shots and in blik's lit samples, in every run",
          not bad, {"dark runs": bad, "gap ms, dark": [one[k - 1][1]["gap"] for k in bad],
                    "gap ms, lit": [r[1]["gap"] for k, r in enumerate(one, 1) if k not in bad]})
    # T-256: D-304's view tiles drew their first frame 0.032 s after the loadlist (journal 0315); a plain
    # tile within 50 ms of that. 0.6.91 measured 0.278 s here (vo_libmpv's 200 ms wait, journal 0316).
    med = firsts[len(firsts) // 2] if firsts else None
    check(f"T-256: ... the loadlist to the first frame on the screen at most 0.082 s (median of {n}; the view "
          f"tiles' 0.032 s + 50 ms), in every run lit", len(firsts) == n and med is not None and med <= 0.082,
          {"median s": med, "range s": firsts[:1] + firsts[-1:], "lit": f"{len(firsts)} of {n}"})
    hws = sorted({r[2] for r in one}, key=str)
    check("... every run decodes on vaapi (the owner's hwdec)", hws == ["vaapi"], hws)
    m = max(1, n // 2)
    two = [run(n + k, [wide, portrait]) for k in range(1, m + 1)]
    lines(two, n)
    bad2 = [n + k for k, r in enumerate(two, 1) if dark(r)]
    check(f"T-221: a list of a 1280x720 then a 720x1280 clip (the held 16:9 shape, then the portrait's), {m} "
          f"windows: the second clip's area at least 90 % lit on four shots and in blik's lit samples",
          not bad2, {"dark runs": bad2})


# T-269: codecswitch's clips in list order: (file name, WxH, codec). The owner's dark play went from an AV1
# 1920x1080 file back to an H.264 one at the same size (no VO reconfig), and on to portrait AV1
CODECSWITCH_CLIPS = (("h264.mkv", "1920x1080", "h264"), ("av1.mkv", "1920x1080", "av1"),
                     ("portrait.mkv", "810x1440", "av1"))


# T-269: thumbfast beside uosc, from mpvtender's plugin folder as UOSC (never the owner's mpv config)
THUMBFAST = Path(os.environ.get("BLIK_THUMBFAST", Path.home() / ".local" / "share" / "mpvtender" / "plugins"
                                / "thumbfast" / "thumbfast.lua"))


def codecswitch_part(rig, kb, ptr):
    """T-269: the controller's plain tile showed "Rectangles on black" after next / previous on 0.6.94, in
    some plays, a different video each time. One play's log: a `playlist_prev` onto an H.264 1920x1080 file
    after an AV1 one at the same size, then 14 `not being called or stuck` lines, an A/V desync and a 0.00 /
    0.06 / 0.77 lit sample. The controller's launch as `ctltiles` (the window started with the helpers'
    flags and --verbose, one `--tile-into` helper with `--log-file`, the controller's profile with
    hwdec=vaapi, one `loadlist ... replace`), a list of CODECSWITCH_LIST lines (default 50000, the
    controller's size; the three clips of CODECSWITCH_CLIPS, with sound, over and over), then
    CODECSWITCH_SWITCHES switches (default 30) by mpv's `>` / `<` keys (the owner's next / previous reach
    mpv as `keypress`) at 0.4-1.5 s, in CODECSWITCH_RUNS fresh windows (default 3). After each switch the
    new clip's area at least 90 % lit on the screen within 1.5 s; every 5th switch three more shots 1 s
    apart. CODECSWITCH_HWDEC=no takes the vaapi interop out. The owner's plays load uosc and thumbfast
    (their logs: `load_script`, `overlay_add`, `subprocess`) and move the pointer (1084 `mouse` lines in one
    play): the profile loads both from mpvtender's plugin folder and the pointer sweeps the timeline between
    switches; CODECSWITCH_OSC=0 leaves both out. T-270: each play times its `loadlist` to the first file's
    picture lit on the screen, as do three more plays of a 3-line list, and its tile log holds no render gap
    before the jump (the list's files go to the core off the window thread). By name only
    (PARTS=codecswitch), about 1 min a run."""
    import random

    drv = rig.driver_env()
    folder = SCRATCH / "codecswitch"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for name, size, codec in CODECSWITCH_CLIPS:
        lit_clip(folder / name, size, codec, secs=12, sound=True)
    mpvdir = folder / "mpv"
    mpvdir.mkdir()
    hwdec = os.environ.get("CODECSWITCH_HWDEC", "vaapi")
    osc = os.environ.get("CODECSWITCH_OSC", "1") == "1"
    if osc and not (UOSC.is_dir() and THUMBFAST.is_file()):
        print(f"NOTE  codecswitch runs without uosc and thumbfast: no {UOSC} or {THUMBFAST} (T-244)", flush=True)
        osc = False
    (mpvdir / "mpv.conf").write_text(f"[player]\nhwdec={hwdec}\n"
                                     + (f"osc=no\nscripts-append={UOSC}\nscripts-append={THUMBFAST}\n" if osc else ""))
    cfg = str(config("codecswitch", UOSC_UI))
    flags = ["--tile-sound=all", "--image-display-duration=inf", "--keys=mpv", "--config", cfg,
             f"--mpv-config={mpvdir}", "--mpv-profile=player"]
    lines = int(os.environ.get("CODECSWITCH_LIST", "50000"))
    switches = int(os.environ.get("CODECSWITCH_SWITCHES", "30"))
    runs = int(os.environ.get("CODECSWITCH_RUNS", "3"))
    # T-269's own lines (blik 0.6.95: `file lit` samples, `render gap`); CODECSWITCH_NOTES=0 for a binary
    # before them
    notes = os.environ.get("CODECSWITCH_NOTES", "1") != "0"
    pl = folder / "list.pl"
    names = [c[0] for c in CODECSWITCH_CLIPS]
    pl.write_text("".join(f"{folder / names[i % len(names)]}\n" for i in range(lines)))
    # T-270's yardstick: the same first file in a list of 3
    short = folder / "list3.pl"
    short.write_text("".join(f"{folder / names[i % len(names)]}\n" for i in range(3)))
    sizes = {c[0]: c[1] for c in CODECSWITCH_CLIPS}
    # the owner's pattern: mostly forward, a step back now and then (one of them from AV1 onto H.264)
    rnd = random.Random(269)
    keys = [("shift+comma" if rnd.random() < 0.3 else "shift+period") for _ in range(switches)]
    gaps = [round(rnd.uniform(0.4, 1.5), 2) for _ in range(switches)]

    def run(k, first_only=False):
        """One play: per switch (from, to, s to lit or None, [shot shares]); the tile log's stuck count;
        the hwdec; whether every key moved the list; its thumbnails, file samples and render gaps; the
        seconds from the `loadlist` to the first file's picture lit (T-270). `first_only`: the 3-line list,
        its first picture only."""
        env = rig.env_for(f"blik-video-codecswitch-{k}", fresh=True)
        win, sock, log = folder / f"w{k}.sock", folder / f"t{k}.sock", folder / f"t{k}.mpv.log"
        procs, ip, rows, hw, moved, first = [], None, [], None, True, None
        try:
            w = Proc([str(BLIK), "--verbose", "--tiles", f"--input-ipc-server={win}", *flags], env)
            procs.append(w)
            wait_for(lambda: win.exists(), 5)
            procs.append(Proc([str(BLIK), f"--tile-into={win}", f"--input-ipc-server={sock}",
                               f"--log-file={log}", *flags], env))
            if not wait_for(lambda: sock.exists(), 10):
                print(f"NOTE  codecswitch play {k}: no tile socket in 10 s", flush=True)
                return rows, None, hw, False, 0, [], None, first
            ip = Ipc(sock, timeout=10)
            # T-270: the first file's area from the window's own layout line, not the socket (a request on
            # it waits behind the list's files)
            # the tile's line, then sway's map (the window's first frame may come before sway lists it:
            # testpc 2026-11-25 "no window for pid" read at once after the line)
            rect = mapped_rect(drv, w.proc.pid, 10) if wait_for(lambda: len(tile_rects(w)[2]) == 1, 5) else None
            if rect is None:
                print(f"NOTE  codecswitch play {k}: no tile line or no mapped window", flush=True)
                return rows, None, hw, False, 0, [], None, first
            x0, y0, _, _ = rect
            fx, fy, fw, fh = fitted(tile_rects(w)[2][0], sizes[names[0]], inset=0.1)
            box0 = (int(x0 + fx), int(y0 + fy), max(1, int(fw)), max(1, int(fh)))
            t_load = time.monotonic()
            ip.cmd("loadlist", str(short if first_only else pl), "replace")
            got0 = suite_waits.grab_until(lambda: pixels(drv, *box0), lambda g: lit_share(g) >= 0.9, 5.0,
                                          period=0.01)
            first = round(time.monotonic() - t_load, 3) if lit_share(got0) >= 0.9 else None
            if first is None:
                print(f"NOTE  codecswitch play {k}: the first picture's area {lit_share(got0):.2f} lit after 5 s "
                      f"(box {box0}, cells {tile_rects(w)[2]})", flush=True)
            if first_only:
                return rows, None, hw, True, 0, [], None, first
            if not wait_for(lambda: ip.get("playlist-count") == lines, 30):
                return rows, None, hw, False, 0, [], None, first
            # The controller's jump to the clicked item (`set_property playlist-pos`): an H.264 one mid-list,
            # so each `<` and `>` has an item (mpv's `playlist-prev` is weak: none before the list's start)
            start = lines // 2 // len(names) * len(names)
            ip.cmd("set_property", "playlist-pos", start)
            if not wait_for(lambda: ip.get("playlist-pos") == start and (ip.get("time-pos") or 0) > 0.3, 15):
                return rows, None, hw, False, 0, [], None, first
            hw = ip.get("hwdec-current")

            def gap_ms():
                return [int(g) for g in re.findall(r"blik: render gap ([0-9]+) ms", log.read_text(errors="replace"))]

            at_start = gap_ms()

            def area():
                name = Path(ip.get("path") or "").name
                cells = tile_rects(w)[2]
                x, y, _, _ = window_rect(drv, w.proc.pid)
                cx, cy, cw, ch = cells[0] if cells else (0, 0, *window_rect(drv, w.proc.pid)[2:])
                fx, fy, fw, fh = fitted((cx, cy, cw, ch), sizes.get(name, "1920x1080"), inset=0.1)
                area.cell = (x + cx, y + cy, cw, ch)
                return name, (int(x + fx), int(y + fy), max(1, int(fw)), max(1, int(fh)))

            for i, (key, gap) in enumerate(zip(keys, gaps), 1):
                pos, was = ip.get("playlist-pos"), Path(ip.get("path") or "").name
                if not has_focus(drv, w):
                    raise RuntimeError(f"blik is not focused - {key} not sent")
                kb.tap(key)
                if not wait_for(lambda: ip.get("playlist-pos") != pos and ip.get("time-pos") is not None, 5):
                    moved = False
                    break
                t0 = time.monotonic()
                name, box = area()
                got = suite_waits.grab_until(lambda: pixels(drv, *box), lambda g: lit_share(g) >= 0.9, 1.5,
                                             period=0.02)
                lit = round(time.monotonic() - t0, 3) if lit_share(got) >= 0.9 else None
                shots = []
                if i % 5 == 0:
                    for s in range(3):
                        hold(1.0, "measured: three shots over 3 s, a clip that goes dark after its start is seen")
                        shots.append(lit_share(pixels(drv, *area()[1])))
                rows.append((was, name, lit, shots))
                if not osc:
                    hold(gap, "measured: the owner's pace between next / previous, 0.4-1.5 s")
                    continue
                # the pointer over uosc's timeline (the cell's bottom rows), left to right, about 10 moves a
                # second (thumbfast's thumbnails follow it), for the owner's pace between switches
                area()
                cx, cy, cw, ch = area.cell
                steps = max(2, int(gap / 0.1))
                for st in range(steps):
                    if not has_focus(drv, w):
                        raise RuntimeError("blik is not focused - the pointer not moved")
                    ptr.move_to(cx + cw * (0.1 + 0.8 * st / (steps - 1)), cy + ch - 8)
                    hold(gap / steps, "measured: the owner's pointer, about 10 moves a second over the timeline")
            # T-269: the render gaps by phase: the list's load (before the start), the switches, and on play 1
            # the window out of sight on the rig for 1 s (another workspace): blik's passes stop, and the
            # first pass back logs the gap
            switched = gap_ms()
            gap_lines = {"start": at_start, "switches": switched[len(at_start):], "away": None}
            if k == 1 and notes:
                subprocess.run(["swaymsg", "workspace", "codecswitch-away"], env=drv, capture_output=True, check=True)
                hold(1.0, "measured: the tiles window out of sight for 1 s")
                subprocess.run(["swaymsg", "workspace", "back_and_forth"], env=drv, capture_output=True, check=True)
                wait_for(lambda: len(gap_ms()) > len(switched), 5)
                gap_lines["away"] = gap_ms()[len(switched):]
            text = log.read_text(errors="replace") if log.exists() else ""
            stuck = text.count("not being called or stuck") if log.exists() else None
            # the variant did what it says: thumbfast drew thumbnails (uosc asked for them on the timeline)
            thumbs = text.count("Run command: overlay-add")
            files = [min(float(v) for v in m) for m in
                     re.findall(r"blik: render [0-9]+x[0-9]+ file lit ([0-9.]+) ([0-9.]+) ([0-9.]+) after", text)]
            return rows, stuck, hw, moved, thumbs, files, gap_lines, first
        finally:
            if ip is not None:
                ip.cmd("quit")
                ip.close()
            for pr in reversed(procs):
                pr.stop()
            for pid in own_window_pids(win):
                os.kill(pid, signal.SIGTERM)

    plays = [run(k) for k in range(1, runs + 1)]
    shorts = [run(runs + k, first_only=True)[7] for k in range(1, 4)]
    for k, (rows, stuck, hw, moved, thumbs, files, gap_lines, first) in enumerate(plays, 1):
        dark = [(i, a, b, lit, shots) for i, (a, b, lit, shots) in enumerate(rows, 1)
                if lit is None or (shots and min(shots) < 0.9)]
        lits = sorted(r[2] for r in rows if r[2] is not None)
        print(f"      play {k}: file samples {len(files)} (least {min(files) if files else None}), render gaps "
              f"{gap_lines}, loadlist to the first picture {first} s", flush=True)
        print(f"      play {k}: {len(rows)} switches, hwdec {hw}, thumbnails {thumbs}, every key moved the list "
              f"{moved}, vo stuck "
              f"{stuck}, s to lit median {lits[len(lits) // 2] if lits else None} max {lits[-1:]}, dark "
              f"{dark}", flush=True)
    every = [r for rows, *_ in plays for r in rows]
    bad = [(k, i, a, b, lit, shots) for k, (rows, *_) in enumerate(plays, 1)
           for i, (a, b, lit, shots) in enumerate(rows, 1) if lit is None or (shots and min(shots) < 0.9)]
    check(f"T-269: the controller's launch, a {lines}-line list of H.264 / AV1 / portrait AV1 clips with sound "
          f"(hwdec={hwdec}{', uosc + thumbfast, the pointer on the timeline' if osc else ''}), {runs} plays of {switches} switches by > / <: each new clip's area at least 90 % lit "
          f"within 1.5 s, and on three shots every 5th switch",
          len(every) == runs * switches and not bad,
          {"switches": len(every), "dark": bad[:8],
           "the key did not move the list": [k for k, p in enumerate(plays, 1) if not p[3]]})
    if notes:
        check("T-269: each play's tile log holds at least 5 `file lit` samples (1 s and 5 s after a file's first "
              "frame), each at least 0.9 lit", all(len(p[5]) >= 5 and min(p[5]) >= 0.9 for p in plays),
              [(len(p[5]), min(p[5]) if p[5] else None) for p in plays])
        away = (plays[0][6] or {}).get("away") or []
        check("T-269: the tiles window out of sight for 1 s leaves one `render gap` line of at least 800 ms",
              len(away) == 1 and away[0] >= 800, away)
        during = [(k, p[6]["switches"]) for k, p in enumerate(plays, 1) if p[6] and p[6]["switches"]]
        check("T-269: no render gap during the switches (blik's passes went on at each next / previous)",
              not during, during)
    # T-270: the list's files reach the core off the window thread
    longs = [p[7] for p in plays]
    print(f"      loadlist to the first picture: {lines} lines {longs} s, 3 lines {shorts} s", flush=True)
    if None not in longs and None not in shorts:
        med = (sorted(longs)[len(longs) // 2], sorted(shorts)[len(shorts) // 2])
    else:
        med = None
    check(f"T-270: the {lines}-line list's first picture lit on the screen within 50 ms of a 3-line list's "
          "(medians)", med is not None and med[0] - med[1] <= 0.05, {"medians": med, "long": longs, "3": shorts})
    if notes:
        starts = [(k, p[6]["start"]) for k, p in enumerate(plays, 1) if not p[6] or p[6]["start"]]
        check(f"T-270: no render gap while the {lines}-line list loads (each play's log before its jump)",
              not starts, starts)
    if osc:
        check("... uosc asked thumbfast for thumbnails on the timeline in every play (the owner's `overlay_add`)",
              all(p[4] >= 1 for p in plays), [p[4] for p in plays])
    hws = sorted({p[2] for p in plays}, key=str)
    check(f"... every play's hwdec-current is {hwdec} (vaapi is the owner's)", hws == [hwdec], hws)


# T-255 (D-304): the clips of viewvideo's three tiles, in tile order: (file name, WxH, codec, frames a second)
VIEWVIDEO_CLIPS = (("p1.mkv", "720x1280", "hevc", 30), ("w2.mkv", "1920x1080", "h264", 60),
                   ("p3.mkv", "720x1280", "hevc", 30))


def viewvideo_part(rig, kb):
    """T-255 (D-304): the controller starts a video-only list as view tiles (`--tile-view`), whose blik view opens its
    grid on a video, in place of plain tiles. Measured first, against plain tiles of the same lists in the
    same setup: a tiles window with the controller's profile (hwdec=vaapi) and keys, three helpers each sent one
    `loadlist ... replace` (a portrait HEVC 720x1280, a 1920x1080 60 fps H.264, a portrait HEVC), fresh
    windows, VIEWVIDEO_RUNS of each kind (default 10), alternating. Per tile: the seconds from its loadlist
    to its clip area 90 % lit on the screen, four shots of the three tiles, the drops over 10 s on its socket;
    the window's CPU over those 10 s. D-304's bar: the view tiles at least 90 % lit on every shot, 0 drops
    where the plain tiles drop 0, their first frame at most 50 ms after the plain tiles' (median), their CPU
    at most 1.25x (median). Then in a view tile on a video, --keys=mpv: Shift+Enter and F8 open blik's grid
    and the same key closes it (Esc there only leaves fullscreen, D-247). By name only (PARTS=viewvideo), about 40 s a pair of runs."""
    drv = rig.driver_env()
    folder = SCRATCH / "viewvideo"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for name, size, codec, rate in VIEWVIDEO_CLIPS:
        lit_clip(folder / name, size, codec, secs=20, rate=rate)
    mpvdir = folder / "mpv"
    mpvdir.mkdir()
    (mpvdir / "mpv.conf").write_text("[player]\nhwdec=vaapi\n")
    cfg = str(config("viewvideo"))
    n = int(os.environ.get("VIEWVIDEO_RUNS", "10"))

    def drops(ip):
        """Dropped + delayed frames on a tile's socket; None when the socket gives no drop count."""
        d = ip.get("frame-drop-count")
        return None if d is None else d + (ip.get("vo-delayed-frame-count") or 0)

    def run(k, view, keys=False):
        """One window of three tiles: {first: [s], shots: [[share]], drops: [n], cpu: %, notes, grid}."""
        env = rig.env_for(f"blik-video-viewvideo-{k}-{'view' if view else 'plain'}", fresh=True)
        win = folder / f"w{k}{'v' if view else 'p'}.sock"
        w = Proc([str(BLIK), "--verbose", "--keys=mpv", "--tiles", "--tile-sound=all", "--config", cfg,
                  f"--mpv-config={mpvdir}", "--mpv-profile=player", f"--input-ipc-server={win}"], env)
        procs, ipcs = [w], []
        out = {"first": [], "shots": [], "drops": [], "cpu": None, "notes": [], "grid": None}
        try:
            Ipc(win, timeout=10).close()
            frames_after(w, 0, 2, 3.0)  # the tiles window drew
            logs = []
            for t, (name, size, _codec, _rate) in enumerate(VIEWVIDEO_CLIPS, 1):
                sock = folder / f"t{k}{t}{'v' if view else 'p'}.sock"
                log = folder / f"t{k}{t}{'v' if view else 'p'}.mpv.log"
                logs.append(log)
                pl = folder / f"l{t}.pl"
                pl.write_text(f"{folder / name}\n")
                procs.append(Proc([str(BLIK), f"--tile-into={win}", *(["--tile-view"] if view else []),
                                   f"--input-ipc-server={sock}", f"--log-file={log}", "--keys=mpv",
                                   "--image-display-duration=inf", "--config", cfg], env))
                if not wait_for(lambda s=sock: s.exists(), 10) or not wait_for(
                        lambda t=t: len(tile_rects(w)[2]) == t, 5):
                    return out
                ip = Ipc(sock, timeout=10)
                ipcs.append(ip)
                x, y, _ww, _wh = window_rect(drv, w.proc.pid)
                r = tile_rects(w)[2][t - 1]
                fx, fy, fw, fh = fitted((x + r[0], y + r[1], r[2], r[3]), size, inset=0.1)
                box = (int(fx), int(fy), max(1, int(fw)), max(1, int(fh)))
                t0 = time.monotonic()
                ip.cmd("loadlist", str(pl), "replace")
                got = suite_waits.grab_until(lambda b=box: pixels(drv, *b), lambda g: lit_share(g) >= 0.9, 8,
                                             period=0.005)
                out["first"].append(round(time.monotonic() - t0, 3) if lit_share(got) >= 0.9 else None)
            wait_for(lambda: all((i.get("time-pos") or 0) > 0.5 for i in ipcs), 5)
            x, y, _ww, _wh = window_rect(drv, w.proc.pid)
            rects = tile_rects(w)[2]
            boxes = []
            for r, (_name, size, _codec, _rate) in zip(rects, VIEWVIDEO_CLIPS):
                fx, fy, fw, fh = fitted((x + r[0], y + r[1], r[2], r[3]), size, inset=0.1)
                boxes.append((int(fx), int(fy), max(1, int(fw)), max(1, int(fh))))
            for i in range(4):
                if i:
                    hold(0.5, "measured: four shots over 1.5 s; a broken tile stays broken for good (h132)")
                out["shots"].append([lit_share(pixels(drv, *b)) for b in boxes])
            d0, c0, t0 = [drops(i) for i in ipcs], cpu_ticks(w.proc.pid), time.monotonic()
            hold(10.0, "measured: 10 s of three tiles playing, their drops and the window's CPU")
            d1, c1, t1 = [drops(i) for i in ipcs], cpu_ticks(w.proc.pid), time.monotonic()
            out["drops"] = [None if a is None or b is None else b - a for a, b in zip(d0, d1)]
            out["cpu"] = round((c1 - c0) / TICK / (t1 - t0) * 100, 1)
            out["notes"] = [render_notes(lg) for lg in logs]
            if keys:
                def tap(key):
                    if not has_focus(drv, w):
                        raise RuntimeError(f"blik is not focused - {key} not sent")
                    kb.tap(key)
                got = []
                # the key that opens the grid closes it; Esc there only leaves fullscreen (D-247, D-304)
                for key in ("shift+Return", "F8"):
                    on0, off0 = len(w.lines("blik: grid on")), len(w.lines("blik: grid off"))
                    tap(key)
                    on = wait_for(lambda o=on0: len(w.lines("blik: grid on")) == o + 1, 3)
                    tap(key)
                    off = wait_for(lambda o=off0: len(w.lines("blik: grid off")) == o + 1, 3)
                    got.append((key, bool(on), bool(off)))
                out["grid"] = (got, w.proc.poll() is None,
                               [x_ for x_ in w.out if x_.startswith("blik: grid")][-4:])
        finally:
            for i in ipcs:
                i.close()
            for h in procs[1:]:
                h.stop()
            w.stop()
        return out

    def median(xs):
        xs = sorted(v for v in xs if v is not None)
        return xs[len(xs) // 2] if xs else None

    views, plains = [], []
    for k in range(1, n + 1):
        pair = [(True, views), (False, plains)]
        for view, rows in (pair if k % 2 else pair[::-1]):
            rows.append(run(k, view, keys=view and k == 1))
            r = rows[-1]
            print(f"      run {k} {'view ' if view else 'plain'}: first frame s {r['first']}, shots "
                  f"{[min(s) for s in r['shots']]}, drops {r['drops']}, cpu {r['cpu']} %, VO to the first size "
                  f"change ms {[x_['gap'] for x_ in r['notes']]}, texture before VO "
                  f"{[x_['new_before_vo'] for x_ in r['notes']]}", flush=True)

    def flat(rows, key):
        return [v for r in rows for v in r[key]]

    v_first, p_first = median(flat(views, "first")), median(flat(plains, "first"))
    v_cpu, p_cpu = median([r["cpu"] for r in views]), median([r["cpu"] for r in plains])
    print(f"      D-304: first frame median view {v_first} s, plain {p_first} s; CPU median view {v_cpu} %, "
          f"plain {p_cpu} %", flush=True)
    v_shots = [v for r in views for s in r["shots"] for v in s]
    check(f"T-255: {n} windows of three view tiles (portrait HEVC, 1080p60 H.264, portrait HEVC): every tile's clip "
          f"area at least 90 % lit on four shots", len(v_shots) == 12 * n and min(v_shots) >= 0.9,
          {"runs below": [k for k, r in enumerate(views, 1) if len(r["shots"]) < 4 or min(min(s) for s in r["shots"]) < 0.9]})
    p_shots = [v for r in plains for s in r["shots"] for v in s]
    check(f"... the same lists as plain tiles, {n} windows: every clip area at least 90 % lit (the comparison's "
          f"base)", len(p_shots) == 12 * n and min(p_shots) >= 0.9,
          {"runs below": [k for k, r in enumerate(plains, 1) if len(r["shots"]) < 4 or min(min(s) for s in r["shots"]) < 0.9]})
    clean = [k for k, r in enumerate(plains) if r["drops"] and all(d == 0 for d in r["drops"])]
    v_drops = [views[k]["drops"] for k in clean]
    check("D-304: a view tile drops 0 frames in 10 s where the plain tiles of that pair dropped 0",
          bool(clean) and all(d is not None and d == 0 for ds in v_drops for d in ds),
          {"pairs with plain 0": len(clean), "view drops there": v_drops,
           "plain drops": [r["drops"] for r in plains]})
    check("D-304: the view tiles' first frame on the screen at most 50 ms after the plain tiles' (median of every "
          "tile's loadlist to its clip area 90 % lit)",
          v_first is not None and p_first is not None and v_first <= p_first + 0.05,
          {"view s": v_first, "plain s": p_first, "view, all": flat(views, "first"),
           "plain, all": flat(plains, "first")})
    check("D-304: the tiles window's CPU with three view tiles at most 1.25x with three plain tiles (median "
          "over 10 s)", v_cpu is not None and p_cpu is not None and v_cpu <= 1.25 * p_cpu,
          {"view %": v_cpu, "plain %": p_cpu})
    grid = views[0]["grid"] if views else None
    check("T-255: in a view tile on a video (--keys=mpv), Shift+Enter and F8 each open blik's grid and the same "
          "key closes it", grid is not None and all(on and off for _k, on, off in grid[0]) and grid[1], grid)


CHURN_TILES = (
    # (what, the clip's size, files in the list): tile 1 restarts one 4:3 clip again and again (H-116's
    # dark tile swung 4:3 <-> 16:9), tiles 2 and 3 change files at one shape, tile 4 changes shape
    ("restarts", "640x480", 10),
    ("portrait files", "360x640", 8),
    ("square files", "480x480", 8),
    ("16:9 and 3:2 files", ("640x360", "720x480"), 8),
)


def churn_log(log, t0, after):
    """T-222: a tile log's render size changes, decoder opens and lit samples later than `after`
    (monotonic s), the log's clock started at `t0`: (sizes [(t, WxH)], opens, lits [(WxH, least)])."""
    sizes, opens, lits = [], 0, []
    if not log.exists():
        return sizes, opens, lits
    for line in log.read_text(errors="replace").splitlines():
        m = re.match(r"\[\s*([0-9.]+)\]", line)
        if not m or t0 + float(m.group(1)) < after:
            continue
        r = re.search(r"blik: render (\d+x\d+) \((?:new|was \d+x\d+)\)", line)
        if r:
            sizes.append((float(m.group(1)), r.group(1)))
        if "[vd] Opening decoder" in line:
            opens += 1
        r = re.search(r"blik: render (\d+x\d+) lit ([0-9.]+) ([0-9.]+) ([0-9.]+)", line)
        if r:
            lits.append((r.group(1), min(float(r.group(k)) for k in (2, 3, 4))))
    return sizes, opens, lits


# thumbfast (public, MPL-2.0) the same way: BLIK_THUMBFAST names another copy (D-299)
THUMBFAST = Path(os.environ.get("BLIK_THUMBFAST", Path.home() / ".local" / "share" / "mpvtender" / "plugins"
                                / "thumbfast" / "thumbfast.lua"))


def sound_clip(path, size, secs=40, rate=30, picture="testsrc2"):
    """A clip with a sound track (a test picture and a tone): mute has something to act on. `picture` is a lavfi
    source (`color=c=0x404040` a still grey, on which the OSC's bar is seen appearing)."""
    cached_clip(path, ["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                       f"{picture}{':' if '=' in picture else '='}s={size}:r={rate}:d={secs}",
                       "-f", "lavfi", "-i", f"sine=frequency=440:duration={secs}", "-c:v", "libx264", "-preset",
                       "veryfast", "-c:a", "aac", "-shortest"])


def mute_part(rig, kb, ptr):
    """T-223 (D-269): a mute set with m holds. One video: m, then a click on the seekbar (mpv's OSC, or uosc
    with thumbfast as the controller's profile adds them, from mpvtender's folder) seeks and leaves it muted. Two
    tiles (`tile_sound = "focused"`): the muted tile stays muted through a seekbar click, the other tile gets the
    sound when a click focuses it, and the muted tile is still muted when the focus comes back (0.6.79 gave
    it the sound); m again there gives it back, and it keeps the sound through the next focus move. T-488: the
    tile's sound button (the strip's, or the row's under uosc's mode) mutes the tile you hear, and unmutes tile 1
    when the focus comes back to it muted (the plain profile only)."""
    drv = rig.driver_env()
    folder = SCRATCH / "mute"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    a, b = folder / "a.mkv", folder / "b.mkv"
    sound_clip(a, "1280x720", picture="color=c=0x404040")
    sound_clip(b, "960x720", picture="color=c=0x404040")
    profiles = ["plain"]
    if UOSC.is_dir() and THUMBFAST.is_file():
        mpv = folder / "mpv"
        mpv.mkdir()
        (mpv / "mpv.conf").write_text(f"[player]\nosc=no\nscripts-append={UOSC}\nscripts-append={THUMBFAST}\n")
        profiles.append("uosc")
    else:
        print(f"NOTE  mute with uosc + thumbfast skipped, its checks not run: no {UOSC} or {THUMBFAST} (T-244)",
              flush=True)
    cfg = str(config("mute", UOSC_UI + 'at_end = "stay"\ntile_sound = "focused"\n'))
    for shape in ("one", "tiles"):
        for prof in profiles:
            sock = folder / f"{shape}-{prof}.sock"
            argv = [str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={sock}"]
            if prof == "uosc":
                argv += [f"--mpv-config={folder / 'mpv'}", "--mpv-profile=player"]
            argv += ["--tiles", str(a), str(b)] if shape == "tiles" else [str(a)]
            b_ = Proc(argv, rig.env_for(f"blik-video-mute-{shape}-{prof}", fresh=True))
            ipc = None
            try:
                ipc = Ipc(sock)
                wait_for(lambda: (ipc.get("time-pos") or -1) > 1.5, 15)
                if not has_focus(drv, b_):
                    raise RuntimeError(f"mute {shape} {prof}: blik is not focused")
                x, y, ww, wh = window_rect(drv, b_.proc.pid)
                if shape == "tiles":
                    wait_for(lambda: len(tile_rects(b_)[2]) == 2
                             and max(r[0] + r[2] for r in tile_rects(b_)[2]) > ww * 0.9, 5)
                    rects = tile_rects(b_)[2]
                else:
                    rects = [(0.0, 0.0, float(ww), float(wh))]
                if shape == "tiles" and prof == profiles[0]:
                    # T-486 (D-405): a tile the window opened (`--tiles FILES`, no helper) says its first frame on
                    # the window's stdout under --verbose (a playing tile drew it already)
                    said = re.compile(r"blik: tile (\d+) shown index=0 kind=video asked_unix_ms=\d+ "
                                      r"shown_unix_ms=\d+ ms=\d+$")
                    tiles_said = wait_for(lambda: {m.group(1) for m in map(said.match, b_.out) if m} == {"1", "2"}, 2)
                    check("mute: each tile the window opened prints its `blik: tile N shown` line (T-486)",
                          tiles_said, [x for x in b_.out if " shown " in x][:4])

                def mute_now(want, focus=None):
                    # the focused tile first (its focus line), then its mute (the window socket answers the
                    # focused tile's); the old fixed 0.8 s is the timeout x 3
                    if focus is not None:
                        wait_for(lambda: tile_rects(b_)[0] == focus, 2.4)
                    wait_for(lambda: ipc.get("mute") is want, 2.4)
                    return ipc.get("mute")

                last_click = [0.0]

                def click(px, py, osc=False):
                    if not has_focus(drv, b_):
                        raise RuntimeError(f"mute {shape} {prof}: blik is not focused - click not sent")
                    gap = 0.65 - (time.monotonic() - last_click[0])
                    if gap > 0:
                        hold(gap, "measured: clicks 0.65 s apart, egui takes two within 0.3 s for a double, "
                             "three within 0.6 s for a triple")
                    band = (int(px - 300), int(py - 25), 600, 50)
                    before = pixels(drv, *band) if osc else None
                    for dx in (0, 2):  # a second motion: the OSC and uosc wake on movement
                        n0 = len(b_.out)
                        ptr.move_to(px + dx, py)
                        frames_after(b_, n0, 2, 1.0)  # the window ran a frame after the motion
                    if osc:  # the OSC's bar (uosc's timeline) drawn over the still grey
                        pixels_until(drv, band, lambda g: moved(g, before) >= 100, 1.5)
                    ptr.click("left")
                    last_click[0] = time.monotonic()

                def key(k):
                    if not has_focus(drv, b_):
                        raise RuntimeError(f"mute {shape} {prof}: blik is not focused - {k} not sent")
                    kb.tap(k)

                r1 = rects[0]
                key("m")
                muted = mute_now(True)
                t0 = ipc.get("time-pos") or 0
                # the seekbar: the OSC's bottom bar and uosc's timeline sit at the area's bottom
                click(x + r1[0] + r1[2] * 0.35, y + r1[1] + r1[3] - 22, osc=True)
                wait_for(lambda: abs((ipc.get("time-pos") or 0) - t0) > 3, 2.4)
                after_seek = mute_now(True)
                t1 = ipc.get("time-pos") or 0
                check(f"mute {shape} {prof}: m mutes, a click on the seekbar seeks and leaves it muted",
                      muted is True and after_seek is True and abs(t1 - t0) > 3, (muted, after_seek, t0, t1))
                if shape != "tiles":
                    continue
                r2 = rects[1]
                click(x + r2[0] + r2[2] / 2, y + r2[1] + r2[3] / 2)
                other = mute_now(False, focus=2)
                click(x + r1[0] + r1[2] / 2, y + r1[1] + r1[3] / 2)
                back = mute_now(True, focus=1)
                check(f"mute tiles {prof}: tile 2 gets the sound when focused, tile 1 is still muted when the focus "
                      "comes back", other is False and back is True and tile_rects(b_)[0] == 1,
                      (other, back, tile_rects(b_)[0]))
                key("m")
                again = mute_now(False)
                click(x + r2[0] + r2[2] / 2, y + r2[1] + r2[3] / 2)
                wait_for(lambda: tile_rects(b_)[0] == 2, 2.4)
                click(x + r1[0] + r1[2] / 2, y + r1[1] + r1[3] / 2)
                kept = mute_now(False, focus=1)
                check(f"mute tiles {prof}: m again gives tile 1 the sound, and it keeps it through a focus move",
                      again is False and kept is False, (again, kept))
                if prof != profiles[0]:
                    continue

                def sound_at(n):
                    """Tile n's sound button (x, y, w, h) in the window, from its last strip or row line."""
                    pat = re.compile(rf"blik: tile {n} (?:strip|buttons) (.*)$")
                    for line in reversed(b_.out):
                        m = pat.match(line)
                        got = dict(p.partition(" at ")[::2] for p in m.group(1).split("; ")) if m else {}
                        if "sound" in got:
                            return tuple(float(v) for v in got["sound"].split(","))
                    return None

                def press_sound(n, r):
                    """Wake tile n's buttons (the pointer to its middle), then click its sound button."""
                    n0 = len(b_.out)
                    ptr.move_to(int(x + r[0] + r[2] / 2), int(y + r[1] + r[3] / 2))
                    wait_for(lambda: sound_at(n) is not None and len(b_.out) > n0, 3)
                    at = sound_at(n)
                    if at:
                        click(int(x + at[0] + at[2] / 2), int(y + at[1] + at[3] / 2))
                    return at is not None

                # T-488 (D-406): the sound button under "focused", the focus following the pointer (the defaults):
                # the tile you hear mutes; after tile 2 had the sound, tile 1 comes back muted (its own mute) and
                # a click on its sound unmutes it
                ok1 = press_sound(1, r1)
                own_muted = mute_now(True, focus=1)
                click(x + r2[0] + r2[2] / 2, y + r2[1] + r2[3] / 2)
                two = mute_now(False, focus=2)
                ok2 = press_sound(1, r1)
                one = mute_now(False, focus=1)
                check("mute tiles: the sound button mutes the tile you hear; tile 2 then has the sound; tile 1's sound "
                      "button unmutes tile 1 when the focus is back (T-488)",
                      ok1 and ok2 and own_muted is True and two is False and one is False,
                      (ok1, ok2, own_muted, two, one))
                # T-524: the keys on tile 2, the pointer still on tile 1: 9 raises tile 2s slider beside the strip
                # tile 1 shows for the pointer
                n0 = len(b_.out)
                ptr.move_to(int(x + r1[0] + r1[2] / 2), int(y + r1[1] + r1[3] / 2) - 20)
                frames_after(b_, n0, 2, 1.0)
                key("alt+Right")
                wait_for(lambda: tile_rects(b_)[0] == 2, 2.4)
                at2, n0 = tile_rects(b_)[0], len(b_.out)
                key("9")
                rose = wait_for(lambda: any(o.startswith("blik: tile 2 slider at ") for o in b_.out[n0:]), 2)
                fell = wait_for(lambda: "blik: tile slider hidden" in b_.out[n0:], 4)
                check("mute tiles: 9 raises the slider of the tile with the keys, the pointer on another (T-524)",
                      at2 == 2 and rose and fell, (at2, rose, fell, b_.out[n0:][-6:]))
            finally:
                if ipc:
                    ipc.close()
                b_.stop()


def tilechurn_part(rig, kb):
    """T-222: H-116's tile logs showed four tiles swinging in step between two sizes, dozens of times,
    and the tile swinging between 4:3 and 16:9 drew dark (lit 0.02 for over 5 s, 0.33 / 0.64 / 0.69).
    `video-params/aspect` is unavailable between files and while a video starts again; the layout then
    gives that tile 16:9 and reshapes every tile, and again at the real shape. The controller's lists
    hold several files, journal 0273's one long clip each. Here four helpers as the controller starts
    them (vaapi profile, a window beside, `best`), each with a local `.pl` list of short lit clips
    (CHURN_TILES): only tile 4's shape changes, so each tile may reshape once per tile 4 file change and
    no more; every lit sample of each tile's log at least 0.9; three of four grim shots of tiles 1-3 at
    least 0.9 lit; no render size beyond the window."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilechurn"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    lists = []
    for k, (_what, size, files) in enumerate(CHURN_TILES, 1):
        sizes = size if isinstance(size, tuple) else (size,)
        clips = []
        for j, sz in enumerate(sizes):
            clip = folder / f"c{k}-{j}.mkv"
            lit_clip(clip, sz, "h264", secs=1.2 if k == 1 else 1.5)
            clips.append(clip)
        lists.append([str(clips[i % len(clips)]) for i in range(files)])
    mpvdir = folder / "mpv"
    mpvdir.mkdir()
    # CHURN_HWDEC=no tells libmpv's vaapi path from its software one (T-253); the controller's
    # profile is vaapi
    (mpvdir / "mpv.conf").write_text(f"[player]\nhwdec={os.environ.get('CHURN_HWDEC', 'vaapi')}\n")
    pic = folder / "beside.jpg"
    os.link(PICS / "cc0-camera-01.jpg", pic)
    cfg = str(config("tilechurn"))
    env = rig.env_for("blik-video-tilechurn", fresh=True)
    flags = ["--tile-sound=all", "--image-display-duration=inf", "--keys=mpv", "--config", cfg,
             f"--mpv-config={mpvdir}", "--mpv-profile=player"]
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in range(1, 5)]
    logs = [folder / f"t{k}.mpv.log" for k in range(1, 5)]
    procs, ipcs, starts = [], [], []
    try:
        n = Proc([str(BLIK), "--config", cfg, str(pic)], env)
        procs.append(n)
        wait_for(lambda: focused_pid(drv) == n.proc.pid, 10)
        w = Proc([str(BLIK), "--verbose", "--tiles", f"--input-ipc-server={win}", *flags], env)
        procs.append(w)
        wait_for(lambda: win.exists(), 5)
        for k in range(4):
            starts.append(time.monotonic())
            procs.append(Proc([str(BLIK), f"--tile-into={win}", f"--input-ipc-server={socks[k]}",
                               f"--log-file={logs[k]}", *flags], env))
            hold(0.05, "measured: the controller's launch, its tiles started 50 ms apart")
        for k in range(4):
            wait_for(lambda: socks[k].exists(), 10)
            ip = Ipc(socks[k], timeout=10)
            ipcs.append(ip)
            pl = folder / f"t{k + 1}.pl"
            pl.write_text("".join(f"{f}\n" for f in lists[k]))
            r = ip.cmd("loadlist", str(pl), "replace")
            if r.get("error") != "success":
                print(f"      loadlist on tile {k + 1}: {r}", flush=True)
        ipcs[-1].cmd("set_property", "blik-tiles-layout", "best")
        up = wait_for(lambda: len(tile_rects(w)[2]) == 4
                      and all((ip.get("time-pos") or 0) > 0.3 for ip in ipcs), 15)
        settled = time.monotonic() + 0.5
        hold(0.5, "measured: the reshape count starts 0.5 s after every tile plays (journal 0275)")
        shots = []
        for _ in range(4):
            x, y, _, _ = window_rect(drv, w.proc.pid)
            rects = tile_rects(w)[2]
            row = []
            for k in range(3):
                if k < len(rects):
                    fx, fy, fw, fh = fitted(rects[k], CHURN_TILES[k][1])
                    row.append(lit_share(pixels(drv, int(x + fx), int(y + fy), max(1, int(fw)),
                                                max(1, int(fh)))))
            shots.append(row)
            hold(1.5, "measured: four shots 1.5 s apart through tile 4's file changes")
        hold(3.0, "measured: 9 s of tile 4's file changes counted in the logs (journal 0275)")
        ended = time.monotonic()
        _, _, ww, wh = window_rect(drv, w.proc.pid)
        got = [churn_log(lg, t0, settled) for lg, t0 in zip(logs, starts)]
        changes = [len(sz) for sz, _o, _l in got]
        shape_opens = got[3][1]
        check("T-222: four tiles of short files (one restarting, two at one shape, one changing shape): each "
              "tile reshapes at most once per file change of the tile that changes shape",
              up and all(c <= shape_opens + 1 for c in changes),
              (up, f"reshapes per tile {changes}", f"tile 4 decoder opens {shape_opens}",
               f"opens per tile {[o for _s, o, _l in got]}", f"{ended - settled:.1f} s"))
        lits = [[v for _sz, v in lt] for _s, _o, lt in got]
        # T-253: a dark sample's own line and the one read again at the next render (numbers only)
        dark = [f"t{k}: {ln.split('blik: ', 1)[1]}" for k, lg in enumerate(logs, 1) if lg.exists()
                for ln in lg.read_text(errors="replace").splitlines()
                for m in [re.search(r"blik: render \d+x\d+ lit ([0-9.]+) ([0-9.]+) ([0-9.]+)", ln)]
                if m and (min(float(m.group(i)) for i in (1, 2, 3)) < 0.9 or "again" in ln)]
        check("T-222: ... every lit sample of each tile's log at least 0.9, at least one per tile",
              up and all(lt and min(lt) >= 0.9 for lt in lits), (lits, dark) if dark else lits)
        good = [sum(1 for row in shots if len(row) > k and row[k] >= 0.9) for k in range(3)]
        check("T-222: ... tiles 1-3 at least 90 % lit on three of four shots", up and min(good) >= 3,
              (good, shots))
        every = [s_ for lg in logs for s_ in render_notes(lg)["sizes"]]
        over = [s_ for s_ in every if int(s_.split("x")[0]) > ww or int(s_.split("x")[1]) > wh]
        check("T-222: ... no tile renders larger than the window", up and every and not over,
              (f"{ww}x{wh}", sorted(set(over))))
        if not up:
            print("      the window's last lines: " + " | ".join(w.out[-8:]), flush=True)
        for ip in ipcs:
            ip.cmd("quit")
        wait_for(lambda: w.proc.poll() is not None, 8)
    finally:
        for ip in ipcs:
            ip.close()
        for pr in reversed(procs):
            pr.stop()


def ctltiles_view(rig, folder, base, cfg, pic):
    """T-221, the view tile: the controller sends a list holding a picture as a `--tile-view` helper
    (the media library organizer's D-338, D-339), a whole blik view with its own core. H-112's fix
    (fdc6741) keeps that core from rendering until its cell is known, but a later reshape is a size
    change too: here the view tile joins first with its portrait clip (then a picture), the two plain
    tiles join after it, and the window beside closes. Its clip's area, four shots after each reshape,
    at least 90 % lit."""
    drv = rig.driver_env()
    env = rig.env_for("blik-video-ctltiles-view", fresh=True)
    flags = ["--tile-sound=all", "--image-display-duration=inf", "--keys=mpv", "--config", cfg]
    win = folder / "wv.sock"
    socks = [folder / f"tv{k}.sock" for k in (1, 2, 3)]
    procs, ipcs = [], []

    def view_cell(w):
        """The view tile's clip area: its cell (tile 1) fitted to the clip."""
        rects = tile_rects(w)[2]
        return (rects[0], CTL_SIZES[0]) if rects else None

    def lit_now(w):
        c = view_cell(w)
        if not c:
            return None
        x, y, _, _ = window_rect(drv, w.proc.pid)
        fx, fy, fw, fh = fitted(*c)
        return lit_share(pixels(drv, int(x + fx), int(y + fy), max(1, int(fw)), max(1, int(fh))))

    def lit4(w):
        # first the clip drawn (lit) in its new cell, then four shots 1 s apart: a cell that goes dark
        # between them fails the check
        wait_for(lambda: (lit_now(w) or 0) >= 0.9, 6)
        out = []
        for i in range(4):
            if i:
                hold(1.0, "measured: four shots over 3 s, a cell that goes dark in between is seen")
            v = lit_now(w)
            if v is None:
                return out
            out.append(v)
        return out

    try:
        n = Proc([str(BLIK), "--config", cfg, str(pic)], env)
        procs.append(n)
        wait_for(lambda: focused_pid(drv) == n.proc.pid, 10)
        w = Proc([str(BLIK), "--verbose", "--tiles", f"--input-ipc-server={win}", *flags], env)
        procs.append(w)
        wait_for(lambda: win.exists(), 5)
        # the view tile first: its list a portrait clip, then a picture (the controller's `.pl` of
        # http URLs)
        procs.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", f"--input-ipc-server={socks[0]}",
                           *flags], env))
        wait_for(lambda: socks[0].exists(), 10)
        v = Ipc(socks[0], timeout=10)
        ipcs.append(v)
        pl = folder / "mpv-view-1.pl"
        if not (folder / "view-pic.jpg").exists():
            os.link(pic, folder / "view-pic.jpg")
        pl.write_text(f"{base}h264-1.mkv\n{base}view-pic.jpg\n")
        v.cmd("loadlist", str(pl), "replace")
        up1 = wait_for(lambda: w.lines("blik: tile 1 view up") and len(tile_rects(w)[2]) == 1, 15)
        alone = lit4(w)
        # two plain tiles join: the view tile's cell shrinks twice
        for k in (2, 3):
            procs.append(Proc([str(BLIK), f"--tile-into={win}", f"--input-ipc-server={socks[k - 1]}", *flags],
                              env))
            wait_for(lambda: socks[k - 1].exists(), 10)
            ip = Ipc(socks[k - 1], timeout=10)
            ipcs.append(ip)
            p2 = folder / f"mpv-view-{k}.pl"
            p2.write_text(f"{base}h264-{k}.mkv\n")
            ip.cmd("loadlist", str(p2), "replace")
            wait_for(lambda: len(tile_rects(w)[2]) == k, 10)  # this tile in the layout before the next joins
        ipcs[-1].cmd("set_property", "blik-tiles-layout", "best")
        up3 = wait_for(lambda: len(tile_rects(w)[2]) == 3 and tile_layout(w) == "best", 15)
        three = lit4(w)
        laid = tile_rects(w)[2]
        n.stop()
        wait_for(lambda: tile_rects(w)[2] != laid, 6)  # the retile once the window beside is gone
        retiled = lit4(w)
        rects = [tuple(int(c) for c in r) for r in tile_rects(w)[2]]
        check("the controller's view tile (a portrait clip, then a picture): its clip at least 90 % lit alone, after two "
              "plain tiles join, and after the window beside closes (H-112's look after a later reshape)",
              up1 and up3 and len(alone) == len(three) == len(retiled) == 4
              and min(alone + three + retiled) >= 0.9, (up1, up3, rects, alone, three, retiled))
        for ip in ipcs:
            ip.cmd("quit")
        wait_for(lambda: w.proc.poll() is not None, 8)
    finally:
        for ip in ipcs:
            ip.close()
        for pr in reversed(procs):
            pr.stop()


def two_tone(path, size, left, right, secs=None):
    """A picture (or with `secs` an H.264 clip) of `size` WxH: its left half `left`, its right half
    `right` (ffmpeg colour names). Two halves, not one colour: a texture left over from another size
    shows them sheared or swapped, which one solid colour would hide."""
    w, h = (int(v) for v in size.split("x"))
    rate = f":r=30:d={secs}" if secs else ""
    graph = (f"color=c={left}:s={w // 2}x{h}{rate}[a];color=c={right}:s={w // 2}x{h}{rate}[b];"
             f"[a][b]hstack,format={'yuv420p' if secs else 'rgb24'}[out0]")
    enc = ["-c:v", "libx264", "-preset", "veryfast", "-g", "30"] if secs else ["-frames:v", "1"]
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i", graph, *enc, str(path)],
                   check=True, stdin=subprocess.DEVNULL)


RGB = {"red": (255, 0, 0), "white": (255, 255, 255), "blue": (0, 0, 255), "lime": (0, 255, 0),
       "yellow": (255, 255, 0)}


def share(img, rgb, tol=48, step=4):
    """The share of a region's pixels (every `step`th) within `tol` of `rgb` on each channel."""
    n = ok = 0
    for i in range(0, len(img) - 2, 3 * step):
        n += 1
        ok += abs(img[i] - rgb[0]) <= tol and abs(img[i + 1] - rgb[1]) <= tol and abs(img[i + 2] - rgb[2]) <= tol
    return ok / max(1, n)


def halves_shown(drv, rect, left, right):
    """(left share, right share) of a two-tone picture drawn over `rect` (screen x, y, w, h): its left
    and right thirds, from 10 % to 70 % of its height (clear of the focus outline, uosc's bar, the plate)."""
    x, y, w, h = rect
    y0, hh = int(y + h * 0.10), max(1, int(h * 0.60))
    a = pixels(drv, int(x + w * 0.08), y0, max(1, int(w * 0.34)), hh)
    b = pixels(drv, int(x + w * 0.58), y0, max(1, int(w * 0.34)), hh)
    return round(share(a, RGB[left]), 3), round(share(b, RGB[right]), 3)


def redraw_part(rig, kb, ptr):
    """T-179: a tile or the viewer's video area whose size changes is drawn again at once, never left
    with the GPU's leftovers until mpv's next frame (the controller's picture tiles held garbage for their
    5 s, 2026-11-06). Two two-tone pictures as helpers' tiles with `--image-display-duration=inf` (they
    never get a new frame), reshaped by a clip a helper adds, alt+l twice and that clip's tile quitting; a
    paused clip in the viewer, its window resized twice. Each state: >= 95 % of each half its own
    colour."""
    folder = SCRATCH / "redraw"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    media = {"rw.png": ("640x360", "red", "white", None), "bw.png": ("360x640", "blue", "white", None),
             "lw.mkv": ("480x480", "lime", "white", 20), "yb.mkv": ("640x360", "yellow", "blue", 20)}
    for name, (size, left, right, secs) in media.items():
        two_tone(folder / name, size, left, right, secs)
    drv = rig.driver_env()
    env = rig.env_for("blik-video-redraw", fresh=True)
    cfg = str(config("redraw"))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in (1, 2, 3)]
    procs = []

    def helper(k, *args):
        """A tile through the helper, as the controller adds its pictures (`--tiles` itself takes videos
        only)."""
        procs.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg,
                           f"--input-ipc-server={socks[k - 1]}", *args], env))

    def tap(b, k):
        if not has_focus(drv, b):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)

    def tiles_shown(b, tones):
        """Each tile's (left, right) shares, tile by tile, from the last layout line."""
        wx, wy, _, _ = window_rect(drv, b.proc.pid)
        rects = tile_rects(b)[2]
        return [halves_shown(drv, (wx + r[0], wy + r[1], r[2], r[3]), *t) for r, t in zip(rects, tones)]

    def drawn_at(b, n, label, tones):
        # the layout line, then the grabs until every tile shows its two halves; the old fixed 1.5 s is the
        # timeout, so a tile left with the GPU's leftovers (a picture never gets a new frame) still fails
        laid = wait_for(lambda: len(tile_rects(b)[2]) == n, 8)
        ok = lambda g: len(g) == n and all(min(s) >= 0.95 for s in g)  # noqa: E731
        got = wait_for(lambda: (g := tiles_shown(b, tones)) and ok(g) and g, 1.5) or tiles_shown(b, tones)
        check(f"redraw: {label}: every tile drawn at its new shape (>= 95 % of each half its colour)",
              laid and ok(got), got)

    b = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    procs.append(b)
    ipc3 = None
    try:
        wait_for(lambda: win.exists(), 10)
        helper(1, "--image-display-duration=inf", str(folder / "rw.png"))
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) >= 1, 15)
        helper(2, "--image-display-duration=inf", str(folder / "bw.png"))
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) >= 2, 15)
        has_focus(drv, b)
        wx, wy, ww, wh = window_rect(drv, b.proc.pid)
        ptr.move_to(wx + 2, wy + wh - 2)  # the pointer off the tiles: no OSC over them
        pics = [("red", "white"), ("blue", "white")]
        # the portrait picture reports its shape after the layout's first 16:9 guess: both tiles reshape
        wait_for(lambda: any(r[2] < r[3] for r in tile_rects(b)[2]), 8)
        drawn_at(b, 2, "two pictures, the second's shape known", pics)
        helper(3, str(folder / "lw.mkv"))
        ipc3 = Ipc(socks[2], timeout=10)
        drawn_at(b, 3, "a helper adds a clip", pics + [("lime", "white")])
        for k in range(2):
            lay = tile_layout(b)
            tap(b, "alt+l")
            wait_for(lambda: tile_layout(b) != lay, 1.5)  # the next layout's line
            drawn_at(b, 3, f"alt+l ({k + 1})", pics + [("lime", "white")])
        ipc3.cmd("quit")
        drawn_at(b, 2, "the clip's tile quits", pics)
    finally:
        if ipc3:
            ipc3.close()
        for p in procs:
            p.stop()
        for pid in own_window_pids(win):
            os.kill(pid, signal.SIGTERM)
        (folder / "tiles.out").write_text("\n".join(b.out) + "\n")
    vs = folder / "v.sock"
    v = Proc([str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={vs}", str(folder / "yb.mkv")], env)
    ipc = None
    try:
        wait_for(lambda: vs.exists(), 10)
        ipc = Ipc(vs, timeout=10)
        wait_for(lambda: (ipc.get("time-pos") or 0) > 0.5, 10)
        ipc.cmd("set_property", "pause", True)
        has_focus(drv, v)

        def video_shown():
            """The two halves of the paused 16:9 clip, letterboxed and centred in the window."""
            x, y, w, h = window_rect(drv, v.proc.pid)
            vw = min(w, h * 16 / 9)
            vh = vw * 9 / 16
            return halves_shown(drv, (x + (w - vw) / 2, y + (h - vh) / 2, vw, vh), "yellow", "blue")

        shown = wait_for(lambda: (g := video_shown()) and min(g) >= 0.95 and g, 3.0) or video_shown()
        check("redraw: the paused clip in the viewer", min(shown) >= 0.95, shown)
        for size in ("1600 900", "1200 1000"):
            resized(drv, v, *map(int, size.split()))
            # the old fixed 1.5 s is the timeout: a paused clip gets no new frame to hide leftovers
            got = wait_for(lambda: (g := video_shown()) and min(g) >= 0.95 and g, 1.5) or video_shown()
            check(f"redraw: the paused clip, its window resized to {size.replace(' ', 'x')}: drawn at the new "
                  "size", min(got) >= 0.95 and ipc.get("pause") is True, (got, window_rect(drv, v.proc.pid)))
    finally:
        if ipc:
            ipc.close()
        v.stop()
        (folder / "viewer.out").write_text("\n".join(v.out) + "\n")


def edl_part(rig, kb):
    """T-157 (D-211): an mpv EDL plays as one video. Two generated clips (one in a subfolder, named
    relative to the EDL) and an EDL of three ranges: it plays, `duration` is the sum of the ranges,
    `time-pos` keeps rising across a range boundary, loadfile over the socket plays it too; the grid
    makes its frame; alt+x refuses it with a line; `blik sheet` refuses it. An EDL naming a URL is
    refused before libmpv sees it: the viewer's line, no time-pos, a failed grid cell."""
    drv = rig.driver_env()
    folder = SCRATCH / "edl"
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "parts").mkdir(parents=True)
    for name, src in (("a.mp4", "testsrc2"), ("parts/b.mkv", "smptebars")):
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                        f"{src}=size=640x360:rate=25:duration=4", "-f", "lavfi", "-i",
                        "sine=frequency=440:duration=4:sample_rate=48000", "-map", "0:v", "-map", "1:a",
                        "-c:v", "libx264", "-g", "5", "-pix_fmt", "yuv420p", "-c:a", "aac",
                        str(folder / name)], check=True, stdin=subprocess.DEVNULL)
    session = folder / "session.edl"
    session.write_text("# mpv EDL v0\na.mp4,0.5,1.5\nparts/b.mkv,1,2\na.mp4,2,1\n")
    want = 4.5
    url = folder / "url.edl"
    url.write_text("# mpv EDL v0\nhttp://127.0.0.1:9/x.mp4,0,1\n")

    def opened(*args):
        sock = SCRATCH / "blik.sock"
        sock.unlink(missing_ok=True)
        b = Proc([str(BLIK), "--verbose", "--config", str(config("edl", "\n[video]\nat_end = \"stay\"\n")),
                  f"--input-ipc-server={sock}", *map(str, args)], rig.env_for("blik-video", fresh=True))
        return b, Ipc(sock)

    b, ipc = opened(session)
    try:
        started = wait_for(lambda: (ipc.get("time-pos") or 0) > 0.2, 15)
        dur = ipc.get("duration")
        check(f"the EDL plays as one video, duration {want} s (the sum of its ranges)",
              started and dur is not None and abs(dur - want) < 0.15, f"duration {dur}")
        crossed = wait_for(lambda: (ipc.get("time-pos") or 0) > 2.0, 10)
        check("time-pos keeps rising past the first range's end (1.5 s) into the subfolder's clip",
              crossed, ipc.get("time-pos"))
        ipc.cmd("set_property", "pause", True)
        if not has_focus(drv, b):
            raise RuntimeError("blik is not focused - alt+x not sent")
        kb.tap("alt+x")
        check("alt+x on an EDL refuses with a line, no chooser",
              wait_for(lambda: b.lines("blik: video tools refused: an EDL is a list of ranges"), 5)
              and not b.lines("blik: video tools chooser up"), b.lines("blik: video tools"))
        # H-88's key: q closes blik on a playing EDL
        if not has_focus(drv, b):
            raise RuntimeError("blik is not focused - q not sent")
        kb.tap("q")
        check("q closes blik on a playing EDL (H-88)", wait_for(lambda: b.proc.poll() is not None, 5))
    finally:
        b.stop()

    b, ipc = opened(folder / "a.mp4")
    try:
        wait_for(lambda: (ipc.get("time-pos") or 0) > 0.2, 15)
        ipc.cmd("loadfile", str(session), "replace")
        ok = wait_for(lambda: abs((ipc.get("duration") or 0) - want) < 0.15
                      and (ipc.get("time-pos") or 0) > 0.2, 15)
        check("loadfile over the socket plays the EDL", ok, ipc.get("duration"))
    finally:
        b.stop()

    b, ipc = opened(url)
    try:
        refused = wait_for(lambda: b.lines("blik: edl refused: the EDL names a URL"), 10)
        hold(1.0, "measured: 1 s after the refusal in which libmpv must not open the EDL")
        check("an EDL naming a URL is refused before libmpv opens it (no time-pos)",
              refused and ipc.get("time-pos") is None, (b.lines("blik: edl"), ipc.get("time-pos")))
        # H-88's key: q closes blik on a refused EDL too (no libmpv core was made)
        if not has_focus(drv, b):
            raise RuntimeError("blik is not focused - q not sent")
        kb.tap("q")
        check("q closes blik on a refused EDL (H-88)", wait_for(lambda: b.proc.poll() is not None, 5))
    finally:
        b.stop()

    b = Proc([str(BLIK), "--verbose", "--grid", "--config", str(config("edl")), str(folder)],
             rig.env_for("blik-video-grid", fresh=True))
    try:
        wait_for(lambda: len(b.lines("blik: video thumb ")) >= 3, 60)
        rows = b.lines("blik: video thumb ")
        failed = [x for x in rows if " failed: " in x]
        check("the grid: a frame of the EDL and its clip, the URL EDL's cell fails with the reason",
              len(rows) == 3 and len(failed) == 1 and "names a URL" in failed[0], rows)
    finally:
        b.stop()

    out = folder / "sheet"
    r = subprocess.run([str(BLIK), "sheet", "-o", str(out), str(session)], capture_output=True, text=True,
                       env=rig.env_for("blik-sheet", fresh=True), stdin=subprocess.DEVNULL, timeout=60)
    check("blik sheet refuses an EDL with a line (exit 2, nothing written)",
          r.returncode == 2 and "an EDL is a list of ranges" in r.stderr and not out.exists(),
          (r.returncode, r.stderr.strip()[-120:]))
    # as the media library organizer writes one (its buildEDL): counted whole paths, milliseconds, a file it removes
    theirs = folder / "mpv-edl-123456.edl"
    ranges = ((folder / "a.mp4", 0.5, 1.5), (folder / "parts/b.mkv", 1, 2), (folder / "a.mp4", 2, 1))
    theirs.write_text("# mpv EDL v0\n" + "".join(
        f"%{len(str(p).encode())}%{p},{a:.3f},{n:.3f}\n" for p, a, n in ranges))
    b, ipc = opened(theirs)
    try:
        ok = wait_for(lambda: abs((ipc.get("duration") or 0) - want) < 0.05 and (ipc.get("time-pos") or 0) > 0.2, 15)
        check("the organizer's list plays, to the millisecond", ok, ipc.get("duration"))
        listed = [x.get("filename") for x in ipc.get("playlist") or [] if x.get("current")]
        names = [ipc.get("path"), *listed, ipc.get("filename")]
        check("blik's copy of a list answers under the list's own name (path, playlist, filename)",
              names == [str(theirs), str(theirs), theirs.name], names)
    finally:
        b.stop()
    lists_in_disguise(rig, kb)


def lists_in_disguise(rig, kb):
    """D-448: a list with a video's name (HLS, a playlist, an EDL) names an address, and libmpv alone would
    ask it. A server here counts the requests: mpv by itself sends one for each file, blik's window, its
    grid and an EDL that names such a file send none."""
    import http.server
    import threading

    folder = SCRATCH / "lists"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    asked = []

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):  # noqa: N802 - the stdlib's name
            asked.append(self.path)
            self.send_error(404)

        def log_message(self, *args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    at = f"http://127.0.0.1:{server.server_address[1]}"
    lists = {
        "hls.mkv": f"#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\n{at}/hls.ts\n#EXT-X-ENDLIST\n",
        "playlist.mkv": f"#EXTM3U\n{at}/playlist.mp4\n",
        "inner.mkv": f"# mpv EDL v0\n{at}/inner.mp4,0,1\n",
    }
    for name, text in lists.items():
        (folder / name).write_text(text)
    try:
        for name in lists:
            subprocess.run(["mpv", "--no-config", "--vo=null", "--ao=null", "--ytdl=no", str(folder / name)],
                           stdin=subprocess.DEVNULL, capture_output=True, timeout=20)
        check("mpv alone asks the address in each of the three", len({p[:4] for p in asked}) == 3, asked)

        def played(name, *more):
            """The requests of one file opened in blik's window, until its libmpv says it is done."""
            asked.clear()
            log = folder / f"{name}.log"
            b = Proc([str(BLIK), "--verbose", "--config", str(config("edl", *more)), f"--log-file={log}",
                      str(folder / name)], rig.env_for("blik-video", fresh=True))
            try:
                done = wait_for(lambda: log.exists() and "finished playback" in log.read_text(errors="replace"), 15)
            finally:
                b.stop()
            return done, list(asked)

        for name in lists:
            done, sent = played(name)
            check(f"{name} in the window: libmpv gives up on it, no request", done and not sent, (done, sent))
        named = folder / "named.edl"
        named.write_text("# mpv EDL v0\ninner.mkv,0,1\n")
        asked.clear()
        b = Proc([str(BLIK), "--verbose", "--grid", "--config", str(config("edl")), str(folder)],
                 rig.env_for("blik-video-grid", fresh=True))
        try:
            wait_for(lambda: len(b.lines("blik: video thumb ")) >= 4, 60)
            rows = b.lines("blik: video thumb ")
            check("the grid: four cells fail, the EDL's with its reason, no request",
                  len(rows) == 4 and all(" failed: " in r for r in rows)
                  and any("no video blik knows: inner.mkv" in r for r in rows) and not asked, (rows, asked))
        finally:
            b.stop()
        # T-564: these three ways in had no look at the list
        good = folder / "good.mkv"
        shutil.copy(CLIPS / "h264-1080p60.mkv", good)
        screens = folder / "screens.txt"
        screens.write_text(f"{good}\n{named}\n")
        asked.clear()
        b = Proc([str(BLIK), "--verbose", "--config", str(config("edl")), "--clip-screens", str(screens)],
                 rig.env_for("blik-video", fresh=True))
        try:
            wait_for(lambda: b.lines("blik: tile 2 up"), 15)
            hold(1.0, "measured: 1 s in which a list on a clip screen must send no request")
            check("a clip screen refuses an EDL that names a list, no request",
                  b.lines("blik: tile 2 up") and not asked, asked)
        finally:
            b.stop()
        both = folder / "both"
        both.mkdir()
        for p in (named, folder / "inner.mkv", good):
            os.link(p, both / p.name)
        b = Proc([str(BLIK), "--verbose", "--config", str(config("edl")), str(both)],
                 rig.env_for("blik-video", fresh=True))
        try:
            wait_for(lambda: b.lines("blik: video load"), 15)
            if not has_focus(rig.driver_env(), b):
                raise RuntimeError("blik is not focused - w not sent")
            kb.tap("w")
            wait_for(lambda: collage_plays(b), 20)
            hold(1.0, "measured: 1 s in which a list in the collage must send no request")
            check("the collage plays the video beside it and refuses the EDL, no request",
                  collage_plays(b) and not asked, (collage_plays(b), asked))
        finally:
            b.stop()
    finally:
        server.shutdown()


def containers_part(rig, kb):
    """T-155 (D-208): RealMedia and the other older containers. The grid makes a frame of each and the
    viewer plays each past 1 s; on RealMedia the copying tools refuse with a line and the re-encoding
    ones make a file; a container with no turn flag turns into an MKV that has one; a .divx / .ogm copy
    keeps its container. VIDEO_EXTRA=DIR adds DIR's files in these containers to the grid and play
    checks, counted only, never named (the owner's own files)."""
    drv = rig.driver_env()
    folder = SCRATCH / "containers"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for ext, size, args in CONTAINERS:
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                        f"testsrc2=size={size}:rate=25:duration=3", "-f", "lavfi", "-i",
                        "sine=frequency=440:duration=3:sample_rate=48000", "-map", "0:v", "-map", "1:a",
                        *args, str(folder / f"clip-{ext}.{ext}")], check=True, stdin=subprocess.DEVNULL)
    clips = sorted(folder.iterdir())
    extra = []
    if os.environ.get("VIDEO_EXTRA"):
        exts = {f".{ext}" for ext, _, _ in CONTAINERS if ext != "avi"}
        extra_dir = SCRATCH / "containers-extra"
        shutil.rmtree(extra_dir, ignore_errors=True)
        extra_dir.mkdir()
        for p in sorted(Path(os.environ["VIDEO_EXTRA"]).iterdir()):
            if p.is_file() and p.suffix.lower() in exts:
                dest = extra_dir / f"extra-{len(extra)}{p.suffix.lower()}"
                try:
                    os.link(p, dest)  # the scan skips symlinks; a hard link costs no space
                except OSError:
                    shutil.copy(p, dest)
                extra.append(dest)

    def grid(where, n, label, named):
        b = Proc([str(BLIK), "--verbose", "--grid", "--config", str(config("containers")), str(where)],
                 rig.env_for("blik-video-grid", fresh=True))
        try:
            got = wait_for(lambda: len(b.lines("blik: video thumb ")) >= n, 60)
            rows = b.lines("blik: video thumb ")
            failed = [x for x in rows if " failed: " in x]
            levels = [float(m.group(1)) for x in rows if (m := re.search(r" level (\d+)", x))]
            detail = (failed[:2] or rows[-2:]) if named else \
                f"{len(rows)} frames of {n}, {len(failed)} failed, lowest level {min(levels, default=0)}"
            check(f"the grid makes a frame of each {label} (not black, none failed)",
                  got and not failed and len(levels) == n and min(levels) >= 8, detail)
        finally:
            b.stop()

    # T-275: one viewer for every play and tool check (it was a blik per clip and per tool run, 15 launches):
    # each clip loaded over the socket with `loadfile ... replace` (the tools write new files into the folder,
    # so no list index is relied on)
    sock = SCRATCH / "blik.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("containers", "\n[video]\nat_end = \"stay\"\n")),
              f"--input-ipc-server={sock}", str(clips[0])], rig.env_for("blik-video", fresh=True))
    ipc = Ipc(sock)

    def load(path, past):
        """`path` loaded; True once its own time-pos is seen under `past` and then past it (a reading of the
        clip before, which played on, cannot pass). pause and the A-B loop are mpv's global properties: a
        tool run left them set, so they are cleared first."""
        ipc.cmd("set_property", "pause", False)
        ipc.cmd("set_property", "ab-loop-a", "no")
        ipc.cmd("set_property", "ab-loop-b", "no")
        ipc.cmd("loadfile", str(path), "replace")
        low = [False]

        def moving():
            if not str(ipc.get("path") or "").endswith(path.name):
                return False
            t = ipc.get("time-pos")
            if t is None:
                return False
            low[0] = low[0] or t < past
            return low[0] and t > past
        return wait_for(moving, 15)

    def tools_on(ext, keys):
        """alt+x then each key on clip.<ext> with A-B at 0.5-2.5 s: per key, the file made or the line."""
        got = {}
        load(folder / f"clip-{ext}.{ext}", 0.2)
        ipc.cmd("set_property", "pause", True)
        ipc.cmd("set_property", "ab-loop-a", 0.5)
        ipc.cmd("set_property", "ab-loop-b", 2.5)
        wait_for(lambda: ipc.get("pause") is True and ipc.get("ab-loop-a") == 0.5
                 and ipc.get("ab-loop-b") == 2.5, 0.9)
        for key in keys:
            n = len(b.lines("blik: video tool "))
            for k in ("alt+x", key):
                if not has_focus(drv, b):
                    raise RuntimeError(f"blik is not focused - {k} not sent")
                n0 = len(b.out)
                kb.tap(k)
                key_taken(b, n0, 1.2)
            wait_for(lambda n=n: any(" made " in x or " failed: " in x or " refused: " in x
                                     for x in b.lines("blik: video tool ")[n:]), 60)
            done = [x for x in b.lines("blik: video tool ")[n:]
                    if " made " in x or " failed: " in x or " refused: " in x]
            line = done[-1] if done else "no answer"
            got[key] = (Path(line.split(" made ", 1)[1]) if " made " in line else None, line)
        return got

    grid(folder, len(clips), f"of the {len(clips)} clips", True)
    if extra:
        grid(SCRATCH / "containers-extra", len(extra), f"of the {len(extra)} VIDEO_EXTRA files", False)
    try:
        silent = [p.name for p in clips if not load(p, 1.0)]
        check(f"the viewer plays each of the {len(clips)} clips past 1 s", not silent, silent)
        if extra:
            silent = [p for p in extra if not load(p, 1.0)]
            check(f"the viewer plays each of the {len(extra)} VIDEO_EXTRA files past 1 s", not silent,
                  f"{len(silent)} did not")
        tool_checks(tools_on)
    finally:
        ipc.close()
        b.stop()


def tool_checks(tools_on):
    """containers_part's tool checks (T-155), on its one viewer."""
    got = tools_on("rmvb", ("c", "r", "shift+r", "m", "a", "shift+c", "w", "g", "s"))
    refused = {k: line for k, (_, line) in got.items() if k in ("c", "r", "shift+r", "m", "a")}
    check("rmvb: c / r / R / m / a refuse with RealMedia's line (a copy of it does not play)",
          all("refused: RealMedia cannot be copied" in line for line in refused.values()), refused)
    out, line = got["shift+c"]
    check("rmvb: C re-encodes A-B into an H.264 MP4",
          out is not None and out.suffix == ".mp4"
          and probe(out, "-select_streams", "v:0", "-show_entries", "stream=codec_name") == "h264", line)
    for key, suffix in (("w", ".webp"), ("g", ".gif"), ("s", ".jpg")):
        out, line = got[key]
        check(f"rmvb: {key} makes its {suffix}", out is not None and out.suffix == suffix and out.exists()
              and probe(out, "-show_entries", "stream=width").isdigit(), line)
    for ext in ("avi", "asf", "vob"):
        out, line = tools_on(ext, ("r",))["r"]
        rot = out and probe(out, "-select_streams", "v:0", "-show_entries", "stream_side_data=rotation")
        check(f"{ext}: r writes the turned copy as an MKV with the flag (ffprobe -90)",
              out is not None and out.name == f"clip-{ext}-rot-right.mkv" and rot == "-90", (line, rot))
    for ext in ("divx", "ogm"):
        got = tools_on(ext, ("a", "c"))
        out, line = got["a"]
        check(f"{ext}: a keeps the container and drops the audio",
              out is not None and out.suffix == f".{ext}"
              and probe(out, "-show_entries", "stream=codec_type").split() == ["video"], line)
        out, line = got["c"]
        check(f"{ext}: c copies A-B into a .{ext} ffprobe reads",
              out is not None and out.suffix == f".{ext}"
              and float(probe(out, "-show_entries", "format=duration") or 0) > 1.0, line)


# D-263 (T-212): each part's own files. With SINCE=<tag> (installed-test passes the last tag) a part
# runs only when one of its files changed since that tag; a part missing here always runs. PARTS=
# names parts outright (SINCE is then ignored); DRY=1 prints the pick and runs nothing. A change to
# this script alone picks no part: a part's new checks run while it is built (D-258).
_VIDEO = "crates/blik/src/video.rs"
_MAIN = "crates/blik/src/main.rs"
_TILES = ["crates/blik/src/video_tiles.rs", "crates/blik/src/video_tiles/clip_transport.rs",
          "crates/blik/src/video_tiles/clip_view.rs", "crates/blik/src/video_tiles/bar.rs",
          "crates/blik/src/video_tiles/buttons.rs", "crates/blik/src/video_tiles/ctl.rs",
          "crates/blik/src/video_tiles/more.rs", "crates/blik/src/tile_into.rs", _VIDEO]
_TOOLS = ["crates/blik-core/src/videotools.rs", _MAIN]
# T-266: the clip tiles' frame ring
_RING = "crates/blik/src/video/ring.rs"
def signal_part(rig):
    """T-204: SIGTERM, SIGINT and SIGHUP end blik as q does. A 2-tile blik, each core's own log beside the window's
    (`--log-file`, D-255): after the signal each core took its clients down ("Destroying client handle", what a
    script's `shutdown` event is part of) and blik exits 0 (0.6.81 died by the signal and no core got there; a
    SIGKILL still leaves none, 2026-12-22)."""
    folder = SCRATCH / "signal"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    a, b = folder / "a.mkv", folder / "b.mkv"
    sound_clip(a, "1280x720")
    sound_clip(b, "960x720")
    cfg = str(config("signal", '\n[video]\nat_end = "stay"\n'))
    for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        log = folder / f"{sig.name}.log"
        p = Proc([str(BLIK), "--verbose", "--config", cfg, f"--log-file={log}", "--tiles", str(a), str(b)],
                 rig.env_for(f"blik-video-signal-{sig.name}", fresh=True))
        try:
            drew = wait_for(lambda p=p: len(tiles_drawn(p)) == 2, 15)
            p.proc.send_signal(sig)
            try:
                code = p.proc.wait(15)
            except subprocess.TimeoutExpired:
                code = None
            ended = [f.name for f in sorted(folder.glob(f"{log.name}-tile*"))
                     if "Destroying client handle" in f.read_text(errors="replace")]
            check(f"signal {sig.name}: a 2-tile blik quits as q does, both cores shut down in order, exit 0",
                  drew and code == 0 and len(ended) == 2, (code, ended, p.lines("blik: SIG")))
        finally:
            p.stop()


def stuckcore_part(rig):
    """T-323, D-328: a core stuck inside libmpv no longer holds blik's quit. A 2-tile blik whose cores take
    `ao=pipewire,null` (a profile in the tiles' mpv config) with scripts/stuck-pw.c preloaded: its
    `pw_context_connect` never returns, as pipewire's cleanup held T-318's misses, so neither core runs its loop
    again. After both tiles' libmpv logs reach `Trying audio driver 'pipewire'`, SIGTERM (q's way, T-204): blik
    exits 0 within the 2 s bound and 3 s of room, with `blik: video core tile N stuck in libmpv, left behind
    after 2000 ms` for each tile. The same blik without the library or the profile quits at once and leaves no
    core behind (the bound costs a healthy close nothing). 0.6.110 waited on such a core until a SIGKILL."""
    folder = SCRATCH / "stuckcore"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    cc = shutil.which("cc")
    if not check("stuckcore: a C compiler for scripts/stuck-pw.c (cc)", cc, cc):
        return
    lib = folder / "stuck-pw.so"
    r = subprocess.run([cc, "-shared", "-fPIC", "-O2", "-o", str(lib), str(ROOT / "scripts" / "stuck-pw.c")],
                       stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False)
    if not check("stuckcore: stuck-pw.so built", r.returncode == 0, r.stderr.strip()[-300:]):
        return
    a, b = folder / "a.mkv", folder / "b.mkv"
    sound_clip(a, "1280x720")
    sound_clip(b, "960x720")
    mpv = folder / "mpv"
    mpv.mkdir()
    (mpv / "mpv.conf").write_text("[t323]\nao=pipewire,null\n")
    cfg = str(config("stuckcore", '\n[video]\nat_end = "stay"\n'))
    for held in (True, False):
        name = "held" if held else "free"
        log = folder / f"{name}.log"
        argv = [str(BLIK), "--verbose", "--config", cfg, f"--mpv-config={mpv}", f"--log-file={log}"]
        argv += ["--mpv-profile=t323"] if held else []
        argv += ["--tiles", str(a), str(b)]
        env = rig.env_for(f"blik-video-stuckcore-{name}", fresh=True)
        if held:
            env = env | {"LD_PRELOAD": str(lib)}
        p = Proc(argv, env)
        try:
            def logs_say(text):
                return sum(text in f.read_text(errors="replace") for f in folder.glob(f"{log.name}-tile*"))

            if held:
                ready = wait_for(lambda: logs_say("Trying audio driver 'pipewire'") >= 2, 15)
            else:
                ready = wait_for(lambda: len({x for x in p.out if re.match(r"blik: tile \d+ first video frame$", x)})
                                 >= 2, 15)
            if not check(f"stuckcore {name}: both tiles' cores started" + (" and reached pipewire's connect" if held
                         else " and drew"), ready, p.out[-3:]):
                continue
            pidfd = os.pidfd_open(p.proc.pid)
            try:
                t0 = time.monotonic()
                p.proc.send_signal(signal.SIGTERM)
                ended = bool(select.select([pidfd], [], [], 15)[0])
                secs = time.monotonic() - t0
            finally:
                os.close(pidfd)
            code = p.proc.wait(5) if ended else None
            left = [x for x in p.out if x.startswith("blik: video core ") and "stuck in libmpv" in x]
            if held:
                check("stuckcore: SIGTERM with both tiles' cores held inside libmpv: blik exits 0 within 2 s + 3 s "
                      "and names each core it left (D-328)",
                      code == 0 and secs <= 5.0 and sorted(left) == [
                          "blik: video core tile 1 stuck in libmpv, left behind after 2000 ms",
                          "blik: video core tile 2 stuck in libmpv, left behind after 2000 ms"],
                      (code, round(secs, 2), left))
            else:
                check("stuckcore: the same blik without the hold exits 0 within 1.5 s and leaves no core behind",
                      code == 0 and secs <= 1.5 and not left, (code, round(secs, 2), left))
        finally:
            p.stop()


def quitlist_part(rig, kb):
    """T-415 (bug.md, the owner 2026-12-04: "play bunch of videos in folder hit q, blik stuck at 'starting video'
    for few seconds before quitting"): blik on a folder of four videos, no socket, `>` twice, then `q`, which is
    mpv's quit on a video (D-180). blik exits 0 within QUIT_BOUND of the key, and it never draws its "starting the
    video" text after the key (its `--verbose` line `blik: video text starting` names each frame that draws it)."""
    drv = rig.driver_env()
    folder = SCRATCH / "quitlist"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for n in "abcd":
        sound_clip(folder / f"{n}-clip.mkv", "1280x720", secs=20)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("quitlist")), str(folder / "a-clip.mkv")],
             rig.env_for("blik-video-quitlist", fresh=True))
    try:
        def playing(name):
            return wait_for(lambda: [x for x in b.lines("blik: video load ") if name in x], 10) and \
                wait_for(lambda: len(b.lines("blik: vframe ")) >= 10, 4)

        ok = playing("a-clip")
        for name in ("b-clip", "c-clip"):
            if not wait_for(lambda: has_focus(drv, b), 8):
                raise RuntimeError("quitlist: blik is not focused - > not sent")
            frames = len(b.lines("blik: vframe "))
            kb.tap("shift+period")
            ok = ok and wait_for(lambda: [x for x in b.lines("blik: video load ") if name in x], 10) and \
                wait_for(lambda: len(b.lines("blik: vframe ")) >= frames + 10, 4)
        if not check("quitlist: blik played a-clip, then b-clip and c-clip after > twice", ok, b.out[-3:]):
            return
        if not has_focus(drv, b):
            raise RuntimeError("quitlist: blik lost the focus - q not sent")
        mark = len(b.out)
        pidfd = os.pidfd_open(b.proc.pid)
        try:
            t0 = time.monotonic()
            kb.tap("q")
            ended = bool(select.select([pidfd], [], [], 15)[0])
            secs = time.monotonic() - t0
        finally:
            os.close(pidfd)
        code = b.proc.wait(5) if ended else None
        after = b.out[mark:]
        text = [x for x in after if x.startswith("blik: video text starting")]
        check(f"quitlist: q on the third video quits, exit 0 within {QUIT_BOUND} s, and draws no \"starting the "
              "video\" after the key", code == 0 and secs <= QUIT_BOUND and not text,
              (code, round(secs, 2), len(text), [x for x in after if "stuck" in x or "close" in x][-4:]))
    finally:
        b.stop()
    # the owner's case (events.log 2026-12-04: four quits of 2002 .. 2007 ms, each a second or two after a
    # `video_end`): the list's last video plays to its end and blik quits by itself (D-244)
    last = SCRATCH / "quitlist-end"
    shutil.rmtree(last, ignore_errors=True)
    last.mkdir(parents=True)
    sound_clip(last / "a-clip.mkv", "1280x720", secs=20)
    sound_clip(last / "z-clip.mkv", "1280x720", secs=3)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("quitlist")), str(last / "z-clip.mkv")],
             rig.env_for("blik-video-quitlist-end", fresh=True))
    try:
        pidfd = os.pidfd_open(b.proc.pid)
        try:
            said = wait_for(lambda: b.lines("blik: video end, last file, quit"), 15)
            t0 = time.monotonic()
            mark = len(b.out)
            ended = bool(select.select([pidfd], [], [], 15)[0])
            secs = time.monotonic() - t0
        finally:
            os.close(pidfd)
        code = b.proc.wait(5) if ended else None
        after = b.out[mark:]
        text = [x for x in after if x.startswith("blik: video text starting")]
        check(f"quitlist: the last video's end quits by itself, exit 0 within {QUIT_BOUND} s of its line, no "
              "\"starting the video\" after it", bool(said) and code == 0 and secs <= QUIT_BOUND and not text,
              (bool(said), code, round(secs, 2), len(text),
               [x for x in after if "stuck" in x or "close" in x][-4:]))
    finally:
        b.stop()
    # q on a video held at its last frame (at_end = "stay"): mpv's quit on a core at its end
    sock = last / "s.sock"
    b = Proc([str(BLIK), "--verbose", "--config", str(config("quitlist-stay", '\n[video]\nat_end = "stay"\n')),
              f"--input-ipc-server={sock}", str(last / "z-clip.mkv")],
             rig.env_for("blik-video-quitlist-stay", fresh=True))
    try:
        ipc = Ipc(sock)
        try:
            at_end = wait_for(lambda: ipc.get("eof-reached") is True, 15)
        finally:
            ipc.close()
        frames_after(b, len(b.out), 3, 2.0)
        if not has_focus(drv, b):
            raise RuntimeError("quitlist: blik is not focused - q not sent")
        mark = len(b.out)
        pidfd = os.pidfd_open(b.proc.pid)
        try:
            t0 = time.monotonic()
            kb.tap("q")
            ended = bool(select.select([pidfd], [], [], 15)[0])
            secs = time.monotonic() - t0
        finally:
            os.close(pidfd)
        code = b.proc.wait(5) if ended else None
        after = b.out[mark:]
        text = [x for x in after if x.startswith("blik: video text starting")]
        check(f"quitlist: q on a video held at its end quits, exit 0 within {QUIT_BOUND} s, no \"starting the "
              "video\" after the key", at_end and code == 0 and secs <= QUIT_BOUND and not text,
              (at_end, code, round(secs, 2), len(text), [x for x in after if "stuck" in x or "close" in x][-4:]))
    finally:
        b.stop()
    # the owner's riffle (events.log 2026-12-04: a dozen h264 videos up to 2160p and more loaded in ten seconds,
    # then the slow quit): twelve 2160p videos, each `>` sent the moment the previous one's load line is out,
    # then q the moment the twelfth's is, while its core still starts; h179-quit.sh's command line exactly (no
    # --config: the scratch home's defaults), so this case is that owner script's headless replay
    riffle = SCRATCH / "quitlist-riffle"
    shutil.rmtree(riffle, ignore_errors=True)
    riffle.mkdir(parents=True)
    big = CLIPS / "h264-2160p30.mkv"
    names = [f"{k:02d}-clip.mkv" for k in range(1, 13)]
    for name in names:
        os.link(big, riffle / name)
    env = rig.env_for("blik-video-quitlist-riffle", fresh=True)
    # a home with a config file, as the owner's is: with none, blik asks the chrome mode first (main.rs
    # `ask_chrome`), and that question holds the keys
    own = Path(env["XDG_CONFIG_HOME"]) / "blik" / "config.toml"
    own.parent.mkdir(parents=True, exist_ok=True)
    own.write_text("")
    b = Proc([str(BLIK), "--verbose", str(riffle / names[0])], env)
    try:
        loaded = wait_for(lambda: [x for x in b.lines("blik: video load ") if names[0] in x], 10)
        for name in names[1:]:
            if not wait_for(lambda: has_focus(drv, b), 8):
                raise RuntimeError("quitlist: blik is not focused - > not sent")
            kb.tap("shift+period")
            loaded = loaded and wait_for(lambda: [x for x in b.lines("blik: video load ") if name in x], 10)
        if not has_focus(drv, b):
            raise RuntimeError("quitlist: blik lost the focus - q not sent")
        mark = len(b.out)
        pidfd = os.pidfd_open(b.proc.pid)
        try:
            t0 = time.monotonic()
            kb.tap("q")
            ended = bool(select.select([pidfd], [], [], 15)[0])
            secs = time.monotonic() - t0
        finally:
            os.close(pidfd)
        code = b.proc.wait(5) if ended else None
        after = b.out[mark:]
        text = [x for x in after if x.startswith("blik: video text starting")]
        # blik's whole output beside the riffle's folder, for a failure's reading
        (SCRATCH / "quitlist-riffle.out").write_text("\n".join(b.out) + "\n")
        check(f"quitlist: twelve 2160p videos riffled by their load lines, then q while the last one starts: "
              f"exit 0 within {QUIT_BOUND} s, no \"starting the video\" after the key",
              bool(loaded) and code == 0 and secs <= QUIT_BOUND and not text,
              (bool(loaded), len(b.lines("blik: video load ")), code, round(secs, 2), len(text),
               [x for x in after if "stuck" in x or "close" in x or "quit" in x][-4:],
               [] if loaded and code == 0 else
               [x for x in b.out if not x.startswith(("blik: vframe", "blik: frame", "blik: vpass", "blik: why"))][-14:]))
    finally:
        b.stop()


# T-415: a quit on a video ends within this many seconds of its key (a healthy close took about 55 ms, T-267)
QUIT_BOUND = 1.0

# T-419: the media library organizer's buttons as its handoff of 2026-12-09 lists them (D-388: its own ids
# relabelled), in its order: nine tile buttons, then three bar buttons; `keep` on the first two
BURST = (("org-n", "tile", "U+E4D0", "keep"), ("org-info", "tile", "U+E0A8", "keep"),
         ("org-marker", "tile-video", "U+E316", ""), ("org-rate-up", "tile", "U+E46A", ""),
         ("org-rate-down", "tile", "U+E70A", ""), ("org-later", "tile-video", "U+E0EA", ""),
         ("org-ocount", "tile", "U+E3D6", ""), ("org-page", "tile", "U+E5DE", ""),
         ("org-actors", "tile", "U+E2C8", ""), ("org-random", "bar", "U+E756", ""),
         ("org-refresh", "bar", "U+E036", ""), ("org-save", "bar", "U+E248", ""))


def tileburst_part(rig):
    """T-419 (the media library organizer's log of 2026-12-07: its first button taken, every later one refused as
    "invalid parameter"): a tiles window with its bar off, so nothing has drawn an icon yet, gets the twelve
    `button_add` lines in one write, as the controller sends them at a tile's start: once empty, once with a tile
    playing (its frames laid out before the socket's lines). Each is taken; then one with a code point outside
    Phosphor's range is refused with its reason after "invalid parameter: " (D-390). The burst did not fail on
    0.6.133 either (2026-12-14): the controller's refusals are not reproduced, their cause is T-431's."""
    folder = SCRATCH / "tileburst"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clip = folder / "v1.mkv"
    sound_clip(clip, "1280x720", secs=20)
    cfg = str(config("tileburst", '\n[video]\ntiles_bar = "off"\n'))
    cmds = [["blik", "button_add", i, place, icon, f"Button {k} (k{k})", f"org {i}"] + ([keep] if keep else [])
            for k, (i, place, icon, keep) in enumerate(BURST, 1)]
    for case, files in (("empty", []), ("a tile playing", [str(clip)])):
        win = folder / f"w-{len(files)}.sock"
        w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"] + files,
                 rig.env_for(f"blik-video-tileburst-{len(files)}", fresh=True))
        try:
            ipc = Ipc(win, timeout=10)
            try:
                if files:
                    wait_for(lambda: tile_lines(w, r"blik: tile \d+ up"), 15)
                    frames_after(w, len(w.out), 5, 3.0)
                replies = ipc.burst(cmds)
                taken = [r.get("error") for r in replies]
                check(f"tileburst, {case}: twelve button_add lines in one write are all taken (the controller's burst)",
                      taken == ["success"] * len(BURST), (taken, [x for x in w.out if "button" in x][-4:]))
                bad = ipc.cmd("blik", "button_add", "x", "bar", "U+0041", "X", "x").get("error", "")
                check(f'tileburst, {case}: a refusal carries its reason after "invalid parameter: "',
                      bad.startswith("invalid parameter: button_add: ")
                      and len(bad) > len("invalid parameter: button_add: "), bad)
            finally:
                ipc.close()
        finally:
            w.stop()


def info_reference(clip, env, folder):
    """The lines blik's `i` shows on `clip` (T-211, D-274) but time, bitrate and hwdec, made from `mpv --no-config`'s
    own OSD strings of the same properties (`expand-text`)."""
    sock = folder / "ref.sock"
    m = Proc(["mpv", "--no-config", "--vo=null", "--ao=null", "--pause", f"--input-ipc-server={sock}", str(clip)], env)
    try:
        ipc = Ipc(sock)
        wait_for(lambda: ipc.get("video-params/w"), 15)

        def osd(prop):
            v = ipc.cmd("expand-text", "${" + prop + "}").get("data")
            return None if v in (None, "", "(unavailable)") else v

        out = []
        w, h = osd("video-params/w"), osd("video-params/h")
        if w and h:
            out.append(f"{w} x {h} px")
        # T-229: of a demuxer's name list (an MP4's `mov,mp4,m4a,3gp,3g2,mj2`) the entry of the extension
        names = (osd("file-format") or "").split(",")
        ext = clip.suffix[1:].lower()
        fmt = ext if ext in names else (names[0] or None)
        parts = [p.upper() for p in (fmt, osd("video-format")) if p]
        if parts:
            out.append(", ".join(parts))
        if osd("container-fps"):
            out.append(f"{osd('container-fps')} fps")
        if osd("audio-codec-name"):
            ch = osd("audio-params/hr-channels")
            out.append(f"audio {osd('audio-codec-name')}" + (f" {ch}" if ch else ""))
        gamma, prim = osd("video-params/gamma"), osd("video-params/primaries")
        if gamma or prim:
            hdr = gamma in ("pq", "hlg")
            rest = [x for x in ((gamma, prim) if hdr else (prim, gamma)) if x]
            # the rig's screen has no HDR, so blik says that it tone-maps (T-526)
            out.append(("HDR " if hdr else "SDR ") + " ".join(rest) + (" -> SDR" if hdr else ""))
        ipc.close()
        return out
    finally:
        m.stop()


def info_part(rig, kb):
    """T-211 (D-274): i on a playing video shows blik's own info overlay; its lines equal what `mpv --no-config`
    shows for the same properties (dims, container + codec, fps, audio, SDR / HDR), its hwdec line is the core's
    `hwdec-current`; i again hides it; the window's frames keep their pace while it shows; shift+i turns mpv's stats
    page on (the paused picture's top left changes) and off. The same under `--keys=mpv`, where i is blik's info on
    a picture too. An SDR clip with sound and batch 1's HLG clip."""
    drv = rig.driver_env()
    folder = SCRATCH / "info"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    sdr = folder / "sdr.mkv"
    sound_clip(sdr, "1280x720", rate=60)  # 60 fps as the HLG clip: a frame every 16.7 ms, the bar 33
    mp4 = folder / "sdr.mp4"  # T-229: an MP4's container reads MP4, not mpv's demuxer list
    sound_clip(mp4, "1280x720", secs=20, rate=60)
    hlg = bench_sets.SETS / "public-videos-1" / "v4k-crewe-train-hevc10.mkv"
    if hlg.is_file():
        hlg = bench_sets.stage("public-videos-1", STAGE, [hlg.name]) / hlg.name
    clips = [sdr, mp4] + ([hlg] if hlg.is_file() else [])
    if not hlg.is_file():
        print(f"NOTE  info on an HLG clip skipped, its checks not run: no {hlg} (T-244)", flush=True)
    cfg = str(config("info", '\n[video]\nat_end = "stay"\n'))
    for ci, clip in enumerate(clips):
        want = info_reference(clip, rig.env_for("mpv-info-ref", fresh=True), folder)
        if clip == mp4:
            check("info sdr.mp4: the reference's container line reads MP4 (T-229)",
                  any(w.startswith("MP4, ") for w in want), want)
        for keys in ("blik", "mpv") if clip != mp4 else ("blik",):
            sock = folder / f"i{ci}{keys[0]}.sock"  # short: a socket path has 107 bytes
            argv = [str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={sock}"]
            argv += ["--keys=mpv"] if keys == "mpv" else []
            b = Proc(argv + [str(clip)], rig.env_for(f"blik-video-info-{clip.stem}-{keys}", fresh=True))
            ipc = None
            name = f"info {clip.stem} keys={keys}"
            try:
                ipc = Ipc(sock)
                wait_for(lambda: (ipc.get("time-pos") or -1) > 1.0, 20)

                def tap(k):
                    if not has_focus(drv, b):
                        raise RuntimeError(f"{name}: blik is not focused - {k} not sent")
                    kb.tap(k)

                mark = len(b.out)
                start = int(time.time() * 1000)
                tap("i")
                hw = [None]

                def got():
                    lines = [x for x in b.out[mark:] if x.startswith("blik: video info: ")]
                    return lines[-1][len("blik: video info: "):].split(" | ") if lines else []

                def matches():
                    # the core's hwdec read with each overlay line: it is None until the decoder runs
                    hw[0] = ipc.get("hwdec-current")
                    return hw[0] is not None and all(w in got() for w in want + [f"hwdec {hw[0]}"])

                # the lines are rebuilt once a second: a value libmpv reports late is in a later line
                wait_for(matches, 5)
                lines = got()
                missing = [w for w in want + [f"hwdec {hw[0]}"] if w not in lines]
                got = lines
                check(f"{name}: i shows blik's overlay; its lines equal mpv --no-config's and the core's hwdec",
                      bool(lines) and "blik: info on" in b.out[mark:] and not missing and len(want) >= 4,
                      (missing, got))
                hold(2.0, "measured: 2 s of window frames while the overlay shows")
                gaps = sorted(frame_gaps(b, start + 300))
                p95 = gaps[int(len(gaps) * 0.95) - 1] if gaps else None
                check(f"{name}: the window's frames keep their pace while it shows (95 % of gaps under 33 ms)",
                      p95 is not None and p95 < 33 and len(gaps) > 30,
                      (len(gaps), p95, gaps[-3:]))
                mark = len(b.out)
                tap("i")
                hidden = wait_for(lambda: "blik: info off" in b.out[mark:], 3)
                ipc.cmd("set_property", "pause", True)
                wait_for(lambda: ipc.get("pause") is True, 2.4)
                x, y, ww, wh = window_rect(drv, b.proc.pid)
                region = (x + 10, y + 10, min(600, ww - 20), min(400, wh - 20))
                before = settled(drv, region, 2.4)  # the paused picture, two grabs alike
                tap("shift+i")
                stats = differ(before, pixels_until(drv, region, lambda g: differ(before, g) > 3, 3.6))
                tap("shift+i")
                gone = differ(before, pixels_until(drv, region, lambda g: differ(before, g) < 1.5, 3.6))
                check(f"{name}: i hides it; shift+i turns mpv's stats page on and off",
                      hidden and stats > 3 and gone < 1.5 and "blik: info on" not in b.out[mark:],
                      (hidden, round(stats, 2), round(gone, 2)))
                # T-409 (D-387): a screenshot (s on blik's keys, the socket's command on mpv's) writes its
                # file; on the HLG clip the plate says it is not tone-mapped, on an SDR clip nothing. Each
                # screenshot's verbose line comes after the plate's alert, so it is the event waited on.
                shots = folder / f"shots{ci}{keys[0]}"
                shots.mkdir()
                ipc.cmd("set_property", "screenshot-dir", str(shots))
                mark = len(b.out)
                if keys == "blik":
                    tap("s")
                else:
                    ipc.cmd("screenshot", "video")
                said = wait_for(lambda: [x for x in b.out[mark:] if x.startswith("blik: video screenshot, ")], 15)
                files = sorted(x.name for x in shots.iterdir())
                hdr = clip == hlg
                plate = "blik: alert screenshot: HDR is not tone-mapped (mpv's software path)" in b.out[mark:]
                check(f"{name}: a screenshot ({'s' if keys == 'blik' else 'the socket'}) writes its file and the plate "
                      f"says {'HDR is not tone-mapped' if hdr else 'nothing of it'} (T-409)",
                      len(files) == 1 and plate == hdr and len(said) == 1
                      and said[0].endswith(", not tone-mapped") == hdr,
                      (files, plate, said))
            finally:
                if ipc:
                    ipc.close()
                b.stop()
    # --keys=mpv: i is blik's info on a picture too (it was shift+i before 0.6.82)
    pic = sorted(PICS.glob("*.jpg"))[0]
    b = Proc([str(BLIK), "--verbose", "--config", cfg, "--keys=mpv", str(pic)],
             rig.env_for("blik-video-info-picture", fresh=True))
    try:
        wait_for(lambda: has_focus(drv, b), 15)
        frames_after(b, 0, 2, 5)  # the picture's first frame on screen
        mark = len(b.out)
        if not has_focus(drv, b):
            raise RuntimeError("info picture: blik is not focused - i not sent")
        kb.tap("i")
        # T-506: on a picture i is the full view by default
        on = wait_for(lambda: "blik: info full" in b.out[mark:], 3)
        check("info picture keys=mpv: i shows blik's info (full) on a picture", on, b.out[-5:])
    finally:
        b.stop()


def tileorder_part(rig, kb):
    """T-225 (D-275): the tiles' order. Three tiles from helpers (each its own socket) in `best`: alt+b gives the
    focused third tile the big place (place 1) and the focus stays on it; alt+shift+right swaps it with its
    neighbour, the focus moving with it; in `centre` alt+b gives the middle (place 2); `["blik", "tile_big"]` on a
    tile's own socket moves that tile, not the focused one, and the tile's socket stays its own (`focused`)."""
    drv = rig.driver_env()
    folder = SCRATCH / "tileorder"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = []
    for i in range(3):
        n = folder / f"o{i + 1}.mkv"
        os.link(CLIPS / "h264-1080p60.mkv", n)
        clips.append(n)
    env = rig.env_for("blik-video-tileorder", fresh=True)
    cfg = str(config("tileorder"))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in range(1, 4)]
    w = Proc([str(BLIK), "--verbose", "--tiles=best", "--config", cfg, f"--input-ipc-server={win}"], env)
    helpers, ipcs = [], []

    def tap(k):
        if not has_focus(drv, w):
            raise RuntimeError(f"tileorder: blik is not focused - {k} not sent")
        kb.tap(k)

    def moved(mark):
        """The `blik: tile N to place P` lines since `mark`: [(N, P)]."""
        return [(int(m.group(1)), int(m.group(2))) for m in
                (re.match(r"blik: tile (\d+) to place (\d+)", x) for x in w.out[mark:]) if m]

    order = [1, 2, 3]  # the tile numbers by place; the verbose focus is a tile's number, not its place

    def follow(mark):
        for x in w.out[mark:]:
            m = re.match(r"blik: tile (\d+) to place (\d+) \(tile (\d+) to place (\d+)\)", x)
            if m:
                order[int(m.group(2)) - 1], order[int(m.group(4)) - 1] = int(m.group(1)), int(m.group(3))

    def focus_on(n):
        for _ in range(4):
            was = tile_rects(w)[0]
            if was == n:
                return
            tap("Tab")
            wait_for(lambda: tile_rects(w)[0] != was, 1.5)

    try:
        wipc = Ipc(win, timeout=10)
        ipcs.append(wipc)
        for k, c in enumerate(clips, 1):
            helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg,
                                 f"--input-ipc-server={socks[k - 1]}", str(c)], env))
            wait_for(lambda: len(tile_rects(w)[2]) == k, 20)
        wait_for(lambda: has_focus(drv, w), 10)
        focus_on(3)
        mark = len(w.out)
        tap("alt+b")
        wait_for(lambda: moved(mark), 3)
        m = moved(mark)
        follow(mark)
        kept = wait_for(lambda: tile_rects(w)[0] == 3, 3)
        check("tileorder: alt+b in best gives the focused third tile place 1, the focus with it",
              bool(m) and m[0] == (3, 1) and kept and order[0] == 3, (m, order, tile_rects(w)[0]))
        mark = len(w.out)
        tap("alt+shift+Right")
        wait_for(lambda: moved(mark), 3)
        m = moved(mark)
        follow(mark)
        kept = wait_for(lambda: tile_rects(w)[0] == 3, 3)
        check("tileorder: alt+shift+right swaps it with its neighbour, the focus moving with it",
              bool(m) and m[0][0] == 3 and m[0][1] > 1 and kept and order[m[0][1] - 1] == 3,
              (m, order, tile_rects(w)[0]))
        wipc.cmd("set_property", "blik-tiles-layout", "centre")
        wait_for(lambda: any(" centre focus " in x for x in w.lines("blik: tiles ")), 3)
        first = order[0]
        focus_on(first)
        mark = len(w.out)
        tap("alt+b")
        wait_for(lambda: moved(mark), 3)
        m = moved(mark)
        follow(mark)
        check("tileorder: in centre alt+b gives the focused tile the middle (place 2)",
              bool(m) and m[0] == (first, 2) and wait_for(lambda: tile_rects(w)[0] == first, 3),
              (m, order, tile_rects(w)[0]))
        other = order[0]  # a tile beside the middle
        own = Ipc(socks[other - 1], timeout=10)
        ipcs.append(own)
        mark = len(w.out)
        own.cmd("blik", "tile_big")
        wait_for(lambda: moved(mark), 3)
        m = moved(mark)
        mine = wait_for(lambda: own.get("focused") is True, 3)
        check("tileorder: `blik tile_big` on a tile's own socket moves that tile to the middle, its socket its own",
              bool(m) and m[0] == (other, 2) and mine, (m, other, own.get("focused")))
    finally:
        for ip in ipcs:
            ip.close()
        w.stop()
        for h in helpers:
            h.stop()


def tilesize_part(rig, kb):
    """T-226 (D-276): a fill holds the other tiles: under `tile_sound = "all"` alt+enter pauses and mutes them, and
    alt+enter again gives each its own pause and mute back (a tile the user paused stays paused, one the user muted
    stays muted); alt+] makes the focused tile the big one beside a column of the rest and steps its share 50 ..
    80 % (no further), alt+[ steps back to the layout, alt+l from a share returns to the layout it left;
    `["blik", "tile_grow"]` on a tile's own socket makes that tile the big one. Tile 3 is a view tile, as the
    controller starts every list since its 6371e6cd (`--tile-view`): the fill holds its video too (T-363; 0.6.122's
    hold skipped view tiles, so it played on behind the fill)."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilesize"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = [folder / f"z{i + 1}.mkv" for i in range(3)]
    for c in clips:
        sound_clip(c, "1280x720")
    env = rig.env_for("blik-video-tilesize", fresh=True)
    cfg = str(config("tilesize", '\n[video]\nat_end = "stay"\ntile_sound = "all"\n'))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in range(1, 4)]
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    helpers, ipcs = [], []

    def tap(k):
        if not has_focus(drv, w):
            raise RuntimeError(f"tilesize: blik is not focused - {k} not sent")
        kb.tap(k)

    def label():
        lines = [x for x in w.lines("blik: tiles ") if " focus " in x]
        m = re.match(r"blik: tiles \d+ (\w+) focus", lines[-1]) if lines else None
        return m.group(1) if m else None

    try:
        ipcs.append(Ipc(win, timeout=10))
        for k, c in enumerate(clips, 1):
            view = ["--tile-view"] if k == 3 else []
            helpers.append(Proc([str(BLIK), f"--tile-into={win}", *view, "--config", cfg,
                                 f"--input-ipc-server={socks[k - 1]}", str(c)], env))
            wait_for(lambda: len(tile_rects(w)[2]) == k, 20)
        own = [Ipc(sk, timeout=10) for sk in socks]
        ipcs.extend(own)
        wait_for(lambda: all((o.get("time-pos") or -1) > 1.0 for o in own), 20)
        wait_for(lambda: has_focus(drv, w), 10)
        own[1].cmd("set_property", "pause", True)
        own[2].cmd("set_property", "mute", True)  # the view tile: playing, muted by its own socket
        for _ in range(4):
            was = tile_rects(w)[0]
            if was == 1:  # tile 1 (the verbose focus is a tile's number)
                break
            tap("Tab")
            wait_for(lambda: tile_rects(w)[0] != was, 1.5)
        state = lambda: [(o.get("pause"), o.get("mute")) for o in own]  # noqa: E731
        wait_for(lambda: state()[1:] == [(True, False), (False, True)], 1.5)  # tile 2 paused, tile 3 muted
        mark = len(w.out)
        tap("alt+Return")
        held = wait_for(lambda: state()[1:] == [(True, True), (True, True)], 3)
        during = state()
        check("tilesize: a fill pauses and mutes the other tiles, the view tile's video too, the filled one plays",
              held and during[0][0] is False and "blik: tiles held 2" in w.out[mark:], (during, w.out[mark:][-4:]))
        tap("alt+Return")
        back = wait_for(lambda: state()[1:] == [(True, False), (False, True)], 3)
        check("tilesize: leaving the fill gives each tile its own pause and mute back",
              back, (during, state()))
        widths = []
        for k in range(6):
            was, n0 = label(), len(w.out)
            tap("alt+bracketright")
            if k < 5:  # each step a new share line
                wait_for(lambda: label() != was, 1.8)
            else:  # share80 is the last: the key's frame ran, the share is still the same
                key_done(w, n0, 1.8)
            widths.append((label(), tile_rects(w)[2][0][2] if tile_rects(w)[2] else None))
        names = [x[0] for x in widths]
        # the big tile's width grows until its height fits the window (a 16:9 tile in a 16:10 window
        # stops growing at 75 %): never narrower, and wider than at 50 %
        px = [x[1] or 0 for x in widths]
        check("tilesize: alt+] gives the focused tile the big place, its share 50 60 67 75 80 and no further",
              names == ["share50", "share60", "share67", "share75", "share80", "share80"]
              and all(px[i] <= px[i + 1] for i in range(5)) and px[2] > px[0] and tile_rects(w)[0] == 1, widths)
        for k in range(5):
            was = label()
            tap("alt+bracketleft")
            wait_for(lambda: label() != was, 1.2)  # share80 75 67 60 50 then the layout
        back_to = label()
        was = label()
        tap("alt+bracketright")
        wait_for(lambda: label() != was, 1.5)
        was = label()
        tap("alt+l")
        wait_for(lambda: label() != was, 1.5)
        check("tilesize: alt+[ steps back to the layout; alt+l from a share returns to the layout it left",
              back_to == "grid" and label() == "grid", (back_to, label()))
        mark = len(w.out)
        own[1].cmd("blik", "tile_grow")  # a plain tile's socket (tile 3 is a view tile)
        moved = wait_for(lambda: any(re.match(r"blik: tile 2 to place 1", x) for x in w.out[mark:]), 3)
        check("tilesize: `blik tile_grow` on a tile's own socket makes that tile the big one",
              moved and wait_for(lambda: label() == "share50", 3), (label(), w.out[mark:][-4:]))
    finally:
        for ip in ipcs:
            ip.close()
        w.stop()
        for h in helpers:
            h.stop()


def tiledouble_part(rig, kb, ptr):
    """T-600 (D-498): a double click fills the window with any tile, and again returns. A bare tile, a view tile on
    pictures and a view tile on a video, as the controller starts them; the hand moves 3 pixels between the two
    clicks. On the pictures the first click goes to the next one at once and the second comes back to the one that
    was clicked. The window's own fullscreen stays as it was (mpv's double click toggles it), no core is paused by
    it, and two clicks 0.6 s apart are two clicks: two pictures on, nothing filled."""
    drv = rig.driver_env()
    folder = SCRATCH / "tiledouble"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = [folder / f"c{k}.mkv" for k in (1, 3)]
    for c in clips:
        sound_clip(c, "1280x720")
    pics = []
    for i in (1, 2, 3, 4):
        p = folder / f"p{i}.jpg"
        os.link(PICS / f"cc0-camera-0{i}.jpg", p)
        pics.append(p)
    env = rig.env_for("blik-video-tiledouble", fresh=True)
    cfg = str(config("tiledouble", '\n[video]\nat_end = "stay"\ntiles_bar = "off"\n'))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in (1, 2, 3)]
    procs, ipcs = [], []
    w = Proc([str(BLIK), "--verbose", "--keys=mpv", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    procs.append(w)
    try:
        ipcs.append(Ipc(win, timeout=10))
        for k, argv in enumerate(([str(clips[0])],
                                  ["--tile-view", "--keys=mpv", "--image-display-duration=inf", *map(str, pics)],
                                  ["--tile-view", "--keys=mpv", str(clips[1])]), 1):
            procs.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg,
                               f"--input-ipc-server={socks[k - 1]}", *argv], env))
            wait_for(lambda k=k: len(tile_rects(w)[2]) == k, 20)
        own = [Ipc(sk, timeout=10) for sk in socks]
        ipcs.extend(own)
        up = wait_for(lambda: all((own[i].get("time-pos") or 0) > 0.5 for i in (0, 2))
                      and own[1].get("path") == str(pics[0]), 20)
        wait_for(lambda: has_focus(drv, w), 10)
        x, y, ww, wh = window_rect(drv, w.proc.pid)
        fs0 = window_fullscreen(drv, w.proc.pid)
        if not check("tiledouble: a bare tile, a view tile on pictures and one on a video are up", up,
                     (tile_rects(w)[2], own[1].get("path"))):
            return

        def click(px, py):
            if not has_focus(drv, w):
                raise RuntimeError("tiledouble: blik is not focused - click not sent")
            ptr.move_to(px, py)
            ptr.click("left")

        def twice(px, py, gap):
            click(px, py)
            hold(gap, "measured: the gap between the two clicks")
            click(px + 3, py)
            hold(0.6, "measured: more than a double click's time since the last pair, nothing more happens")

        def middle(k):
            r = tile_rects(w)[2][k]
            # above the middle: blik's strip and the row stand along the edges
            return x + r[0] + r[2] / 2, y + r[1] + r[3] * 0.45

        for k, what in ((1, "a picture in a view tile"), (2, "a video in a view tile"), (0, "a bare video tile")):
            path, paused = own[k].get("path"), own[k].get("pause")
            twice(*middle(k), 0.08)
            fill = wait_for(lambda k=k: tile_rects(w)[:2] == (k + 1, True), 3)
            got = (tile_rects(w)[:2], window_fullscreen(drv, w.proc.pid), own[k].get("path"), own[k].get("pause"))
            check(f"tiledouble: a double click on {what} fills the window with what was clicked, the window's fullscreen "
                  "stays", fill and got[1:] == (fs0, path, paused), (got, fs0, path, paused))
            twice(x + ww / 2, y + wh * 0.45, 0.08)
            back = wait_for(lambda k=k: tile_rects(w)[:2] == (k + 1, False), 3)
            got = (tile_rects(w)[:2], window_fullscreen(drv, w.proc.pid), own[k].get("path"), own[k].get("pause"))
            check(f"tiledouble: a double click on {what} again returns to the tiles",
                  back and got[1:] == (fs0, path, paused), (got, fs0, path, paused))
        twice(*middle(1), 0.6)
        two = wait_for(lambda: own[1].get("path") == str(pics[2]), 3)
        check("tiledouble: two clicks 0.6 s apart go two pictures on and fill nothing",
              two and tile_rects(w)[:2] == (2, False), (own[1].get("path"), tile_rects(w)[:2]))
    finally:
        for ip in ipcs:
            ip.close()
        for p in reversed(procs):
            p.stop()


def baredge_part(rig, kb, ptr):
    """T-606, T-608 (D-503, D-505): what opens the tiles window's bar and what only holds it. A bare video tile and a
    view tile on a picture, `tiles_bar_hide_secs = 1`. The bar away, the pointer moves over a tile for 1.5 s: its
    buttons show and no bar comes. The bar shown at its edge, the pointer moves on over the tiles: it goes 1 s after
    the pointer left it. Shown again, the pointer rests on a tile's button for 2 s: it stays, and goes 1 s after the
    pointer left the button. Then the commands move it to the top, the left and the right: the plate names the
    place, the bar stands in its 36 px and no tile under it, and once it is away a button of a filled tile that
    stands inside those 36 px is clicked without the bar opening; the edge beside the buttons opens it."""
    drv = rig.driver_env()
    folder = SCRATCH / "baredge"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clip = folder / "c1.mkv"
    sound_clip(clip, "1280x720")
    pic = folder / "p1.jpg"
    os.link(PICS / "cc0-camera-01.jpg", pic)
    env = rig.env_for("blik-video-baredge", fresh=True)
    cfg = str(config("baredge", '\n[video]\nat_end = "stay"\ntiles_bar_hide_secs = 1\n'))
    win = folder / "w.sock"
    socks = [folder / "t1.sock", folder / "t2.sock"]
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    procs, ipcs = [w], []
    bar_pat = re.compile(r"blik: tiles bar (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$")
    row_pat = re.compile(r"blik: tile (\d+) buttons (.*)$")
    try:
        for k, argv in enumerate(([str(clip)], ["--tile-view", "--image-display-duration=inf", str(pic)]), 1):
            procs.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg,
                               f"--input-ipc-server={socks[k - 1]}", *argv], env))
            wait_for(lambda k=k: len(tile_rects(w)[2]) == k, 20)
        ipcs.append(Ipc(win, timeout=10))
        wait_for(lambda: has_focus(drv, w), 10)
        x, y, ww, wh = window_rect(drv, w.proc.pid)

        def go(px, py):
            """The pointer to window point (px, py), twice a pixel apart, a frame after each."""
            if not has_focus(drv, w):
                raise RuntimeError("baredge: blik is not focused - move not sent")
            for dx in (0, 1):
                n0 = len(w.out)
                ptr.move_to(int(x + px) + dx, int(y + py))
                frames_after(w, n0, 1, 0.5)

        def said(what, n0):
            return f"blik: tiles bar {what}" in w.out[n0:]

        def wander(secs, k=0, until=lambda: False):
            """The pointer moves about the middle of tile k for `secs` s, or until `until()`; the seconds it took."""
            r = (0, 0, ww, wh) if tile_rects(w)[1] else tile_rects(w)[2][k]
            t0 = time.monotonic()
            step = 0
            while time.monotonic() - t0 < secs and not until():
                go(r[0] + r[2] * (0.4 + 0.02 * (step % 10)), r[1] + r[3] * (0.45 + 0.01 * (step % 7)))
                step += 1
            return time.monotonic() - t0

        def row(k):
            """Tile k's own buttons as last drawn: {name: (x, y, w, h)} in the window."""
            for line in reversed(w.out):
                if line == "blik: tile buttons hidden":
                    return {}
                m = row_pat.match(line)
                if m and int(m.group(1)) == k + 1:
                    return {part.partition(" at ")[0]: tuple(int(float(v)) for v in part.partition(" at ")[2].split(","))
                            for part in m.group(2).split("; ") if " at " in part}
            return {}

        go(ww / 2, wh * 0.5)
        wait_for(lambda: said("away", 0), 6)
        n0 = len(w.out)
        wander(1.5)
        rows = [line for line in w.out[n0:] if row_pat.match(line)]
        check("baredge: the bar away and the pointer moving over a tile: the tile's buttons show, no bar comes (T-606)",
              bool(rows or row(0)) and said("away", 0) and not said("shown", n0),
              [line for line in w.out[n0:] if "bar" in line][:3])
        go(ww / 2, wh - 12)
        shown = wait_for(lambda: said("shown", n0), 2)
        n1 = len(w.out)
        secs = wander(4, until=lambda: said("away", n1))
        check("baredge: at its edge it comes, and goes 1 s after the pointer left it while the pointer moves on over "
              "the tiles (T-606)", shown and said("away", n1) and 0.7 <= secs <= 2.2, (shown, round(secs, 2)))
        n0 = len(w.out)
        go(ww / 2, wh - 12)
        shown = wait_for(lambda: said("shown", n0), 2)
        wander(0.2)
        wait_for(lambda: row(0), 2)
        bx, by, bw, bh = row(0)["close"]
        go(bx + bw / 2, by + bh / 2)
        n1 = len(w.out)
        rests = never(lambda: said("away", n1), 2.0, "measured: twice the bar's 1 s with the pointer on a button")
        secs = wander(4, until=lambda: said("away", n1))
        check("baredge: it waits while the pointer rests on a tile's button, and goes 1 s after that (T-606, D-398)",
              shown and rests and said("away", n1) and 0.7 <= secs <= 2.2, (shown, rests, round(secs, 2)))

        def placed():
            got = {}
            for line in w.lines("blik: tiles bar "):
                m = bar_pat.match(line)
                if m:
                    got[m.group(1)] = tuple(int(m.group(k)) for k in range(2, 6))
            return got

        inside = {"top": lambda r: r[1] >= 0 and r[1] + r[3] <= 36, "left": lambda r: r[0] >= 0 and r[0] + r[2] <= 36,
                  "right": lambda r: r[0] >= ww - 36 and r[0] + r[2] <= ww}
        clear = {"top": lambda r: r[1] >= 36, "left": lambda r: r[0] >= 36, "right": lambda r: r[0] + r[2] <= ww - 36}
        words = {"top": "at the top", "left": "at the left", "right": "at the right"}
        for edge in ("top", "right", "left"):
            wander(0.1)
            n0 = len(w.out)
            ipcs[0].cmd("blik", f"tiles_bar_{edge}")
            line = f'tile toolbar: {words[edge]} (this session; tiles_bar = "{edge}" in [video] keeps it)'
            told = wait_for(lambda: any(line in o for o in w.out[n0:]), 3)
            stands = wait_for(lambda: placed() and all(inside[edge](r) for r in placed().values())
                              and all(clear[edge](r) for r in tile_rects(w)[2]), 3)
            check(f"baredge: tiles_bar_{edge} moves the bar {words[edge]}, its buttons in its 36 px and no tile under it, "
                  "and the plate says how to keep it (T-608)", told and stands, (told, placed(), tile_rects(w)[2]))
            # one tile over the whole window: its row and its strip reach the edges
            ipcs[0].cmd("blik", "tile_fill")
            filled = wait_for(lambda: tile_rects(w)[1], 3)
            wander(4, until=lambda: said("away", n0))
            gone = filled and said("away", n0)
            wander(0.3)
            find = {"top": lambda: row(0).get("info"), "right": lambda: row(0).get("close"),
                    "left": lambda: strip_button(w, "prev")}[edge]
            at = wait_for(find, 2)
            n1 = len(w.out)
            on = (at[0] + at[2] / 2, at[1] + at[3] / 2) if at else (0, 0)
            within = {"top": on[1] < 36, "right": on[0] > ww - 36, "left": on[0] < 36}[edge]
            go(*on)
            quiet = never(lambda: said("shown", n1), 0.6, "measured: 0.6 s on a tile's button in the bar's strip")
            clicked = True
            if edge != "right":  # a click on close would end the tile
                ptr.click("left")
                clicked = wait_for(lambda: any(" button " in o for o in w.out[n1:]), 2)
            check(f"baredge: a tile's button inside the strip of a bar {words[edge]} is reached and no bar opens (T-608)",
                  gone and within and quiet and bool(clicked), (gone, at, within, quiet, clicked))
            n1 = len(w.out)
            beside = {"top": (ww * 0.25, 5), "right": (ww - 5, wh * 0.5), "left": (5, wh * 0.5)}[edge]
            go(*beside)
            check(f"baredge: the edge beside the buttons opens the bar {words[edge]} (T-608)",
                  wait_for(lambda: said("shown", n1), 2), w.out[-3:])
            ipcs[0].cmd("blik", "tile_fill")
            wait_for(lambda: not tile_rects(w)[1], 3)
    finally:
        for ip in ipcs:
            ip.close()
        for q in reversed(procs):
            q.stop()


HELD = "blik-tile-held"
ZOOMED = re.compile(r"blik: tiles (\d+)(?: of (\d+))? (\w+) focus (\d+)( filled)?: (.*)$")


def tilezoom_part(rig, kb, ptr):
    """T-604 (D-497): twelve tiles of four shapes, ten bare, a view tile on an upright picture and one on a video,
    `tile_sound = "all"`. In each of the four layouts the window goes down to 8, 6, 4, 3 and 2 tiles and back to
    12, by key, alt+wheel and the bar's buttons in turn: the shown ones lie inside the window and apart. In
    `mosaic` every tile has its own shape and they cover what the window has. The hidden ones are paused and
    muted, and come back as they were: tile 5 paused by hand, tile 6 muted by hand. alt+wheel changes no volume and
    no picture. The focus goes to the last tile shown. A tile opened at two shown is held, one that closes lets
    the next one in, and a fill is one step further in. `blik-tile-held` on a tile's own socket (T-609, D-506) says
    which of them are out of sight, asked for and as an event, on both kinds of tile; in a window of pictures only
    the event comes with nothing sent to the window after the step."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilezoom"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    sizes = ["320x180", "180x320", "240x240", "320x180"]
    clips = []
    for size in sizes[:3]:
        clips.append(folder / f"c{size}.mkv")
        sound_clip(clips[-1], size, secs=120)
    from PIL import Image  # noqa: PLC0415
    pic = folder / "p.png"
    Image.new("RGB", (400, 600), (60, 120, 180)).save(pic)
    # twelve: the shapes in turn, the 4th the picture (2:3), the 8th a view tile on a video
    what = [clips[k % 3] for k in range(12)]
    what[3] = pic
    shapes = [{0: 16 / 9, 1: 9 / 16, 2: 1.0}[k % 3] for k in range(12)]
    shapes[3] = 2 / 3
    cfg = str(config("tilezoom", '\n[video]\nat_end = "stay"\ntile_sound = "all"\ntiles_bar_hide_secs = 0\n'))
    win = folder / "w.sock"
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"],
             rig.env_for("blik-video-tilezoom", fresh=True))
    ipcs = []
    bar_pat = re.compile(r"blik: tiles bar (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$")

    def now():
        """(shown, open, layout, focus, filled, rects) as last said."""
        m = next((m for x in reversed(w.out) if (m := ZOOMED.match(x))), None)
        if not m:
            return 0, 0, None, 0, False, []
        rects = [tuple(float(v) for v in r.split(",")) for r in m[6].split()]
        return int(m[1]), int(m[2] or m[1]), m[3], int(m[4]), bool(m[5]), rects

    def guard():
        if not has_focus(drv, w):
            raise RuntimeError("tilezoom: blik is not focused - nothing sent")

    def by_key(fewer):
        guard()
        kb.tap("alt+Page_Up" if fewer else "alt+Page_Down")

    def by_wheel(fewer):
        guard()
        # in `centre` with two tiles nothing but black is there: it zooms as well
        ptr.move_to(wx + ww // 2, wy + wh - 60)
        with kb.held("alt"):
            ptr.scroll(-1 if fewer else 1)

    def by_button(fewer):
        guard()
        at = next(m for x in reversed(w.out) if (m := bar_pat.match(x)) and m[1] == ("fewer" if fewer else "more"))
        x, y, bw, bh = (int(at[k]) for k in range(2, 6))
        for dx in (0, 1):  # a second motion: egui sees the pointer over the button before the press
            ptr.move_to(wx + x + bw // 2 + dx, wy + y + bh // 2)
            frames_after(w, len(w.out), 1, 1.0)
        ptr.click("left")

    def open_tile(k, path, view=False):
        ipcs[0].cmd("blik-tile-open", str(folder / f"t{k}.sock"), *(["--view"] if view else []), "--", str(path))
        wait_for(lambda: now()[1] == k, 15)
        ipcs.append(Ipc(folder / f"t{k}.sock", timeout=10))
        return ipcs[-1]

    def apart(rects):
        inside = all(r[0] >= -1 and r[1] >= -1 and r[0] + r[2] <= ww + 1 and r[1] + r[3] <= wh + 1 for r in rects)
        return inside and all(a[0] + a[2] <= b[0] + 1 or b[0] + b[2] <= a[0] + 1 or a[1] + a[3] <= b[1] + 1
                              or b[1] + b[3] <= a[1] + 1 for i, a in enumerate(rects) for b in rects[:i])

    try:
        ipcs.append(Ipc(win, timeout=10))
        own = [open_tile(k, p, view=k in (4, 8)) for k, p in enumerate(what, 1)]
        videos = [i for i in range(12) if i != 3]
        up = wait_for(lambda: all((own[i].get("time-pos") or 0) > 0.3 for i in videos), 25)
        wait_for(lambda: has_focus(drv, w), 10)
        wx, wy, ww, wh = window_rect(drv, w.proc.pid)
        if not check("tilezoom: twelve tiles are up", up and now()[:2] == (12, 12), now()):
            return
        own[4].cmd("set_property", "pause", True)
        own[5].cmd("set_property", "mute", True)
        hand = lambda: [(own[i].get("pause"), own[i].get("mute")) for i in videos]  # noqa: E731
        as_set = [(i == 4, i == 5) for i in videos]
        wait_for(lambda: hand() == as_set, 3)
        volumes = [own[i].get("volume") for i in videos]
        drawn = len(w.lines("blik: picture drawn"))
        # a bare tile, a view tile on a picture, one paused by hand, a view tile on a video
        told = {k: own[k - 1] for k in (3, 4, 5, 8)}
        for ip in told.values():
            ip.cmd("observe_property", 61, HELD)
        at_first = {k: wait_for(lambda ip=ip: last_focused(ip, HELD) is False, 3) for k, ip in told.items()}
        refused = [own[k].cmd("set_property", HELD, True).get("error") for k in (2, 3)]
        check("tilezoom: every tile says it is in sight, at once on observe; it cannot be set; the window's own socket "
              "says false (T-609)", all(at_first.values()) and [ip.get(HELD) for ip in own] == [False] * 12
              and refused == ["property unavailable"] * 2 and ipcs[0].get(HELD) is False,
              (at_first, [ip.get(HELD) for ip in own], refused, ipcs[0].cmd("get_property", HELD)))
        down, back = [8, 6, 4, 3, 2], [3, 4, 6, 8, 12]
        for layout, how, turn in (("grid", "alt+PageUp and alt+PageDown", by_key), ("centre", "alt+wheel", by_wheel),
                                  ("best", "the bar's buttons", by_button), ("mosaic", "the keys", by_key)):
            ipcs[0].cmd("set_property", "blik-tiles-layout", layout)
            wait_for(lambda layout=layout: now()[2] == layout, 3)
            went, bad = [], []
            for want, fewer in [(k, True) for k in down] + [(k, False) for k in back]:
                turn(fewer)
                wait_for(lambda want=want: now()[0] == want, 3)
                shown, opened, name, _, _, rects = now()
                went.append(shown)
                if not (opened == 12 and name == layout and len(rects) == shown and apart(rects)):
                    bad.append((want, now()))
                if want == 2:
                    held = wait_for(lambda: hand() == [(i == 4 or i > 1, i == 5 or i > 1) for i in videos], 3)
                    at_two = hand()
                    unseen = [ip.get(HELD) for ip in own]
            given = wait_for(lambda: hand() == as_set, 3)
            seen = [ip.get(HELD) for ip in own]
            check(f"tilezoom: {layout}: at two the other ten say they are out of sight, and none does at twelve (T-609)",
                  unseen == [i > 1 for i in range(12)] and seen == [False] * 12, (unseen, seen))
            check(f"tilezoom: {layout}, by {how}: 8, 6, 4, 3, 2 and back to 12, the shown ones inside and apart",
                  went == down + back and not bad, (went, bad[:2]))
            check(f"tilezoom: {layout}: at two the other ten are paused and muted, and come back as they were",
                  held and given, (at_two, hand()))
        want = [False] + [True, False] * 4
        wait_for(lambda: all(values(ip, HELD) == want for ip in told.values()), 3)
        check("tilezoom: an observer hears each change once: out of sight and back, four times (T-609)",
              all(values(ip, HELD) == want for ip in told.values()), {k: values(ip, HELD) for k, ip in told.items()})
        rects = now()[5]
        true = [abs(r[2] / r[3] / s - 1) < 0.03 for r, s in zip(rects, shapes)]
        area = sum(r[2] * r[3] for r in rects) / (ww * (wh - 36))
        check(f"tilezoom: mosaic: each tile at its own shape, the picture's too, and {area:.0%} of the window covered",
              all(true) and area > 0.85, (true, rects))
        check("tilezoom: alt+wheel changed no volume and no picture", [own[i].get("volume") for i in videos] == volumes,
              (volumes, len(w.lines("blik: picture drawn")) - drawn))
        for _ in range(12):  # the pointer's way over the tiles took the focus somewhere
            if now()[3] == 12:
                break
            guard()
            at = now()[3]
            kb.tap("shift+Tab")
            wait_for(lambda at=at: now()[3] != at, 3)
        last = now()[3] == 12
        by_key(True)
        check("tilezoom: the focus on the last tile goes to the last one shown", last
              and wait_for(lambda: now()[0] == 8 and now()[3] == 8, 3), now())
        for want in down[1:]:
            by_key(True)
            wait_for(lambda want=want: now()[0] == want, 3)
        new = open_tile(13, clips[0])
        check("tilezoom: a tile that opens at two shown stays out of sight, paused",
              wait_for(lambda: new.get("pause") is True, 5) and now()[:2] == (2, 13), (new.get("pause"), now()))
        own[0].cmd("quit")
        check("tilezoom: a shown tile closes: the next one comes into sight and plays",
              wait_for(lambda: now()[:2] == (2, 12) and own[2].get("pause") is False, 5), (now(), own[2].get("pause")))
        guard()
        kb.tap("alt+Return")
        full = wait_for(lambda: now()[4], 3)
        # tile 1 closed: place p is own[p]; the line names the focused tile by its number, one more than its place
        places = own[1:] + [new]
        alone = now()[3] - 1
        filled = wait_for(lambda: [ip.get(HELD) for ip in places] == [p != alone for p in range(1, 13)], 3)
        in_fill = [ip.get(HELD) for ip in places]
        by_key(False)
        check("tilezoom: out of a fill the first step is the two again", full
              and wait_for(lambda: now()[0] == 2 and not now()[4], 3), now())
        check("tilezoom: in a fill every tile but the one says it is out of sight, then every one but the two (T-609)",
              filled and [ip.get(HELD) for ip in places] == [p > 2 for p in range(1, 13)],
              (alone, in_fill, [ip.get(HELD) for ip in places]))
    finally:
        for ip in ipcs:
            ip.close()
        w.stop()

    # --- pictures only: no video's frame wakes the window; the step comes over a socket and nothing is sent after it ---
    still = folder / "s.sock"
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={still}"],
             rig.env_for("blik-video-tilezoom-still", fresh=True))
    ipcs = []
    try:
        ipcs.append(Ipc(still, timeout=10))
        for k in range(1, 4):
            ipcs[0].cmd("blik-tile-open", str(folder / f"s{k}.sock"), "--view", "--", str(pic))
            wait_for(lambda k=k: now()[1] == k, 15)
            ipcs.append(Ipc(folder / f"s{k}.sock", timeout=10))
        third = ipcs[3]
        third.cmd("observe_property", 61, HELD)
        first = wait_for(lambda: values(third, HELD) == [False], 3)
        heard = []
        for word, want in (("tiles_fewer", True), ("tiles_more", False)):
            frames_after(w, len(w.out), 3, 1.0)  # until it stands still
            t0 = time.monotonic()
            ipcs[0].cmd("blik", word)
            came = wait_for(lambda want=want: last_focused(third, HELD) is want, 3)
            heard.append((came, round(time.monotonic() - t0, 2)))
        check("tilezoom: three pictures: the third says it went out of sight and came back, with nothing sent after the "
              "step (T-609)", first and all(c and s < 1 for c, s in heard), (values(third, HELD), heard, now()))
        version = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True).stdout
        check("tilezoom: --version names tile-held", " tile-held" in version, version.strip()[-120:])
    finally:
        for ip in ipcs:
            ip.close()
        w.stop()


def strip_button(w, name):
    """The button `name` of the bare tile's own strip as last drawn, (x, y, w, h) in the window; None while hidden."""
    for line in reversed(w.out):
        if line == "blik: tile strip hidden":
            return None
        m = re.match(r"blik: tile \d+ strip (.*)$", line)
        if m:
            for part in m.group(1).split("; "):
                label, sep, at = part.partition(" at ")
                if sep and label == name:
                    return tuple(int(float(v)) for v in at.split(","))
    return None


def videoline_part(rig, ptr):
    """T-607 (D-504): the thin line of a video whose strip is hidden, read from the screen: a white fill over a dark
    track, as a picture's (`bar_look`). A video alone in the window, a bare tile and a view tile, each paused at a
    quarter and then at three quarters of its length: the fill follows. It stands still on pause. With the pointer on
    the video the strip is there and no line. `progress = "never"` shows none; `single_ui = "uosc"` leaves it to
    mpv's own controls."""
    drv = rig.driver_env()
    folder = SCRATCH / "videoline"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clip = folder / "v.mkv"
    sound_clip(clip, "1280x720", secs=20, picture="color=c=0x404040")
    env = rig.env_for("blik-video-videoline", fresh=True)

    def fill(box, share, timeout=5):
        got = []

        def ok():
            got[:] = [bar_rows(drv, *box)]
            return abs(got[0][0] - share * box[2]) <= 0.03 * box[2]
        wait_for(ok, timeout, 0.05)
        return got[0] if got else (0, [])

    def at(ipc, percent):
        ipc.cmd("set", "pause", "yes")
        ipc.cmd("seek", str(percent), "absolute-percent+exact")
        wait_for(lambda: abs((ipc.get("percent-pos") or 0) - percent) < 1, 5)

    def follows(what, ipc, box):
        looks = []
        for percent in (25, 75):
            at(ipc, percent)
            run, rows = fill(box, percent / 100)
            looks.append((*bar_look(run, rows, box[2], False), round(run / max(1, box[2]), 2)))
        ok = all(x[0] for x in looks) and abs(looks[0][2] - 0.25) <= 0.03 and abs(looks[1][2] - 0.75) <= 0.03
        first = bar_rows(drv, *box)[0]
        # within one picture (1/600 of the clip): a seek lands on the time asked for, then on its picture's own
        hold(0.5, "measured: the line of a paused video stands still")
        then = bar_rows(drv, *box)[0]
        check(f"videoline: {what} shows how far it is, a white fill over a dark track, and it stands on pause (T-607)",
              ok and first > 0 and abs(first - then) <= 0.003 * box[2], (first, then, ipc.get("time-pos"), looks))

    ptr.move_to(5, 5)
    for name, extra, want in (("single", 'at_end = "stay"\n', True),
                              ("never", 'at_end = "stay"\nprogress = "never"\n', False),
                              ("uosc", UOSC_UI.replace("\n[video]\n", "") + 'at_end = "stay"\n', False)):
        sock = folder / f"{name}.sock"
        b = Proc([str(BLIK), "--verbose", "--config", str(config(f"videoline-{name}", "\n[video]\n" + extra)),
                  f"--input-ipc-server={sock}", str(clip)], env)
        ipc = None
        try:
            ipc = Ipc(sock)
            wait_for(lambda ip=ipc: (ip.get("time-pos") or -1) > 0.2, 15)
            box = mapped_rect(drv, b.proc.pid, 10)
            wait_for(lambda b=b: "blik: video strip hidden" in b.out or not want, 4)
            if want:
                follows("a video alone in the window", ipc, box)
                n0 = len(b.out)
                for dx in (0, 5, 10):
                    ptr.move_to(box[0] + box[2] // 2 + dx, box[1] + box[3] - 60)
                    frames_after(b, len(b.out), 1, 0.5)
                strip = wait_for(lambda b=b: any(o.startswith("blik: video strip at ") for o in b.out[n0:]), 3)
                frames_after(b, len(b.out), 1, 0.5)
                run = bar_rows(drv, *box)[0]
                check("videoline: with the strip up there is no line (T-607)", strip and run < 0.6 * box[2], (strip, run))
                ptr.move_to(5, 5)
            else:
                at(ipc, 50)
                hold(0.3, "measured: no line comes")
                run = bar_rows(drv, *box)[0]
                check(f"videoline: {name}: no line of blik's (T-607)", run < 0.4 * box[2], run)
        finally:
            if ipc:
                ipc.close()
            b.stop()
            sock.unlink(missing_ok=True)
    win = folder / "w.sock"
    cfg = str(config("videoline-tiles", '\n[video]\nat_end = "stay"\ntiles_bar = "off"\n'))
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    procs, ipcs = [w], []
    try:
        for k, view in ((1, []), (2, ["--tile-view"])):
            procs.append(Proc([str(BLIK), f"--tile-into={win}", *view, "--config", cfg,
                               f"--input-ipc-server={folder / f't{k}.sock'}", str(clip)], env))
            wait_for(lambda k=k: len(tile_rects(w)[2]) == k, 20)
        ipcs = [Ipc(folder / f"t{k}.sock", timeout=10) for k in (1, 2)]
        wait_for(lambda: all((i.get("time-pos") or -1) > 0.2 for i in ipcs), 15)
        wx, wy, _, _ = mapped_rect(drv, w.proc.pid, 10)
        frames_after(w, len(w.out), 2, 1.0)
        for k, what in ((0, "a bare video tile"), (1, "a view tile's video")):
            follows(what, ipcs[k], tile_box(wx, wy, tile_rects(w)[2][k]))
    finally:
        for i in ipcs:
            i.close()
        for q in reversed(procs):
            q.stop()


def tilectl_part(rig, kb, ptr):
    """T-367 (D-361, D-362, DESIGN 40.5, 40.6): a controller's own buttons and the tiles' order on the window's
    socket. A plain video tile and a view tile on pictures, each with its own socket. A bar button added on the
    window's socket shows at the bar's far end and its click comes back as mpv's `client-message` on the window's
    socket only; a tile button added on the plain tile's socket shows first in that tile's row and its click comes
    back on that tile's socket only; a tile button added on the window's socket shows in every tile with a socket
    and its click on the view tile comes back on the view tile's socket; a `tile-video` one (D-373, T-389) shows in
    the video tile's row only, a `tile-picture` one in the picture view tile's only. Refused, as "invalid
    parameter": an icon outside Phosphor's range, a place not bar or tile, a bar button from a tile's socket, a
    thirteenth bar button (12 per place since D-373), an unknown ID to remove. `blik-tiles-order` reads the tiles' socket paths in place order, a set with them
    reversed swaps the tiles (observed as a property-change), a wrong path is refused, and after alt+o and one
    click the order reads as at first again. T-481 (D-404): a `slow=2` button rings at its click, a second click
    meanwhile sends nothing, the wait ends in "no answer", a late `button_done` replaces it, one in time ends the
    ring; an instant button's answer and a `fail` one show; `lit` lights a tile button (held through a file
    change, grey while off) and a bar button; each
    refusal carries its reason."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilectl"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clip = folder / "v1.mkv"
    sound_clip(clip, "1280x720")
    pics = []
    for name, hexv in (("p1", "0xc02020"), ("p2", "0x20c020")):
        pic = folder / f"{name}.png"
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i", f"color=c={hexv}:s=800x450",
                        "-frames:v", "1", str(pic)], check=True, stdin=subprocess.DEVNULL)
        pics.append(pic)
    env = rig.env_for("blik-video-tilectl", fresh=True)
    # the strip of its own (T-391): a bar hidden after the open's 3 s prints no button lines to read
    cfg = str(config("tilectl", '\n[video]\nat_end = "stay"\ntiles_bar_hide_secs = 0\n'))
    win = folder / "w.sock"
    socks = [folder / "t1.sock", folder / "t2.sock"]
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    helpers, ipcs = [], []
    row_pat = re.compile(r"blik: tile (\d+) buttons (.*)$")
    bar_pat = re.compile(r"blik: tiles bar (\S+) at (\d+),(\d+),(\d+),(\d+)$")
    last_click = [0.0]
    version = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True,
                             stdin=subprocess.DEVNULL).stdout

    def row():
        for x in reversed(w.out):
            if x == "blik: tile buttons hidden":
                return None
            m = row_pat.match(x)
            if m:
                got = {}
                for part in m.group(2).split("; "):
                    name, at = part.split(" at ")
                    got[name] = tuple(int(float(v)) for v in at.split(","))
                return int(m.group(1)), got
        return None

    def bar():
        """The bar's buttons as last printed: {name: (x, y, w, h)}, later lines over earlier ones."""
        got = {}
        for x in w.lines("blik: tiles bar "):
            m = bar_pat.match(x)
            if m:
                got[m.group(1)] = tuple(int(m.group(k)) for k in range(2, 6))
        return got

    def click_at(x, y):
        if not has_focus(drv, w):
            raise RuntimeError("tilectl: blik is not focused - click not sent")
        gap = 0.65 - (time.monotonic() - last_click[0])
        if gap > 0:
            hold(gap, "measured: clicks 0.65 s apart, egui takes two within 0.3 s for a double")
        for dx in (0, 1):
            n0 = len(w.out)
            ptr.move_to(int(x) + dx, int(y))
            frames_after(w, n0, 1, 1.0)
        ptr.click("left")
        last_click[0] = time.monotonic()

    def press_row(name, k):
        """A click on the button `name` of the row of the tile at place k (0-based), shown by a move."""
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        r = tile_rects(w)[2][k]
        for dx in (0, 3):
            n0 = len(w.out)
            ptr.move_to(int(wx + r[0] + r[2] * 0.5) + dx, int(wy + r[1] + r[3] * 0.6))
            frames_after(w, n0, 1, 1.0)
        if not wait_for(lambda: row() is not None and name in row()[1], 2):
            return False
        bx, by, bw, bh = row()[1][name]
        click_at(wx + bx + bw // 2, wy + by + bh // 2)
        return True

    def messages(ip):
        with ip.lock:
            return [e.get("args") for _, e in ip.timed if e.get("event") == "client-message"]

    def err(ip, *args):
        return ip.cmd(*args).get("error")

    try:
        wipc = Ipc(win, timeout=10)
        ipcs.append(wipc)
        helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, f"--input-ipc-server={socks[0]}",
                             str(clip)], env))
        wait_for(lambda: len(tile_rects(w)[2]) == 1, 20)
        helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--config", cfg,
                             f"--input-ipc-server={socks[1]}", *[str(x) for x in pics]], env))
        wait_for(lambda: len(tile_rects(w)[2]) == 2, 20)
        own = [Ipc(sk, timeout=10) for sk in socks]
        ipcs.extend(own)
        wait_for(lambda: (own[0].get("time-pos") or -1) > 0.5, 20)
        wait_for(lambda: has_focus(drv, w), 10)
        # the bar's button, its click on the window's socket only
        added = err(wipc, "blik", "button_add", "b1", "bar", "U+E2F6", "Bar one", "ctl bar-one")
        shown = wait_for(lambda: "ctl:b1" in bar(), 3)
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        clicked = False
        if shown:
            bx, by, bw, bh = bar()["ctl:b1"]
            click_at(wx + bx + bw // 2, wy + by + bh // 2)
            clicked = wait_for(lambda: ["ctl", "bar-one"] in messages(wipc), 2)
        far = shown and bar()["ctl:b1"][0] > max(v[0] for k, v in bar().items() if not k.startswith("ctl:"))
        check("tilectl: a bar button from the window's socket shows at the bar's far end, its click a client-message "
              "on the window's socket only", added == "success" and shown and far and clicked
              and not messages(own[0]) and not messages(own[1]),
              (added, bar().get("ctl:b1"), messages(wipc), messages(own[0]), messages(own[1])))
        # a tile's own button, its click on that tile's socket only
        added = err(own[0], "blik", "button_add", "t1", "tile", "U+E3D4", "Tile one", "ctl tile-one")
        ok = added == "success" and press_row("ctl:t1", 0)
        first = row() is not None and list(row()[1])[0] == "ctl:t1"
        got = wait_for(lambda: ["ctl", "tile-one"] in messages(own[0]), 2)
        check("tilectl: a tile button from a tile's socket shows first in its row, its click a client-message on that "
              "tile's socket only", ok and first and got and messages(wipc) == [["ctl", "bar-one"]]
              and not messages(own[1]), (added, row(), messages(wipc), messages(own[0]), messages(own[1])))
        # the window's tile button: every tile with a socket, the view tile's click on its own socket
        added = err(wipc, "blik", "button_add", "all", "tile", "U+E3D0", "Every tile", "ctl every")
        ok = added == "success" and press_row("ctl:all", 1)
        got = wait_for(lambda: ["ctl", "every"] in messages(own[1]), 2)
        on_plain = press_row("ctl:all", 0) and wait_for(lambda: ["ctl", "every"] in messages(own[0]), 2)
        check("tilectl: a tile button from the window's socket shows in every tile, its click on the view tile a "
              "client-message on the view tile's socket", ok and got and on_plain
              and ["ctl", "every"] not in messages(wipc), (added, messages(own[0]), messages(own[1])))
        # D-373: a tile-video button in the video tile's row only, a tile-picture one in the picture tile's only
        kinds = (err(wipc, "blik", "button_add", "tv", "tile-video", "U+E316", "Marker (c)", "ctl marker"),
                 err(wipc, "blik", "button_add", "tp", "tile-picture", "U+E46A", "Rate (1)", "ctl rate"))

        def row_on(k, plain):
            """Tile k's row names once shown: the plain video tile's holds its own ctl:t1, the view tile's not."""
            wx, wy, _, _ = window_rect(drv, w.proc.pid)
            r = tile_rects(w)[2][k]
            for dx in (0, 3):
                n0 = len(w.out)
                ptr.move_to(int(wx + r[0] + r[2] * 0.5) + dx, int(wy + r[1] + r[3] * 0.6))
                frames_after(w, n0, 1, 1.0)
            if wait_for(lambda: row() is not None and "ctl:all" in row()[1]
                        and ("ctl:t1" in row()[1]) == plain, 3):
                return set(row()[1])
            return None
        on_video, on_picture = row_on(0, True), row_on(1, False)
        check("tilectl: a tile-video button shows in the video tile's row only, a tile-picture one in the picture "
              "view tile's only", kinds == ("success", "success") and on_video is not None and on_picture is not None
              and "ctl:tv" in on_video and "ctl:tp" not in on_video
              and "ctl:tp" in on_picture and "ctl:tv" not in on_picture, (kinds, on_video, on_picture))
        # T-402 (D-382): button_state off greys a button on that tile only, its click sends nothing; on sends again
        state = err(own[0], "blik", "button_state", "t1", "off")
        before = len(messages(own[0]))
        n0 = len(w.out)
        pressed = press_row("ctl:t1", 0)
        greyed = wait_for(lambda: any(x.startswith("blik: tile ") and " off ctl:t1" in x for x in w.out[n0:]), 2)
        frames_after(w, len(w.out), 2, 1.0)
        silent = len(messages(own[0])) == before
        n1 = len(w.out)
        other = row_on(1, False)
        other_lit = other is not None and not any(" off " in x for x in w.out[n1:] if x.startswith("blik: tile "))
        check("tilectl: button_state off greys the button on its tile only and its click sends nothing (T-402)",
              state == "success" and pressed and greyed and silent and other_lit,
              (state, pressed, greyed, len(messages(own[0])) - before, w.lines("blik: tile ")[-3:]))
        state_on = err(own[0], "blik", "button_state", "t1", "on")
        lit = press_row("ctl:t1", 0) and wait_for(lambda: messages(own[0]).count(["ctl", "tile-one"]) >= 2, 2)
        unknown = err(own[0], "blik", "button_state", "nobody", "off")
        window_sock = err(wipc, "blik", "button_state", "all", "off")
        view_outer = err(own[1], "blik", "button_state", "all", "off")
        # T-481 (D-404): the refusals carry their reason after mpv's word, as button_add's (D-390)
        check("tilectl: button_state on sends again; an unknown ID and the window's socket are refused, a view tile's "
              "socket greys the window's tile button (T-402)",
              state_on == "success" and lit and str(unknown).startswith("invalid parameter: button_state: ")
              and str(window_sock).startswith("invalid parameter: button_state: ") and view_outer == "success",
              (state_on, lit, unknown, window_sock, view_outer))
        err(own[1], "blik", "button_state", "all", "on")
        check("tilectl: --version names button-state", "button-state" in version, version.strip()[-120:])
        # T-481 (D-404): a slow button rings until its answer or its wait (2 s here: the second click lands
        # about 0.8 s after the first), a click meanwhile sends
        # nothing, the wait ends in "no answer", a late answer replaces it; an instant one's answer, `fail`
        n0 = len(w.out)
        added = err(own[0], "blik", "button_add", "s1", "tile", "U+E3D4", "Slow one", "ctl slow-one", "slow=2")
        before = messages(own[0]).count(["ctl", "slow-one"])
        rang = press_row("ctl:s1", 0) and wait_for(
            lambda: any(re.match(r"blik: tile \d+ ring s1 start$", x) for x in w.out[n0:]), 2)
        sent_one = wait_for(lambda: messages(own[0]).count(["ctl", "slow-one"]) == before + 1, 2)
        again = press_row("ctl:s1", 0) and wait_for(
            lambda: any(re.match(r"blik: tile \d+ ring s1 still waits$", x) for x in w.out[n0:]), 2)
        timed_out = wait_for(lambda: any(re.match(r"blik: tile \d+ ring s1 timeout$", x) for x in w.out[n0:]), 3)
        no_answer = any(re.match(r"blik: tile \d+ plate s1 no answer fail$", x) for x in w.out[n0:])
        late = err(own[0], "blik", "button_done", "s1", "found after all")
        late_plate = wait_for(lambda: any(re.match(r"blik: tile \d+ plate s1 found after all$", x)
                                          for x in w.out[n0:]), 2)
        check("tilectl: a slow button rings, a click meanwhile sends nothing, its wait ends in \"no answer\" and a late "
              "button_done replaces it (T-481)", added == "success" and rang and sent_one and again and timed_out
              and no_answer and late == "success" and late_plate
              and messages(own[0]).count(["ctl", "slow-one"]) == before + 1,
              (added, rang, sent_one, again, timed_out, no_answer, late, [x for x in w.out[n0:] if " s1" in x][-6:]))
        n0 = len(w.out)
        rang = press_row("ctl:s1", 0) and wait_for(
            lambda: any(re.match(r"blik: tile \d+ ring s1 start$", x) for x in w.out[n0:]), 2)
        done = err(own[0], "blik", "button_done", "s1", "214 videos")
        ended = wait_for(lambda: any(re.match(r"blik: tile \d+ ring s1 done$", x) for x in w.out[n0:]), 2)
        instant = (err(own[0], "blik", "button_done", "t1", "rating 4"),
                   err(own[0], "blik", "button_done", "t1", "no rating", "fail"))
        plates = wait_for(lambda: all(any(re.match(rf"blik: tile \d+ plate {p}$", x) for x in w.out[n0:])
                                      for p in ("s1 214 videos", "t1 rating 4", "t1 no rating fail")), 2)
        check("tilectl: button_done ends a running ring with its plate; an instant button's answer shows, `fail` too",
              rang and done == "success" and ended and instant == ("success", "success") and plates,
              (rang, done, ended, instant, [x for x in w.out[n0:] if " plate " in x or " ring " in x][-6:]))
        # lit: the row says it drawn lit; the bar's on the window's socket; the bar's answer too
        n0 = len(w.out)
        lit_on = err(own[0], "blik", "button_state", "t1", "lit")
        lit_row = press_row("ctl:t1", 0) and wait_for(
            lambda: any(re.match(r"blik: tile \d+ lit (\S+,)?ctl:t1(,\S+)?$", x) for x in w.out[n0:]), 2)
        # lit holds through a file change (the clip loaded again) and draws grey while off, lit again when on
        lit_pat = re.compile(r"blik: tile \d+ lit (\S+,)?ctl:t1(,\S+)?$")
        reloaded = err(own[0], "loadfile", str(clip), "replace") == "success" and wait_for(
            lambda: (own[0].get("time-pos") or 9.0) < 1.0, 3)
        n1 = len(w.out)
        grey = err(own[0], "blik", "button_state", "t1", "off")
        grey_drawn = wait_for(lambda: any(x.startswith("blik: tile ") and " off ctl:t1" in x for x in w.out[n1:]), 2)
        grey_unlit = not any(lit_pat.match(x) for x in w.out[n1:])
        n2 = len(w.out)
        back_on = err(own[0], "blik", "button_state", "t1", "on")
        lit_again = wait_for(lambda: any(lit_pat.match(x) for x in w.out[n2:]), 2)
        check("tilectl: lit holds through a file change, draws grey while off and lit again when on (T-481)",
              reloaded and grey == "success" and grey_drawn and grey_unlit and back_on == "success" and lit_again,
              (reloaded, grey, grey_drawn, grey_unlit, back_on, lit_again, [x for x in w.out[n1:] if " lit " in x
                                                                            or " off " in x][-4:]))
        bar_lit = err(wipc, "blik", "button_state", "b1", "lit")
        bar_done = err(wipc, "blik", "button_done", "b1", "set saved")
        bar_said = wait_for(lambda: "blik: tiles bar lit ctl:b1" in w.out[n0:]
                            and "blik: tiles bar plate b1 set saved" in w.out[n0:], 2)
        unlit = (err(own[0], "blik", "button_state", "t1", "unlit"), err(wipc, "blik", "button_state", "b1", "unlit"))
        check("tilectl: button_state lit lights a tile button (the row says it) and a bar button on the window's "
              "socket; a bar button's answer shows on the bar (T-481)",
              lit_on == "success" and lit_row and bar_lit == "success" and bar_done == "success" and bar_said
              and unlit == ("success", "success"),
              (lit_on, lit_row, bar_lit, bar_done, unlit, [x for x in w.out[n0:] if " lit " in x][-4:]))
        answer_refused = {
            "done for no button": err(own[0], "blik", "button_done", "nobody", "x"),
            "a text of 61": err(own[0], "blik", "button_done", "t1", "x" * 61),
            "a word not fail": err(own[0], "blik", "button_done", "t1", "x", "warn"),
            "slow=0": err(own[0], "blik", "button_add", "s2", "tile", "U+E3D4", "S", "ctl s2", "slow=0"),
            "keep twice": err(own[0], "blik", "button_add", "s2", "tile", "U+E3D4", "S", "ctl s2", "keep", "keep"),
            "a state not a word": err(own[0], "blik", "button_state", "t1", "grey"),
        }
        check("tilectl: the answers' refusals say their reason after \"invalid parameter\" (T-481, D-404); --version "
              "names button-answer and tile-shown (T-486)",
              all(str(v).startswith("invalid parameter: button_") for v in answer_refused.values())
              and "button-answer" in version and "tile-shown" in version, (answer_refused, version.strip()[-120:]))
        err(own[0], "blik", "button_remove", "s1")
        # the refusals
        refused = {
            "icon U+0041": err(wipc, "blik", "button_add", "x", "bar", "U+0041", "X", "x"),
            "place side": err(wipc, "blik", "button_add", "x", "side", "U+E2F6", "X", "x"),
            "bar from a tile": err(own[0], "blik", "button_add", "x", "bar", "U+E2F6", "X", "x"),
            "remove unknown": err(wipc, "blik", "button_remove", "nobody"),
        }
        for k in range(2, 13):
            err(wipc, "blik", "button_add", f"b{k}", "bar", "U+E2F6", f"Bar {k}", f"ctl bar-{k}")
        refused["a thirteenth bar button"] = err(wipc, "blik", "button_add", "b13", "bar", "U+E2F6", "Bar 13", "x")
        if "chrome-icons" in version:
            refused["U+F8FF, not in the font"] = err(wipc, "blik", "button_add", "x", "bar", "U+F8FF", "X", "x")
        else:
            print("NOTE  tilectl: this build has no chrome-icons, so the font's own check is not run", flush=True)
        check('tilectl: refused as "invalid parameter": an icon outside the range, a place not bar or tile, a bar '
              "button from a tile's socket, an unknown ID, a thirteenth bar button (and a code point the font lacks); "
              "button_add's with its reason after the word (T-419, D-390)",
              refused.pop("remove unknown") == "invalid parameter"
              and all(v.startswith("invalid parameter: button_add: ") for v in refused.values()), refused)
        # remove
        n0 = len(w.out)
        removed = [err(wipc, "blik", "button_remove", f"b{k}") for k in range(1, 13)]
        gone = wait_for(lambda: "blik: button remove b12" in w.out[n0:], 2)
        frames_after(w, len(w.out), 2, 1.0)
        after = [x for x in w.out[n0:] if bar_pat.match(x)]
        check("tilectl: button_remove takes the bar's buttons away", gone and all(r == "success" for r in removed)
              and after and not any("ctl:" in x for x in after[-9:]), (removed, after[-10:]))
        # the order
        paths = [str(s) for s in socks]
        start = wipc.get("blik-tiles-order")
        wipc.cmd("observe_property", 7, "blik-tiles-order")
        t0 = time.monotonic()
        n0 = len(w.out)
        swapped = err(wipc, "set_property", "blik-tiles-order", paths[::-1])

        def seen(value, since):
            with wipc.lock:
                return any(tt >= since and e.get("event") == "property-change" and e.get("name") == "blik-tiles-order"
                           and e.get("data") == value for tt, e in wipc.timed)
        observed = wait_for(lambda: seen(paths[::-1], t0), 3)
        check("tilectl: blik-tiles-order reads the tiles' sockets in place order; a set with them reversed swaps the "
              "tiles, observed as a property-change", start == paths and swapped == "success" and observed
              and wipc.get("blik-tiles-order") == paths[::-1] and "blik: tiles order 2,1" in w.out[n0:],
              (start, swapped, wipc.get("blik-tiles-order"), w.lines("blik: tiles order ")))
        wrong = {
            "a path not a tile's": err(wipc, "set_property", "blik-tiles-order", [paths[0], str(folder / "x.sock")]),
            "one path twice": err(wipc, "set_property", "blik-tiles-order", [paths[0], paths[0]]),
            "one path short": err(wipc, "set_property", "blik-tiles-order", [paths[0]]),
        }
        check("tilectl: a set of blik-tiles-order with a wrong path, a path twice or one short is refused",
              all(v == "invalid parameter" for v in wrong.values()) and wipc.get("blik-tiles-order") == paths[::-1],
              wrong)
        # after the reorder mode: alt+o, one click on the tile now at place 2 gives it place 1, the last by itself
        t0 = time.monotonic()
        if not has_focus(drv, w):
            raise RuntimeError("tilectl: blik is not focused - alt+o not sent")
        kb.tap("alt+o")
        wait_for(lambda: w.lines("blik: tiles reorder on"), 2)
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        r = tile_rects(w)[2][1]
        click_at(wx + r[0] + r[2] * 0.3, wy + r[1] + r[3] * 0.3)
        back = wait_for(lambda: seen(paths, t0), 3)
        check("tilectl: after alt+o and a click the order reads as at first, observed", back
              and wipc.get("blik-tiles-order") == paths, (wipc.get("blik-tiles-order"), w.lines("blik: tiles reorder")))
    finally:
        for ip in ipcs:
            ip.close()
        w.stop()
        for h in helpers:
            h.stop()


def tilebuttons_part(rig, kb, ptr):
    """T-366 (D-360, DESIGN 40.4): the buttons inside each tile. A plain video tile with a list of two clips and a
    view tile on three pictures of one colour each (red, green, blue), `tile_sound = "all"`. The pointer moving
    over a tile shows its row at the top-right (info, big, maximize, close; on the pictures grid first) and its strip
    along the bottom: on the video previous, back, pause, forward, next, the band, the sound (T-387, T-479); on the
    pictures previous, pause, next, the band, the seconds (T-483). On the video:
    pause pauses and plays again, next goes to the list's second clip, sound mutes it, forward moves `time-pos`
    on by mpv's 5 s and back takes it back (the core's own arrows). The row hides 2 s after the pointer stops off it,
    the video playing as the buttons left it. On the pictures: next shows the green one, pause starts the
    slideshow (the blue one comes by itself), grid shows the list as a grid, maximize fills the window and back,
    big gives the picture tile the first place (`tile 2 to place 1 (tile 1 to place 2)`, alt+b's swap). Then 12 controller buttons on the window's
    socket and the window floated to 800x700 (T-390, D-374): the video tile's row keeps blik's buttons, the
    controller's first-added after them, and a more button first; its list holds the rest, and a click on a line sends that button's message on the tile's socket. Last, close closes the tile."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilebuttons"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = [folder / f"v{i + 1}.mkv" for i in range(2)]
    for c in clips:
        sound_clip(c, "1280x720")
    pics = []
    for name, hexv in (("p1", "0xc02020"), ("p2", "0x20c020"), ("p3", "0x2020c0")):
        pic = folder / f"{name}.png"
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i", f"color=c={hexv}:s=800x450",
                        "-frames:v", "1", str(pic)], check=True, stdin=subprocess.DEVNULL)
        pics.append(pic)
    env = rig.env_for("blik-video-tilebuttons", fresh=True)
    cfg = str(config("tilebuttons", '\n[view]\nslideshow_secs = 1\n[video]\nat_end = "stay"\ntile_sound = "all"\n'))
    win = folder / "w.sock"
    socks = [folder / "t1.sock", folder / "t2.sock"]
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    helpers, ipcs = [], []
    row_pat = re.compile(r"blik: tile (\d+) buttons (.*)$")
    last_click = [0.0]

    def row():
        """The last row line: (tile number, {name: (x, y, w, h)}), or None after a hide."""
        for x in reversed(w.out):
            if x == "blik: tile buttons hidden":
                return None
            m = row_pat.match(x)
            if m:
                got = {}
                for part in m.group(2).split("; "):
                    name, at = part.split(" at ")
                    got[name] = tuple(int(float(v)) for v in at.split(","))
                return int(m.group(1)), got
        return None

    def strip(n):
        """The strip of tile number `n` as last drawn, the video's (1) or the pictures' (2, T-483): {part: (x, y, w, h)},
        or None after a hide."""
        shown, gone = ("blik: tile 1 strip ", "blik: tile strip hidden") if n == 1 else (
            "blik: picture strip at ", "blik: picture strip hidden")
        for x in reversed(w.out):
            if x == gone:
                return None
            if x.startswith(shown):
                parts = [part.split(" at ") for part in x.removeprefix("blik: tile 1 strip ").split("; ")]
                return {name: tuple(int(float(v)) for v in at.split(",")) for name, at in parts
                        if name != "blik: picture strip"}
        return None

    def hover(r, fx=0.5, fy=0.6):
        if not has_focus(drv, w):
            raise RuntimeError("tilebuttons: blik is not focused - move not sent")
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        for dx in (0, 3):
            n0 = len(w.out)
            ptr.move_to(int(wx + r[0] + r[2] * fx) + dx, int(wy + r[1] + r[3] * fy))
            frames_after(w, n0, 1, 1.0)

    def press(name, k):
        """A click on tile k's (0-based place) button `name`, on its row or on its strip, shown first by a move over
        the tile; True when blik named the click."""
        if not has_focus(drv, w):
            raise RuntimeError(f"tilebuttons: blik is not focused - {name} not clicked")
        gap = 0.65 - (time.monotonic() - last_click[0])
        if gap > 0:
            hold(gap, "measured: clicks 0.65 s apart, egui takes two within 0.3 s for a double")
        def at():
            """The button's box on the row or the strip shown now, when it lies in tile k (a tile that fills the window
            is all there is: the rects stay the cells')."""
            got, (_, filled, rects) = row(), tile_rects(w)
            r, b = rects[k], got and (got[1].get(name) or (strip(got[0]) or {}).get(name))
            return b if b and filled or b and r[0] - 1 <= b[0] < r[0] + r[2] and r[1] - 1 <= b[1] < r[1] + r[3] else None
        hover(tile_rects(w)[2][k])
        if not wait_for(at, 2):
            return False
        got, (bx, by, bw, bh) = row(), at()
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        for dx in (0, 1):
            n0 = len(w.out)
            ptr.move_to(wx + bx + bw // 2 + dx, wy + by + bh // 2)
            frames_after(w, n0, 1, 1.0)
        n0 = len(w.out)
        ptr.click("left")
        last_click[0] = time.monotonic()
        # the more button opens its list (T-390); every other button names its click
        said = f"blik: tile {got[0]} more open" if name == "more" else f"blik: tile {got[0]} button {name}"
        if name not in got[1] and got[0] == 2:
            said = f"blik: picture strip runs {'toggle_slideshow' if name == 'pause' else name}"
        return wait_for(lambda: any(x == said for x in w.out[n0:]), 2)

    def colour(r, fx=0.5, fy=0.6):
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        g = pixels(drv, int(wx + r[0] + r[2] * fx), int(wy + r[1] + r[3] * fy), 4, 4)
        rr, gg, bb = (sum(g[k::3]) / max(1, len(g[k::3])) for k in range(3))
        best = max((("R", rr), ("G", gg), ("B", bb)), key=lambda kv: kv[1])
        return best[0] if best[1] > 120 and best[1] - min(rr, gg, bb) > 80 else "-"

    try:
        ipcs.append(Ipc(win, timeout=10))
        helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, f"--input-ipc-server={socks[0]}",
                             *[str(c) for c in clips]], env))
        wait_for(lambda: len(tile_rects(w)[2]) == 1, 20)
        helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--config", cfg,
                             f"--input-ipc-server={socks[1]}", *[str(x) for x in pics]], env))
        wait_for(lambda: len(tile_rects(w)[2]) == 2, 20)
        own = [Ipc(sk, timeout=10) for sk in socks]
        ipcs.extend(own)
        wait_for(lambda: (own[0].get("time-pos") or -1) > 0.5, 20)
        wait_for(lambda: has_focus(drv, w), 10)
        rects = tile_rects(w)[2]
        wait_for(lambda: colour(rects[1]) == "R", 5)
        hover(rects[0])
        wait_for(lambda: row() is not None, 3)
        got = row()
        parts = strip(1)
        check("tilebuttons: the pointer over the video tile shows info, big, maximize, close at its top and previous, "
              "back, pause, forward, next, the band, the sound along its bottom",
              list(got[1] if got else {}) == ["info", "big", "maximize", "close"] and list(parts or {})
              == ["prev", "back", "pause", "forward", "next", "band", "sound"], (got, parts))
        ok1 = press("pause", 0)
        paused = wait_for(lambda: own[0].get("pause") is True, 2)
        ok2 = press("pause", 0)
        played = wait_for(lambda: own[0].get("pause") is False, 2)
        check("tilebuttons: pause pauses the video and plays it again",
              ok1 and ok2 and paused and played, (ok1, ok2, own[0].get("pause")))
        ok = press("next", 0)
        nxt = wait_for(lambda: own[0].get("playlist-pos") == 1, 3)
        check("tilebuttons: next goes to the list's second clip", ok and nxt, own[0].get("playlist-pos"))
        ok = press("sound", 0)
        muted = wait_for(lambda: own[0].get("mute") is True, 2)
        check('tilebuttons: sound under tile_sound = "all" mutes the tile', ok and muted, own[0].get("mute"))
        # T-387 (D-372): the core's own arrows, mpv's 5 s each way on --no-config's input.conf
        t0 = own[0].get("time-pos") or 0.0
        ok1 = press("forward", 0)
        on = wait_for(lambda: (own[0].get("time-pos") or 0.0) >= t0 + 4.0, 2)
        t1 = own[0].get("time-pos") or 0.0
        ok2 = press("back", 0)
        off = wait_for(lambda: (own[0].get("time-pos") or 99.0) <= t1 - 3.0, 2)
        check("tilebuttons: forward moves the video on by mpv's 5 s and back takes it back (the core's own arrows)",
              ok1 and on and ok2 and off, (ok1, ok2, t0, t1, own[0].get("time-pos")))
        # off the row (a row under a resting pointer stays, T-447, D-397), the pointer then still
        n0 = len(w.out)
        hover(rects[0])
        hid = wait_for(lambda: "blik: tile buttons hidden" in w.out[n0:], 3.5)
        check("tilebuttons: the row hides 2 s after the pointer stops off it", hid and own[0].get("pause") is False,
              (hid, own[0].get("pause")))
        hover(rects[1])
        wait_for(lambda: row() is not None and row()[0] != got[0], 3)
        got2 = row()
        names = list(got2[1]) if got2 else []
        parts = strip(2)
        check("tilebuttons: the picture tile's row has the grid first, no sound; previous, pause and next are on its "
              "strip with the band (T-483)",
              names == ["grid", "info", "big", "maximize", "close"]
              and list(parts or {}) == ["prev", "pause", "next", "band", "secs"], (got2, parts))
        ok = press("next", 1)
        green = wait_for(lambda: colour(rects[1]) == "G", 3)
        check("tilebuttons: next on the picture tile shows the next picture", ok and green, colour(rects[1]))
        ok = press("pause", 1)
        blue = wait_for(lambda: colour(rects[1]) == "B", 4)
        ok2 = press("pause", 1)
        check("tilebuttons: pause on a picture tile starts the slideshow (the next picture comes by itself)",
              ok and blue and ok2, colour(rects[1]))
        before = colour(rects[1])
        ok = press("grid", 1)
        gridded = wait_for(lambda: colour(rects[1]) != before, 3)
        ok2 = press("grid", 1)
        back = wait_for(lambda: colour(rects[1]) == before, 3)
        check("tilebuttons: grid shows the tile's list as a grid, and back", ok and gridded and ok2 and back,
              colour(rects[1]))
        n0 = len(w.out)
        ok = press("maximize", 1)
        filled = wait_for(lambda: "blik: tile fill on" in w.out[n0:], 2)
        ok2 = press("maximize", 1)
        unfilled = wait_for(lambda: "blik: tile fill off" in w.out[n0:], 2)
        check("tilebuttons: maximize fills the window with the tile, and back", ok and filled and ok2 and unfilled,
              w.out[n0:][-4:])
        n0 = len(w.out)
        ok = press("big", 1)
        # alt+b's swap (D-275): the focused tile and the big place's change places
        big = wait_for(lambda: "blik: tile 2 to place 1 (tile 1 to place 2)" in w.out[n0:], 2)
        check("tilebuttons: big gives the picture tile the first place, as alt+b", ok and big,
              w.lines("blik: tile 2 to place "))
        # T-390 (D-374): a row too wide for its tile, the rest in the more list
        added = [ipcs[0].cmd("blik", "button_add", f"c{k}", "tile", "U+E3D4", f"Ctl {k}", f"ctl c{k}").get("error")
                 for k in range(1, 13)]
        # the two tiles stand one over the other then, each 516 wide: too narrow for sixteen icons (about 37 each)
        # or words (a build without chrome-icons), wide enough (480) for back and forward to stay on the strip
        resized(drv, w, 520, 700)
        n0 = len(w.out)
        ok = press("more", 1)
        opened = wait_for(lambda: any(x.endswith(" more open") for x in w.out[n0:]), 2)
        got = row()
        names = list(got[1]) if got else []
        hidden_line = next((x for x in reversed(w.out) if re.match(r"blik: tile \d+ hidden ", x)), "")
        hidden_names = hidden_line.split(" hidden ", 1)[1].split(",") if hidden_line else []
        blik_row = ["info", "big", "maximize", "close"]
        ctl_shown = [x for x in names if x.startswith("ctl:")]
        ordered = (names[:1] == ["more"] and names[-len(blik_row):] == blik_row
                   and ctl_shown == [f"ctl:c{k}" for k in range(1, len(ctl_shown) + 1)]
                   and 0 < len(ctl_shown) < 12
                   and hidden_names == [f"ctl:c{k}" for k in range(len(ctl_shown) + 1, 13)])
        check("tilebuttons: a row too wide keeps blik's buttons, the controller's first-added after them and a more "
              "button first; the list holds the rest in add order", all(a == "success" for a in added) and ok
              and opened and ordered and hidden_names, (added, names, hidden_line, tile_rects(w)[2]))
        list_line = next((x for x in reversed(w.out) if re.match(r"blik: tile \d+ list ", x)), "")
        lines = {}
        for part in (list_line.split(" list ", 1)[1].split("; ") if list_line else []):
            name, at = part.split(" at ")
            lines[name] = tuple(int(float(v)) for v in at.split(","))
        target = "ctl:c12"
        clicked = False
        if target in lines:
            wx, wy, _, _ = window_rect(drv, w.proc.pid)
            lx, ly, lw, lh = lines[target]
            gap = 0.65 - (time.monotonic() - last_click[0])
            if gap > 0:
                hold(gap, "measured: clicks 0.65 s apart, egui takes two within 0.3 s for a double")
            for dx in (0, 1):
                n1 = len(w.out)
                ptr.move_to(wx + lx + lw // 2 + dx, wy + ly + lh // 2)
                frames_after(w, n1, 1, 1.0)
            if not has_focus(drv, w):
                raise RuntimeError("tilebuttons: blik is not focused - the list's line not clicked")
            ptr.click("left")
            last_click[0] = time.monotonic()
            msg = ["ctl", target.split(":", 1)[1]]

            def sent():
                with own[0].lock:
                    return msg in [e.get("args") for _, e in own[0].timed if e.get("event") == "client-message"]
            clicked = wait_for(sent, 2)
        via = any(x.endswith(f" button {target} (more)") for x in w.out[n0:])
        check("tilebuttons: a click on a line of the more list sends that button's message on the tile's socket",
              clicked and via, (target, list_line, w.out[n0:][-6:]))
        # T-395 (D-377): `keep` holds a controller button in the row on a narrow tile, after blik's own
        # (the `i` info button first) went to the list; a 4th kept one is refused (c9 .. c12 go first, so the
        # 12-button limit cannot be what refuses it)
        gone = [ipcs[0].cmd("blik", "button_remove", f"c{k}").get("error") for k in range(9, 13)]
        kept_add = [ipcs[0].cmd("blik", "button_add", f"k{k}", "tile", "U+E4D0", f"Kept {k}", f"ctl k{k}",
                                "keep").get("error") for k in (1, 2, 3, 4)]
        removed = ipcs[0].cmd("blik", "button_remove", "k3").get("error")
        if not has_focus(drv, w):
            raise RuntimeError("tilebuttons: blik is not focused - Escape not sent")
        kb.tap("Escape")  # the more list closes
        # blik prints a row line only when the row changes (row_logged): a row still shown through the resize
        # prints its new line before the hover, so the read starts before the resize (testpc, 0.6.131)
        n0 = len(w.out)
        # 220 px: a tile row of room for 6, under more + 2 kept + blik's 4 (words are wider: 5)
        resized(drv, w, 224, 700)
        wait_for(lambda: len(tile_rects(w)[2]) >= 2 and max(r[2] for r in tile_rects(w)[2]) <= 224, 3)
        hover(tile_rects(w)[2][1])  # a frame after each move (hover)
        wait_for(lambda: any(row_pat.match(x) for x in w.out[n0:]), 2)
        # the last row line since the resize: the row as the 220 px tile draws it (it may hide again before this
        # read; a later show prints it again)
        m = next((row_pat.match(x) for x in reversed(w.out[n0:]) if row_pat.match(x)), None)
        names = [part.split(" at ")[0] for part in m.group(2).split("; ")] if m else []
        hidden_line = next((x for x in reversed(w.out) if re.match(r"blik: tile \d+ hidden ", x)), "")
        hidden_names = hidden_line.split(" hidden ", 1)[1].split(",") if hidden_line else []
        check("tilebuttons: two kept controller buttons stay first on a 220 px tile while blik's info goes to the "
              "list; a 4th kept one is refused",
              gone == ["success"] * 4 and kept_add[:3] == ["success"] * 3 and kept_add[3] not in (None, "success")
              and removed == "success" and names[:3] == ["more", "ctl:k1", "ctl:k2"] and "info" in hidden_names,
              (gone, kept_add, removed, names, hidden_line))
        ok = press("close", 1)
        closed = wait_for(lambda: len(tile_rects(w)[2]) == 1, 3)
        check("tilebuttons: close closes the tile", ok and closed, tile_rects(w)[2])
    finally:
        for ip in ipcs:
            ip.close()
        w.stop()
        for h in helpers:
            h.stop()


def volume_bar_check(name, w, own, tap, slider, scroll):
    """T-524 (D-435): with the strip away and the pointer at rest over the picture, a wheel notch, then the key 9,
    raises the strip's slider without a second bar of mpv's; it goes again; a volume set over the socket raises none."""
    def once(turn):
        was, n0, t0 = own.get("volume"), len(w.out), time.monotonic()
        turn()
        up = wait_for(lambda: any(" slider at " in x for x in w.out[n0:]), 1.5)
        moved_ = wait_for(lambda: own.get("volume") != was, 1.5)
        gone = wait_for(lambda: slider(w) is None, 3.5)
        return bool(up), moved_, gone, round(time.monotonic() - t0, 1)

    wait_for(lambda: next((x for x in reversed(w.out) if " strip " in x), "").endswith("strip hidden"), 4)
    wheel, key = once(scroll), once(lambda: tap("9"))
    n0 = len(w.out)
    own.cmd("set_property", "volume", 60)
    quiet = wait_for(lambda: own.get("volume") == 60, 1.5) and never(
        lambda: any(" slider at " in x for x in w.out[n0:]), 0.5, "measured: a slider comes within 0.1 s of its key")
    # 0: mpv shows its text though nothing changes, so the slider comes too
    own.cmd("set_property", "volume", 0)
    wait_for(lambda: own.get("volume") == 0, 1.5)
    n0 = len(w.out)
    tap("9")
    floor = wait_for(lambda: any(" slider at " in x for x in w.out[n0:]), 1.5)
    own.cmd("set_property", "volume", 100)
    check(f"{name}: a wheel notch over the picture and the key 9 raise the volume's slider for 2 s, at 0 too; a volume set "
          "over the socket raises none, and mpv draws no bar of its own (T-524)",
          all(x[0] and x[1] and x[2] and 1.8 <= x[3] <= 3.4 for x in (wheel, key)) and quiet and floor
          and own.get("osd-bar") is False, (wheel, key, quiet, floor, own.get("osd-bar")))


def t369_part(rig, kb, ptr):
    """T-369 (D-394, D-396, DESIGN 40.10): a tile's own controls. The tile's core is bare (osc off though the folder's
    mpv.conf says `osc=yes`, no uosc though the window's profile appends it), and a config with the retired
    `tile_ui` starts and says what a tile has instead (T-477). The pointer over the tile shows blik's strip along
    its bottom (T-479: previous, back, pause, forward, next, the band, the sound): a press at 3/4 of the band seeks there; the pointer on the sound raises its slider (T-480),
    a press at 3/10 of its track sets 30, a wheel notch up makes it 35; a click on the sound mutes the tile you
    hear and a second unmutes it (T-488, under the default `tile_sound`); the row sits 8 px from the tile's edge
    without the strip's buttons; the strip hides with the row once the pointer leaves it; a wheel notch or 9 raises
    the slider for 2 s (T-524); then a quarter-pixel
    motion wakes nothing (T-448, T-487: no outline, no strip or row, no `mouse` to mpv), a 5 px move all of them; a
    440 px window's tile sends back and forward to the more list."""
    drv = rig.driver_env()
    folder = SCRATCH / "t369"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = [folder / f"v{i + 1}.mkv" for i in range(2)]
    for c in clips:
        sound_clip(c, "1280x720")
    last_click = [0.0]
    # a script the profile appends: a bare core loads none
    relay = folder / "t369.lua"
    relay.write_text('mp.register_script_message("send", function() end)\n')

    def gap():
        wait = 0.65 - (time.monotonic() - last_click[0])
        if wait > 0:
            hold(wait, "measured: clicks 0.65 s apart, egui takes two within 0.3 s for a double")

    def start(name, mpv_conf, video="", log=None):
        """A tiles window (more `[video]` lines in `video`, the folder's mpv.conf `mpv_conf`, profile t369) and one
        helper tile on the two clips, its core's log in `log`: (window, the tile's socket, the helpers)."""
        mpv = folder / f"mpv-{name}"
        mpv.mkdir()
        (mpv / "mpv.conf").write_text(mpv_conf)
        # T-488: the default `tile_sound` ("focused"), where the sound button once did nothing
        cfg = str(config(f"t369-{name}", f'\n[video]\nat_end = "stay"\n{video}'))
        win, sock = folder / f"{name}-w.sock", folder / f"{name}-t.sock"
        env = rig.env_for(f"blik-video-t369-{name}", fresh=True)
        w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--mpv-config={mpv}", "--mpv-profile=t369",
                  f"--input-ipc-server={win}"], env)
        Ipc(win, timeout=10).close()
        h = Proc([str(BLIK), f"--tile-into={win}", "--config", cfg, f"--input-ipc-server={sock}",
                  *([f"--log-file={log}"] if log else []), *[str(c) for c in clips]], env)
        wait_for(lambda: len(tile_rects(w)[2]) == 1, 20)
        own = Ipc(sock, timeout=10)
        wait_for(lambda: (own.get("time-pos") or -1) > 0.5, 20)
        wait_for(lambda: has_focus(drv, w), 10)
        return w, own, h

    def move(w, x, y):
        """The pointer to window point (x, y), twice a pixel apart (egui and uosc wake on motion), a frame after
        each."""
        if not has_focus(drv, w):
            raise RuntimeError("t369: blik is not focused - move not sent")
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        for dx in (0, 1):
            n0 = len(w.out)
            ptr.move_to(int(wx + x) + dx, int(wy + y))
            frames_after(w, n0, 1, 1.0)

    def click(w):
        if not has_focus(drv, w):
            raise RuntimeError("t369: blik is not focused - click not sent")
        gap()
        ptr.click("left")
        last_click[0] = time.monotonic()

    strip_pat = re.compile(r"blik: tile (\d+) strip (.*)$")
    slider_pat = re.compile(r"blik: tile \d+ slider at ([\d.,]+)$")

    def strip(w):
        """The last strip line: {name: (x, y, w, h)} in pixels (its buttons, `band`, `sound`), or None after a
        hide."""
        for x in reversed(w.out):
            if x == "blik: tile strip hidden":
                return None
            m = strip_pat.match(x)
            if m:
                got = {}
                for part in m.group(2).split("; "):
                    name, _, at = part.partition(" at ")
                    got[name] = tuple(int(float(v)) for v in at.split(","))
                return got
        return None

    def slider(w):
        """The raised slider's column (x, y, w, h), or None while it is down."""
        for x in reversed(w.out):
            if x == "blik: tile slider hidden":
                return None
            m = slider_pat.match(x)
            if m:
                return tuple(int(float(v)) for v in m.group(1).split(","))
        return None

    conf = f"osc=yes\n[t369]\nscripts-append={relay}\n"
    if UOSC.is_dir():
        conf += f"scripts-append={UOSC}\n"
    core_log = folder / "core.log"
    w, own, h = start("blik", conf, 'tile_outline_secs = 1\ntile_ui = "uosc"\n', core_log)
    try:
        osc = own.get("osc")
        to_relay = own.cmd("script-message-to", "t369", "send", "info").get("error")
        to_uosc = own.cmd("script-message-to", "uosc", "t369-probe").get("error")
        check("t369: a tile's core is bare: osc off though mpv.conf says osc=yes, none of the scripts the profile appends "
              "(the relay, uosc)",
              osc is False and to_relay != "success" and (to_uosc != "success" or not UOSC.is_dir()),
              (osc, to_relay, to_uosc))
        said = [x for x in w.out if "tile_ui is no longer read" in x]
        check("t369: a config with the retired tile_ui starts and says what a tile has instead (T-477)",
              any("blik's own strip" in x for x in said), said or w.out[:4])
        r = tile_rects(w)[2][0]
        move(w, r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
        wait_for(lambda: strip(w) is not None, 3)
        got = strip(w) or {}
        bottom, right = r[1] + r[3], r[0] + r[2]
        none = (0, 0, 0, 0)
        band, sound, nxt = got.get("band", none), got.get("sound", none), got.get("next", none)
        check("t369: the pointer over the tile shows the strip along its bottom: previous, back, pause, forward, next, "
              "the band, the sound at its right end (T-479)",
              list(got) == ["prev", "back", "pause", "forward", "next", "band", "sound"]
              and all(abs(v[1] + v[3] - bottom) <= 1 for v in got.values())
              and abs(got["prev"][0] - r[0]) <= 1 and abs(sound[0] + sound[2] - right) <= 1
              and abs(band[0] - (nxt[0] + nxt[2])) <= 1 and abs(band[0] + band[2] - sound[0]) <= 1, (got, r))
        # a press at 3/4 of the band: the core goes there (a keyframe away at most, the clip's 2 s GOP)
        dur = own.get("duration") or 0.0
        n0 = len(w.out)
        move(w, band[0] + band[2] * 0.75, band[1] + band[3] * 0.5)
        click(w)
        sought = wait_for(lambda: any(re.match(r"blik: tile \d+ seek ", x) for x in w.out[n0:]), 2)
        there = wait_for(lambda: abs((own.get("time-pos") or 0.0) - dur * 0.75) < 2.5, 3)
        check("t369: a press at 3/4 of the band seeks the tile to 3/4 of its clip", dur > 0 and sought and there,
              (dur, own.get("time-pos"), w.out[n0:][-3:]))
        # T-480: the pointer on the sound raises the slider over it, under the row's place; a press at 3/10 of its
        # track (20 px under the column's top to 8 px over its bottom, timeline.rs) sets 30, a wheel notch up 35
        move(w, sound[0] + sound[2] * 0.5, sound[1] + sound[3] * 0.5)
        up = wait_for(lambda: slider(w) is not None, 2)
        col = slider(w) or none
        top, low = col[1] + 20, col[1] + col[3] - 8
        move(w, col[0] + col[2] * 0.5, low - (low - top) * 0.3)
        click(w)
        thirty = wait_for(lambda: abs((own.get("volume") or -1) - 30) <= 1, 2)
        v30 = own.get("volume")
        ptr.scroll(-1)
        five_more = wait_for(lambda: v30 is not None and abs((own.get("volume") or -1) - (v30 + 5)) <= 0.5, 2)
        check("t369: the pointer on the sound raises its slider over it, under the row; a press at 3/10 of its track "
              "sets 30, a wheel notch up adds 5 (T-480)",
              up and abs(col[1] + col[3] - sound[1]) <= 1 and abs(col[0] - sound[0]) <= 1 and col[1] >= r[1] + 43
              and thirty and five_more, (col, sound, r, v30, own.get("volume")))
        # T-488 (D-406): a click on the sound mutes the tile that has the sound (the focused one under the
        # default `tile_sound`), a second unmutes it
        move(w, sound[0] + sound[2] * 0.5, sound[1] + sound[3] * 0.5)
        heard = own.get("mute")
        click(w)
        muted = wait_for(lambda: own.get("mute") is True, 2)
        click(w)
        unmuted = wait_for(lambda: own.get("mute") is False, 2)
        check("t369: a click on the strip's sound mutes the tile you hear, a second unmutes it (T-488)",
              heard is False and muted and unmuted, (heard, own.get("mute"), w.out[-3:]))
        # the row: 8 px from the tile's right edge, and none of the strip's buttons
        move(w, r[0] + r[2] * 0.5, r[1] + r[3] * 0.4)
        rows = [x for x in w.out if re.match(r"blik: tile \d+ buttons ", x)]
        close = re.search(r"close at ([\d.]+),[\d.]+,([\d.]+),", rows[-1]) if rows else None
        right_end = float(close.group(1)) + float(close.group(2)) if close else 0.0
        row_names = [p.partition(" at ")[0] for p in rows[-1].split(" buttons ", 1)[1].split("; ")] if rows else []
        check("t369: the row's last button ends 8 px from the tile's edge on a bare tile, the strip's buttons not in "
              "it (T-479)", close is not None and abs(right - right_end - 8) <= 2
              and not {"prev", "back", "pause", "forward", "next", "sound"} & set(row_names), (rows[-1:], r))
        n0 = len(w.out)
        hid = wait_for(lambda: "blik: tile strip hidden" in w.out[n0:], 3.5)
        check("t369: the strip hides with the row once the pointer stays off it", hid, w.out[n0:][-4:])
        volume_bar_check("t369", w, own, kb.tap, slider, lambda: ptr.scroll(1))
        # a seek by key raises the strip alone, as on a single video
        wait_for(lambda: strip(w) is None, 4)
        n0 = len(w.out)
        kb.tap("Right")
        came = wait_for(lambda: strip(w) is not None, 2)
        alone = slider(w) is None
        gone = wait_for(lambda: strip(w) is None, 4)
        check("t369: a seek by key shows the tile's strip for 2 s, without the slider (T-524)", came and alone and gone,
              w.out[n0:][-4:])

        # T-487 (T-448): a motion inside the pixel the pointer is on wakes nothing; sway drops a motion that goes
        # nowhere, so only a sub-pixel step (bench_kit 0.4.1's nudge) reaches blik. The 5 px move after it is the
        # proof that each of the three would have been seen
        def woke(out):
            return [x for x in out if x == "blik: tile outline shown" or re.match(r"blik: tile \d+ (strip|buttons) ", x)]

        def mouse_said():
            return [x for x in core_log.read_text(errors="replace").splitlines() if "Run command: mouse," in x]

        dark = wait_for(lambda: next((x for x in reversed(w.out) if x.startswith("blik: tile outline ")), "")
                        == "blik: tile outline hidden", 3)
        n0, m0 = len(w.out), len(mouse_said())
        ptr.nudge(0.25, 0)
        drew = frames_after(w, n0, 5, 2.0)
        slept, quiet = woke(w.out[n0:]), len(mouse_said()) - m0
        n1 = len(w.out)
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        ptr.move_to(int(wx + r[0] + r[2] * 0.5) + 6, int(wy + r[1] + r[3] * 0.4))
        up = wait_for(lambda: "blik: tile outline shown" in w.out[n1:]
                      and any(re.match(r"blik: tile \d+ strip ", x) for x in w.out[n1:])
                      and len(mouse_said()) > m0, 3)
        check("t369: a quarter-pixel motion wakes no outline, no strip, no row and sends mpv no mouse; a 5 px move does "
              "all of it (T-487)", dark and drew and not slept and quiet == 0 and up,
              (dark, drew, slept, quiet, len(mouse_said()) - m0, w.out[n1:][-4:]))
        # R2-3: a tile under 480 px keeps previous, pause and next on its strip; back and forward wait in the
        # row's more list
        resized(drv, w, 440, 400)
        wait_for(lambda: tile_rects(w)[2] and tile_rects(w)[2][0][2] < 480, 3)
        r = tile_rects(w)[2][0]
        n0 = len(w.out)
        move(w, r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
        wait_for(lambda: any(strip_pat.match(x) for x in w.out[n0:])
                 and any(re.match(r"blik: tile \d+ hidden ", x) for x in w.out[n0:]), 3)
        got = strip(w) or {}
        hidden = next((x.split(" hidden ", 1)[1] for x in reversed(w.out[n0:])
                       if re.match(r"blik: tile \d+ hidden ", x)), "")
        check("t369: a tile under 480 px keeps previous, pause and next on its strip, back and forward in the row's "
              "more list (R2-3)", r[2] < 480 and list(got)[:3] == ["prev", "pause", "next"]
              and hidden.split(",") == ["back", "forward"], (r, list(got), hidden))
    finally:
        own.close()
        w.stop()
        h.stop()


def single_part(rig, kb, ptr):
    """T-495 (D-415, DESIGN 44.4): a single video's own strip. Under `[video] single_ui = "uosc"` the pointer at
    the bottom draws no strip of blik's and the folder's mpv.conf keeps its osc. A config that does not name the
    setting gets "blik" (D-419), and a start with scripts in the folder or profile says once that they do not run
    (T-504), not when the config names it. Under "blik" the core is bare (osc off though mpv.conf says yes, the profile's script not loaded) and the strip comes as the pointer nears
    the bottom: its parts in order, 32 px high, the band between next and the sound; the marks are the clip's two later
    chapters; the plate names the chapter under the pointer; a press at 3/4 of the band seeks there and none of it
    reaches mpv (`MBTN_LEFT` bound to a title), while a press on the picture does; the sound's slider sets 30, a wheel
    notch 35, a click mutes; pause, forward, next and fullscreen do what their keys do; the strip hides 2 s after the
    pointer stops, and a seek by key shows it with the pointer at rest; `>` on the folder's last video puts up the
    end-of-folder card (0.6.146 drew none over a video). A view tile's video has the same strip, 24 px high, without
    fullscreen, and its row leaves those buttons out."""
    drv = rig.driver_env()
    folder = SCRATCH / "single"
    shutil.rmtree(folder, ignore_errors=True)
    show = folder / "show"
    show.mkdir(parents=True)
    plain = folder / "plain.mkv"
    sound_clip(plain, "1280x720")
    meta = folder / "chapters.txt"
    meta.write_text(";FFMETADATA1\n" + "".join(
        f"[CHAPTER]\nTIMEBASE=1/1\nSTART={a}\nEND={b}\ntitle={name}\n"
        for a, b, name in ((0, 10, "Start"), (10, 25, "Middle"), (25, 40, "Finish"))))
    clips = [show / "v1.mkv", show / "v2.mkv"]
    srt, other = folder / "in.srt", show / "other.srt"
    for k, p in enumerate((srt, other)):
        p.write_text(f"1\n00:00:00,000 --> 00:00:40,000\nline {k}\n")
    # red, green and blue, a chapter each: the frame in the plate tells its place
    colours = folder / "colours.mkv"
    cached_clip(colours, ["ffmpeg", "-v", "error", "-nostdin", "-y", *(
        a for c, d in (("0xc02020", 10), ("0x20c020", 15), ("0x2020c0", 15))
        for a in ("-f", "lavfi", "-i", f"color=c={c}:s=1280x720:r=30:d={d}")),
        "-f", "lavfi", "-i", "sine=frequency=440:duration=40", "-filter_complex", "[0][1][2]concat=n=3[v]", "-map", "[v]",
        "-map", "3:a", "-g", "30", "-c:v", "libx264", "-preset", "veryfast", "-c:a", "aac"])
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-i", str(colours), "-i", str(meta), "-i", str(srt),
                    "-map", "0:v", "-map", "0:a", "-map", "0:a", "-map", "2:s", "-map_metadata", "1", "-map_chapters", "1",
                    "-c", "copy", "-metadata:s:a:0", "language=eng", "-metadata:s:a:1", "language=cze",
                    "-disposition:s:0", "0", str(clips[0])], check=True, stdin=subprocess.DEVNULL)
    os.link(plain, clips[1])
    from PIL import Image  # noqa: PLC0415
    photo = folder / "z.png"
    Image.new("RGB", (640, 400), (60, 120, 180)).save(photo)
    relay = folder / "single.lua"
    relay.write_text('mp.register_script_message("send", function() end)\n')
    mpv = folder / "mpv"
    mpv.mkdir()
    (mpv / "mpv.conf").write_text(f"osc=yes\n[single]\nscripts-append={relay}\n")
    (mpv / "input.conf").write_text("MBTN_LEFT set title pressed\nMBTN_RIGHT set title right\n")
    none = (0, 0, 0, 0)

    def start(name, video, *args):
        """A window with more `[video]` lines in `video`: (window, its socket)."""
        cfg = str(config(f"single-{name}", f'\n[video]\nat_end = "stay"\n{video}'))
        sock = folder / f"{name}.sock"
        w = Proc([str(BLIK), "--verbose", "--config", cfg, f"--mpv-config={mpv}", "--mpv-profile=single",
                  f"--input-ipc-server={sock}", *args], rig.env_for(f"blik-video-single-{name}", fresh=True))
        own = Ipc(sock, timeout=10)
        return w, own

    def playing(own):
        return wait_for(lambda: (own.get("time-pos") or -1) > 0.3, 20)

    def move(w, x, y):
        """The pointer to window point (x, y), twice a pixel apart, a frame after each."""
        if not has_focus(drv, w):
            raise RuntimeError("single: blik is not focused - move not sent")
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        for dx in (0, 1):
            n0 = len(w.out)
            ptr.move_to(int(wx + x) + dx, int(wy + y))
            frames_after(w, n0, 1, 1.0)

    def click(w):
        if not has_focus(drv, w):
            raise RuntimeError("single: blik is not focused - click not sent")
        # no gap between clicks: a strip button takes the second of a double click as one more click
        n0 = len(w.out)
        ptr.click("left")
        frames_after(w, n0, 1, 1.0)

    def tap(w, key):
        if not has_focus(drv, w):
            raise RuntimeError(f"single: blik is not focused - {key} not sent")
        kb.tap(key)

    def strip(w):
        """The strip as last drawn, {part: (x, y, w, h)}, or None while it is hidden."""
        for x in reversed(w.out):
            if x == "blik: video strip hidden":
                return None
            if x.startswith("blik: video strip at "):
                parts = (p.split(" at ") for p in x.removeprefix("blik: video ").split("; ") if " at " in p)
                return {name: tuple(int(v) for v in at.split(",")) for name, at in parts}
        return None

    def raised(w):
        """The raised slider's line, or None while it is down."""
        last = next((x for x in reversed(w.out) if x.startswith("blik: video strip slider ")), "")
        return last if " slider at " in last else None

    def middle(at, along=0.5):
        return at[0] + at[2] * along, at[1] + at[3] * 0.5

    def says(w, n0, start_):
        return next((x for x in w.out[n0:] if x.startswith(start_)), None)

    def show_strip(w):
        """The strip up, with the pointer near the window's bottom."""
        _, _, ww, wh = window_rect(drv, w.proc.pid)
        move(w, ww * 0.5, wh - 60)
        wait_for(lambda: strip(w), 3)
        return strip(w) or {}

    def listed(w):
        """The open list as last drawn: (name, its rect, its first drawn line's number and rect, how many, the one on)."""
        for x in reversed(w.out):
            if x == "blik: video strip list closed":
                return None
            m = re.match(r"blik: video strip list ([\w ]+) at ([\d,]+); (?:line (\d+) at ([\d,]+); )?lines (\d+); on (\S+)", x)
            if m:
                rect = lambda s: tuple(int(v) for v in s.split(",")) if s else none  # noqa: E731
                return m[1], rect(m[2]), int(m[3] or 0), rect(m[4]), int(m[5]), m[6]
        return None

    def open_list(w, part, name):
        """A click on the strip's `part`: the list it opened."""
        got = show_strip(w)
        move(w, *middle(got.get(part, none)))
        click(w)
        wait_for(lambda: (listed(w) or ("",))[0] == name, 2)
        return listed(w) or ("", none, 0, none, 0, "")

    def pick(w, ls, k):
        """A click on line `k` of the list `ls`."""
        _, _, first, r, _, _ = ls
        move(w, r[0] + r[2] * 0.4, r[1] + (k - first) * r[3] + r[3] * 0.5)
        click(w)

    def menu(w, own):
        """T-507: a right click on the video opens blik's menu; mpv hears neither it nor the click that closes it."""
        own.cmd("set_property", "title", "untouched")
        _, _, ww, wh = window_rect(drv, w.proc.pid)
        places = lambda n0: next((dict(p.rsplit(" at ", 1) for p in x.split(": ", 2)[2].split("; "))  # noqa: E731
                                  for x in reversed(w.out[n0:]) if x.startswith("blik: menu at ")), {})
        move(w, ww * 0.3, wh * 0.3)
        n0 = len(w.out)
        ptr.click("right")
        wait_for(lambda: places(n0), 2)
        got = list(places(n0))
        want = ["Next", "Previous", "Select", "Move to", "Copy to", "Video tools...", "Open with...", "Show info", "Move to trash"]
        check("single: a right click on the video opens blik's menu, with the video's tools and no picture's edits (T-507)",
              got == want, (got, w.out[n0:][-3:]))
        n0 = len(w.out)
        move(w, ww * 0.8, wh * 0.2)
        click(w)
        check("single: a click beside it closes it; mpv heard neither button",
              wait_for(lambda: says(w, n0, "blik: menu closed"), 2) and own.get("title") == "untouched", own.get("title"))
        move(w, ww * 0.3, wh * 0.3)
        n0 = len(w.out)
        ptr.click("right")
        at = wait_for(lambda: places(n0).get("Video tools..."), 2)
        frames_after(w, len(w.out), 2, 0.5)
        x, y, mw, mh = map(int, (at or "0,0,0,0").split(","))
        move(w, x + mw / 2, y + mh / 2)
        click(w)
        check("single: its Video tools... opens them", wait_for(lambda: says(w, n0, "blik: video tools chooser up"), 2), w.out[n0:][-3:])
        tap(w, "Escape")

    def lists(w, own):
        """T-496: each list over its button, and what a line does."""
        own.cmd("set_property", "title", "untouched")
        ls = open_list(w, "audio", "audio")
        at = (strip(w) or {}).get("audio", none)
        pick(w, ls, 2)
        aid = wait_for(lambda: own.get("aid") == 2, 2)
        check("single: the audio list stands over its button: off, the two tracks, a file; a click on the second plays it",
              ls[4] == 4 and ls[5] == "1" and ls[1][1] + ls[1][3] <= at[1] and abs(ls[1][0] + ls[1][2] - at[0] - at[2]) <= 2
              and aid and listed(w) is None, (ls, at, own.get("aid")))
        ls = open_list(w, "subs", "subtitles")
        tap(w, "Down")
        tap(w, "Return")
        sid = wait_for(lambda: own.get("sid") == 1, 2)
        check("single: the subtitle list starts on off; Down and Enter show the track", ls[4] == 3 and ls[5] == "0" and sid,
              (ls, own.get("sid")))
        ls = open_list(w, "subs", "subtitles")
        n0 = len(w.out)
        pick(w, ls, 2)
        ready = wait_for(lambda: "blik: dialog path line ready" in w.out[n0:], 3)
        suite_waits.drawing_stopped(w, 0.2, 2)
        # the path line is the video's folder; only the subtitle file is listed there
        kb.tap("Return")
        kb.tap("Down")
        kb.tap("Return")
        sid = wait_for(lambda: own.get("sid") == 2, 3)
        check("single: load a file ... opens the file dialog on the subtitle files beside the video, and the one picked shows", ready and sid,
              (own.get("sid"), [x for x in w.out[n0:] if "dialog" in x][-3:]))
        ls = open_list(w, "more", "more")
        pick(w, ls, 0)
        chap = wait_for(lambda: (listed(w) or ("",))[0] == "chapters", 2)
        on_now, own_chapter = (listed(w) or ("",) * 6)[5], str(own.get("chapter"))
        for c in "fini":
            tap(w, c)
        one = wait_for(lambda: (listed(w) or ("", 0, 0, 0, 0))[4] == 1, 2)
        tap(w, "Return")
        there = wait_for(lambda: own.get("chapter") == 2, 2)
        check("single: more has the chapters, the keys' line on the one that plays; letters filter them, Enter goes to the "
              "one left", chap and on_now == own_chapter and one and there,
              (own.get("chapter"), ls))
        ls = open_list(w, "list", "files")
        _, _, ww, wh = window_rect(drv, w.proc.pid)
        move(w, ww * 0.3, wh * 0.3)
        click(w)
        closed = wait_for(lambda: listed(w) is None, 2)
        check("single: the files' list has the folder's two on the shown one; a press outside closes it, and none of all "
              "these presses reached mpv", ls[4] == 2 and ls[5] == "0" and closed and own.get("title") == "untouched",
              (ls, own.get("title")))
        open_list(w, "list", "files")
        tap(w, "v")
        tap(w, "2")
        wait_for(lambda: (listed(w) or ("", 0, 0, 0, 0))[4] == 1, 2)
        tap(w, "Return")
        second = wait_for(lambda: str(own.get("path") or "").endswith("v2.mkv"), 3)
        shown = own.get("sub-visibility")
        tap(w, "shift+comma")
        check("single: letters filter the files and none is mpv's key; Enter plays the one left",
              second and shown is True and wait_for(lambda: str(own.get("path") or "").endswith("v1.mkv"), 3),
              (own.get("path"), shown))

    def rest(w, own):
        """T-497: the speed on the strip; the loops, the shuffle and the devices in more."""
        got = show_strip(w)
        move(w, *middle(got.get("speed", none)))
        ptr.scroll(-1)
        faster = wait_for(lambda: abs((own.get("speed") or 0) - 1.1) < 0.01, 2)
        click(w)
        check("single: a wheel notch up on 1x plays at 1.1x, a click goes back to 1x",
              faster and wait_for(lambda: own.get("speed") == 1, 2), own.get("speed"))
        ls = open_list(w, "more", "more")
        pick(w, ls, 4)
        on = wait_for(lambda: own.get("options/loop-file") not in (False, "no", None), 2)
        seen = own.get("options/loop-file")
        said = own.get("loop-file")
        again = open_list(w, "more", "more")
        pick(w, again, 4)
        off = wait_for(lambda: own.get("options/loop-file") in (False, "no"), 2)
        check("single: more ends with the chapters, video tracks, editions, devices, two loops and the shuffle; loop this "
              "file turns on, shows it, says it on the socket (T-610), and off", ls[4] == 7 and ls[5] == "-" and on
              and again[5] == "4" and off and said == "inf" and own.get("loop-file") is False,
              (on, seen, said, off, own.get("options/loop-file"), ls, again))
        ls = open_list(w, "more", "more")
        pick(w, ls, 3)
        devices = wait_for(lambda: (listed(w) or ("", 0, 0, 0, 0, "-"))[0] == "devices"
                           or (listed(w) or ("", 0, 0, 0, 0, "-"))[5] == "0", 3)
        now = listed(w)
        tap(w, "Escape")
        check("single: the audio devices, mpv's own choice on; Esc closes the list and nothing else",
              devices and bool(now) and now[4] >= 1 and wait_for(lambda: listed(w) is None, 2) and own.get("path"), now)

    # --- the config names nothing: the strip, and a word about the scripts; named: no word ---
    said = "blik: alert 1 mpv script does not run under blik's strip"
    for name, ui in (("unnamed", ""), ("named", 'single_ui = "blik"\n')):
        cfg = str(config(f"single-{name}", f'\n[video]\nat_end = "stay"\n{ui}'))
        w = Proc([str(BLIK), "--verbose", "--config", cfg, f"--mpv-config={mpv}", "--mpv-profile=single", str(clips[0])],
                 rig.env_for(f"blik-video-single-{name}", fresh=True))
        try:
            # the hint's place: the first video's line is the alert's, or mpv's keys
            up = wait_for(lambda w=w: [x for x in w.out if x.startswith(said) or x == "blik: video hint"], 20)
            check(f"single: single_ui {name}: the core leaves the profile's script out, and the first video "
                  f"{'says so' if name == 'unnamed' else 'says nothing of it'} (T-504)",
                  "blik: video strip leaves 1 mpv scripts out" in w.out
                  and bool(up) and up[0].startswith(said) == (name == "unnamed"), up or w.out[-3:])
        finally:
            w.stop()

    # --- mpv's own controls ---
    w, own = start("uosc", 'single_ui = "uosc"\n', str(clips[0]))
    try:
        playing(own)
        _, _, ww, wh = window_rect(drv, w.proc.pid)
        move(w, ww * 0.5, wh - 60)
        check("single: under single_ui = \"uosc\" the core keeps mpv.conf's osc and the profile's script, and blik draws no strip on a video",
              own.get("osc") is True
              and own.cmd("script-message-to", "single", "send").get("error") == "success"
              and not any("video strip" in x for x in w.out), (own.get("osc"), w.out[-3:]))
    finally:
        own.close()
        w.stop()

    # --- blik's strip ---
    w, own = start("blik", 'single_ui = "blik"\n', str(clips[0]))
    try:
        playing(own)
        check("single: under single_ui = \"blik\" the core is bare: no osc though mpv.conf says yes, no script of the profile",
              own.get("osc") is False and own.cmd("script-message-to", "single", "send").get("error") != "success",
              own.get("osc"))
        _, _, ww, wh = window_rect(drv, w.proc.pid)
        got = show_strip(w)
        band, sound = got.get("band", none), got.get("sound", none)
        wait_for(lambda: any(x.endswith("marks 2") for x in w.out), 3)
        check("single: the pointer near the bottom shows the strip: previous, back, pause, forward, next, the sound, "
              "fullscreen and the band between, 32 px high along the window's bottom, a mark per later chapter",
              list(got) == ["strip", "prev", "back", "pause", "forward", "next", "speed", "audio", "subs", "list", "more", "sound", "full", "band"]
              and all(v[1] + v[3] == wh and v[3] == 32 for v in got.values())
              and band[0] == 5 * 32 and band[0] + band[2] == got["speed"][0] and sound[0] == ww - 64
              and any(x.endswith("marks 2") for x in w.out), (got, ww, wh))
        # T-498: the frame of the place under the pointer; a sweep ends on the last place's
        def in_plate():
            """The middle of the plate's frame on the screen: r, g, b; None while it has none."""
            line = next((x for x in reversed(w.out) if x.startswith("blik: video strip plate ")), "")
            if ", frame at " not in line:
                return None
            fx, fy, fw, fh = (int(v) for v in line.rpartition(" ")[2].split(","))
            wx, wy, _, _ = window_rect(drv, w.proc.pid)
            got = pixels(drv, wx + fx + fw // 2, wy + fy + fh // 2, 2, 2)
            return tuple(got[:3])

        def is_colour(c, k):
            return c is not None and max(range(3), key=lambda i: c[i]) == k and c[k] > 120

        frames = []
        for at_, k in ((0.75, 2), (0.1, 0), (0.45, 1)):
            move(w, *middle(band, at_))
            frames.append(bool(wait_for(lambda k=k: is_colour(in_plate(), k), 3)))
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        for step in range(20):
            ptr.move_to(int(wx + band[0] + band[2] * (0.45 + step * 0.025)), int(wy + band[1] + 16))
        ptr.move_to(int(wx + band[0] + band[2] * 0.1), int(wy + band[1] + 16))
        swept = wait_for(lambda: is_colour(in_plate(), 0), 3)
        ms = [float(m[1]) for m in (re.search(r"strip frame before .* in ([0-9.]+) ms", x) for x in w.out) if m]
        check("single: the plate has the frame of the place under the pointer (red, green, blue by the chapter), and a fast "
              "sweep ends with the last place's (T-498)", all(frames) and swept, (frames, swept, in_plate(), ms))
        # the plate, then the press at the same place
        dur = own.get("duration") or 0.0
        n0 = len(w.out)
        move(w, *middle(band, 0.75))
        plate = wait_for(lambda: says(w, n0, "blik: video strip plate 00:30  Finish")
                         or says(w, n0, "blik: video strip plate 00:29  Finish"), 2)
        click(w)
        there = wait_for(lambda: abs((own.get("time-pos") or 0.0) - dur * 0.75) < 2.5, 3)
        title = own.get("title")
        check("single: over 3/4 of the band the plate says 00:30 and the chapter there, a press seeks there, and mpv sees "
              "none of it", bool(plate) and there and title != "pressed", (own.get("time-pos"), title, w.out[n0:][-4:]))
        move(w, ww * 0.5, wh * 0.4)
        click(w)
        check("single: a press on the picture is still mpv's",
              wait_for(lambda: own.get("title") == "pressed", 2), own.get("title"))
        # the sound
        got = show_strip(w)
        move(w, *middle(sound))
        line = wait_for(lambda: next((x for x in reversed(w.out) if "video strip slider at " in x), None), 2)
        col = tuple(int(v) for v in line.rpartition(" ")[2].split(",")) if isinstance(line, str) else next(
            (tuple(int(v) for v in x.rpartition(" ")[2].split(",")) for x in reversed(w.out)
             if "video strip slider at " in x), none)
        top, low = col[1] + 20, col[1] + col[3] - 8
        move(w, col[0] + col[2] * 0.5, low - (low - top) * 0.3)
        click(w)
        thirty = wait_for(lambda: abs((own.get("volume") or -1) - 30) <= 1, 2)
        v30 = own.get("volume")
        ptr.scroll(-1)
        more = wait_for(lambda: v30 is not None and abs((own.get("volume") or -1) - (v30 + 5)) <= 0.5, 2)
        move(w, *middle(sound))
        click(w)
        muted = wait_for(lambda: own.get("mute") is True, 2)
        check("single: the sound raises its slider over it: a press at 3/10 sets 30, a wheel notch adds 5, a click mutes",
              col[1] + col[3] == sound[1] and thirty and more and muted,
              (col, sound, v30, own.get("volume"), own.get("mute")))
        # the buttons
        move(w, *middle(got["pause"]))
        click(w)
        paused = wait_for(lambda: own.get("pause") is True, 2)
        own.cmd("seek", 5, "absolute", "exact")
        wait_for(lambda: abs((own.get("time-pos") or 0) - 5) < 0.2, 2)
        move(w, *middle(got["forward"]))
        click(w)
        ahead = wait_for(lambda: (own.get("time-pos") or 0) > 7, 2)
        at = own.get("time-pos")
        move(w, *middle(got["full"]))
        # by sway's own word: on testpc a window alone has no title bar, so its size is the same in both
        was = window_fullscreen(drv, w.proc.pid)
        n0 = len(w.out)
        click(w)
        full = wait_for(lambda: says(w, n0, "blik: video strip runs full"), 2)
        filled = wait_for(lambda: window_fullscreen(drv, w.proc.pid) == 1, 2)
        n0 = len(w.out)
        tap(w, "f")
        back = wait_for(lambda: window_fullscreen(drv, w.proc.pid) == 0, 2)
        check("single: pause, forward and fullscreen do what their keys do", paused and ahead and was == 0 and bool(full)
              and filled and back, (own.get("pause"), at, was, full, filled, back))
        # it hides; a seek by key brings it back with the pointer at rest away from it
        move(w, ww * 0.5, wh * 0.3)
        hid = wait_for(lambda: strip(w) is None, 4)
        n0 = len(w.out)
        tap(w, "Right")
        came = wait_for(lambda: strip(w) is not None, 2)
        gone = wait_for(lambda: strip(w) is None, 4)
        check("single: the strip hides once the pointer rests off it, and a seek by key shows it for as long", hid and came
              and gone, w.out[n0:][-4:])
        own.cmd("set_property", "mute", False)
        volume_bar_check("single", w, own, lambda k: tap(w, k), raised, lambda: ptr.scroll(1))
        lists(w, own)
        menu(w, own)
        rest(w, own)
        # next
        got = show_strip(w)
        n0 = len(w.out)
        move(w, *middle(got.get("next", none)))
        click(w)
        second = wait_for(lambda: str(own.get("path") or "").endswith("v2.mkv"), 5)
        check("single: next goes to the next file", second, own.get("path"))
    finally:
        own.close()
        w.stop()

    # --- the end of a folder of one, in a window no controller drives ---
    solo = folder / "solo"
    solo.mkdir()
    os.link(plain, solo / "only.mkv")
    cfg = str(config("single-end", '\n[video]\nsingle_ui = "blik"\n'))
    w = Proc([str(BLIK), "--verbose", "--config", cfg, str(solo / "only.mkv")], rig.env_for("blik-video-single-end", fresh=True))
    try:
        wait_for(lambda: says(w, 0, "blik: shown index=0 kind=video"), 20)
        tap(w, "shift+period")
        card = wait_for(lambda: says(w, 0, "blik: list end card at "), 3)
        check("single: > on the folder's last video shows the end-of-folder card (0.6.146 drew none)", bool(card),
              [x for x in w.out if "frame" not in x and "why" not in x][-6:])
        pick(w, open_list(w, "more", "more"), 5)
        looped = []
        for _ in range(2):
            n0 = len(w.out)
            move(w, *middle(show_strip(w).get("band", none), 0.996))
            click(w)
            looped.append(bool(wait_for(lambda: says(w, n0, "blik: video end, next"), 4))
                          and wait_for(lambda: says(w, n0, "blik: video again"), 1) and w.proc.poll() is None)
        check("single: with loop the list on, a list of one starts again at its end, each time, and blik does not quit",
              all(looped) and len(looped) == 2, (looped, [x for x in w.out if "frame" not in x and "why" not in x][-6:]))
    finally:
        w.stop()

    # --- a view tile ---
    cfg = str(config("single-view", '\n[video]\nat_end = "stay"\nsingle_ui = "blik"\n'))
    win, sock = folder / "view-w.sock", folder / "view-t.sock"
    env = rig.env_for("blik-video-single-view", fresh=True)
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    Ipc(win, timeout=10).close()
    h = Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--config", cfg, f"--input-ipc-server={sock}",
              *map(str, clips)], env)
    wait_for(lambda: len(tile_rects(w)[2]) == 1, 20)
    own = Ipc(sock, timeout=10)
    try:
        playing(own)
        r = tile_rects(w)[2][0]
        move(w, r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
        wait_for(lambda: strip(w) and any(re.match(r"blik: tile \d+ buttons ", x) for x in w.out), 3)
        got = strip(w) or {}
        row = next((x for x in reversed(w.out) if re.match(r"blik: tile \d+ buttons ", x)), "")
        names = [p.partition(" at ")[0] for p in row.partition(" buttons ")[2].split("; ")]
        move(w, *middle(got.get("sound", none)))
        click(w)
        muted = wait_for(lambda: own.get("mute") is True, 2)
        click(w)
        wait_for(lambda: own.get("mute") is False, 2)
        move(w, r[0] + r[2] * 0.5, r[1] + r[3] * 0.4)
        volume_bar_check("single: a view tile", w, own, lambda k: tap(w, k), raised, lambda: ptr.scroll(1))
        move(w, r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
        check("single: a view tile's video has the strip 24 px high without fullscreen, its row leaves those buttons out, "
              "and a click on the sound mutes the tile you hear",
              list(got) == ["strip", "prev", "back", "pause", "forward", "next", "speed", "audio", "subs", "list", "more", "sound", "band"]
              and got["strip"][3] == 24 and "close" in names
              and not {"prev", "back", "pause", "forward", "next", "sound"} & set(names) and muted,
              (got, names, muted))
        ls = open_list(w, "list", "files")
        inside = r[0] <= ls[1][0] and ls[1][0] + ls[1][2] <= r[0] + r[2] and ls[1][1] >= r[1]
        tap(w, "v")
        tap(w, "2")
        wait_for(lambda: (listed(w) or ("", 0, 0, 0, 0))[4] == 1, 2)
        tap(w, "Return")
        check("single: a view tile's list stays inside the tile and takes its letters", inside
              and wait_for(lambda: str(own.get("path") or "").endswith("v2.mkv"), 3), (ls, r, own.get("path")))
        # T-610 (D-507): the video's own repeat on the tile's socket, whoever sets it
        own.cmd("observe_property", 62, "loop-file")
        first = wait_for(lambda: values(own, "loop-file") == [False], 3)
        told, asked = [], []
        for _ in range(2):
            ls = open_list(w, "more", "more")
            n0 = len(values(own, "loop-file"))
            pick(w, ls, 4)
            told.append(wait_for(lambda n0=n0: len(values(own, "loop-file")) > n0, 3))
            asked.append(own.get("loop-file"))
        check("single: a view tile's socket says the repeat chosen in its menu, on and off, asked for and as an event "
              "(T-610)", first and ls[4] == 7 and all(told) and asked == ["inf", False]
              and values(own, "loop-file") == [False, "inf", False], (ls, asked, values(own, "loop-file")))
        # the hold is for a picture: over a video it is kept and not said, and the video goes on as it was
        own.cmd("set_property", "loop-file", "inf")
        on_video = own.get("loop-file"), own.get("options/loop-file")
        own.cmd("loadfile", str(photo), "append")
        own.cmd("playlist-next")
        shows = wait_for(lambda: str(own.get("path") or "").endswith("z.png"), 5)
        held = wait_for(lambda: values(own, "loop-file")[-1] == "inf", 3) and own.get("loop-file") == "inf"
        own.cmd("set_property", "loop-file", "no")
        free = wait_for(lambda: values(own, "loop-file")[-1] is False, 3) and own.get("loop-file") is False
        check("single: blik's hold is said on the picture after the video, on and off, and not over the video (T-610)",
              on_video[0] is False and on_video[1] in (False, "no") and shows and held and free,
              (on_video, own.get("path"), values(own, "loop-file")))
    finally:
        own.close()
        w.stop()
        h.stop()


def rowclick_part(rig, kb, ptr):
    """T-471: a tile's row takes every click. One tiles window
    and three tiles: a core video tile and a video view tile, each on two clips, and a picture view tile
    on three pictures (h168's view tiles and B-98's core tile in one window; the core tile's pause and next on its
    own strip since T-479, the pictures' on theirs since T-483, the video view tile's on its own since T-504). 12 row clicks (H-187: two turns of the
    6-click rotation, each of its six tile, button and rest pairings twice; 30 took 42 s) rotate pause and next
    over the three tiles; after each click the pointer rests on that button 0.65 s or 1.6 s in turn (the row
    shows 2 s after the last move), then moves over the next tile, waits for that tile's row line and clicks its
    button, as the route replay and B-98's bench click. Each click must print its `blik: tile N button NAME`
    line; a miss prints the window's press line (where the press landed, T-471) and the row lines around it.
    Last, T-447 (D-397): the pointer rests 2.3 s on the last button, past the row's 2 s; the row stays and the
    click is the button's; then over the tile body the row hides, a 2 px move leaves it hidden, a 4 px move
    wakes it."""
    drv = rig.driver_env()
    folder = SCRATCH / "rowclick"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = [folder / f"v{i + 1}.mkv" for i in range(2)]
    for c in clips:
        sound_clip(c, "1280x720")
    pics = []
    for name, hexv in (("p1", "0xc02020"), ("p2", "0x20c020"), ("p3", "0x2020c0")):
        pic = folder / f"{name}.png"
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i", f"color=c={hexv}:s=800x450",
                        "-frames:v", "1", str(pic)], check=True, stdin=subprocess.DEVNULL)
        pics.append(pic)
    env = rig.env_for("blik-video-rowclick", fresh=True)
    cfg = str(config("rowclick", '\n[view]\nslideshow_secs = 1\n[video]\nat_end = "stay"\n'))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in (1, 2, 3)]
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    helpers, ipcs = [], []
    row_pat = re.compile(r"blik: tile (\d+) buttons (.*)$")
    strip_pat = re.compile(r"blik: tile (\d+) strip (.*)$")
    story_pat = re.compile(r"blik: (tiles (press|release) |tile \d+ (buttons|button |focus|strip )|"
                           r"(tile (buttons|strip)|video strip) hidden|video strip runs |tiles \d+ \w+ focus )")
    last_click = [0.0]

    def last(pat, hidden):
        """The last line of `pat`: (tile number, {name: (x, y, w, h)}), or None after its `hidden` line."""
        for x in reversed(w.out):
            if x == hidden:
                return None
            m = pat.match(x)
            if m:
                got = {}
                for part in m.group(2).split("; "):
                    label, sep, at = part.partition(" at ")
                    if sep:  # a video strip's line ends in "marks 0"
                        got[label] = tuple(int(float(v)) for v in at.split(","))
                return int(m.group(1) or 3), got
        return None

    def row():
        return last(row_pat, "blik: tile buttons hidden")

    def strip():
        """T-479: the core tile's own strip holds its pause and next."""
        return last(strip_pat, "blik: tile strip hidden")

    def picture_strip():
        """T-483: so does the picture view tile's, tile 3 here."""
        return last(re.compile(r"blik: (?=picture )()picture strip at [\d,]+; (.*)$"), "blik: picture strip hidden")

    def view_strip():
        """T-504: and the video view tile's, tile 2 here, a single video's strip."""
        got = last(re.compile(r"blik: (?=video )()video strip at [\d,]+; (.*)$"), "blik: video strip hidden")
        return got and (2, got[1])

    def says(n, name):
        """What blik prints for a click on tile number n's `name`."""
        if n == 3:
            return f"blik: picture strip runs {'toggle_slideshow' if name == 'pause' else name}"
        if n == 2:
            return f"blik: video strip runs {name}"
        return f"blik: tile {n} button {name}"

    def move(x, y):
        """The pointer to window point (x, y), twice a pixel apart (egui wakes on motion), a frame after each."""
        if not has_focus(drv, w):
            raise RuntimeError("rowclick: blik is not focused - move not sent")
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        for dx in (0, 1):
            n0 = len(w.out)
            ptr.move_to(int(wx + x) + dx, int(wy + y))
            frames_after(w, n0, 1, 1.0)

    def story(n0):
        return [x[:160] for x in w.out[n0:] if story_pat.match(x)][-10:]

    def row_click(k, name):
        """Tile k's (0-based place) row button `name`: (True, []) when blik named the click, else (False, the
        window's press, row and focus lines from the move on)."""
        r = tile_rects(w)[2][k]
        n0 = len(w.out)
        move(r[0] + r[2] * 0.5, r[1] + r[3] * 0.6)

        def mine():
            """tile k's row (or its strip, whichever kind of tile it is) with the button across tile k (the last
            line may be another tile's)"""
            for got in (row(), strip(), view_strip(), picture_strip()):
                if got and name in got[1]:
                    bx, by, _, _ = got[1][name]
                    if r[0] <= bx < r[0] + r[2] and by < r[1] + r[3]:
                        return got
            return None

        if not wait_for(lambda: mine() is not None, 3):
            return False, ["no row on that tile within 3 s", *story(n0)]
        n, buttons = mine()
        bx, by, bw, bh = buttons[name]
        move(bx + bw / 2, by + bh / 2)
        if not has_focus(drv, w):
            raise RuntimeError(f"rowclick: blik is not focused - {name} not clicked")
        n1 = len(w.out)
        ptr.click("left")
        last_click[0] = time.monotonic()
        if wait_for(lambda: says(n, name) in w.out[n1:], 2):
            return True, []
        return False, story(n0)

    try:
        ipcs.append(Ipc(win, timeout=10))
        # --verbose: each helper prints its tile's `blik: shown` lines (T-486)
        helpers.append(Proc([str(BLIK), "--verbose", f"--tile-into={win}", "--config", cfg,
                             f"--input-ipc-server={socks[0]}", *[str(c) for c in clips]], env))
        wait_for(lambda: len(tile_rects(w)[2]) == 1, 20)
        helpers.append(Proc([str(BLIK), "--verbose", f"--tile-into={win}", "--tile-view", "--config", cfg,
                             f"--input-ipc-server={socks[1]}", *[str(c) for c in clips]], env))
        wait_for(lambda: len(tile_rects(w)[2]) == 2, 20)
        helpers.append(Proc([str(BLIK), "--verbose", f"--tile-into={win}", "--tile-view", "--config", cfg,
                             f"--input-ipc-server={socks[2]}", *[str(x) for x in pics]], env))
        up = wait_for(lambda: len(tile_rects(w)[2]) == 3, 20)
        own = Ipc(socks[0], timeout=10)
        ipcs.append(own)
        playing = wait_for(lambda: (own.get("time-pos") or -1) > 0.5, 20)
        wait_for(lambda: has_focus(drv, w), 10)
        if not (up and playing):
            check("rowclick: the tiles window with a core video tile, a video view tile and a picture view tile",
                  False, (tile_rects(w)[2], own.get("time-pos"), [x for x in w.out if x.startswith("blik: tile")][-4:]))
            return
        shown_pat = re.compile(r"blik: shown index=(\d+) kind=(\w+) asked_unix_ms=\d+ shown_unix_ms=\d+ ms=\d+$")

        def shown(h):
            return [(int(m.group(1)), m.group(2)) for m in map(shown_pat.match, h.out) if m]
        misses = []
        for c in range(12):
            k, name = c % 3, ("pause", "next")[(c // 3) % 2]
            rest = 0.65 if c % 2 == 0 else 1.6
            wait = rest - (time.monotonic() - last_click[0])
            if wait > 0:
                hold(wait, "measured: the rest under test, 0.65 s (past egui's 0.3 s double click) or 1.6 s "
                           "(the row's 2 s nearly spent), the pointer on the last button")
            ok, said = row_click(k, name)
            if not ok:
                misses.append((c + 1, f"place {k + 1}", name, said))
        check("rowclick: 12 row clicks over a core video tile, a video view tile and a picture view tile, each "
              "named by its button line (T-471)", not misses, misses[:3])
        if misses:
            print(f"NOTE  rowclick: missed clicks {[m[0] for m in misses]} of 12", flush=True)
        # T-486 (D-405): the window sends each tile's first frames to its helper, which prints them: the core
        # tile's first clip and, after its next, the second; the video view tile's first; the picture view
        # tile's first and a later one (its next, its slideshow)
        got = [shown(h) for h in helpers]
        check("rowclick: each helper prints its tile's `blik: shown` lines, the core tile's first and next clip, the "
              "view tiles' items (T-486)", got[0][:2] == [(0, "video"), (1, "video")]
              and got[1][:1] == [(0, "video")] and got[2][:1] == [(0, "picture")]
              and any(i > 0 for i, _ in got[2]), got)
        # T-447 (D-397): the pointer rests on the last button, the picture strip's next, past the 2 s; the row and
        # the strip stay, the click is the button's
        got = row()
        n0 = len(w.out)
        hold(2.3, "measured: 2.3 s, past the row's 2 s, the pointer resting on the button")
        stayed = got is not None and not {"blik: tile buttons hidden", "blik: picture strip hidden"} & set(w.out[n0:])
        if not has_focus(drv, w):
            raise RuntimeError("rowclick: blik is not focused - the rested click not sent")
        ptr.click("left")
        said = got is not None and wait_for(lambda: says(got[0], "next") in w.out[n0:], 2)
        check("rowclick: the row and the strip stay under a pointer resting 2.3 s on a button, and the click is the "
              "button's (T-447)", stayed and said, (stayed, said, story(n0)))
        # a hand resting on the mouse: a 2 px move does not wake a hidden row, a 4 px one does
        r = tile_rects(w)[2][0]
        cx, cy = r[0] + r[2] * 0.5, r[1] + r[3] * 0.6
        n0 = len(w.out)
        move(cx, cy)
        # this tile's row first (the last tile's row hides as the pointer leaves it), then its hide
        shown = wait_for(lambda: any(row_pat.match(x) for x in w.out[n0:]), 2)
        ns = len(w.out)
        hid = shown and wait_for(lambda: "blik: tile buttons hidden" in w.out[ns:], 3.5)
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        if not has_focus(drv, w):
            raise RuntimeError("rowclick: blik is not focused - the small moves not sent")
        n1 = len(w.out)
        ptr.move_to(int(wx + cx) + 2, int(wy + cy))
        frames_after(w, n1, 3, 1.0)
        slept = not any(row_pat.match(x) for x in w.out[n1:])
        n2 = len(w.out)
        ptr.move_to(int(wx + cx) + 4, int(wy + cy))
        woke = wait_for(lambda: any(row_pat.match(x) for x in w.out[n2:]), 1.5)
        check("rowclick: a hidden row stays hidden after a 2 px move and wakes at a 4 px one (T-447)",
              hid and slept and woke, (hid, slept, woke, story(n0)))
    finally:
        for i in ipcs:
            i.close()
        w.stop()
        for h in helpers:
            h.stop()


def firstrow_part(rig, kb, ptr):
    """T-478 (B-99): a tile's first row is laid out once, at its icon widths. A tiles window with the bar off
    (nothing else loads the icon font first, as in B-99) and one core video tile; the pointer moves onto the
    tile; every `blik: tile N buttons` line the window prints from its start until ten frames after the first
    (a window under a resting pointer shows its row before any move) lays its buttons out at one width, and all
    at the same widths (a later reshape may move them). 0.6.140 printed word faces first (pause 50 px,
    sound 52 px), then a frame later icons (29 px each), so a click aimed at the first layout's pause hit back."""
    drv = rig.driver_env()
    folder = SCRATCH / "firstrow"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clip = folder / "v1.mkv"
    sound_clip(clip, "1280x720")
    env = rig.env_for("blik-video-firstrow", fresh=True)
    cfg = str(config("firstrow", '\n[video]\ntiles_bar = "off"\n'))
    win = folder / "w.sock"
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    helpers, ipcs = [], []
    row_pat = re.compile(r"blik: tile (\d+) buttons (.*)$")
    strip_pat = re.compile(r"blik: tile \d+ strip (.*)$")

    def widths(line):
        """the buttons' widths in a row line's `NAME at x,y,w,h; ...` list"""
        return [int(float(part.partition(" at ")[2].split(",")[2])) for part in line.split("; ") if " at " in part]

    try:
        ipcs.append(Ipc(win, timeout=10))
        helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg,
                             f"--input-ipc-server={folder / 't1.sock'}", str(clip)], env))
        up = wait_for(lambda: len(tile_rects(w)[2]) == 1, 20)
        wait_for(lambda: has_focus(drv, w), 10)
        if not up:
            check("firstrow: a tiles window with one core video tile", False, tile_rects(w)[2])
            return
        r = tile_rects(w)[2][0]
        wx, wy, _, _ = window_rect(drv, w.proc.pid)
        n0 = len(w.out)
        for dx in (0, 1):
            if not has_focus(drv, w):
                raise RuntimeError("firstrow: blik is not focused - move not sent")
            ptr.move_to(int(wx + r[0] + r[2] * 0.5) + dx, int(wy + r[1] + r[3] * 0.6))
            frames_after(w, len(w.out), 1, 1.0)
        # every row line since the window opened: a window that opens under a resting pointer shows its row at
        # once, before the moves (testpc 2026-12-19: no line after them, the pointer where the part before left
        # it); a tile that reshapes later moves its buttons but keeps their widths
        shown = wait_for(lambda: any(row_pat.match(x) for x in w.out), 3)
        first = next((k for k in range(len(w.out)) if row_pat.match(w.out[k])), len(w.out))
        frames_after(w, first, 10, 2.0)  # a second layout comes the pass after the first
        lines = [row_pat.match(x).group(2) for x in w.out if row_pat.match(x)]
        faces = {tuple((p.partition(" at ")[0], widths(p)[0]) for p in x.split("; ") if " at " in p) for x in lines}
        spread = [max(widths(x)) - min(widths(x)) for x in lines if widths(x)]
        # a build without chrome-icons draws words only: once is all it can show
        icons = "chrome-icons" in re.findall(r"[a-z0-9-]+", subprocess.run(
            [str(BLIK), "--version"], capture_output=True, text=True, env=env).stdout)
        check(f"firstrow: a tile's first row is laid out once{', at its icon widths' if icons else ''} "
              "(T-478, B-99)", shown and len(faces) == 1 and bool(spread) and (not icons or max(spread) <= 1),
              (len(lines), spread, [x[:110] for x in lines[:2]],
               [x[:120] for x in w.out[n0:] if x.startswith(("blik: tile", "blik: tiles "))][-6:]))
        # T-479: the strip too, every line since the window opened at one set of buttons, each a square
        strips = [m.group(1) for m in (strip_pat.match(x) for x in w.out) if m]
        names = {tuple(p.partition(" at ")[0] for p in x.split("; ")) for x in strips}
        sides = {(int(float(at.split(",")[2])), int(float(at.split(",")[3])))
                 for x in strips for p in x.split("; ") for name, _, at in [p.partition(" at ")]
                 if name not in ("band",)}
        check("firstrow: the tile's strip is laid out once, its buttons and sound one square size (T-479)",
              bool(strips) and len(names) == 1 and len(sides) == 1 and all(a == b for a, b in sides),
              (len(strips), names, sides))
    finally:
        for i in ipcs:
            i.close()
        w.stop()
        for h in helpers:
            h.stop()


def tilebar_part(rig, kb, ptr):
    """T-364 (D-358, DESIGN 40.2): the tiles window's bar. Three tiles from helpers, the third a view tile as the
    controller starts them: the bar is a strip of its own at the bottom (`[video] tiles_bar` default), its eight
    buttons inside it and no tile under it; a click on each runs its command: centre / best / grid set the layout
    (the lit one follows), pause all pauses every tile (the view tile's video too) and plays them again, sound
    flips `tile_sound` between "focused" and "all", grow / shrink step the focused tile's share, fullscreen
    toggles the window; with `tile_outline_secs = 1` the outline stays while the pointer rests on the bar. Then 12
    controller bar buttons and the window floated to 700x600 (T-390, D-374): blik's buttons stay, the controller's
    first-added next, a more button at the far end; its list holds the rest, and a click on a line sends that
    button's message on the window's socket. `tiles_bar = "top"` puts it at the top, `"off"` leaves none. Close
    every tile (T-388, D-375): a click asks (`tiles close all asked`), the question still up 6.5 s later (no
    `status faded`), Esc keeps both tiles, two clicks close them
    and `--tiles` quits; with `tiles_close_all_confirm = false` one click does. The checks above run with
    `tiles_bar_hide_secs = 0`, the strip of its own; with the default 3 (T-391, D-371) the bar shows with the
    pointer at the window's bottom edge, `tiles bar away` 2.5 .. 4.5 s after it left the strip (D-503), and
    T-393 (D-376): while it shows the tile stops at its strip, once it hides the tile reaches the window's
    bottom, and shown again it stops at the strip as before; the close-all clicks go through that bar."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilebar"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clips = [folder / f"b{i + 1}.mkv" for i in range(3)]
    for c in clips:
        sound_clip(c, "1280x720")
    env = rig.env_for("blik-video-tilebar", fresh=True)
    bar_pat = re.compile(r"blik: tiles bar (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$")

    def buttons(b):
        got = {}
        for x in b.lines("blik: tiles bar "):
            m = bar_pat.match(x)
            if m:
                got[m.group(1)] = tuple(int(m.group(k)) for k in range(2, 6))
        return got

    def label(b):
        lines = [x for x in b.lines("blik: tiles ") if " focus " in x]
        m = re.match(r"blik: tiles \d+ (\w+) focus", lines[-1]) if lines else None
        return m.group(1) if m else None

    def start(name, extra, flags=()):
        cfg = str(config(f"tilebar-{name}", f'\n[video]\nat_end = "stay"\n{extra}'))
        win = folder / f"{name}.sock"
        w = Proc([str(BLIK), "--verbose", "--tiles", *flags, "--config", cfg, f"--input-ipc-server={win}"], env)
        return w, win, cfg

    w, win, cfg = start("bottom", 'tile_outline_secs = 1\ntiles_bar_hide_secs = 0\n')
    socks = [folder / f"t{k}.sock" for k in range(1, 4)]
    helpers, ipcs = [], []
    try:
        ipcs.append(Ipc(win, timeout=10))
        for k, c in enumerate(clips, 1):
            view = ["--tile-view"] if k == 3 else []
            helpers.append(Proc([str(BLIK), f"--tile-into={win}", *view, "--config", cfg,
                                 f"--input-ipc-server={socks[k - 1]}", str(c)], env))
            wait_for(lambda: len(tile_rects(w)[2]) == k, 20)
        own = [Ipc(sk, timeout=10) for sk in socks]
        ipcs.extend(own)
        wait_for(lambda: all((o.get("time-pos") or -1) > 0.5 for o in own), 20)
        wait_for(lambda: has_focus(drv, w), 10)
        names = ["grid", "centre", "best", "mosaic", "fewer", "more", "reorder", "pause_all", "sound", "grow", "shrink", "fullscreen",
                 "close_all"]
        wait_for(lambda: set(names) <= set(buttons(w)), 5)
        wx, wy, ww, wh = window_rect(drv, w.proc.pid)
        got = buttons(w)
        rects = tile_rects(w)[2]
        inside = all(n in got and got[n][1] >= wh - 36 and got[n][1] + got[n][3] <= wh for n in names)
        clear = bool(rects) and max(r[1] + r[3] for r in rects) <= wh - 36
        check("tilebar: the bar is a strip of its own at the bottom, its 13 buttons in it, no tile under it",
              inside and clear, (sorted(got.items()), rects, (ww, wh)))

        def click(name):
            if not has_focus(drv, w):
                raise RuntimeError(f"tilebar: blik is not focused - {name} not clicked")
            bx, by, bw, bh = buttons(w)[name]
            n0 = len(w.out)
            for dx in (0, 1):  # a second motion: egui sees the pointer over the button before the press
                ptr.move_to(wx + bx + bw // 2 + dx, wy + by + bh // 2)
                frames_after(w, len(w.out), 1, 1.0)
            ptr.click("left")
            # the more button opens its list (T-390); every other button names its click
            said = "blik: tiles bar more open" if name == "more" else f"blik: tiles bar click {name}"
            return n0, wait_for(lambda: said in w.out[n0:], 2)

        seen = []
        for name in ("centre", "best", "mosaic", "grid"):
            n0, ok = click(name)
            seen.append((name, ok, wait_for(lambda name=name: label(w) == name, 2) and label(w)))
        check("tilebar: centre, best, mosaic and grid set the layout", all(ok and lab == n for n, ok, lab in seen), seen)
        state = lambda: [o.get("pause") for o in own]  # noqa: E731
        n0, ok1 = click("pause_all")
        paused = wait_for(lambda: state() == [True, True, True], 3)
        during = state()
        n0, ok2 = click("pause_all")
        played = wait_for(lambda: state() == [False, False, False], 3)
        check("tilebar: pause all pauses every tile, the view tile's video too, and plays them again",
              ok1 and ok2 and paused and played, (during, state()))
        n0, ok = click("sound")
        to_all = wait_for(lambda: any("tile sound: all tiles" in x for x in w.out[n0:]), 2)
        heard = wait_for(lambda: [o.get("mute") for o in own] == [False, False, False], 3)
        n0, ok3 = click("sound")
        back = wait_for(lambda: any("tile sound: active tile only" in x for x in w.out[n0:]), 2)
        check("tilebar: sound flips tile_sound to every tile (all unmuted) and back to the focused one",
              ok and ok3 and to_all and heard and back, ([o.get("mute") for o in own], w.out[n0:][-3:]))
        n0, ok = click("grow")
        grown = wait_for(lambda: label(w) == "share50", 2)
        n0, ok4 = click("shrink")
        shrunk = wait_for(lambda: label(w) == "grid", 2)
        check("tilebar: grow gives the focused tile the share 50, shrink returns to the layout",
              ok and ok4 and grown and shrunk, label(w))
        was = window_fullscreen(drv, w.proc.pid)
        n0, ok = click("fullscreen")
        flipped = wait_for(lambda: window_fullscreen(drv, w.proc.pid) == (not was), 3)
        def bar_fits():  # the bar's last lines match the window's new size
            _, _, _, h_now = window_rect(drv, w.proc.pid)
            got_now = buttons(w)
            return set(names) <= set(got_now) and got_now["fullscreen"][1] + got_now["fullscreen"][3] <= h_now \
                and got_now["fullscreen"][1] >= h_now - 36
        wait_for(bar_fits, 3)
        wx, wy, ww, wh = window_rect(drv, w.proc.pid)
        n0, ok5 = click("fullscreen")
        again = wait_for(lambda: window_fullscreen(drv, w.proc.pid) == was, 3)
        check("tilebar: fullscreen toggles the window and back", ok and ok5 and flipped and again,
              (was, window_fullscreen(drv, w.proc.pid)))
        # T-344 x T-364: the outline hides 1 s after the last move, but not while the pointer rests on the bar
        wait_for(bar_fits, 3)
        wx, wy, ww, wh = window_rect(drv, w.proc.pid)
        bx, by, bw, bh = buttons(w)["shrink"]
        ptr.move_to(wx + bx + bw + 40, wy + by + bh // 2)  # on the bar, between buttons
        n0 = len(w.out)
        stays = never(lambda: "blik: tile outline hidden" in w.out[n0:], 2.5,
                      "measured: 2.5 s, past tile_outline_secs = 1, the pointer resting on the bar")
        check("tilebar: the focus outline stays while the pointer rests on the bar (tile_outline_secs = 1)",
              stays, w.out[n0:][-3:])
        # T-390 (D-374): a bar too narrow for every button: blik's first, the controller's next, the rest listed
        added = [ipcs[0].cmd("blik", "button_add", f"b{k}", "bar", "U+E2F6", f"Bar {k}", f"ctl bar-{k}").get("error")
                 for k in range(1, 13)]
        resized(drv, w, 700, 600)
        wait_for(lambda: "more" in buttons(w) and any(x.startswith("blik: tiles bar hidden ") for x in w.out), 3)
        wx, wy, ww, wh = window_rect(drv, w.proc.pid)
        hidden_line = next((x for x in reversed(w.out) if x.startswith("blik: tiles bar hidden ")), "")
        hidden = hidden_line.split(" hidden ", 1)[1].split(",") if hidden_line else []
        got = buttons(w)
        in_bar = all(n in got and got[n][0] + got[n][2] <= ww for n in names) and "more" in got
        n0, ok = click("more")
        listed = wait_for(lambda: any(x.startswith("blik: tiles bar list ") for x in w.out[n0:]), 2)
        check("tilebar: a bar too narrow keeps blik's buttons and the controller's first-added, a more button at the "
              "far end; its list holds the rest in add order", all(a == "success" for a in added) and in_bar and ok
              and listed and bool(hidden) and hidden == [f"ctl:b{k}" for k in range(13 - len(hidden), 13)],
              (added, hidden_line, sorted(got.items()), (ww, wh)))
        list_line = next((x for x in reversed(w.out) if x.startswith("blik: tiles bar list ")), "")
        lines = {}
        for part in (list_line.split(" list ", 1)[1].split("; ") if list_line else []):
            name, at = part.split(" at ")
            lines[name] = tuple(int(float(v)) for v in at.split(","))
        sent = False
        if "ctl:b12" in lines:
            if not has_focus(drv, w):
                raise RuntimeError("tilebar: blik is not focused - the list's line not clicked")
            lx, ly, lw, lh = lines["ctl:b12"]
            n0 = len(w.out)
            for dx in (0, 1):
                ptr.move_to(wx + lx + lw // 2 + dx, wy + ly + lh // 2)
                frames_after(w, len(w.out), 1, 1.0)
            ptr.click("left")

            def bar_12():
                with ipcs[0].lock:
                    return ["ctl", "bar-12"] in [e.get("args") for _, e in ipcs[0].timed
                                                 if e.get("event") == "client-message"]
            sent = wait_for(bar_12, 2)
        via = "blik: tiles bar click ctl:b12 (more)" in w.out[n0:]
        check("tilebar: a click on a line of the bar's more list sends that button's message on the window's socket",
              sent and via, (list_line, w.out[n0:][-5:]))
    finally:
        for ip in ipcs:
            ip.close()
        w.stop()
        for h in helpers:
            h.stop()
    for edge, want in (("top", "top"), ("off", None)):
        b, win2, cfg2 = start(edge, f'tiles_bar = "{edge}"\ntiles_bar_hide_secs = 0\n')
        h = Proc([str(BLIK), f"--tile-into={win2}", "--config", cfg2, str(clips[0])], env)
        try:
            wait_for(lambda: len(tile_rects(b)[2]) == 1, 20)
            if want:
                wait_for(lambda: len(buttons(b)) == 13, 5)
            else:
                frames_after(b, len(b.out), 3, 3.0)
            got = buttons(b)
            rects = tile_rects(b)[2]
            ok = (len(got) == 13 and all(r[1] >= 0 and r[1] + r[3] <= 36 for r in got.values())
                  and min(r[1] for r in rects) >= 36) \
                if want else (not got and bool(rects))
            check(f'tilebar: tiles_bar = "{edge}" puts the bar {"at the top" if want else "nowhere"}', ok,
                  (sorted(got.items()), rects))
        finally:
            b.stop()
            h.stop()
    # T-391 (D-371): the default tiles_bar_hide_secs = 3, the bar over the tiles, hidden and shown by the pointer;
    # T-403 (D-383): started with --tiles-bar-hidden (one launch for both, T-397), so no bar in the first frames,
    # the tile to the window's bottom, until the pointer reaches the edge (the helper passing the flag on is
    # tile_into.rs's unit test)
    ptr.move_to(10, 10)  # off any bottom strip before the window maps under it
    b, win2, cfg2 = start("hide", "tiles_bar_hide_secs = 3\n", ("--tiles-bar-hidden",))
    h = Proc([str(BLIK), f"--tile-into={win2}", "--config", cfg2, str(clips[0])], env)
    try:
        wait_for(lambda: len(tile_rects(b)[2]) == 1, 20)
        wait_for(lambda: has_focus(drv, b), 10)
        frames_after(b, len(b.out), 3, 1.0)
        _, _, _, bh_first = window_rect(drv, b.proc.pid)
        first, rects_first = buttons(b), tile_rects(b)[2]
        check("tilebar: --tiles-bar-hidden: no bar in the first frames, the tile to the window's bottom (T-403)",
              not first and "blik: tiles bar shown" not in b.out and bool(rects_first)
              and max(r[1] + r[3] for r in rects_first) > bh_first - 36 + 1, (sorted(first), rects_first, bh_first))
        # the window at its final size, the workspace's (a lone tiled window), and the tile laid out in it:
        # the first frames are the window's first size (testpc, 0.6.128's package: (2,41,1276,718) read
        # as before, (444,2,2552,1436) once sway sized the window)
        def laid():
            ws = next(x for x in json.loads(subprocess.run(["swaymsg", "-t", "get_workspaces"], env=drv,
                                                           capture_output=True, text=True, check=True).stdout)
                      if x["focused"])["rect"]
            _, _, cw, ch = window_rect(drv, b.proc.pid)
            rs = tile_rects(b)[2]
            return (cw >= ws["width"] - 50 and ch >= ws["height"] - 50 and bool(rs)
                    and any(r[2] >= cw - 8 or r[3] >= ch - 8 for r in rs))
        wait_for(laid, 5)
        x0, y0, bw0, bh0 = window_rect(drv, b.proc.pid)
        n_edge = len(b.out)
        for dy in (12, 11):  # the window's bottom edge, inside the strip: the bar shows
            ptr.move_to(x0 + bw0 // 2, y0 + bh0 - dy)
            frames_after(b, len(b.out), 1, 1.0)
        edge_shows = wait_for(lambda: "blik: tiles bar shown" in b.out[n_edge:], 2)
        wait_for(lambda: "close_all" in buttons(b), 5)
        frames_after(b, len(b.out), 2, 1.0)
        before = tile_rects(b)[2]
        low = lambda rs: max((r[1] + r[3] for r in rs), default=0)  # noqa: E731
        n0 = len(b.out)
        ptr.move_to(x0 + bw0 // 2, y0 + bh0 // 3)  # off the bar's strip, inside the window
        frames_after(b, len(b.out), 1, 1.0)
        # T-606 (D-503): the 3 s count from the move off the strip, whatever shows on the tile
        moved = time.monotonic()
        away = wait_for(lambda: "blik: tiles bar away" in b.out[n0:], 6)
        secs = time.monotonic() - moved
        frames_after(b, len(b.out), 2, 1.0)
        kept = tile_rects(b)[2]
        n0 = len(b.out)
        for dy in (12, 11):  # the window's bottom edge, inside the strip
            ptr.move_to(x0 + bw0 // 2, y0 + bh0 - dy)
            frames_after(b, len(b.out), 1, 1.0)
        shown = wait_for(lambda: "blik: tiles bar shown" in b.out[n0:], 2)
        frames_after(b, len(b.out), 2, 1.0)
        after = tile_rects(b)[2]
        check("tilebar: tiles_bar_hide_secs = 3 (default): the hidden bar shows at the bottom edge, goes 3 s after "
              "the pointer leaves it (D-503), and comes back at the edge",
              edge_shows and away and 2.5 <= secs <= 4.5 and shown, (edge_shows, round(secs, 2), b.out[-4:]))
        check("tilebar: T-393: the tile stops at the shown bar's strip, reaches the window's bottom once it hides, "
              "and stops at the strip again",
              bool(before) and low(before) <= bh0 - 36 + 1 and low(kept) > bh0 - 36 + 1 and before == after,
              (bh0, before, kept, after))
    finally:
        b.stop()
        h.stop()
    # T-525: two 16:9 tiles in 1400 x 800 stand side by side while the bar shows; without its 36 px one above the
    # other would be 8 px bigger, and both used to jump there and back at each hide
    ptr.move_to(10, 10)
    b, _, _ = start("keep", "tiles_bar_hide_secs = 1\n", (str(clips[0]), str(clips[1])))
    try:
        wait_for(lambda: len(tile_rects(b)[2]) == 2, 20)
        resized(drv, b, 1400, 800, ", move position 300 200")
        wait_for(lambda: all(r[0] + r[2] <= 1400 for r in tile_rects(b)[2]), 5)  # laid out in the new size
        beside = lambda rs: len(rs) == 2 and rs[1][0] >= rs[0][0] + rs[0][2]  # noqa: E731
        low = lambda rs: max((r[1] + r[3] for r in rs), default=0)  # noqa: E731
        x0, y0, bw0, bh0 = window_rect(drv, b.proc.pid)
        states = []
        for want in ("shown", "away", "shown"):
            n0 = len(b.out)
            if want == "shown":
                for dy in (12, 11):
                    ptr.move_to(x0 + bw0 // 2, y0 + bh0 - dy)
                    frames_after(b, len(b.out), 1, 1.0)
            else:
                ptr.move_to(10, 10)
            seen = wait_for(lambda: f"blik: tiles bar {want}" in b.out[n0:]
                            or (want == "shown" and "close_all" in buttons(b)), 5)
            frames_after(b, len(b.out), 2, 1.0)
            states.append((want, bool(seen), tile_rects(b)[2]))
        check("tilebar: two tiles at 1400 x 800 stand side by side with the bar shown and away (T-525)",
              all(ok and beside(rs) for _, ok, rs in states) and states[0][2] == states[2][2]
              and states[0][2] != states[1][2], states)
    finally:
        b.stop()
    zero = str(config("tilebar-zero", '\n[video]\ntiles_bar_hide_secs = 0\n'))
    r = subprocess.run([str(BLIK), "--tiles", "--tiles-bar-hidden", "--config", zero], env=env, capture_output=True,
                       text=True, timeout=10, stdin=subprocess.DEVNULL)
    check("tilebar: --tiles-bar-hidden with tiles_bar_hide_secs = 0 is a usage error (exit 2, the line) (T-403)",
          r.returncode == 2 and "--tiles-bar-hidden needs the bar's hide mode" in r.stderr, r.stderr.strip()[:160])
    version = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True, stdin=subprocess.DEVNULL).stdout
    check("tilebar: --version names tiles-bar-hidden", "tiles-bar-hidden" in version, version.strip()[-120:])
    # T-388 (D-375): close every tile, asked first by default, at once with the confirm off
    for name, extra in (("closeask", "tiles_bar_hide_secs = 3\n"),
                        ("closenow", "tiles_close_all_confirm = false\ntiles_bar_hide_secs = 3\n")):
        b, win2, cfg2 = start(name, extra)
        hs = [Proc([str(BLIK), f"--tile-into={win2}", "--config", cfg2, str(c)], env) for c in clips[:2]]
        try:
            wait_for(lambda: len(tile_rects(b)[2]) == 2, 20)
            wait_for(lambda: "close_all" in buttons(b), 5)
            wait_for(lambda: has_focus(drv, b), 10)

            def press_close(b=b):
                if not has_focus(drv, b):
                    raise RuntimeError("tilebar: blik is not focused - close all not clicked")
                bar_current(drv, ptr, b)
                bx2, by2, bw2, bh2 = buttons(b)["close_all"]
                x0, y0, _, _ = window_rect(drv, b.proc.pid)
                for dx in (0, 1):
                    ptr.move_to(x0 + bx2 + bw2 // 2 + dx, y0 + by2 + bh2 // 2)
                    frames_after(b, len(b.out), 1, 1.0)
                ptr.click("left")
            if name == "closeask":
                n0 = len(b.out)
                press_close()
                asked = wait_for(lambda: "blik: tiles close all asked (2)" in b.out[n0:], 2)
                # the question stays on the plate until it is answered (h171 run 1: it faded after the plate's
                # 5 s, and the next click closed both tiles with nothing asking); a fade after the asked line
                # is the question's, since its line replaced whatever the plate showed
                na = next((k for k in range(n0, len(b.out)) if b.out[k] == "blik: tiles close all asked (2)"),
                          len(b.out))
                faded = not never(lambda: "blik: status faded" in b.out[na:], 6.5,
                                  "measured: 6.5 s, past the 5 s a plate stays")
                sticky = any(x.startswith("blik: status line sticky: close all 2 tiles?") for x in b.out[na:])
                check("tilebar: close all's question stays on the plate past the plate's 5 s fade",
                      asked and sticky and not faded, [x for x in b.out[max(0, na - 40):]
                                            if x.startswith(("blik: status", "blik: tiles close", "blik: alert"))][-8:])
                if not has_focus(drv, b):
                    raise RuntimeError("tilebar: blik is not focused - Esc not sent")
                kb.tap("Escape")
                kept = wait_for(lambda: "blik: tiles close all kept (2)" in b.out[n0:], 2)
                frames_after(b, len(b.out), 2, 1.0)
                check("tilebar: close all asks first, and Esc keeps both tiles", asked and kept
                      and len(tile_rects(b)[2]) == 2, (b.out[n0:][-5:], tile_rects(b)[2]))
                n0 = len(b.out)
                press_close()
                wait_for(lambda: "blik: tiles close all asked (2)" in b.out[n0:], 2)
                hold(0.65, "measured: clicks 0.65 s apart, egui takes two within 0.3 s for a double")
                press_close()
            else:
                n0 = len(b.out)
                press_close()
            closed = wait_for(lambda: "blik: tiles close all (2)" in b.out[n0:], 2)
            quit_ = wait_for(lambda: b.proc.poll() is not None, 10)
            asked_now = any(x.startswith("blik: tiles close all asked") for x in b.out[n0:])
            what = "two clicks close both tiles" if name == "closeask" else \
                "with tiles_close_all_confirm = false one click closes both tiles"
            check(f"tilebar: close all: {what} and --tiles quits", closed and quit_
                  and (name == "closeask" or not asked_now), (b.out[n0:][-5:], b.proc.poll()))
        finally:
            b.stop()
            for h in hs:
                h.stop()


def tilereorder_part(rig, kb, ptr):
    """T-365 (D-359, DESIGN 40.3): the reorder mode. Four tiles of one solid colour each (red, green, blue,
    grey), so the order is read off the screen, not only from blik's line. The bar's reorder button turns it
    on; clicks on places 3, 1, 4 give the new order and the fourth tile takes the last place by itself (N - 1
    clicks): the screen shows blue, red, grey, green and blik says `tiles order 3,1,4,2`. alt+o turns it on
    again: clicks on 2 and 4, a right click undoes 4, then 1 and 3: order 2,1,3,4. alt+o, a click, a right
    click on the grey tile undoes it, Esc: the order unchanged. The grey tile is a view tile from a helper, as
    the controller starts every list: a view tile's own widgets took the clicks the mode reads until H-168's
    replay found it, and its video passed every click in the mode to its mpv, whose right click opened mpv
    0.42's context menu (T-384, H-168): no `video mouse MBTN_...` line may come while the mode is on."""
    drv = rig.driver_env()
    folder = SCRATCH / "tilereorder"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    hues = {"R": "0xc02020", "G": "0x20c020", "B": "0x2020c0", "W": "0xc0c0c0"}
    clips = []
    for name, hexv in hues.items():
        c = folder / f"{name}.mkv"
        sound_clip(c, "640x360", picture=f"color=c={hexv}")
        clips.append(c)
    env = rig.env_for("blik-video-tilereorder", fresh=True)
    cfg = str(config("tilereorder", '\n[video]\nat_end = "stay"\n'))
    win = folder / "w.sock"
    b = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"]
             + [str(c) for c in clips[:3]], env)
    helper = None
    bar_pat = re.compile(r"blik: tiles bar (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$")
    last_click = [0.0]

    def colour(x, y):
        g = pixels(drv, int(x), int(y), 4, 4)
        r, gr, bl = (sum(g[k::3]) / max(1, len(g[k::3])) for k in range(3))
        if min(r, gr, bl) > 150:
            return "W"
        return max((("R", r), ("G", gr), ("B", bl)), key=lambda kv: kv[1])[0]

    def colours():
        wx, wy, _, _ = window_rect(drv, b.proc.pid)
        return "".join(colour(wx + r[0] + r[2] * 0.25, wy + r[1] + r[3] * 0.25) for r in tile_rects(b)[2])

    def click(x, y, button="left"):
        if not has_focus(drv, b):
            raise RuntimeError("tilereorder: blik is not focused - click not sent")
        gap = 0.65 - (time.monotonic() - last_click[0])
        if gap > 0:
            hold(gap, "measured: clicks 0.65 s apart, egui takes two within 0.3 s for a double")
        for dx in (0, 1):  # a second motion: egui sees the pointer there before the press
            n0 = len(b.out)
            ptr.move_to(int(x) + dx, int(y))
            frames_after(b, n0, 1, 1.0)
        ptr.click(button)
        last_click[0] = time.monotonic()

    def place(k, button="left"):
        """A click on place k (1-based), at a third of the tile, clear of the big number."""
        wx, wy, _, _ = window_rect(drv, b.proc.pid)
        r = tile_rects(b)[2][k - 1]
        n0 = len(b.out)
        click(wx + r[0] + r[2] * 0.3, wy + r[1] + r[3] * 0.3, button)
        want = "blik: tiles reorder undo" if button == "right" else "blik: tiles reorder pick"
        # an undo names the tile it freed; `undo none` (nothing picked) is no undo
        return wait_for(lambda: any((x.startswith(want) and not x.endswith(" none"))
                                    or x.startswith("blik: tiles order ") for x in b.out[n0:]), 2)

    def tap(k):
        if not has_focus(drv, b):
            raise RuntimeError(f"tilereorder: blik is not focused - {k} not sent")
        n0 = len(b.out)
        kb.tap(k)
        return n0

    try:
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) == 3 and win.is_socket(), 20)
        helper = Proc([str(BLIK), f"--tile-into={win}", "--tile-view", "--config", cfg,
                       f"--input-ipc-server={folder / 't4.sock'}", str(clips[3])], env)
        wait_for(lambda: len(tile_rects(b)[2]) == 4, 20)
        wait_for(lambda: has_focus(drv, b), 10)
        first = wait_for(lambda: colours() == "RGBW", 5)
        check("tilereorder: four tiles in file order, red green blue grey", first, colours())
        got = {}
        wait_for(lambda: any(bar_pat.match(x) and " reorder " in x for x in b.out), 5)
        bar_current(drv, ptr, b)
        for x in b.lines("blik: tiles bar "):
            m = bar_pat.match(x)
            if m:
                got[m.group(1)] = tuple(int(m.group(k)) for k in range(2, 6))
        wx, wy, _, _ = window_rect(drv, b.proc.pid)
        bx, by, bw, bh = got["reorder"]
        n0 = len(b.out)
        click(wx + bx + bw / 2, wy + by + bh / 2)
        on = wait_for(lambda: "blik: tiles reorder on" in b.out[n0:], 2)
        n0 = len(b.out)
        first_on = n0
        picks = [place(3), place(1), place(4)]
        applied = wait_for(lambda: "blik: tiles order 3,1,4,2" in b.out[n0:], 2)
        seen = wait_for(lambda: colours() == "BRWG", 3)
        check("tilereorder: the bar's button, then places 3, 1, 4: the order 3,1,4,2 on screen (blue red grey "
              "green), the last tile placed by itself", on and all(picks) and applied and seen,
              (on, picks, colours(), [x for x in b.out[n0:] if "reorder" in x or "order" in x][-6:]))
        n0 = tap("alt+o")
        on = wait_for(lambda: "blik: tiles reorder on" in b.out[n0:], 2)
        steps_ok = [place(2), place(4), place(4, "right"), place(1), place(3)]
        applied = wait_for(lambda: "blik: tiles order 2,1,3,4" in b.out[n0:], 2)
        seen = wait_for(lambda: colours() == "RBWG", 3)
        check("tilereorder: alt+o, then 2, 4, a right click undoes 4, then 1, 3: the order 2,1,3,4 (red blue "
              "grey green)", on and all(steps_ok) and applied and seen,
              (on, steps_ok, colours(), [x for x in b.out[n0:] if "reorder" in x or "order" in x][-8:]))
        # the grey view tile at place 3, read before the mode dims every tile
        grey_view = colours()[2] == "W"
        n0 = tap("alt+o")
        on = wait_for(lambda: "blik: tiles reorder on" in b.out[n0:], 2)
        picked = place(2)
        undone = place(3, "right")
        n1 = tap("Escape")
        cancelled = wait_for(lambda: "blik: tiles reorder cancelled" in b.out[n1:], 2)
        kept = wait_for(lambda: colours() == "RBWG", 3)
        check("tilereorder: alt+o, a click, a right click on the grey view tile undoes it, Esc: the mode ends "
              "with the order unchanged",
              on and picked and grey_view and undone and cancelled and kept
              and not any(x.startswith("blik: tiles order ") for x in b.out[n0:]),
              (on, picked, grey_view, undone, cancelled, colours()))
        mpv_clicks = [x for x in b.out[first_on:] if x.startswith("blik: video mouse MBTN")]
        check("tilereorder: no click in the mode reached a tile's mpv, the view tile's included (T-384)",
              not mpv_clicks, mpv_clicks[:4])
    finally:
        b.stop()
        if helper:
            helper.stop()


def tileinfo_part(rig, kb):
    """T-230 (D-277) and T-231 (D-278). Three tiles from helpers (each its own socket), clips of three sizes so a
    tile's info names it: ctrl+Tab and ctrl+shift+Tab move the focus; with the controller's way of binding Tab on
    every tile's socket (`keybind Tab ...`) Tab runs the bind and moves nothing, ctrl+Tab still moves the focus; i
    shows blik's panel for the focused tile, its lines equal `mpv --no-config`'s for that clip, and they follow a
    focus move; shift+i turns mpv's stats page on and off on the focused tile."""
    drv = rig.driver_env()
    folder = SCRATCH / "tileinfo"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    sizes = ["1280x720", "960x720", "640x480"]
    clips = [folder / f"i{k + 1}.mkv" for k in range(3)]
    for c, size in zip(clips, sizes):
        sound_clip(c, size)
    want = {k + 1: info_reference(c, rig.env_for("mpv-tileinfo-ref", fresh=True), folder) for k, c in enumerate(clips)}
    env = rig.env_for("blik-video-tileinfo", fresh=True)
    cfg = str(config("tileinfo", '\n[video]\nat_end = "stay"\n'))
    win = folder / "w.sock"
    socks = [folder / f"t{k}.sock" for k in range(1, 4)]
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, f"--input-ipc-server={win}"], env)
    helpers, ipcs = [], []

    def tap(k):
        if not has_focus(drv, w):
            raise RuntimeError(f"tileinfo: blik is not focused - {k} not sent")
        kb.tap(k)

    def focus():
        return tile_rects(w)[0]

    def info_of(n, mark):
        head = f"blik: tile info {n}: "
        lines = [x for x in w.out[mark:] if x.startswith(head)]
        return lines[-1][len(head):].split(" | ") if lines else []

    try:
        ipcs.append(Ipc(win, timeout=10))
        for k, c in enumerate(clips, 1):
            helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--config", cfg,
                                 f"--input-ipc-server={socks[k - 1]}", str(c)], env))
            wait_for(lambda: len(tile_rects(w)[2]) == k, 20)
        own = [Ipc(sk, timeout=10) for sk in socks]
        ipcs.extend(own)
        wait_for(lambda: all((o.get("time-pos") or -1) > 1.0 for o in own), 20)
        wait_for(lambda: has_focus(drv, w), 10)
        for _ in range(4):
            was = focus()
            if was == 1:
                break
            tap("Tab")
            wait_for(lambda: focus() != was, 1.5)
        tap("ctrl+Tab")
        nxt = wait_for(lambda: focus() == 2, 3)
        tap("ctrl+shift+Tab")
        back = wait_for(lambda: focus() == 1, 3)
        check("tileinfo: ctrl+Tab moves the focus to the next tile, ctrl+shift+Tab back", nxt and back, focus())
        # The controller binds Tab on every tile's own socket (its info panel); here the bind pauses
        # that tile
        binds = [o.cmd("keybind", "Tab", "set pause yes").get("error") for o in own]  # the reply: bound
        if binds != ["success"] * 3:
            print(f"      keybind replies: {binds}", flush=True)
        tap("Tab")
        bound = wait_for(lambda: own[0].get("pause") is True, 3)
        stayed = focus() == 1
        tap("ctrl+Tab")
        moved = wait_for(lambda: focus() == 2, 3)
        check("tileinfo: with Tab bound on the tiles' sockets Tab runs the bind, ctrl+Tab still cycles",
              bound and stayed and moved, (bound, stayed, focus()))
        own[0].cmd("set_property", "pause", False)
        mark = len(w.out)
        tap("i")
        on2 = wait_for(lambda: all(x in info_of(2, mark) for x in want[2]), 5)
        got2 = info_of(2, mark)
        tap("ctrl+Tab")
        on3 = wait_for(lambda: all(x in info_of(3, mark) for x in want[3]), 5)
        got3 = info_of(3, mark)
        check("tileinfo: i shows blik's panel for the focused tile, mpv --no-config's values, and follows the focus",
              on2 and on3 and "blik: info on" in w.out[mark:] and len(want[2]) >= 4
              and "1/1" in got2, ([x for x in want[2] if x not in got2], [x for x in want[3] if x not in got3], got3))
        mark = len(w.out)
        tap("i")
        off = wait_for(lambda: "blik: info off" in w.out[mark:], 3)
        own[2].cmd("set_property", "pause", True)
        wait_for(lambda: own[2].get("pause") is True, 2.4)
        x, y, _, _ = window_rect(drv, w.proc.pid)
        rx, ry, rw, rh = tile_rects(w)[2][2]
        region = (int(x + rx + 10), int(y + ry + 10), int(min(400, rw - 20)), int(min(250, rh - 20)))
        before = settled(drv, region, 2.4)  # the paused tile, two grabs alike
        tap("shift+i")
        stats = differ(before, pixels_until(drv, region, lambda g: differ(before, g) > 3, 3.6))
        tap("shift+i")
        gone = differ(before, pixels_until(drv, region, lambda g: differ(before, g) < 1.5, 3.6))
        check("tileinfo: i hides it; shift+i turns mpv's stats page on and off on the focused tile",
              off and stats > 3 and gone < 1.5, (off, round(stats, 2), round(gone, 2)))
    finally:
        for ip in ipcs:
            ip.close()
        w.stop()
        for h in helpers:
            h.stop()


def clipscreens_part(rig, kb):
    """T-216 (D-291): `--clip-screens FILE` opens screen 1 of ffmpegger's list as tiles in `best`, each tile's
    label on a plate at its top left (the reference's `REF`), the status plate `screen K of M`; a list with a
    one-clip screen, more than six clips or a missing file is refused with its line number before a window
    opens; PageDown / PageUp step the screens, the cores reused where the count allows and the focus on tile
    1, nothing changing at either end; the socket's `blik-clip-screen` reads and sets the screen, and
    `loadlist FILE clip-screens` opens the screens on a picture window; without screens PageDown reaches the
    tile's mpv as before."""
    drv = rig.driver_env()
    folder = SCRATCH / "clipscreens"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for name in ("src", "crf22", "crf28", "crf34"):
        sound_clip(folder / f"{name}.mkv", "640x360", secs=20)
    shutil.copy(PICS / "cc0-camera-01.jpg", folder / "photo.jpg")
    good = folder / "screens.txt"
    good.write_text("src.mkv\tsource\ncrf22.mkv\tCRF 22  41 MB\ncrf28.mkv\tCRF 28  19 MB\n\n"
                    "src.mkv\ncrf34.mkv\n\n"
                    "crf22.mkv\tCRF 22\ncrf28.mkv\tCRF 28\ncrf34.mkv\tCRF 34\nsrc.mkv\tsource\n")
    bad = {"one": ("src.mkv\ncrf22.mkv\n\ncrf28.mkv\n\nsrc.mkv\ncrf34.mkv\n", "line 4: screen 2 has 1 clip"),
           "seven": ("".join(f"{n}.mkv\n" for n in ("src", "crf22", "crf28", "crf34", "src", "crf22", "crf28")),
                     "line 7: screen 1 has more than 6 clips"),
           "missing": ("src.mkv\nnone.mkv\tX\n", "line 2: no such file: none.mkv")}
    env = rig.env_for("blik-video-clipscreens", fresh=True)
    cfg = str(config("clipscreens", '\n[video]\nat_end = "stay"\n'))
    for name, (text, want) in bad.items():
        f = folder / f"bad-{name}.txt"
        f.write_text(text)
        r = subprocess.run([str(BLIK), "--config", cfg, "--clip-screens", str(f)], env=env, capture_output=True,
                           text=True, timeout=20, stdin=subprocess.DEVNULL)
        check(f"clipscreens: a list with {name} is refused with its line before a window opens",
              r.returncode == 2 and want in r.stderr, (r.returncode, r.stderr.strip()[-160:]))
    sock = folder / "w.sock"
    b = Proc([str(BLIK), "--verbose", "--config", cfg, "--clip-screens", str(good), f"--input-ipc-server={sock}"],
             env)
    ipc = None

    def tap(k):
        if not has_focus(drv, b):
            raise RuntimeError(f"clipscreens: blik is not focused - {k} not sent")
        kb.tap(k)

    def ups():
        return len(tile_lines(b, r"blik: tile \d+ up"))

    def screen_line(k, m, n):
        return wait_for(lambda: f"blik: clip screen {k} of {m}: {n} clips" in b.out, 8)

    def labels(n0):
        return [m.group(1) for m in (re.match(r"blik: clip label \d+: (.*)$", x) for x in b.out[n0:]) if m]

    def plates():
        """Per tile: the plate's own colour inside its padding, and its ink along the text line."""
        try:
            wx, wy, _, _ = window_rect(drv, b.proc.pid)
        except RuntimeError:  # not in sway's tree yet: no plate read
            return []
        out = []
        for (x, y, w, h) in tile_rects(b)[2]:
            corner = pixels(drv, int(wx + x + 8), int(wy + y + 8), 2, 2)
            band = pixels(drv, int(wx + x + 14), int(wy + y + 10), 60, 14)
            bg = all(abs(corner[i] - (0x1c, 0x1c, 0x20)[i % 3]) <= 8 for i in range(len(corner)))
            ink = sum(1 for i in range(0, len(band) - 2, 3) if min(band[i:i + 3]) > 170)
            out.append((bg, ink))
        return out

    try:
        n0 = 0
        opened = screen_line(1, 3, 3)
        wait_for(lambda: ups() == 3 and len(tile_rects(b)[2]) == 3, 15)
        has_focus(drv, b)  # the window in sway's tree, focused
        check("clipscreens: --clip-screens opens screen 1 of 3 as 3 tiles in best, the reference REF",
              opened and tile_layout(b) == "best" and labels(n0) == ["REF  source", "CRF 22  41 MB", "CRF 28  19 MB"],
              (tile_layout(b), labels(n0), b.out[-3:]))
        check("clipscreens: every tile of screen 1 draws its first video frame (T-318)",
              wait_for(lambda: len(tiles_drawn(b)) == 3, 15), tiles_drawn(b))
        def lit(seen):
            return len(seen) == 3 and all(bg and ink >= 8 for bg, ink in seen)
        seen = [[]]  # the last read, kept for the check (a lambda's own := would bind inside it)

        def read():
            seen[0] = plates()
            return lit(seen[0])
        wait_for(read, 6)
        check("clipscreens: each tile shows its label on a plate at its top left", lit(seen[0]), seen[0])
        ipc = Ipc(sock, timeout=10)
        check("clipscreens: the socket reads blik-clip-screen 1", ipc.get("blik-clip-screen") == 1,
              ipc.get("blik-clip-screen"))
        # D-384: a clip screen's core shows the viewer's curve; D-292: its peak is the clip's tag, never measured
        tm, peak = ipc.get("tone-mapping"), ipc.get("hdr-compute-peak")
        check("clipscreens: the focused clip screen's core tone-maps with hable and measures no peak (D-384, D-292)",
              tm == "hable" and peak in (False, "no"), (tm, peak))
        up0, n0 = ups(), len(b.out)
        tap("Page_Down")
        two = screen_line(2, 3, 2)
        wait_for(lambda: len(tile_rects(b)[2]) == 2, 5)
        check("clipscreens: PageDown shows screen 2 of 3, its two tiles the first two cores, the focus on tile 1",
              two and ups() == up0 and tile_rects(b)[0] == 1 and labels(n0) == ["REF  src.mkv", "crf34.mkv"],
              (ups(), up0, tile_rects(b)[:2], labels(n0)))
        n0 = len(b.out)
        tap("Page_Down")
        three = screen_line(3, 3, 4)
        wait_for(lambda: ups() == up0 + 2 and len(tile_rects(b)[2]) == 4, 15)
        check("clipscreens: PageDown again shows screen 3 of 3, two more cores for its four clips",
              three and ups() == up0 + 2 and len(tile_rects(b)[2]) == 4, (ups(), up0, labels(n0)))
        n0 = len(b.out)
        tap("Page_Down")
        end = wait_for(lambda: "blik: clip screen 3 of 3: the last screen" in b.out[n0:], 3)
        key_done(b, n0, 2)
        shown = tile_lines(b, r"blik: clip screen \d+ of \d+: \d+ clips")
        check("clipscreens: PageDown at the last screen says so and changes nothing",
              end and shown[-1] == "blik: clip screen 3 of 3: 4 clips" and len(tile_rects(b)[2]) == 4,
              b.out[n0:][-4:])
        n0 = len(b.out)
        tap("Page_Up")
        check("clipscreens: PageUp shows screen 2 of 3 again", screen_line(2, 3, 2), b.out[n0:][-3:])
        n0 = len(b.out)
        r = ipc.cmd("set_property", "blik-clip-screen", 1)
        one = screen_line(1, 3, 3)
        r9 = ipc.cmd("set_property", "blik-clip-screen", 9)
        check("clipscreens: set blik-clip-screen 1 shows screen 1; 9 is an invalid parameter",
              r.get("error") == "success" and one and r9.get("error") == "invalid parameter", (r, r9))
        bad_list = folder / "bad-one.txt"
        rb = ipc.cmd("loadlist", str(bad_list), "clip-screens")
        check("clipscreens: a wrong list on the socket is refused with its line, the screens kept",
              "line 4" in str(rb.get("error")) and ipc.get("blik-clip-screen") == 1, (rb, ipc.get("blik-clip-screen")))
    finally:
        if ipc:
            ipc.close()
        b.stop()
    # a picture window: the socket's list opens the screens over it
    sock2 = folder / "p.sock"
    p = Proc([str(BLIK), "--verbose", "--config", cfg, f"--input-ipc-server={sock2}", str(folder / "photo.jpg")], env)
    try:
        wait_for(lambda: p.lines("blik: showing "), 15)
        cl = Ipc(sock2, timeout=10)
        r = cl.cmd("loadlist", str(good), "clip-screens")
        on = wait_for(lambda: "blik: clip screen 1 of 3: 3 clips" in p.out, 8)
        check("clipscreens: loadlist FILE clip-screens on a picture window opens screen 1 of 3",
              r.get("error") == "success" and on, (r, p.out[-3:]))
        cl.close()
    finally:
        p.stop()
    # plain tiles: PageDown is the tile's mpv's key, as before
    t = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, str(folder / "src.mkv"), str(folder / "crf22.mkv")],
             env)
    try:
        wait_for(lambda: len(tile_lines(t, r"blik: tile \d+ up")) == 2, 15)
        if not has_focus(drv, t):
            raise RuntimeError("clipscreens: the tiles window is not focused - PageDown not sent")
        n0 = len(t.out)
        kb.tap("Page_Down")
        sent = wait_for(lambda: "blik: video key PGDWN" in t.out[n0:], 3)
        check("clipscreens: without screens PageDown goes to the focused tile's mpv",
              sent and not any(x.startswith("blik: clip screen") for x in t.out), t.out[n0:][-3:])
    finally:
        t.stop()


def clippick_part(rig, kb):
    """T-219: on clip screens `y` picks the focused tile's clip and `=` marks the screen "no visible difference";
    a new pick on a screen replaces its old one; the socket's `blik-clip-pick` (null before the first, observed as
    a property change) and `blik-clip-picks` (each screen's last pick, null where none) carry them; `--clip-picks
    FILE` appends each pick as `K<TAB>T<TAB>LABEL<TAB>PATH` or `K<TAB>same`, an existing FILE refused before a
    window opens; a pick names the clip, not the tile's place (alt+b moves it); without screens y and = reach the
    focused tile's mpv as before."""
    drv = rig.driver_env()
    folder = SCRATCH / "clippick"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for name in ("src", "crf22", "crf28", "crf34"):
        sound_clip(folder / f"{name}.mkv", "640x360", secs=20)
    good = folder / "screens.txt"
    good.write_text("src.mkv\tsource\ncrf22.mkv\tCRF 22  41 MB\ncrf28.mkv\tCRF 28  19 MB\n\n"
                    "src.mkv\ncrf34.mkv\tCRF 34\n")
    env = rig.env_for("blik-video-clippick", fresh=True)
    cfg = str(config("clippick", '\n[video]\nat_end = "stay"\n'))
    there = folder / "there.tsv"
    there.write_text("kept\n")
    r = subprocess.run([str(BLIK), "--config", cfg, "--clip-screens", str(good), "--clip-picks", str(there)], env=env,
                       capture_output=True, text=True, timeout=20, stdin=subprocess.DEVNULL)
    check("clippick: an existing --clip-picks FILE is refused before a window opens, the file kept",
          r.returncode == 2 and "already there" in r.stderr and there.read_text() == "kept\n",
          (r.returncode, r.stderr.strip()[-160:]))
    out = folder / "picks.tsv"
    sock = folder / "w.sock"
    b = Proc([str(BLIK), "--verbose", "--config", cfg, "--clip-screens", str(good), "--clip-picks", str(out),
              f"--input-ipc-server={sock}"], env)
    ipc = None

    def tap(k):
        if not has_focus(drv, b):
            raise RuntimeError(f"clippick: blik is not focused - {k} not sent")
        n0 = len(b.out)
        kb.tap(k)
        return n0

    def pick_line(n0, want):
        return wait_for(lambda: want in b.out[n0:], 5)

    def focus_to(k):
        """Tab until tile number k has the focus (the verbose focus is a tile's number, not its place)."""
        for _ in range(6):
            if tile_rects(b)[0] == k:
                return True
            n0 = tap("Tab")
            wait_for(lambda: any(x.startswith("blik: tiles ") and " focus " in x for x in b.out[n0:]), 3)
        return tile_rects(b)[0] == k

    def changes():
        with ipc.lock:
            return [e.get("data") for e in ipc.events if e.get("name") == "blik-clip-pick"]

    def src(name):
        return str(folder / name)

    try:
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) == 3 and len(tile_rects(b)[2]) == 3, 15)
        has_focus(drv, b)
        ipc = Ipc(sock, timeout=10)
        ipc.cmd("observe_property", 1, "blik-clip-pick")
        check("clippick: blik-clip-pick is null and blik-clip-picks [null, null] before the first pick",
              ipc.get("blik-clip-pick") is None and ipc.get("blik-clip-picks") == [None, None],
              (ipc.get("blik-clip-pick"), ipc.get("blik-clip-picks")))
        focus_to(2)
        n0 = tap("y")
        said = pick_line(n0, "blik: clip pick 1: tile 2 CRF 22  41 MB")
        one = {"n": 1, "screen": 1, "tile": 2, "label": "CRF 22  41 MB", "path": src("crf22.mkv")}
        seen = wait_for(lambda: one in changes(), 3)
        check("clippick: y on tile 2 picks its clip: the verbose line, blik-clip-pick, a property-change event",
              said and ipc.get("blik-clip-pick") == one and seen, (b.out[n0:][-3:], ipc.get("blik-clip-pick"), changes()))
        focus_to(3)
        n0 = tap("y")
        said = pick_line(n0, "blik: clip pick 1: tile 3 CRF 28  19 MB")
        two = {"n": 2, "screen": 1, "tile": 3, "label": "CRF 28  19 MB", "path": src("crf28.mkv")}
        check("clippick: y on tile 3 replaces screen 1's pick, blik-clip-picks [it, null]",
              said and ipc.get("blik-clip-picks") == [two, None], ipc.get("blik-clip-picks"))
        n0 = tap("Page_Down")
        wait_for(lambda: "blik: clip screen 2 of 2: 2 clips" in b.out[n0:], 8)
        wait_for(lambda: len(tile_rects(b)[2]) == 2, 5)
        n0 = tap("equal")
        said = pick_line(n0, "blik: clip pick 2: same")
        three = {"n": 3, "screen": 2, "same": True}
        check("clippick: = on screen 2 marks it the same, blik-clip-pick {n 3, screen 2, same}",
              said and ipc.get("blik-clip-pick") == three and ipc.get("blik-clip-picks") == [two, three],
              (b.out[n0:][-3:], ipc.get("blik-clip-picks")))
        # the clip, not the place: CRF 34's tile moved to place 1, y still names clip 2
        focus_to(2)
        n0 = tap("alt+b")
        wait_for(lambda: any(x.startswith("blik: tile 2 to place 1 ") for x in b.out[n0:]), 3)
        n0 = tap("y")
        said = pick_line(n0, "blik: clip pick 2: tile 2 CRF 34")
        check("clippick: y after alt+b moved the tile to place 1 still names its clip, tile 2 CRF 34",
              said and (ipc.get("blik-clip-pick") or {}).get("tile") == 2, (b.out[n0:][-3:], ipc.get("blik-clip-pick")))
        ipc.close()
        ipc = None
        # one q a tile, each waiting for its close: after the last one the window is already quitting, and a
        # further q found no focus (testpc, 0.6.87's suites)
        for _ in range(len(tile_rects(b)[2])):
            n0 = tap("q")
            wait_for(lambda: b.proc.poll() is not None or any(" closed" in x for x in b.out[n0:]), 5)
        wait_for(lambda: b.proc.poll() is not None, 10)
    finally:
        if ipc:
            ipc.close()
        b.stop()
    want = (f"1\t2\tCRF 22  41 MB\t{src('crf22.mkv')}\n1\t3\tCRF 28  19 MB\t{src('crf28.mkv')}\n2\tsame\n"
            f"2\t2\tCRF 34\t{src('crf34.mkv')}\n")
    got = out.read_text() if out.exists() else None
    check("clippick: --clip-picks FILE holds each pick a line, in order, the replaced one too", got == want,
          repr(got))
    # plain tiles: y and = are the tile's mpv's keys, as before
    t = Proc([str(BLIK), "--verbose", "--tiles", "--config", cfg, src("src.mkv"), src("crf22.mkv")], env)
    try:
        wait_for(lambda: len(tile_lines(t, r"blik: tile \d+ up")) == 2, 15)
        sent = []
        for k, name in (("y", "y"), ("equal", "=")):
            if not has_focus(drv, t):
                raise RuntimeError(f"clippick: the tiles window is not focused - {k} not sent")
            n0 = len(t.out)
            kb.tap(k)
            sent.append(wait_for(lambda: f"blik: video key {name}" in t.out[n0:], 3))
        check("clippick: without screens y and = go to the focused tile's mpv",
              all(sent) and not any(x.startswith("blik: clip pick") for x in t.out), (sent, t.out[-3:]))
    finally:
        t.stop()


def band_clip(path, crf, hdr=False, secs=10, fps=24):
    """T-217: a 640x360 clip whose frame number n is a barcode across the picture's middle (clear of the
    label plates at the top left and the status plate at the bottom left): a black band, block 0 white,
    blocks 1-12 the bits (lowest first), block 13 black. `hdr` tags it PQ / BT.2020 (D-292)."""
    f = ["noise=alls=6:allf=t", "drawbox=x=0:y=ih*11/24:w=iw:h=ih/12:color=black:t=fill",
         "drawbox=x=0:y=ih*11/24:w=iw/14:h=ih/12:color=white:t=fill"]
    for b in range(12):
        f.append(f"drawbox=x=iw*{b + 1}/14:y=ih*11/24:w=iw/14:h=ih/12:color=white:t=fill"
                 f":enable='eq(mod(floor(n/{2 ** b}),2),1)'")
    if hdr:  # as frame properties: libx264 ignores -color_trc given as an output option (mpv read bt.1886)
        f.append("setparams=color_trc=smpte2084:color_primaries=bt2020:colorspace=bt2020nc")
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                    f"testsrc2=s=640x360:r={fps}:d={secs}", "-vf", ",".join(f), "-c:v", "libx264", "-preset",
                    "veryfast", "-crf", str(crf), "-g", str(round(fps * 2)), str(path)],
                   check=True, stdin=subprocess.DEVNULL)


def band_of(grab, ww, rect, vw=640, vh=360):
    """The frame number in a band clip's tile, from a window grab (RGB rows of `ww` pixels): 14 block
    centres along the picture's middle row, light or dark against the two marker blocks. None when a marker
    is wrong (a misplaced read)."""
    x, y, w, h = rect
    s = min(w / vw, h / vh)
    pw, ph = vw * s, vh * s
    px, py = x + (w - pw) / 2, y + (h - ph) / 2
    row = int(py + ph / 2)

    def lum(k):
        cx = int(px + (k + 0.5) * pw / 14)
        vals = [sum(grab[(row * ww + c) * 3:(row * ww + c) * 3 + 3]) / 3 for c in range(cx - 2, cx + 3)]
        return sum(vals) / len(vals)
    white, black = lum(0), lum(13)
    if white - black < 60:
        return None
    mid = (white + black) / 2
    return sum(1 << b for b in range(12) if lum(b + 1) > mid)


# T-530: cliptime's copies: name, rate, seconds, offset. The rest of the list is the reference, 25 a second
CLIPTIME_COPIES = (("c50", Fraction(50), 30, 0.0), ("c2997", Fraction(30000, 1001), 30, 0.0),
                   ("c30", Fraction(30), 30, 1.5), ("later", Fraction(25), 30, -5.0), ("short", Fraction(50), 12, 0.0))


def cliptime_part(rig, kb):
    """T-530 (D-442): whole videos matched by time. Six band clips (each frame its own number, so its own
    time) on one screen: the reference at 25 a second, copies at 50, 29.97 and 30, one with an offset of +1.5 s, one that
    begins 5 s later, one that ends at 12 s. Begun at 3 s (`--clips-by-time=3`), then after a pause, three `.`,
    three `,`, Right, the socket's seeks, a play at 2x and a loop wrap every tile shows its own frame at the
    reference's moment, within half a frame at 25 a second; the one not begun holds its first frame, the ended one its last.
    While playing, one moment must exist that every tile shows, within the same 20 ms: the late one starts by itself. A second
    screen, sent to the socket, has a copy with uneven frame times: where it has no picture at the moment, the next one."""
    drv = rig.driver_env()
    folder = SCRATCH / "cliptime"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    jobs = [("ref", Fraction(25), 30, 0.0), *CLIPTIME_COPIES]
    with ThreadPoolExecutor(3) as pool:
        list(pool.map(lambda j: band_clip(folder / f"{j[0]}.mkv", 24, secs=j[2], fps=j[1]), jobs))
    # one picture in five of the reference left out, the times kept (never the first: mpv counts from a file's first)
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-i", str(folder / "ref.mkv"), "-vf", "select='not(eq(mod(n\\,5)\\,3))'",
                    "-fps_mode", "passthrough", "-c:v", "libx264", "-preset", "veryfast", "-crf", "24",
                    str(folder / "uneven.mkv")], check=True, stdin=subprocess.DEVNULL)
    lines = folder / "copies.txt"
    lines.write_text("".join(f"{n}.mkv\t{n}{chr(9) + str(o) if o else ''}\n" for n, _f, _s, o in jobs))
    (folder / "uneven.txt").write_text("ref.mkv\tref\nuneven.mkv\tuneven\n")
    env = rig.env_for("blik-video-cliptime", fresh=True)
    sock = folder / "c.sock"
    b = Proc([str(BLIK), "--verbose", "--config", str(config("cliptime")), "--clip-screens", str(lines), "--clips-by-time=3",
              f"--input-ipc-server={sock}"], env)
    ipc = None
    half = 0.02

    def bands():
        wx, wy, ww, wh = window_rect(drv, b.proc.pid)
        g = pixels(drv, wx, wy, ww, wh)
        return [band_of(g, ww, r) for r in tile_rects(b)[2]]

    def op_done(n0, name, timeout=20):
        pat = re.compile(rf"blik: clip transport {name}: spread (\S+) frames, (\d+) ms( \(not met\))?, frame (\d+)")
        got = []

        def seen():
            got[:] = [m for m in (pat.match(x) for x in b.out[n0:]) if m]
            return bool(got)
        wait_for(seen, timeout)
        return (int(got[0].group(4)), int(got[0].group(2)), got[0].group(1) == "0" and got[0].group(3) is None) if got else None

    def moments(read, at):
        """How far each tile's picture is from the moment `at` (s), an own frame it can only hold counted as right."""
        off = []
        for v, (_n, f, secs, o) in zip(read, jobs, strict=True):
            if v is None:
                off.append(None)
                continue
            last, own = round(secs * f) - 1, at + o
            held = own < 0 and v == 0 or own * f > last and v == last
            off.append(0.0 if held else round(float(v / f) - own, 4))
        return off

    def settled(op, name, want=None):
        """The op's line, then every tile on its moment on the screen: (ok, detail)."""
        n0 = len(b.out)
        op()
        done = op_done(n0, name)
        if done is None:
            return False, (name, "no line", b.out[-4:])
        got = [None]

        def right():
            got[0] = moments(bands(), done[0] / 25)
            return all(x is not None and abs(x) <= half + 0.0005 for x in got[0])
        ok = wait_for(right, 3)
        return ok and done[2] and want in (None, done[0]), {"frame": done[0], "ms": done[1], "met": done[2], "off, s": got[0]}

    def tap(k):
        if not has_focus(drv, b):
            raise RuntimeError(f"cliptime: blik is not focused - {k} not sent")
        kb.tap(k)

    def one_moment(n, until=lambda v: True, jobs=jobs):
        """`n` captures while playing, more until one is `until` (10 s): (the widest gap between what two tiles
        show, 0 when one moment is in all; the captures read; the last one)."""
        worst, read, last = 0.0, 0, None
        end = time.monotonic() + 10
        while time.monotonic() < end and (read < n or last is None or not until(last)):
            v = bands()
            if None in v:
                continue
            read, last = read + 1, v
            spans = []
            for x, (_n, f, secs, o) in zip(v, jobs, strict=True):
                lo, hi = float(x / f) - o, float((x + 1) / f) - o
                # the first frame stands since before the clip begins, the last one for ever
                spans.append((float("-inf") if x == 0 else lo, float("inf") if x == round(secs * f) - 1 else hi))
            worst = max(worst, max(a for a, _z in spans) - min(z for _a, z in spans))
        return round(worst, 4), read, last

    try:
        up = wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) == 6 and len(tile_rects(b)[2]) == 6, 20)
        if not up:
            raise RuntimeError(f"cliptime: 6 tiles not up in 20 s, blik rc {b.proc.poll()}, its last lines {b.out[-8:]}")
        has_focus(drv, b)
        ipc = Ipc(sock, timeout=10)
        begun = op_done(0, "show")
        check("cliptime: --clips-by-time=3 begins at 3 s of the reference, every tile there (T-530)",
              begun is not None and begun[0] == 75 and begun[2], (begun, b.out[-3:]))
        # the late copy (5 s) starts by itself between these captures
        worst, read, last = one_moment(40, lambda v: v[4] > 12)
        late = last and last[4]
        check("cliptime: playing, one moment is in every tile's picture, within 20 ms; the copy that begins at 5 s plays by then",
              read >= 40 and worst <= half and (late or 0) > 12, {"widest gap, s": worst, "read": read, "late copy's frame": late})
        ok, detail = settled(lambda: tap("space"), "pause")
        check("cliptime: Space pauses every tile on one moment", ok, detail)
        frame = detail["frame"] if isinstance(detail, dict) else 0
        steps = []
        for d in (1, 1, 1, -1, -1, -1):
            frame += d
            ok, detail = settled(lambda: tap("period" if d > 0 else "comma"), "step", frame)
            steps.append((ok, detail))
        check("cliptime: three . and three , are one picture of the reference each, every tile on its moment",
              all(s[0] for s in steps), [s[1] for s in steps if not s[0]][:2] or [s[1]["ms"] for s in steps])
        ok, detail = settled(lambda: tap("Right"), "seek", frame + 125)
        check("cliptime: Right is 5 s further for every tile", ok, detail)
        ok, detail = settled(lambda: ipc.cmd("seek", 1.0, "absolute"), "seek", 25)
        check("cliptime: the socket's seek to 1 s: the copy that begins at 5 s holds its first picture", ok, detail)
        ok, detail = settled(lambda: ipc.cmd("seek", 20.0, "absolute"), "seek", 500)
        check("cliptime: ... to 20 s: the copy that ended at 12 s holds its last picture", ok, detail)
        ok, detail = settled(lambda: ipc.cmd("seek", 6.0, "absolute"), "seek", 150)
        check("cliptime: ... back to 6 s: every tile there again", ok, detail)
        ipc.cmd("set_property", "speed", 2.0)
        n0 = len(b.out)
        tap("space")
        op_done(n0, "play")
        worst, read, _last = one_moment(20)
        check("cliptime: at 2x one moment is in every tile's picture, within 40 ms (20 ms of the clock)",
              read >= 15 and worst <= 2 * half, {"widest gap, s": worst, "read": read})
        ok, detail = settled(lambda: tap("space"), "pause")
        check("cliptime: ... and a pause finds every tile on one moment", ok, detail)
        ipc.cmd("set_property", "speed", 1.0)
        settled(lambda: ipc.cmd("seek", 28.5, "absolute"), "seek")
        n0 = len(b.out)
        tap("space")
        loop = op_done(n0, "loop")
        worst, read, _last = one_moment(15)
        check("cliptime: at the reference's end every tile goes back to its start and plays on together, the ended one too",
              loop is not None and loop[0] == 0 and loop[2] and read >= 10 and worst <= half,
              {"loop": loop, "widest gap, s": worst, "read": read})
        n0 = len(b.out)
        r = ipc.cmd("loadlist", str(folder / "uneven.txt"), "clip-screens-by-time", 2.0)
        shown = op_done(n0, "show")
        n0 = len(b.out)
        tap("space")
        op_done(n0, "pause")
        worst = []
        for at in (2.12, 4.0, 7.32, 9.2):
            n0 = len(b.out)
            ipc.cmd("seek", at, "absolute")
            done = op_done(n0, "seek")
            got = [None]

            def there():
                got[0] = bands()
                n = round(at * 25)
                return got[0] == [n, n + (n % 5 == 3)]
            worst.append((at, bool(done and done[2] and wait_for(there, 3)), got[0]))
        check("cliptime: loadlist FILE clip-screens-by-time 2: a copy with uneven frame times stands on the moment's picture, or on "
              "the next one where it has none", r.get("error") == "success" and shown is not None and shown[0] == 50
              and all(m for _a, m, _g in worst), {"reply": r, "show": shown, "seeks": worst})
        ipc.close()
        ipc = None
    finally:
        if ipc:
            ipc.close()
        b.stop()
    # a copy that slipped: a key of the user's input.conf jumps the focused tile, the reference, 0.15 s ahead while it plays, as an
    # hour of two clocks adds up; the copy is then behind
    mpv = folder / "mpv"
    mpv.mkdir()
    (mpv / "input.conf").write_text("F9 seek 0.15 relative+exact\n")
    pair = [jobs[0], jobs[1]]
    (folder / "pair.txt").write_text("ref.mkv\tref\nc50.mkv\tc50\n")
    b = Proc([str(BLIK), "--verbose", "--config", str(config("cliptime-slip")), f"--mpv-config={mpv}",
              "--clip-screens", str(folder / "pair.txt"), "--clips-by-time=4"], rig.env_for("blik-video-cliptime-slip", fresh=True))
    try:
        line = re.compile(r"blik: clip transport: tile 2 is -(\d+) ms from the reference, its speed \+(\S+) %")
        op_done(0, "show")
        # half a second of playing, by the reference's own picture: the key acts on a player that runs
        wait_for(lambda: (bands()[0] or 0) >= 112, 5)
        tap("F9")
        slipped = wait_for(lambda: [m for m in map(line.match, b.out) if m and m.group(2) != "0.00"], 5)
        out_by, _read, _last = one_moment(1, jobs=pair)
        back = wait_for(lambda: any("tile 2 is" in x and x.endswith("its speed +0.00 %") for x in b.out), 15)
        worst, read, _last = one_moment(30, jobs=pair)
        said = [x for x in b.out if "from the reference" in x]
        check("cliptime: a copy that fell behind while playing plays faster until it is back within 20 ms, without a pause",
              slipped and back and out_by > half and worst <= half and read >= 30
              and not any("clip transport pause" in x for x in b.out),
              {"apart then, s": out_by, "after, s": worst, "said": said})
    finally:
        b.stop()


def clipsync_part(rig, kb):
    """T-217 (D-296): one transport for a clip screen. Screen 1 holds a source, a CRF 35 encode and an HDR
    clip twice (PQ-tagged), each with its frame number as a band; screen 2 the source twice (two equal tiles).
    blik's barrier waits until every tile has drawn the target frame: after the start, a pause, five `.`,
    five `,`, a seek and the socket's ops every tile's band shows the same frame, the one blik names;
    playing at 1x and 0.25x and over three A-B loop wraps every sample of the window has the tiles within 1
    frame; HDR decodes in software, its two tiles byte-identical paused (no dither, D-318), SDR's two within 1 on a
    hardware decoder; a screen shown again resumes where it was, paused or playing; the socket's pause, seek,
    frame-step, frame-back-step, speed and time-pos act on the screen. Each core's drops per op are
    reported (D-296), with `framedrop=no` and with mpv's `vo`, never judged."""
    drv = rig.driver_env()
    folder = SCRATCH / "clipsync"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    band_clip(folder / "src.mkv", 16)
    band_clip(folder / "c35.mkv", 35)
    band_clip(folder / "hdr.mkv", 20, hdr=True)
    screens = folder / "screens.txt"
    screens.write_text("src.mkv\tsource\nc35.mkv\tCRF 35\nhdr.mkv\tHDR A\nhdr.mkv\tHDR B\n\n"
                       "src.mkv\tsource\nsrc.mkv\tsource again\n")
    env = rig.env_for("blik-video-clipsync", fresh=True)
    drops_seen = {}

    def run(framedrop, body):
        cfg = str(config(f"clipsync-{framedrop}", f'\n[video]\nat_end = "stay"\nclip_framedrop = "{framedrop}"\n'))
        sock = folder / f"{framedrop}.sock"
        b = Proc([str(BLIK), "--verbose", "--config", cfg, "--clip-screens", str(screens),
                  f"--input-ipc-server={sock}"], env)
        ipc = None
        try:
            up = wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) == 4 and len(tile_rects(b)[2]) == 4, 20)
            if not up:
                # T-381: 0.6.123's framedrop=vo blik had no window here once in 7 full runs on testpc
                raise RuntimeError(f"clipsync {framedrop}: 4 tiles not up in 20 s, blik rc {b.proc.poll()}, "
                                   f"its last lines {b.out[-8:]}")
            has_focus(drv, b)
            ipc = Ipc(sock, timeout=10)
            try:
                body(b, ipc)
            except RuntimeError as e:
                raise RuntimeError(f"{e}; clipsync {framedrop}: blik rc {b.proc.poll()}, "
                                   f"its last lines {b.out[-8:]}") from e
        finally:
            if ipc:
                ipc.close()
            b.stop()
            drops_seen[framedrop] = [sum(int(v) for v in x.rsplit(": ", 1)[1].split()) for x in
                                     b.lines("blik: clip drops ")]

    def tap(b, k):
        if not has_focus(drv, b):
            raise RuntimeError(f"clipsync: blik is not focused - {k} not sent")
        n0 = len(b.out)
        kb.tap(k)
        return n0

    def op_done(b, n0, name, timeout=10):
        """The op's line after n0: (spread, frame, met), or None."""
        pat = re.compile(rf"blik: clip transport {name}: spread (\S+) frames, \d+ ms( \(not met\))?, frame (\d+)")
        got = []

        def seen():
            for x in b.out[n0:]:
                m = pat.match(x)
                if m:
                    got.append((m.group(1), int(m.group(3)), m.group(2) is None))
                    return True
            return False
        wait_for(seen, timeout)
        return got[0] if got else None

    def grab(b):
        wx, wy, ww, wh = window_rect(drv, b.proc.pid)
        return pixels(drv, wx, wy, ww, wh), ww

    def bands(b):
        g, ww = grab(b)
        return [band_of(g, ww, r) for r in tile_rects(b)[2]]

    def watch_show(b, n0, timeout=15):
        """A screen change from n0 watched to its show line: (the line as op_done gives it, the window captures
        before it as (the tile count of blik's last layout line, the bands read through that layout)). A tile
        still undrawn reads None and is left out. T-359: a capture taken before blik laid out the new screen
        reads the screen being left, through its own layout; the caller tells the two apart by the count."""
        pat = re.compile(r"blik: clip transport show: spread (\S+) frames, \d+ ms( \(not met\))?, frame (\d+)")
        got, seen = [], []

        def done():
            for x in b.out[n0:]:
                m = pat.match(x)
                if m:
                    got.append((m.group(1), int(m.group(3)), m.group(2) is None))
                    return True
            rects = tile_rects(b)[2]
            g, ww = grab(b)
            seen.append((len(rects), [f for f in (band_of(g, ww, r) for r in rects) if f is not None]))
            return False
        wait_for(done, timeout)
        return (got[0] if got else None), seen

    def way_frames(way, tiles):
        """The frames read on the way back through the shown screen's layout (`tiles` tiles), and those read
        through the left screen's (its own picture, still up until blik's frame of the new layout)."""
        on = sorted({f for n, v in way if n == tiles for f in v})
        left = sorted({f for n, v in way if n != tiles for f in v})
        return on, left

    def shows(b, frame, timeout=3):
        """Every tile's band shows `frame` (a capture can trail blik's draw by a refresh)."""
        last = [None]

        def ok():
            last[0] = bands(b)
            return all(v == frame for v in last[0])
        return wait_for(ok, timeout), last[0]

    def in_step(b, n=20):
        """`n` window captures while playing: (captures with every tile within 1 frame, captures read, worst)."""
        good, read, worst = 0, 0, 0
        for _ in range(n):
            v = bands(b)
            if None in v:
                continue
            read += 1
            sp = max(v) - min(v)
            worst = max(worst, sp)
            good += sp <= 1
        return good, read, worst

    def main_body(b, ipc):
        start = op_done(b, 0, "show", 20)
        check("clipsync: --clip-screens starts every tile at frame 0 through the barrier (spread 0, met)",
              start is not None and start[0] == "0" and start[1] == 0 and start[2], (start, b.out[-4:]))
        dec = b.lines("blik: clip tile ")
        hdr_sw = sum(1 for x in dec if x.endswith("decoder: HDR, in software (D-292)"))
        sdr = sum(1 for x in dec if x.endswith("decoder: SDR (D-292)"))
        check("clipsync: the two HDR tiles decode in software, the two SDR tiles on mpv's choice (D-292)",
              hdr_sw == 2 and sdr == 2, dec)
        good, read, worst = in_step(b, 12)
        check("clipsync: playing after the start, every capture has the tiles within 1 frame",
              read >= 8 and good == read, (good, read, worst))
        n0 = tap(b, "space")
        p = op_done(b, n0, "pause")
        ok, seen = shows(b, p[1] if p else -1)
        check("clipsync: Space pauses every tile on one frame, the frame blik names (spread 0, met)",
              p is not None and p[0] == "0" and p[2] and ok, (p, seen))
        # D-292: the two HDR tiles (places 3, 4) byte-identical paused; SDR's tiles in screen 2
        g, ww = grab(b)
        rects = tile_rects(b)[2]

        def pic(r, vw=640, vh=360):
            """Every 7th row of the middle of a tile's picture from the last grab `g`: rows 30-70 % and
            columns 10-90 % of the letterboxed picture, clear of the label plate (top left), the window's
            status plate (bottom left) and the focus outline (the tile's edge)."""
            x, y, w, h = r
            s = min(w / vw, h / vh)
            pw, ph = vw * s, vh * s
            px, py = x + (w - pw) / 2, y + (h - ph) / 2
            x0, x1 = int(px + pw * 0.1), int(px + pw * 0.9)
            return [(yy, g[(yy * ww + x0) * 3:(yy * ww + x1) * 3])
                    for yy in range(int(py + ph * 0.3), int(py + ph * 0.7), 7)]

        def differ(a, b):
            """(the largest byte difference, bytes that differ, the share of the picture's width
            and height where the largest is) between two tiles' `pic` rows; 999 when the shapes differ."""
            if len(a) != len(b) or any(len(x[1]) != len(y[1]) for x, y in zip(a, b)):
                return 999, None, None
            big, n, at = 0, 0, None
            for k, ((_, ra), (_, rb)) in enumerate(zip(a, b)):
                for j, (x, y) in enumerate(zip(ra, rb)):
                    d = abs(x - y)
                    n += d > 0
                    if d > big:
                        big, at = d, (round(0.1 + 0.8 * (j // 3) / max(1, len(ra) // 3), 2),
                                      round(0.3 + 0.4 * k / max(1, len(a)), 2))
            return big, n, at
        # mpv draws both alike, and since D-318 eframe adds no dither by screen position (T-245: it moved
        # in-between values by 1, 3586 bytes); vaapi showed one HDR source 47 apart (S29b)
        diff = differ(pic(rects[2]), pic(rects[3]))
        check("clipsync: the HDR source's two tiles show byte-identical paused (software, D-292, no dither "
              "D-318)", diff[0] == 0, diff)
        frame = p[1] if p else 0
        for k in range(1, 6):
            n0 = tap(b, "period")
            s = op_done(b, n0, "step")
            ok, seen = shows(b, frame + k)
            if not (s and s[0] == "0" and s[1] == frame + k and ok):
                break
        check("clipsync: five . move every tile one frame each, every band on blik's frame",
              s is not None and s[1] == frame + 5 and ok, (s, seen, frame))
        for k in range(4, -1, -1):
            n0 = tap(b, "comma")
            s = op_done(b, n0, "step")
            ok, seen = shows(b, frame + k)
            if not (s and s[0] == "0" and s[1] == frame + k and ok):
                break
        check("clipsync: five , move every tile back one frame each", s is not None and s[1] == frame and ok,
              (s, seen, frame))
        n0 = tap(b, "Right")
        s = op_done(b, n0, "seek")
        want = min(frame + 5 * 24, 239)
        ok, seen = shows(b, want)
        check("clipsync: Right seeks every tile exactly 5 s (120 frames) on, spread 0", s is not None and
              s[1] == want and s[0] == "0" and ok, (s, seen, want))
        # 0.25x: { twice, then Space plays
        for _ in range(2):
            n0 = tap(b, "shift+bracketleft")
            wait_for(lambda: any(x.startswith("blik: clip transport speed") for x in b.out[n0:]), 3)
        slow = b.lines("blik: clip transport speed")[-1:]
        n0 = tap(b, "space")
        op_done(b, n0, "play")
        good, read, worst = in_step(b, 12)
        check("clipsync: { twice plays at 0.25x, every capture within 1 frame", slow == [
              "blik: clip transport speed 0.250"] and read >= 8 and good == read, (slow, good, read, worst))
        tap(b, "BackSpace")
        # an A-B loop of about a second, three wraps, each from spread 0, every capture inside A..B
        n0 = tap(b, "l")
        wait_for(lambda: any("loop: A at frame" in x for x in b.out[n0:]), 3)
        a = int(re.search(r"A at frame (\d+)", b.lines("blik: clip transport loop: A")[-1]).group(1))
        wait_for(lambda: (bands(b)[0] or 0) >= a + 24, 4)
        n0 = tap(b, "l")
        wait_for(lambda: any("loop: frames" in x for x in b.out[n0:]), 3)
        m = re.search(r"frames (\d+) to (\d+)", b.lines("blik: clip transport loop: frames")[-1])
        lo, hi = int(m.group(1)), int(m.group(2))
        wraps = []
        wait_for(lambda: len([x for x in b.out[n0:] if x.startswith("blik: clip transport loop: spread")]) >= 3, 15)
        for x in b.out[n0:]:
            mm = re.match(r"blik: clip transport loop: spread (\S+) frames, \d+ ms( \(not met\))?, frame (\d+)", x)
            if mm:
                wraps.append((mm.group(1), int(mm.group(3)), mm.group(2) is None))
        good, read, worst = in_step(b, 12)
        inside = all(lo <= (v or lo) <= hi + 1 for v in bands(b))
        check("clipsync: an A-B loop wraps every tile three times, each from A at spread 0, playing within 1 frame",
              len(wraps) >= 3 and all(w == ("0", lo, True) for w in wraps[:3]) and read >= 8 and good == read
              and inside, (wraps[:3], lo, hi, good, read, worst))
        n0 = tap(b, "l")
        wait_for(lambda: any("loop: the whole clip" in x for x in b.out[n0:]), 3)
        # the socket: pause, an absolute seek, steps, the speed, time-pos (the reference's)
        n0 = len(b.out)
        r1 = ipc.cmd("set_property", "pause", True)
        sp = op_done(b, n0, "pause")
        n0 = len(b.out)
        r2 = ipc.cmd("seek", 2, "absolute")
        sk = op_done(b, n0, "seek")
        ok48, seen48 = shows(b, 48)
        n0 = len(b.out)
        r3 = ipc.cmd("frame-step")
        st = op_done(b, n0, "step")
        n0 = len(b.out)
        r4 = ipc.cmd("frame-back-step")
        bk = op_done(b, n0, "step")
        tp = ipc.get("time-pos")
        n0 = len(b.out)
        r5 = ipc.cmd("set_property", "speed", 0.5)
        spd = wait_for(lambda: "blik: clip transport speed 0.500" in b.out[n0:], 3)
        ipc.cmd("set_property", "speed", 1)
        check("clipsync: the socket's pause, seek 2 absolute, frame-step, frame-back-step and speed act on the "
              "screen; time-pos is the reference's",
              all(r.get("error") == "success" for r in (r1, r2, r3, r4, r5)) and sp is not None and sk is not None
              and sk[1] == 48 and ok48 and st is not None and st[1] == 49 and bk is not None and bk[1] == 48
              and spd and isinstance(tp, (int, float)) and abs(tp * 24 - 48) < 0.6,
              (sp, sk, seen48, st, bk, tp, spd))
        # a screen shown again: paused at 48 stays paused at 48; playing resumes playing
        n0 = tap(b, "Page_Down")
        two = op_done(b, n0, "show", 15)
        wait_for(lambda: len(tile_rects(b)[2]) == 2, 5)
        n0 = tap(b, "Page_Up")
        back, way = watch_show(b, n0)
        wait_for(lambda: len(tile_rects(b)[2]) == 4, 5)
        ok, seen = shows(b, 48, 4)
        # still paused: the reference's band does not move off 48 within a second
        left = not never(lambda: (bands(b)[0] or 48) != 48, 1.0, "measured: 1 s in which a paused band stays")
        check("clipsync: a paused screen shown again is back at its frame, still paused (h128)",
              two is not None and two[1] == 0 and back is not None and back[1] == 48 and ok and not left,
              (two, back, seen, left))
        # T-359: only the captures through screen 1's layout show screen 1; the ones before it read screen 2,
        # which plays from frame 0 (a screen never shown before starts playing), so its frame 1 is no stray
        on, left = way_frames(way, 4)
        stray = [f for f in on if f != 48]
        print(f"NOTE  T-359 paused way back: {len(way)} captures, through screen 1's layout {on}, "
              f"through screen 2's {left}", flush=True)
        check("clipsync: on its way back a paused screen's tiles draw no frame but the one it was left on (h129 2c)",
              back is not None and not stray, (back, len(way), stray, left))
        n0 = tap(b, "space")
        op_done(b, n0, "play")
        wait_for(lambda: (bands(b)[0] or 0) >= 60, 4)
        n0 = tap(b, "Page_Down")
        op_done(b, n0, "show", 15)
        # D-292 for SDR: screen 2's two source tiles, paused
        n0 = tap(b, "space")
        op_done(b, n0, "pause")
        g, ww = grab(b)
        rects = tile_rects(b)[2]
        sdiff = differ(pic(rects[0]), pic(rects[1]))
        # S29b's hardware bound (1, mpv's own frames); eframe's dither is off (D-318)
        check("clipsync: the SDR source's two tiles differ by at most 1 level paused (S29b's hardware bound, "
              "no dither D-318)", sdiff[0] <= 1, sdiff)
        n0 = tap(b, "Page_Up")
        back, way = watch_show(b, n0)
        wait_for(lambda: len(tile_rects(b)[2]) == 4, 5)
        f0 = (bands(b)[0] or 0)
        moving = wait_for(lambda: (bands(b)[0] or 0) >= f0 + 12, 3)
        # T-359: blik prints the show line in the frame it sends the resume, so a frame past the one it resumes
        # from is drawn after the line and a capture that reads it only read the line late; h129's fault was a
        # run from frame 0 up to it, so the strays are the frames before it, through screen 1's layout
        on, left = way_frames(way, 4)
        stray = [f for f in on if back is None or f < back[1]]
        print(f"NOTE  T-359 playing way back: {len(way)} captures, through screen 1's layout {on}, "
              f"through screen 2's {left}", flush=True)
        check("clipsync: a playing screen shown again resumes playing from about where it was, drawing no frame "
              "on its way back but the one it resumes from (h129 2c)",
              back is not None and back[1] >= 60 and moving and not stray, (back, f0, len(way), stray, left))

    run("no", main_body)

    def vo_body(b, ipc):
        op_done(b, 0, "show", 20)
        in_step(b, 20)
        n0 = tap(b, "space")
        op_done(b, n0, "pause")

    run("vo", vo_body)
    print(f"NOTE  clipsync: drops summed per op over the tiles, framedrop=no {drops_seen.get('no')}, "
          f"framedrop=vo {drops_seen.get('vo')} (D-296: reported, not judged)", flush=True)


def clipback_part(rig, kb):
    """T-266 (D-308, D-311): a clip screen's frame ring. One screen of two band clips (the source and a CRF 35
    encode) under a 64 MiB budget, a few frames a tile at the rig's window: the ring's size is the budget over
    the tiles and one frame's bytes. Paused, as many `.` as the ring holds go through the barrier; then each
    `,` within the ring is shown from it (blik's step line names both tiles from the ring), every tile's band
    on the frame blik names, key to screen by the median within 1.25x of a step forward; the next `,`, past
    the ring, lands through the barrier's exact seek. Played about a second and paused, the frames counted
    while playing (D-311's keys) step back from the ring with every band right. A zoom drops the kept
    frames: the screen walks to its frame through the barrier. Every ring line's bytes stay within the
    budget."""
    drv = rig.driver_env()
    folder = SCRATCH / "clipback"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    band_clip(folder / "src.mkv", 16)
    band_clip(folder / "c35.mkv", 35)
    screens = folder / "screens.txt"
    screens.write_text("src.mkv\tsource\nc35.mkv\tCRF 35\n")
    budget_mib = 64
    cfg = str(config("clipback", f'\n[video]\nat_end = "stay"\nclip_back_frames_mib = {budget_mib}\n'))
    sock = folder / "clipback.sock"
    env = rig.env_for("blik-video-clipback", fresh=True)
    step_pat = re.compile(r"blik: clip transport (\w+): spread (\S+) frames, \d+ ms( \(not met\))?, frame (\d+)"
                          r"(, kept: (\d+) tiles from the ring)?")

    def tap(b, k):
        if not has_focus(drv, b):
            raise RuntimeError(f"clipback: blik is not focused - {k} not sent")
        n0 = len(b.out)
        t0 = time.monotonic()
        kb.tap(k)
        return n0, t0

    def op_done(b, n0, name, timeout=10):
        """The op's line after n0: (spread, frame, met, tiles from the ring or None), or None."""
        got = []

        def seen():
            for x in b.out[n0:]:
                m = step_pat.match(x)
                if m and m.group(1) == name:
                    got.append((m.group(2), int(m.group(4)), m.group(3) is None,
                                int(m.group(6)) if m.group(6) else None))
                    return True
            return False
        wait_for(seen, timeout)
        return got[0] if got else None

    def bands(b):
        wx, wy, ww, wh = window_rect(drv, b.proc.pid)
        g = pixels(drv, wx, wy, ww, wh)
        return [band_of(g, ww, r) for r in tile_rects(b)[2]]

    def shown_at(b, frame, t0, timeout=3):
        """(seconds from t0 until every tile's band shows `frame`, None when it never does; the last read)."""
        last = [None]

        def ok():
            last[0] = bands(b)
            return all(v == frame for v in last[0])
        if not wait_for(ok, timeout):
            return None, last[0]
        return time.monotonic() - t0, last[0]

    def steps(b, key, frames, from_ring):
        """One `key` per frame of `frames`: (key-to-screen seconds of each, the first miss or None). A step's
        line must name the frame at spread 0, met, from the ring (both tiles) or not, and the bands show it."""
        took = []
        for f in frames:
            n0, t0 = tap(b, key)
            s = op_done(b, n0, "step")
            dt, seen = shown_at(b, f, t0)
            ring_ok = s is not None and (s[3] == 2 if from_ring else s[3] is None)
            if not (s and s[0] == "0" and s[1] == f and s[2] and ring_ok and dt is not None):
                return took, (f, s, seen)
            took.append(dt)
        return took, None

    b = Proc([str(BLIK), "--verbose", "--config", cfg, "--clip-screens", str(screens),
              f"--input-ipc-server={sock}"], env)
    try:
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) == 2 and len(tile_rects(b)[2]) == 2, 20)
        start = op_done(b, 0, "show", 20)
        n0, _ = tap(b, "space")
        p = op_done(b, n0, "pause")
        made = [re.match(r"blik: clip ring made: (\d+) frames at (\d+)x(\d+) ", x)
                for x in b.lines("blik: clip ring made: ")][-2:]
        caps = [(int(m.group(1)), int(m.group(2)), int(m.group(3))) for m in made if m]
        want_caps = [budget_mib * 1024 * 1024 // 2 // (w * h * 4) for _, w, h in caps]
        cap = min((c for c, _, _ in caps), default=0)
        check(f"clipback: each tile's ring holds {budget_mib} MiB over 2 tiles at its target's size (>= 3 frames)",
              len(caps) == 2 and [c for c, _, _ in caps] == want_caps and cap >= 3, (caps, want_caps, start, p))
        if not (p and cap >= 3):
            return
        frame = p[1]
        top = frame + cap
        # T-372: the ring found empty in testpc's full suite; a window size change clears it with no line
        # (clip_view's new fit, or a new target), so a miss names the window then and now, the rig's windows
        # and blik's ring lines since the forward steps
        rect0, wins0, n_fwd = window_rect(drv, b.proc.pid), rig_windows(drv), len(b.out)

        def story():
            ring = [x for x in b.out[n_fwd:] if x.startswith("blik: clip ring")]
            made = [x for x in ring if " made: " in x or " let go " in x]
            stops = [x for x in b.out if " frame count stopped " in x]
            return {"window": (rect0, window_rect(drv, b.proc.pid)), "windows": (wins0, rig_windows(drv)),
                    "ring made / let go": made, "ring last": [x for x in ring if x not in made][-4:],
                    "count stops": stops[-4:], "drops": [x for x in b.out if " drop" in x and "clip" in x][-4:]}
        fwd, miss_f = steps(b, "period", range(frame + 1, top + 1), False)
        check(f"clipback: {cap} . step every tile forward through the barrier, every band on blik's frame",
              miss_f is None, (miss_f, frame))
        back, miss_b = steps(b, "comma", range(top - 1, frame, -1), True)
        check(f"clipback: {cap - 1} , within the ring are shown from it on both tiles, every band on blik's frame",
              miss_b is None, (miss_b, top, story() if miss_b else None))
        mf = statistics.median(fwd) if fwd else None
        mb = statistics.median(back) if back else None
        ms = lambda xs: [round(x * 1000) for x in xs]  # noqa: E731
        check("clipback: a step back from the ring reaches the screen within 1.25x of a step forward, by the "
              "median and the slowest (key to screen)", mf is not None and mb is not None and mb <= 1.25 * mf
              and max(back) <= 1.25 * max(fwd), ("back", ms(back), "forward", ms(fwd)))
        if miss_b:
            print(f"NOTE  clipback: T-372 ring story {story()}", flush=True)
        _, miss_p = steps(b, "comma", [frame], False)
        check("clipback: the next , past the ring lands through the barrier's exact seek, every band on its frame",
              miss_p is None, miss_p)
        # played about a second: an event on screen (every band 24 frames on), never a fixed sleep
        n0, _ = tap(b, "space")
        pl = op_done(b, n0, "play")
        on = (pl[1] if pl else frame) + 24
        wait_for(lambda: all(v is not None and v >= on for v in bands(b)), 5)
        n0, _ = tap(b, "space")
        p2 = op_done(b, n0, "pause")
        k = min(cap - 1, 5)
        at = p2[1] if p2 else -1
        _, miss_c = steps(b, "comma", range(at - 1, at - 1 - k, -1), True)
        stopped = b.lines("blik: clip tile ")
        stopped = [x for x in stopped if " frame count stopped " in x]
        check(f"clipback: after playing, {k} , step back over the frames counted while playing, from the ring "
              "on both tiles, every band right (D-311)", p2 is not None and miss_c is None,
              (miss_c, p2, stopped, story() if miss_c else None))
        # a zoom drops the kept frames: the screen walks to its frame through the barrier, zoomed and back
        shown = at - k
        n0, t0 = tap(b, "alt+shift+equal")
        z = op_done(b, n0, "step")
        dt, seen = shown_at(b, shown, t0)
        n1, t1 = tap(b, "alt+BackSpace")
        dt1, seen1 = shown_at(b, shown, t1)
        check("clipback: a zoom over frames from the ring walks every tile to that frame through the barrier, "
              "and Alt+BS keeps it", z is not None and z[1] == shown and z[0] == "0" and z[3] is None
              and dt is not None and dt1 is not None, (z, seen, seen1, shown))
        rings = [re.match(r"blik: clip ring (\d+) frames, (\d+) bytes of (\d+) bytes", x)
                 for x in b.lines("blik: clip ring ") if " made: " not in x]
        rings = [(int(m.group(2)), int(m.group(3))) for m in rings if m]
        check("clipback: the rings' bytes never pass the budget",
              rings and all(u <= cap_b == budget_mib * 1024 * 1024 for u, cap_b in rings),
              (max(rings) if rings else None, len(rings)))
        print(f"NOTE  clipback: key to screen, step forward {round(mf * 1000) if mf else None} ms, back from the "
              f"ring {round(mb * 1000) if mb else None} ms (median); {len(stopped)} count stops", flush=True)
    finally:
        b.stop()
    # T-372 (D-364): a count stopped while playing is anchored again by the next op's exact seek, so the steps
    # after a pause are kept. The trigger: a screen shown plays, and at 4x every wrap of the whole-clip loop
    # (an exact seek to frame 0, then play) renders frame 1 while blik's `time-pos` still names 0 (testpc,
    # 2026-11-24: tile 2 at 3 of 3 wraps, tile 1 at 1 of 3, 0.6.123 and the fix alike). On 0.6.123 the pause
    # left that count stopped and no step after it was kept. How often a wrap does it depends on the box: 29 of 80 on a
    # loaded testpc (2026-12-23), and none of the 3 that fit in 9 s of a 10 s clip once. So clips of 4 s, a wrap a second,
    # and up to 20 of them; the wait ends at the first.
    band_clip(folder / "short.mkv", 16, secs=4)
    band_clip(folder / "short35.mkv", 35, secs=4)
    short = folder / "short.txt"
    short.write_text("short.mkv\tsource\nshort35.mkv\tCRF 35\n")
    cfg_vo = str(config("clipback-4x", f'\n[video]\nat_end = "stay"\nclip_back_frames_mib = {budget_mib}\n'))
    b = Proc([str(BLIK), "--verbose", "--config", cfg_vo, "--clip-screens", str(short),
              f"--input-ipc-server={folder / 'clipback-4x.sock'}"], env)
    try:
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) == 2 and len(tile_rects(b)[2]) == 2, 20)
        op_done(b, 0, "show", 20)
        for _ in range(2):
            n0, _ = tap(b, "shift+bracketright")
            wait_for(lambda n0=n0: any(x.startswith("blik: clip transport speed") for x in b.out[n0:]), 3)
        fast = b.lines("blik: clip transport speed")[-1:]
        n_fast = len(b.out)

        def stopped_after_wrap():
            wrapped = False
            for x in b.out[n_fast:]:
                wrapped = wrapped or x.startswith("blik: clip transport loop: spread")
                if wrapped and " frame count stopped " in x:
                    return True
            return False
        came = wait_for(stopped_after_wrap, 20)
        n0, _ = tap(b, "space")
        p3 = op_done(b, n0, "pause")
        stops = [x for x in b.out[n_fast:n0] if " frame count stopped " in x]
        print(f"NOTE  clipback: T-372 4x: {len(b.lines('blik: clip transport loop: spread'))} wraps, "
              f"{len(stops)} count stops before the pause {p3}", flush=True)
        check("clipback: a screen played at 4x wraps its loop and a tile's frame count stops there (the case "
              "below needs one)", fast == ["blik: clip transport speed 4.000"] and came
              and p3 is not None, (fast, stops[-2:], p3, [x for x in b.out[n_fast:] if "clip " in x][-8:]))
        miss_f = miss_r = "not run: no pause line or no count stopped"
        at = p3[1] if p3 else None
        if p3 and came:
            _, miss_f = steps(b, "period", range(at + 1, at + 4), False)
            _, miss_r = steps(b, "comma", range(at + 2, at, -1), True)
        check("clipback: after a count stopped while playing, the pause anchors it again: 3 . kept, 2 , back "
              "from the ring on both tiles, every band right (D-364)", miss_f is None and miss_r is None,
              (miss_f, miss_r, at, [x for x in b.out[n0:] if " frame count stopped " in x][-2:]))
    finally:
        b.stop()


def clipzoom_part(rig, kb, ptr):
    """T-218: a clip screen's one view and the flash. Screen 1 holds the band source three times and a CRF 35
    encode, paused. Alt++ ten times (2x) and ten more (4x) zoom every tile about its centre: over a grid of
    each tile the picture is its own unzoomed picture at the source point c + (r - c) / 2^z, at least twice as
    close as at a zoom 0.2 lower (T-247), and the source's three tiles show alike; Alt+BS gives the unzoomed picture back. Ctrl+wheel ten notches over a
    point of tile 2 zooms every tile 2x about that point (the same place in each tile); a Ctrl+drag pans every
    tile by the drag. Holding `b` on the encode's tile shows the reference's picture in its place, its own
    again on release; `b` never reaches the tile's mpv (its `deband` stays off)."""
    import threading  # noqa: PLC0415
    from bench_kit.vkbd import BUTTONS, _ms, _u32  # noqa: PLC0415 - the pointer's button down / up, no API
    drv = rig.driver_env()
    folder = SCRATCH / "clipzoom"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    band_clip(folder / "src.mkv", 16)
    band_clip(folder / "c35.mkv", 35)
    screens = folder / "screens.txt"
    screens.write_text("src.mkv\tsource\nsrc.mkv\tsource B\nc35.mkv\tCRF 35\nsrc.mkv\tsource C\n")
    env = rig.env_for("blik-video-clipzoom", fresh=True)
    cfg = str(config("clipzoom", '\n[video]\nat_end = "stay"\n'))
    sock = folder / "zoom.sock"
    b = Proc([str(BLIK), "--verbose", "--config", cfg, "--clip-screens", str(screens),
              f"--input-ipc-server={sock}"], env)
    ipc = None
    # sample points as shares of a tile's picture: clear of the label plate (top left), the window's status
    # plate (bottom left) and the focus outline
    points = [(x / 20, y / 20) for x in range(3, 18, 2) for y in range(5, 17, 2)]

    def tap(k):
        if not has_focus(drv, b):
            raise RuntimeError(f"clipzoom: blik is not focused - {k} not sent")
        n0 = len(b.out)
        kb.tap(k)
        return n0

    def grab():
        wx, wy, ww, wh = window_rect(drv, b.proc.pid)
        return pixels(drv, wx, wy, ww, wh), ww, (wx, wy)

    def patch(g, ww, x, y, r):
        """The mean RGB and the range of luma over a (2r+1) square at window pixel (x, y)."""
        px = [g[(yy * ww + xx) * 3:(yy * ww + xx) * 3 + 3] for yy in range(int(y) - r, int(y) + r + 1)
              for xx in range(int(x) - r, int(x) + r + 1)]
        mean = [sum(c[k] for c in px) / len(px) for k in range(3)]
        lum = [sum(c) / 3 for c in px]
        return mean, max(lum) - min(lum)

    def at(rect, s):
        x, y, w, h = rect
        return x + s[0] * w, y + s[1] * h

    def rgb(g, ww, x, y):
        """The RGB at window pixel (x, y) of a grab, read bilinearly between its four pixels."""
        x0, y0 = int(x), int(y)
        fx, fy = x - x0, y - y0
        a, b = (y0 * ww + x0) * 3, ((y0 + 1) * ww + x0) * 3
        return [g[a + k] * (1 - fx) * (1 - fy) + g[a + 3 + k] * fx * (1 - fy) + g[b + k] * (1 - fx) * fy
                + g[b + 3 + k] * fx * fy for k in range(3)]

    def misfit(g0, g1, ww, rect, centre, z, shift=(0.0, 0.0)):
        """The mean RGB difference between the grab `g1` at the points r of a 36 x 26 grid of the tile (x 0.15
        to 0.85, y 0.25 to 0.75: clear of the label plate, the status plate and the focus outline) and the
        earlier grab `g0` at the source point centre + (r - centre - shift) / 2^z, read between g0's pixels
        (shares of the tile; a source point under a plate is left out). On desktop's grabs of six runs it was
        3.1-5.6 at the zoom blik showed and 12.6 or more at 0.2 off; a grab taken before the 4x frame was on
        screen (3.7x) gave 9.5 at 4x and 7.8 at 3.48x. It reads the whole picture: the edges
        this check read before (T-247) were mostly the barcode band's, whose bottom edge is the tile's centre and
        stays put at every zoom, and testsrc2's noise squares, split into more steps at 2x than at 1x."""
        x, y, w, h = rect
        tot = n = 0
        for i in range(36):
            for j in range(26):
                r = (0.15 + 0.02 * i, 0.25 + 0.02 * j)
                s = [centre[k] + (r[k] - centre[k] - shift[k]) / 2 ** z for k in (0, 1)]
                if not (0.1 < s[0] < 0.9 and 0.2 < s[1] < 0.8):
                    continue
                p1 = rgb(g1, ww, x + r[0] * w, y + r[1] * h)
                p0 = rgb(g0, ww, x + s[0] * w, y + s[1] * h)
                tot += sum(abs(a - c) for a, c in zip(p1, p0)) / 3
                n += 1
        return round(tot / n, 1) if n >= 200 else None

    def alike(g, ww, ra, rb):
        """The largest mean difference over the sample points of two tiles (7x7 patches)."""
        return max(max(abs(a - c) for a, c in zip(patch(g, ww, *at(ra, r), 3)[0], patch(g, ww, *at(rb, r), 3)[0]))
                   for r in points)

    def zoomed(g0, ww, rects, centre, z, shift=(0.0, 0.0)):
        """A new grab and each tile's misfit against `g0` at that zoom: the source tiles (1, 2, 4), the encode's (3)."""
        g1, _, _ = grab()
        res = [misfit(g0, g1, ww, r, centre, z, shift) for r in rects]
        return g1, res

    def all_match(res):
        """Every tile shows g0's picture at the zoom asked: a misfit of at most 8 (3.1-5.6 measured)."""
        return all(d is not None and d <= 8.0 for d in res)

    def none_match(res, control):
        """The control: the same grab against a zoom 0.2 off misfits at least twice as much in every tile."""
        return all(c is not None and d is not None and c >= 2 * d for d, c in zip(res, control))

    try:
        wait_for(lambda: len(tile_lines(b, r"blik: tile \d+ up")) == 4 and len(tile_rects(b)[2]) == 4, 20)
        has_focus(drv, b)
        ipc = Ipc(sock, timeout=10)
        wait_for(lambda: b.lines("blik: clip transport show"), 20)
        n0 = tap("space")
        n_pause = n0
        wait_for(lambda: any(x.startswith("blik: clip transport pause") for x in b.out[n0:]), 10)
        rects = tile_rects(b)[2]
        g0, ww, (wx, wy) = grab()
        out = []
        for z, label in ((1, "2x"), (2, "4x")):
            n0 = len(b.out)
            for _ in range(10):
                tap("alt+shift+equal")
            want = f"blik: clip view zoom {z:.2f} pan 0.000 0.000"
            line = wait_for(lambda: want in b.out[n0:], 5)
            got = [None, None, None]

            def ready():
                # the frame at the zoom asked is on screen: a grab before it (3.7x for 4x) fits a lower zoom
                got[0] = zoomed(g0, ww, rects, (0.5, 0.5), z)
                g1 = got[0][0]
                got[1] = max(alike(g1, ww, rects[0], rects[k]) for k in (1, 3))
                got[2] = [misfit(g0, g1, ww, r, (0.5, 0.5), z - 0.2) for r in rects]
                return all_match(got[0][1]) and got[1] <= 3 and none_match(got[0][1], got[2])
            wait_for(ready, 4)
            out.append((label, line, got[0][1], got[1], "control", got[2]))
        check("clipzoom: Alt++ zooms every tile about its centre at 2x and 4x, the same source pixel at the "
              "same place, the source's three tiles alike (a zoom 0.2 off fails the same grab)",
              all(line and all_match(res) and same <= 3 and none_match(res, c) for _, line, res, same, _, c in out),
              out)
        n0 = tap("alt+BackSpace")
        reset = wait_for(lambda: "blik: clip view zoom 0.00 pan 0.000 0.000" in b.out[n0:], 5)
        back = [None]
        wait_for(lambda: (back.__setitem__(0, zoomed(g0, ww, rects, (0.5, 0.5), 0)) or all_match(back[0][1])), 4)
        # T-284: on a FAIL, whether the transport moved a tile's frame since the pause (its lines since space)
        moved = [x[len("blik: clip "):] for x in b.out[n_pause:] if x.startswith("blik: clip transport")]
        check("clipzoom: Alt+BS gives every tile its unzoomed picture back", reset and all_match(back[0][1]),
              (reset, back[0][1] if back[0] else None, f"{len(moved)} transport lines since the pause", moved[-8:],
               painting(b, n_pause)))
        # Ctrl+wheel over a point of tile 2 at (0.3, 0.6) of its picture
        q = (0.3, 0.6)
        qx, qy = at(rects[1], q)
        ptr.move_to(wx + qx, wy + qy)
        n0 = len(b.out)
        with kb.held("ctrl"):
            ptr.scroll(-10)
        wheel = wait_for(lambda: any(x.startswith("blik: clip view zoom 1.00") for x in b.out[n0:]), 5)
        got = [None]

        def about_q():
            got[0] = zoomed(g0, ww, rects, q, 1)
            return all_match(got[0][1])
        wait_for(about_q, 4)
        gq, res = got[0]
        check("clipzoom: Ctrl+wheel zooms every tile 2x about the pointer's point, the same in each tile",
              wheel and all_match(res), (wheel, res, b.lines("blik: clip view zoom")[-1:]))
        # a Ctrl+drag of (-120, -60) window pixels from tile 2's centre pans every tile alike
        cx, cy = at(rects[1], (0.5, 0.5))
        dx, dy = -120, -60
        n0 = len(b.out)
        before = b.lines("blik: clip view zoom")[-1:]
        with kb.held("ctrl"):
            ptr.move_to(wx + cx, wy + cy)
            ptr._send(ptr.ptr, 2, _u32(_ms(), BUTTONS["left"], 1))
            ptr._send(ptr.ptr, 4)
            ptr.roundtrip()
            for k in range(1, 7):
                ptr.move_to(wx + cx + dx * k / 6, wy + cy + dy * k / 6)
                frames_after(b, len(b.out), 1, 1.0)
            ptr._send(ptr.ptr, 2, _u32(_ms(), BUTTONS["left"], 0))
            ptr._send(ptr.ptr, 4)
            ptr.roundtrip()
        dragged = wait_for(lambda: any(x.startswith("blik: clip view zoom 1.00 pan") for x in b.out[n0:]), 3)
        shift = (dx / rects[1][2], dy / rects[1][3])
        got = [None]

        def panned():
            g2, _, _ = grab()
            # the picture moved by the drag: g2 at r is gq at r - shift, at the same zoom
            got[0] = [misfit(gq, g2, ww, r, (0.5, 0.5), 0, shift) for r in rects]
            return all_match(got[0])
        if not wait_for(panned, 4):
            # the two grabs for a look: the band clips are the part's own synthetic pictures
            wh = len(gq) // (3 * ww)
            for name, g in (("before", gq), ("after", grab()[0])):
                (folder / f"drag-{name}.ppm").write_bytes(b"P6 %d %d 255\n" % (ww, wh) + bytes(g))
        check("clipzoom: a Ctrl+drag pans every tile by the drag", dragged and all_match(got[0]),
              (dragged, got[0], before, b.lines("blik: clip view zoom")[-1:]))
        tap("alt+BackSpace")
        wait_for(lambda: b.lines("blik: clip view zoom")[-1].startswith("blik: clip view zoom 0.00"), 5)
        # the flash: the encode's tile (place 3) focused, `b` held; Tab from wherever the pointer left the
        # focus (T-271, D-313: the pan's pointer focused the tile under it)
        for _ in range(len(tile_rects(b)[2])):
            was = tile_rects(b)[0]
            if was == 3:
                break
            tap("Tab")
            wait_for(lambda was=was: tile_rects(b)[0] != was, 3)
        wait_for(lambda: tile_rects(b)[0] == 3, 3)
        n0 = len(b.out)
        holder = threading.Thread(target=kb.tap, args=("b",), kwargs={"hold": 2.0})
        holder.start()
        on = wait_for(lambda: "blik: clip flash on" in b.out[n0:], 1.5)
        shown = [None]
        wait_for(lambda: (shown.__setitem__(0, alike(grab()[0], ww, rects[0], rects[2])) or shown[0] <= 3), 1.2)
        holder.join()
        off = wait_for(lambda: "blik: clip flash off" in b.out[n0:], 2)
        own = [None]
        wait_for(lambda: (own.__setitem__(0, alike(grab()[0], ww, rects[0], rects[2])) or own[0] > 10), 2)
        deband = ipc.get("deband")
        check("clipzoom: holding b shows the reference's picture in the focused tile's place, its own on release; "
              "b never reaches the tile's mpv",
              on and shown[0] is not None and shown[0] <= 3 and off and own[0] is not None and own[0] > 10
              and deband is False, (on, shown[0], off, own[0], deband))
    finally:
        if ipc:
            ipc.close()
        b.stop()


def firstframe_part(rig):
    """T-264, D-310: a socket client polling `time-pos` from the start (as the controller and the bench do) no
    longer holds the view's video. Before, its `get_property` waited on the window thread for mpv's core, which
    held the answer until a frame was shown, a frame only that thread renders: vo_libmpv's 200 ms timeout broke
    it one to three times a start (0.6.92: 13 waits in 10 starts here, B-75). Judged per start, from the launch
    to `time-pos` moving on the socket: no `not being called or stuck` in libmpv's log before a `print-text`
    sent the moment it moved (the start's end in the log's own clock; the quit after it is T-267's), and the
    median launch-to-moving time at most mpv's own (`--vo=gpu` on OpenGL, the same clip and poll) + 50 ms,
    B-74's measure. T-267: no stuck line either from the socket's `quit` to the exit (blik's close freed the
    render context while vo_libmpv waited 200 ms for a render), and the median `quit` to exit at most mpv's +
    50 ms."""
    folder = SCRATCH / "firstframe"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    clip = CLIPS / "h264-1080p60.mkv"
    runs = int(os.environ.get("FIRSTFRAME_RUNS") or 10)
    cfg = str(config("firstframe"))

    def start(argv, log, sock, env):
        """One start polled on its socket until `time-pos` moves, then marked and quit: (ms from the launch to
        the move, stuck lines in libmpv's log before the mark, stuck lines after it, ms from the socket's
        `quit` to the exit), or the reason it gave none."""
        sock.unlink(missing_ok=True)
        t0 = time.monotonic()
        p = Proc(argv, env)
        ipc = None
        moved_ms = quit_ms = None
        try:
            ipc = Ipc(sock)
            if wait_for(lambda: (ipc.get("time-pos") or 0) > 0, 15, 0.005):
                moved_ms = (time.monotonic() - t0) * 1000
                ipc.cmd("print-text", "firstframe: time-pos moved")
            # sent without waiting for a reply: the time runs from the line to the exit, which a pidfd tells
            # at once (Popen.wait's timeout polls in doubling sleeps: 31 / 63 ms steps)
            pidfd = os.pidfd_open(p.proc.pid)
            try:
                t_quit = time.monotonic()
                ipc.s.sendall(b'{"command": ["quit"]}\n')
                if select.select([pidfd], [], [], 10)[0]:
                    quit_ms = (time.monotonic() - t_quit) * 1000
            finally:
                os.close(pidfd)
            p.proc.wait(10)
        finally:
            if ipc:
                ipc.close()
            p.stop()
        if moved_ms is None:
            return f"time-pos never moved: {' | '.join(p.out[-2:])[:120]}"
        if quit_ms is None:
            return "no exit within 10 s of the socket's quit"
        lines = log.read_text(errors="replace").splitlines()
        mark = next((i for i, x in enumerate(lines) if "firstframe: time-pos moved" in x), None)
        if mark is None:
            return "no mark in libmpv's log"
        return (moved_ms, sum("not being called or stuck" in x for x in lines[:mark]),
                sum("not being called or stuck" in x for x in lines[mark:]), quit_ms)

    got = {"blik": [], "mpv": []}
    why = []
    for i in range(runs):
        for player in ("blik", "mpv"):
            log, sock = folder / f"{player}{i}.log", folder / f"{player}.sock"
            env = rig.env_for(f"blik-video-firstframe-{player}", fresh=True)
            if player == "blik":
                argv = [str(BLIK), "--config", cfg, f"--input-ipc-server={sock}", f"--log-file={log}",
                        "--single", str(clip)]
            else:
                argv = ["mpv", "--no-config", "--vo=gpu", "--gpu-api=opengl", "--hwdec=auto-safe", "--terminal=no",
                        f"--input-ipc-server={sock}", f"--log-file={log}", str(clip)]
            r = start(argv, log, sock, env)
            if isinstance(r, str):
                why.append(f"{player} {i}: {r}")
            else:
                got[player].append(r)
    stuck = {k: [r[1] for r in v] for k, v in got.items()}
    check("firstframe: no blik start waits out libmpv's 200 ms for a render while a socket polls time-pos",
          len(got["blik"]) == runs and not any(stuck["blik"]), (stuck, why))
    med = {k: statistics.median(r[0] for r in v) if v else None for k, v in got.items()}
    check("firstframe: blik's launch to time-pos moving, median, at most mpv's + 50 ms",
          None not in med.values() and med["blik"] <= med["mpv"] + 50,
          {k: (round(v) if v is not None else None) for k, v in med.items()}
          | {k + " ms": [round(r[0]) for r in v] for k, v in got.items()} | {"why": why})
    # T-267: the quit
    after = {k: [r[2] for r in v] for k, v in got.items()}
    check("firstframe: no blik quit waits out libmpv's 200 ms for a render (no stuck line after the mark, T-267)",
          len(got["blik"]) == runs and not any(after["blik"]), after)
    qmed = {k: statistics.median(r[3] for r in v) if v else None for k, v in got.items()}
    check("firstframe: the socket's quit to blik's exit, median, at most mpv's + 50 ms (T-267)",
          None not in qmed.values() and qmed["blik"] <= qmed["mpv"] + 50,
          {k: (round(v) if v is not None else None) for k, v in qmed.items()}
          | {k + " ms": [round(r[3]) for r in v] for k, v in got.items()})

PART_AREAS = {
    "keys": [_VIDEO, _MAIN, "crates/blik-core/src/input.rs"],
    "quiet": [_VIDEO],
    "off": [_VIDEO, _MAIN, "crates/blik-core/src/config.rs"],
    "profile": [_VIDEO, _MAIN, "crates/blik-core/src/config.rs"],
    "end": [_VIDEO, _MAIN],
    "hint": [_MAIN, "crates/blik-core/src/input.rs"],
    "fullscreen": [_VIDEO, _MAIN],
    "mpvkeys": [_VIDEO, _MAIN, "crates/blik-core/src/input.rs"],
    "riffle": [_VIDEO, _MAIN, "crates/blik-core/src/prefetch.rs"],
    "grid": [_VIDEO, "crates/blik/src/grid.rs", "crates/blik-core/src/thumbs.rs"],
    "gridshow": [_VIDEO, "crates/blik/src/grid.rs"],
    "loadlist": [_VIDEO, _MAIN, "crates/blik/src/ipc.rs"],
    "vulkan": [_VIDEO, _MAIN],
    "slideshow": [_VIDEO, _MAIN, "crates/blik-core/src/slideshow.rs"],
    "slideshow_video": [_VIDEO, _MAIN, "crates/blik-core/src/slideshow.rs", "crates/blik/src/collage.rs"],
    "uosc": [_VIDEO],
    "progressbar": [_VIDEO, _MAIN, "crates/blik/src/collage.rs"] + _TILES,
    "tools": _TOOLS,
    "rotated": _TOOLS,
    "containers": _TOOLS + ["crates/blik-core/src/scan.rs"],
    "edl": [_VIDEO, "crates/blik-core/src/edl.rs"],
    "tiles": _TILES + ["crates/blik-core/src/tiles.rs"],
    "tilesettings": _TILES + ["crates/blik-core/src/tiles.rs"],
    "tilesock": _TILES + ["crates/blik/src/ipc.rs", "crates/blik-core/src/ipc.rs"],
    "tilehttp": _TILES + ["crates/blik-core/src/source.rs"],
    "viewtile": _TILES + [_MAIN],
    "tilefs": _TILES + [_MAIN, "crates/blik/src/collage.rs", "crates/blik-core/src/tiles.rs"],
    "tileleave": _TILES + [_MAIN, "crates/blik-core/src/config.rs"],
    "tiledouble": _TILES + [_MAIN],
    "baredge": _TILES + [_MAIN, "crates/blik/src/palette_ui.rs"],
    "tilezoom": _TILES + [_MAIN, "crates/blik-core/src/collage.rs", "crates/blik-core/src/mosaic.rs"],
    "videoline": _TILES + [_VIDEO, _MAIN, "crates/blik/src/single_strip.rs", "crates/blik/src/collage.rs"],
    "palette": _TILES + [_MAIN, "crates/blik/src/palette_ui.rs", "crates/blik-core/src/palette.rs",
                         "crates/blik-core/src/input.rs"],
    "thumbnames": [_VIDEO],
    "logfile": [_VIDEO, "crates/blik/src/cli.rs", "crates/blik-core/src/tiles.rs"],
    "firstframe": [_VIDEO, _MAIN, "crates/blik/src/ipc.rs"],
    "redraw": _TILES,
    "ctltiles": _TILES + ["crates/blik/src/ipc.rs"],
    "onetile": _TILES,
    "codecswitch": _TILES + ["crates/blik/src/ipc.rs"],
    "viewvideo": _TILES + [_MAIN],
    "tilechurn": _TILES + ["crates/blik/src/collage.rs", "crates/blik-core/src/collage.rs"],
    "mute": _TILES + [_MAIN],
    "signal": _TILES + [_MAIN, "crates/blik/src/signals.rs"],
    "quitlist": [_VIDEO, _MAIN],
    "stuckcore": _TILES + [_MAIN, "scripts/stuck-pw.c"],
    "info": [_VIDEO, _MAIN, "crates/blik-core/src/input.rs", "crates/blik-core/src/config.rs"],
    "tileorder": _TILES + ["crates/blik-core/src/input.rs", "crates/blik-core/src/collage.rs"],
    "tilesize": _TILES + ["crates/blik-core/src/input.rs", "crates/blik-core/src/collage.rs",
                          "crates/blik-core/src/config.rs"],
    # input.rs: the collage's keys on a video (collage_video_takes, w on a video, D-264)
    "tileinfo": _TILES + [_MAIN, "crates/blik-core/src/input.rs", "crates/blik-core/src/config.rs"],
    "tilebar": _TILES + [_MAIN, "crates/blik/src/chrome.rs", "crates/blik-core/src/input.rs",
                         "crates/blik-core/src/config.rs"],
    "tilereorder": _TILES + [_MAIN, "crates/blik-core/src/tiles.rs", "crates/blik-core/src/input.rs"],
    "tilebuttons": _TILES + [_MAIN, "crates/blik/src/chrome.rs", "crates/blik/src/picture_strip.rs",
                             "crates/blik/src/glyph.rs"],
    "t369": _TILES + ["crates/blik/src/video_tiles/timeline.rs", "crates/blik-core/src/config.rs"],
    "single": _TILES + [_MAIN, "crates/blik/src/single_strip.rs", "crates/blik/src/strip_parts.rs",
                         "crates/blik/src/list_end.rs", "crates/blik-core/src/config.rs"],
    "rowclick": _TILES + ["crates/blik/src/video_tiles/timeline.rs", "crates/blik-core/src/ipc.rs"],
    "firstrow": _TILES,
    "tilectl": _TILES + [_MAIN, "crates/blik/src/chrome.rs", "crates/blik/src/ipc.rs", "crates/blik-core/src/ipc.rs"],
    "tileburst": _TILES + ["crates/blik/src/chrome.rs", "crates/blik/src/ipc.rs", "bench/mpv_ipc.py"],
    # _MAIN: the window's frame around the collage (D-317's upload skip, 0.6.99) is main.rs's
    "collagevideo": [_VIDEO, _MAIN, "crates/blik/src/collage.rs", "crates/blik/src/collage_video.rs",
                     "crates/blik-core/src/collage.rs", "crates/blik-core/src/input.rs"],
    "collageload": [_VIDEO, _MAIN, "crates/blik/src/collage.rs", "crates/blik/src/collage_video.rs",
                    "crates/blik-core/src/collage.rs", "crates/blik-core/src/input.rs"],
    "blackheal": [_VIDEO, _MAIN, "crates/blik/src/collage.rs", "crates/blik/src/collage_video.rs",
                  "crates/blik-core/src/collage.rs"],
    "clipscreens": _TILES + [_MAIN, "crates/blik/src/ipc.rs", "crates/blik-core/src/ipc.rs",
                             "crates/blik-core/src/clip_screens.rs", "crates/blik-core/src/input.rs"],
    "clippick": _TILES + [_MAIN, "crates/blik/src/ipc.rs", "crates/blik-core/src/ipc.rs",
                          "crates/blik-core/src/clip_screens.rs", "crates/blik-core/src/input.rs"],
    "clipsync": _TILES + [_MAIN, "crates/blik/src/ipc.rs", "crates/blik-core/src/clip_screens.rs",
                          "crates/blik-core/src/config.rs", _RING],
    "cliptime": _TILES + [_MAIN, "crates/blik/src/ipc.rs", "crates/blik-core/src/clip_screens.rs",
                          "crates/blik-core/src/config.rs", _RING],
    "clipback": _TILES + [_MAIN, "crates/blik-core/src/clip_screens.rs", "crates/blik-core/src/config.rs", _RING],
    "clipzoom": _TILES + [_MAIN, "crates/blik-core/src/clip_screens.rs", "crates/blik-core/src/input.rs", _RING],
}
# the parts in the order they run; cc0, load, parity, viewmem, onetile, codecswitch and viewvideo only by
# name (PARTS=)
PART_ORDER = ("keys", "quiet", "load", "off", "profile", "end", "hint", "fullscreen", "mpvkeys", "riffle",
              "parity", "grid", "gridshow", "loadlist", "vulkan", "slideshow", "slideshow_video", "uosc", "progressbar",
              "tools", "rotated", "containers", "edl", "tiles", "tilesettings", "tilesock", "tilehttp", "viewtile", "tilefs", "tileleave", "tiledouble", "baredge", "tilezoom", "videoline", "palette",
              "viewmem", "thumbnames", "logfile", "firstframe", "redraw", "ctltiles", "onetile", "codecswitch", "viewvideo", "tilechurn", "mute", "signal", "stuckcore", "quitlist", "info", "tileorder", "tilesize",
              "tileinfo", "tilebuttons", "t369", "single", "rowclick", "firstrow", "tilectl", "tileburst", "tilebar", "tilereorder", "collagevideo", "collageload", "blackheal", "clipscreens", "clippick", "clipsync", "cliptime", "clipback", "clipzoom", "cc0")
BY_NAME = ("cc0", "load", "parity", "viewmem", "onetile", "codecswitch", "viewvideo")


# T-531 (D-445): the big files are split; a part above names the first file, and a change in one that came out of it counts
# as a change in it. video/ and video_tiles/ hold files with rows of their own (_RING, _TILES), so theirs are named.
_CONFIG, _INPUT = "crates/blik-core/src/config.rs", "crates/blik-core/src/input.rs"
SPLIT_OUT = ((_MAIN, re.compile(r"crates/blik/src/app(?:\.rs|/)")),
             (_CONFIG, re.compile(r"crates/blik-core/src/config/")),
             (_INPUT, re.compile(r"crates/blik-core/src/input/")),
             (_VIDEO, re.compile(r"crates/blik/src/video/(?:ffi|mirror|calls|setup|close|player|render|stills)\.rs")),
             ("crates/blik/src/video_tiles.rs", re.compile(r"crates/blik/src/video_tiles/(?:socket|screens|pointer)\.rs")))


def first_file(path):
    """The file whose rows in PART_AREAS stand for `path`: itself, or the big one it was split out of."""
    return next((head for head, out in SPLIT_OUT if out.match(path)), path)


# D-284 (T-233) and D-289 (T-234), rule B: a change in one of ITEM_FILES counts for the parts that list
# the file only inside an item whose text names video
VIDEO_WORDS = re.compile(r"video|tile|mpv|vframe", re.IGNORECASE)
# T-305: the help's layout line, apart from its `blik: help MODE` line
HELP_LAYOUT = re.compile(r"blik: help (\d+ rows, |frame \d+ )")
FN_LINE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)")
ITEM_FILES = (_MAIN, "crates/blik-core/src/config.rs", "crates/blik-core/src/prefetch.rs",
              "crates/blik-core/src/thumbs.rs", "crates/blik-core/src/scan.rs")
# a function longer than this is judged by its statements, a shorter one whole (D-289)
LARGE_FN = 60
ARM_HEAD = re.compile(r"=>\s*\{\s*$")
CLOSURE_HEAD = re.compile(r"\|[^|]*\|\s*(?:->\s*[^{]+)?\{\s*$")
DECL_HEAD = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|union)\b")
IMPL_HEAD = re.compile(r"^\s*(?:unsafe\s+)?(?:impl|trait|mod)\b")
USE_HEAD = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?use\b")
TEST_ATTR = re.compile(r"^\s*#\[(?:cfg\(test\)|test)\]")
LIT_HEAD = re.compile(r"\b[A-Z]\w*(?:::\w+)*\s*\{\s*$")
MATCH_HEAD = re.compile(r"\bmatch\b.*\{\s*$")
BLOCK_WORD = re.compile(r"^\s*(?:\}\s*)?(?:if|else|while|for|loop|match|unsafe)\b")


def _code_only(line):
    """A line without its string and char literals and its `//` comment, for counting brackets."""
    line = re.sub(r'"(?:\\.|[^"\\])*"', '""', line)
    line = re.sub(r"'(?:\\.|[^'\\])'", "''", line)
    return line.split("//", 1)[0]


def _no_comment(line):
    """A line without its `//` comment (a `//` inside a string kept), for the video test."""
    out = []
    for m in re.finditer(r'"(?:\\.|[^"\\])*"|//.*$|[^"/]+|/', line):
        if m.group(0).startswith("//"):
            break
        out.append(m.group(0))
    return "".join(out)


def fn_spans(text):
    """(first line, last line, name, the body's text) for each `fn` of a Rust file, 1-based, the body
    to its matching closing brace (a declaration without one, `fn x();`, is its own line)."""
    lines = text.splitlines()
    spans = []
    for i, ln in enumerate(lines):
        m = FN_LINE.match(ln)
        if not m:
            continue
        depth, opened, end = 0, False, i
        for j in range(i, len(lines)):
            code = _code_only(lines[j])
            depth += code.count("{") - code.count("}")
            opened = opened or "{" in code
            end = j
            if (opened and depth <= 0) or (not opened and code.rstrip().endswith(";")):
                break
        spans.append((i + 1, end + 1, m.group(1), "\n".join(lines[i:end + 1])))
    return spans


class Items:
    """A Rust file's bracket structure, to find the item around a line (D-289): for each line the
    open brackets at its start, each `{`'s closing line, and which `{` opens a function's body."""

    def __init__(self, text):
        self.lines = text.splitlines()
        self.code = [_code_only(ln) for ln in self.lines]
        self.stack_at = []
        self.depth_end = []
        self.close = {}
        stack = []
        for i, code in enumerate(self.code):
            self.stack_at.append(list(stack))
            for col, ch in enumerate(code):
                if ch in "{([":
                    stack.append((ch, i, col))
                elif ch in "})]" and stack:
                    _, oi, oc = stack.pop()
                    self.close[(oi, oc)] = i
            self.depth_end.append(len(stack))
        # a function's body: the first `{` from the signature that closes on the function's last line
        # ((line, column) of the `{`, 0-based -> (name, first line, last line))
        self.fn_body = {}
        # a `{` under `#[cfg(test)]` or `#[test]` (its attribute lines directly above): never shipped
        self.test_body = set()
        for (oi, oc) in self.close:
            if self.code[oi][oc] != "{":
                continue
            a = oi - 1
            while a >= 0 and self.lines[a].lstrip().startswith(("#[", "///", "//")):
                if TEST_ATTR.match(self.lines[a]):
                    self.test_body.add((oi, oc))
                    break
                a -= 1
        for first, last, name, _ in fn_spans(text):
            for (oi, oc), ci in sorted(self.close.items()):
                if ci == last - 1 and first - 1 <= oi < last and self.code[oi][oc] == "{":
                    self.fn_body[(oi, oc)] = (name, first - 1, last - 1)
                    break

    def _kind(self, oi, oc):
        code = self.code[oi]
        if (oi, oc) in self.fn_body:
            return "fn"
        if ARM_HEAD.search(code):
            return "arm"
        if CLOSURE_HEAD.search(code):
            return "closure"
        if DECL_HEAD.match(code) or USE_HEAD.match(code):
            return "decl"
        if IMPL_HEAD.match(code):
            return "impl"
        if MATCH_HEAD.search(code):
            return "match"
        if LIT_HEAD.search(code) and not BLOCK_WORD.match(code):
            return "literal"
        return "block"

    def _ends_member(self, i, k):
        return self.depth_end[i] == k and self.code[i].rstrip().endswith((";", ",", "}"))

    def _member(self, line, k):
        """The run of lines around `line` that is one member (a statement, a field, an arm without
        braces) of a group whose inside has depth `k`."""
        s = line
        while s > 0:
            p = s - 1
            if len(self.stack_at[p]) < k or self._ends_member(p, k):
                break
            s = p
        e = line
        while e < len(self.lines) - 1:
            if self.depth_end[e] < k or self._ends_member(e, k):
                break
            e += 1
        return s, e

    def item(self, line):
        """(label, first line, last line, the text the video test reads) of the smallest item holding
        0-based `line`: a match arm (with or without braces), a closure, a function under LARGE_FN
        lines, an array's element, else the field or statement holding it; the text carries the head line of every group
        around the item. None for a line inside a test (`#[cfg(test)]`, `#[test]`)."""
        stack = self.stack_at[line] if line < len(self.stack_at) else []
        if any((oi, oc) in self.test_body for _, oi, oc in stack) or TEST_ATTR.match(self.lines[line]):
            return None
        fn = next((self.fn_body[(oi, oc)] for _, oi, oc in reversed(stack) if (oi, oc) in self.fn_body), None)
        own = next((v for (oi, _), v in self.fn_body.items() if oi == line), None)
        if own is not None and (fn is None or own[1] >= fn[1]):
            # the signature line of a function: the function when small, else the line itself
            name, first, last = own
            if last - first + 1 <= LARGE_FN:
                return name, first, last, "\n".join(_no_comment(ln) for ln in self.lines[first:last + 1])
            return f"{name}: signature", line, line, _no_comment(self.lines[line])
        where = fn[0] if fn else "(outside functions)"
        span = None
        for j in range(len(stack) - 1, -1, -1):
            ch, oi, oc = stack[j]
            if ch == "[":
                # an array or slice literal (config.rs's KNOWN keys): its element
                span = ("element",) + self._member(line, j + 1)
                break
            if ch != "{":
                continue
            kind = self._kind(oi, oc)
            if kind in ("arm", "closure"):
                span = (kind, oi, self.close.get((oi, oc), oi))
            elif kind == "fn":
                _, first, last = self.fn_body[(oi, oc)]
                if last - first + 1 <= LARGE_FN:
                    span = ("fn", first, last)
                else:
                    span = ("statement",) + self._member(line, j + 1)
            elif kind in ("decl", "literal", "impl", "match"):
                span = ({"impl": "item", "match": "arm"}.get(kind, "field"),) + self._member(line, j + 1)
            else:
                continue
            break
        if span is None:
            span = ("item",) + self._member(line, 0)
        kind, s, e = span
        heads = [self.lines[oi] for oi in sorted({oi for _, oi, _ in stack if oi < s})]
        text = "\n".join(_no_comment(ln) for ln in heads + self.lines[s:e + 1])
        label = where if kind == "fn" else f"{where}: {kind} {s + 1}-{e + 1}"
        return label, s, e, text


def touched_items(old_text, new_text, diff, words=VIDEO_WORDS):
    """({label: names one of `words`} for the items a `git diff -U0` touches, the count of changed
    lines that change no shipped code) (D-289): removed lines by the old file's items, added ones by
    the new file's; a line that is only a comment or blank, or inside a test, selects nothing.
    `words` is video's by default; installed-test asks for another suite's (T-288, SUITE_WORDS)."""
    sides = {"old": Items(old_text), "new": Items(new_text)}
    out = {}
    inert = 0
    for m in re.finditer(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", diff, re.MULTILINE):
        a, b = int(m.group(1)), int(m.group(2) or 1)
        c, d = int(m.group(3)), int(m.group(4) or 1)
        for side, first, count in (("old", a, b), ("new", c, d)):
            items = sides[side]
            for line in range(first - 1, first - 1 + count):
                if line >= len(items.lines):
                    continue
                found = items.item(line) if items.code[line].strip() else None
                if found is None:
                    inert += 1
                    continue
                label, _, _, text = found
                out[label] = out.get(label, False) or bool(words.search(text))
    return out, inert


# T-288: the word of each area suite in installed-test.sh, for a changed main.rs item (D-289's rule B)
SUITE_WORDS = {"answer": re.compile(r"answer|status", re.IGNORECASE),
               "collage": re.compile(r"collage", re.IGNORECASE),
               "compare": re.compile(r"compare", re.IGNORECASE),
               "ipc": re.compile(r"ipc|socket", re.IGNORECASE),
               "plugin": re.compile(r"plugin|wasm", re.IGNORECASE),
               "settings": re.compile(r"settings", re.IGNORECASE)}


def file_items(path, since, words=VIDEO_WORDS, until="HEAD"):
    """`touched_items` of `path`'s changes from `since` to `until`."""
    def git(*args):
        return subprocess.run(["git", *args], cwd=ROOT, stdin=subprocess.DEVNULL, capture_output=True,
                              text=True, check=True).stdout
    diff = git("diff", "-U0", f"{since}..{until}", "--", path)
    old = subprocess.run(["git", "show", f"{since}:{path}"], cwd=ROOT, stdin=subprocess.DEVNULL,
                         capture_output=True, text=True, check=False).stdout
    new = subprocess.run(["git", "show", f"{until}:{path}"], cwd=ROOT, stdin=subprocess.DEVNULL,
                         capture_output=True, text=True, check=False).stdout  # empty for a file that is gone
    return touched_items(old, new, diff, words)


def items_main(word, paths, since, until="HEAD"):
    """ITEMS=WORD SINCE=REV [UNTIL=REV] video-test.py PATH...: one line naming the touched items that name
    the suite's word; exit 0 when one does, 1 when none does, 2 on a wrong call (T-288, for
    installed-test.sh; UNTIL reads a past range)."""
    words = SUITE_WORDS.get(word)
    if words is None or not since or not paths:
        print(f"ITEMS={word!r} SINCE={since!r} {paths}: a suite of {sorted(SUITE_WORDS)}, a revision and a path")
        return 2
    named, touched = [], 0
    for path in paths:
        items, _ = file_items(path, since, words, until)
        touched += len(items)
        named += [f"{Path(path).name} item {label}" for label, v in sorted(items.items()) if v]
    if named:
        print(f"names {word}: " + "; ".join(named))
        return 0
    print(f"no item names {word} ({touched} touched)")
    return 1


def file_video(path, since):
    """Whether `path`'s changes since `since` touch an item that names video (D-289), and the DRY
    lines that say which items did and did not."""
    items, inert = file_items(path, since)
    name = Path(path).name
    lines = [f"{name}: item {label}: {'names video' if v else 'no video'}" for label, v in sorted(items.items())]
    video = sum(items.values())
    lines.append(f"{name}: {video} of {len(items)} touched items name video, {inert} changed lines are"
                 " comments, blank or tests" + ("" if video else " (no part for this file, D-289)"))
    return bool(video), lines


def rule_b_selftest():
    """SELFTEST=1: synthetic diffs through `touched_items` (D-284, D-289)."""
    old = "use x;\nfn image_a() {\n    let a = 1;\n}\nfn play_video() {\n    let v = 2;\n}\n"
    big = ("fn update(&mut self, key: Key) {\n"
           "    match key {\n"
           "        Key::Next => {\n"
           "            self.next();\n"
           "        }\n"
           "        Key::Seek => {\n"
           "            self.video.seek(5);\n"
           "        }\n"
           "    }\n"
           "    let s = Self {\n"
           "        info_full: false,\n"
           "        tiles: Vec::new(),\n"
           "    };\n"
           + "    self.pad();\n" * LARGE_FN + "}\n")
    conf = ("fn parse(t: &Table) -> Config {\n"
            "    let mut cfg = Config::default();\n"
            "    for (k, v) in t {\n"
            "        match k.as_str() {\n"
            "            \"colour_management\" => cfg.colour = v.as_bool(),\n"
            "            \"tile_sound\" => cfg.sound = v.as_str(),\n"
            "            _ => warn(k),\n"
            "        }\n"
            "    }\n"
            "    // the video section is read below\n"
            "    cfg.checked = true;\n"
            + "    cfg.pad();\n" * LARGE_FN + "    cfg\n}\n")
    cases = [
        ("an image function only", old, "@@ -3 +3 @@\n-    let a = 1;\n+    let a = 3;\n",
         old.replace("let a = 1", "let a = 3"), {"image_a": False}),
        ("a video function", old, "@@ -6 +6 @@\n-    let v = 2;\n+    let v = 4;\n",
         old.replace("let v = 2", "let v = 4"), {"play_video": True}),
        ("a new line naming tiles in an image function", old,
         "@@ -3,0 +4 @@\n+    self.tiles_on();\n", old.replace("let a = 1;\n", "let a = 1;\n    self.tiles_on();\n"),
         {"image_a": True}),
        ("a field outside every function", old, "@@ -1,0 +2 @@\n+struct A { info_full: bool }\n",
         old.replace("use x;\n", "use x;\nstruct A { info_full: bool }\n"), {"(outside functions): item 2-2": False}),
        ("an image arm of a large function", big, "@@ -4 +4 @@\n-            self.next();\n+            self.next2();\n",
         big.replace("self.next();", "self.next2();"), {"update: arm 3-5": False}),
        ("a video arm of a large function", big, "@@ -7 +7 @@\n-            self.video.seek(5);\n+            self.video.seek(6);\n",
         big.replace("seek(5)", "seek(6)"), {"update: arm 6-8": True}),
        ("an image field of a struct literal beside a video one", big,
         "@@ -11 +11 @@\n-        info_full: false,\n+        info_full: true,\n",
         big.replace("info_full: false", "info_full: true"), {"update: field 11-11": False}),
        ("an image config statement", conf, ("@@ -5 +5 @@\n-            \"colour_management\" => cfg.colour = v.as_bool(),\n"
                                              "+            \"colour_management\" => cfg.colour = !v.as_bool(),\n"),
         conf.replace("cfg.colour = v", "cfg.colour = !v"), {"parse: arm 5-5": False}),
        ("a video config statement", conf, ("@@ -6 +6 @@\n-            \"tile_sound\" => cfg.sound = v.as_str(),\n"
                                            "+            \"tile_sound\" => cfg.sound = v.to_str(),\n"),
         conf.replace("v.as_str()", "v.to_str()"), {"parse: arm 6-6": True}),
        ("a statement under a comment naming video", conf, "@@ -11 +11 @@\n-    cfg.checked = true;\n+    cfg.checked = false;\n",
         conf.replace("checked = true", "checked = false"), {"parse: statement 10-11": False}),
    ]
    tested = old + "#[cfg(test)]\nmod tests {\n    #[test]\n    fn a_video() {\n        let v = 1;\n    }\n}\n"
    cases += [
        ("a doc comment naming video", old, "@@ -1,0 +2 @@\n+/// plays the video\n",
         old.replace("fn image_a", "/// plays the video\nfn image_a"), {}),
        ("a test naming video", tested, "@@ -12 +12 @@\n-        let v = 1;\n+        let v = 2;\n",
         tested.replace("let v = 1", "let v = 2"), {}),
        ("a key of an image section in a table of sections",
         'const K: &[(&str, &[&str])] = &[\n    ("view", &[\n        "a",\n    ]),\n    ("video", &[\n        "b",\n    ]),\n];\n',
         '@@ -3 +3 @@\n-        "a",\n+        "c",\n',
         'const K: &[(&str, &[&str])] = &[\n    ("view", &[\n        "c",\n    ]),\n    ("video", &[\n        "b",\n    ]),\n];\n',
         {"(outside functions): element 3-3": False}),
        ("a key of the video section",
         'const K: &[(&str, &[&str])] = &[\n    ("view", &[\n        "a",\n    ]),\n    ("video", &[\n        "b",\n    ]),\n];\n',
         '@@ -6 +6 @@\n-        "b",\n+        "d",\n',
         'const K: &[(&str, &[&str])] = &[\n    ("view", &[\n        "a",\n    ]),\n    ("video", &[\n        "d",\n    ]),\n];\n',
         {"(outside functions): element 6-6": True}),
        ("an import beside a video one", "use a::{\n    image_x,\n    video_y,\n};\n",
         "@@ -2 +2 @@\n-    image_x,\n+    image_z,\n", "use a::{\n    image_z,\n    video_y,\n};\n",
         {"(outside functions): field 2-2": False}),
    ]
    # T-288: another suite's word (installed-test.sh's collage suite)
    draw = ("fn draw(&mut self) {\n    let up = self.need();\n    let up = up && !self.collage_on();\n}\n"
            "fn next(&mut self) {\n    self.i += 1;\n}\n")
    cases += [
        ("a collage word in the touched function", draw, "@@ -2 +2 @@\n-    let up = self.need();\n+    let up = self.need2();\n",
         draw.replace("need()", "need2()"), {"draw": True}, SUITE_WORDS["collage"]),
        ("a function naming no collage", draw, "@@ -6 +6 @@\n-    self.i += 1;\n+    self.i += 2;\n",
         draw.replace("+= 1", "+= 2"), {"next": False}, SUITE_WORDS["collage"]),
    ]
    failed = 0
    for path, head in (("crates/blik/src/app/frame.rs", _MAIN), ("crates/blik/src/app.rs", _MAIN), ("crates/blik/src/apply.rs", "crates/blik/src/apply.rs"),
                       ("crates/blik-core/src/config/read.rs", _CONFIG), ("crates/blik/src/video/ring.rs", _RING), ("crates/blik/src/video/player.rs", _VIDEO)):
        failed += first_file(path) != head
        print(f"{'PASS' if first_file(path) == head else 'FAIL'}  rule B: {path} counts as {head}")
    for name, before, diff, after, want, *words in cases:
        got, _ = touched_items(before, after, diff, *words)
        ok = got == want
        failed += not ok
        print(f"{'PASS' if ok else 'FAIL'}  rule B: {name}  -- {got}")
    return 1 if failed else 0


def part_pick():
    """(name, why) for each part that runs, and the skip lines (D-263, D-284, D-289)."""
    only = [p for p in os.environ.get("PARTS", "").split(",") if p]
    since = os.environ.get("SINCE", "")
    changed = None
    notes = []
    if since and not only:
        out = subprocess.run(["git", "diff", "--name-only", f"{since}..HEAD"], cwd=ROOT,
                             stdin=subprocess.DEVNULL, capture_output=True, text=True, check=True).stdout
        changed = set(out.split())
        counts = set()
        for path in sorted(changed):
            head = first_file(path)
            if head in ITEM_FILES:
                video, lines = file_video(path, since)
                notes += lines
                if not video:
                    continue
            counts |= {path, head}
        changed = counts
    run, skipped = [], list(notes)
    if only and os.environ.get("AS_GIVEN"):
        # T-228: AS_GIVEN=1 runs PARTS in the order given, a name twice runs twice (a part placed
        # first and after others, to see whether the parts before it change its numbers)
        unknown = [p for p in only if p not in PART_ORDER]
        if unknown:
            raise SystemExit(f"unknown parts: {unknown}")
        return [(p, "PARTS, as given") for p in only], skipped
    for name in PART_ORDER:
        if only:
            if name in only:
                run.append((name, "PARTS"))
        elif name in BY_NAME:
            continue
        elif changed is None or name not in PART_AREAS:
            run.append((name, "always" if changed is not None else "all"))
        else:
            hit = sorted(p for p in PART_AREAS[name] if p in changed)
            if hit:
                run.append((name, "changed: " + " ".join(Path(h).name for h in hit)))
            else:
                skipped.append(f"part {name}: skipped (none of its files changed since {since}, D-263)")
    return run, skipped


# T-236: each part's seconds for the split of a parallel run, as testpc's two rigs took them on 0.6.147's package
# (journal 0498; the numbers before were 0.6.96's on desktop's four); a part missing here counts as 10 s
PART_SECONDS = {"keys": 10, "quiet": 2, "off": 0, "profile": 0, "end": 11, "hint": 2, "fullscreen": 0, "mpvkeys": 2,
                "riffle": 11, "grid": 1, "gridshow": 10, "loadlist": 1, "vulkan": 0, "slideshow": 5,
                "slideshow_video": 14, "uosc": 5, "progressbar": 6, "tools": 41, "rotated": 8, "containers": 15,
                "edl": 8, "tiles": 15, "tilesettings": 8, "tilesock": 7, "tilehttp": 13, "viewtile": 11, "tilefs": 1,
                "tileleave": 2, "tiledouble": 14, "baredge": 25, "tilezoom": 10, "videoline": 12, "palette": 1, "thumbnames": 1, "logfile": 2, "firstframe": 6, "redraw": 3,
                "ctltiles": 26, "tilechurn": 11, "mute": 17, "signal": 1, "stuckcore": 3, "quitlist": 8,
                "info": 20, "tileorder": 1, "tilesize": 2, "tilebar": 19, "tilereorder": 8, "tilebuttons": 15,
                "t369": 20, "single": 13, "rowclick": 20, "firstrow": 0, "tilectl": 9, "tileburst": 0, "tileinfo": 2,
                "collagevideo": 23, "collageload": 6, "blackheal": 15, "clipscreens": 2,
                "clippick": 4, "clipsync": 12, "cliptime": 30, "clipback": 9, "clipzoom": 4}
# T-236: parts whose timing bars (frame gaps, CPU, drops) are judged on a box without the other rigs: they
# run alone after the parallel phase, on rig 1 (each one's reason in journal 0301)
# parts whose timing bar misses under the shared load run alone after the others (T-236): tiles' six
# 1080p tiles dropped 63-169 frames in 10 s beside three other rigs, 0 alone (journal 0301)
# clipsync: its in-step reads are timing bars (T-217)
# collageload: six cells' frame gaps FAILed 2 of 3 four-rig runs (75-180 ms), 6 of 6 alone at 8-9 ms (T-243)
# grid: its median grid frame FAILed 2 of 10 beside collagevideo (121-154 ms, bar 150), 0 of 10 on one rig with
# the owner's browsers busy (106-122 ms; T-250, D-303, journal 0313)
SOLO_PARTS = ("tiles", "clipsync", "clipzoom", "collageload", "grid")


def default_rigs():
    """One rig per 8 CPU threads (T-236, D-294): desktop's 32 give 4, testpc's 16 give 2; testpc's grid frames
    took 298 ms (bar 150) beside three other rigs."""
    return max(1, (os.cpu_count() or 8) // 8)


def split_parts(names, n):
    """The parts over `n` rigs: the longest first onto the rig with the fewest seconds so far (each rig's
    parts then in PART_ORDER); returns the non-empty buckets and their seconds."""
    loads, buckets = [0.0] * n, [[] for _ in range(n)]
    for name in sorted(names, key=lambda p: -PART_SECONDS.get(p, 10)):
        k = loads.index(min(loads))
        buckets[k].append(name)
        loads[k] += PART_SECONDS.get(name, 10)
    order = {p: i for i, p in enumerate(PART_ORDER)}
    kept = [(sorted(b, key=order.get), s) for b, s in zip(buckets, loads) if b]
    return [b for b, _ in kept], [s for _, s in kept]


def run_parallel(run, skipped, n, kit_rig):
    """T-236 (D-290): the picked parts on `n` headless rigs at once. The parent brings every rig up in turn
    (each one's load check sees only the parent's own idle rigs), starts one child of this script per rig
    (RIG_SLOT=k, PARTS=its share), prints each part's lines whole when the part ends with the wall time
    so far, then the merged count and every FAIL again; SOLO_PARTS run after, alone, on rig 1."""
    import threading  # noqa: PLC0415
    names = [p for p, _ in run]
    solo = [p for p in names if p in SOLO_PARTS]
    buckets, loads = split_parts([p for p in names if p not in SOLO_PARTS], n)
    for line in skipped:
        print(line, flush=True)
    rigs = []
    t0 = time.monotonic()
    lock = threading.Lock()
    sums, fails = [], []

    def child(k, parts):
        env = dict(os.environ, RIG_SLOT=str(k), PARTS=",".join(parts))
        env.pop("AS_GIVEN", None)
        p = subprocess.Popen([sys.executable, "-I", "-u", __file__], env=env, stdin=subprocess.DEVNULL,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        block, done = [], False
        for line in p.stdout:
            line = line.rstrip("\n")
            m = re.match(r"^(\d+)/(\d+) checks PASS", line)
            if m:
                done = True
                with lock:
                    sums.append((k, int(m.group(1)), int(m.group(2))))
                continue
            if done:  # the child's FAILs again (T-228): the parent lists them once, merged
                if line.startswith("FAIL  "):
                    with lock:
                        fails.append(f"FAIL  [rig {k}] {line[6:]}")
                continue
            block.append(line)
            if re.match(r"^part \w+: \d+ s$", line):
                with lock:
                    print("\n".join(block), flush=True)
                    print(f"  rig {k}, {time.monotonic() - t0:.0f} s since the start", flush=True)
                block = []
        rc = p.wait()
        with lock:
            if block:
                print("\n".join(block), flush=True)
            if not done:
                sums.append((k, 0, 1))
                fails.append(f"FAIL  [rig {k}] ended without its summary (exit {rc})")

    try:
        for k in range(1, len(buckets) + (1 if solo and not buckets else 0) + 1):
            scratch = SCRATCH / f"r{k}"
            scratch.mkdir(parents=True, exist_ok=True)
            r = kit_rig.Rig(f"blik-video-r{k}", scratch / "rig")
            r.up(gui=True, audio=True)
            rigs.append(r)
        print(f"rigs: {len(buckets)}" + (f", then {len(solo)} part(s) alone: {' '.join(solo)}" if solo else ""),
              flush=True)
        for k, (b, s) in enumerate(zip(buckets, loads), 1):
            print(f"  rig {k}: ~{s:.0f} s: {' '.join(b)}", flush=True)
        threads = [threading.Thread(target=child, args=(k, b)) for k, b in enumerate(buckets, 1)]
        for th in threads:
            th.start()
        for th in threads:
            th.join()
        if solo:
            child(1, solo)
    finally:
        for r in rigs:
            r.down(quiet=True)
    passed, total = sum(s[1] for s in sums), sum(s[2] for s in sums)
    print(f"\n{len(buckets)} rigs, {time.monotonic() - t0:.0f} s by the clock")
    print(f"{passed}/{total} checks PASS" + (f"; FAIL: {total - passed}" if passed < total else ""))
    for line in fails:
        print(line)
    return 0 if passed == total and not fails else 1


def main():
    if os.environ.get("SELFTEST"):
        return 1 if suite_waits.guard_selftest(__file__) + rule_b_selftest() else 0
    if os.environ.get("ITEMS"):
        return items_main(os.environ["ITEMS"], sys.argv[1:], os.environ.get("SINCE", ""),
                          os.environ.get("UNTIL", "HEAD"))
    suite_waits.guard_or_exit(__file__)
    run, skipped = part_pick()
    if os.environ.get("DRY"):
        for name, why in run:
            print(f"part {name}: runs ({why})")
        for line in skipped:
            print(line)
        return 0
    if not BLIK.exists():
        print(f"no {BLIK}: run `just bench-build` first", file=sys.stderr)
        return 2
    if not (CLIPS / "h264-1080p60.mkv").exists():
        print("no S22 clips: sh spikes/libmpv_embed/make-clips.sh", file=sys.stderr)
        return 2
    try:  # D-298: once a run, before the parallel rigs start (each finds the copy in place)
        bench_sets.stage("public-camera", STAGE)
    except FileNotFoundError:
        pass
    if not (PICS / "cc0-camera-01.jpg").exists():
        print(f"no public-camera set in {bench_sets.SETS} (the NAS mounted? python -I bench/make-sets.py --set "
              "public-camera)", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    import bench_kit  # noqa: PLC0415
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard, VirtualPointer  # noqa: PLC0415
    bench_kit.require("0.4.1")  # t369's `VirtualPointer.nudge` (T-487)
    global SCRATCH
    slot = os.environ.get("RIG_SLOT")
    rigs = 1 if slot or os.environ.get("AS_GIVEN") else max(1, min(int(os.environ.get("RIGS") or default_rigs()), len(run)))
    if rigs > 1:
        return run_parallel(run, skipped, rigs, kit_rig)
    if slot:  # one rig of a parallel run (T-236): its own scratch, the rig the parent brought up
        SCRATCH = SCRATCH / f"r{slot}"
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig(f"blik-video-r{slot}" if slot else "blik-video", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    kb = ptr = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        ptr = VirtualPointer(rig.driver_env())
        parts = {"keys": lambda: keys_part(rig, kb, ptr), "quiet": lambda: quiet_part(rig),
                 "load": lambda: load_part(rig),
                 "off": lambda: off_part(rig), "profile": lambda: profile_part(rig, kb),
                 "end": lambda: end_part(rig, kb, ptr), "hint": lambda: hint_part(rig, kb),
                 "fullscreen": lambda: fullscreen_part(rig, kb), "mpvkeys": lambda: mpvkeys_part(rig, kb, ptr),
                 "riffle": lambda: riffle_part(rig, kb), "parity": lambda: parity_part(rig, kb),
                 "grid": lambda: grid_part(rig), "gridshow": lambda: gridshow_part(rig, kb),
                 "loadlist": lambda: loadlist_part(rig),
                 "vulkan": lambda: vulkan_part(rig), "slideshow": lambda: slideshow_part(rig),
                 "slideshow_video": lambda: slideshow_video_part(rig), "uosc": lambda: uosc_part(rig),
                 "progressbar": lambda: progressbar_part(rig),
                 "tools": lambda: tools_part(rig, kb), "rotated": lambda: rotated_part(rig, kb),
                 "containers": lambda: containers_part(rig, kb), "edl": lambda: edl_part(rig, kb),
                 "tiles": lambda: tiles_part(rig, kb, ptr), "tilesettings": lambda: tilesettings_part(rig, kb, ptr),
                 "tilesock": lambda: tilesock_part(rig, kb),
                 "tilehttp": lambda: tilehttp_part(rig, kb),
                 "viewtile": lambda: viewtile_part(rig, kb, ptr),
                 "tilefs": lambda: tilefs_part(rig, kb),
                 "tileleave": lambda: tileleave_part(rig, kb, ptr),
                 "tiledouble": lambda: tiledouble_part(rig, kb, ptr),
                 "baredge": lambda: baredge_part(rig, kb, ptr),
                 "tilezoom": lambda: tilezoom_part(rig, kb, ptr),
                 "videoline": lambda: videoline_part(rig, ptr),
                 "palette": lambda: palette_part(rig, kb),
                 "viewmem": lambda: viewmem_part(rig),
                 "thumbnames": lambda: thumbnames_part(rig),
                 "logfile": lambda: logfile_part(rig),
                 "firstframe": lambda: firstframe_part(rig),
                 "redraw": lambda: redraw_part(rig, kb, ptr),
                 "ctltiles": lambda: ctltiles_part(rig, kb),
                 "onetile": lambda: onetile_part(rig, kb),
                 "codecswitch": lambda: codecswitch_part(rig, kb, ptr),
                 "viewvideo": lambda: viewvideo_part(rig, kb),
                 "tilechurn": lambda: tilechurn_part(rig, kb),
                 "mute": lambda: mute_part(rig, kb, ptr),
                 "signal": lambda: signal_part(rig),
                 "stuckcore": lambda: stuckcore_part(rig),
                 "quitlist": lambda: quitlist_part(rig, kb),
                 "info": lambda: info_part(rig, kb),
                 "tileorder": lambda: tileorder_part(rig, kb),
                 "tilesize": lambda: tilesize_part(rig, kb),
                 "tileinfo": lambda: tileinfo_part(rig, kb),
                 "tilebuttons": lambda: tilebuttons_part(rig, kb, ptr),
                 "t369": lambda: t369_part(rig, kb, ptr),
                 "single": lambda: single_part(rig, kb, ptr),
                 "rowclick": lambda: rowclick_part(rig, kb, ptr),
                 "firstrow": lambda: firstrow_part(rig, kb, ptr),
                 "tilectl": lambda: tilectl_part(rig, kb, ptr),
                 "tileburst": lambda: tileburst_part(rig),
                 "tilebar": lambda: tilebar_part(rig, kb, ptr),
                 "tilereorder": lambda: tilereorder_part(rig, kb, ptr),
                 "collagevideo": lambda: collagevideo_part(rig, kb, ptr),
                 "collageload": lambda: collageload_part(rig, kb),
                 "blackheal": lambda: blackheal_part(rig, kb),
                 "clipscreens": lambda: clipscreens_part(rig, kb),
                 "clippick": lambda: clippick_part(rig, kb),
                 "clipsync": lambda: clipsync_part(rig, kb),
                 "cliptime": lambda: cliptime_part(rig, kb),
                 "clipback": lambda: clipback_part(rig, kb),
                 "clipzoom": lambda: clipzoom_part(rig, kb, ptr),
                 "cc0": lambda: cc0_part(rig)}
        # PARTS=grid,end runs only those (a quick rerun while fixing one); cc0, load, parity and viewmem
        # run only by name: load plays 18 runs of 12 s against mpv, for a change to how a video plays
        # (D-199); parity prints T-194's key table against mpv --no-config; viewmem is B-67. SINCE=TAG
        # skips the parts whose files did not change (D-263, `part_pick`).
        assert tuple(parts) == PART_ORDER, "PART_ORDER names every part in its order"
        for line in skipped:
            print(line, flush=True)
        for name, _why in run:
            part = parts[name]
            t0 = time.monotonic()
            launch_ledger.part(name)
            PART_PROCS.clear()
            try:
                part()
            except Exception as e:  # noqa: BLE001 - a FAIL row, the next part still runs
                check("a part ran to the end", False, f"{type(e).__name__}: {e}")
                part_procs_said()
            # T-241: the part's launches, before its time line (a parallel run's parent prints a child's
            # block at that line)
            print(launch_ledger.part_line(name), flush=True)
            print(f"part {name}: {time.monotonic() - t0:.0f} s", flush=True)
    finally:
        if kb:
            kb.close()
        if ptr:
            ptr.close()
        if not slot:  # a parallel run's rigs are the parent's to take down
            rig.down(quiet=True)
    failed = [(n, d) for n, ok, d in RESULTS if not ok]
    launch_ledger.write("video")
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    # T-228: each FAIL again with its numbers, so a long run's summary says what missed by how much
    for n, d in failed:
        print(f"FAIL  {n}{('  -- ' + str(d)) if d != '' else ''}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
