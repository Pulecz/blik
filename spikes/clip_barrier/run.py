#!/usr/bin/env python
"""Spike S29b driver (RUN.md, D-266, T-220): clips of one scene on one frame with blik in control
of every op, inside bench_kit's private headless sway (never the owner's screen). Uses S29's clips
(spikes/clip_lockstep/run.py --clips makes them), runs the spike binary over the matrix, reads its
JSON lines and scores them against RUN.md's criterion.

usage (from blik's root, after `cargo build --release --offline` in spikes/clip_barrier):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_barrier/run.py --dry
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_barrier/run.py [--only NAME,...]
    python -I spikes/clip_barrier/run.py --report spikes/clip_barrier/results/DATE-s29b.json
Writes results/<date>-<tag>.json (one object per run) and prints one line per run.
"""

import argparse
import datetime
import itertools
import json
import os
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "clip_barrier" / "target" / "release" / "blik-clip-barrier-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s29b"
CLIPS = ROOT / "bench" / "scratch" / "s29" / "clips"
RESULTS = ROOT / "spikes" / "clip_barrier" / "results"
TICK = os.sysconf("SC_CLK_TCK")
sys.path.insert(0, str(ROOT / "bench"))
from mpv_ipc import Proc, cpu_ticks

# the source and five CRFs per format; the source near lossless (the noise makes lossless huge)
CRFS = {"src": None, "c18": 18, "c23": 23, "c28": 28, "c33": 33, "c38": 38}
FORMATS = {
    "1080h264": {"size": (1920, 1080), "fps": 60, "src_crf": 15,
                 "enc": ["-c:v", "libx264", "-preset", "fast", "-pix_fmt", "yuv420p"]},
    "4khevc10": {"size": (3840, 2160), "fps": 24, "src_crf": 8,
                 "enc": ["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le",
                         "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc",
                         "-x265-params", ("log-level=error:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:"
                                          "master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)"
                                          "L(10000000,1):max-cll=1000,400")]},
}


def rss_kib(pid):
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        pass
    return 0


def ticks(pid):
    try:
        return cpu_ticks(pid)
    except OSError:
        return None


def run_one(rig, name, way, fmt, n, read, same=False, opts=(), hwdec="auto-safe", gpu=False):
    spec = FORMATS[fmt]
    names = ["src", "src"] if same else list(CRFS)[:n]
    clips = [str(CLIPS / f"{fmt}-{c}.mkv") for c in names]
    out = SCRATCH / "runs" / f"{name}.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.unlink(missing_ok=True)
    w, h = spec["size"]
    if way == "stack":
        # the stack's refusal (if any) is in mpv's own log
        opts = (*opts, f"log-file={SCRATCH / 'runs' / (name + '.mpv.log')}")
    extra = [x for kv in opts for x in ("--opt", kv)]
    argv = [str(SPIKE), *extra, "--way", way, "--read", read, "--hwdec", hwdec, "--fps", str(spec["fps"]),
            "--vsize", f"{w}x{h}", "--out", str(out), *(["--stack-gpu"] if gpu is not False else []),
            *(["--gpu-pre", gpu] if gpu else []), *clips]
    env = rig.env_for("s29b", fresh=False)
    p = Proc(argv, env, cwd=SCRATCH)
    pid = p.proc.pid
    t0, peak = time.monotonic(), 0
    c0 = c1 = ticks(pid)
    t1 = t0
    while p.proc.poll() is None and time.monotonic() - t0 < 150:
        peak = max(peak, rss_kib(pid))
        # the last reading before the process ends (a gone pid has no stat)
        c, t = ticks(pid), time.monotonic()
        if c is not None:
            c1, t1 = c, t
        time.sleep(0.5)
    if c0 is None or c1 is None:
        c0 = c1 = 0
    if p.proc.poll() is None:
        p.stop()
        return {"name": name, "error": "no end in 150 s", "out": p.out[-5:]}
    res = {"name": name, "way": way, "fmt": fmt, "n": len(clips), "read": read, "same": same, "opts": list(opts),
           "hwdec_opt": hwdec, "gpu": gpu, "exit": p.proc.returncode,
           "cpu_pct": round((c1 - c0) / TICK / max(t1 - t0, 0.1) * 100, 1),
           "rss_peak_mib": round(peak / 1024), "stderr": p.out[-6:], "secs": round(time.monotonic() - t0, 1)}
    res.update(judge(out, spec["fps"]))
    return res


def spread(v, period=None):
    """Frames between the furthest two tiles; on the A-B loop measured round the loop (`period`
    frames), so a tile at B's last frame and one already back at A are 1 apart."""
    v = [x for x in v if x is not None]
    if len(v) < 2:
        return None
    if not period:
        return max(v) - min(v)
    return max(min(abs(a - b), period - abs(a - b)) for a in v for b in v)


def judge(path, fps):
    lines = [json.loads(x) for x in path.read_text().splitlines() if x.strip()]
    r = {"paused": {}, "playing": {}, "barriers": [], "wraps": [], "invalid_reads": 0, "frames": 0}
    steps = {}
    marks = []
    for x in lines:
        if x.get("summary"):
            r["summary"] = x
            marks.append([c["drops"] for c in x["cores"]])
            continue
        if "drops_at" in x:
            marks.append(x["drops"])
            continue
        if "same_diff" in x:
            r["same_diff"] = x
            continue
        if "error" in x:
            r["error"] = x["error"]
            continue
        if "barrier" in x:
            r["barriers"].append({"op": x["barrier"], "ms": x["ms"], "met": x["met"], "wrap": x["wrap"]})
            continue
        if "wrap" in x and "op" not in x:
            r["wraps"].append({"k": x["wrap"], "ms": x["ms"], "spread": x["spread"]})
            continue
        if "op" not in x:
            continue
        r["frames"] += 1
        sh = x["shown"]
        r["invalid_reads"] += sum(1 for v in sh if v is None)
        op = x["op"]
        if x["phase"] == "Tail":
            p = r["paused"].setdefault(op, {"shown_spread": 0})
            s = spread(sh)
            if s is not None:
                p["shown_spread"] = max(p["shown_spread"], s)
            if sh:
                steps[op] = sh[0]
        elif x["phase"] == "Playing" and x["in"] > 0.2 and not x["wrap"]:
            base = op.rstrip("+-0123456789")
            q = r["playing"].setdefault(base, {"lines": 0, "within1": 0, "max": 0})
            q["lines"] += 1
            s = spread(sh)
            if s is not None:
                q["within1"] += s <= 1
                q["max"] = max(q["max"], s)
    for q in r["playing"].values():
        q["share1"] = round(q["within1"] / q["lines"], 3) if q["lines"] else None
    r["ref_frames"] = steps
    if len(marks) > 1:
        total = list(marks[0])
        for prev, cur in itertools.pairwise(marks):
            # a rise is new drops; a fall is a restart, after which the new value is all new
            total = [t + (c - p if c >= p else c) for t, p, c in zip(total, prev, cur)]
        r["drops_total"] = total
    return r


UP = "format=p010,hwupload"


def matrix():
    """(name, way, fmt, n, read, same, opts, hwdec, gpu).

    gpu: False (the tiles, S29's CPU stack), "" (the GPU stack on mpv's frames as they come), or the
    filters before `scale_vaapi` (decoded on the GPU, copied back, uploaded again: mpv's decoder in a
    `lavfi-complex` finds no vaapi device, "Could not create device", so frames arrive in software).
    """
    runs = []
    for fmt in FORMATS:
        for n in (2, 4, 6):
            runs.append((f"{fmt}-tiles-n{n}", "tiles", fmt, n, "bars", False, (), "auto-safe", False))
        runs.append((f"{fmt}-same-dither", "tiles", fmt, 2, "bars", True, ("dither-depth=no",), "auto-safe", False))
        runs.append((f"{fmt}-same-dither-sw", "tiles", fmt, 2, "bars", True, ("dither-depth=no",), "no", False))
    for n in (4, 6):
        runs.append((f"4khevc10-tiles-n{n}-noread", "tiles", "4khevc10", n, "none", False, (), "auto-safe", False))
        runs.append((f"4khevc10-tiles-n{n}-noread-sw", "tiles", "4khevc10", n, "none", False, (), "no", False))
    # the GPU stack refuses at the graph's setup, whatever the count (2026-11-11 dry runs): two runs record why
    runs.append(("4khevc10-stackgpu-n2", "stack", "4khevc10", 2, "bars", False, (), "vaapi", ""))
    runs.append(("4khevc10-stackup-n2", "stack", "4khevc10", 2, "bars", False, (), "vaapi-copy", UP))
    return runs


def score(r):
    """The criterion's numbers for one run (RUN.md 1-6): None where the run does not judge it."""
    s = {"name": r["name"]}
    if r.get("error"):
        s["error"] = r["error"]
        return s
    b = r.get("barriers", [])
    s["barriers_unmet"] = [x["op"] for x in b if not x["met"]]
    s["barrier_ms"] = {x["op"] + ("/wrap" if x["wrap"] else ""): round(x["ms"]) for x in b}
    s["wraps"] = [(w["k"], round(w["ms"]), w["spread"]) for w in r.get("wraps", [])]
    if r["read"] == "bars":
        s["c1_paused_max_spread"] = max((v["shown_spread"] for v in r["paused"].values()), default=None)
        f = r["ref_frames"]
        if "seek4" in f:
            base = f["seek4"]
            want = {f"step+{k}": base + k for k in range(1, 6)} | {f"step-{k}": base + 5 - k for k in range(1, 6)}
            s["c2_steps_wrong"] = [k for k, v in want.items() if f.get(k) != v]
        play = {k: (v["share1"], v["max"]) for k, v in r["playing"].items()}
        s["c3_playing"] = play
        s["c3_ok"] = all(sh is not None and sh >= 0.95 and mx <= 1 for sh, mx in play.values()) and all(
            w[2] == 0 for w in s["wraps"])
        reads = r["frames"] * r["n"]
        s["c6_invalid_share"] = round(r["invalid_reads"] / reads, 4) if reads else None
    if r.get("same"):
        d = r.get("same_diff", {})
        s["c4_same_max"], s["c4_same_mean_abs"] = d.get("max"), d.get("mean_abs")
    cores = r.get("summary", {}).get("cores", [])
    # mpv's frame-drop-count restarts at some seeks (1 -> 0 at the paused seek4, held across the wraps):
    # the summary alone counts only since the last restart, so runs with marks sum each rise
    s["drops"] = r.get("drops_total") or [c["drops"] for c in cores]
    s["drops_counted"] = "marks" if r.get("drops_total") else "since the last restart"
    s["decoder_drops"] = [c["decoder_drops"] for c in cores]
    s["delayed"] = [c["delayed"] for c in cores]
    s["hwdec"] = sorted({c["hwdec"] for c in cores})
    s["cpu_pct"], s["rss_peak_mib"] = r.get("cpu_pct"), r.get("rss_peak_mib")
    if r.get("exit"):
        s["exit"], s["stderr"] = r["exit"], r.get("stderr")
    return s


def report(path):
    """Each run of a results file judged again from its raw lines (bench/scratch/s29b/runs), so a
    corrected judge needs no rerun, then scored."""
    for r in json.loads(Path(path).read_text()):
        raw = SCRATCH / "runs" / f"{r['name']}.jsonl"
        if raw.exists() and not r.get("error"):
            r.update(judge(raw, FORMATS[r["fmt"]]["fps"]))
        print(json.dumps(score(r)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry", action="store_true", help="two runs: 1080p tiles at 2, the GPU stack at 2")
    ap.add_argument("--only", default="", help="comma-separated run names")
    ap.add_argument("--report", default="", help="score a results file against RUN.md's criterion")
    a = ap.parse_args()
    if a.report:
        report(a.report)
        return
    if not (CLIPS / "4khevc10-c38.mkv").exists():
        raise SystemExit("no S29 clips: python -I spikes/clip_lockstep/run.py --clips")
    runs = matrix()
    if a.dry:
        runs = [r for r in runs if r[0] in ("1080h264-tiles-n2", "4khevc10-stackgpu-n2")]
    if a.only:
        want = set(a.only.split(","))
        runs = [r for r in runs if r[0] in want]
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig
    rig = kit_rig.Rig("s29b", SCRATCH / "rig")
    rig.up(gui=True, audio=False)
    results = []
    try:
        for r in runs:
            res = run_one(rig, *r)
            results.append(res)
            print(json.dumps(res), flush=True)
    finally:
        rig.down(quiet=True)
    RESULTS.mkdir(parents=True, exist_ok=True)
    tag = "dry" if a.dry else ("only" if a.only else "s29b")
    dest = RESULTS / f"{datetime.date.today().isoformat()}-{tag}.json"
    dest.write_text(json.dumps(results, indent=1) + "\n")
    print(f"wrote {dest}")


if __name__ == "__main__":
    main()
