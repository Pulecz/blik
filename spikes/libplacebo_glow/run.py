"""Spike S32 (T-262): libplacebo on eframe's glow context, vaapi frames by dmabuf (RUN.md).

Arms (each prints `arm NAME: ...` lines; all by default):
- sdr:  the spike's frame at 2.5 s of the 4K60 HEVC SDR clip (mpv's screenshot settings) against mpv 0.42
        gpu-next's `screenshot-to-file video` of the same frame;
- hdr:  the same for the 4K HDR10 clip (the tone map written down, no bar);
- pair: two decoders of the HDR clip, a renderer each, every frame to 2.5 s, both read back and compared;
- play: the spike plays the SDR clip 20 s; its CPU from 3 s to 18 s of the clip, its drops;
- tile: blik's plain tile (libmpv) plays the same clip in its tiles window; the same CPU window, its drops.

Runs on bench_kit's private headless sway after blik's rig preflight. Output: bench/scratch/s32/.

usage (from the repo root):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/libplacebo_glow/run.py [--blik BLIK] [ARM ...]
"""
import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "libplacebo_glow" / "target" / "release" / "blik-libplacebo-glow-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s32"
PREFLIGHT = ROOT / "scripts" / "rig-preflight.py"
CLIPS = ROOT / "bench" / "scratch" / "s22" / "clips"
SDR = CLIPS / "hevc-2160p60.mkv"
HDR = CLIPS / "hdr10-hevc-2160p30.mkv"
PTS = 2.5
CLK = os.sysconf("SC_CLK_TCK")
# mpv's settings that the spike's shot mode matches (src/shim.c mode 1): no scaling difference, no dither
MPV_SHOT = ["--scale=bilinear", "--cscale=bilinear", "--dscale=bilinear", "--dither-depth=no",
            "--sigmoid-upscaling=no", "--screenshot-high-bit-depth=no", "--screenshot-format=png"]


def wait_for(pred, timeout, step=0.05):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        v = pred()
        if v:
            return v
        time.sleep(step)
    return pred()


def wait_quiet(limit=300):
    """blik's rig preflight passes, waiting up to `limit` s; never forced past (the owner's rule)."""
    end = time.monotonic() + limit
    while subprocess.run([sys.executable, "-I", str(PREFLIGHT)], stdin=subprocess.DEVNULL,
                         capture_output=True).returncode != 0:
        if time.monotonic() > end:
            return False
        time.sleep(10)
    return True


class Proc:
    """A child with its stdout+stderr lines collected as they come."""

    def __init__(self, argv, env, cwd, log):
        self.lines = []
        self.f = open(log, "w")
        self.p = subprocess.Popen(argv, env=env, cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                  stderr=subprocess.STDOUT, text=True, errors="replace")
        self.t = threading.Thread(target=self._read, daemon=True)
        self.t.start()

    def _read(self):
        for line in self.p.stdout:
            line = line.rstrip("\n")
            self.lines.append(line)
            self.f.write(line + "\n")
            self.f.flush()

    def has(self, prefix):
        return [x for x in self.lines if x.startswith(prefix)]

    def wait(self, timeout):
        try:
            return self.p.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            self.p.kill()
            self.p.wait()
            return f"killed after {timeout} s"
        finally:
            self.t.join(5)
            self.f.close()

    def stop(self):
        if self.p.poll() is None:
            self.p.terminate()
            try:
                self.p.wait(5)
            except subprocess.TimeoutExpired:
                self.p.kill()
                self.p.wait()


def cpu_ticks(pids):
    """utime + stime of each pid, all its threads, in clock ticks."""
    total = 0
    for pid in pids:
        try:
            f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        except FileNotFoundError:
            continue
        total += int(f[11]) + int(f[12])
    return total


class Ipc:
    """mpv's JSON IPC on a unix socket: commands with request ids, events kept."""

    def __init__(self, path):
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.s.settimeout(15)
        self.s.connect(str(path))
        self.f = self.s.makefile("rb")
        self.events = []
        self.n = 0

    def cmd(self, *args):
        self.n += 1
        self.s.sendall(json.dumps({"command": list(args), "request_id": self.n}).encode() + b"\n")
        while True:
            msg = json.loads(self.f.readline())
            if msg.get("request_id") == self.n:
                return msg
            if "event" in msg:
                self.events.append(msg)

    def get(self, name):
        m = self.cmd("get_property", name)
        return m.get("data") if m.get("error") == "success" else None

    def close(self):
        self.s.close()


def compare(a_path, b_path):
    """Per channel |a - b| over every pixel: max, mean, the 99.9th percentile and the share over 2 levels."""
    from PIL import Image, ImageChops  # noqa: PLC0415
    a = Image.open(a_path).convert("RGB")
    b = Image.open(b_path).convert("RGB")
    if a.size != b.size:
        return {"error": f"sizes {a.size} {b.size}"}
    out = {}
    for name, ch in zip("RGB", ImageChops.difference(a, b).split()):
        h = ch.histogram()
        n = sum(h)
        mx = max(i for i, c in enumerate(h) if c)
        acc, p999 = 0, 0
        for i, c in enumerate(h):
            acc += c
            if acc >= n * 0.999:
                p999 = i
                break
        out[name] = {"max": mx, "mean": round(sum(i * c for i, c in enumerate(h)) / n, 4), "p99.9": p999,
                     "over2": round(sum(h[3:]) / n, 6)}
    flipped = ImageChops.difference(a.transpose(Image.Transpose.FLIP_TOP_BOTTOM), b).convert("L").histogram()
    out["flipped_mean"] = round(sum(i * c for i, c in enumerate(flipped)) / sum(flipped), 2)
    return out


def mpv_shot(env, out_dir, clip, png):
    """mpv 0.42 gpu-next (OpenGL, vaapi) paused at PTS: `screenshot-to-file PNG video` (rendered by the VO)."""
    sock = out_dir / f"mpv-{png.stem}.sock"
    argv = ["mpv", "--no-config", "--vo=gpu-next", "--gpu-api=opengl", "--hwdec=vaapi", "--pause", f"--start={PTS}",
            "--hr-seek=yes", "--ao=null", "--idle=no", f"--input-ipc-server={sock}", *MPV_SHOT,
            *os.environ.get("S32_MPV_EXTRA", "").split(), str(clip)]
    p = Proc(argv, env, out_dir, out_dir / f"mpv-{png.stem}.out")
    try:
        if not wait_for(sock.is_socket, 15):
            return f"no socket ({p.lines[-3:]})"
        ipc = Ipc(sock)
        # at the frame, decoded on vaapi, and the VO up (a screenshot before `VO: [gpu-next]` fails)
        ok = wait_for(lambda: (t := ipc.get("time-pos")) is not None and abs(t - PTS) < 0.002
                      and ipc.get("hwdec-current") is not None and ipc.get("vo-configured") is True, 15)
        hw, pos = ipc.get("hwdec-current"), ipc.get("time-pos")
        r = ipc.cmd("screenshot-to-file", str(png), "video")
        made = wait_for(lambda: png.is_file() and png.stat().st_size > 0, 10)
        ipc.cmd("quit")
        ipc.close()
        return f"time-pos {pos}, hwdec-current {hw}, screenshot {r.get('error')}, file {bool(made)}, at {bool(ok)}"
    finally:
        p.wait(10)
        p.stop()


def spike(env, out_dir, name, args, timeout):
    p = Proc([str(SPIKE), *args], env, out_dir, out_dir / f"{name}.out")
    code = p.wait(timeout)
    return code, p


def arm_shot(rig, out_dir, name, clip):
    env = rig.env_for("s32", fresh=True)
    ppm = out_dir / f"{name}-spike.ppm"
    code, p = spike(env, out_dir, name, ["shot", str(clip), str(PTS), str(ppm)], 60)
    print(f"arm {name}: spike exit {code}: {' | '.join(p.has('spike: '))}", flush=True)
    if code != 0:
        print(f"arm {name}: spike's last lines {p.lines[-6:]}", flush=True)
        return
    png = out_dir / f"{name}-mpv.png"
    print(f"arm {name}: mpv {mpv_shot(env, out_dir, clip, png)}", flush=True)
    if png.is_file():
        print(f"arm {name}: spike against mpv gpu-next {json.dumps(compare(ppm, png))}", flush=True)


def arm_pair(rig, out_dir):
    env = rig.env_for("s32", fresh=True)
    a, b = out_dir / "pair-a.ppm", out_dir / "pair-b.ppm"
    code, p = spike(env, out_dir, "pair", ["pair", str(HDR), str(PTS), str(a), str(b)], 120)
    print(f"arm pair: spike exit {code}: {' | '.join(p.has('spike: '))}", flush=True)
    if code == 0:
        print(f"arm pair: decoder A against decoder B {json.dumps(compare(a, b))}", flush=True)
    else:
        print(f"arm pair: spike's last lines {p.lines[-6:]}", flush=True)


def arm_play(rig, out_dir):
    env = rig.env_for("s32", fresh=True)
    p = Proc([str(SPIKE), "play", str(SDR), "20"], env, out_dir, out_dir / "play.out")
    try:
        if not wait_for(lambda: p.has("spike: at 3") or p.p.poll() is not None, 30):
            print(f"arm play: no `at 3` line ({p.lines[-4:]})", flush=True)
            return
        c0, t0 = cpu_ticks([p.p.pid]), time.monotonic()
        wait_for(lambda: p.has("spike: at 18") or p.p.poll() is not None, 30)
        c1, t1 = cpu_ticks([p.p.pid]), time.monotonic()
        code = p.wait(30)
        cores = (c1 - c0) / CLK / (t1 - t0)
        print(f"arm play: spike exit {code}: {' | '.join(p.has('spike: '))}", flush=True)
        print(f"arm play: CPU {cores:.3f} cores over {t1 - t0:.1f} s (3 s to 18 s of the clip)", flush=True)
    finally:
        p.stop()


def arm_tile(rig, out_dir, blik):
    env = rig.env_for("s32-blik", fresh=True)
    run = out_dir / "tile"
    run.mkdir()
    w = Proc([blik, "--verbose", "--tiles", "--input-ipc-server=w.sock"], env, run, run / "window.out")
    helper = None
    try:
        if not wait_for((run / "w.sock").is_socket, 15):
            print(f"arm tile: no window socket ({w.lines[-3:]})", flush=True)
            return
        helper = Proc([blik, "--verbose", "--tile-into=w.sock", "--input-ipc-server=t1.sock", str(SDR)], env, run,
                      run / "helper.out")
        if not wait_for((run / "t1.sock").is_socket, 20):
            print(f"arm tile: no tile socket ({helper.lines[-3:]})", flush=True)
            return
        ipc = Ipc(run / "t1.sock")
        # the spike plays no sound: the tile's audio track off, so the CPU is video against video
        aid = ipc.cmd("set_property", "aid", "no").get("error")
        pids = [w.p.pid, helper.p.pid]
        if not wait_for(lambda: (ipc.get("time-pos") or 0) >= 3.0, 30, 0.02):
            print("arm tile: the tile never reached 3 s", flush=True)
            return
        c0, t0 = cpu_ticks(pids), time.monotonic()
        wait_for(lambda: (ipc.get("time-pos") or 0) >= 18.0, 30, 0.02)
        c1, t1 = cpu_ticks(pids), time.monotonic()
        drops = {k: ipc.get(k) for k in ("frame-drop-count", "decoder-frame-drop-count", "vo-delayed-frame-count",
                                         "hwdec-current", "estimated-vf-fps", "display-fps")}
        cores = (c1 - c0) / CLK / (t1 - t0)
        print(f"arm tile: blik {Path(blik).name} aid off {aid}; {json.dumps(drops)}", flush=True)
        print(f"arm tile: CPU {cores:.3f} cores over {t1 - t0:.1f} s (3 s to 18 s of the clip), window + helper",
              flush=True)
        ipc.close()
    finally:
        for p in (helper, w):
            if p:
                p.stop()
                p.wait(5)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--blik", default=str(ROOT / "target" / "release" / "blik"))
    ap.add_argument("arms", nargs="*", default=["sdr", "hdr", "pair", "play", "tile"])
    a = ap.parse_args()
    # the tile arm runs blik from its own folder: the path absolute
    a.blik = str(Path(a.blik).resolve())
    for f in (SPIKE, SDR, HDR, Path(a.blik)):
        if not f.is_file():
            raise SystemExit(f"CHECK FAIL: no {f} (cargo build --release here; spikes/libmpv_embed/make-clips.sh)")
    shutil.rmtree(SCRATCH, ignore_errors=True)
    SCRATCH.mkdir(parents=True)
    vers = subprocess.run(["pacman", "-Q", "libplacebo", "ffmpeg", "mesa", "mpv"], capture_output=True, text=True).stdout
    print("versions: " + " ".join(vers.split()), flush=True)
    if not wait_quiet():
        raise SystemExit("rig preflight: the box stayed busy for 300 s")
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    rig = kit_rig.Rig("s32", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    try:
        for arm in a.arms:
            t = time.monotonic()
            if arm == "sdr":
                arm_shot(rig, SCRATCH, "sdr", SDR)
            elif arm == "hdr":
                arm_shot(rig, SCRATCH, "hdr", HDR)
            elif arm == "pair":
                arm_pair(rig, SCRATCH)
            elif arm == "play":
                arm_play(rig, SCRATCH)
            elif arm == "tile":
                arm_tile(rig, SCRATCH, a.blik)
            print(f"arm {arm}: {time.monotonic() - t:.1f} s", flush=True)
    finally:
        rig.down(quiet=True)


if __name__ == "__main__":
    main()
