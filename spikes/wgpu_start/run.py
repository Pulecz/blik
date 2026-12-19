#!/usr/bin/env python
"""S14 wgpu_start runner (journal 0107, H-40), from the repo root:

    python -I spikes/wgpu_start/run.py [--rounds 60] [--gap 1.0] [--probe alternate|on|off] [--load grim|ipc]
                                       [--blik-only] [--tag NAME]

On bench_kit's headless rig (nothing on the owner's display), every round launches blik (the
reference: `--verbose`, stopped after its first-paint line) and then the spike in five variants. Every
process runs as a bench contender: pinned to the larger-L3 CCD (D-116), no network, its own HOME and
XDG dirs (one per variant, kept across rounds like the bench's), stopped by its own pid group only.
`--probe alternate` (the default) runs bench.py's screen probe - grim captures of a small region, back to
back - against the rig's sway during the odd rounds, so a cost the measurement itself causes shows up
as a difference between odd and even rounds. `--blik-only` launches blik alone each round and records
whether the rig's Xwayland runs while blik is up and before it (blik T-059: egui-winit's X11
clipboard started it on demand). `--load ipc` makes that load bench.py's window search
instead (`swaymsg -r -t get_tree` every 4 ms, as `window_of` polls until the window maps). Writes spikes/wgpu_start/results/<date>-<host>.csv (round,
probe, variant, step, ms) and prints, per probe state and variant, each step's fast / slow split and how
its slow rounds line up with blik's.
"""
import argparse
import csv
import os
import socket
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

bench_kit.require("0.4")

SPIKE = HERE / "target" / "release" / "blik-s14-wgpu-start"
BLIK = REPO / "target" / "release" / "blik"
VARIANTS = {
    "default": {},
    "vulkan-only": {"WGPU_BACKEND": "vulkan"},
    "shader-cache-off": {"MESA_SHADER_CACHE_DISABLE": "true"},
    "no-device-select": {"NODEVICE_SELECT": "1"},
    "radv-only": {"VK_ICD_FILENAMES": "/usr/share/vulkan/icd.d/radeon_icd.json"},
}
SPIKE_STEPS = ["event_loop", "window", "instance", "surface", "enumerate", "adapter", "device", "caps", "renderer",
               "configure", "present"]
BLIK_STEPS = ["run_native", "event_loop", "window", "wgpu_instance", "wgpu_device", "integration", "egui_winit", "app_new"]
CANARY_COMMS = ("foot", "claude")
GAP_MS = 20.0  # a step is two-moded when its sorted values jump by at least this much


def log(msg):
    print(f"s14 [{time.strftime('%H:%M:%S')}]: {msg}", flush=True)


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


def stamps(text, prefix):
    out = {}
    for line in text.splitlines():
        if line.startswith(f"{prefix}: t_"):
            key, _, val = line[len(prefix) + 4:].partition("=")
            try:
                out[key] = float(val.split()[0])
            except (ValueError, IndexError):
                pass
    return out


def xwayland_running(rig):
    """1.0 when the rig's Xwayland runs, else 0.0 (read-only). sway double-forks it, so its parent is the
    user's systemd, not sway: it is known by the rig's X display on its command line."""
    disp = ((rig.state() or {}).get("gui") or {}).get("x11")
    if not disp:
        return 0.0
    for p in Path("/proc").iterdir():
        if not p.name.isdigit():
            continue
        try:
            if (p / "comm").read_text().strip() == "Xwayland" and disp.encode() in (p / "cmdline").read_bytes().split(b"\0"):
                return 1.0
        except OSError:
            continue
    return 0.0


def launch(rig, who, argv, extra_env, out_path, done, timeout=10.0, before_stop=None):
    """One contender launch; returns (its stdout text, returncode or None when we stopped it, the result of
    `before_stop()` taken while it still runs)."""
    env = rig.env_for(who)
    env.update(extra_env)
    with open(out_path, "wb") as out:
        p = rig.spawn_contender(argv, env, no_net=True, stdout=out, stderr=subprocess.STDOUT)
    end = time.monotonic() + timeout
    text = ""
    while time.monotonic() < end:
        text = out_path.read_text(errors="replace")
        if done(text) or p.poll() is not None:
            break
        time.sleep(0.01)
    rc = p.poll()
    seen = before_stop() if before_stop else None
    rig.stop_contender(p)
    return out_path.read_text(errors="replace"), rc, seen


class LoadLoop(threading.Thread):
    """One of bench.py's compositor clients in a loop until stopped: `grim` = its Probe (one region, back
    to back, without the image math); `ipc` = its `window_of` search (get_tree, then 4 ms)."""

    def __init__(self, env, region, kind):
        super().__init__(daemon=True)
        x, y, w, h = region
        self.argv, self.pause = ((["grim", "-g", f"{x},{y} {w}x{h}", "-t", "ppm", "-"], 0.0) if kind == "grim"
                                 else (["swaymsg", "-r", "-t", "get_tree"], 0.004))
        self.env, self.stop, self.count, self.error = env, threading.Event(), 0, None

    def run(self):
        while not self.stop.is_set():
            r = subprocess.run(self.argv, env=self.env, capture_output=True)
            if r.returncode != 0:
                self.error = r.stderr.decode(errors="replace").strip()
                return
            self.count += 1
            if self.pause:
                time.sleep(self.pause)


def split(values):
    """(threshold, fast, slow) when the sorted values jump by >= GAP_MS somewhere, else None."""
    v = sorted(values)
    if len(v) < 4:
        return None
    gap, i = max((v[k + 1] - v[k], k) for k in range(len(v) - 1))
    if gap < GAP_MS:
        return None
    return (v[i] + v[i + 1]) / 2, v[: i + 1], v[i + 1:]


def deltas(st, steps):
    return {steps[k]: st[steps[k]] - st[steps[k - 1]] for k in range(1, len(steps)) if steps[k] in st and steps[k - 1] in st}


def blik_summary(rows):
    """blik's start steps (median ms) and how often the rig's Xwayland ran before / during its start."""
    runs = {}
    for r in rows:
        if r["variant"] == "blik":
            runs.setdefault(int(r["round"]), {})[r["step"]] = float(r["ms"])
    if not runs:
        return
    med = lambda xs: sorted(xs)[len(xs) // 2] if xs else float("nan")  # noqa: E731
    steps = [s for s in BLIK_STEPS if any(s in v for v in runs.values())]
    parts = [f"{steps[i]} +{med([v[steps[i]] - v[steps[i - 1]] for v in runs.values() if steps[i] in v and steps[i - 1] in v]):.0f}"
             for i in range(1, len(steps))]
    print(f"blik, {len(runs)} runs, median step ms: " + ", ".join(parts))
    xb = [v["xwayland_before"] for v in runs.values() if "xwayland_before" in v]
    xd = [v["xwayland_during"] for v in runs.values() if "xwayland_during" in v]
    if xd:
        print(f"rig Xwayland running before blik: {int(sum(xb))} of {len(xb)}; while blik was up: {int(sum(xd))} of {len(xd)}")


def report(rows):
    blik_summary(rows)
    for probe in sorted({r.get("probe", "off") for r in rows}):
        print(f"\n===== probe {probe} =====")
        report_one([r for r in rows if r.get("probe", "off") == probe])


def report_one(rows):
    by = {}
    for r in rows:
        by.setdefault(r["variant"], {}).setdefault(int(r["round"]), {})[r["step"]] = float(r["ms"])
    blik_slow = set()
    ref = by.get("blik", {})
    ref_d = {rnd: deltas(st, BLIK_STEPS) for rnd, st in ref.items()}
    dev = split([d["wgpu_device"] for d in ref_d.values() if "wgpu_device" in d])
    if dev:
        blik_slow = {rnd for rnd, d in ref_d.items() if d.get("wgpu_device", 0) > dev[0]}
        print(f"blik reference: set_window two-moded, threshold {dev[0]:.1f} ms; slow {len(dev[2])} of "
              f"{len(dev[1]) + len(dev[2])}, fast {min(dev[1]):.1f}-{max(dev[1]):.1f}, slow {min(dev[2]):.1f}-{max(dev[2]):.1f}")
        print(f"  slow rounds: {sorted(blik_slow)}")
    else:
        vals = sorted(d["wgpu_device"] for d in ref_d.values() if "wgpu_device" in d)
        print(f"blik reference: set_window NOT two-moded in this window ({vals[0]:.1f}-{vals[-1]:.1f} ms): inconclusive" if vals else
              "blik reference: no stamps")
    for variant in VARIANTS:
        runs = by.get(variant, {})
        d = {rnd: deltas(st, SPIKE_STEPS) for rnd, st in runs.items()}
        print(f"\n{variant}: {len(runs)} runs")
        for step in SPIKE_STEPS[1:]:
            vals = [x[step] for x in d.values() if step in x]
            if not vals:
                continue
            s = split(vals)
            line = f"  {step:10} median {sorted(vals)[len(vals) // 2]:7.1f} ms  range {min(vals):6.1f}-{max(vals):6.1f}"
            if s:
                slow = {rnd for rnd, x in d.items() if x.get(step, 0) > s[0]}
                both = len(slow & blik_slow)
                line += (f"  TWO MODES: slow {len(s[2])} (+{sum(s[2]) / len(s[2]) - sum(s[1]) / len(s[1]):.1f} ms), "
                         f"same rounds as blik's slow: {both} of {len(slow)}")
            print(line)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--rounds", type=int, default=60)
    ap.add_argument("--gap", type=float, default=1.0, help="seconds between launches")
    ap.add_argument("--probe", choices=["alternate", "on", "off"], default="alternate",
                    help="bench.py's grim probe during the odd rounds (alternate), every round, or none")
    ap.add_argument("--load", choices=["grim", "ipc"], default="grim", help="what the probe rounds run")
    ap.add_argument("--blik-only", action="store_true", help="blik alone each round, with the rig's Xwayland recorded (T-059)")
    ap.add_argument("--tag", default="", help="appended to the CSV name")
    ap.add_argument("--report", metavar="CSV", help="only print the summary of an earlier run")
    a = ap.parse_args()
    if a.report:
        with open(a.report) as fh:
            report(list(csv.DictReader(fh)))
        return 0
    for b in (SPIKE, BLIK):
        if not b.exists():
            raise SystemExit(f"s14: {b} missing (cargo build --release --offline in spikes/wgpu_start; just bench-build)")
    end = time.monotonic() + 300
    while os.getloadavg()[0] >= 1.5 and time.monotonic() < end:
        log(f"waiting: load1 {os.getloadavg()[0]:.2f} (< 1.5)")
        time.sleep(15)
    scratch = REPO / "bench" / "scratch" / "s14"
    scratch.mkdir(parents=True, exist_ok=True)
    png = scratch / "s14.png"
    if not png.exists():
        from PIL import Image  # noqa: PLC0415
        Image.new("RGB", (640, 480), (90, 120, 150)).save(png)
    out_dir = HERE / "results"
    out_dir.mkdir(exist_ok=True)
    csv_path = (out_dir / f"{date.today()}-{socket.gethostname()}{'' if a.load == 'grim' else '-' + a.load}"
                          f"{'-' + a.tag if a.tag else ''}.csv")
    if csv_path.exists():
        raise SystemExit(f"s14: {csv_path} exists; pick another --tag")
    owner = canaries()
    rig = kit_rig.Rig("blik-s14", scratch / "rig")
    rows = []
    try:
        st = rig.up(gui=True)
        log(f"headless rig up: sway {st['gui']['mode']} on {st['gui']['render_node']}, bench_kit {bench_kit.describe()}")
        mw, mh = (int(v) for v in st["gui"]["mode"].split("@")[0].split("x"))
        region = (mw // 2 - 32, mh // 2 - 32, 64, 64)
        for rnd in range(1, a.rounds + 1):
            probe = a.probe == "on" or (a.probe == "alternate" and rnd % 2 == 1)
            grim = None
            if probe:
                grim = LoadLoop(rig.driver_env(), region, a.load)
                grim.start()
                time.sleep(0.5)
            before = xwayland_running(rig)
            text, rc, during = launch(rig, "blik", [str(BLIK), "--verbose", str(png)], {}, scratch / "blik.out",
                                      lambda t: "first-paint" in t, before_stop=lambda: xwayland_running(rig))
            tag = "on" if probe else "off"
            for k, v in stamps(text, "blik").items():
                rows.append({"round": rnd, "probe": tag, "variant": "blik", "step": k, "ms": v})
            rows.append({"round": rnd, "probe": tag, "variant": "blik", "step": "xwayland_before", "ms": before})
            rows.append({"round": rnd, "probe": tag, "variant": "blik", "step": "xwayland_during", "ms": during})
            time.sleep(a.gap)
            for variant, extra in ({} if a.blik_only else VARIANTS).items():
                text, rc, _ = launch(rig, f"spike-{variant}", [str(SPIKE)], extra, scratch / "spike.out",
                                     lambda t: "spike: adapter" in t)
                st_ = stamps(text, "spike")
                if rnd == 1:
                    log(f"{variant}: " + next((l for l in text.splitlines() if l.startswith("spike: adapter")), "no adapter line: " + text[-300:]))
                if len(st_) < len(SPIKE_STEPS):
                    log(f"round {rnd} {variant}: {len(st_)} of {len(SPIKE_STEPS)} stamps, rc {rc}: {text[-300:]!r}")
                for k, v in st_.items():
                    rows.append({"round": rnd, "probe": tag, "variant": variant, "step": k, "ms": v})
                time.sleep(a.gap)
            if grim:
                grim.stop.set()
                grim.join(5)
                if grim.error:
                    raise SystemExit(f"s14: {a.load} load failed: {grim.error}")
                if rnd == 1:
                    log(f"probe: {grim.count} {a.load} calls in round 1")
            if rnd % 10 == 0:
                log(f"round {rnd} of {a.rounds}")
    finally:
        left = rig.down(quiet=True)
        with open(csv_path, "w", newline="") as fh:
            w = csv.DictWriter(fh, fieldnames=["round", "probe", "variant", "step", "ms"])
            w.writeheader()
            w.writerows(rows)
        dead = sorted(f"{c} {p}" for p, c in owner.items() if not Path(f"/proc/{p}").exists())
        log(f"rig down ({left} left); {len(rows)} stamps -> {csv_path}; owner canaries: {len(owner)} recorded, "
            + (f"{len(dead)} GONE: {dead}" if dead else "all alive"))
    report(rows)
    return 0


if __name__ == "__main__":
    sys.exit(main())
