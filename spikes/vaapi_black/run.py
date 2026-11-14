"""Spike S34 (T-286): blik's collage cell open / close order, replayed outside blik.

The order comes from a blik log of the `blackheal` route (video-test's part, the owner's H-139 keys):
each layout line starts a step; its `collage cell stop I` lines close a core, its `collage cell plays I`
lines open one, and its last `collage playing I:x,y,w,h ...` line sets the cells' sizes. Cell I plays
file I of h139's page (two photos, then v1..v8 of four CC0 clips, as h141.sh copies them).

Sequences (SEQ):
- full: the whole order;
- space: page 1's six cores open, then the space step (six close, one opens), then the Backspace step;
- backspace: page 2's one core open, then the Backspace step (it closes, six open).

The spike runs on bench_kit's private headless sway (its own rig), after blik's rig preflight; it ends
by itself when its last step's samples are in. Prints each core's framebuffer and decoder lit lines and
the black counts (all three rows under 0.02, blik's BLACK_LIT).

usage (from the repo root):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/vaapi_black/run.py SEQ [--hwdec H] [--no-wl]
        [--log FILE]
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "vaapi_black" / "target" / "release" / "blik-vaapi-black-spike"
SCRATCH = ROOT / "bench" / "scratch" / "s34"
PREFLIGHT = ROOT / "scripts" / "rig-preflight.py"
LOG = ROOT / "bench" / "scratch" / "video" / "blackheal-blik.log"
CLIPS = ROOT / "bench" / "images" / "public-videos-1"
NAMES = ["av1.mkv", "h264.mp4", "hevc10.mkv", "source.webm"] * 2
BLACK = 0.02
LAYOUT = re.compile(r"^blik: collage \S+ \d+ cells cursor")
PLAYING = re.compile(r"(\d+):-?\d+,-?\d+,(\d+),(\d+)")


def page():
    """h141's page: cell I is file I (a1.jpg, a2.jpg, v1..v8)."""
    d = SCRATCH / "page"
    if not d.is_dir():
        d.mkdir(parents=True)
        for k, n in enumerate(NAMES, 1):
            shutil.copyfile(CLIPS / f"vhd-leningradskaya-aerial-{n}", d / f"v{k}.{n.rsplit('.', 1)[1]}")
    return {i: str(d / f"v{i - 1}.{NAMES[i - 2].rsplit('.', 1)[1]}") for i in range(2, 10)}


def steps_from_log(lines):
    """[(closes, opens, sizes)] per layout step that changed a core: closes [id], opens [id], sizes {id: (w, h)}."""
    steps, cur = [], None
    for line in lines:
        if LAYOUT.match(line):
            cur = {"close": [], "open": [], "size": {}}
            steps.append(cur)
        elif cur is None:
            continue
        elif line.startswith("blik: collage cell stop "):
            cur["close"].append(int(line.split()[4]))
        elif line.startswith("blik: collage cell plays "):
            cur["open"].append(int(line.split()[4]))
        elif line.startswith("blik: collage playing "):
            cur["size"] = {int(i): (int(w), int(h)) for i, w, h in PLAYING.findall(line)}
    return steps


def write_steps(path, steps, files):
    """The spike's steps file; a kept core whose size changed gets a size line; steps with no change dropped."""
    sizes, out, kept = {}, [], 0
    for s in steps:
        ops = [f"close {i}" for i in s["close"]]
        for i in s["close"]:
            sizes.pop(i, None)
        for i, wh in s["size"].items():
            if i in sizes and i not in s["open"] and sizes[i] != wh:
                ops.append(f"size {i} {wh[0]} {wh[1]}")
                sizes[i] = wh
        for i in s["open"]:
            wh = s["size"].get(i)
            if wh is None:
                raise SystemExit(f"cell {i} opens without a size in its step")
            ops.append(f"open {i} {files[i]} {wh[0]} {wh[1]}")
            sizes[i] = wh
        if ops:
            out.append("step\n" + "\n".join(ops))
            kept += 1
    path.write_text("\n".join(out) + "\n")
    return kept


def sequence(seq, steps):
    """The steps of SEQ, each starting from the cores the full order has open at its start."""
    if seq == "full":
        return steps
    # the last two steps that open cores: space (one opens) and Backspace (six open)
    opening = [k for k, s in enumerate(steps) if s["open"]]
    space, back = opening[-2], opening[-1]
    first = space if seq == "space" else back
    open_now, sizes = {}, {}
    for s in steps[:first]:
        for i in s["close"]:
            open_now.pop(i, None)
        sizes.update(s["size"])
        for i in s["open"]:
            open_now[i] = True
    for i in open_now:
        open_now[i] = sizes[i]
    start = {"close": [], "open": list(open_now), "size": dict(open_now)}
    return [start] + steps[first:back + 1]


def wait_quiet(limit=300):
    """blik's rig preflight passes, waiting up to `limit` s; never forced past (the owner's rule)."""
    end = time.monotonic() + limit
    while subprocess.run([sys.executable, "-I", str(PREFLIGHT)], stdin=subprocess.DEVNULL,
                         capture_output=True).returncode != 0:
        if time.monotonic() > end:
            return False
        time.sleep(10)
    return True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("seq", choices=["full", "space", "backspace"])
    ap.add_argument("--hwdec", default="auto-safe")
    ap.add_argument("--no-wl", action="store_true")
    ap.add_argument("--log", default=str(LOG), help="a blik log of the blackheal route")
    ap.add_argument("--upload", help="arm E (T-287): WxH put in at each step that opens cores")
    ap.add_argument("--upload-how", default="egui", choices=["egui", "raw", "unpack", "delete"])
    ap.add_argument("--upload-frames", type=int, default=1, help="arm F: the upload in each of N frames from the opens")
    a = ap.parse_args()
    if not SPIKE.is_file():
        raise SystemExit(f"no {SPIKE}: cargo build --release in spikes/vaapi_black first")
    arm = f"{a.seq}-{a.hwdec}" + ("-nowl" if a.no_wl else "") + (f"-up{a.upload}-{a.upload_how}" if a.upload else "") + (f"-f{a.upload_frames}" if a.upload_frames > 1 else "")
    out_dir = SCRATCH / arm
    shutil.rmtree(out_dir, ignore_errors=True)
    out_dir.mkdir(parents=True)
    files = page()
    steps = sequence(a.seq, steps_from_log(Path(a.log).read_text(errors="replace").splitlines()))
    n = write_steps(out_dir / "steps.txt", steps, files)
    print(f"arm {arm}: {n} steps", flush=True)
    if not wait_quiet():
        raise SystemExit("rig preflight: the box stayed busy for 300 s")
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    rig = kit_rig.Rig("s34", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    try:
        argv = [str(SPIKE), "--steps", str(out_dir / "steps.txt"), "--hwdec", a.hwdec, "--log-dir", str(out_dir)]
        if a.no_wl:
            argv.append("--no-wl")
        if a.upload:
            argv += ["--upload", a.upload, "--upload-how", a.upload_how, "--upload-frames", str(a.upload_frames)]
        t0 = time.monotonic()
        with open(out_dir / "out.txt", "w") as f:
            p = subprocess.Popen(argv, env=rig.env_for("s34", fresh=True), cwd=out_dir, stdin=subprocess.DEVNULL,
                                 stdout=f, stderr=subprocess.STDOUT)
            try:
                # the spike ends by itself after its last step; a step waits at most 10 s for a first frame
                code = p.wait(timeout=30 + 15 * n)
            except subprocess.TimeoutExpired:
                p.kill()
                code = f"killed after {30 + 15 * n} s"
        secs = time.monotonic() - t0
    finally:
        rig.down(quiet=True)
    lines = (out_dir / "out.txt").read_text(errors="replace").splitlines()
    fbo, dec, opens = {}, {}, {}
    for line in lines:
        w = line.split()
        if line.startswith("spike: open "):
            opens[(int(w[2]), int(w[3]))] = int(w[5])
        elif line.startswith("spike: fbo "):
            fbo[(int(w[2]), int(w[3]))] = [float(x) for x in w[6:9]]
        elif line.startswith("spike: decoder ") and "error" not in w:
            dec[(int(w[2]), int(w[3]))] = (w[4], [float(x) for x in w[7:10]])
        elif line.startswith("spike: decoder "):
            dec[(int(w[2]), int(w[3]))] = (w[4], None)
    print(f"arm {arm}: exit {code} in {secs:.0f} s; cores opened {len(opens)}, framebuffers read {len(fbo)}, "
          f"decoder frames read {sum(1 for v in dec.values() if v[1])}", flush=True)
    black = []
    for key in sorted(opens, key=lambda k: opens[k]):
        f = fbo.get(key)
        hw, d = dec.get(key, ("?", None))
        fb = f is not None and max(f) < BLACK
        db = d is not None and max(d) < BLACK
        if fb or db or f is None:
            black.append(key)
        print(f"  step {key[0]:2} cell {key[1]} core {opens[key]:2} hwdec {hw:6} fbo {f} decoder {d}"
              + ("  BLACK fbo" if fb else "") + ("  BLACK decoder" if db else "") + ("  NO SAMPLE" if f is None else ""))
    print(f"arm {arm}: black or unsampled cores {len(black)} of {len(opens)}: {black}")
    ups = [int(x.split()[2]) for x in lines if x.startswith("spike: upload ")]
    print(f"arm {arm}: uploads {len(ups)} at steps {sorted(set(ups))}")
    for line in lines:
        if line.startswith("spike: gl "):
            print(f"arm {arm}: {line[7:].split(';')[0][:160]}")
    # the box's VA driver and libva, from the first core log that names them (T-287: both boxes on record)
    for log in sorted(out_dir.glob("*")):
        if log.name in ("out.txt", "steps.txt") or not log.is_file():
            continue
        va = [x.strip()[:160] for x in log.read_text(errors="replace").splitlines()
              if "VA-API version" in x or "Trying to open" in x and "drv_video" in x]
        if va:
            print(f"arm {arm}: va {' | '.join(dict.fromkeys(v.split('] ', 1)[-1] for v in va[:4]))}")
            break
    for line in lines:
        if not line.startswith("spike: ") or line.startswith(("spike: gl", "spike: no-first-frame")):
            if not line.startswith(("spike: open", "spike: fbo", "spike: decoder", "spike: close", "spike: step",
                                    "spike: done")):
                print(f"  out: {line[:160]}")


if __name__ == "__main__":
    sys.exit(main())
