#!/usr/bin/env python
"""T-090 / T-098 acceptance test: the histogram plugin in blik's `i` info overlay.

Runs blik in bench_kit's private headless sway (never the owner's screen), on a generated
one-colour picture (red 200, green 120, blue 60: three spikes the curves cannot hide), with scratch config folders. Keys go through the kit's virtual keyboard, each after a
focus guard. Three windows:
- A: `i` shows the overlay; blik's --verbose line says the plugin ran without an error, and a grim
  shot of the overlay's corner holds the red, green and blue curves;
- B: `[plugins] histogram = false` (and `colours = false`: a swatch of the picture's own colour
  lies near the red curve's): `i` shows no histogram (no line, no curves);
- C: `[plugins] wasm = false`: the same.
- D, E (T-100): a JPEG taken at 1/8 s at 50 mm (35 mm equivalent): `i` runs the shake plugin and
  its line reads "shake risk: 1/8 s at 50 mm"; with `[plugins] shake = false` it does not run.
- F, G (T-099): a horizon turned 3 degrees clockwise: `i` runs the tilt plugin, which measures 2.5 to
  3.5 degrees and gives the hint "tilted 3.0 degrees clockwise"; with `[plugins] tilt = false` it
  does not run.
- H, I (T-095): a JPEG whose EXIF says Google Pixel 8a, Software "HDR+ 1.0.540532219zd": `i` runs
  the phone plugin, its line reads "phone processing: Google (HDR+ multi-frame merge)"; with
  `[plugins] phone = false` it does not run.
- J, K (T-103): a frame of five colour bands (40, 25, 15, 12 and 8 %): `i` runs the colours plugin,
  its line holds the five colours, and a grim shot holds each colour in its swatch box, the largest
  share first (blik's --verbose line says where the boxes are); with `[plugins] colours = false` it
  does not run.
- L, M, N (T-102): a screen drawn with PIL's font (a title bar, a sidebar, rows of text) as PNG:
  `i` says "looks like a screenshot"; the same screen as a JPEG carrying a camera's EXIF: no line
  (a camera's EXIF wins); with `[plugins] screenshot = false` the plugin does not run.
- O, P (T-096, built in): a picture with an `<image>.xmp` sidecar (Rating 4, Label Blue): `i`
  reads it, the line is "XMP: rated 4 of 5, label Blue"; with `[plugins] xmp = false` it is not
  read.
- Q, R (T-093): three `.cube` files in the scratch config's `luts/` (a 17-point invert, a broken
  one, a 2-point identity) on the one-colour picture: shift+l three times shows the inverted
  colour (55, 135, 195), then the picture's own, then off; the broken file is named with its
  problem and skipped; with `[plugins] lut = false` no LUT is applied.
- S, T (T-092): a folder of two pictures, a sharp step from grey 60 to grey 190 with a blown and
  a crushed patch, then the same step blurred by a Gaussian of 3 pixels: shift+f puts green on the
  sharp edge, red on the blown patch, blue on the crushed one; Right shows the blurred step with
  no green; shift+f again and Left: the sharp step without marks. With `[plugins] peaking = false`
  shift+f marks nothing.
- U, V, W (T-091): a checkerboard of 16 px squares (grey 40 and 220), then the same blurred by a
  Gaussian of 3 pixels: `i` runs the assess plugin, its line reads "sharp N, mean ..., noise ...",
  and the sharp board's N is more than ten times the blurred one's; with `[plugins] assess = false`
  it does not run.
- X, Y, Z (T-164): a folder of six checkerboards blurred by 0 to 5 pixels, named against their
  blur: alt+m before any pass refuses with its line; shift+o measures all six (the longest frame
  under 33 ms), keeps the cursor on its picture and orders them sharpest first (read over the
  socket); alt+m on the third marks exactly the three blurrier ones and shift+m clears them;
  shift+o three times more (by colour, by time, then the list) goes back to the folder's order. With
  `[plugins] assess = false` shift+o goes straight to the time order, says why, and measures nothing.
- FA .. FE (T-200, D-279): a folder of six (two rated, one rated and labelled, one labelled, one
  rejected, a text screen): ctrl+f shows the rated two, then the labelled two (a move there moves
  only a shown picture, u brings it back), then all but the screen, then all six in the folder's
  order.
- CO (T-232, D-280): a folder of blue, grey, red, green and yellow pictures: shift+o twice orders them
  by colour (red, yellow, green, blue, then the grey), then by time, then back to the folder's order.
- SA, SB, SC (T-330, D-341 R2): a folder of seven white pictures, five with sidecar ratings 1 to 5,
  one unrated, one rejected: alt+f steps `rated` 2+ (4 of 7), 3+, 4+, 5+ (r5 alone, over the
  socket) and back to 1+ (5 of 7); in the grid the five rated cells show a dark plate with light ink
  in a grim shot where blik's --verbose line says, the unrated and rejected cells none at that
  place; with `[grid] stars = false` no cell shows one.
- TI, TB (T-327, D-341 R4): five JPEGs whose EXIF capture times run against their names and a PNG with
  no EXIF whose file time falls between them: with `[plugins] assess = false` shift+o orders them by
  time (the PNG by its file time), the pass line counts 5 by EXIF and 1 by file time, shift+o again
  goes back to the folder's order; TB times the pass over bench/images/public-camera (a B-n).
- TG (T-328, D-341 R5): seven JPEGs whose capture times make three groups at `group_gap_s = 3` (4, 2 and 1
  pictures, two of them at one second): ctrl+right outside the time order says it needs it; in the
  time order ctrl+right / ctrl+left land on each group's first picture, from inside a group too,
  stop at both ends, and the grid draws its bars before cells 5 and 7.
- BQ, BR (T-199, D-287): a photo-like frame (blurred grain, coloured blocks): `i` runs the
  brisque plugin, its line reads "BRISQUE N (0 best, 100 worst)"; with `[plugins] brisque = false`
  it does not run.
- IV (T-106, D-282): a JPEG with a camera's EXIF and a sidecar: the first i shows the short view
  (no camera line, no plugin ran), the second the full one (camera, exposure, aperture, ISO, focal
  length, capture date, rating, label), the third hides it; in the grid i shows the selected
  picture's panel with its size from the header.
- RN (T-227, D-281): three JPEGs with EXIF capture dates (one with an `.xmp` beside it) and a PNG
  without one: m on two, F2 shows the plan (2 images, 1 companion), Esc drops it (nothing moved);
  F2 again and Enter renames both and the sidecar by the default pattern, the list follows; u puts
  the old names back, U renames again; F2 on the PNG says it has no capture date.
- DF (T-338): the same kind of files; m on two, the palette's `date folders` + Enter shows the count
  line (2 images, 1 companion, 2 folders) and moves nothing; Esc drops it; again, and a second Enter
  moves both and the sidecar into `%Y/%Y-%m-%d` folders under their own, the list follows; u puts
  them back.
- FX (T-337): two JPEGs turned by EXIF (orientation 6, a camera's Make); m on both; for each of
  optimize, strip, orient and recompress the palette's row + Enter shows its confirm line (2 files,
  the export folder, u deletes the copies) and writes nothing; a second Enter writes the two copies
  into `export/`, the sources unchanged; u deletes them. Esc drops a confirm line once. recompress
  without cjxl names the missing tool instead.

CASES=list runs only the 0.6.83 list cases (the filter, the colour order, F2, the info levels);
CASES=brisque only BQ, BR.

BLIK=<a blik built with the `wasm` feature> picks the binary (default target/release/blik).
usage: python -I scripts/plugin-test.py
"""

import os
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True  # importing suite_waits leaves no __pycache__ in scripts/
import launch_ledger  # noqa: E402 - T-241's inventory
import suite_waits  # noqa: E402
from suite_waits import frames_after, hold, key_done  # noqa: E402
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SCRATCH = ROOT / "bench" / "scratch" / "plugin"
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
RESULTS = []
# D-314 (T-276): installed-test runs the suites side by side with SUITE_TIMED=skip, then the timing checks
# alone with SUITE_TIMED=only: here sharpness_cases (X: the window thread's work per frame during the pass)
TIMED = os.environ.get("SUITE_TIMED", "all")


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    launch_ledger.check()
    # a detail may be any value (a tuple of the read state): str() it, or a FAIL raises instead of printing
    print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + str(detail)) if detail and not ok else ''}", flush=True)
    return ok


def wait_for(pred, timeout=10.0, period=0.02):
    return suite_waits.wait_for(pred, timeout, period)


def pos_is(sock, i, timeout):
    """True once the socket reports playlist-pos `i`."""
    return wait_for(lambda: (ipc(sock, "get_property", "playlist-pos") or {}).get("data") == i, timeout)


class Blik:
    def __init__(self, env, *args):
        self.out = []
        self.proc = subprocess.Popen([str(BLIK), "--verbose", *args], env=env, cwd=SCRATCH,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                     start_new_session=True)
        launch_ledger.started(self.proc.pid, "blik")
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        for line in self.proc.stdout:
            self.out.append(line.rstrip("\n"))

    def line(self, prefix):
        return next((l for l in self.out if l.startswith(prefix)), None)

    def lines(self, prefix):
        return [l for l in self.out if l.startswith(prefix)]

    def stop(self):
        """By the recorded pid only (never by name)."""
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(3)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(3)


def focused_pid(drv):
    import json  # noqa: PLC0415
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True,
                                     text=True, check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("focused"):
            return n.get("pid")
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def curves(drv):
    """How many pixels of the overlay's corner are near each curve colour (red, green, blue)."""
    from PIL import Image  # noqa: PLC0415
    shot = SCRATCH / "shot.png"
    subprocess.run(["grim", str(shot)], env=drv, check=True)
    raw = Image.open(shot).convert("RGB").crop((0, 0, 460, 360)).tobytes()
    shot.unlink()
    want = [(240, 90, 90), (90, 220, 110), (100, 150, 255)]
    counts = [0, 0, 0]
    for k in range(0, len(raw), 3):
        px = raw[k:k + 3]
        for i, c in enumerate(want):
            if all(abs(a - b) <= 40 for a, b in zip(px, c)):
                counts[i] += 1
    return counts


def swatch_pixels(drv, b, since=0):
    """The colour inside each of the five swatch boxes, where blik's --verbose line after line `since`
    says they are."""
    import re  # noqa: PLC0415
    from PIL import Image  # noqa: PLC0415

    def drawn_lines():
        return [x for x in b.out[since:] if x.startswith("blik: swatches drawn at")]
    # the last place said: the swatches move down as the lines above them come in (T-210)
    wait_for(drawn_lines, 3)
    drawn = (drawn_lines() or [None])[-1]
    m = re.search(r"at (\d+) (\d+), boxes \d+ x \d+ every (\d+)", drawn or "")
    if m is None:
        return None
    x, y, step = (int(v) for v in m.groups())
    shot = SCRATCH / "shot.png"
    subprocess.run(["grim", str(shot)], env=drv, check=True)
    img = Image.open(shot).convert("RGB")
    shot.unlink()
    return [img.getpixel((x + k * step + 5, y + 5)) for k in range(5)]


def info_window(rig, kb, name, plugins, shown, want, look):
    """blik on `shown` with `plugins` in its config: i twice (the full view, T-106), then the first
    --verbose line starting with `want` (None when none came in 3 s) and what `look` reads."""
    drv = rig.driver_env()
    env = rig.env_for(f"blik-{name}", fresh=True)
    conf = SCRATCH / f"{name}.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n' + plugins)
    b = Blik(env, "--config", str(conf), str(shown))
    try:
        check(f"{name}: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
        if not check(f"{name}: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5)):
            return None, None
        # T-106: the plugins show in the full view, the second i
        kb.tap("i")
        wait_for(lambda: b.line("blik: info short"), 3)
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError(f"{name}: blik is not focused - the second i not sent")
        kb.tap("i")
        line = wait_for(lambda: b.line(want), 3)
        if line:  # the frame after the plugin's line drawn: its swatches on screen
            frames_after(b, b.out.index(line), 2, 1.2)
        return line, look(drv, b)
    finally:
        b.stop()


# T-273: the plugin kinds whose `blik: plugin KIND` line comes for every picture in the full view, with every
# plugin on (blik-core's plugin_jobs; lut and peaking are keys, not overlay plugins)
PLUGIN_KINDS = ("histogram", "colours", "screenshot", "tilt", "assess", "brisque", "shake", "phone")


def since(b, n0, prefix):
    """The first line after line `n0` starting with `prefix`, and its index: (None, None) when none."""
    out = list(b.out)
    return next(((i, x) for i, x in enumerate(out[n0:], n0) if x.startswith(prefix)), (None, None))


def info_walk(rig, kb, name, plugins, cases, kinds):
    """T-273: one blik over `cases` ((case, picture, want, look), copied in that order into one folder) with
    `plugins` in its config: i twice (the full view, T-106), then each picture in turn (Right). On each it waits
    for the `blik: plugin KIND` line of every kind in `kinds` before the next picture, so all of a picture's
    lines come after its switch and before the next (a finished job's line prints whatever picture it was
    for). Returns {case: (the first `want` line since the switch or None after 3 s, what `look` reads)} and
    the launch's whole output; a case whose `want` is None waits for no line (checked over the output)."""
    import shutil  # noqa: PLC0415
    drv = rig.driver_env()
    env = rig.env_for(f"blik-{name}", fresh=True)
    folder = SCRATCH / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    shown = []
    for k, (case, pic, _want, _look) in enumerate(cases):
        dst = folder / f"{k:02d}-{case}-{pic.name}"
        shutil.copyfile(pic, dst)
        if Path(f"{pic}.xmp").exists():
            shutil.copyfile(f"{pic}.xmp", f"{dst}.xmp")
        shown.append(dst)
    conf = SCRATCH / f"{name}.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n' + plugins)
    b = Blik(env, "--config", str(conf), str(shown[0]))
    got, complete = {}, 0
    try:
        check(f"{name}: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
        if not check(f"{name}: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5)):
            return got, list(b.out)
        # T-106: the plugins show in the full view, the second i
        kb.tap("i")
        wait_for(lambda: b.line("blik: info short"), 3)
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError(f"{name}: blik is not focused - the second i not sent")
        kb.tap("i")
        n0 = 0  # the first picture's lines: every line since the start
        for k, (case, _pic, want, look) in enumerate(cases):
            if k:
                if focused_pid(drv) != b.proc.pid:
                    raise RuntimeError(f"{name}: blik is not focused - Right to {case} not sent")
                n0 = len(b.out)
                kb.tap("Right")
                wait_for(lambda: since(b, n0, f"blik: showing {shown[k]} ")[1], 5)
            if wait_for(lambda: all(since(b, n0, f"blik: plugin {kind} ")[1] for kind in kinds), 5):
                complete += 1
            if want is None:  # a case checked over the whole output (`off`): no line awaited
                got[case] = (None, look(drv, b, n0))
                continue
            i, line = since(b, n0, want)
            if line is None:
                wait_for(lambda: since(b, n0, want)[1], 3)
                i, line = since(b, n0, want)
            if line:  # the frame after the plugin's line drawn: its swatches on screen
                frames_after(b, i, 2, 1.2)
            got[case] = (line, look(drv, b, i or n0))
        check(f"{name}: each picture's {len(kinds)} plugin line(s) came before the next picture "
              f"({complete} of {len(cases)})", complete == len(cases), str(complete))
        return got, list(b.out)
    finally:
        b.stop()


def brisque_picture():
    """BQ's photo-like frame (smooth grain, edges)."""
    from PIL import Image, ImageDraw, ImageFilter  # noqa: PLC0415
    (SCRATCH / "brisque").mkdir(exist_ok=True)
    shown = SCRATCH / "brisque" / "grain.png"
    img = Image.effect_noise((800, 600), 60).filter(ImageFilter.GaussianBlur(1.5)).convert("RGB")
    draw = ImageDraw.Draw(img)
    for i in range(8):
        draw.rectangle((40 + i * 90, 80 + i * 40, 110 + i * 90, 300 + i * 30), fill=(30 * i, 200 - 20 * i, 90))
    img.save(shown)
    return shown


def brisque_line(line):
    """BQ's check: the brisque plugin's line reads "BRISQUE N (0 best, 100 worst)"."""
    m = re.search(r'([0-9.]+) ms Ok\("BRISQUE ([0-9.]+) \(0 best, 100 worst\)"\)', line or "")
    check(f"BQ: the brisque plugin's line ({line})", m is not None and 0 <= float(m.group(2)) <= 100, str(line))
    if m:
        print(f"      BQ: the plugin took {m.group(1)} ms, score {m.group(2)}", flush=True)


def brisque_cases(rig, kb):
    """BQ, BR (T-199, D-287) alone (CASES=brisque): `i` on a photo-like frame runs the brisque plugin;
    with `[plugins] brisque = false` it does not run. The full run has them in run()'s walks (T-273)."""
    shown = brisque_picture()
    line, _ = info_window(rig, kb, "BQ", "", shown, "blik: plugin brisque", lambda drv, b: None)
    brisque_line(line)
    line, _ = info_window(rig, kb, "BR", "[plugins]\nbrisque = false\n", shown, "blik: plugin brisque",
                          lambda drv, b: None)
    check("BR: brisque = false runs no brisque plugin", line is None, str(line))


def run(rig, kb):
    """The plugin cases A .. W, BQ, BR. T-273: the cases with every plugin on share one blik (`info_walk`),
    the cases that switch one plugin off share another (every per-plugin switch off but the histogram, whose
    line marks each picture done); B and C (no plugin at all) keep their own."""
    from PIL import Image, ImageDraw, ImageFilter, ImageFont, TiffImagePlugin  # noqa: PLC0415
    drv = rig.driver_env()
    pic = SCRATCH / "one-colour.png"
    Image.new("RGB", (800, 600), (200, 120, 60)).save(pic)

    def window(name, plugins, shown=pic, want="blik: plugin histogram", look=lambda drv, b: curves(drv)):
        return info_window(rig, kb, name, plugins, shown, want, look)

    slow = SCRATCH / "slow-shutter.jpg"
    exif = Image.Exif()
    sub = exif.get_ifd(0x8769)
    sub[0x829A] = TiffImagePlugin.IFDRational(1, 8)  # ExposureTime
    sub[0xA405] = 50  # FocalLengthIn35mmFilm
    Image.new("RGB", (800, 600), (90, 90, 90)).save(slow, exif=exif.tobytes())
    turned = SCRATCH / "turned-horizon.png"
    level = Image.new("L", (1600, 1000), 200)
    level.paste(70, (0, 500, 1600, 1000))
    # PIL turns counter-clockwise for a positive angle; the middle crop leaves the filled corners out
    level.rotate(-3, resample=Image.Resampling.BICUBIC).crop((200, 125, 1400, 875)).save(turned)
    pixel = SCRATCH / "pixel-hdr.jpg"
    exif = Image.Exif()
    exif[0x010F] = "Google"  # Make
    exif[0x0110] = "Pixel 8a"  # Model
    exif[0x0131] = "HDR+ 1.0.540532219zd"  # Software
    Image.new("RGB", (800, 600), (40, 90, 140)).save(pixel, exif=exif.tobytes())
    bands = SCRATCH / "five-bands.png"
    colours = [(200, 30, 30), (30, 160, 60), (40, 60, 200), (240, 220, 40), (20, 20, 20)]
    img = Image.new("RGB", (1000, 400))
    x = 0
    for share, c in zip([400, 250, 150, 120, 80], colours):
        img.paste(c, (x, 0, x + share, 400))
        x += share
    img.save(bands)
    shot = SCRATCH / "text-screen.png"
    img = Image.new("RGB", (1280, 800), (255, 255, 255))
    d = ImageDraw.Draw(img)
    d.rectangle((0, 0, 1280, 30), fill=(60, 60, 70))
    d.rectangle((0, 30, 220, 800), fill=(238, 238, 238))
    font = ImageFont.load_default()
    for i in range(40):
        d.text((240, 44 + i * 18), "The quick brown fox jumps over the lazy dog 0123456789 " * 2,
               fill=(20, 20, 20), font=font)
    for i in range(30):
        d.text((12, 44 + i * 22), f"folder {i} item", fill=(20, 20, 20), font=font)
    img.save(shot)
    camera = SCRATCH / "text-screen-camera.jpg"
    exif = Image.Exif()
    exif[0x010F] = "Panasonic"  # Make
    exif[0x0110] = "DMC-FZ1000"  # Model
    img.save(camera, quality=90, exif=exif.tobytes())
    rated = SCRATCH / "rated.png"
    Image.new("RGB", (800, 600), (70, 110, 150)).save(rated)
    (SCRATCH / "rated.png.xmp").write_text(
        '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF><rdf:Description rdf:about=""\n'
        '  xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="4" xmp:Label="Blue"/>\n'
        "</rdf:RDF></x:xmpmeta>\n")
    board = Image.new("L", (800, 600))
    board.putdata([40 if (x // 16 + y // 16) % 2 == 0 else 220 for y in range(600) for x in range(800)])
    (SCRATCH / "assess").mkdir(exist_ok=True)
    crisp, blurred = SCRATCH / "assess" / "board-sharp.png", SCRATCH / "assess" / "board-blurred.png"
    board.convert("RGB").save(crisp)
    board.convert("RGB").filter(ImageFilter.GaussianBlur(3)).save(blurred)
    grain = brisque_picture()

    def nothing(drv, b, i):
        return None

    on, _ = info_walk(rig, kb, "on", "", [
        ("A", pic, "blik: plugin histogram", lambda drv, b, i: curves(drv)),
        ("D", slow, "blik: plugin shake", nothing),
        ("F", turned, "blik: plugin tilt", nothing),
        ("H", pixel, "blik: plugin phone", nothing),
        ("J", bands, "blik: plugin colours", swatch_pixels),
        ("L", shot, "blik: plugin screenshot", nothing),
        ("M", camera, "blik: plugin screenshot", nothing),
        ("O", rated, "blik: xmp sidecar", nothing),
        ("U", crisp, "blik: plugin assess", nothing),
        ("V", blurred, "blik: plugin assess", nothing),
        ("BQ", grain, "blik: plugin brisque", nothing),
    ], PLUGIN_KINDS)
    line, counts = on.get("A", (None, None))
    check(f"A: the histogram plugin ran, no error ({line})", line and "(" not in line, str(line))
    check("A: the overlay shows red, green and blue curves", counts and min(counts) >= 30, str(counts))
    line, _ = on.get("D", (None, None))
    check(f"D: the shake plugin flags 1/8 s at 50 mm ({line})", line and "shake risk: 1/8 s at 50 mm" in line,
          str(line))
    line, _ = on.get("F", (None, None))
    m = re.search(r"degrees: (-?[0-9.]+)", line or "")
    check(f"F: the tilt plugin measures the 3 degree turn ({line})",
          m is not None and 2.5 <= float(m.group(1)) <= 3.5, str(line))
    check("F: its hint reads clockwise", line is not None and "tilted 3." in line and "clockwise" in line
          and "counter" not in line, str(line))
    line, _ = on.get("H", (None, None))
    check(f"H: the phone plugin names Google's HDR+ ({line})",
          line is not None and 'Ok("phone processing: Google (HDR+ multi-frame merge)")' in line, str(line))
    line, boxes = on.get("J", (None, None))
    check(f"J: the colours plugin finds the five colours ({line})",
          line is not None and all(f"rgb: [{r}, {g}, {b}]" in line for r, g, b in colours), str(line))
    check(f"J: each swatch box shows its colour, the largest share first ({boxes})",
          boxes is not None and all(max(abs(a - w) for a, w in zip(got, want)) <= 6
                                    for got, want in zip(boxes, colours)), str(boxes))
    line, _ = on.get("L", (None, None))
    check(f"L: a drawn text screen looks like a screenshot ({line})",
          line is not None and "camera false" in line and 'Some("looks like a screenshot: ' in line, str(line))
    line, _ = on.get("M", (None, None))
    check(f"M: a camera's EXIF wins over the pixels ({line})",
          line is not None and "camera true" in line and line.endswith("Ok(None)"), str(line))
    line, _ = on.get("O", (None, None))
    check(f"O: the sidecar's rating and label ({line})",
          line is not None and line.endswith('Some("XMP: rated 4 of 5, label Blue")'), str(line))
    sharpness = {}
    for name in ("U", "V"):
        line, _ = on.get(name, (None, None))
        m = re.search(r'Ok\("sharp ([0-9]+), mean [0-9]+, blown [0-9.]+ %, crushed [0-9.]+ %, noise ', line or "")
        check(f"{name}: the assess plugin's line ({line})", m is not None, str(line))
        sharpness[name] = int(m.group(1)) if m else None
    check(f"U, V: the sharp board measures more than ten times the blurred one ({sharpness})",
          None not in sharpness.values() and sharpness["U"] > 10 * sharpness["V"], str(sharpness))
    line, _ = on.get("BQ", (None, None))
    brisque_line(line)

    # every per-plugin switch off but the histogram's: its line marks each picture done; a switched-off plugin's
    # line anywhere in the launch's output is a FAIL (checked over the whole run, not only its picture)
    offs = [("E", slow, "shake"), ("G", turned, "tilt"), ("I", pixel, "phone"), ("K", bands, "colours"),
            ("N", shot, "screenshot"), ("P", rated, "xmp"), ("W", crisp, "assess"), ("BR", grain, "brisque")]
    want = {"xmp": "blik: xmp sidecar"}
    _off, out = info_walk(rig, kb, "off", "[plugins]\n" + "".join(f"{k} = false\n" for _c, _p, k in offs), [
        (case, shown, None, nothing) for case, shown, _key in offs], ("histogram",))
    for case, _shown, key in offs:
        hits = [x for x in out if x.startswith(want.get(key, f"blik: plugin {key}"))]
        what = "reads no sidecar" if key == "xmp" else f"runs no {key} plugin"
        check(f"{case}: {key} = false {what}", not hits and out != [], str(hits[:1]))
    for name, plugins in (("B", "[plugins]\nhistogram = false\ncolours = false\n"), ("C", "[plugins]\nwasm = false\n")):
        line, counts = window(name, plugins)
        check(f"{name}: no plugin ran", line is None, str(line))
        check(f"{name}: no curves", counts is not None and max(counts) < 50, str(counts))
    luts("Q", "", rig, kb, drv, pic)
    luts("R", "[plugins]\nlut = false\n", rig, kb, drv, pic)
    steps = SCRATCH / "peaking"
    steps.mkdir(exist_ok=True)
    sharp = Image.new("RGB", (800, 600), (60, 60, 60))
    sharp.paste((190, 190, 190), (400, 0, 800, 600))
    soft = sharp.filter(ImageFilter.GaussianBlur(3))
    sharp.paste((255, 120, 120), (100, 100, 160, 160))
    sharp.paste((1, 1, 2), (100, 400, 160, 460))
    sharp.save(steps / "a-sharp.png")
    soft.save(steps / "b-soft.png")
    peaking("S", "", rig, kb, drv, steps / "a-sharp.png")
    peaking("T", "[plugins]\npeaking = false\n", rig, kb, drv, steps / "a-sharp.png")
    if TIMED != "skip":  # D-314: X is a timing bar, run alone after the parallel phase
        sharpness_cases(rig, kb, drv)

def ipc(sock, *command):
    """One request over blik's mpv-style socket; its reply."""
    import json  # noqa: PLC0415
    import socket  # noqa: PLC0415
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(3)
        s.connect(str(sock))
        s.sendall((json.dumps({"command": list(command), "request_id": 7}) + "\n").encode())
        buf = b""
        while True:
            chunk = s.recv(65536)
            if not chunk:
                return None
            buf += chunk
            *whole, buf = buf.split(b"\n")
            for raw in whole:
                msg = json.loads(raw)
                if msg.get("request_id") == 7:
                    return msg


def wave_scenes(folder):
    """T-101's folder: near copies of two scenes at different blurs and a third scene alone. Broad
    waves set the 9 x 8 hash, fine squares the sharpness. By name: a-1 (A soft), a-2 (A sharp),
    a-3 (A softer), b-1 (B sharp), b-2 (B soft), c (C alone)."""
    import math  # noqa: PLC0415
    from PIL import Image, ImageFilter  # noqa: PLC0415
    folder.mkdir(exist_ok=True)
    for old in folder.iterdir():
        old.unlink()

    def scene(phase, fx, fy):
        img = Image.new("L", (1200, 900))
        img.putdata([max(0, min(255, int(110 + 80 * math.sin(x / fx + y / fy + phase)
                                         + (25 if (x // 8 + y // 8) % 2 == 0 else -25))))
                     for y in range(900) for x in range(1200)])
        return img.convert("RGB")

    a, b, c = scene(0.0, 150.0, 97.0), scene(1.0, 60.0, -45.0), scene(2.0, 230.0, 41.0)
    for name, img, radius in [("a-1", a, 3), ("a-2", a, 0), ("a-3", a, 5), ("b-1", b, 0), ("b-2", b, 3),
                              ("c", c, 0)]:
        (img.filter(ImageFilter.GaussianBlur(radius)) if radius else img).save(folder / f"{name}.png")


def sharpness_cases(rig, kb, drv):
    """X, Y, Z (T-164): shift+o sorts a folder sharpest first, alt+m marks below the shown picture.
    D (T-101, D-271): alt+d marks the near duplicates but the sharpest of each group."""
    from PIL import Image, ImageFilter  # noqa: PLC0415
    folder = SCRATCH / "sharpness"
    folder.mkdir(exist_ok=True)
    for old in folder.iterdir():
        old.unlink()
    board = Image.new("L", (1600, 1200))
    board.putdata([40 if (x // 16 + y // 16) % 2 == 0 else 220 for y in range(1200) for x in range(1600)])
    # names shuffled against the blur, so the folder's own order is not the sharp one
    blur = {"a": 2.5, "b": 0, "c": 5, "d": 0.7, "e": 3.5, "f": 1.5}
    for name, radius in blur.items():
        img = board.convert("RGB")
        if radius:
            img = img.filter(ImageFilter.GaussianBlur(radius))
        img.save(folder / f"{name}.png")
    want = [f"{n}.png" for n in sorted(blur, key=blur.get)]

    def start(name, plugins, where=folder):
        env = rig.env_for(f"blik-{name}", fresh=True)
        conf = SCRATCH / f"{name}.toml"
        conf.write_text('[ui]\nchrome = "minimal"\n' + plugins)
        sock = SCRATCH / f"{name}.sock"
        sock.unlink(missing_ok=True)
        b = Blik(env, "--config", str(conf), f"--input-ipc-server={sock}", str(where))
        ok = check(f"{name}: first paint", wait_for(lambda: b.line("blik: first-paint"), 15)) and check(
            f"{name}: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))
        return b, sock, ok

    def shown(sock):
        r = ipc(sock, "get_property", "path")
        return Path(r["data"]).name if r and "data" in r else None

    b, sock, ok = start("X", "")
    try:
        if ok:
            before = shown(sock)
            kb.tap("alt+m")
            refused = wait_for(lambda: b.line("blik: mark_below refused"), 3)
            check(f"X: alt+m before shift+o refuses with a line ({refused})",
                  refused is not None and "shift+o measures the sharpness first" in refused, str(refused))
            pressed = len(b.out)
            kb.tap("shift+o")
            done = wait_for(lambda: b.line("blik: sharpness pass"), 20)
            check(f"X: the pass ran ({done})", done is not None and done.startswith("blik: sharpness pass 6 measured"),
                  str(done))
            check(f"X: the cursor stayed on its picture ({before})", before is not None and shown(sock) == before,
                  f"{before} -> {shown(sock)}")
            m = re.search(r"longest frame ([0-9.]+) ms", done or "")
            check(f"X: the window thread's work per frame during the pass ({m and m.group(1)} ms)",
                  m is not None and float(m.group(1)) < 33.0, str(done))
            # the frame lines (T-187) from the one that took shift+o to the pass's end: the gap between
            # frames while the pass ran
            during, seen = [], False
            for line in b.out[pressed:]:
                if line.startswith("blik: sharpness pass"):
                    break
                f = re.match(r"blik: frame unix_ms=\d+ since_ms=([0-9.]+) keys=(\d+)", line)
                if f and seen:
                    during.append(float(f.group(1)))
                seen = seen or bool(f and int(f.group(2)) > 0)
            # a gap is the window idle until the next file lands, so the bar is one file's measure (the
            # pass line's `ms each`) plus a frame: with the screenshot and colour plugins a file takes
            # 86 ms here, without them 39-43 (B-72), and the wait for the first one is the longest gap
            each = re.search(r"([0-9.]+) ms each", done or "")
            bar = (float(each.group(1)) if each else 0.0) + 33.0
            check(f"X: frames kept coming during the pass ({len(during)} frames, longest gap "
                  f"{max(during, default=0):.1f} ms, bar {bar:.0f})", during and max(during) < bar, str(during))
            order = []
            for i in range(6):
                ipc(sock, "set_property", "playlist-pos", i)
                wait_for(lambda: shown(sock) is not None, 2)
                order.append(shown(sock))
            check(f"X: shift+o orders the folder sharpest first ({order})", order == want, f"want {want}")
            # Y: alt+m on the third marks exactly the three blurrier ones; shift+m clears them
            ipc(sock, "set_property", "playlist-pos", 2)
            pos_is(sock, 2, 0.6)
            seen_lines = len(b.out)
            kb.tap("alt+m")
            marked = wait_for(lambda: next((l for l in b.out[seen_lines:] if l.startswith("blik: mark_below ")),
                                           None), 3)
            check(f"Y: alt+m marks exactly the blurrier ones ({marked})",
                  marked == "blik: mark_below 3 marked at positions 3 4 5", str(marked))
            kb.tap("shift+m")
            check("Y: shift+m clears the marks alt+m set", wait_for(lambda: b.line("blik: marked 0"), 3))
            # shift+o steps own -> sharpest -> by colour -> by time -> own (D-280, D-341 R4): three more
            # presses go back
            kb.tap("shift+o")
            colour = wait_for(lambda: b.line("blik: order by colour"), 3)
            kb.tap("shift+o")
            by_time = wait_for(lambda: b.line("blik: order by time"), 3)
            kb.tap("shift+o")
            back = wait_for(lambda: b.line("blik: order list"), 3)
            ipc(sock, "set_property", "playlist-pos", 0)
            wait_for(lambda: shown(sock) == "a.png", 0.6)
            check("X: shift+o three times more (by colour, by time, then the list) goes back to the folder's own "
                  "order", colour and by_time and back and shown(sock) == "a.png",
                  f"{colour} {by_time} {back} {shown(sock)}")
    finally:
        b.stop()
    b, sock, ok = start("Z", "[plugins]\nassess = false\n")
    try:
        if ok:
            kb.tap("shift+o")
            why = wait_for(lambda: b.line("blik: order by time"), 3)
            check(f"Z: assess = false: shift+o goes to the time order and says why ({why})",
                  why is not None and "the assess plugin" in why, str(why))
            hold(0.5, "measured: 0.5 s after the time order in which no sharpness pass may start")
            check("Z: no pass runs", b.line("blik: sharpness pass") is None)
            kb.tap("alt+d")
            alert = wait_for(lambda: b.line("blik: alert alt+d"), 3)
            check(f"Z: assess = false: alt+d says why ({alert})",
                  alert is not None and "assess plugin is off" in alert, str(alert))
    finally:
        b.stop()
    dupes = SCRATCH / "dupes"
    wave_scenes(dupes)
    b, sock, ok = start("D", "", dupes)
    try:
        if ok:
            kb.tap("alt+d")
            waits = wait_for(lambda: b.line("blik: mark_dupes_keep_sharpest waits for the pass"), 3)
            check("D: alt+d on an unmeasured list starts the pass", waits is not None)
            want = "blik: mark_dupes_keep_sharpest 3 marked in 2 groups at positions 0 2 4"
            got = wait_for(lambda: b.line("blik: mark_dupes_keep_sharpest 3"), 20)
            check(f"D: the marks follow the pass: the soft copies, never the sharpest or the single ({got})",
                  got == want, f"want {want}")
            check("D: the list kept its own order (no sort)", shown(sock) == "a-1.png", str(shown(sock)))
            kb.tap("shift+m")
            check("D: shift+m clears alt+d's marks", wait_for(lambda: b.line("blik: marked 0"), 3))
            seen = len(b.out)
            kb.tap("alt+d")
            again = wait_for(lambda: next((ln for ln in b.out[seen:]
                                           if ln.startswith("blik: mark_dupes_keep_sharpest ")), None), 3)
            check(f"D: alt+d again marks at once, the pass not run twice ({again})",
                  again == want and len(b.lines("blik: sharpness pass")) == 1, str(again))
    finally:
        b.stop()


def cube(size, f):
    """A .cube text of `size` points a side from `f` (r, g, b in 0..1), red fastest."""
    steps = [i / (size - 1) for i in range(size)]
    rows = [f(r, g, b) for b in steps for g in steps for r in steps]
    return f"LUT_3D_SIZE {size}\n" + "".join(f"{r:.6f} {g:.6f} {b:.6f}\n" for r, g, b in rows)


def centre(drv):
    """The screen's middle pixel, inside the one-colour picture."""
    from PIL import Image  # noqa: PLC0415
    shot = SCRATCH / "shot.png"
    subprocess.run(["grim", str(shot)], env=drv, check=True)
    img = Image.open(shot).convert("RGB")
    shot.unlink()
    return img.getpixel((img.width // 2, img.height // 2))


def luts(name, plugins, rig, kb, drv, pic):
    """T-093: shift+l walks the LUTs in luts/ by name (a broken one said, skipped), then off."""
    env = rig.env_for(f"blik-{name}", fresh=True)
    folder = Path(env["XDG_CONFIG_HOME"]) / "blik" / "luts"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "a-invert.cube").write_text(cube(17, lambda r, g, b: (1 - r, 1 - g, 1 - b)))
    (folder / "b-broken.cube").write_text("LUT_3D_SIZE 2\n0 0 0\n")
    (folder / "c-identity.cube").write_text(cube(2, lambda r, g, b: (r, g, b)))
    conf = SCRATCH / f"{name}.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n' + plugins)
    b = Blik(env, "--config", str(conf), str(pic))
    on = plugins == ""
    try:
        check(f"{name}: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
        if not check(f"{name}: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5)):
            return
        frames_after(b, len(b.out), 2, 0.9)  # two frames after the focus: the picture on screen
        before = centre(drv)
        seen = []
        for want in ("a-invert.cube", "c-identity.cube", None):
            n, n0 = len(b.lines("blik: lut ")), len(b.out)
            kb.tap("shift+l")
            if want:
                wait_for(lambda: len(b.lines("blik: lut ")) > n and b.lines("blik: lut ")[-1].startswith(
                    f"blik: lut {want} "), 3)
            key_done(b, n0, 1.2)
            frames_after(b, len(b.out), 2, 1.2)  # the LUT's frame drawn
            seen.append(centre(drv))
        made = [l for l in b.lines("blik: lut ") if " ms" in l]
        if on:
            check(f"{name}: the picture before any LUT ({before})",
                  max(abs(a - w) for a, w in zip(before, (200, 120, 60))) <= 2, str(before))
            check(f"{name}: the broken LUT is said, with its problem",
                  b.line("blik: lut b-broken.cube: 1 table lines") is not None, str(b.lines("blik: lut ")))
            check(f"{name}: invert, then identity applied, in name order ({made})",
                  len(made) == 2 and made[0].startswith("blik: lut a-invert.cube 800x600 ")
                  and made[1].startswith("blik: lut c-identity.cube 800x600 ") and "(" not in "".join(made), str(made))
            wants = [(55, 135, 195), (200, 120, 60), (200, 120, 60)]
            check(f"{name}: the screen shows invert, identity, then off ({seen})",
                  all(max(abs(a - w) for a, w in zip(got, want)) <= 2 for got, want in zip(seen, wants)), str(seen))
        else:
            check(f"{name}: lut = false applies no LUT ({made})", not made, str(made))
            check(f"{name}: the picture stays as it is ({seen})",
                  all(max(abs(a - w) for a, w in zip(got, before)) <= 2 for got in seen), str(seen))
    finally:
        b.stop()


def marks(drv):
    """The screen's pixels in the peaking colours: (green, red, blue) counts."""
    from PIL import Image  # noqa: PLC0415
    shot = SCRATCH / "shot.png"
    subprocess.run(["grim", str(shot)], env=drv, check=True)
    img = Image.open(shot).convert("RGB")
    shot.unlink()
    g = r = b = 0
    for pr, pg, pb in img.getdata():
        if pg > 200 and pr < 80 and pb < 80:
            g += 1
        elif pr > 200 and pg < 80 and pb < 80:
            r += 1
        elif pb > 200 and pr < 80 and pg < 120:
            b += 1
    return g, r, b


def peaking(name, plugins, rig, kb, drv, pic):
    """T-092: shift+f marks focus and clipping on the sharp picture, nothing on its blurred copy."""
    env = rig.env_for(f"blik-{name}", fresh=True)
    conf = SCRATCH / f"{name}.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n' + plugins)
    b = Blik(env, "--config", str(conf), str(pic))
    on = plugins == ""
    try:
        check(f"{name}: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
        if not check(f"{name}: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5)):
            return
        frames_after(b, len(b.out), 2, 0.9)  # two frames after the focus: the picture on screen
        before = marks(drv)
        seen = []
        for k, key in enumerate(("shift+f", "Right", "shift+f", "Left")):
            if focused_pid(drv) != b.proc.pid:
                check(f"{name}: blik kept the focus before {key}", False)
                return
            n, n0 = len(b.lines("blik: peaking ")), len(b.out)
            kb.tap(key)
            key_done(b, n0, 2.4)
            if on and k < 2:  # peaking on: its line for this picture, then the frame that draws it
                wait_for(lambda: len(b.lines("blik: peaking ")) > n, 2.4)
            # the screen still: two grabs alike (the old fixed 0.8 s x 3 the timeout)
            seen.append(suite_waits.settled(lambda: marks(drv), lambda x, y: x == y, 2.4))
        made = b.lines("blik: peaking ")
        check(f"{name}: no peaking colours before shift+f ({before})", before == (0, 0, 0), str(before))
        if on:
            sharp, soft, off_soft, off_sharp = seen
            check(f"{name}: green on the sharp edge, red on the blown patch, blue on the crushed one ({sharp})",
                  sharp[0] >= 600 and sharp[1] >= 2500 and sharp[2] >= 2500, str(sharp))
            check(f"{name}: no green on the blurred step ({soft})", soft[0] == 0, str(soft))
            check(f"{name}: off again, then the sharp step without marks ({off_soft}, {off_sharp})",
                  off_soft == (0, 0, 0) and off_sharp == (0, 0, 0), str((off_soft, off_sharp)))
            check(f"{name}: the plugin ran on both pictures at their size, no error ({made})",
                  len(made) == 2 and all(l.startswith("blik: peaking 800x600 ") and "(" not in l for l in made),
                  str(made))
        else:
            check(f"{name}: peaking = false marks nothing ({seen})",
                  all(s == (0, 0, 0) for s in seen) and not made, str((seen, made)))
    finally:
        b.stop()


def xmp_sidecar(image, rating=None, label=None):
    """An `<image>.xmp` as darktable / Luminary write it, with xmp:Rating and xmp:Label."""
    attrs = (f' xmp:Rating="{rating}"' if rating is not None else "") + (f' xmp:Label="{label}"' if label else "")
    Path(f"{image}.xmp").write_text(
        '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF><rdf:Description rdf:about=""\n'
        f'  xmlns:xmp="http://ns.adobe.com/xap/1.0/"{attrs}/>\n'
        '</rdf:RDF></x:xmpmeta>\n')


def text_screen(path):
    """A screen drawn with PIL's font (T-102's L case): a title bar, a sidebar, rows of text."""
    from PIL import Image, ImageDraw, ImageFont  # noqa: PLC0415
    img = Image.new("RGB", (1280, 800), (255, 255, 255))
    d = ImageDraw.Draw(img)
    d.rectangle((0, 0, 1280, 30), fill=(60, 60, 70))
    d.rectangle((0, 30, 220, 800), fill=(238, 238, 238))
    font = ImageFont.load_default()
    for i in range(40):
        d.text((240, 44 + i * 18), "The quick brown fox jumps over the lazy dog 0123456789 " * 2,
               fill=(20, 20, 20), font=font)
    for i in range(30):
        d.text((12, 44 + i * 22), f"folder {i} item", fill=(20, 20, 20), font=font)
    img.save(path)


def list_cases(rig, kb, drv):
    """The 0.6.83 list cases: FA .. FE the filter (T-200), CO the colour order (T-232)."""
    filter_cases(rig, kb, drv)
    colour_cases(rig, kb, drv)
    stars_cases(rig, kb, drv)
    time_cases(rig, kb, drv)
    rename_cases(rig, kb, drv)
    datefolders_cases(rig, kb, drv)
    fix_cases(rig, kb, drv)
    info_cases(rig, kb, drv)


def info_cases(rig, kb, drv):
    """IV (T-106): i's short, full and off on a picture with EXIF and a sidecar; the grid's panel."""
    from PIL import Image, TiffImagePlugin  # noqa: PLC0415
    folder = SCRATCH / "infoviews"
    folder.mkdir(exist_ok=True)
    for old in folder.iterdir():
        old.unlink()
    pic = folder / "cam.jpg"
    exif = Image.Exif()
    exif[0x010F] = "Panasonic"  # Make
    exif[0x0110] = "DMC-FZ1000"  # Model
    sub = exif.get_ifd(0x8769)
    sub[0x829A] = TiffImagePlugin.IFDRational(1, 250)  # ExposureTime
    sub[0x829D] = TiffImagePlugin.IFDRational(28, 10)  # FNumber
    sub[0x8827] = 200  # ISOSpeedRatings
    sub[0x920A] = TiffImagePlugin.IFDRational(35, 1)  # FocalLength
    sub[0x9003] = "2026:10:07 14:32:05"  # DateTimeOriginal
    Image.new("RGB", (640, 480), (90, 120, 150)).save(pic, exif=exif.tobytes())
    xmp_sidecar(pic, rating=4, label="Blue")
    env = rig.env_for("blik-IV", fresh=True)
    conf = SCRATCH / "IV.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n')
    b = Blik(env, "--config", str(conf), str(folder))

    def tap(key):
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError(f"blik is not focused - {key} not sent")
        kb.tap(key)

    def after(key, prefix, timeout=5):
        seen = len(b.out)
        tap(key)
        return wait_for(lambda: next((ln for ln in b.out[seen:] if ln.startswith(prefix)), None), timeout)

    def panel(prefix, has, timeout=5):
        """The newest panel line of `prefix` once it holds every item of `has` (the EXIF comes later)."""
        def got():
            lines = [ln for ln in b.out if ln.startswith(prefix)]
            return lines[-1] if lines and all(h in lines[-1] for h in has) else None
        return wait_for(got, timeout) or next((ln for ln in reversed(b.out) if ln.startswith(prefix)), None)

    full = ["Panasonic DMC-FZ1000", "1/250 s", "f/2.8", "ISO 200", "35 mm", "taken 2026-10-07 14:32:05",
            "rated 4 of 5", "label Blue"]
    try:
        if not (check("IV: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
                and check("IV: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))):
            return
        short = after("i", "blik: info short")
        line = panel("blik: picture info: ", ["cam.jpg", "640 x 480 px"])
        hold(0.5, "measured: 0.5 s in which the short view must run no plugin")
        check(f"IV: the first i is the short view ({line})",
              short is not None and line is not None and "cam.jpg" in line and "Panasonic" not in line
              and b.line("blik: plugin ") is None, str(line))
        level = after("i", "blik: info full")
        line = panel("blik: picture info: ", full)
        missing = [f for f in full if f not in (line or "")]
        check(f"IV: the second i is the full view with the EXIF and XMP fields ({line})",
              level is not None and not missing, f"missing {missing}")
        check("IV: the full view runs the plugins", wait_for(lambda: b.line("blik: plugin "), 3) is not None)
        off = after("i", "blik: info off")
        check("IV: the third i hides it", off is not None)
        tap("Return")
        wait_for(lambda: "blik: grid on" in b.out, 1.5)
        after("i", "blik: info short")
        line = panel("blik: grid info: ", ["cam.jpg", "640 x 480 px"])
        check(f"IV: in the grid i shows the selected picture's panel, its size from the header ({line})",
              line is not None and "cam.jpg" in line and "640 x 480 px" in line, str(line))
    finally:
        b.stop()


def names_of(sock):
    """The shown list's file names, in order, read over the socket (playlist-pos then path)."""
    r = ipc(sock, "get_property", "playlist-count")
    n = r.get("data") if r else None
    out = []
    for i in range(n or 0):
        ipc(sock, "set_property", "playlist-pos", i)
        pos_is(sock, i, 0.3)
        p = ipc(sock, "get_property", "path")
        out.append(Path(p["data"]).name if p and "data" in p else None)
    ipc(sock, "set_property", "playlist-pos", 0)
    pos_is(sock, 0, 0.3)
    return out


def rename_cases(rig, kb, drv):
    """RN (T-227): F2's plan, Esc, Enter, u and U on generated JPEGs with EXIF dates."""
    from PIL import Image  # noqa: PLC0415
    folder = SCRATCH / "rename"
    folder.mkdir(exist_ok=True)
    for old in folder.iterdir():
        old.unlink()
    dates = {"p1": "2026:10:07 14:32:05", "p2": "2026:10:07 14:33:00", "p3": "2026:10:08 09:00:00"}
    for name, when in dates.items():
        exif = Image.Exif()
        exif.get_ifd(0x8769)[0x9003] = when  # DateTimeOriginal
        Image.new("RGB", (640, 480), (90, 120, 150)).save(folder / f"{name}.jpg", exif=exif.tobytes())
    xmp_sidecar(folder / "p1.jpg", rating=2)
    Image.new("RGB", (640, 480), (150, 90, 60)).save(folder / "z.png")
    env = rig.env_for("blik-RN", fresh=True)
    conf = SCRATCH / "RN.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n')
    sock = SCRATCH / "RN.sock"
    sock.unlink(missing_ok=True)
    b = Blik(env, "--config", str(conf), f"--input-ipc-server={sock}", str(folder))

    def tap(key):
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError(f"blik is not focused - {key} not sent")
        kb.tap(key)

    def after(key, prefix, timeout=5):
        seen = len(b.out)
        tap(key)
        return wait_for(lambda: next((ln for ln in b.out[seen:] if ln.startswith(prefix)), None), timeout)

    def files():
        return sorted(x.name for x in folder.iterdir())

    before = ["p1.jpg", "p1.jpg.xmp", "p2.jpg", "p3.jpg", "z.png"]
    renamed = ["20261007_143205_p1.jpg", "20261007_143205_p1.jpg.xmp", "20261007_143300_p2.jpg", "p3.jpg", "z.png"]
    try:
        if not (check("RN: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
                and check("RN: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))):
            return
        tap("m")
        tap("Right")
        pos_is(sock, 1, 0.6)
        tap("m")
        plan = after("F2", "blik: rename plan ")
        check(f"RN: F2 plans the two marked with p1's sidecar ({plan})",
              plan == "blik: rename plan 2 images 1 companions: p1.jpg -> 20261007_143205_p1.jpg", str(plan))
        gone = after("Escape", "blik: rename cancelled")  # the plan dropped: no file work follows it
        check("RN: Esc drops the plan, nothing moved", gone is not None and files() == before, str(files()))
        after("F2", "blik: rename plan ")
        done = after("Return", "blik: rename applied ")
        wait_for(lambda: files() == renamed, 0.9)
        check(f"RN: Enter renames both and the sidecar ({done})",
              done == "blik: rename applied 3 moved 0 failed" and files() == renamed, str(files()))
        names = names_of(sock)
        check(f"RN: the list follows the new names ({names})",
              names == ["20261007_143205_p1.jpg", "20261007_143300_p2.jpg", "p3.jpg", "z.png"], str(names))
        undone = after("u", "blik: rename undone ")
        wait_for(lambda: files() == before, 0.9)
        check(f"RN: u puts the old names back ({undone})",
              undone == "blik: rename undone 3 restored 0 refused" and files() == before, str(files()))
        check("RN: the list has the old names again", names_of(sock) == ["p1.jpg", "p2.jpg", "p3.jpg", "z.png"],
              str(names_of(sock)))
        again = after("shift+u", "blik: rename applied ")
        wait_for(lambda: files() == renamed, 0.9)
        check(f"RN: U renames again ({again})", again is not None and files() == renamed, str(files()))
        tap("shift+m")
        ipc(sock, "set_property", "playlist-pos", 3)
        pos_is(sock, 3, 0.9)
        none = after("F2", "blik: rename: nothing to rename")
        check(f"RN: F2 on a picture without a capture date says so ({none})",
              none == "blik: rename: nothing to rename, 1 skipped (no capture date 1)", str(none))
    finally:
        b.stop()


def datefolders_cases(rig, kb, drv):
    """DF (T-338): the palette's datefolders on the marked: its count line, Esc, a second Enter, u."""
    from PIL import Image  # noqa: PLC0415
    folder = SCRATCH / "datefolders"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    dates = {"p1": "2026:10:07 14:32:05", "p2": "2026:10:07 14:33:00", "p3": "2026:10:08 09:00:00"}
    for name, when in dates.items():
        exif = Image.Exif()
        exif.get_ifd(0x8769)[0x9003] = when  # DateTimeOriginal
        Image.new("RGB", (640, 480), (90, 120, 150)).save(folder / f"{name}.jpg", exif=exif.tobytes())
    xmp_sidecar(folder / "p1.jpg", rating=2)
    Image.new("RGB", (640, 480), (150, 90, 60)).save(folder / "z.png")
    env = rig.env_for("blik-DF", fresh=True)
    conf = SCRATCH / "DF.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n')
    sock = SCRATCH / "DF.sock"
    sock.unlink(missing_ok=True)
    b = Blik(env, "--config", str(conf), f"--input-ipc-server={sock}", str(folder))

    def tap(key):
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError(f"blik is not focused - {key} not sent")
        kb.tap(key)

    def after(key, prefix, timeout=5):
        seen = len(b.out)
        tap(key)
        return wait_for(lambda: next((ln for ln in b.out[seen:] if ln.startswith(prefix)), None), timeout)

    def files():
        return sorted(str(x.relative_to(folder)) for x in folder.rglob("*") if x.is_file())

    def palette_run():
        """`:`, `date folders`, Enter: the plan's two lines (the verbose plan, the plate's count line)"""
        seen = len(b.out)
        tap("shift+semicolon")
        wait_for(lambda: any(ln.startswith("blik: palette opens") for ln in b.out[seen:]), 3)
        for ch in "date folders":
            tap("space" if ch == " " else ch)
        first = wait_for(lambda: any(ln.startswith("blik: palette 'date folders' ") and
                                     ln.endswith("first datefolders_marked") for ln in b.out[seen:]), 3)
        n1 = len(b.out)
        tap("Return")
        plan = wait_for(lambda: next((ln for ln in b.out[n1:] if ln.startswith("blik: datefolders plan ")), None), 5)
        line = wait_for(lambda: next((ln for ln in b.out[n1:] if ln.startswith("blik: datefolders line ")), None), 5)
        return first, plan, line

    before = ["p1.jpg", "p1.jpg.xmp", "p2.jpg", "p3.jpg", "z.png"]
    moved = ["2026/2026-10-07/p1.jpg", "2026/2026-10-07/p1.jpg.xmp", "2026/2026-10-08/p3.jpg", "p2.jpg", "z.png"]
    try:
        if not (check("DF: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
                and check("DF: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))):
            return
        tap("m")
        tap("Right")
        pos_is(sock, 1, 0.6)
        tap("Right")
        pos_is(sock, 2, 0.6)
        tap("m")
        first, plan, line = palette_run()
        check(f"DF: `date folders` finds datefolders_marked; Enter plans the two marked with p1's sidecar ({plan})",
              bool(first) and plan == "blik: datefolders plan 2 images 1 companions: p1.jpg -> 2026/2026-10-07/p1.jpg",
              str(b.out[-3:]))
        check(f"DF: the count line names the images, the companion and the folders, nothing moved yet ({line})",
              line == "blik: datefolders line datefolders 2 (+1 companions) into 2 folders: 2026/2026-10-07 ...  "
                      "Enter moves, Esc cancels" and files() == before, str(files()))
        gone = after("Escape", "blik: datefolders cancelled")
        check("DF: Esc drops the plan, nothing moved", gone is not None and files() == before, str(files()))
        palette_run()
        done = after("Return", "blik: datefolders applied ")
        wait_for(lambda: files() == moved, 0.9)
        check(f"DF: the second Enter moves both and the sidecar into their date folders ({done})",
              done == "blik: datefolders applied 3 moved 0 failed" and files() == moved, str(files()))
        ipc(sock, "set_property", "playlist-pos", 2)
        pos_is(sock, 2, 0.9)
        where = (ipc(sock, "get_property", "path") or {}).get("data") or ""
        check(f"DF: the list follows, p3 is shown from its date folder ({Path(where).relative_to(folder) if where else None})",
              where == str(folder / "2026" / "2026-10-08" / "p3.jpg"), where)
        undone = after("u", "blik: datefolders undone ")
        wait_for(lambda: files() == before, 0.9)
        check(f"DF: u puts them back ({undone})",
              undone == "blik: datefolders undone 3 restored 0 refused" and files() == before, str(files()))
    finally:
        b.stop()


def fix_cases(rig, kb, drv):
    """FX (T-337): optimize, strip, orient and recompress on the marked from the palette."""
    from PIL import Image  # noqa: PLC0415
    folder = SCRATCH / "fix"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    for name in ("a", "b"):
        exif = Image.Exif()
        exif[0x0112] = 6  # Orientation: turned 90 degrees
        exif[0x010F] = "TestCam"  # Make
        Image.new("RGB", (640, 480), (90, 120, 150)).save(folder / f"{name}.jpg", exif=exif.tobytes(), quality=90)
    sources = {x.name: x.read_bytes() for x in folder.iterdir()}
    env = rig.env_for("blik-FX", fresh=True)
    conf = SCRATCH / "FX.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n')
    sock = SCRATCH / "FX.sock"
    sock.unlink(missing_ok=True)
    b = Blik(env, "--config", str(conf), f"--input-ipc-server={sock}", str(folder))
    export = folder / "export"

    def tap(key):
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError(f"blik is not focused - {key} not sent")
        kb.tap(key)

    def after(key, prefix, timeout=5):
        seen = len(b.out)
        tap(key)
        return wait_for(lambda: next((ln for ln in b.out[seen:] if ln.startswith(prefix)), None), timeout)

    def made():
        return sorted(x.name for x in export.iterdir()) if export.is_dir() else []

    def palette_row(words, cmd, line_prefix):
        """`:`, the words, Enter on `cmd`'s row: the first line starting `line_prefix` after it"""
        seen = len(b.out)
        tap("shift+semicolon")
        wait_for(lambda: any(ln.startswith("blik: palette opens") for ln in b.out[seen:]), 3)
        for ch in words:
            tap("space" if ch == " " else ch)
        first = wait_for(lambda: any(ln.startswith(f"blik: palette '{words}' ") and ln.endswith(f"first {cmd}")
                                     for ln in b.out[seen:]), 3)
        n1 = len(b.out)
        tap("Return")
        got = wait_for(lambda: next((ln for ln in b.out[n1:] if ln.startswith(line_prefix)), None), 5)
        return bool(first), got

    want = {"optimize": ["a.jpg", "b.jpg"], "strip": ["a.jpg", "b.jpg"], "orient": ["a.jpg", "b.jpg"],
            "recompress": ["a.jxl", "b.jxl"]}
    try:
        if not (check("FX: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
                and check("FX: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))):
            return
        tap("m")
        tap("Right")
        pos_is(sock, 1, 0.6)
        tap("m")
        found, line = palette_row("optimize copies", "optimize_marked", "blik: optimize confirm ")
        gone = after("Escape", "blik: optimize cancelled")
        check("FX: Esc drops a confirm line, nothing written", found and gone is not None and made() == [],
              str(made()))
        for verb, words in (("optimize", "optimize copies"), ("strip", "strip copies"),
                            ("orient", "orient copies"), ("recompress", "recompress jpeg")):
            if verb == "recompress" and not shutil.which("cjxl"):
                found, line = palette_row(words, "recompress_marked", "blik: alert recompress_marked: ")
                check(f"FX recompress: without cjxl the row names the missing tool ({line})",
                      found and line is not None and "cjxl" in line, str(b.out[-3:]))
                continue
            found, line = palette_row(words, f"{verb}_marked", f"blik: {verb} confirm ")
            check(f"FX {verb}: its row's Enter shows the confirm line, nothing written yet ({line})",
                  found and line is not None and line.startswith(f"blik: {verb} confirm {verb} 2 files: ")
                  and line.endswith(f"into {export}  (u deletes the copies)  Enter runs, Esc cancels")
                  and made() == [], str(made()))
            done = after("Return", "blik: export done ", 30)
            wait_for(lambda: made() == want[verb], 2)
            copies = {n: (export / n).read_bytes() for n in made()}
            untouched = {x.name: x.read_bytes() for x in folder.iterdir() if x.is_file()} == sources
            if verb == "strip":
                what = all(b"TestCam" not in c for c in copies.values())
            elif verb == "orient":
                what = all(Image.open(export / n).size == (480, 640) for n in copies)
            elif verb == "optimize":
                what = all(len(copies[n]) <= len(sources[n]) for n in copies)
            else:
                what = all(c[:2] == b"\xff\x0a" or c[4:8] == b"JXL " for c in copies.values())
            check(f"FX {verb}: the second Enter writes the two copies into export/, the sources unchanged ({done})",
                  done is not None and done.startswith(f"blik: export done {verb}: ") and made() == want[verb]
                  and untouched and what, (made(), untouched, what))
            undone = after("u", "blik: export undone ")
            wait_for(lambda: made() == [], 2)
            check(f"FX {verb}: u deletes the copies ({undone})",
                  undone == "blik: export undone undo: removed 2 of 2 exported files" and made() == [], str(made()))
    finally:
        b.stop()


def colour_cases(rig, kb, drv):
    """CO (T-232): shift+o's third state orders by the largest swatch's hue, greys last."""
    from PIL import Image  # noqa: PLC0415
    folder = SCRATCH / "colourorder"
    folder.mkdir(exist_ok=True)
    for old in folder.iterdir():
        old.unlink()
    colours = {"a": (30, 50, 210), "b": (128, 128, 128), "c": (210, 35, 30), "d": (40, 180, 60), "e": (230, 210, 40)}
    for name, rgb in colours.items():
        Image.new("RGB", (800, 600), rgb).save(folder / f"{name}.png")
    env = rig.env_for("blik-CO", fresh=True)
    conf = SCRATCH / "CO.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n')
    sock = SCRATCH / "CO.sock"
    sock.unlink(missing_ok=True)
    b = Blik(env, "--config", str(conf), f"--input-ipc-server={sock}", str(folder))
    try:
        if not (check("CO: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
                and check("CO: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))):
            return
        kb.tap("shift+o")
        done = wait_for(lambda: b.line("blik: sharpness pass"), 20)
        check(f"CO: shift+o ran the pass ({done})", done is not None, str(done))
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError("blik is not focused - shift+o not sent")
        kb.tap("shift+o")
        by = wait_for(lambda: b.line("blik: order by colour"), 3)
        got = names_of(sock)
        check(f"CO: shift+o again orders by colour ({got})",
              by is not None and got == ["c.png", "e.png", "d.png", "a.png", "b.png"], str(got))
        kb.tap("shift+o")
        by_time = wait_for(lambda: b.line("blik: order by time"), 3)
        kb.tap("shift+o")
        back = wait_for(lambda: b.line("blik: order list"), 3)
        got = names_of(sock)
        check(f"CO: shift+o a third time orders by time, a fourth goes back to the folder's order ({got})",
              by_time is not None and back is not None and got == ["a.png", "b.png", "c.png", "d.png", "e.png"],
              f"{by_time} {back} {got}")
    finally:
        b.stop()


def stars_cases(rig, kb, drv):
    """SA, SB, SC (T-330, D-341 R2): alt+f's threshold, and the stars on the grid's cells on screen."""
    from PIL import Image  # noqa: PLC0415
    folder = SCRATCH / "stars"
    folder.mkdir(exist_ok=True)
    for old in folder.iterdir():
        old.unlink()
    for name in ("r1", "r2", "r3", "r4", "r5", "u", "x"):
        Image.new("RGB", (800, 600), (250, 250, 250)).save(folder / f"{name}.png")
    for r in range(1, 6):
        xmp_sidecar(folder / f"r{r}.png", rating=r)
    xmp_sidecar(folder / "x.png", rating=-1)
    plate_re = re.compile(r"(\d+) at (-?\d+),(-?\d+),(\d+),(\d+)")
    layout_re = re.compile(r"blik: grid layout first cell at (-?\d+),(-?\d+), (\d+) columns, pitch ([\d.]+)$")
    cell_re = re.compile(r"blik: grid settled, cell (\d+) px")

    def start(name, stars, *args):
        env = rig.env_for(f"blik-{name}", fresh=True)
        conf = SCRATCH / f"{name}.toml"
        conf.write_text(f'[ui]\nchrome = "minimal"\n[grid]\nstars = {stars}\n')
        sock = SCRATCH / f"{name}.sock"
        sock.unlink(missing_ok=True)
        return Blik(env, "--config", str(conf), f"--input-ipc-server={sock}", *args, str(folder)), sock

    def up(name, b):
        return (check(f"{name}: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
                and check(f"{name}: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5)))

    def luma(px):
        return (px[0] * 299 + px[1] * 587 + px[2] * 114) // 1000

    def grab():
        shot = SCRATCH / "shot.png"
        subprocess.run(["grim", str(shot)], env=drv, check=True)
        img = Image.open(shot).convert("RGB")
        shot.unlink()
        return img

    def plate_seen(img, x, y, w, h):
        """(darkest, lightest) luma inside a plate's rect: a dark plate holding light ink"""
        lum = [luma(img.getpixel((x + i, y + j))) for i in range(1, w - 1) for j in range(1, h - 1)]
        return (min(lum), max(lum)) if lum else (255, 0)

    b, sock = start("SA", "true")
    try:
        if up("SA", b):
            seen = []
            for want in ("rated 2+, 4 of 7", "rated 3+, 3 of 7", "rated 4+, 2 of 7", "rated 5+, 1 of 7",
                         "rated 1+, 5 of 7"):
                n0 = len(b.out)
                if focused_pid(drv) != b.proc.pid:
                    raise RuntimeError("blik is not focused - alt+f not sent")
                kb.tap("alt+f")
                got = wait_for(lambda: next((ln for ln in b.out[n0:] if ln.startswith("blik: filter: ")), None), 10)
                seen.append(got)
                if want.startswith("rated 5+"):
                    five = names_of(sock)
            check(f"SA: alt+f steps rated 2+ .. 5+ and back to 1+ ({seen})",
                  seen == [f"blik: filter: {w}" for w in ("rated 2+, 4 of 7", "rated 3+, 3 of 7", "rated 4+, 2 of 7",
                                                          "rated 5+, 1 of 7", "rated 1+, 5 of 7")], str(seen))
            check(f"SA: at 5+ the list holds r5.png alone ({five})", five == ["r5.png"], str(five))
    finally:
        b.stop()
    # the star glyph needs the icon font (`chrome-icons`, the package has it); without it the word "rated"
    version = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True).stdout
    mark = "star glyph" if "chrome-icons" in version else "word"
    sb_spot = []  # SB's first plate, relative to its cell: where SC looks
    for name, stars in (("SB", "true"), ("SC", "false")):
        b, sock = start(name, stars, "--grid")
        try:
            if not up(name, b):
                continue
            lay = wait_for(lambda: next((m.groups() for ln in b.out if (m := layout_re.match(ln))), None), 15)
            cell = next((int(m.group(1)) for ln in b.out if (m := cell_re.match(ln))), None)
            if not check(f"{name}: the grid settled with its layout ({lay}, cell {cell})", bool(lay and cell)):
                continue
            x0, y0, cols, pitch = int(lay[0]), int(lay[1]), int(lay[2]), float(lay[3])

            def corner(i):
                return x0 + round((i % cols) * pitch), y0 + (i // cols) * cell
            if stars == "true":
                said = wait_for(lambda: next((ln for ln in b.out
                                              if ln.startswith(f"blik: grid stars on 5 cells ({mark})")), None), 10)
                plates = {int(m.group(1)): tuple(int(v) for v in m.groups()[1:]) for m in plate_re.finditer(said or "")}
                check(f"SB: the five rated cells, and only they, say a plate with the {mark} ({sorted(plates)})",
                      sorted(plates) == [0, 1, 2, 3, 4], str(said))
                if sorted(plates) != [0, 1, 2, 3, 4]:
                    continue
                img = grab()
                looks = {i: plate_seen(img, *plates[i]) for i in plates}
                check(f"SB: each plate on screen is dark with light ink ({looks})",
                      all(lo < 100 and hi > 170 for lo, hi in looks.values()), str(looks))
                # the same place in the unrated (5) and the rejected (6) cell shows the white picture
                px, py, pw, ph = plates[0]
                off = (px - corner(0)[0], py - corner(0)[1])
                none = {i: plate_seen(img, corner(i)[0] + off[0], corner(i)[1] + off[1], pw, ph) for i in (5, 6)}
                check(f"SB: the unrated and the rejected cell show no plate there ({none})",
                      all(lo > 200 for lo, _ in none.values()), str(none))
                sb_spot.append((off[0], off[1], pw, ph))
            else:
                # the plate's place is SB's (the same cell and font size): its first plate's offset
                img = grab()
                spot = sb_spot[0] if sb_spot else None
                flat = {i: plate_seen(img, corner(i)[0] + spot[0], corner(i)[1] + spot[1], spot[2], spot[3])
                        for i in range(5)} if spot else {}
                said = b.lines("blik: grid stars on ")
                check(f"SC: stars = false: no plate on the rated cells ({flat}), none said ({said})",
                      bool(flat) and all(lo > 200 for lo, _ in flat.values()) and not said, str(flat))
        finally:
            b.stop()


def time_cases(rig, kb, drv):
    """TI, TB (T-327, D-341 R4): shift+o's time order on generated pictures, and its pass on public-camera."""
    from PIL import Image  # noqa: PLC0415
    folder = SCRATCH / "timeorder"
    folder.mkdir(exist_ok=True)
    for old in folder.iterdir():
        old.unlink()
    # capture times against the names: e is the oldest, a the newest; the PNG has none, its file time
    # falls between c and b
    times = {"a": "2026:05:02 10:00:09", "b": "2026:05:02 10:00:07", "c": "2026:05:02 10:00:05",
             "d": "2026:05:02 10:00:03", "e": "2026:05:02 10:00:01"}
    for name, when in times.items():
        exif = Image.Exif()
        exif.get_ifd(0x8769)[0x9003] = when  # DateTimeOriginal
        Image.new("RGB", (800, 600), (90, 90, 90)).save(folder / f"{name}.jpg", exif=exif.tobytes())
    png = folder / "n.png"
    Image.new("RGB", (800, 600), (90, 90, 90)).save(png)
    between = time.mktime((2026, 5, 2, 10, 0, 6, 0, 0, -1))  # local time, as cameras record it
    os.utime(png, (between, between))
    want = ["e.jpg", "d.jpg", "c.jpg", "n.png", "b.jpg", "a.jpg"]

    def run(name, where, body):
        env = rig.env_for(f"blik-{name}", fresh=True)
        conf = SCRATCH / f"{name}.toml"
        conf.write_text('[ui]\nchrome = "minimal"\n[plugins]\nassess = false\n')
        sock = SCRATCH / f"{name}.sock"
        sock.unlink(missing_ok=True)
        b = Blik(env, "--config", str(conf), f"--input-ipc-server={sock}", str(where))
        try:
            if (check(f"{name}: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
                    and check(f"{name}: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))):
                body(b, sock)
        finally:
            b.stop()

    def ti(b, sock):
        own = names_of(sock)
        kb.tap("shift+o")
        done = wait_for(lambda: b.line("blik: time pass"), 10)
        check(f"TI: the pass counts 5 by EXIF and 1 by file time ({done})",
              done is not None and done.startswith("blik: time pass 6 read, 5 by EXIF, 1 by file time, 0 without"),
              str(done))
        got = names_of(sock)
        check(f"TI: shift+o orders the folder by capture time, the PNG by its file time ({got})", got == want,
              f"want {want}")
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError("blik is not focused - shift+o not sent")
        kb.tap("shift+o")
        back = wait_for(lambda: b.line("blik: order list"), 3)
        got = names_of(sock)
        check(f"TI: shift+o again goes back to the folder's order ({got})", back is not None and got == own,
              f"want {own}")

    def tb(b, sock):
        kb.tap("shift+o")
        done = wait_for(lambda: b.line("blik: time pass"), 20)
        m = re.match(r"blik: time pass (\d+) read, (\d+) by EXIF, (\d+) by file time, (\d+) without, (\d+) ms",
                     done or "")
        check(f"TB: the time pass over public-camera ({done})", m is not None and int(m.group(1)) >= 10, str(done))

    # TG: in the time order g e f d | c b | a (e and f at one second keep their list order); d -> c is
    # 6 s and b -> a 288 s, over the 3 s default, d's 3 s after e is not
    groups = SCRATCH / "timegroups"
    groups.mkdir(exist_ok=True)
    for old in groups.iterdir():
        old.unlink()
    gtimes = {"a": "10:05:00", "b": "10:00:12", "c": "10:00:10", "d": "10:00:04", "e": "10:00:01",
              "f": "10:00:01", "g": "10:00:00"}
    for name, when in gtimes.items():
        exif = Image.Exif()
        exif.get_ifd(0x8769)[0x9003] = f"2026:05:03 {when}"  # DateTimeOriginal
        Image.new("RGB", (320, 240), (90, 90, 90)).save(groups / f"{name}.jpg", exif=exif.tobytes())

    def tg(b, sock):
        def key(chord, line, timeout=5):
            seen = len(b.out)
            if focused_pid(drv) != b.proc.pid:
                raise RuntimeError(f"blik is not focused - {chord} not sent")
            kb.tap(chord)
            return wait_for(lambda: next((ln for ln in b.out[seen:] if ln.startswith(line)), None), timeout)

        def pos():
            return (ipc(sock, "get_property", "playlist-pos") or {}).get("data")

        got = key("ctrl+Right", "blik: alert group_next: in the time order only")  # T-332: the id first
        check(f"TG: ctrl+right outside the time order says it needs it ({got})", got is not None, str(b.out[-3:]))
        done = key("shift+o", "blik: time pass", 10)
        got = names_of(sock)
        want_g = ["g.jpg", "e.jpg", "f.jpg", "d.jpg", "c.jpg", "b.jpg", "a.jpg"]
        check(f"TG: the time order ({got})", done is not None and got == want_g, f"want {want_g}")
        steps = [(0, "ctrl+Right", "blik: group 2 of 3, 2 pictures, first at 5", 4),
                 (None, "ctrl+Right", "blik: group 3 of 3, 1 picture, first at 7", 6),
                 (None, "ctrl+Right", "blik: group jump: the last time group already", 6),
                 (None, "ctrl+Left", "blik: group 2 of 3, 2 pictures, first at 5", 4),
                 (2, "ctrl+Right", "blik: group 2 of 3, 2 pictures, first at 5", 4),
                 (5, "ctrl+Left", "blik: group 1 of 3, 4 pictures, first at 1", 0),
                 (None, "ctrl+Left", "blik: group jump: the first time group already", 0)]
        for start, chord, line, at in steps:
            if start is not None:
                ipc(sock, "set_property", "playlist-pos", start)
                if not pos_is(sock, start, 3):
                    check(f"TG: at position {start} before {chord}", False, str(pos()))
                    continue
            got = key(chord, line)
            where = pos()
            check(f"TG: {chord} from {start if start is not None else 'there'} -> {line[6:]} (at {where})",
                  got is not None and where == at, f"want {at}, {b.out[-2:]}")
        got = key("Return", "blik: grid group bars on ")
        check(f"TG: the grid says a bar before cells 5 and 7 ({got})",
              got == "blik: grid group bars on 2 cells: 5 7", str(got))
        # on screen: the bar is the theme's text colour in the cell's left margin (crates/blik/src/grid.rs,
        # INSET / 2 wide), where a cell without one shows the grid's background
        lay_re = re.compile(r"blik: grid layout first cell at (-?\d+),(-?\d+), (\d+) columns, pitch ([\d.]+)$")
        cell_re = re.compile(r"blik: grid settled, cell (\d+) px")
        lay = wait_for(lambda: next((m.groups() for ln in b.out if (m := lay_re.match(ln))), None), 15)
        cell = wait_for(lambda: next((int(m.group(1)) for ln in b.out if (m := cell_re.match(ln))), None), 15)
        if not check(f"TG: the grid settled with its layout ({lay}, cell {cell})", bool(lay and cell)):
            return
        x0, y0, cols, pitch = int(lay[0]), int(lay[1]), int(lay[2]), float(lay[3])
        shot = SCRATCH / "TG-shot.png"
        subprocess.run(["grim", str(shot)], env=drv, check=True)
        img = Image.open(shot).convert("RGB")
        shot.unlink()

        def margin(i):
            r, g, bl = img.getpixel((x0 + round((i % cols) * pitch) + 1, y0 + (i // cols) * cell + cell // 2))
            return (r * 299 + g * 587 + bl * 114) // 1000
        lit = {i + 1: margin(i) for i in range(7)}
        check(f"TG: on screen the margins of cells 5 and 7 are lit, the others dark (luma {lit})",
              all((v > 180) == (i in (5, 7)) for i, v in lit.items()), str(lit))

    run("TI", folder, ti)
    run("TG", groups, tg)
    run("TB", ROOT / "bench" / "images" / "public-camera", tb)


def filter_cases(rig, kb, drv):
    """FA .. FE (T-200): ctrl+f's four states on generated pictures with scratch sidecars."""
    from PIL import Image  # noqa: PLC0415
    folder = SCRATCH / "listfilter"
    target = SCRATCH / "listfilter-target"
    for d in (folder, target):
        d.mkdir(exist_ok=True)
        for old in d.iterdir():
            old.unlink()
    colours = {"a": (200, 40, 30), "b": (40, 160, 60), "c": (30, 60, 200), "d": (220, 200, 40), "e": (120, 120, 120)}
    for name, rgb in colours.items():
        Image.new("RGB", (800, 600), rgb).save(folder / f"{name}.png")
    xmp_sidecar(folder / "a.png", rating=3)
    xmp_sidecar(folder / "c.png", label="Red")
    xmp_sidecar(folder / "d.png", rating=5, label="Blue")
    xmp_sidecar(folder / "e.png", rating=-1)
    text_screen(folder / "s.png")
    env = rig.env_for("blik-FA", fresh=True)
    conf = SCRATCH / "FA.toml"
    conf.write_text(f'[ui]\nchrome = "minimal"\n[cull]\narm_on_start = true\n[targets]\n1 = "{target}"\n')
    sock = SCRATCH / "FA.sock"
    sock.unlink(missing_ok=True)
    b = Blik(env, "--config", str(conf), f"--input-ipc-server={sock}", str(folder))

    def names():
        return names_of(sock)

    def step(want_line, timeout=10):
        seen = len(b.out)
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError("blik is not focused - ctrl+f not sent")
        kb.tap("ctrl+f")
        return wait_for(lambda: next((ln for ln in b.out[seen:] if ln.startswith(want_line)), None), timeout)

    try:
        if not (check("FA: first paint", wait_for(lambda: b.line("blik: first-paint"), 15))
                and check("FA: blik has the focus", wait_for(lambda: focused_pid(drv) == b.proc.pid, 5))):
            return
        got = step("blik: filter: rated 1+, ")
        check(f"FA: ctrl+f shows the rated ({got})", got == "blik: filter: rated 1+, 2 of 6", str(got))
        check("FA: the list holds a.png and d.png", names() == ["a.png", "d.png"], str(names()))
        got = step("blik: filter: labelled, ")
        check(f"FB: ctrl+f shows the labelled ({got})", got == "blik: filter: labelled, 2 of 6", str(got))
        check("FB: the list holds c.png and d.png", names() == ["c.png", "d.png"], str(names()))
        seen = len(b.out)
        kb.tap("1")
        moved = wait_for(lambda: next((ln for ln in b.out[seen:] if ln.startswith("blik: cull ")), None), 5)
        wait_for(lambda: sorted(x.name for x in target.iterdir()) == ["c.png", "c.png.xmp"], 0.9)
        check(f"FC: 1 moves only the shown picture, its sidecar along ({moved})",
              moved is not None and (target / "c.png").exists() and (folder / "d.png").exists()
              and sorted(x.name for x in target.iterdir()) == ["c.png", "c.png.xmp"],
              str(sorted(x.name for x in target.iterdir())))
        seen = len(b.out)
        kb.tap("u")
        wait_for(lambda: next((ln for ln in b.out[seen:] if ln.startswith("blik: cull ")), None), 5)
        wait_for(lambda: (folder / "c.png").exists() and (folder / "c.png.xmp").exists() and not any(target.iterdir()),
                 0.9)
        check("FC: u brings it back, its sidecar too", (folder / "c.png").exists() and (folder / "c.png.xmp").exists()
              and not any(target.iterdir()))
        got = step("blik: filter: no screenshots, ", 5)
        final = wait_for(lambda: b.line("blik: sharpness pass"), 20)
        wait_for(lambda: b.lines("blik: filter: no screenshots, ")[-1:] == ["blik: filter: no screenshots, 5 of 6"], 1.5)
        last = [ln for ln in b.out if ln.startswith("blik: filter: no screenshots, ")]
        check(f"FD: ctrl+f hides the screen once the pass has run ({last[-1:]})",
              final is not None and last and last[-1] == "blik: filter: no screenshots, 5 of 6", str(last[-3:]))
        check("FD: the list holds all but s.png", names() == ["a.png", "b.png", "c.png", "d.png", "e.png"], str(names()))
        got = step("blik: filter: all, ")
        check(f"FE: ctrl+f shows all again ({got})", got == "blik: filter: all, 6", str(got))
        check("FE: in the folder's order", names() == ["a.png", "b.png", "c.png", "d.png", "e.png", "s.png"],
              str(names()))
    finally:
        b.stop()


def main():
    launch_ledger.part("plugin")
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: build blik with the `wasm` feature first", file=sys.stderr)
        return 2
    version = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True).stdout
    if " wasm" not in version:
        print(f"{BLIK} has no `wasm` feature: {version.strip()}", file=sys.stderr)
        return 2
    if TIMED not in ("all", "skip", "only"):
        print(f"SUITE_TIMED must be all, skip or only, not {TIMED!r}", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-plugin", SCRATCH / "rig")
    rig.up(gui=True)
    kb = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        if TIMED == "only":
            sharpness_cases(rig, kb, rig.driver_env())
        elif os.environ.get("CASES") == "list":
            list_cases(rig, kb, rig.driver_env())
        elif os.environ.get("CASES") == "brisque":
            brisque_cases(rig, kb)
        else:
            run(rig, kb)
            list_cases(rig, kb, rig.driver_env())
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, the rig still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        rig.down(quiet=True)
    failed = [n for n, ok in RESULTS if not ok]
    launch_ledger.report("plugin")
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
