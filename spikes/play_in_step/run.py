#!/usr/bin/env python
"""S38 (T-530): how fast and how exactly several mpv jump to one moment, and how they drift. RUN.md has the criterion."""
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CLIPS = ROOT / "bench" / "scratch" / "play-in-step"
SCRATCH = ROOT / "bench" / "scratch" / "s38"
if "S38_CAPPED" not in os.environ:  # the whole trial under one memory cap, its players included
    os.environ["S38_CAPPED"] = "1"
    os.execvp("systemd-run", ["systemd-run", "--user", "--scope", "--quiet", "-p", "MemoryMax=8G", "-p", "MemorySwapMax=0",
                              sys.executable, "-I", *sys.argv])
sys.path.insert(0, str(ROOT / "bench"))
sys.path.insert(0, str(ROOT.parent / "bench_kit"))
from mpv_ipc import Ipc, Proc, wait_for  # noqa: E402
from bench_kit import rig as kit_rig  # noqa: E402

REF = "ref-1080p25-h264"
SETS = {
    "two (1080p25, 4K HEVC)": [REF, "c-2160p25-hevc"],
    "two (1080p25, uneven times)": [REF, "c-1080-vfr-h264"],
    "six (all kinds)": [REF, "c-2160p25-hevc", "c-1080p50-h264", "c-720p25-av1", "c-1080p2997-h264", "c-1080p30-hevc"],
    "six times 4K HEVC": ["c-2160p25-hevc"] * 6,
}
# moments inside every clip of a set (the short ones hold 5 and 10 minutes), keyframes every 10 s; two just before one
SHORT = [12.0, 299.0, 47.36, 109.88, 201.5, 7.13, 259.88, 150.04]
LONG = [1812.0, 3599.0, 47.36, 2409.88, 201.5, 3007.13, 1259.88, 950.04]


def rate(name):
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=avg_frame_rate", "-of",
                          "default=nk=1:nw=1", str(CLIPS / f"{name}.mkv")], check=True, capture_output=True, text=True).stdout
    a, b = out.strip().split("/")
    return int(a) / int(b)


def start(rig, names):
    env = rig.env_for("s38", fresh=False)
    players = []
    for i, name in enumerate(names):
        sock = SCRATCH / f"p{i}.sock"
        sock.unlink(missing_ok=True)
        p = Proc(["mpv", "--no-config", "--vo=gpu-next", "--hwdec=auto-safe", "--pause", "--keep-open=yes", "--no-audio",
                  "--osc=no", "--geometry=640x360", f"--input-ipc-server={sock}", str(CLIPS / f"{name}.mkv")], env)
        players.append((p, Ipc(sock)))
    for _p, ip in players:
        if not wait_for(lambda ip=ip: ip.get("time-pos") is not None and ip.get("vo-configured"), 20):
            raise RuntimeError("a player did not start")
    return players


def jump(players, targets, how):
    """The ms until each player shows its target's frame, and where it is then."""
    t0 = time.monotonic()
    for (_p, ip), at in zip(players, targets, strict=True):
        ip.s.sendall(json.dumps({"command": ["seek", f"{at:.6f}", f"absolute+{how}"]}).encode() + b"\n")
    ms = []
    for _p, ip in players:
        there = ip.event_after(t0, "playback-restart", 30)
        ms.append(round((there - t0) * 1000) if there else None)
    return ms, [ip.get("time-pos") for _p, ip in players]


def jumps(name, players, rates, vfr):
    slow = 0.5 / min(rates)
    took, keys, worst = [], [], 0.0
    for at in LONG if len({*SETS[name]} - {REF, "c-2160p25-hevc"}) == 0 else SHORT:
        nearest = [at if v else round(at * r) / r for r, v in zip(rates, vfr, strict=True)]
        ms, pos = jump(players, nearest, "keyframes")
        keys.append(max(ms))
        jump(players, [0.0] * len(players), "exact")
        ms, pos = jump(players, nearest, "exact")
        took.append(max(ms))
        off = [abs(p - at) for p in pos]
        worst = max(worst, *off)
    ok1, ok3 = worst <= slow + 0.0015, max(took) <= 1500
    print(f"  jumps: exact {sorted(took)} ms, keyframe {sorted(keys)} ms; furthest from the moment {worst * 1000:.1f} ms, "
          f"allowed {slow * 1000:.1f}: place {'PASS' if ok1 else 'FAIL'}, time {'PASS' if ok3 else 'FAIL'}", flush=True)


def play(players, rates, secs=60):
    slow = 0.5 / min(rates)
    jump(players, [60.0] * len(players), "exact")
    for _p, ip in players:
        ip.s.sendall(b'{"command":["set_property","pause",false]}\n')
    t0 = time.monotonic()
    reads = [[] for _ in players]
    while time.monotonic() - t0 < secs:
        for r, (_p, ip) in zip(reads, players, strict=True):
            a = time.monotonic()
            pos = ip.get("time-pos")
            b = time.monotonic()
            if pos is not None and b - a < 0.02:
                r.append(((a + b) / 2 - t0, pos - (a + b) / 2 + t0))
        time.sleep(0.15)
    drops = [(ip.get("frame-drop-count"), ip.get("decoder-frame-drop-count"), ip.get("hwdec-current")) for _p, ip in players]
    def level(lo, hi):
        # the mean of a player's position minus the clock; half a frame of its own rate more, for the frame it stands on
        return [statistics.fmean(d for t, d in r if lo <= t < hi) + 0.5 / f for r, f in zip(reads, rates, strict=True)]
    for lo, hi in ((1, 6), (secs - 6, secs)):
        lv = level(lo, hi)
        print(f"  play {lo}-{hi} s: apart {(max(lv) - min(lv)) * 1000:.1f} ms, each against the first "
              f"{[round((x - lv[0]) * 1000, 1) for x in lv]} ms; allowed {slow * 1000:.1f}: "
              f"{'PASS' if max(lv) - min(lv) <= slow else 'FAIL'}", flush=True)
    print(f"  drops (shown, decoded), decoder: {drops}", flush=True)


SCRATCH.mkdir(parents=True, exist_ok=True)
only = sys.argv[1:]
rig = kit_rig.Rig("blik-s38", SCRATCH / "rig", force=True)
rig.up(gui=True)
try:
    for name, names in SETS.items():
        if only and not any(o in name for o in only):
            continue
        rates = [rate(n) for n in names]
        print(f"{name}: rates {[round(r, 3) for r in rates]}", flush=True)
        players = start(rig, names)
        try:
            jumps(name, players, rates, ["vfr" in n for n in names])
            play(players, rates, 60 if "all kinds" in name else 20)
        finally:
            for p, ip in players:
                ip.close()
                p.stop()
finally:
    rig.down()

