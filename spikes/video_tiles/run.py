#!/usr/bin/env python
"""Spike S27 driver (RUN.md, D-225): six 1080p clips with sound as six tiles in the spike's one glow
window, against the same clips in six blik windows placed in the same 3 x 2 grid the way a media library organizer places
them today (floating, no border, by pid; a media library organizer internal/mpv/tile.go), optionally six mpv windows too
(reported, not judged), inside bench_kit's
private headless sway with its private PipeWire (never the owner's screen or sound). Every core is read
over its own mpv JSON socket: dropped and delayed frames, hardware decode, audio output; the processes'
CPU from /proc and VRAM from fdinfo (bench_kit's gpumem probe, as bench.py).

usage (from blik's root, ONLY on the owner's word; after `cargo build --release --offline` in
spikes/video_tiles):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/video_tiles/run.py --dry
    python -I ../bench_kit/tools/busy.py -- python -I spikes/video_tiles/run.py [--runs 3] [--secs 30]
        [--players tiles,bliks[,mpv]] [BLIK=/usr/bin/blik]
Prints one `RUN {json}` line per run, writes results/<date>-<tag>.csv and the bar's lines.
"""

import argparse
import csv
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
SPIKE = ROOT / "spikes" / "video_tiles" / "target" / "release" / "blik-video-tiles-spike"
BLIK = Path(os.environ.get("BLIK", "/usr/bin/blik"))
SCRATCH = ROOT / "bench" / "scratch" / "s27"
RESULTS = ROOT / "spikes" / "video_tiles" / "results"
VIDEOS = ROOT / "bench" / "images" / "public-videos-1"
# D-225: six CC0 1080p clips with sound, 59.94 fps, 20 s each. Played as 60 s stream copies (LONG): mpv
# resets its drop counters when a file loops, so a 20 s clip looping inside the 30 s window hid drops
# (the first judged run, 2026-11-06: deltas below 0)
CLIPS = ["vhd-granvia-snow-h264.mp4", "vhd-granvia-snow-hevc10.mkv", "vhd-granvia-snow-av1.mkv",
         "vhd-supertree-night-h264.mp4", "vhd-supertree-night-hevc10.mkv", "vhd-supertree-night-av1.mkv"]
COUNTERS = ("frame-drop-count", "decoder-frame-drop-count", "vo-delayed-frame-count")
LONG = SCRATCH / "clips"


def long_copy(clip):
    """`clip` three times over, stream copied (no encode): 60 s, so no loop falls in a run's window."""
    out = LONG / clip.name
    if not out.exists():
        LONG.mkdir(parents=True, exist_ok=True)
        subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-stream_loop", "2", "-i", str(clip),
                        "-c", "copy", str(out)], stdin=subprocess.DEVNULL, check=True)
    return out
TICK = os.sysconf("SC_CLK_TCK")
LOAD_MAX = 2.0
sys.path.insert(0, str(ROOT / "bench"))
from mpv_ipc import Ipc, Proc, cpu_ticks, wait_for  # noqa: E402


def swaymsg(drv, *args):
    return subprocess.run(["swaymsg", *args], env=drv, stdin=subprocess.DEVNULL, capture_output=True, text=True)


def output_rect(drv):
    outs = json.loads(swaymsg(drv, "-t", "get_outputs").stdout)
    r = next(o for o in outs if o.get("active"))["rect"]
    return r["x"], r["y"], r["width"], r["height"]


def wait_quiet(limit=120):
    """load1 at most LOAD_MAX, waiting up to `limit` s; never forced past (the owner's rule)."""
    end = time.monotonic() + limit
    while os.getloadavg()[0] > LOAD_MAX:
        if time.monotonic() > end:
            return False
        time.sleep(5)
    return True


def blik_argv(i, clip, sock, sound):
    """One blik as a media library organizer starts it for a video (its socket; mpv options only through `--mpv-config`,
    a media library organizer internal/mpv/mpv.go blikArgs), the clip alone (`--single`), minimal chrome, looped."""
    d = SCRATCH / "bliks"
    conf = d / "blik.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n')
    mpvdir = d / f"mpv-{i}"
    mpvdir.mkdir(parents=True, exist_ok=True)
    mute = "no" if sound == "all" or i == 0 else "yes"
    (mpvdir / "mpv.conf").write_text(f"loop-file=inf\nhwdec=auto-safe\nmute={mute}\n"
                                     f"audio-client-name=blik-{i}\n")
    return [str(BLIK), "--config", str(conf), f"--mpv-config={mpvdir}", f"--input-ipc-server={sock}",
            "--single", str(clip)]


def mpv_argv(i, clip, sock, sound):
    return ["mpv", "--no-config", "--vo=gpu", "--hwdec=auto-safe", "--loop-file=inf", "--osc=no",
            "--terminal=no", f"--input-ipc-server={sock}", f"--audio-client-name=mpv-{i}",
            f"--mute={'no' if sound == 'all' or i == 0 else 'yes'}", str(clip)]


def launch(rig, player, clips, sound):
    """The processes and one socket per tile. `tiles`: the spike, one process; `bliks` (the baseline,
    D-225) and `mpv`: one window per clip, each floated without a border into its cell of the same
    3 x 2 grid the spike draws, by pid, as a media library organizer's swayTiler does."""
    socks = [SCRATCH / player / f"tile-{i}.sock" for i in range(len(clips))]
    (SCRATCH / player).mkdir(parents=True, exist_ok=True)
    for s in socks:
        s.unlink(missing_ok=True)
    env = rig.env_for(f"s27-{player}", fresh=True)
    if player == "tiles":
        argv = [str(SPIKE), "--sound", sound, "--ipc-dir", str(SCRATCH / player), *map(str, clips)]
        return [Proc(argv, env, cwd=SCRATCH)], socks
    drv = rig.driver_env()
    ox, oy, ow, oh = output_rect(drv)
    cols = 3 if len(clips) > 4 else 2 if len(clips) > 1 else 1
    rows = -(-len(clips) // cols)
    w, h = ow // cols, oh // rows
    procs = []
    for i, (clip, sock) in enumerate(zip(clips, socks)):
        argv = (blik_argv if player == "bliks" else mpv_argv)(i, clip, sock, sound)
        p = Proc(argv, env, cwd=SCRATCH)
        procs.append(p)
        pid = p.proc.pid
        mapped = wait_for(lambda pid=pid: f'"pid": {pid}' in swaymsg(drv, "-t", "get_tree").stdout, 10)
        if not mapped:
            raise RuntimeError(f"{player} {i} mapped no window")
        x, y = ox + (i % cols) * w, oy + (i // cols) * h
        swaymsg(drv, f"[pid={pid}] floating enable, border none, resize set {w} {h}, "
                     f"move absolute position {x} {y}")
    return procs, socks


def one(rig, player, run, clips, secs, sound):
    res = {"player": player, "run": run, "tiles": []}
    t0 = time.monotonic()
    procs, socks = launch(rig, player, clips, sound)
    ipcs = []
    try:
        ipcs = [Ipc(s, timeout=20) for s in socks]
        # playing = the position past 0.5 s (blik's socket and mpv's both answer it; an event can come
        # before the socket is connected while the windows are being placed)
        started = [wait_for(lambda ipc=ipc: (ipc.get("time-pos") or 0) > 0.5, 30) for ipc in ipcs]
        if not all(started):
            res["error"] = f"tiles not playing in 30 s: {[i for i, t in enumerate(started) if not t]}"
            return res
        res["all_started_ms"] = round((time.monotonic() - t0) * 1000, 1)
        time.sleep(2.0)
        pids = [p.proc.pid for p in procs]
        c0, w0 = sum(cpu_ticks(p) for p in pids), time.monotonic()
        d0 = [{k: ipc.get(k) or 0 for k in COUNTERS} for ipc in ipcs]
        time.sleep(secs / 2)
        vram = gtt = 0
        for p in pids:
            v, g = kit_gpumem.process_kib(p)
            vram += v or 0
            gtt += g or 0
        time.sleep(secs / 2)
        c1, w1 = sum(cpu_ticks(p) for p in pids), time.monotonic()
        d1 = [{k: ipc.get(k) or 0 for k in COUNTERS} for ipc in ipcs]
        res["cpu_pct"] = round((c1 - c0) / TICK / (w1 - w0) * 100, 1)
        res["vram_kib"], res["gtt_kib"] = vram, gtt
        res["secs"] = round(w1 - w0, 2)
        back = [(i, k) for i in range(len(ipcs)) for k in COUNTERS if d1[i][k] < d0[i][k]]
        if back:
            res["error"] = f"a counter went back (a loop or reload inside the window): {back}"
        for i, ipc in enumerate(ipcs):
            res["tiles"].append({
                "tile": i, "clip": clips[i].name,
                **{k: d1[i][k] - d0[i][k] for k in COUNTERS},
                "fps": ipc.get("container-fps"), "hwdec": ipc.get("hwdec-current"),
                "ao": ipc.get("current-ao"), "mute": ipc.get("mute"),
            })
    except Exception as e:  # noqa: BLE001 - recorded in the run line
        res["error"] = f"{type(e).__name__}: {e}"
    finally:
        # the spike closes its window on its tile 0's quit; a blik or an mpv quits per socket
        for ipc in ipcs[: 1 if player == "tiles" else len(ipcs)]:
            ipc.cmd("quit", timeout=2)
        for ipc in ipcs:
            ipc.close()
        for p in procs:
            try:
                p.proc.wait(10)
            except subprocess.TimeoutExpired:
                res.setdefault("error", "did not quit")
            p.stop()  # by the recorded pid only
        log = [x for p in procs for x in p.out if x.startswith("spike: tile") and "renders" in x]
        if log:
            res["renders"] = log
        if "error" in res:
            res["log"] = [x for p in procs for x in p.out[-3:]]
        time.sleep(1.0)
    return res


def bar(runs, n):
    """D-225's lines from the judged runs, the spike against six bliks: PASS needs every one. Six mpv
    windows, when run, are printed beside as a reference only."""
    ok = [r for r in runs if "error" not in r]
    tiles = [r for r in ok if r["player"] == "tiles"]
    base = [r for r in ok if r["player"] == "bliks"]
    lines = []
    if not tiles or not base:
        return [("runs without an error for the spike and the bliks", False,
                 f"tiles {len(tiles)}, bliks {len(base)}")]
    drops = [t["frame-drop-count"] for r in tiles for t in r["tiles"]]
    lines.append(("0 dropped frames in every tile", len(drops) == n * len(tiles) and max(drops) == 0,
                  f"max {max(drops)}; delayed {[t['vo-delayed-frame-count'] for r in tiles for t in r['tiles']]}"))
    cpu_t = statistics.median(r["cpu_pct"] for r in tiles)
    cpu_b = statistics.median(r["cpu_pct"] for r in base)
    lines.append(("CPU at most 1.5x or 2 points over six bliks", cpu_t <= 1.5 * cpu_b or cpu_t - cpu_b <= 2.0,
                  f"tiles {cpu_t:.1f} % against bliks {cpu_b:.1f} % ({cpu_t / max(cpu_b, 0.1):.2f}x)"))
    v_t, v_b = statistics.median(r["vram_kib"] for r in tiles), statistics.median(r["vram_kib"] for r in base)
    lines.append(("VRAM at most 1.5x six bliks", v_b > 0 and v_t <= 1.5 * v_b,
                  f"tiles {v_t / 1024:.0f} MB against bliks {v_b / 1024:.0f} MB ({v_t / max(v_b, 1):.2f}x)"))
    base_drops = [t["frame-drop-count"] for r in base for t in r["tiles"]]
    lines.append(("(reference) the six bliks' own dropped frames", True, f"max {max(base_drops, default=0)}"))
    ref = [r for r in ok if r["player"] == "mpv"]
    if ref:
        lines.append(("(reference) six mpv windows", True,
                      f"cpu {statistics.median(r['cpu_pct'] for r in ref):.1f} %, vram "
                      f"{statistics.median(r['vram_kib'] for r in ref) / 1024:.0f} MB"))
    hw = [t["hwdec"] for r in tiles for t in r["tiles"]]
    lines.append(("hardware decode on every core", all(h and h != "no" for h in hw), sorted(set(map(str, hw)))))
    ao = [(t["ao"], t["mute"]) for r in tiles for t in r["tiles"]]
    lines.append(("six live audio outputs, none muted", all(a and m is False for a, m in ao),
                  sorted(set(map(str, ao)))))
    return lines


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--secs", type=float, default=30.0)
    ap.add_argument("--sound", choices=("all", "focused"), default="all")
    ap.add_argument("--dry", action="store_true", help="2 tiles, 1 run, 8 s: does every core answer")
    ap.add_argument("--tag", default="s27")
    ap.add_argument("--players", default="tiles,bliks", help="tiles,bliks[,mpv]: the spike, the baseline, a reference")
    a = ap.parse_args()
    players = [p for p in a.players.split(",") if p]
    if not set(players) <= {"tiles", "bliks", "mpv"} or "tiles" not in players:
        print(f"--players {a.players}: tiles plus any of bliks, mpv", file=sys.stderr)
        return 2
    if "bliks" in players and not BLIK.exists():
        print(f"no {BLIK} (BLIK= picks another blik with `video`)", file=sys.stderr)
        return 2
    if not SPIKE.exists():
        print(f"no {SPIKE}: cargo build --release --offline in spikes/video_tiles", file=sys.stderr)
        return 2
    clips = [VIDEOS / c for c in CLIPS]
    missing = [c.name for c in clips if not c.exists()]
    if missing:
        print(f"missing clips {missing}: the public-videos-1 set (bench/make-sets.py)", file=sys.stderr)
        return 2
    clips = [long_copy(c) for c in clips]
    runs, secs = (1, 8.0) if a.dry else (a.runs, a.secs)
    if a.dry:
        clips = clips[:2]
    sys.path.insert(0, str(KIT))
    global kit_gpumem  # noqa: PLW0603 - imported once the kit's path is known
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.probes import gpumem as kit_gpumem  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("s27", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    out = []
    try:
        for run in range(runs):
            order = players if run % 2 == 0 else players[::-1]
            for player in order:
                if not wait_quiet():
                    print(f"FAIL  load1 {os.getloadavg()[0]:.2f} stayed above {LOAD_MAX} for 120 s: stopped",
                          flush=True)
                    return 1
                r = one(rig, player, run, clips, secs, a.sound)
                r["load1_start"] = round(os.getloadavg()[0], 2)
                print("RUN " + json.dumps(r), flush=True)
                out.append(r)
    finally:
        rig.down(quiet=True)
    if a.dry:
        return 0
    RESULTS.mkdir(parents=True, exist_ok=True)
    path = RESULTS / f"{datetime.date.today()}-{a.tag}.csv"
    with path.open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["run", "player", "tile", "clip", "fps", "secs", *COUNTERS, "hwdec", "ao", "mute",
                    "cpu_pct", "vram_kib", "gtt_kib", "error"])
        for r in out:
            for t in r.get("tiles") or [{}]:
                w.writerow([r["run"], r["player"], t.get("tile"), t.get("clip"), t.get("fps"), r.get("secs"),
                            *(t.get(k) for k in COUNTERS), t.get("hwdec"), t.get("ao"), t.get("mute"),
                            r.get("cpu_pct"), r.get("vram_kib"), r.get("gtt_kib"), r.get("error", "")])
    print(f"wrote {path.relative_to(ROOT)}")
    lines = bar(out, len(clips))
    for name, ok, detail in lines:
        print(f"{'PASS' if ok else 'FAIL'}  {name}  -- {detail}")
    print(f"Verdict: {'PASS' if all(ok for _, ok, _ in lines) else 'FAIL'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
