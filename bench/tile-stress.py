#!/usr/bin/env python
"""T-417 (D-389; the media library organizer's stress test, its handoff 2026-11-29: "users can go wild and have 99
tiles, blik should make a stress test of what is possible"): how many video tiles one blik window plays smoothly.
  python -I bench/tile-stress.py [--rig headless|display] [--mode 1920x1080] [--counts 4,9,12,16,25,36,49,99]
                                 [--codecs h264,hevc] [--secs 20] [--tag T]
The organizer's way: one window (`blik --tiles`, the grid layout, its bar off), then one helper per tile
(`blik --tile-into=WINDOW --input-ipc-server=TILE ... CLIP`), each started after the one before answers on its
socket. Synthetic 1080p clips of 30 s at 30 fps (a moving test pattern with grain, so each frame costs a real
decode), H.264 and HEVC, each tile at its own start offset and looping. Per box, output, codec and count, over
--secs once every tile plays:
  drop_pct_max   the worst tile's frame-drop-count + vo-delayed-frame-count, % of the frames it should have shown
  drop_pct_mean  the same over all tiles
  hw_tiles       tiles whose hwdec-current is a hardware decoder (the note names the decoders)
  frame_p95_ms   the window's frame gaps (`blik: frame ... since_ms`), 95th percentile
  cpu_pct        the window's process tree, % of one core
  rss_mib        its resident memory at the end
  gpu_busy_pct   the GPU's busy share (bench_kit.probes.gpuload), where the box reads one
  start_s        from the first helper to every tile playing
The verdict per count (the rule stated before the run, T-417): SMOOTH when no tile drops over 1 % of its frames.
A count whose tiles do not all start within START_S, or whose window stops answering, ends the codec's ladder:
the counts above it are not tried. Numbers only; the clips are generated here.
--rig headless is bench_kit's private sway (its output --mode); display is the session's own sway, a fleet box's
screen through bench_kit's queue (D-190: the kit runs it, blik writes it)."""
import argparse
import atexit
import json
import os
import re
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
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

BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
SCRATCH = ROOT / "bench" / "scratch" / "tile-stress"
OUT = ROOT / "bench" / "results"
COUNTS = (4, 9, 12, 16, 25, 36, 49, 99)
CLIP_S, FPS = 30, 30
START_S = 30.0  # one tile: its socket answers and its time-pos moves within this, or the ladder ends
DROP_RULE = 1.0  # % of a tile's frames: SMOOTH when no tile drops more
# sockets in a short folder: a fleet run dir's path runs past AF_UNIX's 107 bytes (video-bench, journal 0176)
SOCKS = Path(tempfile.mkdtemp(prefix="ts-", dir=os.environ.get("XDG_RUNTIME_DIR") or "/tmp"))
atexit.register(shutil.rmtree, SOCKS, True)
CODECS = {"h264": ["-c:v", "libx264", "-preset", "veryfast", "-g", "60"],
          "hevc": ["-c:v", "libx265", "-preset", "ultrafast", "-g", "60", "-x265-params", "log-level=error"]}


def log(msg):
    print(f"tile-stress: {msg}", flush=True)


def clip(codec, size="1920x1080"):
    """The codec's 1080p clip, made once per box (kept in the scratch by its arguments' name)."""
    SCRATCH.mkdir(parents=True, exist_ok=True)
    path = SCRATCH / f"clip-{codec}-{size}-{FPS}fps-{CLIP_S}s.mkv"
    if not path.exists():
        part = path.with_suffix(f".{os.getpid()}.mkv")
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i",
                        f"testsrc2=s={size}:r={FPS}:d={CLIP_S},noise=alls=12:allf=t+u,format=yuv420p",
                        *CODECS[codec], str(part)], check=True, stdin=subprocess.DEVNULL)
        os.replace(part, path)
    return path


class Screen:
    """The sway blik draws on: the session's own (display) or bench_kit's private one (headless, its --mode)."""

    def __init__(self, kind, mode):
        self.rig = None
        if kind == "headless":
            from bench_kit import rig as kit_rig  # noqa: PLC0415

            self.rig = kit_rig.Rig("blik-tilestress", SCRATCH / "rig")
            self.rig.up(gui=True, mode=mode)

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

    def down(self):
        if self.rig:
            self.rig.down(quiet=True)

    def sway(self, *args):
        """swaymsg on this screen's sway: (exit status, stdout)."""
        env = self.rig.driver_env() if self.rig else dict(os.environ)
        r = subprocess.run(["swaymsg", *args], env=env, capture_output=True, text=True, timeout=10,
                           stdin=subprocess.DEVNULL, check=False)
        return r.returncode, r.stdout

    def node(self, pid):
        """The window of `pid` in sway's tree, or None."""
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

    def fullscreen(self, pid):
        """The window of `pid` fullscreen on its output, as T-417 asks: (width, height) once sway's tree says it is,
        or None. On the headless rig the window fills the output anyway; on a fleet screen it may share a
        workspace."""
        if not wait_for(lambda: self.node(pid), START_S, 0.05):
            return None
        self.sway(f"[pid={pid}]", "fullscreen", "enable")
        if not wait_for(lambda: (self.node(pid) or {}).get("fullscreen_mode") == 1, 10, 0.05):
            return None
        r = (self.node(pid) or {}).get("rect", {})
        return r.get("width"), r.get("height")


def answers(path, timeout=2.0):
    """True when a fresh connection to the socket gets get_property's reply within `timeout` s."""
    try:
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(timeout)
            s.connect(str(path))
            s.sendall(b'{"command":["get_property","time-pos"],"request_id":1}\n')
            return b'"request_id":1' in s.recv(65536)
    except OSError:
        return False


def gaps(lines, t0_ms, t1_ms):
    """The window's frame gaps (ms) between two unix ms, from its `blik: frame unix_ms=N since_ms=G` lines."""
    out = []
    for x in lines:
        m = re.match(r"blik: frame unix_ms=(\d+) since_ms=([\d.]+)", x)
        if m and t0_ms <= int(m.group(1)) <= t1_ms:
            out.append(float(m.group(2)))
    return out


def p95(xs):
    return sorted(xs)[min(len(xs) - 1, int(0.95 * len(xs)))] if xs else None


COUNTERS = ("frame-drop-count", "vo-delayed-frame-count")


def counted(timed, name, a, b):
    """How much the counter `name` rose between monotonic times a and b, from a tile's property-change events
    (`Ipc.timed`): a value below the one before is a counter that restarted at 0 (mpv's drop counts start over
    when a looping tile's file starts again; T-417's first ladder read negative drops from two plain reads), so
    it counts in full. None when the tile never reported the counter."""
    seen = [(t, m.get("data")) for t, m in timed
            if m.get("event") == "property-change" and m.get("name") == name and m.get("data") is not None]
    if not seen:
        return None
    prev = next((v for t, v in reversed(seen) if t < a), 0)
    total = 0
    for t, v in seen:
        if a <= t <= b:
            total += v - prev if v >= prev else v
            prev = v
    return total


def fds(pid):
    """(open files, the soft limit on them) of a process, or (None, None) once it is gone."""
    try:
        soft = next(int(x.split()[3]) for x in Path(f"/proc/{pid}/limits").read_text().splitlines()
                    if x.startswith("Max open files"))
        return len(os.listdir(f"/proc/{pid}/fd")), soft
    except (OSError, StopIteration, ValueError):
        return None, None


def why_stuck(w, tiles_open, helper=None):
    """What the window says at a tile that does not come: its open files against the limit, its last error lines,
    and the helper's last line (a refusal, D-393)."""
    n, soft = fds(w.proc.pid)
    errs = [x for x in w.out if re.search(r"(?i)error|fail|too many|cannot|refused", x)][-3:]
    said = " | ".join(helper.out[-3:]) if helper is not None and helper.out else "no output"
    rc = helper.proc.poll() if helper is not None else None
    out = f"; the window: {n} open files of {soft} allowed with {tiles_open} tiles"
    out += f"; its last error lines: {' | '.join(errs)}" if errs else "; no error line"
    out += f"; its last lines: {' | '.join(w.out[-3:])}"
    return out + (f"; the helper (exit {rc}): {said}" if helper is not None else "")


def one_count(screen, codec, path, n, secs, cfg):
    """n tiles of `path` in one window: (rows {metric: (value, note)}, why it ended the ladder or "")."""
    env = screen.env(f"blik-tiles-{codec}-{n}")
    win = SOCKS / "w.sock"
    w = Proc([str(BLIK), "--verbose", "--tiles", "--config", str(cfg), f"--input-ipc-server={win}"], env)
    helpers, tiles = [], []
    try:
        if not wait_for(lambda: answers(win), START_S):
            return {}, f"the window did not answer on its socket within {START_S:.0f} s"
        size = screen.fullscreen(w.proc.pid)
        if size is None:
            return {}, "the window did not go fullscreen in sway's tree"
        t_start = time.monotonic()
        for k in range(n):
            sock = SOCKS / f"t{k}.sock"
            offset = (k * 2.9) % (CLIP_S - 2)
            helpers.append(Proc([str(BLIK), f"--tile-into={win}", "--config", str(cfg), f"--input-ipc-server={sock}",
                                 str(path)], env))
            h = helpers[-1]
            # a helper the window refused exits at once (D-393's line): no 30 s wait for its socket
            # the first answer counts: asking again at once timed out on a window busy for seconds a frame
            if not wait_for(lambda s=sock, h=h: answers(s) or h.proc.poll() is not None, START_S) \
                    or h.proc.poll() is not None:
                return {}, f"tile {k + 1} of {n}: its socket did not answer" + why_stuck(w, k, h)
            t = Ipc(sock, timeout=5)
            tiles.append(t)
            # a tile takes no mpv flags from its helper (ipc.rs `TileFlags`): its loop and its own place in
            # the clip go over its socket once the file is in
            if not wait_for(lambda t=t: (t.get("duration") or 0) > 0, START_S):
                return {}, f"tile {k + 1} of {n}: no duration within {START_S:.0f} s" + why_stuck(w, k)
            t.cmd("set_property", "loop-file", "inf")
            t.cmd("seek", round(offset, 1), "absolute")
            for i, name in enumerate(COUNTERS, start=1):
                t.cmd("observe_property", i, name)
        for k, t in enumerate(tiles):
            if not wait_for(lambda t=t: t.get("time-pos") is not None and t.get("pause") is False, START_S):
                return {}, f"tile {k + 1} of {n} did not play within {START_S:.0f} s"
        start_s = time.monotonic() - t_start
        time.sleep(1.0)  # each tile past its first frames: a start's own drops are not the steady state
        tree = Tree(w.proc.pid)
        gpu = None
        try:
            from bench_kit.probes import gpuload  # noqa: PLC0415

            gpu = gpuload.Monitor(roots=[w.proc.pid])
            gpu.start()
            g0 = gpu.mark()
        except Exception as e:  # noqa: BLE001 - a box without a readable GPU keeps the other numbers
            log(f"no GPU load on this box: {e}")
            gpu = None
        a, t0, m0 = tree.sample(), int(time.time() * 1000), time.monotonic()
        end = time.monotonic() + secs
        while time.monotonic() < end:
            if w.proc.poll() is not None:
                return {}, f"the window exited with {w.proc.returncode} while {n} tiles played"
            time.sleep(0.5)
        b, t1, m1 = tree.sample(), int(time.time() * 1000), time.monotonic()
        open_files, soft = fds(w.proc.pid)
        # a window at seconds a frame answers late, not never (64 small tiles, testpc 2026-12-18)
        if not answers(win, START_S):
            return {}, f"the window stopped answering on its socket with {n} tiles"
        per = []
        for t in tiles:
            with t.lock:
                timed = list(t.timed)
            per.append([counted(timed, name, m0, m1) for name in COUNTERS])
        if any(c is None for p in per for c in p):
            return {}, f"{sum(c is None for p in per for c in p)} drop counters never reported over {n} tiles"
        hw = [t.get("hwdec-current") or "no" for t in tiles]
        busy = None
        if gpu is not None:
            busy = gpu.window(g0, gpu.mark()).get("gpu_busy_mean")
            gpu.stop()
        frames = FPS * (m1 - m0)
        # dropped and late frames, each a share of the frames due: one frame can count in both (a late frame mpv
        # then drops), so the sum may pass 100 % on a tile that shows almost nothing
        drops = [100.0 * (d + late) / frames for d, late in per]
        late_max = max(100.0 * late / frames for _, late in per)
        g = gaps(w.out, t0, t1)
        decoders = ", ".join(f"{d} {hw.count(d)}" for d in sorted(set(hw)))
        rows = {"drop_pct_max": (max(drops), f"{n} tiles; dropped + late"), "drop_pct_mean": (statistics.mean(drops), ""),
                "late_pct_max": (late_max, "vo-delayed-frame-count alone"),
                "hw_tiles": (sum(d not in ("no", "") for d in hw), decoders),
                "frame_p95_ms": (p95(g), f"{len(g)} frames"), "cpu_pct": (cpu_pct(a, b), "the window's tree"),
                "rss_mib": (b.rss_kib / 1024, ""), "start_s": (start_s, "first helper to every tile playing"),
                "open_files": (open_files, f"the window's, of {soft} allowed (soft RLIMIT_NOFILE)"),
                "window_w": (size[0], f"fullscreen {size[0]}x{size[1]}"), "window_h": (size[1], "")}
        if busy is not None:
            rows["gpu_busy_pct"] = (busy, "the device's busy share")
        return rows, ""
    finally:
        for t in tiles:
            t.close()
        for h in helpers:
            h.stop()
        w.stop()
        for f in SOCKS.iterdir():
            f.unlink(missing_ok=True)


def selftest():
    """`gaps` keeps the lines inside the window only, `p95` picks the 95th of 20 (bench-test)."""
    lines = ["blik: frame unix_ms=100 since_ms=16.7", "blik: frame unix_ms=200 since_ms=33.4",
             "blik: tiles 4 grid focus 1: 0,0,1,1", "blik: frame unix_ms=300 since_ms=50"]
    assert gaps(lines, 150, 300) == [33.4, 50.0], gaps(lines, 150, 300)
    assert p95([float(x) for x in range(1, 21)]) == 20.0
    assert p95([]) is None
    # a counter at 3 before the window, rising to 5, restarting (loop) and rising to 2: 2 + 2 counted
    ev = [(0.5, {"event": "property-change", "name": "frame-drop-count", "data": 3}),
          (1.5, {"event": "property-change", "name": "frame-drop-count", "data": 5}),
          (2.0, {"event": "property-change", "name": "frame-drop-count", "data": 0}),
          (2.5, {"event": "property-change", "name": "frame-drop-count", "data": 2}),
          (9.0, {"event": "property-change", "name": "frame-drop-count", "data": 7})]
    assert counted(ev, "frame-drop-count", 1.0, 3.0) == 4, counted(ev, "frame-drop-count", 1.0, 3.0)
    assert counted(ev, "vo-delayed-frame-count", 1.0, 3.0) is None
    assert counted(ev[:1], "frame-drop-count", 1.0, 3.0) == 0
    print("tile-stress selftest: ok")


def main():
    global START_S, FPS  # noqa: PLW0603 - the waits and the clips read them; one value per run
    if sys.argv[1:] == ["--selftest"]:
        selftest()
        return
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--rig", choices=("headless", "display"), default="headless")
    ap.add_argument("--mode", default="1920x1080", help="headless: the private sway's output mode")
    ap.add_argument("--counts", default=",".join(map(str, COUNTS)))
    ap.add_argument("--codecs", default="h264,hevc")
    ap.add_argument("--secs", type=float, default=20.0)
    # D-393's check past 1024 open files: small clips hold a tile's files without saturating the decoder
    ap.add_argument("--clip-size", default="1920x1080", help="the clips' WxH (1080p by default)")
    # the Rust GUI study's ask for f1vrooom (2026-12-19): race feeds are likely 50 fps (UNVERIFIED there)
    ap.add_argument("--fps", type=int, default=FPS, help="the clips' frame rate (30 by default)")
    # past about 56 tiles a tile's socket took over 30 s to answer even with 320x180 clips (testpc 2026-12-18)
    ap.add_argument("--start-s", type=float, default=START_S, help="seconds one tile may take to start")
    ap.add_argument("--tag", default="")
    # rule 35: a run has a time budget; a count is not started once it is spent (T-417's first testpc run had
    # none and ran past an hour on a 25 min guess)
    ap.add_argument("--budget-min", type=float, default=20.0, help="stop starting counts after this many minutes")
    args = ap.parse_args()
    START_S = args.start_s
    FPS = args.fps
    counts = [int(c) for c in args.counts.split(",")]
    codecs = args.codecs.split(",")
    if not BLIK.exists():
        raise SystemExit(f"tile-stress: no blik at {BLIK} (just bench-build, or BLIK=)")
    host = socket.gethostname()
    out = OUT / f"{date.today()}-{host}-tile-stress-{args.rig}{'-' + args.mode if args.rig == 'headless' else ''}" \
                f"{'-' + str(FPS) + 'fps' if FPS != 30 else ''}{'-' + args.tag if args.tag else ''}.csv"
    OUT.mkdir(parents=True, exist_ok=True)
    version = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True, check=False).stdout.strip()
    cfg = SCRATCH / "tiles.toml"
    SCRATCH.mkdir(parents=True, exist_ok=True)
    cfg.write_text('[ui]\nchrome = "minimal"\n\n[video]\ntiles = 99\ntiles_bar = "off"\ntiles_layout = "grid"\n')
    clips = {c: clip(c, args.clip_size) for c in codecs}
    screen = Screen(args.rig, args.mode)
    w = results.Writer(out, {"bench": "bench/tile-stress.py (T-417)", "rig": args.rig, "mode": args.mode if args.rig == "headless" else "the screen's (the window_w / window_h rows)", "clip": f"{args.clip_size} {FPS} fps {CLIP_S} s",
                             "secs": args.secs, "rule": f"SMOOTH: no tile drops over {DROP_RULE} % of its frames"})
    t_all = time.monotonic()
    try:
        for codec in codecs:
            for i, n in enumerate(counts):
                spent = time.monotonic() - t_all
                if spent > args.budget_min * 60:
                    w.row(contender="blik", version=version, condition=f"{codec}-budget", metric="drop_pct_max",
                          unit="pct", run=n, value="", valid="no",
                          note=f"not run: the budget of {args.budget_min:.0f} min was spent ({spent:.0f} s)")
                    log(f"{codec}: {n} tiles and up not run: the budget of {args.budget_min:.0f} min is spent "
                        f"({spent:.0f} s)")
                    break
                log(f"{codec}: {n} tiles (count {i + 1} of {len(counts)}, {spent:.0f} s so far)")
                t_count = time.monotonic()
                rows, why = one_count(screen, codec, clips[codec], n, args.secs, cfg)
                log(f"{codec}: {n} tiles took {time.monotonic() - t_count:.0f} s")
                cond = f"{codec}-{args.mode if args.rig == 'headless' else 'screen'}"
                if why:
                    w.row(contender="blik", version=version, condition=cond, metric="drop_pct_max", unit="pct",
                          run=n, value="", valid="no", note=why)
                    log(f"{codec}: {n} tiles: {why}; the counts above it are not tried")
                    break
                for metric, (value, note) in rows.items():
                    w.row(contender="blik", version=version, condition=cond, metric=metric,
                          unit={"cpu_pct": "pct", "rss_mib": "MiB", "hw_tiles": "count", "start_s": "s", "open_files": "count", "window_w": "px", "window_h": "px",
                                "gpu_busy_pct": "pct"}.get(metric, "pct" if "pct" in metric else "ms"),
                          run=n, value="" if value is None else round(value, 2), valid="no" if value is None else "yes",
                          note=note)
                smooth = rows["drop_pct_max"][0] <= DROP_RULE
                log(f"{codec}: {n} tiles {'SMOOTH' if smooth else 'NOT SMOOTH'}: worst tile drops "
                    f"{rows['drop_pct_max'][0]:.2f} %, frame p95 {rows['frame_p95_ms'][0] or 0:.1f} ms, "
                    f"cpu {rows['cpu_pct'][0]:.0f} %, rss {rows['rss_mib'][0]:.0f} MiB, "
                    f"hardware {rows['hw_tiles'][0]}/{n} ({rows['hw_tiles'][1]}), start {rows['start_s'][0]:.1f} s, "
                    f"open files {rows['open_files'][0]} ({rows['open_files'][1]})")
    finally:
        w.close()
        screen.down()
    log(f"results in {out}, {time.monotonic() - t_all:.0f} s")


if __name__ == "__main__":
    main()
