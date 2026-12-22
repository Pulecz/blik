"""Spike S36 (RUN.md): the trial of the wide window on a headless sway of its own (Vulkan). No display of the owner."""
import json, os, re, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path
import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT.parent / "bench_kit"))
from bench_kit.rig import display_render_node  # noqa: E402
BIN = HERE / "target/release/blik-wide-spike"
OUT = ROOT / "bench/scratch/wide_colour"
OUT.mkdir(parents=True, exist_ok=True)


def wait_for(f, secs=8.0):
    end = time.monotonic() + secs
    while time.monotonic() < end:
        v = f()
        if v:
            return v
        time.sleep(0.01)
    return None


class Sway:
    def __init__(self, lines):
        self.rt = Path(tempfile.mkdtemp(prefix="s36-", dir=os.environ["XDG_RUNTIME_DIR"]))
        conf = self.rt / "sway.conf"
        conf.write_text("output HEADLESS-1 mode --custom 1280x720@60Hz position 0 0 scale 1\n" + lines + """
default_border none
focus_follows_mouse no
xwayland disable
swaybg_command -
for_window [app_id="blik-wide-spike"] floating enable, move position 0 0
""")
        self.env = {k: v for k, v in os.environ.items() if k not in ("WAYLAND_DISPLAY", "DISPLAY", "SWAYSOCK", "I3SOCK")}
        self.env.update(XDG_RUNTIME_DIR=str(self.rt), WLR_BACKENDS="headless", WLR_RENDERER="vulkan",
                        WLR_LIBINPUT_NO_DEVICES="1", WLR_RENDER_DRM_DEVICE=display_render_node(),
                        XDG_CURRENT_DESKTOP="sway")
        self.log = (OUT / "sway.log").open("a")
        self.p = subprocess.Popen([os.environ.get("S36_SWAY", "sway"), "-c", str(conf)], env=self.env, stdout=self.log, stderr=self.log)
        sock = wait_for(lambda: next(iter(self.rt.glob("sway-ipc.*.sock")), None))
        way = wait_for(lambda: next((x.name for x in self.rt.glob("wayland-*") if not x.name.endswith(".lock")), None))
        assert sock and way, "sway did not come up"
        self.env.update(SWAYSOCK=str(sock), WAYLAND_DISPLAY=way)

    def msg(self, *a):
        return subprocess.run(["swaymsg", "--", *a], env=self.env, capture_output=True, text=True)

    def grab(self, box="0,0 1200x400"):
        r = subprocess.run(["grim", "-g", box, "-t", "ppm", "-"], env=self.env, capture_output=True, check=True).stdout
        m = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", r)
        w, h = int(m[1]), int(m[2])
        return np.frombuffer(r, np.uint8, w * h * 3, m.end()).reshape(h, w, 3).astype(int)

    def stop(self):
        self.p.terminate()
        self.p.wait(10)
        shutil.rmtree(self.rt)


class App:
    def __init__(self, sway):
        self.p = subprocess.Popen([str(BIN)], env=sway.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.out = []
        threading.Thread(target=lambda: self.out.extend(iter(self.p.stdout.readline, "")), daemon=True).start()
        assert self.wait("frame 1 "), self.out

    def wait(self, text, n0=0):
        return wait_for(lambda: next((x for x in self.out[n0:] if text in x), None))

    def say(self, line, want):
        n0 = len(self.out)
        self.p.stdin.write(line + "\n")
        self.p.stdin.flush()
        r = self.wait(want, n0)
        assert r, (line, self.out[-5:])
        return r

    def stop(self):
        self.p.stdin.write("quit\n")
        self.p.stdin.flush()
        return self.p.wait(10)


def settled(sway):
    """The picture once two grabs 60 ms apart agree."""
    a = sway.grab()
    for _ in range(50):
        time.sleep(0.06)
        b = sway.grab()
        if (a == b).all():
            return b
        a = b
    raise SystemExit("the screen never settled")


def cells(g, y, n, w=100):
    return np.array([g[y, int(i * w + w // 2)] for i in range(n)])


def steps(g, y):
    """The biggest step between neighbouring pixels of a gradient row, per channel."""
    return np.abs(np.diff(g[y, :1200], axis=0)).max(0)


def run(name, lines, extra=()):
    s = Sway(lines)
    res = {}
    try:
        for e in extra:
            r = s.msg(*e)
            print(name, " ".join(e), "->", r.stdout.strip()[:200], r.stderr.strip()[:200])
        out = json.loads(subprocess.run(["swaymsg", "-t", "get_outputs", "-r"], env=s.env, capture_output=True, text=True).stdout)[0]
        print(name, "output:", {k: out.get(k) for k in ("hdr", "features", "color_profile", "render_bit_depth")})
        a = App(s)
        print("\n".join(x.strip() for x in a.out[:20]))
        for mode in ("srgb", "wide", "auto"):
            print(a.say(mode, f"mode {mode}").strip())
            res[mode] = settled(s)
            np.save(OUT / f"{name}-{mode}.npy", res[mode])
        a.say("photo srgb", "p3 false")
        a.say("srgb", "mode srgb")
        base = settled(s)
        a.say("wide", "mode wide")
        res["plain_photo_same"] = bool((settled(s) == base).all())
        res["base"] = base
        print(name, "program exit", a.stop())
    finally:
        s.stop()
    return res


DEEP = "output HEADLESS-1 render_bit_depth 10\n"  # as the owner's


def switches(cmd):
    """20 switches at 10 frames a second, every grab kept: the red patch and a UI colour tell the state."""
    s = Sway(DEEP)
    try:
        s.msg(*cmd)
        s.msg("output", "HEADLESS-1", "mode", "--custom", "1280x720@10Hz")
        a = App(s)
        a.say("wide", "mode wide")
        a.say("photo p3", "p3 true")
        p3 = settled(s)
        a.say("photo srgb", "p3 false")
        plain = settled(s)
        assert (p3 != plain).any()
        grabs, stop = [], threading.Event()
        box = "300,0 600x200"  # 6 of blik's own colours, and patches 2 to 5

        def loop():
            while not stop.is_set():
                grabs.append(s.grab(box))
        t = [threading.Thread(target=loop) for _ in range(4)]
        [x.start() for x in t]
        for i in range(20):
            a.say("photo p3" if i % 2 == 0 else "photo srgb", "p3 true" if i % 2 == 0 else "p3 false")
            time.sleep(0.35)
        stop.set()
        [x.join() for x in t]
        a.stop()
        cut = lambda g: g[0:200, 300:900]
        right = [cut(p3), cut(plain)]
        kinds = [next((k for k, r in enumerate(right) if (g == r).all()), None) for g in grabs]
        bad = [i for i, k in enumerate(kinds) if k is None]
        if bad:
            np.save(OUT / "bad.npy", grabs[bad[0]])
        return len(grabs), kinds.count(0), kinds.count(1), len(bad)
    finally:
        s.stop()


def live(cmd_on, cmd_off):
    """HDR switched off and on under a photo in `auto`, no input to the window: when does it follow?"""
    s = Sway(DEEP)
    try:
        s.msg(*cmd_on)
        a = App(s)
        a.say("auto", "mode auto")
        r = [("on", settled(s))]
        for name, cmd in (("off", cmd_off), ("on again", cmd_on)):
            n0, t0 = len(a.out), time.monotonic()
            s.msg(*cmd)
            told = wait_for(lambda: next((x for x in a.out[n0:] if "preferred: Done" in x), None), 1.0)
            ms = round((time.monotonic() - t0) * 1000)
            time.sleep(0.3)
            line = a.say("auto", "mode auto").strip()
            r.append((name, settled(s)))
            asked = [x.strip() for x in a.out[n0:] if x.startswith("asked")]
            print(f"live: hdr {name}: told without input {bool(told)} after {ms} ms; the next frame: {line}; {asked}")
        a.stop()
        return bool((r[0][1] == r[2][1]).all())
    finally:
        s.stop()


M_2020 = np.array([[0.6274038959, 0.3292830384, 0.0433130657], [0.0690972894, 0.9195403951, 0.0113623156],
                   [0.0163914389, 0.0880133079, 0.8955952532]])
M_P3 = np.array([[0.8224619687, 0.1775380313, 0.0], [0.0331941989, 0.9668058011, 0.0], [0.0170826307, 0.0723974407, 0.9105199286]])


def calculated(ext, output):
    """The screen's value of a colour given in sRGB's encoding past 0..1, decoded with gamma 2.2 as sway does."""
    lin = np.sign(ext) * np.abs(ext) ** 2.2
    if output == "hdr":
        y = np.clip(lin @ M_2020.T, 0, None) * 203 / 10000
        m1, m2, c1, c2, c3 = 2610 / 16384, 2523 / 32, 3424 / 4096, 2413 / 128, 2392 / 128
        return 255 * ((c1 + c2 * y ** m1) / (1 + c3 * y ** m1)) ** m2
    m = M_P3 if output == "device" else np.eye(3)
    return 255 * np.clip(lin @ m.T, 0, 1) ** (1 / 2.2)


HDR = ("output", "HEADLESS-1", "hdr", "on")
OUTPUTS = {"hdr": HDR, "device": ("output", "HEADLESS-1", "color_profile", "--device-primaries", "gamma22"), "plain": None}


def main():
    os.environ.update(LD_PRELOAD=str(HERE / "target/wide_output.so"), S36_SWAY=str(HERE / "target/sway"))
    if "--live" in sys.argv:
        print("live: the picture came back the same:", live(HDR, (*HDR[:3], "off")))
        return
    env = {k: v for k, v in os.environ.items() if k != "LD_PRELOAD"}
    table = subprocess.run([str(BIN), "--table"], check=True, capture_output=True, text=True, env=env).stdout
    ext = np.array([[float(v) for v in re.findall(r"\[([^\]]*)\]", x)[-1].split(",")]
                    for x in re.findall(r"^patch.*$", table, re.M)])
    for name, cmd in OUTPUTS.items():
        r = run(name, DEEP, extra=[cmd] if cmd else [])
        want = calculated(ext, name)
        print(f"== {name}\ncalculated   ", want.round(1).tolist())
        for m in ("srgb", "wide", "auto"):
            c = cells(r[m], 150, 8, 150)
            print(f"{m:5} patches", c.tolist(), "off by", np.abs(c - want).max(1).round(1).tolist())
        print("own colours, wide against today:", np.abs(cells(r["wide"], 50, 12) - cells(r["srgb"], 50, 12)).max(1).tolist())
        for m in ("wide", "auto"):
            d = np.abs(r[m][100:] - r["srgb"][100:]).max(2)
            print(f"photo, {m} against today: max {d.max()}, over 1 level {float((d > 1).mean()):.3f}")
        for y, what in ((250, "sky"), (350, "dark")):
            print(what, "steps today", steps(r["srgb"], y).tolist(), "wide", steps(r["wide"], y).tolist())
        print("sRGB photo the same in every mode:", r["plain_photo_same"], flush=True)
    print("switches on the HDR screen (grabs, p3, plain, wrong):", switches(HDR))
    print("live: the picture came back the same:", live(HDR, (*HDR[:3], "off")))


main()
