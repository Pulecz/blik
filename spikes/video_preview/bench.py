#!/usr/bin/env python
"""S17 timings through bench_kit's cmdbench: path A (the ffmpeg programs) against path B (libav* in
process), n = 5 round-robin per clip. B's own time (its process start excluded) is the extra metric
`internal_ms`. Results: spikes/video_preview/results/*.csv + manifests.

  python -I spikes/video_preview/bench.py [corpus] [names...] [--previews]
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT.parent / "bench_kit"))
import bench_kit  # noqa: E402
from bench_kit import cmdbench  # noqa: E402

# 0.2.9: the disturbance monitor survives processes that fail within milliseconds (trunc-nomoov).
bench_kit.require("0.2.9")

SPIKE = Path(__file__).resolve().parent
BIN = SPIKE / "target" / "release" / "video-preview"
CORPUS = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "bench" / "scratch" / "s17" / "corpus"
OUT = SPIKE / "results"
RUNS = 5
FIT = (3440, 1416)


def internal(c, work, corpus):
    f = work / "stats.json"
    if not f.exists():
        return True, "", {}
    d = json.loads(f.read_text())
    extra = {"internal_ms": (round(d["internal_ms"], 2), "ms")}
    if "decode_ms" in d:
        extra["decode_ms"] = (round(d["decode_ms"], 2), "ms")
    if "distinct" in d:
        extra["distinct"] = (d["distinct"], "frames")
    if d.get("failed"):
        return False, f"{d['failed']} clips failed", extra
    return True, "", extra


def b(*args):
    return lambda w, c: [str(BIN), *[a(c) if callable(a) else str(a) for a in args], "--stats", str(w / "stats.json")]


clip = lambda c: str(Path(c) / "clip.mp4")  # noqa: E731


def a_first(px_w, px_h):
    return lambda w, c: ["ffmpeg", "-v", "error", "-nostdin", "-i", clip(c), "-frames:v", "1", "-vf",
                         f"scale={px_w}:{px_h}:force_original_aspect_ratio=decrease", "-f", "rawvideo",
                         "-pix_fmt", "rgba", "-y", str(w / "f.raw")]


def clip_contenders():
    return [
        cmdbench.Contender("A-first-fit", a_first(*FIT), "ffmpeg 9.0.2", internal),
        cmdbench.Contender("B-first-fit", b("first", clip, *FIT), "ffmpeg-next 9.0.0", internal),
        cmdbench.Contender("A-first-256", a_first(256, 256), "ffmpeg 9.0.2", internal),
        cmdbench.Contender("B-first-256", b("first", clip, 256, 256), "ffmpeg-next 9.0.0", internal),
        cmdbench.Contender("A-preview8", b("hook-preview", clip, 8, 256), "ffmpeg 9.0.2", internal),
        cmdbench.Contender("B-preview8", b("preview", clip, 8, 256), "ffmpeg-next 9.0.0", internal),
    ]


def preview_contenders():
    """`--previews` (the frame sheets, H-56): B's keyframe preview repeats frames on a long-GOP clip;
    B exact decodes on to each point, as A's `-ss` does. The CSVs go to results/previews/."""
    return [
        cmdbench.Contender("A-preview8", b("hook-preview", clip, 8, 256), "ffmpeg 9.0.2", internal),
        cmdbench.Contender("B-preview8", b("preview", clip, 8, 256), "ffmpeg-next 9.0.0", internal),
        cmdbench.Contender("B-preview8-exact", b("preview-exact", clip, 8, 256), "ffmpeg-next 9.0.0", internal),
    ]


def main():
    previews = "--previews" in sys.argv
    out = OUT / "previews" if previews else OUT
    out.mkdir(parents=True, exist_ok=True)
    only = {a for a in sys.argv[2:] if not a.startswith("--")}  # optional: the corpus names to (re)run
    for d in sorted(p for p in CORPUS.iterdir() if p.is_dir() and p.name != "grid"):
        if only and d.name not in only:
            continue
        runs = 2 if d.name.startswith("trunc") else RUNS
        contenders = preview_contenders() if previews else clip_contenders()
        cmdbench.run(contenders, d, d.name, runs, out / f"{d.name}.csv", ROOT, project="blik")
    if previews or (only and "grid-50" not in only):
        return
    grid = [cmdbench.Contender("A-grid-6", b("hook-grid", lambda c: c, 6, 256), "ffmpeg 9.0.2", internal),
            cmdbench.Contender("B-grid-6", b("grid", lambda c: c, 6, 256), "ffmpeg-next 9.0.0", internal)]
    cmdbench.run(grid, CORPUS / "grid", "grid-50", RUNS, OUT / "grid-50.csv", ROOT, project="blik")


if __name__ == "__main__":
    main()
