"""Spike S33 (T-263): N clips on one clock, a ring of drawn frames per clip (RUN.md).

Makes the clip once: ffmpeg's testsrc2 at 3840x2160, 24 fps, 20 s, with S29's frame-number bars (a black strip
of h/12 on top; bit b of the frame number a white box at x = w * (b + 1) / 14), HEVC 8-bit on the GPU's
encoder (hevc_vaapi, a keyframe every 48 frames). Then the spike plays N copies through its script on
bench_kit's private headless sway after blik's rig preflight, and prints its lines and its CPU.

usage (from the repo root):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_clock/run.py [N ...]
"""
import os
import subprocess
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "clip_clock" / "target" / "release" / "blik-clip-clock-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s33"
PREFLIGHT = ROOT / "scripts" / "rig-preflight.py"
CLIP = SCRATCH / "clips" / "s33-4k24-bars.mkv"
CLK = os.sysconf("SC_CLK_TCK")


def bars_filter(w, h):
    """S29's frame-number bars (spikes/clip_resume/run.py), 12 bits."""
    f = [f"drawbox=x=0:y=0:w={w}:h={h // 12}:color=black:t=fill",
         f"drawbox=x=0:y=0:w={w // 14 + 2}:h={h // 12}:color=white:t=fill"]
    for b in range(12):
        f.append(f"drawbox=x={w * (b + 1) // 14}:y=0:w={w // 14 + 2}:h={h // 12}:color=white:t=fill"
                 f":enable='eq(mod(floor(n/{2 ** b}),2),1)'")
    return ",".join(f)


def make_clip():
    if CLIP.is_file():
        return
    CLIP.parent.mkdir(parents=True, exist_ok=True)
    w, h = 3840, 2160
    part = CLIP.with_suffix(".part.mkv")
    argv = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-vaapi_device", "/dev/dri/renderD128",
            "-f", "lavfi", "-i", f"testsrc2=s={w}x{h}:r=24:d=20",
            "-vf", bars_filter(w, h) + ",format=nv12,hwupload", "-c:v", "hevc_vaapi", "-qp", "24", "-g", "48",
            str(part)]
    t = time.monotonic()
    subprocess.run(argv, stdin=subprocess.DEVNULL, check=True)
    part.rename(CLIP)
    print(f"clip {CLIP.name}: {CLIP.stat().st_size // 1024} KiB in {time.monotonic() - t:.1f} s", flush=True)


def wait_quiet(limit=300):
    end = time.monotonic() + limit
    while subprocess.run([sys.executable, "-I", str(PREFLIGHT)], stdin=subprocess.DEVNULL,
                         capture_output=True).returncode != 0:
        if time.monotonic() > end:
            return False
        time.sleep(10)
    return True


def cpu(pid):
    f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])


def main():
    ns = [int(x) for x in sys.argv[1:]] or [6]
    if not SPIKE.is_file():
        raise SystemExit(f"CHECK FAIL: no {SPIKE} (cargo build --release in spikes/clip_clock)")
    make_clip()
    vers = subprocess.run(["pacman", "-Q", "libplacebo", "ffmpeg", "mesa"], capture_output=True, text=True).stdout
    print("versions: " + " ".join(vers.split()), flush=True)
    if not wait_quiet():
        raise SystemExit("rig preflight: the box stayed busy for 300 s")
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    rig = kit_rig.Rig("s33", SCRATCH / "rig")
    rig.up(gui=True, audio=False)
    try:
        for n in ns:
            out = SCRATCH / f"n{n}.out"
            t = time.monotonic()
            with open(out, "w") as f:
                p = subprocess.Popen([str(SPIKE), str(CLIP), str(n)], env=rig.env_for("s33", fresh=True),
                                     stdin=subprocess.DEVNULL, stdout=f, stderr=subprocess.STDOUT)
                c0, peak = 0, 0
                while p.poll() is None:
                    try:
                        c0 = cpu(p.pid)
                    except FileNotFoundError:
                        break
                    time.sleep(0.2)
                    if time.monotonic() - t > 180:
                        p.kill()
                        break
                code = p.wait()
            secs = time.monotonic() - t
            lines = [x for x in out.read_text(errors="replace").splitlines() if x.startswith("spike: ")]
            print(f"n={n}: exit {code}, {secs:.1f} s, CPU {c0 / CLK / secs:.2f} cores on average", flush=True)
            for x in lines:
                print(f"n={n}: {x}", flush=True)
            if code != 0:
                print(f"n={n}: last lines {out.read_text(errors='replace').splitlines()[-6:]}", flush=True)
    finally:
        rig.down(quiet=True)


if __name__ == "__main__":
    main()
