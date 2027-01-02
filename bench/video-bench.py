#!/usr/bin/env python
"""T-130 (D-190): blik against mpv on the CC0 videos, blik's measurement that bench_kit runs as queue steps
on a fleet box's own screen (bench_kit's handoff 2026-10-17: the kit runs it, blik writes it).

  python -I bench/video-bench.py [--rig display|headless] [--set public-videos-1] [--pairs 5]
                                 [--set-dir DIR] [--conditions fullscreen,window] [--clips GLOB] [--no-grid]
                                 [--players blik,mpv[,celluloid,haruna,vlc]] [--quick] [--tag T]
                                 [--frame-lines] [--mpv-log]
  python -I bench/video-bench.py --preflight [--rig ...] [--set ...]
  python -I bench/video-bench.py --judge CSV

Per clip x condition x pair, blik and mpv alternate (the order turns round each pair), each a fresh process
with scratch XDG folders. One scratch mpv.conf (`mute=yes`: the audio is decoded, nothing plays;
`hwdec=auto-safe`, blik's own default) is read by both: blik through `--mpv-config`, mpv through
`--config-dir` (with `--vo=gpu --gpu-api=opengl`, the renderer and API libmpv uses inside blik). Both
answer the same mpv JSON IPC (blik passes a video's properties to libmpv), so every number is read the same
way on both:
  first_frame_ms   launch until time-pos > 0 (the player's own word over the socket, not the screen)
  then sway sets the condition on the mapped window's pid: `fullscreen enable`, or `floating enable,
  resize set 1280 720, move position center` (never a for_window rule: it would outlive the run);
  window_w / _h    the window's size in sway's tree once set
  cpu_pct          the process tree over PLAY_S of playback, % of one core; the note names the busiest
                   threads (blik's own against libmpv's)
  dropped_delayed  frame-drop-count + vo-delayed-frame-count over the same window; frames = container-fps
                   x PLAY_S
  avsync_max_ms    the largest |avsync| read every 0.5 s in the window; no row for a clip with no audio track
  seek10_ms, seek2_ms  a seek to 10 s, then to 2 s, until the player's `seeking` -> false event (time-pos
                   shows the target at once, while the seek still runs)
  hwdec            hwdec-current, in the note of every row
Once per box, blik alone: `blik --verbose --grid SETDIR`, its `video thumb` lines (grid_frame_ms).
--frame-lines (T-184) starts blik with `--verbose` and keeps, per blik run, its own per-frame times over
the play window in <csv>.frames.jsonl: `vframes` [ms into the window, render ms] (one per video frame
libmpv drew), `frames` [ms into the window, ms since the frame before] (one per egui frame), and the
longest gap between two video frames with where it began; numbers only. Off by default: the lines cost
blik a write per frame, so a run with them is not compared with one without.
--osc no (T-322) switches mpv's on-screen controller off in both players: `osc=no` in the shared mpv.conf
(blik sets `osc=yes` before the file is read, so the file wins) and mpv's `--osc=no` for its `--osc=yes`.
--mpv-log (T-191) gives each blik and mpv run its own mpv.conf folder (the shared lines plus `log-file=`;
libmpv writes that file at its debug level) and starts blik with `--verbose`; per seek, <csv>.seeks.jsonl
keeps where its time went, in ms from the moment the bench sent it: libmpv's first frame after the
restart and its playback restart (its own log, aligned on the seek's "Run command: seek" line), the times
libmpv's vo waited out its 200 ms for blik (vo_libmpv's flip_page: "... not being called"), and for blik
the video frames it drew inside the seek. Off by default: a run with the log is not compared with one
without.

--players adds the desktop players (T-147, DESIGN 24); the order turns round each pair. Celluloid and
Haruna are libmpv players and answer the same mpv JSON IPC, so they are read exactly as mpv: Celluloid
gets `--mpv-input-ipc-server`, `--mpv-mute=yes`, `--mpv-hwdec=auto-safe`, `--mpv-keep-open=yes` and an
empty settings store (GSETTINGS_BACKEND=memory); Haruna has no mpv option on its command line, so a
scratch custom-commands.conf sets the same four as startup commands. VLC has no mpv IPC: its old rc
interface on a socket (`-I dummy --extraintf oldrc --rc-fake-tty --rc-unix`, `--gain 0`) and `stats`:
  first_frame_ms   launch until `frames displayed` > 0
  dropped_delayed  `frames lost` over the play window; frames = displayed + lost over it
  no avsync_max_ms (VLC reports no A/V sync figure), no seek rows (rc refuses a seek while paused, and
  on a playing video the screen probe cannot tell a seek from the next frame), hwdec VLC's own choice
  (not read); the note of every VLC row says so.
The clip is read once before its runs, so neither player pays a cold disk read.

--rig display (the default) uses the session's sway (WAYLAND_DISPLAY / SWAYSOCK; on a fleet box the kit's
bench sway, bench_kit:D-052); --rig headless is bench_kit's private sway, for a dry run on any box.
Results: bench/results/<date>-<host>-videos[-tag].csv in the kit's long format, a manifest beside it.
--preflight checks what a run needs and exits 1 with the fix for each failed row. --judge prints D-190's
verdict per clip x condition (blik against mpv on the same box) and exits 1 on a FAIL; a measuring
run prints the same verdict at its end and exits 0 (a FAIL is a result, not a broken run). A run exits 1
when no row is valid, and stops at once with exit 1 when its first 4 runs all fail the same way (the box's
error, not a result). The players' IPC sockets live in a short temporary folder (XDG_RUNTIME_DIR or /tmp),
never under the repo; --preflight binds one there.
BLIK=<a blik> (default target/release/blik), MPV=<an mpv> (default mpv); celluloid, haruna and vlc from PATH.
"""

import argparse
import atexit
import ctypes.util
import fnmatch
import hashlib
import json
import os
import re
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
sys.path.insert(0, str(ROOT / "bench"))
import bench_kit
import manifest as record  # bench/manifest.py: the kit's, labelled (D-388)
from bench_kit import manifest, results
from bench_kit.preflight import Check, passed, report
from bench_kit.probes.procstat import Tree, cpu_pct
from bench_kit.probes.threads import thread_ticks
from mpv_ipc import Ipc, Proc, wait_for

bench_kit.require("0.4")

BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
MPV = os.environ.get("MPV", "mpv")
# T-322: mpv's on-screen controller in blik and mpv, `--osc yes|no` (main sets it)
OSC = "yes"
SCRATCH = ROOT / "bench" / "scratch" / "video-bench"
OUT = ROOT / "bench" / "results"
PLAY_S = 12.0
SETTLE_S = 1.0
WINDOW = (1280, 720)
HZ = os.sysconf("SC_CLK_TCK")
CONDITIONS = ("fullscreen", "window")
PLAYERS = ("blik", "mpv", "celluloid", "haruna", "vlc")
# VLC's numbers come from its rc `stats`, not mpv's IPC: what its rows cannot say (DESIGN 24)
VLC_NOTE = ("vlc rc stats: drops = frames lost; no A/V sync figure; no seek (rc refuses one while paused); "
            "hwdec VLC's own (not read)")
# Arch's VLC decodes H.264 and HEVC only with vlc-plugin-ffmpeg (RESEARCH_video-players.md)
VLC_AVCODEC = Path("/usr/lib/vlc/plugins/codec/libavcodec_plugin.so")
# The players' IPC sockets: a short folder, never under the repo. In a fleet run dir the repo path ran past
# AF_UNIX's 107 bytes and every run failed (bench_kit's handoff 2026-10-17, journal 0176).
SOCKS = Path(tempfile.mkdtemp(prefix="vb-", dir=os.environ.get("XDG_RUNTIME_DIR") or "/tmp"))
atexit.register(shutil.rmtree, SOCKS, True)
# The first runs, all invalid with one error, stop the run: the error is the box's, not a result.
STOP_AFTER = 4
# Clips a box refuses, by the host name in the CSV's file name (D-190 amended): the judge prints them as
# REFUSED with the reason, never as missing.
REFUSED = {
    "yoga3050": [("v4k-*", ("4K: an i915 GPU hang, mpv crashed too (rc 134 at 18 s, 4K HLG; bench_kit "
                            "2026-10-17); the owner: a recorded refusal, \"it's ancient cpu, good test\""))],
}


def log(msg):
    print(f"video-bench: {msg}", flush=True)


def set_files(name, where=None):
    """The folder holding the clips, the clips (sorted) and the set toml's [sha256] table. The toml is the
    tracked bench/sets/<name>.toml (D-298); the clips sit in bench/images/<name> (the NAS through a symlink),
    or in `where` (`--set-dir`: a fleet box keeps a pushed set outside the run's folder, bench_kit:D-068)."""
    meta = tomllib.loads((ROOT / "bench" / "sets" / f"{name}.toml").read_text())
    d = Path(where).expanduser() if where else ROOT / "bench" / "images" / name
    return d, [d / f for f in meta["files"]], meta.get("sha256", {})


def not_as_listed(clips, sha, name):
    """What is wrong with the clips against the set toml's hashes: a line for each that is not the file it names."""
    bad = []
    for c in clips:
        if not c.exists():
            bad.append(f"{c.name} missing")
        elif c.name not in sha:
            bad.append(f"{c.name} has no sha256 in bench/sets/{name}.toml")
        else:
            with open(c, "rb") as fh:
                if hashlib.file_digest(fh, "sha256").hexdigest() != sha[c.name]:
                    bad.append(f"{c.name} sha256 differs")
    return bad


def version(argv):
    try:
        r = subprocess.run(argv, capture_output=True, text=True, timeout=20, stdin=subprocess.DEVNULL, check=False)
    except OSError as e:
        return f"? ({e.__class__.__name__})"
    return r.stdout.splitlines()[0].strip() if r.returncode == 0 and r.stdout else f"? (exit {r.returncode})"


class Screen:
    """The sway the players draw on: the session's own (display) or bench_kit's private one (headless)."""

    def __init__(self, kind):
        self.kind, self.rig = kind, None
        if kind == "headless":
            from bench_kit import rig as kit_rig  # only for a dry run

            # bench_kit:D-109: the kit asks for 8 GiB free, more than a box of 8 GB ever has (z20); half of its memory
            # there, never more than the kit's own 8
            half = os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE") / 2**31
            self.rig = kit_rig.Rig("blik-videobench", SCRATCH / "rig", mem_floor_gib=min(8, half))
            self.rig.up(gui=True, audio=True)

    def env(self, who):
        if self.rig:
            return self.rig.env_for(who, fresh=True)
        env = dict(os.environ)
        x = SCRATCH / "xdg" / who
        shutil.rmtree(x, ignore_errors=True)
        for k, sub in (("XDG_CONFIG_HOME", "config"), ("XDG_STATE_HOME", "state"), ("XDG_DATA_HOME", "data"),
                       ("XDG_CACHE_HOME", "cache")):
            (x / sub).mkdir(parents=True)
            env[k] = str(x / sub)
        return env

    def drv(self):
        return self.rig.driver_env() if self.rig else dict(os.environ)

    def sway(self, *args):
        r = subprocess.run(["swaymsg", *args], env=self.drv(), capture_output=True, text=True, timeout=10,
                           stdin=subprocess.DEVNULL, check=False)
        return r.returncode, r.stdout

    def node(self, pid):
        rc, out = self.sway("-t", "get_tree")
        if rc != 0:
            return None
        nodes = [json.loads(out)]
        while nodes:
            n = nodes.pop()
            if n.get("pid") == pid:
                return n
            nodes += n.get("nodes", []) + n.get("floating_nodes", [])
        return None

    def down(self):
        if self.rig:
            self.rig.down(quiet=True)


def scratch_configs():
    """The shared mpv.conf folder and blik's scratch config."""
    mpvdir = SCRATCH / "mpvconf"
    mpvdir.mkdir(parents=True, exist_ok=True)
    (mpvdir / "mpv.conf").write_text("mute=yes\nhwdec=auto-safe\n" + ("osc=no\n" if OSC == "no" else ""))
    cfg = SCRATCH / "blik.toml"
    cfg.write_text('[ui]\nchrome = "minimal"\n\n[perf]\nrenderer = "glow"\n')
    return mpvdir, cfg


def player_version(player):
    """The first line of `--version` for blik and mpv; the package for the desktop players, whose `--version`
    starts a GUI toolkit (never on the session's screen)."""
    if player == "blik":
        return version([str(BLIK), "--version"])
    if player == "mpv":
        return version([MPV, "--version"])
    return version(["pacman", "-Q", player])


def player_env(screen, player, sock):
    """Scratch XDG folders for one launch, plus what the player needs to answer on `sock` the same way."""
    env = screen.env(f"{player}-video")
    if player == "celluloid":
        env["GSETTINGS_BACKEND"] = "memory"  # an empty settings store: none of the owner's Celluloid settings
    elif player == "haruna":
        env["QT_QPA_PLATFORM"] = "wayland"
        conf = Path(env["XDG_CONFIG_HOME"]) / "haruna"
        conf.mkdir(parents=True, exist_ok=True)
        cmds = [f"set input-ipc-server {sock}", "set mute yes", "set hwdec auto-safe", "set keep-open yes"]
        # KConfig groups Haruna runs as mpv commands when its mpv item is made (haruna src/mpv/mpvitem.cpp)
        (conf / "custom-commands.conf").write_text("".join(
            f"[Command_{i}]\nCommand={c}\nOrder={i}\nSetOnStartup=true\nType=startup\n\n"
            for i, c in enumerate(cmds, 1)))
    return env


def argv_for(player, clip, sock, mpvdir, cfg, verbose=False):
    if player == "blik":
        return [str(BLIK), "--config", str(cfg), f"--mpv-config={mpvdir}", f"--input-ipc-server={sock}", "--single"] \
            + (["--verbose"] if verbose else []) + [str(clip)]
    if player == "celluloid":
        return ["celluloid", f"--mpv-input-ipc-server={sock}", "--mpv-mute=yes", "--mpv-hwdec=auto-safe",
                "--mpv-keep-open=yes", str(clip)]
    if player == "haruna":
        return ["haruna", str(clip)]
    if player == "vlc":
        return ["vlc", "-I", "dummy", "--extraintf", "oldrc", "--rc-fake-tty", "--rc-unix", str(sock), "--stats",
                "--gain", "0", "--no-video-title-show", "--play-and-pause", str(clip)]
    # --gpu-api=opengl: the API blik's libmpv renders through (glow), so both decode and draw the same way;
    # mpv's own pick here was Vulkan (hwdec vulkan against blik's vaapi, and a Vulkan layer hung its start)
    return [MPV, f"--config-dir={mpvdir}", "--vo=gpu", "--gpu-api=opengl", f"--input-ipc-server={sock}",
            "--keep-open=yes", f"--osc={OSC}", "--terminal=no", str(clip)]


class Rc:
    """VLC's old remote-control interface on a unix socket: one connection, one command at a time, its answer
    read up to the line that ends it."""

    def __init__(self, path, timeout=20):
        if not wait_for(path.exists, timeout, 0.005):
            raise RuntimeError(f"no rc socket in {timeout} s")
        self.s = socket.socket(socket.AF_UNIX)
        self.s.settimeout(2)
        self.s.connect(str(path))
        self.buf = ""

    def ask(self, cmd, end):
        """Send `cmd`; the text up to and including the first line matching the regex `end`."""
        self.s.sendall(cmd.encode() + b"\n")
        deadline = time.monotonic() + 2
        while not (hit := re.search(end, self.buf)):
            if time.monotonic() > deadline:
                raise RuntimeError(f"rc: no answer to {cmd!r} in 2 s")
            chunk = self.s.recv(65536)
            if not chunk:
                raise RuntimeError("rc: VLC closed the socket")
            self.buf += chunk.decode(errors="replace")
        j = self.buf.find("\n", hit.end())
        j = len(self.buf) if j < 0 else j + 1
        out, self.buf = self.buf[:j], self.buf[j:]
        return out

    def stats(self):
        """(frames displayed, frames lost); None for a figure VLC has not printed yet (no input yet)."""
        out = self.ask("stats", r"end of statistics|stats: returned")

        def n(label):
            m = re.search(label + r"\s*:\s*(\d+)", out)
            return int(m.group(1)) if m else None
        return n("frames displayed"), n("frames lost")

    def close(self):
        self.s.close()


def drops(ipc):
    return (ipc.get("frame-drop-count") or 0) + (ipc.get("vo-delayed-frame-count") or 0)


# libmpv's log-file lines: `[   1.510][d][cplayer] text` (seconds since the core's start, level, module)
LOGLINE_RE = re.compile(r"^\[\s*([0-9]+\.[0-9]+)\]\[(\w)\]\[([^\]]+)\] (.*)$")
SEEKCMD_RE = re.compile(r'^Run command: seek, .*target="(-?[0-9.]+)"')


def watch_seeking(ipc, timeout=5.0):
    """Observe `seeking` and wait for the value the player sends at once: on a busy player it came after the
    first seek had begun and was read as that seek's end (B-105: 0.2 to 17 ms on z20, shorter than a frame).
    A reason when it never comes, else ''."""
    ipc.cmd("observe_property", 1, "seeking")

    def first():
        with ipc.lock:
            return any(e.get("event") == "property-change" and e.get("name") == "seeking" for _, e in ipc.timed)
    return "" if wait_for(first, timeout, 0.001) else f"no first `seeking` value in {timeout:.0f} s: no seek timed"


def seek_ms(ipc, target):
    """A seek to `target` s until the player reports it done: the `seeking` -> false property-change event
    (watch_seeking before the first one). time-pos is no clock here: both players report the target at once, while the
    seek still runs (a probe on both, 2026-10-17)."""
    t0 = time.monotonic()
    ipc.cmd("seek", target, "absolute")

    def done():
        with ipc.lock:
            return next((t for t, e in ipc.timed if t >= t0 and e.get("event") == "property-change"
                         and e.get("name") == "seeking" and e.get("data") is False), None)
    t = wait_for(done, 10, 0.001)
    return (t - t0) * 1000 if t else None


def set_condition(screen, pid, cond, m):
    """Put the player's window (found by pid in sway's tree) into `cond`; its size into `m`. A reason, or ""."""
    if not wait_for(lambda: screen.node(pid), 10, 0.05):
        return "no window in sway's tree"
    if cond == "fullscreen":
        screen.sway(f"[pid={pid}]", "fullscreen", "enable")
        time.sleep(SETTLE_S)
        n = screen.node(pid) or {"rect": {"width": 0, "height": 0}}
    else:
        # mpv answers `floating enable` by asking for its video's own size (1935 px high on a 4K clip in the dry
        # run), after the resize: set it again until the size holds
        for _ in range(5):
            screen.sway(f"[pid={pid}]", "floating enable, resize set width "
                        f"{WINDOW[0]} px height {WINDOW[1]} px, move position center")
            time.sleep(0.4)
            n = screen.node(pid) or {"rect": {"width": 0, "height": 0}}
            if (n["rect"]["width"], n["rect"]["height"]) == WINDOW:
                break
        time.sleep(SETTLE_S)
        n = screen.node(pid) or {"rect": {"width": 0, "height": 0}}
    m["window_w"] = (n["rect"]["width"], "px")
    m["window_h"] = (n["rect"]["height"], "px")
    if cond == "window" and (n["rect"]["width"], n["rect"]["height"]) != WINDOW:
        return f"the window is {n['rect']['width']}x{n['rect']['height']}, not {WINDOW[0]}x{WINDOW[1]}"
    return ""


def top_threads(th0, th1):
    """The five busiest threads over the play window, % of one core, by name."""
    per = {}
    for k, v in th1.items():
        per[k[1]] = per.get(k[1], 0.0) + (v - th0.get(k, v)) / HZ / PLAY_S * 100
    return " ".join(f"{name}={pct:.1f}" for name, pct in sorted(per.items(), key=lambda kv: -kv[1])[:5])


def vlc_run(screen, clip, cond, sock, env):
    """One VLC launch: its numbers from rc `stats` (DESIGN 24); the same window conditions and CPU as the rest."""
    t0 = time.monotonic()
    p = Proc(argv_for("vlc", clip, sock, None, None), env, cwd=SCRATCH)
    m, rc = {}, None
    try:
        rc = Rc(sock)
        if not wait_for(lambda: (rc.stats()[0] or 0) > 0, 30, 0.005):
            return m, VLC_NOTE, "no first frame in 30 s: " + " | ".join(p.out[-2:])[:160]
        m["first_frame_ms"] = ((time.monotonic() - t0) * 1000, "ms")
        why = set_condition(screen, p.proc.pid, cond, m)
        if why:
            return m, VLC_NOTE, why
        tree = Tree(p.proc.pid)
        (shown0, lost0), a, th0 = rc.stats(), tree.sample(), thread_ticks(tree.pids())
        time.sleep(PLAY_S)
        b, th1, (shown1, lost1) = tree.sample(), thread_ticks(tree.pids()), rc.stats()
        if None in (shown0, lost0, shown1, lost1):
            return m, VLC_NOTE, "rc stats printed no frames displayed / lost"
        m["cpu_pct"] = (cpu_pct(a, b), "%")
        m["dropped_delayed"] = (lost1 - lost0, "frames")
        m["frames"] = (shown1 - shown0 + lost1 - lost0, "frames")
        note = f"{VLC_NOTE}; threads {top_threads(th0, th1)}"
        alive = p.proc.poll() is None
        return m, note, "" if alive else f"the player exited ({p.proc.returncode})"
    except (OSError, RuntimeError, ValueError) as e:
        return m, VLC_NOTE, f"{type(e).__name__}: {e}"
    finally:
        if rc:
            rc.close()
        p.stop()


VFRAME_RE = re.compile(r"^blik: vframe unix_ms=(\d+) render_ms=([\d.]+)$")
# T-192: a libmpv call on blik's window thread that waited over 5 ms (the call, the property or command, ms, its end)
MPVWAIT_RE = re.compile(r"^blik: mpv wait (\w+) (\S*) ms=([\d.]+) unix_ms=(\d+)$")
FRAME_RE = re.compile(r"^blik: frame unix_ms=(\d+) since_ms=([\d.]+) keys=\d+ repeats=\d+$")


def frame_record(lines, w0_ms, w1_ms):
    """T-184: blik's `--verbose` frame lines inside the play window [w0_ms, w1_ms] (unix ms) as numbers:
    vframes [ms into the window, render ms], frames [ms into the window, since ms], and the longest gap
    between two video frames (from the window's start, so a stall at its start counts) with where it began."""
    vf, fr = [], []
    for ln in lines:
        m = VFRAME_RE.match(ln)
        if m and w0_ms <= int(m[1]) <= w1_ms:
            vf.append([int(m[1]) - w0_ms, float(m[2])])
            continue
        m = FRAME_RE.match(ln)
        if m and w0_ms <= int(m[1]) <= w1_ms:
            fr.append([int(m[1]) - w0_ms, float(m[2])])
    edges = [0] + [t for t, _ in vf] + [w1_ms - w0_ms]
    gap, at = max(((b - a, a) for a, b in zip(edges, edges[1:])), default=(None, None))
    return {"window_ms": w1_ms - w0_ms, "vframes": vf, "frames": fr, "longest_vframe_gap_ms": gap, "gap_at_ms": at}


def selftest_frame_lines():
    lines = ["blik: vframe unix_ms=999 render_ms=1.00",   # before the window: dropped
             "blik: vframe unix_ms=1010 render_ms=0.50", "blik: frame unix_ms=1011 since_ms=16.7 keys=0 repeats=0",
             "blik: socket: something else",
             "blik: vframe unix_ms=1027 render_ms=0.60", "blik: vframe unix_ms=1227 render_ms=0.70",
             "blik: vframe unix_ms=1244 render_ms=0.40", "blik: vframe unix_ms=2001 render_ms=1.00"]
    r = frame_record(lines, 1000, 1300)
    checks = [(r["vframes"] == [[10, 0.5], [27, 0.6], [227, 0.7], [244, 0.4]], "the window's video frames"),
              (r["frames"] == [[11, 16.7]], "the window's egui frames"),
              (r["longest_vframe_gap_ms"] == 200 and r["gap_at_ms"] == 27, "the longest gap and its start"),
              (frame_record([], 0, 500)["longest_vframe_gap_ms"] == 500, "no frame: the whole window is the gap")]
    for ok, what in checks:
        print(("PASS  " if ok else "FAIL  ") + what)
    return 0 if all(ok for ok, _ in checks) else 1


def first_line(span, t0, prefix):
    """ms after `t0` of the first cplayer line in `span` (log entries) that starts with `prefix`, or None."""
    return next((round(t - t0, 1) for t, _, mod, x in span if mod == "cplayer" and x.startswith(prefix)), None)


def seek_record(log_lines, blik_lines, sent):
    """T-191: per bench seek (`sent`: [target s, unix ms sent, the socket's seeking -> false in ms or None]),
    where its time went, in ms from the send. libmpv's log is aligned on the seek's "Run command: seek" line
    (the bench's seeks are the log's last ones, in order): libmpv's first frame after the restart, its
    playback restart, the vo's 200 ms waits that ran out (vo_libmpv.c flip_page logs "... not being
    called"), and the log's own lines of the seek (up to 40, debug ones left out). With blik's lines: the
    video frames blik drew from the send to the seek's end (+ 100 ms), the first of them, and the egui passes
    it ran in that time (`passes_ms`: a pass that drew no video frame shows libmpv had none ready for it)."""
    entries = [(float(mm[1]) * 1000, mm[2], mm[3], mm[4]) for mm in map(LOGLINE_RE.match, log_lines) if mm]
    cmds = [i for i, (_, _, mod, text) in enumerate(entries) if mod == "cplayer" and SEEKCMD_RE.match(text)]
    vfr = [int(mm[1]) for mm in map(VFRAME_RE.match, blik_lines) if mm]
    passes = [int(mm[1]) for mm in map(FRAME_RE.match, blik_lines) if mm]
    calls = [(int(mm[4]), f"{mm[1]} {mm[2]}", float(mm[3])) for mm in map(MPVWAIT_RE.match, blik_lines) if mm]
    out = []
    for k, (target, send_ms, done_ms) in enumerate(sent):
        r = {"target": target, "done_ms": None if done_ms is None else round(done_ms, 1)}
        out.append(r)
        if len(cmds) < len(sent):
            r["why"] = f"{len(cmds)} seek commands in libmpv's log for {len(sent)} seeks"
            continue
        i = cmds[len(cmds) - len(sent) + k]
        t_cmd, _, _, text = entries[i]
        if abs(float(SEEKCMD_RE.match(text)[1]) - target) > 1e-3:
            r["why"] = f"the log's seek goes to {SEEKCMD_RE.match(text)[1]}, the bench's to {target}"
            continue
        limit = t_cmd + (done_ms if done_ms is not None else 1000) + 100
        nxt = cmds[cmds.index(i) + 1] if i != cmds[-1] else len(entries)
        span = [e for e in entries[i + 1:nxt] if e[0] <= limit]
        r["first_frame_ms"] = first_line(span, t_cmd, "first video frame after restart")
        r["restart_ms"] = first_line(span, t_cmd, "playback restart complete")
        waits = [(round(t - t_cmd, 1), x) for t, _, _, x in span if "not being called" in x]
        r["vo_waits_ms"] = [t for t, _ in waits]
        r["vo_wait_lines"] = sorted({x for _, x in waits})
        r["log"] = [[round(t - t_cmd, 1), mod, x[:100]] for t, lv, mod, x in span if lv != "d"][:40]
        if vfr:
            end = send_ms + (done_ms if done_ms is not None else 1000) + 100
            inside = [t - send_ms for t in vfr if send_ms <= t <= end]
            r["vframes_ms"] = inside
            r["first_vframe_ms"] = inside[0] if inside else None
            r["passes_ms"] = [t - send_ms for t in passes if send_ms <= t <= end]
            # [ms from the send to the call's end, the call, how long it waited]
            r["blik_waits"] = [[t - send_ms, what, ms] for t, what, ms in calls if send_ms <= t <= end]
    return out


def selftest_seek_clock():
    """B-105: a player whose first `seeking` value is late (40 ms after the request, when a seek without the wait
    is under way) and whose seek takes 120 ms; and one that never sends a first value."""
    def player(path, late_s):
        srv = socket.socket(socket.AF_UNIX)
        srv.bind(str(path))
        srv.listen(1)

        def serve():
            s, _ = srv.accept()

            def event(after_s, value):
                threading.Timer(after_s, lambda: s.sendall(json.dumps(
                    {"event": "property-change", "id": 1, "name": "seeking", "data": value}).encode() + b"\n")).start()
            for line in s.makefile("rb"):
                msg = json.loads(line)
                s.sendall(json.dumps({"request_id": msg["request_id"], "error": "success"}).encode() + b"\n")
                if msg["command"][0] == "observe_property" and late_s is not None:
                    event(late_s, False)
                if msg["command"][0] == "seek":
                    event(0.005, True)
                    event(0.120, False)
        threading.Thread(target=serve, daemon=True).start()

    bad = []
    with tempfile.TemporaryDirectory() as t:
        player(Path(t) / "late", 0.040)
        ipc = Ipc(Path(t) / "late")
        why = watch_seeking(ipc)
        took = [seek_ms(ipc, 10), seek_ms(ipc, 2)]
        ipc.close()
        if why or any(x is None or not 110 <= x < 1000 for x in took):
            bad.append(f"a late first value: {why or took}")
        player(Path(t) / "mute", None)
        ipc = Ipc(Path(t) / "mute")
        if not watch_seeking(ipc, 0.3):
            bad.append("a player that sends no first value passed")
        ipc.close()
    print(f"seek clock selftest: {'FAIL ' + '; '.join(bad) if bad else 'ok'} (2 players)")
    return 1 if bad else 0


def selftest_seek_trace():
    log_lines = [
        "[   0.900][v][cplayer] playback restart complete @ 0.000000, audio=playing, video=playing",
        '[   1.000][d][cplayer] Run command: seek, flags=64, args=[target="10.000000", flags="absolute"]',
        "[   1.010][v][lavf] seek done",
        "[   1.011][d][vd] Uninit decoder.",
        "[   1.205][v][vo/libmpv] mpv_render_context_render() not being called or stuck.",
        "[   1.215][v][cplayer] first video frame after restart shown",
        "[   1.216][v][cplayer] playback restart complete @ 10.000000, audio=playing, video=playing",
        '[   1.300][d][cplayer] Run command: seek, flags=64, args=[target="2.000000", flags="absolute"]',
        "[   1.330][v][cplayer] first video frame after restart shown",
        "[   1.331][v][cplayer] playback restart complete @ 2.000000, audio=playing, video=playing",
        "[   2.900][v][vo/libmpv] mpv_render_report_swap() not being called.",  # long after the seek: not its
    ]
    blik = ["blik: vframe unix_ms=49990 render_ms=1.00", "blik: vframe unix_ms=50212 render_ms=0.50",
            "blik: socket: something else", "blik: frame unix_ms=50004 since_ms=16.7 keys=0 repeats=0",
            "blik: frame unix_ms=50211 since_ms=207.0 keys=0 repeats=0", "blik: vframe unix_ms=50229 render_ms=0.60",
            "blik: mpv wait get eof-reached ms=203.5 unix_ms=50210",
            "blik: vframe unix_ms=50332 render_ms=0.70"]
    a, b = seek_record(log_lines, blik, [(10, 50000, 220.0), (2, 50300, 35.0)])
    m, = seek_record(log_lines, [], [(2, 50300, 35.0)])
    none, = seek_record(log_lines[:1], blik, [(10, 50000, 220.0)])
    wrong, = seek_record(log_lines[:7], blik, [(5, 50000, 220.0)])
    checks = [(a["restart_ms"] == 216.0 and a["first_frame_ms"] == 215.0, "the restart, aligned on the command"),
              (a["vo_waits_ms"] == [205.0] and a["vo_wait_lines"] == [
                  "mpv_render_context_render() not being called or stuck."], "the vo's wait that ran out"),
              (a["vframes_ms"] == [212, 229] and a["first_vframe_ms"] == 212, "blik's frames inside the seek"),
              (a["passes_ms"] == [4, 211] and b["passes_ms"] == [], "blik's egui passes inside the seek"),
              (a["blik_waits"] == [[210, "get eof-reached", 203.5]] and b["blik_waits"] == [],
               "blik's waits on libmpv inside the seek"),
              (all(x[1] != "vd" for x in a["log"]) and a["log"][0] == [10.0, "lavf", "seek done"],
               "the seek's own lines, debug ones left out"),
              (b["restart_ms"] == 31.0 and b["vo_waits_ms"] == [] and b["vframes_ms"] == [32],
               "the second seek: its own span, the late wait left out"),
              ("vframes_ms" not in m and m["restart_ms"] == 31.0, "mpv: no blik lines, the log only"),
              ("why" in none and "restart_ms" not in none, "no seek in the log: a reason"),
              ("why" in wrong, "the log's target differs: a reason")]
    for ok, what in checks:
        print(("PASS  " if ok else "FAIL  ") + what)
    return 0 if all(ok for ok, _ in checks) else 1


def mpv_log_dir(mpvdir, player, clip, cond):
    """T-191: a fresh mpv.conf folder for one run: the shared lines plus `log-file=` (libmpv writes it at its
    debug level whatever the terminal's level is). The folder and the log's path."""
    d = Path(tempfile.mkdtemp(prefix=f"{player}-{clip.stem}-{cond}-", dir=SCRATCH))
    logp = d / "mpv.log"
    (d / "mpv.conf").write_text((mpvdir / "mpv.conf").read_text() + f"log-file={logp}\n")
    return d, logp


def one_run(screen, player, clip, cond, mpvdir, cfg, frames_out=None, seeks_out=None):
    """One launch of `player` on `clip` in `cond`: {metric: (value or None, unit)}, a note, a reason if invalid.
    With `frames_out` (a list; blik only) the run's frame record is appended to it (T-184); with `seeks_out`
    (a list; blik and mpv) the run's seek records (T-191)."""
    sock = SOCKS / f"{player}.sock"
    sock.unlink(missing_ok=True)
    env = player_env(screen, player, sock)
    if player == "vlc":
        return vlc_run(screen, clip, cond, sock, env)
    t0 = time.monotonic()
    keep = frames_out is not None and player == "blik"
    logp, sent = None, []
    if seeks_out is not None and player in ("blik", "mpv"):
        mpvdir, logp = mpv_log_dir(mpvdir, player, clip, cond)
    p = Proc(argv_for(player, clip, sock, mpvdir, cfg, verbose=keep or (logp is not None and player == "blik")),
             env, cwd=SCRATCH)
    m, note, why, ipc = {}, "", "", None
    try:
        ipc = Ipc(sock, timeout=20)
        if not wait_for(lambda: (ipc.get("time-pos") or 0) > 0, 30, 0.005):
            return m, note, "no first frame in 30 s: " + " | ".join(p.out[-2:])[:160]
        m["first_frame_ms"] = ((time.monotonic() - t0) * 1000, "ms")
        why = set_condition(screen, p.proc.pid, cond, m)
        if why:
            return m, note, why
        hw = ipc.get("hwdec-current") or "no"
        fps = ipc.get("container-fps") or 0
        tree = Tree(p.proc.pid)
        d0, a, th0 = drops(ipc), tree.sample(), thread_ticks(tree.pids())
        w0_ms = time.time_ns() // 1_000_000
        # a clip with no audio track has no A/V sync to read: no row, never an invalid one
        audio = any(t.get("type") == "audio" for t in (ipc.get("track-list") or []) if isinstance(t, dict))
        sync, end = [], time.monotonic() + PLAY_S
        while time.monotonic() < end:
            time.sleep(0.5)
            s = ipc.get("avsync") if audio else None
            if s is not None:
                sync.append(abs(s) * 1000)
        b, th1, d1 = tree.sample(), thread_ticks(tree.pids()), drops(ipc)
        w1_ms = time.time_ns() // 1_000_000
        m["cpu_pct"] = (cpu_pct(a, b), "%")
        m["dropped_delayed"] = (d1 - d0, "frames")
        m["frames"] = (round(fps * PLAY_S), "frames")
        if audio:
            m["avsync_max_ms"] = (max(sync) if sync else None, "ms")
        unwatched = watch_seeking(ipc)
        for name, target in (("seek10_ms", 10), ("seek2_ms", 2)):
            send_ms = time.time_ns() // 1_000_000
            m[name] = (None if unwatched else seek_ms(ipc, target), "ms")
            if not unwatched:
                sent.append((target, send_ms, m[name][0]))
        if keep:  # read after the seeks: the pump thread has the window's last lines by now
            frames_out.append(frame_record(list(p.out), w0_ms, w1_ms))
        note = f"hwdec {hw}; threads {top_threads(th0, th1)}" + (f"; {unwatched}" if unwatched else "")
        alive = p.proc.poll() is None
        return m, note, "" if alive else f"the player exited ({p.proc.returncode})"
    except (OSError, RuntimeError, ValueError) as e:
        why = f"{type(e).__name__}: {e}"
        return m, note, why
    finally:
        if ipc:
            ipc.close()
        p.stop()
        if logp is not None and player == "blik":
            # T-264: blik's own --verbose lines beside libmpv's log (the start's update and pass times)
            try:
                (logp.parent / "blik.out").write_text("\n".join(p.out) + "\n")
            except OSError as e:
                print(f"blik.out beside {logp}: {type(e).__name__}: {e}", file=sys.stderr)
        if logp is not None and sent:
            try:
                seeks_out.extend(seek_record(logp.read_text(errors="replace").splitlines(), list(p.out), sent))
            except OSError as e:
                seeks_out.append({"why": f"libmpv's log: {type(e).__name__}: {e}"})


def grid_run(screen, folder, n, cfg, mpvdir):
    """blik's grid over the set: the `video thumb` lines, as (ms or None, WxH or the failure)."""
    p = Proc([str(BLIK), "--verbose", "--grid", "--config", str(cfg), f"--mpv-config={mpvdir}", str(folder)],
             screen.env("blik-grid"), cwd=SCRATCH)
    try:
        # every video cell the grid shows makes a line; a small screen shows fewer than n: stop when the count
        # has not moved for 5 s
        seen, still = -1, time.monotonic()
        while time.monotonic() - still < 5 and len(p.lines("blik: video thumb ")) < n and p.proc.poll() is None:
            k = len(p.lines("blik: video thumb "))
            if k != seen:
                seen, still = k, time.monotonic()
            time.sleep(0.1)
        out = []
        for x in p.lines("blik: video thumb "):
            f = x.split()
            out.append((None, x.split(" failed: ", 1)[1]) if " failed: " in x else (float(f[3]), f[5]))
        return out
    finally:
        p.stop()


def preflight(args):
    rows = []
    vb = version([str(BLIK), "--version"])
    ok = BLIK.is_file() and os.access(BLIK, os.X_OK)
    rows.append(Check("blik", ok, "fail", f"{BLIK}: {vb}" if ok else f"{BLIK} missing",
                      "just bench-build (or ship target/release/blik)"))
    feats = vb.split("features:", 1)[1].rstrip(")").split() if "features:" in vb else []
    rows.append(Check("blik video", "video" in feats, "fail", f"features: {' '.join(feats) or '?'}",
                      "build with the `video` feature (just bench-build)"))
    ldd = (subprocess.run(["ldd", str(BLIK)], capture_output=True, text=True, stdin=subprocess.DEVNULL, check=False)
           if ok else None)
    libs = [x.strip() for x in (ldd.stdout.splitlines() if ldd else [])]
    # blik loads libmpv.so.2 at its first video, not at start (D-214), so ldd does not list it: ask the loader
    so = ctypes.util.find_library("mpv")
    rows.append(Check("libmpv", so == "libmpv.so.2", "fail", "libmpv.so.2 on the loader's path" if so == "libmpv.so.2"
                      else f"blik loads libmpv.so.2; the loader has {so or 'no libmpv'}",
                      "pacman -S mpv (it brings libmpv.so.2)"))
    # a box that never had blik may lack its other libraries (libheif, libjxl, libturbojpeg, libwebp, ...)
    lost = [x.split()[0] for x in libs if "not found" in x]
    rows.append(Check("libraries", ok and not lost, "fail", "every library blik links is found" if ok and not lost
                      else "missing: " + " ".join(lost[:6]), "pacman -S the packages that own them (blik's PKGBUILD "
                      "depends)"))
    vm = version([MPV, "--version"])
    rows.append(Check("mpv", vm.startswith("mpv"), "fail", " ".join(vm.split()[:2]), "pacman -S mpv"))
    try:
        _d, clips, sha = set_files(args.set, args.set_dir)
        bad = not_as_listed(clips, sha, args.set)
        rows.append(Check("set", not bad, "fail", f"{args.set}: {len(clips)} files" + (": " + "; ".join(bad[:4])
                          if bad else ", every sha256 matches"), "push the set again (fleet push), or build it: "
                          "python -I bench/make-sets.py --set " + args.set))
    except (OSError, KeyError, tomllib.TOMLDecodeError) as e:
        rows.append(Check("set", False, "fail", f"{args.set}: {e}", "python -I bench/make-sets.py --set " + args.set))
    if args.rig == "display":
        r = subprocess.run(["swaymsg", "-t", "get_outputs"], capture_output=True, text=True, stdin=subprocess.DEVNULL,
                           check=False)
        outs = json.loads(r.stdout) if r.returncode == 0 else []
        rows.append(Check("sway", r.returncode == 0, "fail", "sway reachable" if r.returncode == 0 else
                          f"swaymsg: {r.stderr.strip()[:80]}", "a bench sway with WAYLAND_DISPLAY / SWAYSOCK (D-052)"))
        on = [o["name"] for o in outs if o.get("active") and o.get("power", True)]
        rows.append(Check("output", bool(on), "warn", f"powered: {', '.join(on) or 'none'}",
                          "the run powers it on (fleet --display on)"))
    players = [x for x in args.players.split(",") if x]
    for pl in ("celluloid", "haruna", "vlc"):
        if pl in players:
            rows.append(Check(pl, shutil.which(pl) is not None, "fail", player_version(pl), f"pacman -S {pl}"))
    if "vlc" in players:
        rows.append(Check("vlc h264", VLC_AVCODEC.exists(), "fail", f"{VLC_AVCODEC.name} "
                          + ("found" if VLC_AVCODEC.exists() else "missing"),
                          "pacman -S vlc-plugin-ffmpeg (VLC decodes H.264 and HEVC through it)"))
    if "celluloid" in players and args.rig == "display":
        # Celluloid is one process per session bus: a second launch hands its file to the running one
        busy = subprocess.run(["pgrep", "-x", "celluloid"], capture_output=True, stdin=subprocess.DEVNULL,
                              check=False).returncode == 0
        rows.append(Check("celluloid idle", not busy, "fail", "a Celluloid runs: a launch would hand its file to it"
                          if busy else "no Celluloid runs", "close Celluloid before the run"))
    probe = SOCKS / max((f"{x}.sock" for x in players + ["blik"]), key=len)  # the longest name a run binds
    try:
        with socket.socket(socket.AF_UNIX) as s:
            s.bind(str(probe))
        rows.append(Check("socket", True, "fail", f"{probe} ({len(str(probe).encode())} bytes) binds", ""))
    except OSError as e:
        rows.append(Check("socket", False, "fail", f"{probe} ({len(str(probe).encode())} bytes): {e}",
                          "a shorter XDG_RUNTIME_DIR or /tmp (AF_UNIX takes 107 bytes)"))
    finally:
        probe.unlink(missing_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    free = shutil.disk_usage(OUT).free / 2**30
    rows.append(Check("disk", free > 1, "fail", f"{free:.1f} GB free beside the results", "free some space"))
    report(rows)
    return 0 if passed(rows) else 1


def med(xs):
    return statistics.median(xs) if xs else None


def judge(path):
    """D-190: per clip x condition, blik against mpv on the same box (medians over the pairs). A clip x
    condition of the set with no row prints REFUSED (the box's `REFUSED` entry) or NOT RUN."""
    header, rows = results.load(path)
    by = {}
    for r in rows:
        if results.valid(r):
            by.setdefault((r["condition"], r["contender"], r["metric"]), []).append(float(r["value"]))
    host = (re.match(r"\d{4}-\d\d-\d\d-(.+?)-videos", Path(path).name) or [None, ""])[1]
    seen = {r["condition"] for r in rows}
    try:
        stems = [c.stem for c in set_files(header.get("set", "public-videos-1"))[1]]
    except (OSError, KeyError, tomllib.TOMLDecodeError):
        stems = []
    for stem in stems:
        for c in [c for c in header.get("conditions", "").split(",") if c]:
            if f"{stem}@{c}" in seen:
                continue
            why = next((w for g, w in REFUSED.get(host, []) if fnmatch.fnmatch(stem, g)), None)
            print(f"REFUSED  {stem}@{c}: {why}" if why else f"NOT RUN  {stem}@{c}")
    fails = 0
    who_ran = {w for _, w, _ in by}
    conds = sorted({c for c, _, _ in by if c != "grid"})
    if not {"blik", "mpv"} <= who_ran:
        print("no D-190 verdict: the run has not both blik and mpv")
        conds_verdict = []
    else:
        conds_verdict = conds
    for cond in conds_verdict:
        def g(who, metric, cond=cond):
            return med(by.get((cond, who, metric), []))
        frames = g("mpv", "frames") or g("blik", "frames")
        bd, md, bc, mc = g("blik", "dropped_delayed"), g("mpv", "dropped_delayed"), g("blik", "cpu_pct"), g("mpv", "cpu_pct")
        if None in (frames, bd, md, bc, mc):
            print(f"MISSING  {cond}: not every metric came in for both players")
            fails += 1
            continue
        line = (f"{cond}: drops blik {bd:.0f} / mpv {md:.0f} of {frames:.0f}; CPU blik {bc:.1f} % / mpv {mc:.1f} % "
                f"= {bc / max(mc, 0.1):.2f}x, {bc - mc:+.1f} points")
        if md > 0.01 * frames:
            print(f"BOTH-DROP  {line}")
            continue
        ok = bd <= md + 0.01 * frames and (bc / max(mc, 0.1) <= 1.5 or bc - mc <= 2.0)
        fails += not ok
        print(f"{'PASS' if ok else 'FAIL'}  {line}")
    # the desktop players (T-147): their numbers beside the verdict, no verdict of their own
    for cond in conds:
        for who in [p for p in PLAYERS if p in who_ran and p not in ("blik", "mpv")]:
            d, f, c = (med(by.get((cond, who, k), [])) for k in ("dropped_delayed", "frames", "cpu_pct"))
            if None not in (d, f, c):
                print(f"INFO  {cond}: {who} drops {d:.0f} of {f:.0f}; CPU {c:.1f} %")
    for metric in ("first_frame_ms", "seek10_ms", "seek2_ms"):
        vals = {who: [v for (c, w, mt), vs in by.items() if w == who and mt == metric and c != "grid" for v in vs]
                for who in PLAYERS if who in who_ran}
        got = {w: v for w, v in vals.items() if v}
        if got:
            print(f"{metric}: median " + " / ".join(f"{w} {med(v):.0f}" for w, v in got.items()) + " ms ("
                  + " / ".join(str(len(v)) for v in got.values()) + " runs)")
    grid = by.get(("grid", "blik", "grid_frame_ms"), [])
    if grid:
        print(f"grid: {len(grid)} frames, median {med(grid):.0f} ms, max {max(grid):.0f} ms")
    return 1 if fails else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--rig", choices=["display", "headless"], default="display")
    ap.add_argument("--set", default="public-videos-1")
    ap.add_argument("--set-dir", help="where the clips are, when not in bench/images/SET (a pushed copy on a fleet box)")
    ap.add_argument("--pairs", type=int, default=5)
    ap.add_argument("--conditions", default=",".join(CONDITIONS))
    ap.add_argument("--clips", default="*", help="a glob over the set's file names")
    ap.add_argument("--no-grid", action="store_true")
    ap.add_argument("--quick", action="store_true", help="two clips (a 4K and a Full HD H.264), one pair")
    ap.add_argument("--players", default="blik,mpv", help="comma list of " + ", ".join(PLAYERS) + " (T-147)")
    ap.add_argument("--tag", default="")
    ap.add_argument("--preflight", action="store_true")
    ap.add_argument("--judge", metavar="CSV")
    ap.add_argument("--frame-lines", action="store_true", help="blik --verbose; per-frame times in <csv>.frames.jsonl")
    ap.add_argument("--selftest-frame-lines", action="store_true")
    ap.add_argument("--mpv-log", action="store_true", help="libmpv's log per run; per-seek times in <csv>.seeks.jsonl")
    ap.add_argument("--selftest-seek-trace", action="store_true")
    ap.add_argument("--selftest-seek-clock", action="store_true")
    ap.add_argument("--osc", choices=["yes", "no"], default="yes",
                    help="mpv's on-screen controller in both players (T-322: no for the OSC's share of blik's CPU)")
    args = ap.parse_args()
    global OSC
    OSC = args.osc
    if args.selftest_frame_lines:
        return selftest_frame_lines()
    if args.selftest_seek_clock:
        return selftest_seek_clock()
    if args.selftest_seek_trace:
        return selftest_seek_trace()
    if args.judge:
        return judge(args.judge)
    players = [x for x in args.players.split(",") if x]
    if not players or any(x not in PLAYERS for x in players) or len(set(players)) != len(players):
        raise SystemExit(f"--players: a comma list of {', '.join(PLAYERS)}, each once")
    if args.preflight:
        return preflight(args)
    conds = [c for c in args.conditions.split(",") if c]
    if any(c not in CONDITIONS for c in conds):
        raise SystemExit(f"--conditions: {', '.join(CONDITIONS)}")
    folder, clips, sha = set_files(args.set, args.set_dir)
    clips = [c for c in clips if fnmatch.fnmatch(c.name, args.clips)]
    if args.quick:
        clips, args.pairs = [c for c in clips if c.name.endswith("-h264.mp4")][:1] + \
            [c for c in clips if c.name.startswith("vhd-") and c.name.endswith("-h264.mp4")][:1], 1
    if not clips:
        raise SystemExit("no clip matches")
    # looked at when they are used, not only by --check: a player opens what lies there
    if bad := not_as_listed(clips, sha, args.set):
        raise SystemExit("the set is not the one its toml names: " + "; ".join(bad[:4]))
    SCRATCH.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    host = Path("/etc/hostname").read_text().strip() if Path("/etc/hostname").exists() else os.uname().nodename
    out = OUT / f"{date.today()}-{host}-videos{('-' + args.tag) if args.tag else ''}.csv"
    frames_path = out.with_suffix(".frames.jsonl")
    if args.frame_lines:
        frames_path.unlink(missing_ok=True)  # one run's file, as the CSV is
    seeks_path = out.with_suffix(".seeks.jsonl")
    if args.mpv_log:
        seeks_path.unlink(missing_ok=True)
    vers = {pl: player_version(pl) for pl in players}
    # the version token only: mpv's first line carries a non-ASCII copyright sign
    short = {k: (v.split() + ["?", "?"])[1] for k, v in vers.items()}
    mpvdir, cfg = scratch_configs()
    m_start = manifest.capture("start")
    screen = Screen(args.rig)
    w = results.Writer(out, {"bench": "bench/video-bench.py (T-130, D-190)", "set": args.set, "rig": args.rig,
                             "pairs": args.pairs, "conditions": ",".join(conds), "play_s": PLAY_S,
                             "players": ",".join(players)})
    total = len(clips) * len(conds) * args.pairs * len(players)
    done, t_start, n_valid, first_whys, stopped = 0, time.monotonic(), 0, [], ""
    try:
        for clip in clips:
            if stopped:
                break
            with open(clip, "rb") as fh:  # warm the page cache: neither player pays a cold read
                while fh.read(1 << 22):
                    pass
            for cond in conds:
                if stopped:
                    break
                for pair in range(1, args.pairs + 1):
                    if stopped:
                        break
                    for player in (players if pair % 2 else players[::-1]):
                        fr = [] if args.frame_lines else None
                        sk = [] if args.mpv_log else None
                        m, note, why = one_run(screen, player, clip, cond, mpvdir, cfg, fr, sk)
                        if sk:
                            with open(seeks_path, "a") as fh:
                                fh.write(json.dumps({"contender": player, "condition": f"{clip.stem}@{cond}",
                                                     "run": pair, "seeks": sk, "valid": not why}) + "\n")
                            log("seeks: " + "; ".join(
                                f"{x.get('target')} s restart {x.get('restart_ms')} ms, vo waits "
                                f"{x.get('vo_waits_ms')}" + (f", first vframe {x['first_vframe_ms']}"
                                                              if "first_vframe_ms" in x else "")
                                if "why" not in x else x["why"] for x in sk))
                        if fr:
                            with open(frames_path, "a") as fh:
                                fh.write(json.dumps({"condition": f"{clip.stem}@{cond}", "run": pair, **fr[0],
                                                     "dropped": (m.get("dropped_delayed") or [None])[0],
                                                     "valid": not why}) + "\n")
                            log(f"frames: longest video-frame gap {fr[0]['longest_vframe_gap_ms']} ms "
                                f"at {fr[0]['gap_at_ms']} ms of {fr[0]['window_ms']}")
                        done += 1
                        for metric, (value, unit) in m.items():
                            ok = not why and value is not None
                            n_valid += ok
                            w.row(contender=player, version=short[player], condition=f"{clip.stem}@{cond}",
                                  metric=metric, unit=unit, run=pair, value="" if value is None else f"{value:.2f}",
                                  valid="yes" if ok else "no", note=why or note)
                        if why and not m:
                            w.row(contender=player, version=short[player], condition=f"{clip.stem}@{cond}",
                                  metric="first_frame_ms", unit="ms", run=pair, value="", valid="no", note=why)
                        log(f"{done}/{total} {player} {clip.stem} {cond} pair {pair}: "
                            + (why or f"cpu {m['cpu_pct'][0]:.1f} %, drops {m['dropped_delayed'][0]}, {note[:40]}"))
                        if done <= STOP_AFTER:
                            first_whys.append(why[:40] if why else "")
                        if done == STOP_AFTER and all(first_whys) and len(set(first_whys)) == 1:
                            stopped = why
                            break
        if not args.no_grid and not stopped and "blik" in players:
            n_all = len(set_files(args.set, args.set_dir)[1])
            for i, (ms, info) in enumerate(grid_run(screen, folder, n_all, cfg, mpvdir), 1):
                n_valid += ms is not None
                w.row(contender="blik", version=short["blik"], condition="grid", metric="grid_frame_ms",
                      unit="ms", run=i, value="" if ms is None else f"{ms:.1f}", valid="no" if ms is None else "yes",
                      note=info)
    finally:
        w.close()
        screen.down()
        static, pk = manifest.static(
            "blik", repo=ROOT, tested=BLIK, files=[ROOT / "bench" / "sets" / f"{args.set}.toml"], argv=sys.argv,
            contenders=short, version_argv=[str(BLIK), "--version"], driver=Path(__file__),
            extra={"frame_lines": args.frame_lines, "mpv_log": args.mpv_log, "rig": args.rig, "set": args.set, "set_dir": str(folder), "conditions": conds, "pairs": args.pairs,
                   "window": list(WINDOW), "play_s": PLAY_S, "players": players})
        record.write(out, static, pk, m_start, manifest.capture("end"))
    log(f"{done} runs in {(time.monotonic() - t_start) / 60:.1f} min -> {out}")
    if stopped:
        log(f"STOPPED: the first {STOP_AFTER} runs all failed the same way: {stopped}")
        return 1
    if not n_valid:
        log("FAILED: no valid row in the whole run")
        return 1
    judge(out)  # printed only: a FAIL is a result, the run itself went through (exit 0 for the kit's queue)
    return 0


if __name__ == "__main__":
    sys.exit(main())
