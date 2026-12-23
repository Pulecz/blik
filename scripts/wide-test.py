#!/usr/bin/env python
"""T-460, T-527 and T-526 acceptance test (DESIGN 30.1, 30.2): colours past sRGB and HDR's light reach the screen,
headless.

bench_kit's rig draws with gles2, and only sway's Vulkan renderer takes a wide window, so this test starts a
headless sway of its own (never the owner's screen). A headless output has no HDR; spikes/wide_colour/wide_output.c,
preloaded into a private copy of sway (the installed one carries a file capability and ignores a preload), says it
has. The renderer's path and every colour read here are sway's own; HDR on a real screen is the owner's to see.

It needs cc, wlroots' headers, a Vulkan device and grim, so it is not one of `just installed-test`'s suites: it runs
on this PC when wide.rs, wide_colour.rs, colour.rs or either hdr.rs moved. The whole of it, sway and blik too, runs
under 2 GB (rule 35).

BLIK=<a blik> picks the binary (default target/release/blik). usage: python -I scripts/wide-test.py [compare] [wide] [hdr]
"""

import json
import os
import re
import resource
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True  # importing suite_waits leaves no __pycache__ in scripts/
import suite_waits  # noqa: E402
from suite_waits import wait_for  # noqa: E402
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
from bench_kit.rig import display_render_node  # noqa: E402
from bench_kit.vkbd import VirtualKeyboard  # noqa: E402
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
TOOLS = ROOT / "target" / "wide-test"
SHIM = ROOT / "spikes" / "wide_colour" / "wide_output.c"
STRIP = (200, 100, 0)
P3 = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 255), (200, 100, 0), (120, 160, 90), (60, 40, 30), (90, 140, 210)]
W, H = 1280, 720
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + str(detail)) if not ok else ''}", flush=True)
    return ok


def tools():
    """The preload and the copy of sway, made anew when their sources are newer."""
    TOOLS.mkdir(parents=True, exist_ok=True)
    so, sway = TOOLS / "wide_output.so", TOOLS / "sway"
    if not so.exists() or so.stat().st_mtime < SHIM.stat().st_mtime:
        flags = subprocess.run(["pkg-config", "--cflags", "wlroots-0.20", "wayland-server"], check=True,
                               capture_output=True, text=True).stdout.split()
        subprocess.run(["cc", "-shared", "-fPIC", "-o", str(so), str(SHIM), *flags, "-ldl"], check=True)
    installed = Path(shutil.which("sway"))
    if not sway.exists() or sway.stat().st_mtime < installed.stat().st_mtime:
        subprocess.run(["cp", str(installed), str(TOOLS / "sway.new")], check=True)
        os.replace(TOOLS / "sway.new", sway)
    return so, sway


class Sway:
    def __init__(self, so, sway):
        self.dir = Path(tempfile.mkdtemp(prefix="blik-wide-", dir=os.environ["XDG_RUNTIME_DIR"]))
        conf = self.dir / "sway.conf"
        conf.write_text(f"output HEADLESS-1 mode --custom {W}x{H}@60Hz position 0 0 scale 1\n"
                        "output HEADLESS-1 render_bit_depth 10\ndefault_border none\nxwayland disable\n"
                        "swaybg_command -\n")
        self.env = {k: v for k, v in os.environ.items() if k not in ("WAYLAND_DISPLAY", "DISPLAY", "SWAYSOCK", "I3SOCK")}
        self.env.update(XDG_RUNTIME_DIR=str(self.dir), WLR_BACKENDS="headless", WLR_RENDERER="vulkan",
                        WLR_LIBINPUT_NO_DEVICES="1", WLR_RENDER_DRM_DEVICE=display_render_node(),
                        XDG_CURRENT_DESKTOP="sway")
        for n in ("CONFIG", "STATE", "DATA", "CACHE"):
            self.env[f"XDG_{n}_HOME"] = str(self.dir / n.lower())
        self.log = (self.dir / "sway.log").open("w")
        self.proc = subprocess.Popen([str(sway), "-c", str(conf)], env={**self.env, "LD_PRELOAD": str(so)},
                                     stdout=self.log, stderr=self.log)
        sock = wait_for(lambda: next(self.dir.glob("sway-ipc.*.sock"), None))
        way = wait_for(lambda: next((x.name for x in self.dir.glob("wayland-*") if x.suffix != ".lock"), None))
        if not (sock and way):
            raise RuntimeError(f"sway did not come up: {(self.dir / 'sway.log').read_text()[-400:]}")
        self.env.update(SWAYSOCK=str(sock), WAYLAND_DISPLAY=way)

    def msg(self, *command):
        subprocess.run(["swaymsg", "--", *command], env=self.env, check=True, capture_output=True)

    def hdr(self, on):
        self.msg("output", "HEADLESS-1", "hdr", "on" if on else "off")
        out = subprocess.run(["swaymsg", "-t", "get_outputs", "-r"], env=self.env, check=True, capture_output=True)
        if json.loads(out.stdout)[0]["hdr"] is not on:
            raise RuntimeError("the headless output did not switch HDR")

    def grab(self):
        r = subprocess.run(["grim", "-t", "ppm", "-"], env=self.env, capture_output=True, check=True).stdout
        m = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", r)
        w, h = int(m[1]), int(m[2])
        return np.frombuffer(r, np.uint8, w * h * 3, m.end()).reshape(h, w, 3).astype(int)

    def settled(self):
        """The screen once two grabs in a row are alike."""
        last = [self.grab()]

        def same():
            g = self.grab()
            ok = (g == last[0]).all()
            last[0] = g
            return ok
        if not wait_for(same, 5.0, 0.05):
            raise RuntimeError("the screen never settled")
        return last[0]

    def down(self):
        self.proc.terminate()
        self.proc.wait(10)
        self.log.close()
        shutil.rmtree(self.dir)


class Blik:
    def __init__(self, sway, setting, *pics, hdr="auto"):
        cfg = sway.dir / f"{setting}.toml"
        cfg.write_text(f'[view]\nwide_colour = "{setting}"\nhdr = "{hdr}"\n[ui]\nchrome = "full"\n[video]\nat_end = "stay"\nhint = "help"\n'
                       '[colors]\nbackground = "#54a0f0"\n')
        self.sock = sway.dir / "blik.sock"
        self.out = []
        self.proc = subprocess.Popen([str(BLIK), "--verbose", "--config", str(cfg), f"--input-ipc-server={self.sock}",
                                      *map(str, pics)], env=sway.env, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        threading.Thread(target=lambda: self.out.extend(iter(self.proc.stdout.readline, "")), daemon=True).start()

    def said(self, text, n0=0, timeout=8.0):
        return wait_for(lambda: next((x.strip() for x in self.out[n0:] if text in x), None), timeout)

    def ipc(self, *command):
        with socket.socket(socket.AF_UNIX) as k:
            k.settimeout(5)
            k.connect(str(self.sock))
            k.sendall(json.dumps({"command": command}).encode() + b"\n")
            return json.loads(k.makefile().readline())

    def quit(self):
        self.proc.terminate()
        return self.proc.wait(10)


def patches(g):
    """The middles of the eight patches; the photo is 1200 wide in the middle of the screen."""
    return np.array([g[H // 2, 40 + 75 + 150 * i] for i in range(8)])


def calculated():
    """P3 as sway's HDR output should hold it: PQ at 203 cd/m2 for white, from the published matrices."""
    p3 = np.array(P3) / 255
    lin = np.where(p3 <= 0.04045, p3 / 12.92, ((p3 + 0.055) / 1.055) ** 2.4)
    to_srgb = np.array([[1.2249401763, -0.2249401763, 0], [-0.0420569547, 1.0420569547, 0],
                        [-0.0196375546, -0.0786360455, 1.0982736001]])
    s = lin @ to_srgb.T
    code = np.sign(s) * np.where(np.abs(s) <= 0.0031308, np.abs(s) * 12.92, 1.055 * np.abs(s) ** (1 / 2.4) - 0.055)
    # sway reads an untagged window with gamma 2.2, and so blik writes a wide one
    screen = np.sign(code) * np.abs(code) ** 2.2
    to_2020 = np.array([[0.6274038959, 0.3292830384, 0.0433130657], [0.0690972894, 0.9195403951, 0.0113623156],
                        [0.0163914389, 0.0880133079, 0.8955952532]])
    y = (np.clip(screen @ to_2020.T, 0, None) * 203 / 10000) ** (2610 / 16384)
    return 255 * ((3424 / 4096 + 2413 / 128 * y) / (1 + 2392 / 128 * y)) ** (2523 / 32)


def pictures(where):
    prof = Image.open(ROOT / "crates/blik-core/testdata/colour-p3.png").info["icc_profile"]
    im = Image.new("RGB", (1200, 600))
    for i, c in enumerate(P3):
        im.paste(c, (i * 150, 0, i * 150 + 150, 600))
    wide, plain = where / "a-p3.png", where / "b-srgb.png"
    im.save(wide, icc_profile=prof)
    im.save(plain)
    return wide, plain


def panes(b, n0=0):
    """[(x, y, w, h)] of the compare's panes, the active one first, from the strips' lines: a pane reaches from the
    screen's top, or the strip above it, to its own strip."""
    strips = {}
    for line in b.out[n0:]:
        if m := re.match(r"blik: compare strip at (\d+),(\d+),(\d+),(\d+): (active|reference)", line):
            strips[m[5]] = tuple(int(v) for v in m.groups()[:4])
    if len(strips) < 2:
        raise RuntimeError(f"no two strips: {b.out[-6:]}")
    out = []
    for x, y, w, _ in (strips["active"], strips["reference"]):
        above = [sy + sh for sx, sy, _, sh in strips.values() if sy < y and sx == x]
        top = max(above, default=0)
        out.append((x, top, w, y - top))
    return out


def pane_patches(g, pane):
    """The middles of the eight patches of the 2:1 photo fitted into `pane`."""
    x, y, w, h = pane
    pw = min(w, 2 * h)
    return np.array([g[int(y + h / 2), int(x + (w - pw) / 2 + pw * (2 * i + 1) / 16)] for i in range(8)])


def off_by(a, b):
    return float(np.abs(a - b).max())


def run_bars(s, wide):
    """blik's own texts and icons beside a wide photo, against today's; the window is not fullscreen yet."""
    s.hdr(True)
    bars = {}
    for setting in ("off", "auto"):
        b = Blik(s, setting, wide)
        b.said("window colours BT.2020" if setting == "auto" else "colour: Display P3 -> sRGB")
        bars[setting] = s.settled()[:50]
        b.quit()
    check("the menu bar and the toolbar are on the screen", len(np.unique(bars["off"].reshape(-1, 3), axis=0)) > 20)
    d = np.abs(bars["auto"] - bars["off"]).max(2)
    over = int((d > 2).sum())
    # measured: 84 pixels, up to 10, all on the amber trash icon's soft edges, which the card blends
    check("their texts and icons are the same beside a wide photo", over <= 150 and d.max() <= 12,
          f"{over} pixels over 2, {d.max()} at most")


def run_compare(s, wide, plain, want):
    """T-527: a P3 photo beside an sRGB one, and beside a strip past the texture limit, which goes up shrunk."""
    s.hdr(True)
    strip = s.dir / "c-strip.png"
    Image.new("RGB", (300, 20000), STRIP).save(strip)
    kb = VirtualKeyboard(s.env)
    seen = {}
    for setting in ("off", "auto"):
        b = Blik(s, setting, wide, plain, strip)
        b.said("window colours BT.2020" if setting == "auto" else "colour: Display P3 -> sRGB")
        wait_for(lambda b=b: b.ipc("get_property", "focused")["data"] is True)
        n0 = len(b.out)
        kb.tap("d")
        check(f"{setting}: d opens the compare", b.said("compare strip at", n0) and b.said(": reference", n0), b.out[n0:])
        g = s.settled()
        active, reference = panes(b, n0)
        seen[setting] = [pane_patches(g, active), pane_patches(g, reference)]
        if setting == "auto":
            check("the window stays tagged as the compare opens", not any("window colours" in x for x in b.out[n0:]), b.out[n0:])
            held = threading.Thread(target=kb.tap, args=("b",), kwargs={"hold": 2.0})
            held.start()
            blinked = wait_for(lambda a=active: off_by(pane_patches(s.grab(), a), want) <= 2, 1.8, 0.05)
            held.join()
            check("b held: the P3 photo in the active pane's place, in its own colours", blinked)
            check("b let go: the sRGB photo is back",
                  wait_for(lambda a=active: off_by(pane_patches(s.grab(), a), seen["auto"][0]) == 0))
        n0 = len(b.out)
        b.ipc("playlist-next")
        b.said("c-strip.png", n0)
        g = s.settled()
        x, y, w, h = panes(b, n0)[0] if any("strip at" in v and ": active" in v for v in b.out[n0:]) and \
            any(": reference" in v for v in b.out[n0:]) else active
        seen[setting].append(g[y + h // 2, x + w // 2])
        if setting == "auto":
            n0 = len(b.out)
            kb.tap("d")
            check("d closes it: the sRGB strip alone takes the tag off", b.said("window colours sRGB", n0), b.out[n0:])
        check(f"{setting}: blik ends with 0 after a compare", b.quit() == 0)
    check("compare: 8 P3 colours in the reference's pane within 2 of the calculated value", off_by(seen["auto"][1], want) <= 2,
          f"{seen['auto'][1].tolist()} want {want.round(1).tolist()}")
    check("compare: the sRGB photo beside it is what it was within 2", off_by(seen["auto"][0], seen["off"][0]) <= 2,
          f"{seen['auto'][0].tolist()} was {seen['off'][0].tolist()}")
    # its colour is the photo's fifth patch
    check("compare: so is a strip taller than a texture", off_by(seen["off"][2], seen["off"][0][4]) <= 1
          and off_by(seen["auto"][2], seen["off"][2]) <= 2, (seen["auto"][2], seen["off"][2], seen["off"][0][4]))


# ---- HDR (T-526): the light of eight patches in nits, two ramps under them, black above for `i`
NITS = [(100, 100, 100), (203, 203, 203), (400, 400, 400), (0, 0, 0), (50, 0, 0), (20, 60, 30), (0, 0, 50), (120, 80, 60)]
K = np.array([0.2627, 0.6780, 0.0593])  # BT.2020's luma
PATCH_Y, RAMP_Y = 420, 560


def pq(nits):
    y = (np.clip(np.asarray(nits, float), 0, None) / 10000) ** (2610 / 16384)
    return ((3424 / 4096 + 2413 / 128 * y) / (1 + 2392 / 128 * y)) ** (2523 / 32)


def hlg(nits):
    """The same light as an HLG file for a 1000 nits screen says it (BT.2100: OOTF of 1.2, then the OETF)."""
    light = np.asarray(nits, float) / 1000
    seen = np.clip(light @ K, 1e-9, None)[..., None]
    e = light * seen ** (1 / 1.2 - 1)
    a, b, c = 0.17883277, 0.28466892, 0.55991073
    return np.where(e <= 1 / 12, np.sqrt(3 * e), a * np.log(np.clip(12 * e - b, 1e-9, None)) + c)


def light():
    f = np.zeros((H, W, 3))
    for i, p in enumerate(NITS):
        f[PATCH_Y:RAMP_Y, i * 160:(i + 1) * 160] = p
    f[RAMP_Y:] = (np.linspace(0, 1, W) ** 3 * 400)[None, :, None]
    return f


def video(path, codes, trc):
    """A still HEVC clip of `codes` (R'G'B' 0..1 in BT.2020); returns what a player reads out of it. Not lossless:
    vaapi drew such a clip in pieces, and the card's decoder is what blik uses."""
    y = codes @ K
    yuv = [np.round(64 + 876 * y), np.round(512 + 896 * (codes[..., 2] - y) / 1.8814),
           np.round(512 + 896 * (codes[..., 0] - y) / 1.4746)]
    raw = b"".join(p.astype("<u2").tobytes() for p in (yuv[0], yuv[1][::2, ::2], yuv[2][::2, ::2]))
    x265 = (f"log-level=error:qp=1:repeat-headers=1:colorprim=bt2020:transfer={trc}:colormatrix=bt2020nc:range=limited"
            + (":hdr10=1:master-display=G(8500,39850)B(6550,2300)R(35400,14600)WP(15635,16450)L(10000000,1):max-cll=1000,100"
               if trc == "smpte2084" else ""))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "yuv420p10le", "-s", f"{W}x{H}", "-r", "30",
                    "-color_primaries", "bt2020", "-color_trc", trc, "-colorspace", "bt2020nc", "-color_range", "tv", "-i", "-",
                    "-c:v", "libx265", "-preset", "ultrafast", "-x265-params", x265, str(path)], input=raw * 30, check=True)
    y, cb, cr = (yuv[0] - 64) / 876, (yuv[1] - 512) / 896, (yuv[2] - 512) / 896
    r, b = y + 1.4746 * cr, y + 1.8814 * cb
    return np.clip(np.stack([r, (y - K[0] * r - K[2] * b) / K[1], b], -1), 0, 1)


def photo(path, codes, trc):
    """A lossless AVIF with a colour tag; 9 is BT.2020, 16 PQ and 18 HLG (H.273)."""
    png = path.with_suffix(".png")
    Image.fromarray(np.round(codes * 255).astype(np.uint8)).save(png)
    subprocess.run(["avifenc", "-s", "10", "-l", "--cicp", f"9/{trc}/0", str(png), str(path)], check=True, capture_output=True)
    png.rename(path.with_suffix(".made"))  # not a picture of the folder


def spots(g):
    return np.array([g[PATCH_Y + 40:RAMP_Y - 40, i * 160 + 40:i * 160 + 120].reshape(-1, 3).mean(0) for i in range(8)])


def alike(g, r):
    """The same picture; a video paused at another frame of the clip is off by the codec's 1."""
    return bool(np.abs(g - r).max() <= 1)


def where(g, r):
    """How two screens differ: how many pixels, by how much, in which rectangle."""
    d = np.abs(g - r).max(2)
    y, x = np.nonzero(d)
    return f"{len(y)} pixels, {d.max()} at most, x {x.min()}..{x.max()} y {y.min()}..{y.max()}" if len(y) else "alike"


def ramp_off(g, want):
    """The worst 8 x 8 block of the ramp: a step mpv did not dither, or a wrong curve."""
    b = [x[RAMP_Y + 8:RAMP_Y + 72].reshape(8, 8, W // 8, 8, 3).mean((1, 3)) for x in (g.astype(float), want * 255.0)]
    return float(np.abs(b[0] - b[1]).max())


def run_switches(b, s, kb, right):
    """Every screen between an HDR and an SDR file is one of the two: never one in the other's colours."""
    kinds, off, stop = {}, [], threading.Event()

    def judge(g):  # judged and dropped (rule 35: S37 kept them, 33 GB)
        v = g[PATCH_Y:]
        for name, r in right.items():
            d = np.abs(v - r[PATCH_Y:])
            # the last SDR frame may stand while the window is in PQ already: the same look, coarser codes
            if d.max() <= 3 or (name == "sdr" and d.mean() < 0.5 and d.max() <= 8):
                return name
        if v.max() <= 1:
            return "black"
        off.append(min((round(float(np.abs(v - r[PATCH_Y:]).mean()), 2), name) for name, r in right.items()))
        return "wrong"

    def loop():
        while not stop.is_set():
            k = judge(s.grab())
            kinds[k] = kinds.get(k, 0) + 1
    t = threading.Thread(target=loop)
    t.start()
    try:
        for i in range(10):
            name = "sdr" if i % 2 == 0 else "hdr"
            n = kinds.get(name, 0)
            b.ipc("playlist-next" if name == "sdr" else "playlist-prev")
            if not wait_for(lambda name=name, n=n: kinds.get(name, 0) > n + 1, 6.0, 0.01):
                raise RuntimeError(f"switch {i} to {name} never came right: {kinds} {off[:3]}")
    finally:
        stop.set()
        t.join()
    check("10 changes between an HDR and an SDR video: no screen in wrong colours", not kinds.get("wrong"), (kinds, off[:4]))


def run_hdr(s):
    # mpv's tone mapping follows the light of the frames before: the same paused picture moved by up to 11 levels
    conf = s.dir / "config" / "blik" / "mpv" / "mpv.conf"
    conf.parent.mkdir(parents=True)
    conf.write_text("hdr-compute-peak=no\n")
    lit = light()
    clips = {n: s.dir / f"{n}" for n in ("1-pq.mkv", "2-sdr.mkv", "3-hlg.mkv", "4-pq.avif", "5-hlg.avif", "6-srgb.png")}
    want = video(clips["1-pq.mkv"], pq(lit), "smpte2084")
    want_hlg = pq(lit)
    video(clips["3-hlg.mkv"], hlg(lit), "arib-std-b67")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"smptehdbars=s={W}x{H}:r=30:d=1", "-vf",
                    "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-qp", "0", "-color_primaries",
                    "bt709", "-color_trc", "bt709", "-colorspace", "bt709", str(clips["2-sdr.mkv"])], check=True)
    photo(clips["4-pq.avif"], pq(lit), 16)
    photo(clips["5-hlg.avif"], hlg(lit), 18)
    Image.new("RGB", (600, 400), STRIP).save(clips["6-srgb.png"])
    kb = VirtualKeyboard(s.env)
    order = list(clips.values())
    seen = {}
    for hdr in ("off", "auto"):
        s.hdr(True)
        b = Blik(s, "auto", *order, hdr=hdr)
        if hdr == "auto":
            check("an HDR video on an HDR screen is drawn as HDR", b.said("video drawn as HDR"), b.out[-8:])
            check("and the window is tagged PQ", b.said("window colours BT.2020 PQ"), b.out[-8:])
        else:
            b.said("vpass")
        wait_for(lambda b=b: b.ipc("get_property", "focused")["data"] is True)
        wait_for(lambda: np.ptp(s.grab()[PATCH_Y:]) > 60)
        b.ipc("set_property", "pause", True)  # the time in `i` stands still; it holds for the files after it
        wait_for(lambda b=b: b.ipc("get_property", "pause")["data"] is True)
        seen[hdr, 1] = s.settled()
        kb.tap("i")
        wait_for(lambda k=(hdr, 1): (s.grab()[:PATCH_Y] != seen[k][:PATCH_Y]).any())
        seen[hdr, "i"] = s.settled()[:PATCH_Y]
        says = b.said("video info:") or ""
        check(f"hdr = {hdr}: i says what is done with it", ("HDR pq bt.2020" in says) and ("-> SDR" in says) == (hdr == "off"), says)
        kb.tap("i")
        wait_for(lambda k=(hdr, 1): alike(s.grab(), seen[k]))
        for i in range(2, 7):
            n0 = len(b.out)
            before = s.grab()
            b.ipc("playlist-next")
            wait_for(lambda before=before: (s.grab() != before).any())
            if hdr == "auto" and i in (2, 6):
                check(f"{order[i - 1].name}: an SDR file takes the tag off", b.said("window colours sRGB", n0), b.out[n0:])
            if hdr == "auto" and i in (4, 5):
                check(f"{order[i - 1].name}: decoded for HDR", b.said(", HDR", n0), b.out[n0:])
            seen[hdr, i] = s.settled()
        if hdr == "auto":
            for _ in range(5):
                n0 = len(b.out)
                b.ipc("playlist-prev")
            wait_for(lambda: alike(s.grab(), seen["auto", 1]))
            g = s.settled()
            check("back on the first video its pixels are what they were", alike(g, seen["auto", 1]), where(g, seen["auto", 1]))
            run_switches(b, s, kb, {"hdr": seen["auto", 1], "sdr": seen["auto", 2]})
            wait_for(lambda: alike(s.grab(), seen["auto", 1]))
            n0 = len(b.out)
            s.hdr(False)
            kb.tap("i")  # a paused window draws no frame by itself, and learns of the screen at its next one
            kb.tap("i")
            check("HDR switched off on the screen: the video goes back to SDR", b.said("video drawn as SDR", n0), b.out[n0:])
            seen["auto", "plain"] = s.settled()
            n0 = len(b.out)
            s.hdr(True)
            kb.tap("i")
            kb.tap("i")
            check("switched on again: HDR again", b.said("video drawn as HDR", n0), b.out[n0:])
            wait_for(lambda: alike(s.grab(), seen["auto", 1]))
            g = s.settled()
            check("with the same pixels", alike(g, seen["auto", 1]), where(g, seen["auto", 1]))
        else:
            for _ in range(5):
                b.ipc("playlist-prev")
            wait_for(lambda: alike(s.grab(), seen["off", 1]))
            s.hdr(False)
            wait_for(lambda: not alike(s.grab(), seen["off", 1]))
            seen["off", "plain"] = s.settled()
        check(f"hdr = {hdr}: blik ends with 0", b.quit() == 0)
    codes = np.array([want[PATCH_Y + 60, i * 160 + 80] for i in range(8)]) * 255
    made = np.array([want_hlg[PATCH_Y + 60, i * 160 + 80] for i in range(8)]) * 255
    for i, exact, within in ((1, codes, 2), (3, made, 2), (4, made, 2), (5, made, 2)):
        got = spots(seen["auto", i])
        check(f"{order[i - 1].name}: 8 patches of known light within {within} of the calculated code", off_by(got, exact) <= within,
              f"off by {np.abs(got - exact).max(1).round(1).tolist()}")
        check(f"{order[i - 1].name}: and not what hdr = off shows", off_by(spots(seen["off", i]), exact) > 10)
    worst = ramp_off(seen["auto", 1], want)
    check("the video's ramp has no steps: every 8 x 8 block within 1", worst <= 1, worst)
    for i in (2, 6):
        check(f"{order[i - 1].name}: to the pixel what hdr = off shows", (seen["auto", i] == seen["off", i]).all())
    check("on a plain screen the HDR video is what hdr = off shows",
          alike(seen["auto", "plain"], seen["off", "plain"]), where(seen["auto", "plain"], seen["off", "plain"]))
    ours, today = seen["auto", "i"], seen["off", "i"]
    rows = np.nonzero((today.max(2) >= today.max() - 1).any(1))[0]
    last = rows[np.nonzero(np.diff(rows) > 3)[0][-1] + 1]  # the colour line, which says "-> SDR" in one of them
    ours, today = ours[:last - 4], today[:last - 4]
    text = today.max(2) >= today.max() - 1
    check("i over an HDR video: its text is on the screen", text.sum() > 300, int(text.sum()))
    d = np.abs(ours - today).max(2)
    check("and as bright as today within 2", d[text].max() <= 2, (d[text].max(), today.max(), ours.max()))
    # what is left are the letters' soft edges, which the card mixes in PQ
    lit = today.max(2) > 1
    over = int((d > 3).sum())
    check("i's plate and letters: at most a tenth of their pixels, soft edges, off by more than 3", over <= lit.sum() / 10,
          f"{over} of {int(lit.sum())}, {d.max()} at most")
    print(f"      off by more than 3: {over} of {int(lit.sum())}, {d.max()} at most")


def run(s, parts):
    wide, plain = pictures(s.dir)
    if "wide" in parts:
        run_bars(s, wide)
    s.msg("for_window", "[app_id=\"blik\"]", "fullscreen", "enable")
    if "compare" in parts:
        run_compare(s, wide, plain, calculated())
    if "wide" in parts:
        run_wide(s, wide, plain, calculated())
    if "hdr" in parts:
        run_hdr(s)


def run_wide(s, wide, plain, want):
    seen = {}
    for setting in ("off", "auto"):
        s.hdr(True)
        b = Blik(s, setting, wide, plain)
        n0 = 0
        if setting == "auto":
            check("on an HDR screen the photo is decoded for BT.2020", b.said("colour: Display P3, wide"), b.out[-6:])
            check("blik says that the screen is in HDR", b.said("wide colour: the screen is in HDR: wide"), b.out[-6:])
            check("the window is tagged", b.said("window colours BT.2020"), b.out[-6:])
        else:
            b.said("colour: Display P3 -> sRGB")
        seen[setting, "p3"] = s.settled()
        n0 = len(b.out)
        b.ipc("playlist-next")
        b.said("showing", n0)
        if setting == "auto":
            check("an sRGB photo takes the tag off", b.said("window colours sRGB", n0), b.out[n0:])
        seen[setting, "srgb"] = s.settled()
        if setting == "auto":
            n0 = len(b.out)
            b.ipc("playlist-prev")
            check("and the wide one puts it on again", b.said("window colours BT.2020", n0), b.out[n0:])
            check("with the same pixels as before", (s.settled() == seen["auto", "p3"]).all())
            s.hdr(False)
            n0 = len(b.out)
            b.ipc("playlist-next")
            b.said("showing", n0)
            n0 = len(b.out)
            b.ipc("playlist-prev")
            check("HDR switched off: the photo is decoded for sRGB again", b.said("colour: Display P3 -> sRGB", n0), b.out[n0:])
            seen["auto", "plain"] = s.settled()
        check(f"{setting}: blik ends with 0", b.quit() == 0)
    got = patches(seen["auto", "p3"])
    check("8 P3 colours reach the HDR screen within 2 of the calculated value", off_by(got, want) <= 2,
          f"{got.tolist()} want {want.round(1).tolist()}")
    today = patches(seen["off", "p3"])
    check("and are not what sRGB shows", off_by(today, want) > 20, today.tolist())
    check("blik's own background is the same within 1 beside a wide photo",
          off_by(seen["auto", "p3"][5, 5], seen["off", "p3"][5, 5]) <= 1,
          (seen["auto", "p3"][5, 5], seen["off", "p3"][5, 5]))
    check("an sRGB photo is the same to the pixel", (seen["auto", "srgb"] == seen["off", "srgb"]).all())
    for setting in ("off", "on"):
        b = Blik(s, setting, wide, plain)
        b.said("window colours BT.2020" if setting == "on" else "colour: Display P3 -> sRGB")
        seen[setting, "plain"] = s.settled()
        b.quit()
    check("on a plain screen auto shows today's photo to the pixel", (seen["auto", "plain"] == seen["off", "plain"]).all())
    d = off_by(patches(seen["on", "plain"]), patches(seen["off", "plain"]))
    check("\"on\" tags it there too, within the trial's 6 levels", 0 < d <= 6, d)


def main():
    if bad := suite_waits.sleep_guard(Path(__file__).read_text()):
        print(f"FAIL  a bare sleep: {bad}", file=sys.stderr)
        return 2
    if not BLIK.exists():
        print(f"no {BLIK} (just bench-build)", file=sys.stderr)
        return 2
    parts = sys.argv[1:] or ["wide", "compare", "hdr"]
    s = Sway(*tools())
    try:
        run(s, parts)
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, sway still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        s.down()
    failed = [n for n, ok in RESULTS if not ok]
    print(f"\npeak memory of the test itself: {resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024:.0f} MB", end="")
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    if "WIDE_TEST_CAPPED" not in os.environ:
        os.execvp("systemd-run", ["systemd-run", "--user", "--scope", "--quiet", "-p", "MemoryMax=2G", "-p", "MemorySwapMax=0",
                                  "env", "WIDE_TEST_CAPPED=1", sys.executable, "-I", __file__, *sys.argv[1:]])
    sys.exit(main())
