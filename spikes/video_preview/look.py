#!/usr/bin/env python
"""S17 frame sheets on the owner's clips (H-56). For each clip in FOLDER: one PNG in OUTDIR
(numbered 01.png, 02.png ... in name order; the first frame, then 8 frames spread over the clip,
each decoded exactly at its point, colours through the stream's own matrix) for the owner to look
at. Printed: AGGREGATE ONLY, per codec / size class - the clip count, the colour tags, B's colour
difference to the ffmpeg program with swscale's default matrix and with the stream's, how many of
the 8 keyframe-preview frames differ, and the exact preview's time. Never a file name or a path
(D-096, the owner's privacy rule). Clips are only read.

  python -I spikes/video_preview/look.py ~/tmp/blik_test/VIDEOS ~/tmp/blik_test/h56/sheets
"""
import json
import statistics
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

SPIKE = Path(__file__).resolve().parent
sys.path.insert(0, str(SPIKE))
from survey import BIN, probe  # noqa: E402


def call(*args):
    r = subprocess.run([str(BIN), *map(str, args)], capture_output=True, text=True, timeout=300)
    return json.loads(r.stdout) if r.returncode == 0 else None


def spread(vals, fmt="{:.0f}", worst=max):
    ok = [v for v in vals if v is not None]
    if not ok:
        return "all failed"
    tail = f", failed {len(vals) - len(ok)}" if len(ok) < len(vals) else ""
    return f"median {fmt.format(statistics.median(ok))} {worst.__name__} {fmt.format(worst(ok))}{tail}"


def main():
    folder, out = Path(sys.argv[1]).expanduser(), Path(sys.argv[2]).expanduser()
    out.mkdir(parents=True, exist_ok=True)
    files = sorted(p for p in folder.iterdir() if p.is_file())
    rows = defaultdict(lambda: defaultdict(list))
    tags = defaultdict(Counter)
    sheets, unreadable = 0, 0
    for i, f in enumerate(files, 1):
        p = probe(f)
        if not p:
            unreadable += 1
            continue
        cls = p[0]
        if call("sheet", f, out / f"{i:02}.png", "exact"):
            sheets += 1
        d = call("diff", f)
        kf = call("preview", f, 8, 256)
        ex = call("preview-exact", f, 8, 256)
        r = rows[cls]
        r["mad default"].append(d and d["mad_default"])
        r["mad stream"].append(d and d["mad_stream"])
        r["keyframe distinct"].append(kf and kf["distinct"])
        r["exact ms"].append(ex and ex["internal_ms"])
        tags[cls][f"{d['space']} {d['range']}" if d else "?"] += 1
    print(f"s17 look: {sheets} sheets written, {unreadable} not a video")
    for cls in sorted(rows):
        r = rows[cls]
        print(f"  {cls}: {len(r['exact ms'])} clip(s); tags " + ", ".join(f"{t} x{n}" for t, n in tags[cls].items()))
        print(f"    colour diff to ffmpeg, swscale default  {spread(r['mad default'], '{:.1f}')}")
        print(f"    colour diff to ffmpeg, stream's matrix  {spread(r['mad stream'], '{:.1f}')}")
        print(f"    keyframe preview, distinct of 8         {spread(r['keyframe distinct'], worst=min)}")
        print(f"    exact preview 8 (threads), ms           {spread(r['exact ms'])}")


if __name__ == "__main__":
    main()
