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
    "1080h264": {"size": (1920, 1080), "fps": 60, "src_crf": 15,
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
    f = [f"noise=alls=4:allf=t", f"scroll=h=0.003",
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


def ticks(pid):
    try:
        return cpu_ticks(pid)
    except OSError:
        return None


def run_one(rig, name, way, fmt, n, read, sync, same=False, draw="update", step="seek"):
    spec = FORMATS[fmt]
    names = ["src", "src"] if same else list(CRFS)[:n]
    clips = [str(CLIPS / f"{fmt}-{c}.mkv") for c in names]
    out = SCRATCH / "runs" / f"{name}.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.unlink(missing_ok=True)
    w, h = spec["size"]
    extra = [x for kv in os.environ.get("S29_OPTS", "").split() for x in ("--opt", kv)]
    argv = [str(SPIKE), *extra, "--way", way, "--read", read, "--sync", sync, "--draw", draw, "--step", step, "--fps", str(spec["fps"]),
            "--vsize", f"{w}x{h}", "--out", str(out), *clips]
    env = rig.env_for("s29", fresh=False)
    p = Proc(argv, env, cwd=SCRATCH)
    pid = p.proc.pid
    t0, peak = time.monotonic(), 0
    c0 = c1 = ticks(pid)
    t1 = t0
    while p.proc.poll() is None and time.monotonic() - t0 < 90:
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
        return {"name": name, "error": "no end in 90 s", "out": p.out[-5:]}
    res = {"name": name, "way": way, "fmt": fmt, "n": len(clips), "read": read, "sync": sync, "draw": draw, "step": step, "opts": os.environ.get("S29_OPTS", ""), "same": same,
           "exit": p.proc.returncode, "cpu_pct": round((c1 - c0) / TICK / max(t1 - t0, 0.1) * 100, 1),
           "rss_peak_mib": round(peak / 1024), "stderr": p.out[-6:]}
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
    r = {"paused": {}, "playing": {}, "invalid_reads": 0, "frames": 0}
    steps = {}
    est_vs_shown = [0, 0]
    for x in lines:
        if x.get("summary"):
            r["summary"] = x
            continue
        if "same_diff" in x:
            r["same_diff"] = x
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
            per = round(4 * fps) if op == "loop" else None
            s, e = spread(sh, per), spread(es, per)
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
    """(name, way, fmt, n, read, sync, same, draw). `update` draws on libmpv's update flag (blik's
    way); the dry run found it misses the frame after a paused op, so the judged runs draw every
    window frame (`always`), and one `update` run per format and way keeps the finding."""
    runs = []
    for fmt in FORMATS:
        runs.append((f"{fmt}-tilesupdate-n2", "tiles", fmt, 2, "bars", "none", False, "update"))
        runs.append((f"{fmt}-stackupdate-n2", "stack", fmt, 2, "bars", "none", False, "update"))
        runs.append((f"{fmt}-tilesnative-n2", "tiles", fmt, 2, "bars", "none", False, "always", "native"))
        runs.append((f"{fmt}-stacknative-n2", "stack", fmt, 2, "bars", "none", False, "always", "native"))
        for n in (2, 4, 6):
            runs.append((f"{fmt}-tiles-n{n}", "tiles", fmt, n, "bars", "none", False, "always"))
            runs.append((f"{fmt}-tilespeed-n{n}", "tiles", fmt, n, "bars", "speed", False, "always"))
            runs.append((f"{fmt}-stack-n{n}", "stack", fmt, n, "bars", "none", False, "always"))
        for n in (4, 6):
            runs.append((f"{fmt}-tiles-n{n}-noread", "tiles", fmt, n, "none", "none", False, "always"))
            runs.append((f"{fmt}-stack-n{n}-noread", "stack", fmt, n, "none", "none", False, "always"))
        runs.append((f"{fmt}-tiles-same", "tiles", fmt, 2, "bars", "none", True, "always"))
        runs.append((f"{fmt}-stack-same", "stack", fmt, 2, "bars", "none", True, "always"))
    return runs


def score(r):
    """The criterion's numbers for one run (RUN.md 1-6): None where the run does not judge it."""
    s = {"name": r["name"]}
    if r.get("error"):
        s["error"] = r["error"]
        return s
    if r["read"] == "bars":
        s["c1_paused_max_spread"] = max((v["shown_spread"] for v in r["paused"].values()), default=None)
        f = r["ref_frames"]
        if "seek4" in f:
            base = f["seek4"]
            want = {f"step+{k}": base + k for k in range(1, 6)} | {f"step-{k}": base + 5 - k for k in range(1, 6)}
            s["c2_steps_wrong"] = [k for k, v in want.items() if f.get(k) != v]
        play = {k: (v["share1"], v["max"]) for k, v in r["playing"].items()}
        s["c3_playing"] = play
        s["c3_ok"] = all(sh is not None and sh >= 0.95 and mx <= 1 for sh, mx in play.values())
        reads = r["frames"] * r["n"]
        s["c6_invalid_share"] = round(r["invalid_reads"] / reads, 4) if reads else None
        m, n = r["est_vs_shown"][1], r["est_vs_shown"][0]
        s["reads_vs_pos_mismatch"] = round(m / n, 4) if n else None
    if r.get("same"):
        d = r.get("same_diff", {})
        s["c4_same_max"], s["c4_same_mean_abs"] = d.get("max"), d.get("mean_abs")
    cores = r.get("summary", {}).get("cores", [])
    s["drops"] = [c["drops"] for c in cores]
    s["decoder_drops"] = [c["decoder_drops"] for c in cores]
    s["delayed"] = [c["delayed"] for c in cores]
    s["hwdec"] = sorted({c["hwdec"] for c in cores})
    s["cpu_pct"], s["rss_peak_mib"] = r.get("cpu_pct"), r.get("rss_peak_mib")
    return s


def report(path):
    """Each run of a results file judged again from its raw lines (bench/scratch/s29/runs), so a
    corrected judge needs no rerun, then scored."""
    for r in json.loads(Path(path).read_text()):
        raw = SCRATCH / "runs" / f"{r['name']}.jsonl"
        if raw.exists() and not r.get("error"):
            r.update(judge(raw, FORMATS[r["fmt"]]["fps"]))
        print(json.dumps(score(r)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--clips", action="store_true", help="make the clips only")
    ap.add_argument("--dry", action="store_true", help="two runs: 1080p tiles and stack at 2 tiles")
    ap.add_argument("--only", default="", help="comma-separated run names")
    ap.add_argument("--report", default="", help="score a results file against RUN.md's criterion")
    a = ap.parse_args()
    if a.report:
        report(a.report)
        return
    make_clips()
    if a.clips:
        return
    runs = matrix()
    if a.dry:
        runs = [r for r in runs if r[0] in ("1080h264-tiles-n2", "1080h264-stack-n2", "4khevc10-tiles-same")]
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
