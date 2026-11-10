#!/usr/bin/env python
"""Spike S29 driver (RUN.md, D-265): clips of one scene on one frame, two ways, inside bench_kit's
private headless sway (never the owner's screen). Makes its clips with ffmpeg (a 10 s pan with each
frame's number as a barcode in a top band), runs the spike binary over the matrix, reads its JSON
lines and prints the bar's numbers.

usage (from blik's root, after `cargo build --release --offline` in spikes/clip_lockstep):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py --clips
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py --dry
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py [--only NAME,...]
Writes results/<date>-s29.json (one object per run) and prints one line per run.
"""

import argparse
import datetime
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "clip_lockstep" / "target" / "release" / "blik-clip-lockstep-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s29"
CLIPS = SCRATCH / "clips"
RESULTS = ROOT / "spikes" / "clip_lockstep" / "results"
TICK = os.sysconf("SC_CLK_TCK")
sys.path.insert(0, str(ROOT / "bench"))
from mpv_ipc import Proc, cpu_ticks  # noqa: E402

# the source and five CRFs per format; the source near lossless (the noise makes lossless huge)
CRFS = {"src": None, "c18": 18, "c23": 23, "c28": 28, "c33": 33, "c38": 38}
FORMATS = {
    "1080h264": {"size": (1920, 1080), "fps": 60, "src_crf": 10,
                 "enc": ["-c:v", "libx264", "-preset", "fast", "-pix_fmt", "yuv420p"]},
    "4khevc10": {"size": (3840, 2160), "fps": 24, "src_crf": 8,
                 "enc": ["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le",
                         "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc",
                         "-x265-params", "log-level=error:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:"
                         "master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1):"
                         "max-cll=1000,400"]},
}


def bars_filter(w, h):
    """A moving test picture with noise (so the CRFs differ), then a black band on top holding the
    frame number: block 0 white, blocks 1-12 the bits (lowest first), block 13 black."""
    f = [f"noise=alls=10:allf=t", f"scroll=h=0.003",
         f"drawbox=x=0:y=0:w=iw:h=ih/12:color=black:t=fill",
         f"drawbox=x=0:y=0:w=iw/14+2:h=ih/12:color=white:t=fill"]
    for b in range(12):
        f.append(f"drawbox=x=iw*{b + 1}/14:y=0:w=iw/14+2:h=ih/12:color=white:t=fill"
                 f":enable='eq(mod(floor(n/{2 ** b}),2),1)'")
    return ",".join(f)


def make_clips():
    CLIPS.mkdir(parents=True, exist_ok=True)
    for fmt, spec in FORMATS.items():
        w, h = spec["size"]
        for name, crf in CRFS.items():
            out = CLIPS / f"{fmt}-{name}.mkv"
            if out.exists():
                continue
            c = spec["src_crf"] if crf is None else crf
            argv = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi",
                    "-i", f"testsrc2=s={w}x{h}:r={spec['fps']}:d=10", "-vf", bars_filter(w, h),
                    *spec["enc"], "-crf", str(c), "-g", str(spec["fps"] * 2), str(out)]
            t = time.monotonic()
            subprocess.run(argv, stdin=subprocess.DEVNULL, check=True)
            print(f"clip {out.name} {out.stat().st_size // 1024} KiB in {time.monotonic() - t:.1f} s", flush=True)


def rss_kib(pid):
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        pass
    return 0


def run_one(rig, name, way, fmt, n, read, sync, same=False):
    spec = FORMATS[fmt]
    names = ["src", "src"] if same else list(CRFS)[:n]
    clips = [str(CLIPS / f"{fmt}-{c}.mkv") for c in names]
    out = SCRATCH / "runs" / f"{name}.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.unlink(missing_ok=True)
    w, h = spec["size"]
    argv = [str(SPIKE), "--way", way, "--read", read, "--sync", sync, "--fps", str(spec["fps"]),
            "--vsize", f"{w}x{h}", "--out", str(out), *clips]
    env = rig.env_for("s29", fresh=False)
    p = Proc(argv, env, cwd=SCRATCH)
    pid = p.proc.pid
    c0, t0, peak = cpu_ticks(pid), time.monotonic(), 0
    while p.proc.poll() is None and time.monotonic() - t0 < 90:
        peak = max(peak, rss_kib(pid))
        time.sleep(0.5)
    c1, t1 = cpu_ticks(pid), time.monotonic()
    if p.proc.poll() is None:
        p.stop()
        return {"name": name, "error": "no end in 90 s", "out": p.out[-5:]}
    res = {"name": name, "way": way, "fmt": fmt, "n": len(clips), "read": read, "sync": sync, "same": same,
           "exit": p.proc.returncode, "cpu_pct": round((c1 - c0) / TICK / (t1 - t0) * 100, 1),
           "rss_peak_mib": round(peak / 1024), "stderr": p.out[-3:]}
    res.update(judge(out, spec["fps"]))
    return res


def spread(v):
    v = [x for x in v if x is not None]
    return (max(v) - min(v)) if len(v) >= 2 else None


def judge(path, fps):
    lines = [json.loads(x) for x in path.read_text().splitlines() if x.strip()]
    r = {"paused": {}, "playing": {}, "invalid_reads": 0, "frames": 0}
    steps = {}
    est_vs_shown = [0, 0]
    for x in lines:
        if x.get("summary"):
            r["summary"] = x
            continue
        if "same_diff" in x:
            r["same_diff"] = [x["same_diff"], x["of"]]
            continue
        if "error" in x:
            r["error"] = x["error"]
            continue
        if "op" not in x:
            continue
        r["frames"] += 1
        sh, es = x["shown"], x["est"]
        r["invalid_reads"] += sum(1 for v in sh if v is None)
        op = x["op"]
        if x["tail"]:
            p = r["paused"].setdefault(op, {"shown_spread": 0, "est_spread": 0})
            if spread(sh) is not None:
                p["shown_spread"] = max(p["shown_spread"], spread(sh))
            if spread(es) is not None:
                p["est_spread"] = max(p["est_spread"], spread(es))
            if sh:
                steps[op] = sh[0]
                for a, b in zip(sh, es):
                    if a is not None and b is not None:
                        est_vs_shown[0] += 1
                        est_vs_shown[1] += a != b
        elif not x["paused"] and x["in"] > 0.2:
            base = op.rstrip("+-0123456789")
            q = r["playing"].setdefault(base, {"lines": 0, "within1": 0, "max": 0, "est_within1": 0, "est_max": 0})
            q["lines"] += 1
            s, e = spread(sh), spread(es)
            if s is not None:
                q["within1"] += s <= 1
                q["max"] = max(q["max"], s)
            if e is not None:
                q["est_within1"] += e <= 1
                q["est_max"] = max(q["est_max"], e)
    for q in r["playing"].values():
        q["share1"] = round(q["within1"] / q["lines"], 3) if q["lines"] else None
        q["est_share1"] = round(q["est_within1"] / q["lines"], 3) if q["lines"] else None
    r["ref_frames"] = steps
    r["est_vs_shown"] = est_vs_shown
    return r


def matrix():
    runs = []
    for fmt in FORMATS:
        for n in (2, 4, 6):
            runs.append((f"{fmt}-tiles-n{n}", "tiles", fmt, n, "bars", "none", False))
            runs.append((f"{fmt}-tilespeed-n{n}", "tiles", fmt, n, "bars", "speed", False))
            runs.append((f"{fmt}-stack-n{n}", "stack", fmt, n, "bars", "none", False))
        for n in (4, 6):
            runs.append((f"{fmt}-tiles-n{n}-noread", "tiles", fmt, n, "none", "none", False))
            runs.append((f"{fmt}-stack-n{n}-noread", "stack", fmt, n, "none", "none", False))
        runs.append((f"{fmt}-tiles-same", "tiles", fmt, 2, "bars", "none", True))
        runs.append((f"{fmt}-stack-same", "stack", fmt, 2, "bars", "none", True))
    return runs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--clips", action="store_true", help="make the clips only")
    ap.add_argument("--dry", action="store_true", help="two runs: 1080p tiles and stack at 2 tiles")
    ap.add_argument("--only", default="", help="comma-separated run names")
    a = ap.parse_args()
    make_clips()
    if a.clips:
        return
    runs = matrix()
    if a.dry:
        runs = [r for r in runs if r[0] in ("1080h264-tiles-n2", "1080h264-stack-n2")]
    if a.only:
        want = set(a.only.split(","))
        runs = [r for r in runs if r[0] in want]
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    rig = kit_rig.Rig("s29", SCRATCH / "rig")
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
    tag = "dry" if a.dry else ("only" if a.only else "s29")
    dest = RESULTS / f"{datetime.date.today().isoformat()}-{tag}.json"
    dest.write_text(json.dumps(results, indent=1) + "\n")
    print(f"wrote {dest}")


if __name__ == "__main__":
    main()
