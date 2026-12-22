#!/usr/bin/env python
"""T-067 part 5 (D-131, D-139): how fast a viewer answers a media library organizer over its IPC socket, blik against
mpv, each driven the way a media library organizer drives it (../a media library organizer internal/mpv/mpv.go, read 2026-10-12).

  python -I bench/ipc_time.py [--rounds N] [--nexts K] [--selftest]

Both run in bench_kit's private headless sway (never the owner's screen), one at a time, a fresh
process per round, alternating which goes first. Per round and viewer:
  1. start it idle with a media library organizer's argv (blik: the socket and --image-display-duration=inf; mpv: the
     socket, --idle, --force-window, --keep-open, --load-unsafe-playlists, the same duration),
     plus --verbose for blik and --no-config for mpv (no owner config in a bench);
  2. once its window maps: observe time-pos / playlist-pos / focused / pause as a media library organizer does;
  3. `loadlist PLAYLIST replace` (a media library organizer writes the playlist to a file) -> the first picture shown;
  4. `playlist-next`, K times, 0.4 s apart -> each next picture shown;
  5. `quit`; a viewer still alive after 5 s is killed by its recorded pid.
"Shown" is measured two ways, both from the moment the command left this process (blik's own
clock starts at `loadlist` received, never at a launch line: a media library organizer D-108):
  - screen_ms: the first grim sample of a 96 px region at the output's centre that differs from
    the sample before the command (mean absolute difference > 8 gray levels). Its resolution is the
    probe's capture time (`capture_ms`, recorded per step), so it reads up to one capture late;
  - self_ms: the viewer's own word - blik's `blik: showing` line (printed in the frame its texture
    uploads), mpv's `playback-restart` event (its first frame decoded and the output reconfigured).
The pictures are the owner's 10 camera JPEGs of bench/images/g80-jpeg (16 MP, gitignored; the viewers
only read them, nothing is written beside them). The timed
mark is held for the whole run; bench_kit's disturbance monitor records the foreign busy cores
per viewer and round (`foreign_own_l3_mean` / `_peak`, D-026). CSV (cmdbench's long format) +
manifest as bench/results/<date>-t067-ipc[-HHMM].csv (flat: result folders are ignored).
--selftest: one round, two nexts, into bench/scratch, and checks every value came in.
"""
import argparse
import json
import os
import signal
import socket
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
import bench_kit  # noqa: E402
from bench_kit import marker  # noqa: E402
from bench_kit import rig as kit_rig  # noqa: E402
from bench_kit.probes import disturb, window  # noqa: E402
from bench_kit.probes.region import RegionProbe  # noqa: E402

bench_kit.require("0.4")

BLIK = os.environ.get("BLIK", "/usr/bin/blik")
MPV = os.environ.get("MPV", "/usr/bin/mpv")
PICS = sorted((ROOT / "bench" / "images" / "g80-jpeg").glob("*.JPG"))
SCRATCH = ROOT / "bench" / "scratch" / "ipc-time"
OUT = ROOT / "bench" / "results"
REGION = 96
CHANGE = 8.0  # mean absolute gray difference that counts as a new picture
WAIT = 10.0


class Conn:
    """An mpv-protocol socket client; every event is kept with its arrival time (monotonic s)."""

    def __init__(self, path):
        end = time.monotonic() + WAIT
        while True:
            self.s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            try:
                self.s.connect(str(path))
                break
            except (FileNotFoundError, ConnectionRefusedError):
                self.s.close()
                if time.monotonic() > end:
                    raise
                time.sleep(0.01)
        self.rid, self.replies, self.events = 0, {}, []
        self.lock = threading.Lock()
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
                t = time.monotonic()
                msg = json.loads(line)
                with self.lock:
                    if "event" in msg:
                        self.events.append((t, msg))
                    else:
                        self.replies[msg.get("request_id")] = (t, msg)

    def send(self, *args):
        """Send a command; returns (request id, monotonic time it left)."""
        self.rid += 1
        line = json.dumps({"command": list(args), "request_id": self.rid}).encode() + b"\n"
        t = time.monotonic()
        self.s.sendall(line)
        return self.rid, t

    def reply(self, rid, timeout=WAIT):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            with self.lock:
                if rid in self.replies:
                    return self.replies[rid]
            time.sleep(0.001)
        return None, None

    def event_after(self, t0, name, timeout=WAIT):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            with self.lock:
                hit = next((t for t, e in self.events if t >= t0 and e.get("event") == name), None)
            if hit:
                return hit
            time.sleep(0.001)
        return None

    def close(self):
        self.s.close()


class Viewer:
    """One viewer process; its stdout lines kept with their arrival time."""

    def __init__(self, kind, env, sock):
        self.kind, self.sock = kind, sock
        if kind == "blik":
            argv = [BLIK, f"--input-ipc-server={sock}", "--image-display-duration=inf", "--verbose"]
        else:
            argv = [MPV, "--no-config", f"--input-ipc-server={sock}", "--idle=yes", "--force-window=yes",
                    "--keep-open=yes", "--load-unsafe-playlists", "--image-display-duration=inf"]
        self.lines, self.lock = [], threading.Lock()
        self.proc = subprocess.Popen(argv, env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
                                     start_new_session=True)
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        for line in self.proc.stdout:
            with self.lock:
                self.lines.append((time.monotonic(), line.rstrip("\n")))

    def showing_after(self, t0, timeout=WAIT):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            with self.lock:
                hit = next((t for t, l in self.lines if t >= t0 and l.startswith("blik: showing ")), None)
            if hit:
                return hit
            time.sleep(0.001)
        return None

    def stop(self, conn):
        """`quit` over the socket; then by the recorded pid only (never by name)."""
        if conn:
            try:
                conn.send("quit")
            except OSError:
                pass
        try:
            self.proc.wait(5)
        except subprocess.TimeoutExpired:
            self.proc.send_signal(signal.SIGKILL)
            self.proc.wait(3)


def screen_after(probe, t0, base, timeout=WAIT):
    """(t_mid, capture s) of the first sample after t0 whose region differs from `base`."""
    end = time.monotonic() + timeout
    seen = 0
    while time.monotonic() < end:
        snap = probe.snapshot()
        for t, dur, _m, _s, gray in snap[seen:]:
            if t - dur / 2 >= t0 and abs(gray - base).mean() > CHANGE:
                return t, dur
        seen = len(snap)
        time.sleep(0.002)
    return None, None


def latest(probe, timeout=2.0):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        snap = probe.snapshot()
        if snap:
            return snap[-1][4]
        time.sleep(0.005)
    raise RuntimeError("the probe gave no sample")


def one(kind, rnd, rig, probe, mon, nexts, playlist, rows):
    env = rig.env_for(kind, fresh=True)
    drv = rig.driver_env()
    sock = Path(env["XDG_RUNTIME_DIR"]) / f"t067-{kind}-{rnd}.sock"
    probe.hold()
    v = Viewer(kind, env, sock)
    conn = None
    try:
        if not window.wait_window(v.proc.pid, WAIT, env=drv):
            raise RuntimeError(f"{kind}: no window")
        conn = Conn(sock)
        for i, name in enumerate(("time-pos", "playlist-pos", "focused", "pause"), 1):
            conn.send("observe_property", i, name)
        time.sleep(0.5)  # the window settles before the probe runs again (D-117)
        probe.resume()
        time.sleep(0.4)
        first, mark = len(rows), mon.mark()
        steps = [("load", ("loadlist", str(playlist), "replace"))] + [(f"next{k}", ("playlist-next",))
                                                                      for k in range(1, nexts + 1)]
        for step, cmd in steps:
            base = latest(probe)
            rid, t0 = conn.send(*cmd)
            t_reply, rep = conn.reply(rid)
            t_screen, cap = screen_after(probe, t0, base)
            if probe.failed(t0, t_screen or time.monotonic()):
                t_screen = cap = None  # nothing looked for up to 3 s (bench_kit T-129): no screen time
            t_self = v.showing_after(t0) if kind == "blik" else conn.event_after(t0, "playback-restart")
            ms = lambda t: round((t - t0) * 1000, 2) if t else None  # noqa: E731
            rows.append({"viewer": kind, "round": rnd, "step": step, "reply_ms": ms(t_reply),
                         "screen_ms": ms(t_screen), "self_ms": ms(t_self),
                         "capture_ms": round(cap * 1000, 2) if cap else None,
                         "ok": bool(rep and rep.get("error") == "success")})
            time.sleep(0.4)
        foreign = mon.window(mark, mon.mark())
        for r in rows[first:]:
            r.update({k: round(foreign[k], 2) for k in ("foreign_own_l3_mean", "foreign_own_l3_peak") if k in foreign})
    finally:
        probe.hold()
        v.stop(conn)
        if conn:
            conn.close()


def version(argv):
    try:
        line = subprocess.run(argv, capture_output=True, text=True, timeout=10).stdout.splitlines()[0]
        return line.split(" Copyright")[0].strip()  # mpv: "mpv v0.41.0 Copyright (c) ..." (not ASCII)
    except (OSError, IndexError, subprocess.TimeoutExpired):
        return "?"


def write(rows, out, head):
    out.parent.mkdir(parents=True, exist_ok=True)
    vers = {"blik": head["blik"], "mpv": head["mpv"]}
    with open(out, "w") as f:
        for k, val in head.items():
            f.write(f"# {k}: {val}\n")
        f.write("contender,version,condition,metric,unit,run,value,valid,note\n")
        for r in rows:
            for m, unit in (("reply_ms", "ms"), ("screen_ms", "ms"), ("self_ms", "ms"), ("capture_ms", "ms"),
                            ("foreign_own_l3_mean", "cores"), ("foreign_own_l3_peak", "cores")):
                val = r.get(m)
                f.write(f"{r['viewer']},{vers[r['viewer']]},{r['step']},{m},{unit},{r['round']},"
                        f"{'' if val is None else val},{'yes' if val is not None and r['ok'] else 'no'},\n")
    (out.with_suffix(".manifest.json")).write_text(json.dumps(head, indent=1) + "\n")


def summary(rows):
    for kind in ("blik", "mpv"):
        for step in ("load", "next"):
            sel = [r for r in rows if r["viewer"] == kind and r["step"].startswith(step)]
            if not sel:
                continue

            def med(m):
                vals = [r[m] for r in sel if r[m] is not None]
                return f"{statistics.median(vals):7.1f}" if vals else "    n/a"
            print(f"  {kind:4} {step:4} n={len(sel):3}  screen {med('screen_ms')}  self {med('self_ms')}  "
                  f"reply {med('reply_ms')}  capture {med('capture_ms')} ms  foreign {med('foreign_own_l3_mean')} cores")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--rounds", type=int, default=10)
    ap.add_argument("--nexts", type=int, default=5)
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        a.rounds, a.nexts = 1, 2
    if len(PICS) < a.nexts + 1:
        print(f"need {a.nexts + 1} pictures in bench/images/g80-jpeg (bench/fetch.py), found {len(PICS)}",
              file=sys.stderr)
        return 2
    SCRATCH.mkdir(parents=True, exist_ok=True)
    playlist = SCRATCH / "playlist.txt"
    playlist.write_text("".join(f"{p}\n" for p in PICS))
    head = {"date": time.strftime("%Y-%m-%d"), "measure": "T-067 part 5, IPC: loadlist / playlist-next -> shown",
            "blik": version([BLIK, "--version"]), "mpv": version([MPV, "--version"]),
            "pictures": f"bench/images/g80-jpeg x{len(PICS)}", "rounds": a.rounds, "nexts": a.nexts,
            "rig": "bench_kit headless sway (output copies DP-1's mode)", "region": f"{REGION} px at the centre",
            "change": f"mean abs gray diff > {CHANGE}"}
    rows = []
    rig = kit_rig.Rig("blik-ipc-time", SCRATCH / "rig")
    with marker.hold("timed", "blik", f"ipc_time {a.rounds} rounds x 2 viewers"):
        rig.up(gui=True)
        probe = mon = None
        try:
            drv = rig.driver_env()
            out = json.loads(subprocess.run(["swaymsg", "-t", "get_outputs"], env=drv, capture_output=True,
                                            text=True).stdout)[0]
            w, h = out["rect"]["width"], out["rect"]["height"]
            head["output"] = f"{w}x{h}"
            probe = RegionProbe((w // 2 - REGION // 2, h // 2 - REGION // 2, REGION, REGION), drv)
            probe.hold()
            probe.start()
            mon = disturb.Monitor(roots=rig.our_pids())
            head["monitor"] = mon.describe()
            mon.start()
            for rnd in range(1, a.rounds + 1):
                order = ("blik", "mpv") if rnd % 2 else ("mpv", "blik")
                for kind in order:
                    one(kind, rnd, rig, probe, mon, a.nexts, playlist, rows)
                print(f"ipc_time: round {rnd} of {a.rounds} done", flush=True)
        finally:
            if probe:
                probe.stop.set()
            if mon:
                mon.stop()
            rig.down(quiet=True)
    target = (SCRATCH / "selftest.csv") if a.selftest else OUT / f"{time.strftime('%Y-%m-%d')}-t067-ipc.csv"
    if not a.selftest and target.exists():
        target = target.with_name(f"{time.strftime('%Y-%m-%d')}-t067-ipc-{time.strftime('%H%M')}.csv")
    write(rows, target, head)
    print(f"ipc_time: {len(rows)} steps -> {target.relative_to(ROOT)}")
    summary(rows)
    if a.selftest:
        bad = [r for r in rows if not r["ok"] or r["screen_ms"] is None or r["self_ms"] is None]
        print(f"selftest: {'PASS' if not bad and len(rows) == 2 * (a.nexts + 1) else 'FAIL'}"
              + (f" ({len(bad)} steps without a value)" if bad else ""))
        return 1 if bad else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
