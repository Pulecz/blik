#!/usr/bin/env python
"""Spike S29c driver (RUN.md, T-240, D-291, D-292): S29b's barrier (spikes/clip_barrier, copied
here as the start) with the drops at a resume chased, inside bench_kit's private headless sway (never
the owner's screen). Uses S29's clips (spikes/clip_lockstep/run.py --clips) plus its own 4K SDR
ladder (`--clips` here), runs the spike binary over RUN.md's matrix, reads its JSON lines and scores
them against RUN.md's criterion; `--report` prints the verdict from the summed per-op marks.

usage (from blik's root, after `cargo build --release --offline` in spikes/clip_resume):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_resume/run.py --clips
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_resume/run.py --dry
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_resume/run.py [--only NAME,...]
    python -I spikes/clip_resume/run.py --report spikes/clip_resume/results/DATE-s29c.json
Writes results/<date>-<tag>.json (one object per run) and prints one line per run.
"""

import argparse
import datetime
import itertools
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "clip_resume" / "target" / "release" / "blik-clip-resume-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s29c"
S29_CLIPS = ROOT / "bench" / "scratch" / "s29" / "clips"
OWN_CLIPS = SCRATCH / "clips"
RESULTS = ROOT / "spikes" / "clip_resume" / "results"
TICK = os.sysconf("SC_CLK_TCK")
sys.path.insert(0, str(ROOT / "bench"))
from mpv_ipc import Proc, cpu_ticks

# the source and five CRFs per format; the source near lossless (the noise makes lossless huge)
CRFS = {"src": None, "c18": 18, "c23": 23, "c28": 28, "c33": 33, "c38": 38}
FORMATS = {
    "1080h264": {"size": (1920, 1080), "fps": 60, "src_crf": 15, "dir": S29_CLIPS,
                 "enc": ["-c:v", "libx264", "-preset", "fast", "-pix_fmt", "yuv420p"]},
    # S29c's own: S29's 4K picture and bars as an 8-bit BT.709 SDR HEVC ladder (D-292: SDR on vaapi)
    "4khevc8": {"size": (3840, 2160), "fps": 24, "src_crf": 8, "dir": OWN_CLIPS,
                "enc": ["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
                        "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709",
                        "-x265-params", "log-level=error:colorprim=bt709:transfer=bt709:colormatrix=bt709"]},
    "4khevc10": {"size": (3840, 2160), "fps": 24, "src_crf": 8, "dir": S29_CLIPS,
                 "enc": ["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le",
                         "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc",
                         "-x265-params", ("log-level=error:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:"
                                          "master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)"
                                          "L(10000000,1):max-cll=1000,400")]},
}


def bars_filter(w, h):
    """S29's picture (spikes/clip_lockstep/run.py): a moving test picture with noise, then a black band
    on top holding the frame number: block 0 white, blocks 1-12 the bits (lowest first), block 13 black."""
    f = ["noise=alls=4:allf=t", "scroll=h=0.003",
         "drawbox=x=0:y=0:w=iw:h=ih/12:color=black:t=fill",
         "drawbox=x=0:y=0:w=iw/14+2:h=ih/12:color=white:t=fill"]
    for b in range(12):
        f.append(f"drawbox=x=iw*{b + 1}/14:y=0:w=iw/14+2:h=ih/12:color=white:t=fill"
                 f":enable='eq(mod(floor(n/{2 ** b}),2),1)'")
    return ",".join(f)


def make_clips():
    """The 4K SDR ladder, S29's way (each CRF encoded from testsrc2 with the same filter chain)."""
    spec = FORMATS["4khevc8"]
    OWN_CLIPS.mkdir(parents=True, exist_ok=True)
    w, h = spec["size"]
    for name, crf in CRFS.items():
        out = OWN_CLIPS / f"4khevc8-{name}.mkv"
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


def run_one(rig, name, way, fmt, n, read, same=False, opts=(), hwdec="auto-safe", gpu=False, resume="all"):
    spec = FORMATS[fmt]
    names = ["src", "src"] if same else list(CRFS)[:n]
    clips = [str(spec["dir"] / f"{fmt}-{c}.mkv") for c in names]
    out = SCRATCH / "runs" / f"{name}.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.unlink(missing_ok=True)
    w, h = spec["size"]
    if way == "stack":
        # the stack's refusal (if any) is in mpv's own log
        opts = (*opts, f"log-file={SCRATCH / 'runs' / (name + '.mpv.log')}")
    extra = [x for kv in opts for x in ("--opt", kv)]
    argv = [str(SPIKE), *extra, "--way", way, "--read", read, "--resume", resume, "--hwdec", hwdec,
            "--fps", str(spec["fps"]),
            "--vsize", f"{w}x{h}", "--out", str(out), *(["--stack-gpu"] if gpu is not False else []),
            *(["--gpu-pre", gpu] if gpu else []), *clips]
    env = rig.env_for("s29c", fresh=False)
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
           "hwdec_opt": hwdec, "gpu": gpu, "resume": resume, "exit": p.proc.returncode,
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
    # S29c: each mark holds three counters per core (the VO's drops, the late frames, the decoder's drops)
    marks = {"drops": [], "delayed": [], "dec": []}
    for x in lines:
        if x.get("summary"):
            r["summary"] = x
            for k, ck in (("drops", "drops"), ("delayed", "delayed"), ("dec", "decoder_drops")):
                marks[k].append([c[ck] for c in x["cores"]])
            continue
        if "drops_at" in x:
            for k in marks:
                marks[k].append(x[k])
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
    for k, series in marks.items():
        if len(series) > 1:
            total = list(series[0])
            for prev, cur in itertools.pairwise(series):
                # a rise is new counts; a fall is a restart, after which the new value is all new
                total = [t + (c - p if c >= p else c) for t, p, c in zip(total, prev, cur)]
            r[f"{k}_total"] = total
    return r


# S29c's arms (RUN.md): name -> (mpv options, resume mode)
ARMS = {
    "base": ((), "all"),
    "queue": (("vd-queue-enable=yes",), "all"),  # (a) each core decodes ahead while paused
    "stagger": ((), "stagger"),  # (b) the unpauses spread across one window frame
    "nodrop": (("framedrop=no",), "all"),  # (c) mpv never drops at the VO; a late frame shows late
}
# the shipped configs (D-292): HDR in software, SDR on the hardware decoder
CONFIGS = {"h": ("4khevc10", "no", ("base",)), "s4": ("4khevc8", "auto-safe", tuple(ARMS)),
           "s1": ("1080h264", "auto-safe", ("base",))}


def matrix():
    """(name, way, fmt, n, read, same, opts, hwdec, gpu, resume): every config and arm at 4 and 6 tiles
    with `--read none` (the drops), then each at 6 tiles with `--read bars` (S29b's criteria 1-3)."""
    runs = []
    for read, ns in (("none", (4, 6)), ("bars", (6,))):
        for cfg, (fmt, hwdec, arms) in CONFIGS.items():
            for arm in arms:
                opts, resume = ARMS[arm]
                for n in ns:
                    runs.append((f"{cfg}-{arm}-n{n}-{read}", "tiles", fmt, n, read, False, opts, hwdec, False,
                                 resume))
    return runs


def score(r):
    """The criterion's numbers for one run (RUN.md): None where the run does not judge it."""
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
        s["c1_ok"] = s["c1_paused_max_spread"] == 0 and not s["barriers_unmet"]
        f = r["ref_frames"]
        if "seek4" in f:
            base = f["seek4"]
            want = {f"step+{k}": base + k for k in range(1, 6)} | {f"step-{k}": base + 5 - k for k in range(1, 6)}
            s["c2_steps_wrong"] = [k for k, v in want.items() if f.get(k) != v]
        s["c2_ok"] = "c2_steps_wrong" in s and not s["c2_steps_wrong"]
        play = {k: (v["share1"], v["max"]) for k, v in r["playing"].items()}
        s["c3_playing"] = play
        s["c3_ok"] = bool(play) and all(sh is not None and sh >= 0.95 and mx <= 1 for sh, mx in play.values()) and all(
            w[2] == 0 for w in s["wraps"])
        reads = r["frames"] * r["n"]
        s["invalid_share"] = round(r["invalid_reads"] / reads, 4) if reads else None
    cores = r.get("summary", {}).get("cores", [])
    # summed per rise over the marks at every op and wrap (S29b: the summary alone counts since the last restart)
    s["drops"] = r.get("drops_total")
    s["delayed"] = r.get("delayed_total")
    s["decoder_drops"] = r.get("dec_total")
    s["hwdec"] = sorted({c["hwdec"] for c in cores})
    s["cpu_pct"], s["rss_peak_mib"] = r.get("cpu_pct"), r.get("rss_peak_mib")
    if r.get("exit"):
        s["exit"], s["stderr"] = r["exit"], r.get("stderr")
    return s


def verdict(scores):
    """RUN.md's verdict: each config PASSes with an arm whose `--read none` runs at 4 and 6 tiles show 0
    drops on every core (summed per rise) and whose 6-tile `--read bars` run holds criteria 1-3."""
    by = {s["name"]: s for s in scores}
    lines, ok_all = [], True
    for cfg, (_, _, arms) in CONFIGS.items():
        good = []
        for arm in arms:
            none = [by.get(f"{cfg}-{arm}-n{n}-none", {}) for n in (4, 6)]
            bars = by.get(f"{cfg}-{arm}-n6-bars", {})
            zero = all(x.get("drops") is not None and not any(x["drops"]) for x in none)
            held = all(bars.get(k) for k in ("c1_ok", "c2_ok", "c3_ok"))
            lines.append(f"{cfg} {arm}: drops {[x.get('drops') for x in none]}, delayed "
                         f"{[x.get('delayed') for x in none]}, criteria 1-3 {held}")
            if zero and held:
                good.append(arm)
        ok_all = ok_all and bool(good)
        lines.append(f"{cfg}: {'PASS with ' + ', '.join(good) if good else 'FAIL'}")
    lines.append(f"Verdict: {'PASS' if ok_all else 'FAIL'}")
    return lines


def report(path):
    """Each run of a results file judged again from its raw lines (bench/scratch/s29c/runs), so a
    corrected judge needs no rerun, then scored."""
    scores = []
    for r in json.loads(Path(path).read_text()):
        raw = SCRATCH / "runs" / f"{r['name']}.jsonl"
        if raw.exists() and not r.get("error"):
            r.update(judge(raw, FORMATS[r["fmt"]]["fps"]))
        scores.append(score(r))
        print(json.dumps(scores[-1]))
    print("\n".join(verdict(scores)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--clips", action="store_true", help="make the 4K SDR ladder only")
    ap.add_argument("--dry", action="store_true", help="two runs: s1 base at 4 tiles, none and bars")
    ap.add_argument("--only", default="", help="comma-separated run names")
    ap.add_argument("--report", default="", help="score a results file against RUN.md's criterion")
    a = ap.parse_args()
    if a.report:
        report(a.report)
        return
    if a.clips:
        make_clips()
        return
    if not (S29_CLIPS / "4khevc10-c38.mkv").exists():
        raise SystemExit("no S29 clips: python -I spikes/clip_lockstep/run.py --clips")
    if not (OWN_CLIPS / "4khevc8-c38.mkv").exists():
        raise SystemExit("no 4K SDR ladder: python -I spikes/clip_resume/run.py --clips")
    runs = matrix()
    if a.dry:
        runs = [r for r in runs if r[0] in ("s1-base-n4-none", "s1-base-n6-bars")]
    if a.only:
        want = set(a.only.split(","))
        runs = [r for r in runs if r[0] in want]
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig
    rig = kit_rig.Rig("s29c", SCRATCH / "rig")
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
    tag = "dry" if a.dry else ("only" if a.only else "s29c")
    dest = RESULTS / f"{datetime.date.today().isoformat()}-{tag}.json"
    dest.write_text(json.dumps(results, indent=1) + "\n")
    print(f"wrote {dest}")


if __name__ == "__main__":
    main()
