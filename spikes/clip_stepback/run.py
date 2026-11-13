#!/usr/bin/env python
"""Spike S31 driver (RUN.md, T-259, D-306): the step back on libmpv against the step forward, every
tile on one frame, inside bench_kit's private headless sway (never the owner's screen). Makes its
own clips (a moving test picture with the frame number as a barcode band, keyframes 2 s or 10 s
apart), runs the spike binary over the matrix, reads its JSON lines and scores them against
RUN.md's criterion.

usage (from blik's root, after `cargo build --release --offline` in spikes/clip_stepback):
    python -I spikes/clip_stepback/run.py --clips
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_stepback/run.py --dry
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_stepback/run.py --set screen
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_stepback/run.py --set full --arms A,B
    python -I spikes/clip_stepback/run.py --report spikes/clip_stepback/results/DATE-TAG.json
Writes results/<date>-<tag>.json (one object per run) and prints one scored line per run.
"""

import argparse
import datetime
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "clip_stepback" / "target" / "release" / "blik-clip-stepback-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s31"
CLIPS = SCRATCH / "clips"
RESULTS = ROOT / "spikes" / "clip_stepback" / "results"
TICK = os.sysconf("SC_CLK_TCK")
sys.path.insert(0, str(ROOT / "bench"))
from mpv_ipc import Proc, cpu_ticks

FORMATS = {
    "1080h264": {"size": (1920, 1080), "fps": 60,
                 "enc": lambda k: ["-c:v", "libx264", "-preset", "fast", "-crf", "20", "-pix_fmt", "yuv420p",
                                   "-g", str(k), "-keyint_min", str(k), "-sc_threshold", "0"]},
    "4khevc": {"size": (3840, 2160), "fps": 30,
               "enc": lambda k: ["-c:v", "libx265", "-preset", "ultrafast", "-crf", "24", "-pix_fmt", "yuv420p",
                                 "-g", str(k),
                                 "-x265-params", f"log-level=error:keyint={k}:min-keyint={k}:scenecut=0"]},
}
GOPS = {"g2": 2, "g10": 10}
ARMS = ["native", "cache", "seek", "seekdrop", "backward", "ring", "ringseek"]  # ringseek: added after the screen set
# backward playback with hardware decoding "will probably exhaust all your GPU memory" (mpv's manual)
HWDEC = {"backward": "no"}


def clip_path(fmt, gop):
    return CLIPS / f"{fmt}-{gop}.mkv"


def secs(gop):
    """seek1 late in a keyframe interval (the costly case for a decode from the keyframe), seek2
    early in one (then 1.5 s played), the clip's length."""
    g = GOPS[gop]
    return 2.9 * g, 1.3 * g, 3 * g + 2


def bars_filter():
    """spikes/clip_lockstep's band: block 0 white, blocks 1-12 the frame number's bits (lowest
    first), block 13 black, on a black band over the top twelfth."""
    f = ["noise=alls=4:allf=t", "scroll=h=0.003",
         "drawbox=x=0:y=0:w=iw:h=ih/12:color=black:t=fill",
         "drawbox=x=0:y=0:w=iw/14+2:h=ih/12:color=white:t=fill"]
    for b in range(12):
        f.append(f"drawbox=x=iw*{b + 1}/14:y=0:w=iw/14+2:h=ih/12:color=white:t=fill"
                 f":enable='eq(mod(floor(n/{2 ** b}),2),1)'")
    return ",".join(f)


def make_clips():
    CLIPS.mkdir(parents=True, exist_ok=True)
    for fmt, spec in FORMATS.items():
        w, h = spec["size"]
        for gop in GOPS:
            out = clip_path(fmt, gop)
            if out.exists():
                continue
            d = secs(gop)[2]
            k = spec["fps"] * GOPS[gop]
            argv = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi",
                    "-i", f"testsrc2=s={w}x{h}:r={spec['fps']}:d={d}", "-vf", bars_filter(),
                    *spec["enc"](k), str(out)]
            t = time.monotonic()
            subprocess.run(argv, stdin=subprocess.DEVNULL, check=True)
            print(f"clip {out.name} {out.stat().st_size // 1024} KiB in {time.monotonic() - t:.1f} s", flush=True)


def keyframes(path):
    """The keyframe times of a clip (ffprobe), to check the interval the run assumes."""
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-skip_frame", "nokey",
                        "-show_entries", "frame=pts_time", "-of", "csv=p=0", str(path)],
                       stdin=subprocess.DEVNULL, capture_output=True, text=True, check=True)
    # csv=p=0 ends each line with a comma on ffmpeg 9 ("0.000000,")
    return [round(float(x), 3) for x in r.stdout.replace(",", " ").split()]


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


def run_one(rig, name, arm, fmt, gop, n, ring):
    spec = FORMATS[fmt]
    s1, s2, _ = secs(gop)
    clips = [str(clip_path(fmt, gop))] * n
    out = SCRATCH / "runs" / f"{name}.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.unlink(missing_ok=True)
    w, h = spec["size"]
    argv = [str(SPIKE), "--arm", arm, "--ring", str(ring), "--hwdec", HWDEC.get(arm, "auto-safe"),
            "--fps", str(spec["fps"]), "--vsize", f"{w}x{h}", "--seek1", f"{s1:.3f}", "--seek2", f"{s2:.3f}",
            "--out", str(out), *clips]
    env = rig.env_for("s31", fresh=False)
    p = Proc(argv, env, cwd=SCRATCH)
    pid = p.proc.pid
    t0, peak = time.monotonic(), 0
    c0 = c1 = ticks(pid)
    t1 = t0
    while p.proc.poll() is None and time.monotonic() - t0 < 240:
        peak = max(peak, rss_kib(pid))
        c, t = ticks(pid), time.monotonic()
        if c is not None:
            c1, t1 = c, t
        try:
            p.proc.wait(timeout=0.5)
        except subprocess.TimeoutExpired:
            pass
    if c0 is None or c1 is None:
        c0 = c1 = 0
    if p.proc.poll() is None:
        p.stop()
        return {"name": name, "error": "no end in 240 s", "out": p.out[-5:]}
    res = {"name": name, "arm": arm, "fmt": fmt, "gop": gop, "n": n, "ring": ring, "exit": p.proc.returncode,
           "cpu_pct": round((c1 - c0) / TICK / max(t1 - t0, 0.1) * 100, 1),
           "rss_peak_mib": round(peak / 1024), "stderr": p.out[-6:], "secs": round(time.monotonic() - t0, 1)}
    res.update(judge(out))
    return res


def expected(ref):
    """The frame each step op must show, from the reference tile's frame at seek1 and at pause."""
    want = {}
    if "seek1" in ref:
        b = ref["seek1"]
        want |= {f"fwd+{k}": b + k for k in range(1, 6)}
        want |= {f"back-{k}": b + 5 - k for k in range(1, 9)}
        want |= {f"fwd2+{k}": b - 3 + k for k in range(1, 4)}
    if "pause" in ref:
        p = ref["pause"]
        want |= {f"pback-{k}": p - k for k in range(1, 9)}
    return want


def judge(path):
    lines = [json.loads(x) for x in path.read_text().splitlines() if x.strip()]
    r = {"barriers": [], "tail_spread": {}, "ref": {}, "dt": {}, "invalid_reads": 0, "frames": 0}
    for x in lines:
        if x.get("summary"):
            r["summary"] = x
            continue
        if "error" in x:
            r["error"] = x["error"]
            continue
        if "barrier" in x:
            r["barriers"].append({"op": x["barrier"], "ms": x["ms"], "met": x["met"],
                                  "from_ring": x.get("from_ring", [])})
            continue
        if "op" not in x:
            continue
        r["frames"] += 1
        sh = x["shown"]
        r["invalid_reads"] += sum(1 for v in sh if v is None)
        group = x["op"].rstrip("+-0123456789")
        r["dt"].setdefault(group, []).append(x["dt"])
        if x["phase"] == "Tail":
            v = [s for s in sh if s is not None]
            if len(v) >= 2:
                r["tail_spread"][x["op"]] = max(r["tail_spread"].get(x["op"], 0), max(v) - min(v))
            if sh and sh[0] is not None:
                r["ref"].setdefault(x["op"], sh[0])
    r["dt"] = {k: round(statistics.median(v), 2) for k, v in r["dt"].items() if v}
    return r


def score(r):
    """The criterion's numbers for one run (RUN.md): None where a run has no number."""
    s = {"name": r["name"]}
    if r.get("error"):
        s["error"] = r["error"]
        return s
    b = {x["op"]: x for x in r.get("barriers", [])}
    fwd = [b[k]["ms"] for k in b if k.startswith("fwd")]
    back = [b[k]["ms"] for k in b if "back-" in k]
    seen = [b[k]["ms"] for k in b if k.startswith("pback-") or (k.startswith("back-") and int(k[5:]) <= 5)]
    beyond = [b[k]["ms"] for k in b if k.startswith("back-") and int(k[5:]) > 5]
    med = lambda v: round(statistics.median(v), 1) if v else None
    s["fwd_ms_median"], s["fwd_ms_max"] = med(fwd), round(max(fwd), 1) if fwd else None
    s["back_ms_median"], s["back_ms_max"] = med(back), round(max(back), 1) if back else None
    s["back_seen_ms_median"], s["back_beyond_ms_median"] = med(seen), med(beyond)
    s["unmet"] = [k for k, x in b.items() if not x["met"]]
    want = expected(r.get("ref", {}))
    s["steps_wrong"] = [k for k, v in want.items() if r["ref"].get(k) != v]
    s["tail_spread_max"] = max(r.get("tail_spread", {}).values(), default=None)
    ok_ratio = (s["back_ms_median"] is not None and s["fwd_ms_median"]
                and s["back_ms_median"] <= 1.25 * s["fwd_ms_median"]
                and s["back_ms_max"] <= 1.25 * s["fwd_ms_max"])
    s["pass"] = bool(ok_ratio and not s["unmet"] and not s["steps_wrong"] and not s["tail_spread_max"])
    cores = r.get("summary", {}).get("cores", [])
    s["drops"] = [c["drops"] for c in cores]
    s["hwdec"] = sorted({c["hwdec"] for c in cores})
    s["ring_mib"] = round(r.get("summary", {}).get("ring_bytes", 0) / 2 ** 20)
    s["dt_ms"] = r.get("dt")
    s["cpu_pct"], s["rss_peak_mib"] = r.get("cpu_pct"), r.get("rss_peak_mib")
    reads = r["frames"] * r["n"]
    s["invalid_share"] = round(r["invalid_reads"] / reads, 4) if reads else None
    if r.get("exit"):
        s["exit"], s["stderr"] = r["exit"], r.get("stderr")
    return s


def matrix(which, arms):
    """(name, arm, fmt, gop, n, ring). `screen`: every arm on the two extremes (1080p with 2 s
    keyframes, 4K with 10 s) at 1 and 4 tiles; `full`: the given arms on 2 formats x 2 intervals x
    1, 4 and 6 tiles; `dry`: two quick runs."""
    runs = []
    if which == "dry":
        return [("dry-native-1080h264-g2-n1", "native", "1080h264", "g2", 1, 60),
                ("dry-ring-1080h264-g2-n4", "ring", "1080h264", "g2", 4, 60)]
    combos = ([("1080h264", "g2"), ("4khevc", "g10")] if which == "screen"
              else [(f, g) for f in FORMATS for g in GOPS])
    counts = (1, 4) if which == "screen" else (1, 4, 6)
    for arm in arms:
        for fmt, gop in combos:
            for n in counts:
                runs.append((f"{arm}-{fmt}-{gop}-n{n}", arm, fmt, gop, n, 60))
    return runs


def report(path):
    for r in json.loads(Path(path).read_text()):
        raw = SCRATCH / "runs" / f"{r['name']}.jsonl"
        if raw.exists() and not r.get("error"):
            r.update(judge(raw))
        print(json.dumps(score(r)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--clips", action="store_true", help="make the clips (ffmpeg) and check their keyframes")
    ap.add_argument("--dry", action="store_true", help="two quick runs")
    ap.add_argument("--set", default="screen", choices=["screen", "full"])
    ap.add_argument("--arms", default=",".join(ARMS))
    ap.add_argument("--only", default="", help="comma-separated run names")
    ap.add_argument("--report", default="")
    a = ap.parse_args()
    if a.report:
        report(a.report)
        return
    if a.clips:
        make_clips()
        for fmt in FORMATS:
            for gop in GOPS:
                k = keyframes(clip_path(fmt, gop))
                gaps = sorted({round(y - x, 2) for x, y in zip(k, k[1:])})
                print(f"{fmt}-{gop}: {len(k)} keyframes, gaps {gaps}", flush=True)
        return
    for fmt in FORMATS:
        for gop in GOPS:
            if not clip_path(fmt, gop).exists():
                raise SystemExit("no clips: python -I spikes/clip_stepback/run.py --clips")
    runs = matrix("dry" if a.dry else a.set, [x for x in a.arms.split(",") if x])
    if a.only:
        want = set(a.only.split(","))
        runs = [r for r in runs if r[0] in want]
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig
    rig = kit_rig.Rig("s31", SCRATCH / "rig")
    rig.up(gui=True, audio=False)
    results = []
    t0 = time.monotonic()
    try:
        for i, r in enumerate(runs, 1):
            res = run_one(rig, *r)
            results.append(res)
            print(f"run {i} of {len(runs)}, {time.monotonic() - t0:.0f} s in: {json.dumps(score(res))}", flush=True)
    finally:
        rig.down(quiet=True)
    RESULTS.mkdir(parents=True, exist_ok=True)
    tag = "dry" if a.dry else (f"{a.set}-only" if a.only else a.set)
    dest = RESULTS / f"{datetime.date.today().isoformat()}-{tag}.json"
    dest.write_text(json.dumps(results, indent=1) + "\n")
    print(f"wrote {dest}")


if __name__ == "__main__":
    main()
