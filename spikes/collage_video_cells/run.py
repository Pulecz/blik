#!/usr/bin/env python
"""Spike S28 driver (RUN.md, T-171): the spike's six cells over one list of twelve entries in its two
modes, `tiles` (D-226: each core its own two-entry playlist, mpv moves on) and `cells` (the host loads
entry i + 6 at a cell's end), on bench_kit's private headless sway with its private PipeWire (never the
owner's screen or sound). Every core is read over its own mpv JSON socket every 0.25 s: dropped and
delayed frames, summed across the switch (mpv resets its counters at each new file, S27's finding),
hardware decode, audio output; the process's CPU from /proc, RSS from /proc, VRAM from fdinfo (bench_kit's
gpumem probe); the switch gap per cell from the spike's own event lines (end-file -> the next
playback-restart).

usage (from blik's root, after `cargo build --release --offline` in spikes/collage_video_cells):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py --dry
    python -I ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py [--runs 3] [--secs 30]
        [--warmup] [--tag s28]
Prints one `RUN {json}` line per run (`WARMUP {json}` for bar 2's unrecorded warm-ups, judged never),
writes results/<date>-<tag>.csv (refuses an existing one) and the bar's lines. Each run line's
`drops_at` places every rise of a cell's drop count: ms from the measure's start and from that cell's
own switch (its first eof end-file; negative before it).
"""

import argparse
import csv
import datetime
import json
import os
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "collage_video_cells" / "target" / "release" / "blik-collage-cells-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s28"
RESULTS = ROOT / "spikes" / "collage_video_cells" / "results"
VIDEOS = ROOT / "bench" / "images" / "public-videos-1"
# S27's six CC0 1080p clips with sound (59.94 fps, 20 s each); the list's second six are the first six
# moved on by three, so every cell changes scene and codec at its switch
CLIPS = ["vhd-granvia-snow-h264.mp4", "vhd-granvia-snow-hevc10.mkv", "vhd-granvia-snow-av1.mkv",
         "vhd-supertree-night-h264.mp4", "vhd-supertree-night-hevc10.mkv", "vhd-supertree-night-av1.mkv"]
COUNTERS = ("frame-drop-count", "decoder-frame-drop-count", "vo-delayed-frame-count")
TICK = os.sysconf("SC_CLK_TCK")
PREFLIGHT = ROOT / "scripts" / "rig-preflight.py"
EVENT = re.compile(r"spike: tile (\d+) (end-file|playback-restart)(?: (\d+))? ([0-9.]+)$")
sys.path.insert(0, str(ROOT / "bench"))
from mpv_ipc import Ipc, Proc, cpu_ticks, wait_for  # noqa: E402


def wait_quiet(limit=300):
    """blik's rig preflight (foreign busy cores, not load1, which a busy desktop keeps high) passes,
    waiting up to `limit` s; never forced past (the owner's rule)."""
    end = time.monotonic() + limit
    while subprocess.run([sys.executable, "-I", str(PREFLIGHT)], stdin=subprocess.DEVNULL,
                         capture_output=True).returncode != 0:
        if time.monotonic() > end:
            return False
        time.sleep(10)
    return True


def rss_kib(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            return int(line.split()[1])
    return 0


def switch_ends(lines):
    """Per cell: the spike's ms of its first eof end-file (the switch)."""
    ends = {}
    for line in lines:
        m = EVENT.match(line)
        if m and m[2] == "end-file" and m[3] == "0" and int(m[1]) not in ends:
            ends[int(m[1])] = float(m[4])
    return ends


def gaps(lines):
    """Per cell: ms from its first eof end-file to the next playback-restart (None if no switch came)."""
    ends, out = {}, {}
    for line in lines:
        m = EVENT.match(line)
        if not m:
            continue
        cell, what, reason, ms = int(m[1]), m[2], m[3], float(m[4])
        if what == "end-file" and reason == "0" and cell not in ends:
            ends[cell] = ms
        elif what == "playback-restart" and cell in ends and cell not in out:
            out[cell] = round(ms - ends[cell], 1)
    return out


def one(rig, mode, run, entries, secs, sound):
    n = len(entries) // 2
    res = {"mode": mode, "run": run, "cells": []}
    socks = [SCRATCH / mode / f"tile-{i}.sock" for i in range(n)]
    (SCRATCH / mode).mkdir(parents=True, exist_ok=True)
    for s in socks:
        s.unlink(missing_ok=True)
    env = rig.env_for(f"s28-{mode}", fresh=True)
    t0 = time.monotonic()
    p = Proc([str(SPIKE), "--mode", mode, "--sound", sound, "--ipc-dir", str(SCRATCH / mode),
              *map(str, entries)], env, cwd=SCRATCH)
    ipcs = []
    try:
        ipcs = [Ipc(s, timeout=20) for s in socks]
        started = [wait_for(lambda ipc=ipc: (ipc.get("time-pos") or 0) > 0.5, 30) for ipc in ipcs]
        if not all(started):
            res["error"] = f"cells not playing in 30 s: {[i for i, t in enumerate(started) if not t]}"
            return res
        res["all_started_ms"] = round((time.monotonic() - t0) * 1000, 1)
        time.sleep(1.0)
        pid = p.proc.pid
        c0, w0 = cpu_ticks(pid), time.monotonic()
        sums = [dict.fromkeys(COUNTERS, 0) for _ in ipcs]
        last = [{k: ipc.get(k) or 0 for k in COUNTERS} for ipc in ipcs]
        vram = gtt = rss = 0
        sampled = False
        rises = []  # (cell, frames, ms since the spike's start; Proc.t0 is taken just before its spawn)
        while time.monotonic() - w0 < secs:
            time.sleep(0.25)
            for i, ipc in enumerate(ipcs):
                now = {k: ipc.get(k) or 0 for k in COUNTERS}
                for k in COUNTERS:
                    # a value below the last one is a new file's counter, started again at 0
                    step = now[k] - last[i][k] if now[k] >= last[i][k] else now[k]
                    sums[i][k] += step
                    if k == "frame-drop-count" and step > 0:
                        rises.append((i, step, (time.monotonic() - p.t0) * 1000))
                last[i] = now
            if not sampled and time.monotonic() - w0 >= secs / 2:
                v, g = kit_gpumem.process_kib(pid)
                vram, gtt, rss = v or 0, g or 0, rss_kib(pid)
                sampled = True
        c1, w1 = cpu_ticks(pid), time.monotonic()
        res["cpu_pct"] = round((c1 - c0) / TICK / (w1 - w0) * 100, 1)
        res["vram_kib"], res["gtt_kib"], res["rss_kib"] = vram, gtt, rss
        res["secs"] = round(w1 - w0, 2)
        for i, ipc in enumerate(ipcs):
            res["cells"].append({
                "cell": i, "path": Path(str(ipc.get("path") or "")).name, **sums[i],
                "hwdec": ipc.get("hwdec-current"), "ao": ipc.get("current-ao"), "mute": ipc.get("mute"),
            })
    except Exception as e:  # noqa: BLE001 - recorded in the run line
        res["error"] = f"{type(e).__name__}: {e}"
    finally:
        if ipcs:
            ipcs[0].cmd("quit", timeout=2)  # the spike closes its window on cell 0's quit
        for ipc in ipcs:
            ipc.close()
        try:
            p.proc.wait(10)
        except subprocess.TimeoutExpired:
            res.setdefault("error", "did not quit")
        p.stop()  # by the recorded pid only
        g = gaps(p.out)
        res["gap_ms"] = [g.get(i) for i in range(n)]
        if "secs" in res:
            ends, start = switch_ends(p.out), (w0 - p.t0) * 1000
            res["drops_at"] = [{"cell": i, "frames": k, "t_ms": round(t - start),
                                "from_switch_ms": round(t - ends[i]) if i in ends else None}
                               for i, k, t in rises]
        if "error" in res:
            res["log"] = p.out[-4:]
        time.sleep(1.0)
    return res


def bar(runs, n):
    """T-171's done when (agreed 2026-11-07): the cells within 1.2x the tiles' CPU and memory, with 0 drops.
    The switch gap is reported beside, not judged."""
    ok = [r for r in runs if "error" not in r]
    cells = [r for r in ok if r["mode"] == "cells"]
    tiles = [r for r in ok if r["mode"] == "tiles"]
    if not cells or not tiles:
        return [("runs without an error in both modes", False, f"cells {len(cells)}, tiles {len(tiles)}")]
    lines = []
    drops = [c["frame-drop-count"] for r in cells for c in r["cells"]]
    lines.append(("0 dropped frames in every cell", len(drops) == n * len(cells) and max(drops) == 0,
                  f"max {max(drops)}; delayed {[c['vo-delayed-frame-count'] for r in cells for c in r['cells']]}"))
    med = lambda rs, k: statistics.median(r[k] for r in rs)  # noqa: E731
    for k, name, unit in (("cpu_pct", "CPU", "%"), ("rss_kib", "RSS", "MB"), ("vram_kib", "VRAM", "MB")):
        a, b = med(cells, k), med(tiles, k)
        div = 1 if unit == "%" else 1024
        lines.append((f"{name} at most 1.2x the tiles'", b > 0 and a <= 1.2 * b,
                      f"cells {a / div:.1f} {unit} against tiles {b / div:.1f} {unit} ({a / max(b, 0.1):.2f}x)"))
    tdrops = [c["frame-drop-count"] for r in tiles for c in r["cells"]]
    lines.append(("(reference) the tiles' own dropped frames", True, f"max {max(tdrops, default=0)}"))
    for mode, rs in (("cells", cells), ("tiles", tiles)):
        g = [x for r in rs for x in r["gap_ms"] if x is not None]
        lines.append((f"(reported) {mode}: switch gap end-file -> first frame", True,
                      f"median {statistics.median(g):.0f} ms, max {max(g):.0f} ms over {len(g)} switches"
                      if g else "no switch seen"))
    at = [(r["run"], d["cell"], d["frames"], d["t_ms"], d["from_switch_ms"]) for r in cells
          for d in r.get("drops_at", [])]
    lines.append(("(reported) cells: where the drops fell (run, cell, frames, ms from start, ms from switch)",
                  True, at or "none"))
    hw = [c["hwdec"] for r in cells for c in r["cells"]]
    lines.append(("hardware decode on every core", all(h and h != "no" for h in hw), sorted(set(map(str, hw)))))
    return lines


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--secs", type=float, default=30.0)
    ap.add_argument("--sound", choices=("all", "focused"), default="all")
    ap.add_argument("--dry", action="store_true", help="2 cells (4 entries), 1 run each, 8 s: does every core answer")
    ap.add_argument("--tag", default="s28")
    ap.add_argument("--gate-secs", type=float, default=300.0,
                    help="how long a run waits for the rig preflight before the series stops")
    ap.add_argument("--warmup", action="store_true",
                    help="bar 2: one unrecorded warm-up run per mode (cells, tiles) before the judged runs")
    a = ap.parse_args()
    if not SPIKE.exists():
        print(f"no {SPIKE}: cargo build --release --offline in spikes/collage_video_cells", file=sys.stderr)
        return 2
    clips = [VIDEOS / c for c in CLIPS]
    missing = [c.name for c in clips if not c.exists()]
    if missing:
        print(f"missing clips {missing}: the public-videos-1 set (bench/make-sets.py)", file=sys.stderr)
        return 2
    entries = clips + clips[3:] + clips[:3]
    runs, secs = (1, 8.0) if a.dry else (a.runs, a.secs)
    path = RESULTS / f"{datetime.date.today()}-{a.tag}.csv"
    if not a.dry and path.exists():
        print(f"{path.relative_to(ROOT)} exists: pick another --tag (never overwritten)", file=sys.stderr)
        return 2
    if a.dry:
        entries = [clips[0], clips[1], clips[2], clips[3]]
    sys.path.insert(0, str(KIT))
    global kit_gpumem  # noqa: PLW0603 - imported once the kit's path is known
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.probes import gpumem as kit_gpumem  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("s28", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    out, warm = [], []
    try:
        for mode in (("cells", "tiles") if a.warmup else ()):
            if not wait_quiet(a.gate_secs):
                print(f"FAIL  the rig preflight did not pass for {a.gate_secs:.0f} s: stopped", flush=True)
                return 1
            r = one(rig, mode, -1, entries, secs, a.sound)
            r["load1_start"] = round(os.getloadavg()[0], 2)
            print("WARMUP " + json.dumps(r), flush=True)
            warm.append(r)
        for run in range(runs):
            for mode in (("cells", "tiles") if run % 2 == 0 else ("tiles", "cells")):
                if not wait_quiet(a.gate_secs):
                    print(f"FAIL  the rig preflight did not pass for {a.gate_secs:.0f} s: stopped", flush=True)
                    return 1
                r = one(rig, mode, run, entries, secs, a.sound)
                r["load1_start"] = round(os.getloadavg()[0], 2)
                print("RUN " + json.dumps(r), flush=True)
                out.append(r)
    finally:
        rig.down(quiet=True)
    if a.dry:
        return 0
    RESULTS.mkdir(parents=True, exist_ok=True)
    with path.open("x", newline="") as f:
        w = csv.writer(f)
        w.writerow(["run", "mode", "cell", "path", "secs", *COUNTERS, "hwdec", "ao", "mute", "gap_ms",
                    "cpu_pct", "rss_kib", "vram_kib", "gtt_kib", "error"])
        for r in warm + out:  # the warm-ups' rows carry run -1
            for c in r.get("cells") or [{}]:
                i = c.get("cell")
                gap = r.get("gap_ms", [])[i] if i is not None and i < len(r.get("gap_ms", [])) else None
                w.writerow([r["run"], r["mode"], i, c.get("path"), r.get("secs"), *(c.get(k) for k in COUNTERS),
                            c.get("hwdec"), c.get("ao"), c.get("mute"), gap, r.get("cpu_pct"), r.get("rss_kib"),
                            r.get("vram_kib"), r.get("gtt_kib"), r.get("error", "")])
    print(f"wrote {path.relative_to(ROOT)}")
    lines = bar(out, len(entries) // 2)
    for r in warm:
        drops = [c["frame-drop-count"] for c in r.get("cells", [])]
        print(f"WARMUP {r['mode']}: dropped {drops}, at {r.get('drops_at')}, error {r.get('error')} (never judged)")
    for name, ok, detail in lines:
        print(f"{'PASS' if ok else 'FAIL'}  {name}  -- {detail}")
    print(f"Verdict: {'PASS' if all(ok for _, ok, _ in lines) else 'FAIL'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
