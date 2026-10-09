#!/usr/bin/env python
"""S15 xwayland_race runner (T-058, journal 0112), from the repo root:

    python -I spikes/xwayland_race/run.py [--gaps 2,6,8,9,9.5,10,10.5,11,12,15] [--reps 5]
                                          [--keeper off|on|alternate] [--load] [--client feh[,nsxiv,pqiv]] [--tag NAME]
    python -I spikes/xwayland_race/run.py --report spikes/xwayland_race/results/<csv>

On bench_kit's headless rig (nothing on the owner's display), an X11 viewer is launched again and
again, each time GAP seconds after the previous one's window was gone, the way bench.py launches it:
a contender pinned to the larger-L3 CCD (D-116), no network, its own HOME and XDG dirs, stopped by its
own pid group. The rig sway's Xwayland is lazy: started at the first X client, and gone some seconds
after the last one left. Per launch the runner records the Xwayland pid before the launch and when the
window maps (a new pid = a lazy start), the map time, or "no window" after 20 s. `--keeper on` holds one
X connection (`xprop -root -spy`: no window), so Xwayland never exits; `alternate` holds it in the odd
repetitions only, so both conditions share the machine's load as it drifts. `--load` runs
the night's screen probe for the whole run: `grim` captures of a 64x64 region back to back against the
rig's sway (before D-117 the probe also ran during every launch). Several clients take turns. The rounds
go gap by gap inside each repetition, so drift is shared. Writes
spikes/xwayland_race/results/<date>-<host>-<clients>[-keeper-MODE][-load][-tag].csv and prints a per-gap table.
"""
import argparse
import csv
import json
import os
import signal
import socket
import statistics
import subprocess
import sys
import threading
import time
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
KIT = Path(os.environ.get("BENCH_KIT", REPO.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
import bench_kit  # noqa: E402
from bench_kit import rig as kit_rig  # noqa: E402

bench_kit.require("0.2")

CANARY_COMMS = ("foot", "claude")
MAP_TIMEOUT = 20.0  # bench.py's warm-run limit
CLIENTS = {
    # bench/viewers.toml's argv, given one image
    "feh": lambda img: ["feh", "--scale-down", "-x", "-N", "-B", "black", str(img)],
    "nsxiv": lambda img: ["nsxiv", str(img)],
    "pqiv": lambda img: ["pqiv", "--hide-info-box", str(img)],
}
FIELDS = ["rep", "gap_s", "keeper", "load", "client", "xw_before", "xw_at_map", "lazy_start", "map_ms", "outcome", "terminate"]


def log(msg):
    print(f"s15 [{time.strftime('%H:%M:%S')}]: {msg}", flush=True)


def canaries():
    """{pid: comm} of the owner's terminals and Claude sessions (bench.py's owner_canaries)."""
    out = {}
    for p in Path("/proc").iterdir():
        if p.name.isdigit():
            try:
                if p.stat().st_uid == os.getuid():
                    comm = (p / "comm").read_text().strip()
                    if comm in CANARY_COMMS:
                        out[int(p.name)] = comm
            except OSError:
                pass
    return out


def xwayland(disp):
    """(pid, its argv) of the Xwayland serving `disp`, or (None, None) (read-only). sway double-forks it,
    so it is known by the display on its command line."""
    for p in Path("/proc").iterdir():
        if not p.name.isdigit():
            continue
        try:
            if (p / "comm").read_text().strip() == "Xwayland":
                argv = (p / "cmdline").read_bytes().split(b"\0")
                if disp.encode() in argv:
                    return int(p.name), [a.decode(errors="replace") for a in argv if a]
        except OSError:
            continue
    return None, None


def has_window(env, pid):
    """True when the rig sway's tree has a window node owned by `pid` (bench.py's find_node)."""
    r = subprocess.run(["swaymsg", "-r", "-t", "get_tree"], env=env, capture_output=True, text=True, timeout=5)
    stack = [json.loads(r.stdout)]
    while stack:
        n = stack.pop()
        if n.get("pid") == pid and n.get("type") in ("con", "floating_con"):
            if n.get("app_id") is not None or n.get("window_properties") is not None or n.get("shell"):
                return True
        for k in ("nodes", "floating_nodes"):
            stack.extend(n.get(k, []))
    return False


def windows(env):
    """Every window node in the rig sway's tree: (pid, app_id or X class, shell). No titles."""
    r = subprocess.run(["swaymsg", "-r", "-t", "get_tree"], env=env, capture_output=True, text=True, timeout=5)
    stack, out = [json.loads(r.stdout)], []
    while stack:
        n = stack.pop()
        if n.get("type") in ("con", "floating_con") and (n.get("app_id") is not None or n.get("window_properties") or n.get("shell")):
            out.append((n.get("pid"), n.get("app_id") or (n.get("window_properties") or {}).get("class"), n.get("shell")))
        for k in ("nodes", "floating_nodes"):
            stack.extend(n.get(k, []))
    return out


def proc_state(pid):
    """A stuck client's state, wait channel and open sockets count, read from /proc (read-only)."""
    try:
        state = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0]
        wchan = Path(f"/proc/{pid}/wchan").read_text().strip() or "-"
        socks = sum(1 for f in Path(f"/proc/{pid}/fd").iterdir() if os.readlink(f).startswith("socket:"))
        return f"state {state} wchan {wchan} sockets {socks}"
    except OSError as e:
        return f"unreadable ({e.__class__.__name__})"


def x_side(env, disp, client):
    """The X server's view (read-only): its top-level windows of `client`'s class and their map state,
    and how many top-level windows exist in all. Tells "never connected / never created a window" from
    "a window the WM never managed"."""
    r = subprocess.run(["xwininfo", "-display", disp, "-root", "-children"], env=env, capture_output=True, text=True, timeout=5)
    lines = [l for l in r.stdout.splitlines() if l.strip().startswith("0x")]
    mine = [l.split()[0] for l in lines if client.lower() in l.lower()]
    states = []
    for wid in mine:
        w = subprocess.run(["xwininfo", "-display", disp, "-id", wid], env=env, capture_output=True, text=True, timeout=5)
        states.append(next((l.split(":", 1)[1].strip() for l in w.stdout.splitlines() if "Map State" in l), "?"))
    return f"X top-level windows {len(lines)}, of {client}: {states or 'none'}"


def wait_until(pred, timeout, period):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if pred():
            return True
        time.sleep(period)
    return False


class GrimLoop(threading.Thread):
    """bench.py's probe of the night of 2026-10-09: one region, grim back to back, until stopped."""

    def __init__(self, env, region):
        super().__init__(daemon=True)
        x, y, w, h = region
        self.argv = ["grim", "-g", f"{x},{y} {w}x{h}", "-t", "ppm", "-"]
        self.env, self.stop, self.count, self.error = env, threading.Event(), 0, None

    def run(self):
        while not self.stop.is_set():
            r = subprocess.run(self.argv, env=self.env, capture_output=True)
            if r.returncode != 0:
                self.error = r.stderr.decode(errors="replace").strip()
                return
            self.count += 1


def one_launch(rig, denv, disp, argv, client):
    """Launch, wait for the window (or MAP_TIMEOUT), stop, wait until the window is gone. Returns
    (xw_before, xw_at_map, map_ms or None, outcome, Xwayland argv)."""
    xw_before, _ = xwayland(disp)
    env = rig.env_for("client")
    t0 = time.monotonic()
    p = rig.spawn_contender(argv, env, no_net=True)
    mapped = wait_until(lambda: p.poll() is not None or has_window(denv, p.pid), MAP_TIMEOUT, 0.004)
    t_map = time.monotonic()
    xw_at_map, xw_argv = xwayland(disp)
    if p.poll() is not None:
        outcome, map_ms = f"exited rc {p.returncode}", None
    elif mapped:
        outcome, map_ms = "window", (t_map - t0) * 1000
    else:
        outcome, map_ms = "no window", None
        # What sway shows instead, and where the client waits (T-058: a window under another pid, or none).
        log(f"no window for pid {p.pid}: rig windows {windows(denv) or 'none'}; client {proc_state(p.pid)}; {x_side(denv, disp, client)}; "
            f"Xwayland {xw_before} -> {xw_at_map}")
    rig.stop_contender(p)
    if not wait_until(lambda: not has_window(denv, p.pid), 2.0, 0.02):
        log(f"window of pid {p.pid} still mapped 2 s after the stop")
    return xw_before, xw_at_map, map_ms, outcome, xw_argv


def keeper_down(k):
    try:
        os.killpg(k.pid, signal.SIGTERM)  # its own session: the group is ours
        k.wait(5)
    except (ProcessLookupError, subprocess.TimeoutExpired):
        pass


def report(rows):
    by = {}
    for r in rows:
        by.setdefault((f"{r['keeper']}/{r.get('load', 'off')}", r["client"], float(r["gap_s"])), []).append(r)
    print("keeper/load  client  gap_s  launches  window  no_window  exited  lazy_starts  map_ms_median  map_ms_max")
    for (keeper, client, gap), rs in sorted(by.items()):
        maps = [float(r["map_ms"]) for r in rs if r["map_ms"] not in ("", None)]
        print(f"{keeper:11}  {client:6}  {gap:5.1f}  {len(rs):8}  {sum(r['outcome'] == 'window' for r in rs):6}  "
              f"{sum(r['outcome'] == 'no window' for r in rs):9}  {sum(str(r['outcome']).startswith('exited') for r in rs):6}  "
              f"{sum(str(r['lazy_start']) in ('1', 'True') for r in rs):11}  "
              f"{(statistics.median(maps) if maps else float('nan')):13.0f}  {(max(maps) if maps else float('nan')):10.0f}")
    terms = {r["terminate"] for r in rows if r.get("terminate")}
    print(f"Xwayland -terminate argument(s) seen: {sorted(terms) or 'none'}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--gaps", default="2,6,8,9,9.5,10,10.5,11,12,15", help="seconds from one window gone to the next launch")
    ap.add_argument("--reps", type=int, default=5)
    ap.add_argument("--keeper", choices=["off", "on", "alternate"], default="off",
                    help="hold one X connection (xprop -root -spy): never, for the whole run, or in odd repetitions")
    ap.add_argument("--load", action="store_true", help="the night's grim probe, back to back, for the whole run")
    ap.add_argument("--client", default="feh", help="comma list of " + ", ".join(sorted(CLIENTS)) + "; they take turns")
    ap.add_argument("--max-wait-s", type=float, default=300, help="wait at most this long for load1 < 1.5 before the run")
    ap.add_argument("--tag", default="", help="appended to the CSV name")
    ap.add_argument("--report", metavar="CSV", help="only print the summary of an earlier run")
    a = ap.parse_args()
    if a.report:
        with open(a.report) as fh:
            report(list(csv.DictReader(fh)))
        return 0
    gaps = [float(g) for g in a.gaps.split(",")]
    clients = a.client.split(",")
    if not set(clients) <= set(CLIENTS):
        raise SystemExit(f"s15: --client takes {sorted(CLIENTS)}")
    end = time.monotonic() + a.max_wait_s
    while os.getloadavg()[0] >= 1.5 and time.monotonic() < end:
        log(f"waiting: load1 {os.getloadavg()[0]:.2f} (< 1.5)")
        time.sleep(15)
    scratch = REPO / "bench" / "scratch" / "s15"
    scratch.mkdir(parents=True, exist_ok=True)
    img = scratch / "s15.png"
    if not img.exists():
        from PIL import Image  # noqa: PLC0415
        Image.new("RGB", (640, 480), (90, 120, 150)).save(img)
    out_dir = HERE / "results"
    out_dir.mkdir(exist_ok=True)
    csv_path = out_dir / (f"{date.today()}-{socket.gethostname()}-{'-'.join(clients)}{'' if a.keeper == 'off' else '-keeper-' + a.keeper}{'-load' if a.load else ''}"
                          f"{'-' + a.tag if a.tag else ''}.csv")
    if csv_path.exists():
        raise SystemExit(f"s15: {csv_path} exists; pick another --tag")
    owner = canaries()
    rig = kit_rig.Rig("blik-s15", scratch / "rig")
    rows = []
    keeper = None
    load = None
    try:
        st = rig.up(gui=True)
        disp = st["gui"]["x11"]
        if not disp:
            raise SystemExit("s15: the rig has no X display")
        denv = rig.driver_env()
        log(f"headless rig up: sway {st['gui']['mode']}, X {disp}, bench_kit {bench_kit.describe()}; "
            f"{clients}, gaps {gaps} x {a.reps}, keeper {a.keeper}, load {'grim' if a.load else 'off'}")

        def keeper_up():
            # denv carries no rig token: the kit's stop_contender sweeps token holders (the first keeper
            # run lost its keeper after launch 1 that way)
            k = subprocess.Popen(["xprop", "-root", "-spy"], env=denv, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            if not wait_until(lambda: xwayland(disp)[0] is not None, 10, 0.05) or k.poll() is not None:
                raise SystemExit("s15: the keeper did not bring Xwayland up")
            return k

        if a.load:
            mw, mh = (int(v) for v in st["gui"]["mode"].split("@")[0].split("x"))
            load = GrimLoop(denv, (mw // 2 - 32, mh // 2 - 32, 64, 64))
            load.start()
        n = 0
        for rep in range(1, a.reps + 1):
            want = a.keeper == "on" or (a.keeper == "alternate" and rep % 2 == 1)
            if want and keeper is None:
                keeper = keeper_up()
            elif not want and keeper is not None:
                keeper_down(keeper)
                keeper = None
            for gap in gaps:
                time.sleep(gap)
                if keeper is not None and keeper.poll() is not None:
                    raise SystemExit(f"s15: the keeper exited (rc {keeper.returncode}) before launch {n + 1}")
                client = clients[n % len(clients)]
                xb, xm, ms, outcome, xargv = one_launch(rig, denv, disp, CLIENTS[client](img), client)
                term = ""
                if xargv and "-terminate" in xargv:
                    i = xargv.index("-terminate")
                    term = "-terminate " + (xargv[i + 1] if i + 1 < len(xargv) and not xargv[i + 1].startswith("-") else "")
                rows.append({"rep": rep, "gap_s": gap, "keeper": "on" if keeper is not None else "off",
                             "load": "grim" if a.load else "off", "client": client,
                             "xw_before": xb or "", "xw_at_map": xm or "", "lazy_start": int(xb is None),
                             "map_ms": f"{ms:.1f}" if ms is not None else "", "outcome": outcome, "terminate": term.strip()})
                n += 1
                if outcome != "window" or ms > 1000:
                    log(f"rep {rep} gap {gap} {client}: {outcome} map {ms if ms is None else round(ms)} ms, Xwayland {xb} -> {xm}")
            log(f"rep {rep} of {a.reps} done ({n} launches)")
            if load is not None and load.error:
                raise SystemExit(f"s15: grim load failed: {load.error}")
    finally:
        if load is not None:
            load.stop.set()
            load.join(5)
            log(f"grim load: {load.count} captures")
        if keeper is not None:
            keeper_down(keeper)
        left = rig.down(quiet=True)
        with open(csv_path, "w", newline="") as fh:
            w = csv.DictWriter(fh, fieldnames=FIELDS)
            w.writeheader()
            w.writerows(rows)
        dead = sorted(f"{c} {p}" for p, c in owner.items() if not Path(f"/proc/{p}").exists())
        log(f"rig down ({left} left); {len(rows)} launches -> {csv_path}; owner canaries: {len(owner)} recorded, "
            + (f"{len(dead)} GONE: {dead}" if dead else "all alive"))
    report(rows)
    return 0


if __name__ == "__main__":
    sys.exit(main())
