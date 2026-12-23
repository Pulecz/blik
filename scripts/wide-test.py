#!/usr/bin/env python
"""T-460 and T-527 acceptance test (DESIGN 30.1): colours past sRGB reach the screen, headless.

bench_kit's rig draws with gles2, and only sway's Vulkan renderer takes a wide window, so this test starts a
headless sway of its own (never the owner's screen). A headless output has no HDR; spikes/wide_colour/wide_output.c,
preloaded into a private copy of sway (the installed one carries a file capability and ignores a preload), says it
has. The renderer's path and every colour read here are sway's own; HDR on a real screen is the owner's to see.

It needs cc, wlroots' headers, a Vulkan device and grim, so it is not one of `just installed-test`'s suites: it runs
on this PC when wide.rs, wide_colour.rs or colour.rs moved.

BLIK=<a blik> picks the binary (default target/release/blik). usage: python -I scripts/wide-test.py
"""

import json
import os
import re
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
    def __init__(self, sway, setting, *pics):
        cfg = sway.dir / f"{setting}.toml"
        cfg.write_text(f'[view]\nwide_colour = "{setting}"\n[ui]\nchrome = "full"\n[colors]\nbackground = "#54a0f0"\n')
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


def run(s):
    wide, plain = pictures(s.dir)
    run_bars(s, wide)
    s.msg("for_window", "[app_id=\"blik\"]", "fullscreen", "enable")
    want = calculated()
    run_compare(s, wide, plain, want)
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
    s = Sway(*tools())
    try:
        run(s)
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, sway still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        s.down()
    failed = [n for n, ok in RESULTS if not ok]
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
