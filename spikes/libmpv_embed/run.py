#!/usr/bin/env python
"""Spike S22 driver (RUN.md): each clip in the spike's bridges and in standalone mpv, inside bench_kit's
private headless sway with its private PipeWire (never the owner's screen or sound), driven through mpv's
JSON IPC with one timeline, so every player gets the same questions.

usage (from blik's root, after `cargo build --release --offline` in spikes/libmpv_embed):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/libmpv_embed/run.py [--runs N]
        [--players sw,glow,dmabuf,mpv-gpu,mpv-gpu-next] [--clips name,...] [--shots]
Prints one `RUN {json}` line per run.
"""

import argparse
import json
import os
import signal
import socket
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "libmpv_embed" / "target" / "release" / "blik-libmpv-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s22"
CLIPS = SCRATCH / "clips"
ALL_CLIPS = ["h264-1080p60", "hevc-1080p60", "av1-1080p60", "h264-2160p30", "hevc-2160p60", "av1-2160p60",
             "hdr10-hevc-2160p30", "hlg-hevc-1080p60"]
ALL_PLAYERS = ["sw", "glow", "dmabuf", "mpv-gpu", "mpv-gpu-next"]
PLAY_S = 12.0


def cpu_ticks(pid):
    """utime + stime of the process (all threads), in clock ticks."""
    f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])


TICK = os.sysconf("SC_CLK_TCK")


class Ipc:
    def __init__(self, path, timeout=15):
        end = time.monotonic() + timeout
        while True:
            try:
                self.s = socket.socket(socket.AF_UNIX)
                self.s.connect(str(path))
                break
            except OSError:
                if time.monotonic() > end:
                    raise
                time.sleep(0.02)
        self.events = []
        self.replies = {}
        self.cv = threading.Condition()
        self.rid = 0
        threading.Thread(target=self._read, daemon=True).start()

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
                try:
                    m = json.loads(line)
                except ValueError:
                    continue
                with self.cv:
                    if "event" in m:
                        self.events.append((time.monotonic(), m["event"]))
                    elif "request_id" in m:
                        self.replies[m["request_id"]] = m
                    self.cv.notify_all()

    def cmd(self, *args, timeout=5):
        with self.cv:
            self.rid += 1
            rid = self.rid
        self.s.sendall(json.dumps({"command": list(args), "request_id": rid}).encode() + b"\n")
        with self.cv:
            self.cv.wait_for(lambda: rid in self.replies, timeout)
            return self.replies.pop(rid, {"error": "timeout"})

    def get(self, name):
        r = self.cmd("get_property", name)
        return r.get("data") if r.get("error") == "success" else None

    def wait_event(self, name, after, timeout=10):
        with self.cv:
            self.cv.wait_for(lambda: any(t > after and e == name for t, e in self.events), timeout)
            hits = [t for t, e in self.events if t > after and e == name]
        return hits[0] if hits else None


def launch(player, clip, sock, env, extra=()):
    if player in ("sw", "glow", "dmabuf"):
        argv = [str(SPIKE), "--bridge", player, "--ipc", str(sock), *extra, str(clip)]
    else:
        vo = player.removeprefix("mpv-")
        argv = ["mpv", "--no-config", f"--vo={vo}", "--hwdec=vaapi", f"--input-ipc-server={sock}", "--idle=yes",
                "--keep-open=yes", "--osc=no", "--terminal=no", str(clip)]
    return subprocess.Popen(argv, env=env, cwd=SCRATCH, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True, start_new_session=True)


def one(rig, player, clip_name, shots):
    clip = CLIPS / f"{clip_name}.mkv"
    sock = SCRATCH / f"ipc-{player}.sock"
    sock.unlink(missing_ok=True)
    env = rig.env_for(f"s22-{player}", fresh=True)
    if os.environ.get("SPIKE_MPV_LOG"):
        env["SPIKE_MPV_LOG"] = str(SCRATCH / f"mpv-{player}-{clip_name}.log")
    out = []
    t_launch = time.monotonic()
    proc = launch(player, clip, sock, env)
    threading.Thread(target=lambda: [out.append(x.rstrip("\n")) for x in proc.stdout], daemon=True).start()
    res = {"player": player, "clip": clip_name}
    try:
        ipc = Ipc(sock)
        t_first = ipc.wait_event("playback-restart", t_launch, 20)
        if t_first is None:
            res["error"] = "no playback-restart within 20 s"
            return res
        res["first_restart_ms"] = round((t_first - t_launch) * 1000, 1)
        time.sleep(1.0)
        c0, w0 = cpu_ticks(proc.pid), time.monotonic()
        d0 = {k: ipc.get(k) or 0 for k in ("frame-drop-count", "decoder-frame-drop-count",
                                            "vo-delayed-frame-count")}
        sync = []
        while time.monotonic() - w0 < PLAY_S:
            time.sleep(0.5)
            v = ipc.get("avsync")
            if v is not None:
                sync.append(v)
        c1, w1 = cpu_ticks(proc.pid), time.monotonic()
        d1 = {k: ipc.get(k) or 0 for k in d0}
        res["cpu_play_pct"] = round((c1 - c0) / TICK / (w1 - w0) * 100, 1)
        for k in d0:
            res[k] = d1[k] - d0[k]
        fps = ipc.get("container-fps") or 0
        res["fps"] = fps
        res["frames_expected"] = round(fps * (w1 - w0))
        res["avsync_max_ms"] = round(max((abs(x) for x in sync), default=-1) * 1000, 1)
        res["avsync_n"] = len(sync)
        res["hwdec"] = ipc.get("hwdec-current")
        res["audio"] = ipc.get("current-ao")
        # seeks: a keyframe seek and an exact one, each to the next playback-restart
        t = time.monotonic()
        ipc.cmd("seek", 20, "absolute")
        t2 = ipc.wait_event("playback-restart", t)
        res["seek_key_ms"] = round((t2 - t) * 1000, 1) if t2 else None
        t = time.monotonic()
        ipc.cmd("seek", 8.5, "absolute+exact")
        t2 = ipc.wait_event("playback-restart", t)
        res["seek_exact_ms"] = round((t2 - t) * 1000, 1) if t2 else None
        # paused: the load of a still video
        ipc.cmd("set_property", "pause", True)
        time.sleep(1.0)
        c0, w0 = cpu_ticks(proc.pid), time.monotonic()
        time.sleep(3.0)
        c1, w1 = cpu_ticks(proc.pid), time.monotonic()
        res["cpu_paused_pct"] = round((c1 - c0) / TICK / (w1 - w0) * 100, 2)
        if shots:
            t = time.monotonic()
            ipc.cmd("seek", 10, "absolute+exact")
            ipc.wait_event("playback-restart", t)
            time.sleep(0.6)
            shot = SCRATCH / "shots" / f"{clip_name}-{player}.png"
            shot.parent.mkdir(exist_ok=True)
            subprocess.run(["grim", str(shot)], env=rig.driver_env(), check=True)
            res["shot"] = shot.name
        ipc.cmd("quit", timeout=2)
        try:
            proc.wait(10)
        except subprocess.TimeoutExpired:
            res["error"] = "did not quit"
    except Exception as e:  # noqa: BLE001 - recorded in the run line
        res["error"] = f"{type(e).__name__}: {e}"
    finally:
        if proc.poll() is None:  # by the recorded pid only (never by name)
            proc.send_signal(signal.SIGTERM)
            try:
                proc.wait(5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(5)
        time.sleep(0.3)
        for line in out:
            if line.startswith("spike: first-render "):
                res["first_render_ms"] = float(line.split()[2])
            if line.startswith("spike: stats "):
                f = line.split()
                res["renders"] = int(f[3])
                res["render_ms_mean"] = float(f[7])
                res["render_ms_max"] = float(f[9])
        errs = [x for x in out if "error" in x.lower() or "fail" in x.lower() or x.startswith("spike: ") and "render:" in x]
        if errs:
            res["log"] = errs[-3:]
    return res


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


def keytest(rig, kb, player):
    """H-74's keys replayed: each key through the kit's virtual keyboard (after a focus guard), then the
    property it should change, read over IPC. Returns (name, ok, detail) rows."""
    rows = []
    sock = SCRATCH / f"ipc-{player}-keys.sock"
    sock.unlink(missing_ok=True)
    t0 = time.monotonic()
    proc = launch(player, CLIPS / "h264-1080p60.mkv", sock, rig.env_for(f"s22-keys-{player}", fresh=True))
    threading.Thread(target=lambda: [None for _ in proc.stdout], daemon=True).start()
    drv = rig.driver_env()
    try:
        ipc = Ipc(sock)
        ipc.wait_event("playback-restart", t0, 20)
        end = time.monotonic() + 5
        while focused_pid(drv) != proc.pid and time.monotonic() < end:
            time.sleep(0.05)

        def tap(key):
            if focused_pid(drv) != proc.pid:
                raise RuntimeError(f"the spike is not focused - {key} not sent")
            kb.tap(key)
            time.sleep(0.4)

        tap("space")
        rows.append(("space pauses", ipc.get("pause") is True, ipc.get("pause")))
        ipc.cmd("seek", 10, "absolute+exact")
        time.sleep(0.4)
        for key, want in (("Right", 15), ("Left", 10), ("Up", 28), ("Down", 0)):
            tap(key)
            pos = ipc.get("time-pos")
            if pos is None:  # a seek past an end may leave no position for a moment
                time.sleep(0.6)
                pos = ipc.get("time-pos")
            # keyframe seeks land on a keyframe (every 2 s here); 60 s past either end clamps to it
            ok = pos is not None and abs(pos - want) < 2.1
            rows.append((f"{key} seeks", ok, round(pos, 2)))
        tap("space")
        rows.append(("space resumes", ipc.get("pause") is False, ipc.get("pause")))
        v0 = ipc.get("volume")
        tap("9")
        rows.append(("9 lowers the volume by 2", ipc.get("volume") == v0 - 2, (v0, ipc.get("volume"))))
        tap("0")
        rows.append(("0 raises it back", ipc.get("volume") == v0, ipc.get("volume")))
        tap("m")
        rows.append(("m mutes", ipc.get("mute") is True, ipc.get("mute")))
        tap("m")
        rows.append(("m unmutes", ipc.get("mute") is False, ipc.get("mute")))
        tap("q")
        try:
            proc.wait(5)
            rows.append(("q quits", True, proc.returncode))
        except subprocess.TimeoutExpired:
            rows.append(("q quits", False, "still running"))
    except Exception as e:  # noqa: BLE001 - a FAIL row
        rows.append(("the key test ran to the end", False, f"{type(e).__name__}: {e}"))
    finally:
        if proc.poll() is None:  # by the recorded pid only
            proc.send_signal(signal.SIGTERM)
            proc.wait(5)
    return rows


def window_rect(drv, pid):
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("pid") == pid:
            r = n["rect"]
            return r["x"], r["y"], r["width"], r["height"]
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def grab(drv, x, y, w, h):
    """The region's pixels (grim, PPM), as bytes of RGB."""
    out = subprocess.run(["grim", "-t", "ppm", "-g", f"{x},{y} {w}x{h}", "-"], env=drv, capture_output=True,
                         check=True).stdout
    # P6\n<w> <h>\n255\n<pixels>
    parts = out.split(b"\n", 3)
    return parts[3]


def mean_diff(a, b):
    n = min(len(a), len(b))
    return sum(abs(a[i] - b[i]) for i in range(0, n, 7)) / max(1, len(range(0, n, 7)))


def osctest(rig, kb, case, config):
    """D-180's input on the glow bridge with --forward: libmpv's own OSC appears on a mouse move at the bottom,
    right click pauses, `.` steps a frame, `l` sets A; with `config` (a scratch COPY of the owner's mpv folder)
    and profile a media library organizer, uosc and thumbfast load inside libmpv. Returns (name, ok, detail) rows."""
    from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
    rows = []
    sock = SCRATCH / f"ipc-osc-{case}.sock"
    sock.unlink(missing_ok=True)
    log = SCRATCH / f"osc-{case}.log"
    log.unlink(missing_ok=True)
    extra = ["--forward"]
    if config:
        extra += ["--mpv-config", str(config), "--mpv-profile", "a media library organizer"]
    env = rig.env_for(f"s22-osc-{case}", fresh=True)
    env["SPIKE_MPV_LOG"] = str(log)
    t0 = time.monotonic()
    proc = launch("glow", CLIPS / "h264-1080p60.mkv", sock, env, extra)
    out = []
    threading.Thread(target=lambda: [out.append(x.rstrip()) for x in proc.stdout], daemon=True).start()
    drv = rig.driver_env()
    ptr = None
    try:
        ipc = Ipc(sock)
        ipc.wait_event("playback-restart", t0, 20)
        end = time.monotonic() + 5
        while focused_pid(drv) != proc.pid and time.monotonic() < end:
            time.sleep(0.05)

        def guard(what):
            if focused_pid(drv) != proc.pid:
                raise RuntimeError(f"the spike is not focused - {what} not sent")

        ipc.cmd("set_property", "pause", True)
        ipc.cmd("seek", 10, "absolute+exact")
        x, y, w, h = window_rect(drv, proc.pid)
        ptr = VirtualPointer(drv)
        guard("pointer move")
        ptr.move_to(x + w // 2, y + h // 4)
        time.sleep(0.2)
        ptr.move_to(x + 5, y + 5)
        time.sleep(3.0)  # the OSC hides after its timeout
        band = (x, y + h * 85 // 100, w, h * 15 // 100)
        quiet = grab(drv, *band)
        guard("pointer move")
        ptr.move_to(x + w // 2, y + h - 40)
        time.sleep(0.6)
        shown = grab(drv, *band)
        d = mean_diff(quiet, shown)
        rows.append(("a mouse move at the bottom draws the OSC into the frame", d > 2.0, round(d, 2)))
        shot = SCRATCH / "shots" / f"osc-{case}.png"
        shot.parent.mkdir(exist_ok=True)
        subprocess.run(["grim", "-g", f"{x},{y} {w}x{h}", str(shot)], env=drv, check=True)
        guard("right click")
        ptr.move_to(x + w // 2, y + h // 3)
        ptr.click("right")
        time.sleep(0.4)
        rows.append(("right click resumes (it was paused)", ipc.get("pause") is False, ipc.get("pause")))
        guard("right click")
        ptr.click("right")
        time.sleep(0.4)
        rows.append(("right click pauses", ipc.get("pause") is True, ipc.get("pause")))
        f0 = ipc.get("estimated-frame-number")
        guard("period")
        kb.tap("period")
        time.sleep(0.4)
        f1 = ipc.get("estimated-frame-number")
        rows.append((". steps one frame", f0 is not None and f1 == f0 + 1, (f0, f1)))
        guard("l")
        kb.tap("l")
        time.sleep(0.4)
        a = ipc.get("ab-loop-a")
        rows.append(("l sets A of the A-B loop", a not in (None, "no"), a))
        guard("Right")
        p0 = ipc.get("time-pos")
        kb.tap("Right")
        time.sleep(0.5)
        p1 = ipc.get("time-pos")
        rows.append(("Right seeks 5 s (mpv's binding)", p0 is not None and p1 is not None and 3 < p1 - p0 < 7,
                     (p0, p1)))
        text = log.read_text(errors="replace") if log.exists() else ""
        if config:
            for name in ("uosc", "thumbfast"):
                ok = any(f"[{name}]" in ln and "Loading lua script" in ln for ln in text.splitlines())
                rows.append((f"{name} loads inside libmpv", ok, "log" if ok else "no load line"))
            rows.append(("the built-in OSC stays off under uosc (profile osc=no)", ipc.get("osc") is False,
                         ipc.get("osc")))
        else:
            rows.append(("the built-in OSC is on", ipc.get("osc") is True, ipc.get("osc")))
        guard("q")
        kb.tap("q")
        try:
            proc.wait(5)
            rows.append(("q quits", True, proc.returncode))
        except subprocess.TimeoutExpired:
            rows.append(("q quits", False, "still running"))
    except Exception as e:  # noqa: BLE001 - a FAIL row
        rows.append(("the OSC test ran to the end", False, f"{type(e).__name__}: {e}"))
    finally:
        if ptr:
            ptr.close()
        if proc.poll() is None:  # by the recorded pid only
            proc.send_signal(signal.SIGTERM)
            proc.wait(5)
    bad = [x for x in out if "error" in x.lower()]
    if bad:
        rows.append(("no error lines from the spike", False, bad[-3:]))
    return rows


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--players", default=",".join(ALL_PLAYERS))
    ap.add_argument("--clips", default=",".join(ALL_CLIPS))
    ap.add_argument("--shots", action="store_true")
    ap.add_argument("--keys", action="store_true", help="replay H-74's keys on the GPU bridges, nothing else")
    ap.add_argument("--osc", metavar="MPV_DIR_COPY", help="D-180's input + OSC on glow; a scratch COPY of an mpv "
                    "config folder for the a media library organizer profile case")
    a = ap.parse_args()
    if not SPIKE.exists():
        print(f"no {SPIKE}: build the spike first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    rig = kit_rig.Rig("blik-s22", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    if a.osc:
        from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
        kb = VirtualKeyboard(rig.driver_env())
        failed = 0
        try:
            for case, config in (("plain", None), ("a media library organizer", Path(a.osc))):
                for name, ok, detail in osctest(rig, kb, case, config):
                    failed += not ok
                    print(f"{'PASS' if ok else 'FAIL'}  {case}: {name}  ({detail})", flush=True)
        finally:
            kb.close()
            rig.down(quiet=True)
        print(f"osc: {'all PASS' if not failed else f'{failed} FAIL'}")
        return 1 if failed else 0
    if a.keys:
        from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
        kb = VirtualKeyboard(rig.driver_env())
        failed = 0
        try:
            for player in ("dmabuf", "glow"):
                for name, ok, detail in keytest(rig, kb, player):
                    failed += not ok
                    print(f"{'PASS' if ok else 'FAIL'}  {player}: {name}  ({detail})", flush=True)
        finally:
            kb.close()
            rig.down(quiet=True)
        print(f"keys: {'all PASS' if not failed else f'{failed} FAIL'}")
        return 1 if failed else 0
    try:
        for clip in a.clips.split(","):
            for player in a.players.split(","):
                for n in range(a.runs):
                    res = one(rig, player, clip, a.shots and n == 0)
                    res["run"] = n + 1
                    print("RUN " + json.dumps(res), flush=True)
    finally:
        rig.down(quiet=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
