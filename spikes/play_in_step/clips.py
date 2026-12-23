#!/usr/bin/env python
"""S38 (T-530): made copies of one video in other rates, sizes and codecs, two of them an hour long.

One minute is encoded, then looped by stream copy, so an hour costs a minute of work. The keyframe distance is
10 s, what x264 and x265 make by default at 25 frames a second: the slow case for an exact jump. 3 GB in all at most.
Run: python -I spikes/play_in_step/clips.py [FOLDER]   (default bench/scratch/play-in-step, git-ignored)
"""
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

AGAIN = "--again" in sys.argv  # make them all again
sys.argv = [a for a in sys.argv if a != "--again"]
ROOT = Path(__file__).resolve().parents[2]
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "bench" / "scratch" / "play-in-step"

VAAPI = ["-vaapi_device", "/dev/dri/renderD128"]
UP = ["-vf", "noise=alls=6:allf=t,format=nv12,hwupload"]
# name, size, rate, encoder with its options, minutes
CLIPS = [
    ("ref-1080p25-h264", "1920x1080", "25", ["-c:v", "libx264", "-preset", "veryfast", "-b:v", "1500k", "-g", "250"], 60),
    ("c-2160p25-hevc", "3840x2160", "25", ["-c:v", "hevc_vaapi", "-b:v", "3M", "-g", "250"], 60),
    ("c-1080p50-h264", "1920x1080", "50", ["-c:v", "libx264", "-preset", "veryfast", "-b:v", "2M", "-g", "500"], 10),
    ("c-720p25-av1", "1280x720", "25", ["-c:v", "libsvtav1", "-preset", "10", "-b:v", "1M", "-g", "250"], 10),
    ("c-1080p2997-h264", "1920x1080", "30000/1001",
     ["-c:v", "libx264", "-preset", "veryfast", "-b:v", "2M", "-g", "300"], 10),
    ("c-1080p30-hevc", "1920x1080", "30", ["-c:v", "hevc_vaapi", "-b:v", "2M", "-g", "300"], 10),
]


def make(row):
    name, size, rate, enc, minutes = row
    done = OUT / f"{name}.mkv"
    if done.exists() and not AGAIN:
        return f"{name}: there, {done.stat().st_size >> 20} MB"
    one, part = OUT / f"{name}.minute.mkv", OUT / f"{name}.part.mkv"
    hw = "vaapi" in " ".join(enc)
    src = ["-f", "lavfi", "-i", f"testsrc2=size={size}:rate={rate}:duration=60"]
    vf = UP if hw else ["-vf", "noise=alls=6:allf=t,format=yuv420p"]
    subprocess.run(["ffmpeg", "-v", "error", "-y", *(VAAPI if hw else []), *src, *vf, *enc, str(one)],
                   check=True, stdin=subprocess.DEVNULL)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-stream_loop", str(minutes - 1), "-i", str(one), "-c", "copy",
                    str(part)], check=True, stdin=subprocess.DEVNULL)
    os.replace(part, done)
    return f"{name}: {done.stat().st_size >> 20} MB"


def uneven():
    """Uneven frame times: every fifth frame of a 25 fps clip left out, its time kept (`-fps_mode passthrough`)."""
    done = OUT / "c-1080-vfr-h264.mkv"
    if done.exists() and not AGAIN:
        return "vfr: there"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=1920x1080:rate=25:duration=300",
                    "-vf", "select='mod(n\\,5)',format=yuv420p", "-fps_mode", "passthrough", "-c:v", "libx264", "-preset",
                    "veryfast", "-b:v", "2M", "-g", "250", str(done)], check=True, stdin=subprocess.DEVNULL)
    return f"vfr: {done.stat().st_size >> 20} MB"


OUT.mkdir(parents=True, exist_ok=True)
with ThreadPoolExecutor(2) as pool:
    jobs = [pool.submit(make, row) for row in CLIPS] + [pool.submit(uneven)]
    for job in jobs:
        print(job.result(), flush=True)
print(f"{sum(f.stat().st_size for f in OUT.iterdir()) >> 20} MB in {OUT}")
