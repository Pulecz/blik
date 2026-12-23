"""Spike S37 (RUN.md): an HDR video as PQ in eframe's window, read from a headless sway of its own that S36's preload
lets claim HDR. No display of the owner's. usage: python -I run.py [part ...], parts: light mpv plain switch cost peak"""
import importlib.util
import os
import resource
import subprocess
import sys
import threading
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("wide_test", ROOT / "scripts/wide-test.py")
wt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wt)
BIN = HERE / "target/release/blik-hdr-spike"
OUT = ROOT / "bench/scratch/hdr_brightness"
S22 = ROOT / "bench/scratch/s22/clips"
W, TOP, VH = 1200, 100, 600
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(f"{'PASS' if ok else 'FAIL'}  {name}  -- {detail}", flush=True)


def pq(nits):
    y = (np.clip(np.asarray(nits, float), 0, None) / 10000) ** (2610 / 16384)
    return ((3424 / 4096 + 2413 / 128 * y) / (1 + 2392 / 128 * y)) ** (2523 / 32)


# ---- the clips
PATCH = [(100, 100, 100), (203, 203, 203), (400, 400, 400), (0, 0, 0), (50, 0, 0), (0, 50, 0), (0, 0, 50), (120, 80, 60)]
K = np.array([0.2627, 0.6780, 0.0593])  # BT.2020's luma


def yuv(rgb):
    """R'G'B' 0..1 to 10-bit limited BT.2020 codes, and what a player makes of them again."""
    y = rgb @ K
    cb, cr = (rgb[..., 2] - y) / 1.8814, (rgb[..., 0] - y) / 1.4746
    c = [np.round(64 + 876 * y), np.round(512 + 896 * cb), np.round(512 + 896 * cr)]
    y, cb, cr = (c[0] - 64) / 876, (c[1] - 512) / 896, (c[2] - 512) / 896
    r, b = y + 1.4746 * cr, y + 1.8814 * cb
    g = (y - K[0] * r - K[2] * b) / K[1]
    return c, np.clip(np.stack([r, g, b], -1), 0, 1)


def hdr_clip(path, patches, most):
    f = np.zeros((VH, W, 3))
    for i, p in enumerate(patches):
        f[:150, i * 150:(i + 1) * 150] = pq(p)
    f[150:300] = np.linspace(0, pq(400), W)[None, :, None]
    f[300:450] = np.linspace(0, pq(5), W)[None, :, None]
    c, back = yuv(f)
    raw = b"".join(p.astype("<u2").tobytes() for p in (c[0], c[1][::2, ::2], c[2][::2, ::2]))
    if not path.exists():
        light = f"master-display=G(8500,39850)B(6550,2300)R(35400,14600)WP(15635,16450)L({most}0000,1):max-cll={most},100"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "yuv420p10le", "-s", f"{W}x{VH}", "-r", "30",
                        "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc", "-color_range", "tv",
                        "-i", "-", "-c:v", "libx265", "-preset", "fast", "-x265-params",
                        f"log-level=error:lossless=1:hdr10=1:repeat-headers=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:range=limited:{light}",
                        str(path)], input=raw * 30, check=True)
    return back


def sdr_clip(path):
    if not path.exists():
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"testsrc2=s={W}x{VH}:r=30:d=1", "-vf",
                        "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-qp", "0", "-color_primaries", "bt709",
                        "-color_trc", "bt709", "-colorspace", "bt709", str(path)], check=True)


class App:
    def __init__(self, sway, *args):
        self.out = []
        self.p = subprocess.Popen([str(BIN), *args], env=sway.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        threading.Thread(target=lambda: self.out.extend(iter(self.p.stdout.readline, "")), daemon=True).start()
        assert self.wait("frame 1 "), self.out

    def wait(self, text, n0=0, secs=8.0):
        return wt.wait_for(lambda: next((x for x in self.out[n0:] if text in x), None), secs)

    def say(self, line, want):
        n0 = len(self.out)
        self.p.stdin.write(line + "\n")
        self.p.stdin.flush()
        r = self.wait(want, n0)
        assert r, (line, want, self.out[-5:])
        return r.strip()

    def stop(self):
        self.p.stdin.write("quit\n")
        self.p.stdin.flush()
        return self.p.wait(10)


def video(g):
    return g[TOP:TOP + VH, :W]


def bars(g):
    return np.array([g[50, i * 100 + 50] for i in range(12)])


def load(s, a, path, sub=""):
    """A file on screen: the picture changed and then stood still."""
    before = s.settled()
    a.say(f"load {path} {sub}".strip(), "frame ")
    assert wt.wait_for(lambda: (video(s.grab()) != video(before)).any(), 8.0, 0.02), ("the file never showed", a.out[-6:])
    return s.settled()


def light(s, clips):
    a = App(s)
    print("".join(x for x in a.out if "frame" not in x).strip())
    sdr = load(s, a, clips["hdr"], clips["srt"])
    a.say("hdr", "hdr true")
    hdr = s.settled()
    print("  ", a.say("sdr", "hdr false"))
    back = s.settled()
    a.say("hdr", "hdr true")
    want = clips["want"] * 255
    v = video(hdr)
    got = np.array([v[60:90, i * 150 + 60:i * 150 + 90].reshape(-1, 3).mean(0) for i in range(8)])
    exact = np.array([want[75, i * 150 + 75] for i in range(8)])
    off = np.abs(got - exact).max(1)
    check("1 patches of known light within 2 levels", off.max() <= 2, f"off by {off.round(1).tolist()}")
    print("   today's codes:", np.array([video(sdr)[75, i * 150 + 75] for i in range(8)]).tolist(), "calculated:", exact.round(1).tolist())
    d = np.abs(bars(hdr) - bars(sdr)).max(1)
    check("2 blik's own colours within 2 levels", d.max() <= 2, d.tolist())
    sub = video(sdr)[450:].min(2)
    top = sub == sub.max()
    inner = top[1:-1, 1:-1] & top[:-2, 1:-1] & top[2:, 1:-1] & top[1:-1, :-2] & top[1:-1, 2:]
    pick = lambda g: video(g)[450:][1:-1, 1:-1][inner]
    d = np.abs(pick(hdr) - pick(sdr)).max()
    check("2 mpv's subtitle within 2 levels", inner.sum() > 500 and d <= 2, f"{int(inner.sum())} pixels, white {pick(sdr)[0].tolist()} and {pick(hdr)[0].tolist()}, off by {d}")
    for y, name in ((150, "0 to 400 nits"), (300, "0 to 5 nits")):
        b = lambda g: g[y + 8:y + 144, :].reshape(17, 8, 150, 8, 3).mean((1, 3))
        e = np.abs(b(v.astype(float)) - b(want)).max((0, 2))
        check(f"3 the ramp {name}: every 8 x 8 block within 1 level", e.max() <= 1, f"worst {e.max():.2f} at block {int(e.argmax())}, mean {e.mean():.2f}")
    check("back to today's picture when HDR is taken off", (back == sdr).all(), f"off by {np.abs(back - sdr).max()}")
    np.savez_compressed(OUT / "light.npz", sdr=sdr, hdr=hdr, want=want)
    print("   exit", a.stop())


def mpv(s, clips):
    '''No criterion: mpv's own window with the same options, untagged on a plain screen, which passes its codes on.'''
    s.hdr(False)
    p = subprocess.Popen(["mpv", "--no-config", "--vo=gpu", "--gpu-context=wayland", "--hwdec=no", "--pause", "--keep-open=always", "--osc=no", "--osd-level=0",
                          "--target-trc=pq", "--target-prim=bt.2020", "--target-peak=1000", "--tone-mapping=bt.2390", "--wayland-app-id=blik-hdr-spike",
                          f"--geometry={W}x{VH}", str(clips["hdr"])], env=s.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        assert wt.wait_for(lambda: s.grab()[75, 375].min() > 100, 8.0, 0.02), "mpv never showed"
        g = s.settled()
        print("   mpv itself:", [g[60:90, i * 150 + 60:i * 150 + 90].reshape(-1, 3).mean(0).round(2).tolist() for i in range(8)])
    finally:
        p.terminate()
        p.wait(5)
    a = App(s)
    load(s, a, clips["hdr"])
    a.say("raw", "frame ")
    v = video(s.settled())
    print("   blik's window before sway:", [v[60:90, i * 150 + 60:i * 150 + 90].reshape(-1, 3).mean(0).round(2).tolist() for i in range(8)])
    a.stop()
    s.hdr(True)


def plain(s, clips):
    a = App(s)
    a.say("sdr", "hdr false")
    for c in (clips["sdr"], S22 / "h264-1080p60.mkv"):
        g1 = load(s, a, c)
        a.say("hdr", "hdr false")
        g2 = s.settled()
        a.say("sdr", "hdr false")
        check(f"5 an SDR video has today's pixels ({c.name})", (g1 == g2).all(), f"off by {np.abs(g1 - g2).max()}")
    a.stop()


def switch(s, clips):
    a = App(s)
    a.say("hdr", "frame ")
    right = [load(s, a, clips["hdr"]), load(s, a, clips["sdr"])]
    vids, ui0 = [video(r).astype(np.int16) for r in right], bars(right[1])
    kinds, off, ui, stop = [], [], [0], threading.Event()  # a grab is judged and dropped: 1483 kept ones were 33 GB

    def judge(g):
        v = video(g).astype(np.int16)
        ui[0] = max(ui[0], int(np.abs(bars(g) - ui0).max()))
        for name, r in zip(("hdr", "sdr"), vids):
            d = np.abs(v - r)
            if d.max() <= 3:
                return name
            if name == "sdr" and d.mean() < 0.5 and d.max() <= 8:
                return "sdr in PQ"  # the last SDR frame while the window is PQ already: the same look
        if v.max() <= 1:
            return "black"
        if "wrong" not in kinds:
            np.savez_compressed(OUT / "wrong.npz", wrong=g.astype(np.uint8), hdr=right[0].astype(np.uint8), sdr=right[1].astype(np.uint8))
        off.append(min((round(float(np.abs(v - r).mean()), 2), int(np.abs(v - r).max()), name) for name, r in zip(("hdr", "sdr"), vids)))
        return "wrong"

    def loop():
        while not stop.is_set():
            kinds.append(judge(s.grab()))
    ts = [threading.Thread(target=loop) for _ in range(2)]
    [t.start() for t in ts]
    try:
        for i in range(20):
            name = "hdr" if i % 2 == 0 else "sdr"
            n = len(kinds)
            a.say(f"load {clips[name]}", "frame ")
            assert wt.wait_for(lambda: name in kinds[n:], 6.0, 0.01), f"switch {i} never came right"
    finally:
        stop.set()
        [t.join() for t in ts]
        print("".join("   " + x for x in a.out if x.startswith("steps"))[:900])
    n = {k: kinds.count(k) for k in ("hdr", "sdr", "sdr in PQ", "black", "wrong")}
    check("4 no frame in wrong colours over 20 switches", n["wrong"] == 0 and n["hdr"] > 20 and n["sdr"] > 20, f"{n}, blik's own colours off by {ui[0]} at most; the wrong ones (mean, max, nearest): {sorted(set(off))[:6]}")
    a.stop()


def cost(s, clips):
    c = S22 / "hdr10-hevc-2160p30.mkv"
    drops = {}
    for mode in ("sdr", "hdr") * 3:
        a = App(s, "--hwdec", "vaapi")
        a.say(mode, "frame ")
        load(s, a, c)
        at_load = int(a.say("stats", "stats ").split("drops vo ")[1].split()[0])
        a.say("play", "frame ")
        time.sleep(3)  # the measured time itself
        r = a.say("stats", "stats ")
        print(f"   4K HDR10, {mode}: {r}")
        drops.setdefault(mode, []).append(int(r.split("drops vo ")[1].split()[0]) - at_load)
        a.stop()
    check("5 a 4K HDR10 clip drops no more frames than today", max(drops["hdr"]) <= max(drops["sdr"]), drops)


def peak(s, clips):
    """No criterion: what a lower `target-peak` does to 100, 203, 400, 1000 nits and to a film's highlights."""
    for p, curve in (("1000", "bt.2390"), ("455", "bt.2390"), ("455", "hable"), ("455", "spline"), ("455", "clip"), ("10000", "bt.2390")):
        a = App(s, "--peak", p, "--curve", curve)
        a.say("hdr", "frame ")
        v = video(load(s, a, clips["bright"]))
        code = v[75, 75::150, 1] / 255
        y = code ** (32 / 2523)
        nits = 10000 * (np.clip(y - 3424 / 4096, 0, None) / (2413 / 128 - 2392 / 128 * y)) ** (16384 / 2610)
        print(f"   target-peak {p} {curve}: 100 203 400 1000 700 50 20 5 nits come out as {nits.round().astype(int).tolist()}")
        a.stop()


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    clips = {"hdr": OUT / "patches.mkv", "sdr": OUT / "sdr.mkv", "srt": OUT / "white.srt", "bright": OUT / "bright.mkv"}
    clips["want"] = hdr_clip(clips["hdr"], PATCH, 400)
    hdr_clip(clips["bright"], [(n, n, n) for n in (100, 203, 400, 1000, 700, 50, 20, 5)], 1000)
    sdr_clip(clips["sdr"])
    clips["srt"].write_text("1\n00:00:00,000 --> 00:01:00,000\n\u2588\u2588\u2588\u2588\n")
    s = wt.Sway(*wt.tools())
    try:
        for what in ("floating enable", "move position 0 0"):
            s.msg(f'for_window [app_id="blik-hdr-spike"] {what}')
        s.hdr(True)
        for name in sys.argv[1:] or ["light", "mpv", "plain", "switch", "cost", "peak"]:
            t = time.monotonic()
            try:
                globals()[name](s, clips)
            except AssertionError as e:
                check(f"{name} ran to its end", False, e)
            print(f"== {name}: {time.monotonic() - t:.1f} s", flush=True)
    finally:
        s.down()
    bad = [n for n, ok in RESULTS if not ok]
    print(f"{len(RESULTS) - len(bad)} of {len(RESULTS)} PASS", bad)


if "S37_CAPPED" not in os.environ:  # rule 35: never without a cap
    os.execvp("systemd-run", ["systemd-run", "--user", "--scope", "--quiet", "-p", "MemoryMax=2G", "-p", "MemorySwapMax=0", "env", "S37_CAPPED=1",
                              sys.executable, "-I", str(HERE / "run.py"), *sys.argv[1:]])
main()
print(f"peak memory of the script: {resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024:.0f} MB")
