#!/usr/bin/env python
"""R-7 (H-4): blik's own timers on a slow machine, driven over its IPC socket, keys from a virtual
keyboard. Needs no probe and no bench_kit install on that machine: this file plus a copy of
bench_kit's vkbd.py (stdlib only, used unchanged) beside it.

Per mode (the default renderer, vulkan-performance, gl, --no-gpu), from blik's --verbose lines:
- opens: OPENS starts on the folder; blik's start stamps (t_run_native, t_app_new,
  t_first_frame), its first paint (mono_ms, decode, scale, upload), and the driver's time from
  the spawn to the first paint and to the full-size frame;
- riffle: playlist-next over the list at a person's pace (GAP s apart): the driver's time from
  the command to blik's `showing` line, blik's decode / upload ms, fit or full (a scaled
  picture's full decode waits for a zoom, so the riffle has no `full` line to wait for);
- idle: blik's CPU over IDLE_S seconds once the riffle settled, and its RSS;
- zoom: `equal` (zoom_in) x STEPS then `minus` (zoom_out) x STEPS through the virtual keyboard,
  each after a focus guard (sway's focused window has blik's pid): the CPU seconds per step and
  the time until blik's CPU is quiet again (/proc ticks are 10 ms, polled every 20 ms).

The pictures may be the owner's (global rule: counts come back, never names). blik's lines carry
paths, so none is printed as is: the driver prints numbers it computed, and `say` holds back any
line with a path token.

usage on the box (WAYLAND_DISPLAY and XDG_RUNTIME_DIR from the environment, SWAYSOCK found there):
    python -I r7-drive.py --pics DIR [--blik /usr/bin/blik] [--modes default,gl] [--opens 3]
locally, in bench_kit's private headless sway (never the owner's screen):
    python -I scripts/r7-drive.py --kit --pics bench/images/public-camera
"""

import argparse
import json
import os
import re
import shlex
import shutil
import signal
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
KIT = Path(os.environ.get("BENCH_KIT", HERE.parent.parent / "bench_kit"))
PATH_TOKEN = re.compile(r"(^| )/[^ ]+")
TICK = os.sysconf("SC_CLK_TCK")
CONF = {
    "default": ([], ""),
    "vulkan-performance": ([], '[perf]\nrenderer = "vulkan-performance"\n'),
    "gl": ([], '[perf]\nrenderer = "gl"\n'),
    "no-gpu": (["--no-gpu"], ""),
}
STAMP = re.compile(r"^blik: t_(\w+)=(\d+)$")
NUM = re.compile(r"(\w+)=([0-9.]+)")


def say(line=""):
    if PATH_TOKEN.search(line):
        print("r7-drive: a line holding a path was held back", flush=True)
        return
    print(line, flush=True)


def redact(s):
    return PATH_TOKEN.sub(r"\1<path>", s)


def nums(line):
    return {k: float(v) for k, v in NUM.findall(line)}


def summary(xs, unit="ms"):
    if not xs:
        return "none"
    xs = sorted(xs)
    return f"median {statistics.median(xs):.1f} {unit}, min {xs[0]:.1f}, max {xs[-1]:.1f} (n {len(xs)})"


class Blik:
    """One blik process; its output lines kept with the driver's arrival time."""

    def __init__(self, exe, env, args, cwd, wrap=()):
        self.t0 = time.monotonic()
        self.proc = subprocess.Popen([*wrap, exe, *args], env=env, cwd=cwd, stdout=subprocess.PIPE,
                                     stderr=subprocess.PIPE, text=True, start_new_session=True)
        self.out, self.err = [], []
        for stream, sink in ((self.proc.stdout, self.out), (self.proc.stderr, self.err)):
            threading.Thread(target=self._pump, args=(stream, sink), daemon=True).start()

    @staticmethod
    def _pump(stream, sink):
        for line in stream:
            sink.append((time.monotonic(), line.rstrip("\n")))

    def find(self, pred, since=0, timeout=60.0, stderr=False):
        """The first (index, time, line) at or after `since` matching `pred`, else None."""
        sink = self.err if stderr else self.out
        end = time.monotonic() + timeout
        while True:
            for i in range(since, len(sink)):
                t, line = sink[i]
                if pred(line):
                    return i, t, line
            if time.monotonic() > end or self.proc.poll() is not None and since >= len(sink):
                return None
            time.sleep(0.005)

    def cpu_s(self):
        stat = Path(f"/proc/{self.proc.pid}/stat").read_text()
        f = stat[stat.rfind(")") + 2:].split()
        return (int(f[11]) + int(f[12])) / TICK

    def rss_mb(self):
        for line in Path(f"/proc/{self.proc.pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1]) / 1024
        return 0.0

    def stop(self):
        """By the recorded pid only (never by name): SIGTERM, then SIGKILL."""
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(5)


def ipc(sock_path, *command, timeout=10.0):
    """One command over blik's socket; its reply (events are skipped)."""
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.settimeout(timeout)
    end = time.monotonic() + timeout
    while True:
        try:
            s.connect(str(sock_path))
            break
        except (FileNotFoundError, ConnectionRefusedError):
            if time.monotonic() > end:
                raise
            time.sleep(0.02)
    with s, s.makefile("r") as f:
        s.sendall(json.dumps({"command": list(command), "request_id": 1}).encode() + b"\n")
        for line in f:
            msg = json.loads(line)
            if msg.get("request_id") == 1:
                return msg
    return {"error": "no reply"}


def focused_pid(drv_env):
    """The pid of sway's focused window, or None."""
    r = subprocess.run(["swaymsg", "-t", "get_tree"], env=drv_env, capture_output=True, text=True,
                       timeout=10, check=False)
    if r.returncode != 0:
        return None
    stack = [json.loads(r.stdout)]
    while stack:
        n = stack.pop()
        if n.get("focused"):
            return n.get("pid")
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def quiet_after(b, c0, t_start, quiet=0.3, timeout=15.0):
    """Wait until blik's CPU stops rising for `quiet` s: (CPU seconds since `c0`, ms to its last rise)."""
    last = b.cpu_s()
    t_last = t_start
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        time.sleep(0.02)
        c = b.cpu_s()
        now = time.monotonic()
        if c > last:
            last, t_last = c, now
        elif now - t_last >= quiet:
            break
    return last - c0, (t_last - t_start) * 1000


def run_mode(name, a, blik_env, drv_env, kb):
    extra, conf_text = CONF[name]
    work = Path(tempfile.mkdtemp(prefix=f"r7-{name}-"))
    b = None
    try:
        for d in ("c", "s", "d", "k"):
            (work / d).mkdir()
        env = dict(blik_env, XDG_CONFIG_HOME=str(work / "c"), XDG_STATE_HOME=str(work / "s"),
                   XDG_DATA_HOME=str(work / "d"), XDG_CACHE_HOME=str(work / "k"))
        conf = work / "config.toml"
        conf.write_text('[ui]\nchrome = "minimal"\n' + conf_text)
        sock = Path(env["XDG_RUNTIME_DIR"]) / f"r7-{os.getpid()}-{name}.sock"
        args = ["--verbose", f"--input-ipc-server={sock}", "--config", str(conf), *extra, a.pics]
        say(f"== mode {name}")
        stamps, paint, spawn_paint, spawn_full, renderer = {}, {}, [], [], None
        for i in range(a.opens):
            b = Blik(a.blik, env, args, work, shlex.split(a.wrap))
            hit = b.find(lambda l: l.startswith("blik: first-paint "), timeout=a.timeout)
            if hit is None:
                code = b.proc.poll()
                b.stop()
                last = redact(b.err[-1][1]) if b.err else "(no stderr)"
                say(f"  open {i + 1}: no first paint in {a.timeout:.0f} s, exit {code}: {last}")
                return
            _, t_paint, line = hit
            spawn_paint.append((t_paint - b.t0) * 1000)
            for k, v in nums(line).items():
                if k != "unix_ms":
                    paint.setdefault(k, []).append(v)
            for _, l in list(b.out):
                m = STAMP.match(l)
                if m:
                    stamps.setdefault(m.group(1), []).append(float(m.group(2)))
                if l.startswith("blik: renderer "):
                    renderer = l[len("blik: renderer "):]
            show = b.find(lambda l: l.startswith("blik: showing "), timeout=5)
            if show and show[2].split(" decode_ms=")[0].endswith(" fit"):
                full = b.find(lambda l: l.startswith("blik: full "), timeout=10)
                if full:
                    spawn_full.append((full[1] - b.t0) * 1000)
            elif show:
                spawn_full.append((show[1] - b.t0) * 1000)
            if i < a.opens - 1:
                ipc(sock, "quit")
                b.proc.wait(10)
        say(f"  renderer: {renderer}")
        for k in sorted(stamps, key=lambda k: statistics.median(stamps[k])):
            say(f"  open t_{k}: {summary(stamps[k])}")
        for k in ("mono_ms", "decode_ms", "scale_ms", "upload_ms"):
            say(f"  open first-paint {k}: {summary(paint.get(k, []))}")
        say(f"  open spawn to first paint (driver): {summary(spawn_paint)}")
        say(f"  open spawn to full-size frame (driver): {summary(spawn_full)}")

        count = ipc(sock, "get_property", "playlist-count").get("data") or 0
        nexts, dec, upl, kinds, failed = [], [], [], {"fit": 0, "full": 0}, 0
        for _ in range(max(0, count - 1)):
            time.sleep(a.gap)
            since_out, since_err = len(b.out), len(b.err)
            t = time.monotonic()
            ipc(sock, "playlist-next")
            hit = b.find(lambda l: l.startswith("blik: showing "), since=since_out, timeout=a.timeout)
            if hit is None:
                bad = b.find(lambda l: "cannot decode" in l, since=since_err, timeout=0, stderr=True)
                failed += 1 if bad else 0
                say(f"  riffle: no `showing` line in {a.timeout:.0f} s" + (" (a decode failed)" if bad else ""))
                continue
            _, t_show, line = hit
            nexts.append((t_show - t) * 1000)
            n = nums(line)
            dec.append(n.get("decode_ms", 0.0))
            upl.append(n.get("upload_ms", 0.0))
            kinds["fit" if line.split(" decode_ms=")[0].endswith(" fit") else "full"] += 1
        say(f"  riffle: {count} pictures, {kinds['fit']} scaled first, {kinds['full']} full first, "
            f"{failed} failed, {a.gap:.1f} s apart")
        say(f"  riffle next to showing (driver): {summary(nexts)}")
        say(f"  riffle decode_ms: {summary(dec)}")
        say(f"  riffle upload_ms: {summary(upl)}")

        time.sleep(2.0)
        c0 = b.cpu_s()
        time.sleep(a.idle_s)
        idle = (b.cpu_s() - c0) / a.idle_s * 100
        say(f"  idle CPU over {a.idle_s:.0f} s: {idle:.2f} % of one thread; RSS {b.rss_mb():.0f} MB")

        if kb is None:
            say("  zoom: skipped (no virtual keyboard)")
        else:
            steps = {"in": [], "out": []}
            for key, kind in [("equal", "in")] * a.steps + [("minus", "out")] * a.steps:
                if focused_pid(drv_env) != b.proc.pid:
                    say("  zoom: stopped, blik is not the focused window (no key sent)")
                    break
                time.sleep(0.3)
                c0, t = b.cpu_s(), time.monotonic()
                kb.tap(key)
                steps[kind].append(quiet_after(b, c0, t))
            for kind, rows in steps.items():
                say(f"  zoom {kind} CPU per step: {summary([c for c, _ in rows], 's')}")
                say(f"  zoom {kind} key to CPU quiet: {summary([ms for _, ms in rows])}")
        r = ipc(sock, "quit")
        try:
            b.proc.wait(10)
        except subprocess.TimeoutExpired:
            say(f"  quit: {r.get('error')}, stopped by its pid")
        warn = sum(1 for _, l in b.err if l.startswith("blik: cannot decode"))
        say(f"  stderr: {len(b.err)} lines, {warn} cannot-decode")
    finally:
        if b is not None:
            b.stop()
        shutil.rmtree(work, ignore_errors=True)


def box_env():
    """The session's own sway: WAYLAND_DISPLAY and XDG_RUNTIME_DIR given, SWAYSOCK found."""
    rt = Path(os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{os.getuid()}"))
    env = dict(os.environ, XDG_RUNTIME_DIR=str(rt))
    if "WAYLAND_DISPLAY" not in env:
        raise SystemExit("r7-drive: WAYLAND_DISPLAY is not set")
    if "SWAYSOCK" not in env:
        socks = sorted(rt.glob("sway-ipc.*.sock"))
        if len(socks) != 1:
            raise SystemExit(f"r7-drive: {len(socks)} sway sockets in XDG_RUNTIME_DIR, need one")
        env["SWAYSOCK"] = str(socks[0])
    return env, env


def power():
    """(on mains, the lowest battery %): H-4's first run drained the Toshiba's battery, and the box
    powered off hard minutes later (journal 0153). A desktop has no battery: (True, None)."""
    mains, low = False, None
    for d in Path("/sys/class/power_supply").glob("*"):
        kind = (d / "type").read_text().strip() if (d / "type").exists() else ""
        if kind == "Mains" and (d / "online").exists():
            mains = mains or (d / "online").read_text().strip() == "1"
        elif kind == "Battery" and (d / "capacity").exists():
            cap = int((d / "capacity").read_text().strip())
            low = cap if low is None else min(low, cap)
    return mains or low is None, low


def machine():
    cpu = next((l.split(":", 1)[1].strip() for l in Path("/proc/cpuinfo").read_text().splitlines()
                if l.startswith("model name")), "?")
    mem = next((int(l.split()[1]) // 1024 for l in Path("/proc/meminfo").read_text().splitlines()
                if l.startswith("MemTotal:")), 0)
    load = Path("/proc/loadavg").read_text().split()[:3]
    return f"{cpu}, {os.cpu_count()} threads, {mem} MB, load {' '.join(load)}"


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    p.add_argument("--pics", required=True)
    p.add_argument("--blik", default="/usr/bin/blik")
    p.add_argument("--modes", default=",".join(CONF))
    p.add_argument("--opens", type=int, default=3)
    p.add_argument("--gap", type=float, default=0.5)
    p.add_argument("--idle-s", type=float, default=10.0)
    p.add_argument("--steps", type=int, default=5)
    p.add_argument("--timeout", type=float, default=60.0)
    p.add_argument("--kit", action="store_true", help="run in bench_kit's private headless sway")
    p.add_argument("--wrap", default="", help="a command put before blik's (T-143: `sh capwrap.sh 1536`, a memory "
                   "cap); it must exec blik, so the pid read for RSS and CPU stays blik's")
    p.add_argument("--self-check", action="store_true", help="test the output guard and exit")
    p.add_argument("--on-battery", action="store_true", help="run on battery power (refused by default)")
    a = p.parse_args()
    if a.self_check:
        say("r7-drive: guard test /home/user/secret.jpg")
        say("r7-drive: guard test 12.5 ms, 3/4 done")
        return 0
    modes = a.modes.split(",")
    unknown = [m for m in modes if m not in CONF]
    if unknown:
        raise SystemExit(f"r7-drive: unknown mode {unknown}; known: {', '.join(CONF)}")
    a.pics = str(Path(a.pics).resolve())
    rig = None
    if a.kit:
        sys.path.insert(0, str(KIT))
        from bench_kit import rig as kit_rig  # noqa: PLC0415
        from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
        rig = kit_rig.Rig("blik-r7", HERE.parent / "bench" / "scratch" / "r7")
        rig.up(gui=True)
        blik_env, drv_env = rig.env_for("blik", fresh=True), rig.driver_env()
    else:
        sys.path.insert(0, str(HERE))
        from vkbd import VirtualKeyboard  # noqa: PLC0415 - bench_kit's file, copied beside this one
        blik_env, drv_env = box_env()
    kb = None
    try:
        mains, low = power()
        say(f"r7-drive: {machine()}; power: {'mains' if mains else 'battery'}"
            + (f", battery {low} %" if low is not None else ""))
        if not mains and not a.on_battery:
            say("r7-drive: refused on battery power: plug in the charger (or --on-battery, and say so)")
            return 2
        say(f"r7-drive: {subprocess.run([a.blik, '--version'], capture_output=True, text=True).stdout.strip()}")
        try:
            kb = VirtualKeyboard(drv_env)
        except Exception as e:  # noqa: BLE001 - zoom is skipped and said, the timers still run
            say(f"r7-drive: no virtual keyboard ({type(e).__name__}); zoom skipped")
        for m in modes:
            run_mode(m, a, blik_env, drv_env, kb)
    finally:
        if kb:
            kb.close()
        if rig:
            rig.down(quiet=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
