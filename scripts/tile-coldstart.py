#!/usr/bin/env python
"""T-354 (R12): a tile helper's first start, cold and warm, against a media library organizer's 12 s socket wait.

a media library organizer round 0364 / 0365: on 0.6.113's first start after the upgrade the tile helpers twice wrote nothing and
started no core within 12 s and 15 s. This starts one helper the way a media library organizer starts a video list (`--tile-into`
with no tiles window yet, so the helper starts it; `--tile-view --keys=mpv --tile-sound=all
--image-display-duration=inf`, its own socket) on bench_kit's headless sway, and times from the helper's
start to its socket answering and to its video playing (`time-pos` past 0 on that socket).

Cold: an empty `MESA_SHADER_CACHE_DIR` and fresh scratch XDG dirs for every run. Warm: the same start with
the shader cache the first warm run filled. No page cache drop (root). RUNS=N each (default 3).

  BLIK=bench/scratch/pkg-0.6.119/usr/bin/blik python -I scripts/tile-coldstart.py

Prints each run's seconds and the medians; the clip is the suites' generated 1080p60 H.264. Every wait is
on a socket reply or a file (D-290)."""
import importlib.util
import os
import shutil
import signal
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "bench"))
import mpv_ipc  # noqa: E402

_spec = importlib.util.spec_from_file_location("suite_waits", Path(__file__).with_name("suite_waits.py"))
suite_waits = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(suite_waits)

KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
CLIP = ROOT / "bench" / "scratch" / "s22" / "clips" / "h264-1080p60.mkv"
SCRATCH = ROOT / "bench" / "scratch" / "coldstart"
RUNS = int(os.environ.get("RUNS", "3"))
BAR = 12.0  # a media library organizer's socket wait


def one(rig, k, cache, label):
    """One helper start: (seconds to its socket's first answer, seconds to its video playing, the window's
    pid the helper printed); None for a miss."""
    env = rig.env_for(f"blik-coldstart-{label}-{k}", fresh=True)
    env["MESA_SHADER_CACHE_DIR"] = str(cache)
    run = rig.scratch / f"{label}-{k}"
    if run.exists():
        rig.scratch_rmtree(run)
    run.mkdir(parents=True)
    rt = Path(env["XDG_RUNTIME_DIR"])
    win, own = rt / f"coldstart-{label}-{k}-w.sock", rt / f"coldstart-{label}-{k}-t1.sock"
    clip = run / CLIP.name
    shutil.copyfile(CLIP, clip)
    t0 = time.monotonic()
    h = mpv_ipc.Proc([str(BLIK), "--verbose", f"--tile-into={win}", "--tile-view", "--keys=mpv", "--tile-sound=all",
                      f"--input-ipc-server={own}", "--image-display-duration=inf", str(clip)], env, cwd=run)
    window_pid = None
    ipc = None
    t_sock = t_play = None
    try:
        try:
            ipc = mpv_ipc.Ipc(own, timeout=BAR + 3)  # retries the connect until the socket listens
        except OSError:
            ipc = None
        if ipc and ipc.get("path") is not None:
            t_sock = time.monotonic() - t0
        if ipc and mpv_ipc.wait_for(lambda: (ipc.get("time-pos") or 0) > 0, BAR + 3, period=0.01):
            t_play = time.monotonic() - t0
        started = [x for x in h.out if x.startswith("blik: tiles window started, pid ")]
        window_pid = int(started[0].rsplit(" ", 1)[1]) if started else None
        return t_sock, t_play, window_pid
    finally:
        if ipc:
            ipc.close()
        # the window first, through its own socket: its helper then ends with its tile
        if win.exists():
            try:
                w = mpv_ipc.Ipc(win, timeout=2)
                w.cmd("quit")
                w.close()
            except OSError:
                pass
        h.stop()
        if window_pid and not mpv_ipc.wait_for(lambda: not Path(f"/proc/{window_pid}").exists(), 5):
            os.kill(window_pid, signal.SIGTERM)  # the pid the helper printed for the window it started
        win.unlink(missing_ok=True)
        own.unlink(missing_ok=True)


def main():
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists() or not CLIP.exists():
        print(f"need {BLIK} and {CLIP} (sh spikes/libmpv_embed/make-clips.sh)", file=sys.stderr)
        return 2
    version = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True, check=False).stdout
    print(f"T-354: a tile helper's first start on {version.split(' (')[0]}, {RUNS} cold and {RUNS} warm")
    sys.path.insert(0, str(KIT))
    import bench_kit  # noqa: PLC0415
    bench_kit.require("0.2.10")
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-coldstart", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    got = {"cold": [], "warm": []}
    try:
        warm = rig.scratch / "shader-warm"
        if warm.exists():
            rig.scratch_rmtree(warm)
        warm.mkdir()
        for k in range(RUNS):
            cold = rig.scratch / f"shader-cold-{k}"
            if cold.exists():
                rig.scratch_rmtree(cold)
            cold.mkdir()
            for label, cache in (("cold", cold), ("warm", warm)):
                t_sock, t_play, pid = one(rig, k, cache, label)
                entries = sum(1 for _ in cache.rglob("*") if _.is_file())
                got[label].append((t_sock, t_play))
                fmt = lambda t: f"{t:.3f} s" if t is not None else "MISS"  # noqa: E731
                print(f"  {label} {k + 1}: socket {fmt(t_sock)}, playing {fmt(t_play)} "
                      f"(the window {'started by the helper' if pid else 'NOT started by the helper'}; "
                      f"shader cache {entries} files)", flush=True)
    finally:
        rig.down(quiet=True)
    ok = True
    for label, rows in got.items():
        socks = [s for s, _ in rows if s is not None]
        plays = [p for _, p in rows if p is not None]
        med = lambda v: f"{statistics.median(v):.3f} s" if v else "none"  # noqa: E731
        print(f"{label}: socket median {med(socks)} (max {max(socks, default=0):.3f}), playing median "
              f"{med(plays)} (max {max(plays, default=0):.3f}), misses {len(rows) - len(plays)} of {len(rows)}")
        ok = ok and len(socks) == len(rows) and max(socks) < BAR
    print(f"{'PASS' if ok else 'FAIL'}  every socket within a media library organizer's {BAR:.0f} s")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
