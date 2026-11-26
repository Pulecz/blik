#!/usr/bin/env python
"""T-401 (B-91): blik's HDR frame against mpv's two renderers, on bench_kit's headless rig.

blik plays videos through libmpv's render API, which draws with mpv's gl_video renderer (`--vo=gpu`), not
gpu-next (D-179, D-306). S22 measured its HDR mean level 55 against gpu-next's 94 on a synthetic clip. This
puts each player fullscreen on the rig, paused on one frame, grabs the screen with grim, and compares the
video's middle (clear of mpv's OSC and blik's plate):
- the mean level of each channel;
- against mpv `--vo=gpu-next` and `--vo=gpu`: each channel's mean absolute difference, and the median and
  p95 of each pixel's largest channel difference.
Then each gl_video setting closest to gpu-next's look, one at a time, in blik through its own mpv folder and
profile (`--mpv-config`, `--mpv-profile`); each run reads the setting back over blik's socket, so a profile
that did not apply cannot pass for a result.

usage: python -I bench/hdr-look.py [--blik /usr/bin/blik] [--only CLIP,...] [--variants NAME,...] [--json OUT]
(blik's default is `hable` since 0.6.132, D-384; `bt2390` is gl_video's own default, blik's before it)
Clips: S22's synthetic PQ clip (testsrc2 tagged HDR10, its top codes near PQ's 10000 nits), the two CC0
HLG clips of public-videos-1, and an SDR control (S22's H.264 2160p30), which all three should show alike.
"""

import argparse
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SCRATCH = ROOT / "bench" / "scratch" / "hdr-look"
S22 = ROOT / "bench" / "scratch" / "s22" / "clips"
sys.path.insert(0, str(ROOT / "bench"))
sys.path.insert(0, str(ROOT / "scripts"))
import bench_sets  # noqa: E402
from mpv_ipc import Ipc, Proc, wait_for  # noqa: E402

AT = 10.0  # S22's frame: 10 s in, moved to the middle of the frame shown there (`mid_frame`)
CLIPS = [
    ("pq-synthetic", None, "hdr10-hevc-2160p30.mkv"),
    ("hlg-crewe-train", "public-videos-1", "v4k-crewe-train-hevc10.mkv"),
    ("hlg-kalem-boat", "public-videos-1", "v4k-kalem-boat-hevc10.mkv"),
    ("sdr-control", None, "h264-2160p30.mkv"),
]
# gl_video's settings nearest gpu-next's look (mpv 0.42's man page: spline and the st2094 curves are gpu-next
# only; gamut modes: auto, clip, desaturate, warn), one at a time and one labelled pair; each value is read
# back over the socket
VARIANTS = [
    ("default", {}),
    ("hable", {"tone-mapping": "hable"}),
    ("bt2390", {"tone-mapping": "bt.2390"}),
    ("mobius", {"tone-mapping": "mobius"}),
    ("reinhard", {"tone-mapping": "reinhard"}),
    ("clip", {"tone-mapping": "clip"}),
    ("peak-no", {"hdr-compute-peak": "no"}),
    ("peak-yes", {"hdr-compute-peak": "yes"}),
    ("bt2390-knee-0.5", {"tone-mapping": "bt.2390", "tone-mapping-param": "0.5"}),
    ("bt2390-knee-2", {"tone-mapping": "bt.2390", "tone-mapping-param": "2.0"}),
    ("target-peak-100", {"target-peak": "100"}),
    ("target-peak-400", {"target-peak": "400"}),
    ("gamut-clip", {"gamut-mapping-mode": "clip"}),
    ("gamut-desaturate", {"gamut-mapping-mode": "desaturate"}),
    # the one pair: the closest curve with the gamut mode gl_video has nearest gpu-next's perceptual one
    ("hable+desaturate", {"tone-mapping": "hable", "gamut-mapping-mode": "desaturate"}),
]


def window_rect(drv, pid):
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    nodes = [tree]
    while nodes:
        n = nodes.pop()
        if n.get("pid") == pid:
            r = n["rect"]
            return r["x"], r["y"], r["width"], r["height"]
        nodes += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def output_rect(drv):
    """The rig's one output: x, y, width, height (a fullscreen window's rect)."""
    out = json.loads(subprocess.run(["swaymsg", "-t", "get_outputs"], env=drv, capture_output=True, text=True,
                                    check=True).stdout)[0]["rect"]
    return out["x"], out["y"], out["width"], out["height"]


def grab(drv, x, y, w, h):
    out = subprocess.run(["grim", "-t", "ppm", "-g", f"{x},{y} {w}x{h}", "-"], env=drv, capture_output=True,
                         check=True).stdout
    return out.split(b"\n", 3)[3]


def middle(rect, aspect):
    """The video's middle: the fitted video, its central 60 % wide and 20 .. 70 % down (OSC and plate below)."""
    x, y, w, h = rect
    vw, vh = (w, w / aspect) if w / h < aspect else (h * aspect, h)
    vx, vy = x + (w - vw) / 2, y + (h - vh) / 2
    return int(vx + 0.2 * vw), int(vy + 0.2 * vh), int(0.6 * vw), int(0.5 * vh)


def still(drv, box, timeout=6.0):
    """The first grab equal to the one before (a paused frame drawn), or None."""
    end = time.monotonic() + timeout
    prev = grab(drv, *box)
    while time.monotonic() < end:
        time.sleep(0.15)  # poll: two grabs apart, the compare is the wait
        cur = grab(drv, *box)
        if cur == prev:
            return cur
        prev = cur
    return None


def levels(px, step=7):
    n = len(px) // 3
    return [statistics.fmean(px[3 * i + c] for i in range(0, n, step)) for c in range(3)]


def versus(a, b, step=7):
    if len(a) != len(b):  # two boxes of different sizes compare rows of different widths
        raise ValueError(f"grabs of {len(a)} and {len(b)} bytes")
    n = len(a) // 3
    idx = range(0, n, step)
    mad = [statistics.fmean(abs(a[3 * i + c] - b[3 * i + c]) for i in idx) for c in range(3)]
    worst = sorted(max(abs(a[3 * i + c] - b[3 * i + c]) for c in range(3)) for i in idx)
    return {"mad": [round(v, 1) for v in mad], "median": worst[len(worst) // 2],
            "p95": worst[int(0.95 * (len(worst) - 1))]}


def seek_done(ipc, t0, timeout=15):
    """The seek's frame decoded (run 3 of B-91 grabbed the frame before the seek on a 4K HEVC clip, still for
    two grabs 150 ms apart while the decoder caught up): mpv's `playback-restart` after `t0`, or `seeking`
    true then false (blik sends that pair for every seek, T-188; mpv coalesces it away on a fast seek and
    blik's socket has no `playback-restart`)."""
    def hit():
        with ipc.lock:
            ev = [m for t, m in ipc.timed if t >= t0]
        if any(m.get("event") == "playback-restart" for m in ev):
            return True
        seeking = [m.get("data") for m in ev if m.get("event") == "property-change" and m.get("name") == "seeking"]
        return True in seeking and False in seeking[seeking.index(True) + 1:]
    return wait_for(hit, timeout)


def same(got, want):
    """A read-back value against the profile's text: mpv answers a flag choice as a JSON bool and a number
    as a number."""
    if isinstance(got, bool):
        return want == ("yes" if got else "no")
    if isinstance(got, (int, float)):
        return got == float(want)
    return str(got) == want


def mid_frame(rate):
    """The middle of the frame shown at AT: a seek to a frame's start lands on it or the one before, by rounding
    (B-91's runs 4 and 5 grabbed neighbours at 10.0 s of a 30 fps clip)."""
    return (round(AT * rate) + 0.5) / rate


def shoot(rig, name, argv, sock, aspect, at_s, readback=()):
    """Start a player, fullscreen and paused on `at_s`, and grab the video's middle; its read-back values."""
    env = rig.env_for(f"hdr-{name}", fresh=True)
    drv = rig.driver_env()
    sock.unlink(missing_ok=True)
    p = Proc([*argv, f"--input-ipc-server={sock}"], env, cwd=SCRATCH)
    try:
        if not wait_for(lambda: sock.exists(), 15):
            return None, {"error": "no socket", "out": p.out[-5:]}
        ipc = Ipc(sock, timeout=15)
        wait_for(lambda: ipc.get("duration"), 20)
        ipc.cmd("set_property", "pause", True)
        ipc.cmd("set_property", "fullscreen", True)
        # the fullscreen rect, not the tiled window before it (B-91's first runs grabbed either, so two grabs
        # of different boxes were compared)
        full = output_rect(drv)
        rect = wait_for(lambda: window_rect(drv, p.proc.pid) == full and full, 10)
        ipc.cmd("observe_property", 1, "seeking")
        t0 = time.monotonic()
        ipc.cmd("seek", at_s, "absolute+exact")
        done = seek_done(ipc, t0)
        at = wait_for(lambda: (t := ipc.get("time-pos")) is not None and abs(t - at_s) < 0.05 and t, 15)
        if not done or not at or not rect:
            return None, {"error": "no frame at AT", "seek done": done, "time-pos": at, "rect": rect,
                          "out": p.out[-5:]}
        px = still(drv, middle(rect, aspect))
        back = {k: ipc.get(k) for k in readback}
        ipc.close()
        return px, {"rect": rect, "time-pos": round(at, 3), **back}
    finally:
        p.stop()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--blik", default="/usr/bin/blik")
    ap.add_argument("--only", default="")
    ap.add_argument("--variants", default="", help="blik's variants by name (default: all)")
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    only = {x for x in a.only.split(",") if x}
    SCRATCH.mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    cfgdir = SCRATCH / "blik-config"
    cfgdir.mkdir(exist_ok=True)
    cfg = cfgdir / "config.toml"
    cfg.write_text('[ui]\nchrome = "minimal"\n\n[perf]\nrenderer = "glow"\n\n[video]\nat_end = "stay"\n')
    mpvdir = SCRATCH / "mpv"
    mpvdir.mkdir(exist_ok=True)
    (mpvdir / "mpv.conf").write_text("".join(
        f"[{name}]\n" + "".join(f"{k}={v}\n" for k, v in opts.items()) + "\n" for name, opts in VARIANTS if opts))
    rig = kit_rig.Rig("blik-hdr-look", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    sock = SCRATCH / "p.sock"
    results = []
    try:
        for label, set_name, file in CLIPS:
            if only and label not in only:
                continue
            if set_name:
                clip = bench_sets.stage(set_name, SCRATCH / "sets", [file]) / file
            else:
                clip = S22 / file
            probe = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                                    "stream=width,height,r_frame_rate", "-of", "csv=p=0", str(clip)],
                                   capture_output=True, text=True, check=True).stdout.strip().split(",")
            aspect = int(probe[0]) / int(probe[1])
            num, den = probe[2].split("/")
            at_s = mid_frame(int(num) / int(den))
            mpv = ["mpv", "--no-config", "--keep-open=yes", "--osc=no", "--osd-level=0", "--pause"]
            ref = {}
            for vo in ("gpu-next", "gpu"):
                px, info = shoot(rig, f"{label}-{vo}", [*mpv, f"--vo={vo}", str(clip)], sock, aspect, at_s)
                ref[vo] = px
                results.append({"clip": label, "player": f"mpv {vo}", "info": info,
                                "levels": px and [round(v, 1) for v in levels(px)]})
                print(f"{label}: mpv {vo}: levels {results[-1]['levels']} {info.get('error', '')}", flush=True)
            # SDR: the default and hable (a curve proposed as blik's default must leave SDR as it is)
            variants = VARIANTS if label != "sdr-control" else VARIANTS[:2]
            if a.variants:
                variants = [v for v in variants if v[0] in a.variants.split(",")]
            for name, opts in variants:
                argv = [a.blik, "--config", str(cfg), f"--mpv-config={mpvdir}"]
                if opts:
                    argv.append(f"--mpv-profile={name}")
                px, info = shoot(rig, f"{label}-blik-{name}", [*argv, str(clip)], sock, aspect, at_s,
                                 readback=("tone-mapping", "hdr-compute-peak", "tone-mapping-param",
                                           "target-peak", "gamut-mapping-mode", "current-vo"))
                applied = all(same(info.get(k), v) for k, v in opts.items()) if px else False
                row = {"clip": label, "player": f"blik {name}", "info": info, "applied": applied or not opts,
                       "levels": px and [round(v, 1) for v in levels(px)]}
                for vo, r in ref.items():
                    if px and r:
                        row[f"vs {vo}"] = versus(px, r)
                results.append(row)
                vs = row.get("vs gpu-next", {})
                print(f"{label}: blik {name}: levels {row['levels']} applied {row['applied']} vs gpu-next mad "
                      f"{vs.get('mad')} median {vs.get('median')} p95 {vs.get('p95')}; vs gpu "
                      f"{row.get('vs gpu', {}).get('median')} {info.get('error', '')}", flush=True)
    finally:
        rig.down()
    if a.json:
        a.json.write_text(json.dumps(results, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
