#!/usr/bin/env python
"""S17 on the owner's clips (H-55): paths A and B over one folder, AGGREGATE OUTPUT ONLY - per
codec / size class the count and the median / max times; never a file name or a path (D-096, the
owner's privacy rule). Read-only: every file is only opened by ffprobe / ffmpeg / the spike binary.

  python -I spikes/video_preview/survey.py ~/tmp/blik_test/VIDEOS
"""
import json
import statistics
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

SPIKE = Path(__file__).resolve().parent
BIN = SPIKE / "target" / "release" / "video-preview"
RUNS = 3


def probe(f):
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                        "stream=codec_name,height,pix_fmt:stream_side_data=rotation", "-of", "json", str(f)],
                       capture_output=True, text=True, timeout=60)
    s = (json.loads(r.stdout or "{}").get("streams") or [None])[0]
    if not s:
        return None
    bits = "10-bit" if "10" in (s.get("pix_fmt") or "") else "8-bit"
    rot = any(d.get("rotation") for d in s.get("side_data_list", []))
    return f"{s.get('codec_name', '?')} {s.get('height', '?')}p {bits}", rot


def timed(argv, internal):
    t = time.perf_counter()
    r = subprocess.run(argv, capture_output=True, text=True, timeout=120)
    wall = (time.perf_counter() - t) * 1000
    if r.returncode != 0:
        return None
    if internal:
        return json.loads(r.stdout)["internal_ms"]
    return wall


def main():
    folder = Path(sys.argv[1]).expanduser()
    files = sorted(p for p in folder.iterdir() if p.is_file())
    times = defaultdict(lambda: defaultdict(list))
    counts, rotated, unreadable = defaultdict(int), 0, 0
    for f in files:
        p = probe(f)
        if not p:
            unreadable += 1
            continue
        cls, rot = p
        counts[cls] += 1
        rotated += rot
        cases = {
            "B first fit": ([str(BIN), "first", str(f), "3440", "1416"], True),
            "B preview 8": ([str(BIN), "preview", str(f), "8", "256"], True),
            "A first fit": (["ffmpeg", "-v", "error", "-nostdin", "-i", str(f), "-frames:v", "1", "-vf",
                             "scale=3440:1416:force_original_aspect_ratio=decrease", "-f", "rawvideo",
                             "-pix_fmt", "rgba", "-y", "/dev/null"], False),
            "A preview 8": ([str(BIN), "hook-preview", str(f), "8", "256"], True),
        }
        for name, (argv, internal) in cases.items():
            vals = [v for v in (timed(argv, internal) for _ in range(RUNS)) if v is not None]
            times[cls][name].append(statistics.median(vals) if vals else None)
    print(f"s17 survey: {sum(counts.values())} clips read, {unreadable} not a video, {rotated} with a rotation")
    for cls in sorted(counts):
        print(f"  {cls}: {counts[cls]} clip(s)")
        for name, vals in times[cls].items():
            ok = [v for v in vals if v is not None]
            failed = len(vals) - len(ok)
            if ok:
                print(f"    {name:12} median {statistics.median(ok):7.0f} ms  max {max(ok):7.0f} ms"
                      + (f"  failed {failed}" if failed else ""))
            else:
                print(f"    {name:12} all {failed} failed")


if __name__ == "__main__":
    main()
