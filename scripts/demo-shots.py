#!/usr/bin/env python
"""T-069: the README's pictures and its film, made again by one command: just demo [stills] [film] [moving]

blik runs in bench_kit's private headless sway, never on the owner's screen, on CC0 and public-domain material only
(bench/sets/SOURCES.toml, SOURCES-videos.toml; nothing to credit, the authors stand there). It sees a photo library made
here as /mnt/nas (ui-shots.py's mount namespace), so no folder of this machine shows. Keys go through the kit's virtual
keyboard after a focus check and each waits for the frame that took it.

  stills   docs/media/*.jpg, 1600 x 900: zabagit shows png, jpg, gif and svg, 2 MiB of them on a page (D-490)
  film     docs/media/film.webm (AV1, no sound, under 4 MiB) and its still film.jpg. A line under the window names each
           key when it is pressed: the script writes the times down and burns them in below the picture, not over it.
  moving   docs/media/film.webp, out of film.webm and made with it: a picture that moves by itself, for GitHub, which plays no
           film of a repo. zabagit makes a player of film.webm and film.jpg and never loads this one (D-536).

BLIK=<a blik> picks the binary (default the installed one). Pauses in the film are its pace, not a check.
"""
import importlib.util
import os
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.dont_write_bytecode = True
import suite_waits  # noqa: E402
from suite_waits import drawing_stopped, hold, key_done, wait_for  # noqa: E402

_spec = importlib.util.spec_from_file_location("ui_shots", Path(__file__).with_name("ui-shots.py"))
ui = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ui)

SCRATCH = ROOT / "bench" / "scratch" / "demo"
OUT = ROOT / "docs" / "media"
SETS = ROOT / "bench" / "images"
STILL, FILM = (1600, 900), (1280, 720)
CAPTION = 48  # px under the film's window
STILL_CAP, FILM_CAP = 280 * 1024, 4 * 1024 * 1024  # the moving picture has the film's
CLIPS_CAP = 236 * 1024  # the seventh picture: what the six others leave of D-490's 1.9 MB
FFMPEG = ("ffmpeg", "-v", "error", "-nostdin", "-init_hw_device", "vulkan")
ZOOM_KEYS = 12  # presses of mpv's zoom key in the picture of the clips, 0.1 (log2) each
KEEPERS = "Pictures/2026/2026-12 Keepers"
SEEN = Path("/mnt/nas")

PHOTOS = {  # name in the library -> file of bench/images/_sources, or (video, second) for a frame of it
    "coast-clear-sky": "cc0-camera-01.jpg", "coast-polarizing-filter": "cc0-camera-02.jpg",
    "cathedral": "cc0-58mp.jpg", "granite-cliffs": "cc0-camera-07.jpg", "heat-exchanger": "cc0-camera-03.jpg",
    "island": ("v4k-kalem-boat.webm", 5), "minster-ceiling": "cc0-50mp.jpg", "mount-hiei": "cc0-12mp.jpg",
    "neuschwanstein": "cc0-pano-155mp.jpg", "old-map": "master-08.jpg", "panorama": "cc0-pano-79mp.jpg",
    "quill-cloud": "cc0-camera-04.jpg", "red-sculpture": ("vport-puerta-drone.webm", 30),
    "snow-crystals": "cc0-camera-05.jpg", "spruce-forest": "cc0-camera-06.jpg",
    "supertree": ("vhd-supertree-night.webm", 17), "tinder-fungus": "cc0-camera-08.jpg", "tugboats": "cc0-camera-09.jpg",
}
VIDEOS = {"video-1-island": "v4k-kalem-boat.webm", "video-2-city": "vhd-leningradskaya-aerial.webm",
          "video-3-gardens": "vhd-supertree-night.webm", "video-4-fireworks": "vport-fireworks.webm"}
HDR = {"v4k-kalem-boat.webm"}  # HLG: into SDR here, as mpv shows it; a plain frame of it is pale
TO_SDR = ("libplacebo=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv:tonemapping=bt.2390:"
          "format=yuv420p")
# the clips compared in step: four seconds of one video, and what three encoders make of it with the same few bits
ENCODED = ("vhd-supertree-night.webm", 16, {
    "the original": ("libx264", "-preset", "veryfast", "-crf", "12"),
    "H.264, 1 Mbit/s": ("libx264", "-preset", "slow", "-b:v", "1M"),
    "H.265, 1 Mbit/s": ("libx265", "-preset", "medium", "-b:v", "1M", "-x265-params", "log-level=error"),
    "AV1, 1 Mbit/s": ("libsvtav1", "-preset", "6", "-b:v", "1M"),
})
RATED = {"cathedral": 4, "coast-polarizing-filter": 5, "granite-cliffs": 3, "minster-ceiling": 5, "island": 4}
OTHER = {"2026/2026-10 Coast": 118, "2026/2026-08 Mountains": 64, "2026/2026-05 Garden": 33, "2025/2025-12 Winter": 42,
         "2025/2025-07 Lake": 86, "2024": 131, "Print": 0, "Wallpapers": 0}


def make_library():
    """The library, built once in the scratch: 2400 px copies, 20 s of each video at 720 lines, other folders of crops."""
    src, pics = SETS / "_sources", SCRATCH / "pics"
    pics.mkdir(parents=True, exist_ok=True)
    jobs = []
    for name, what in PHOTOS.items():
        out = pics / f"{name}.jpg"
        if out.exists():
            continue
        jobs.append(["vips", "thumbnail", str(src / what), f"{out}[Q=90,strip]", "2400"] if isinstance(what, str) else
                    [*FFMPEG, "-ss", str(what[1]), "-i", str(src / what[0]), "-frames:v", "1",
                     "-vf", TO_SDR if what[0] in HDR else "null", "-map_metadata", "-1", "-q:v", "2", str(out)])
    for name, what in VIDEOS.items():
        out = pics / f"{name}.mp4"
        if not out.exists():
            jobs.append([*FFMPEG, "-ss", "4", "-t", "20", "-i", str(src / what), "-an", "-vf",
                         "scale=-2:720" + ("," + TO_SDR if what in HDR else ""), "-c:v", "libx264", "-threads", "4", "-preset", "veryfast", "-crf", "20",
                         "-pix_fmt", "yuv420p", "-map_metadata", "-1", str(out)])
    running = [subprocess.Popen(j, stdin=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True) for j in jobs]
    for j, p in zip(jobs, running):
        err = p.communicate()[1]
        if p.returncode:
            raise SystemExit(f"demo: {j[0]} failed for {j[-1]}: {err[-300:]}")
    top = SCRATCH / "rig" / "library"
    crops = sorted((SETS / "public-riffle").glob("riffle-*.jpg"))
    at = 0
    for name, count in OTHER.items():
        d = top / "Pictures" / name
        d.mkdir(parents=True)
        for i in range(count):
            (d / f"P{1260001 + at}.jpg").symlink_to(crops[at % len(crops)])
            at += 1
    keep = top / KEEPERS
    keep.mkdir(parents=True)
    for i, f in enumerate(sorted(pics.iterdir())):
        os.link(f, keep / f.name)
        os.utime(f, (1766000000 + i * 9000,) * 2)  # hours apart: made in one second they would count as bursts
        if stars := RATED.get(f.stem):
            (keep / f"{f.name}.xmp").write_text(
                '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
                f'<rdf:Description xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="{stars}"/></rdf:RDF></x:xmpmeta>')
    return top


def make_clips(library):
    """The four encodes, made once in the scratch, and the list `--clip-screens` reads: its path as blik sees it."""
    what, at, ways = ENCODED
    made, lib = SCRATCH / "clips", library / "Videos"
    made.mkdir(parents=True, exist_ok=True)
    lib.mkdir(exist_ok=True)
    lines = []
    for i, (label, how) in enumerate(ways.items()):
        f = made / f"clip-{i}.mkv"
        if not f.exists():
            part = made / f"part-{i}.mkv"
            subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-ss", str(at), "-t", "4", "-i", str(SETS / "_sources" / what),
                            "-an", "-c:v", *how, "-pix_fmt", "yuv420p", "-map_metadata", "-1", str(part)],
                           check=True, stdin=subprocess.DEVNULL, env=dict(os.environ, SVT_LOG="1"))
            part.rename(f)
        if not (lib / f.name).exists():
            os.link(f, lib / f.name)
        lines.append(f"{SEEN}/Videos/{f.name}\t{label}\n")
    (lib / "clips.txt").write_text("".join(lines))
    return f"{SEEN}/Videos/clips.txt"


class Stage:
    """One blik in the rig, its keys, and when each was pressed."""

    def __init__(self, rig, kb, library, name, cfg, args):
        self.kb, self.drv, self.said = kb, rig.driver_env(), []
        env = rig.env_for(f"blik-demo-{name}", fresh=True)
        conf = SCRATCH / "configs" / f"{name}.toml"
        conf.parent.mkdir(parents=True, exist_ok=True)
        conf.write_text(cfg)
        self.b = ui.Blik(env, ["--config", str(conf), *args], lambda a: ui.in_library(library, env["XDG_RUNTIME_DIR"], a))
        if not wait_for(lambda: any(ui.FRAME.match(x) for x in list(self.b.out)), ui.WAIT):
            raise RuntimeError(f"{name}: no frame: {self.b.err[-2:]}")

    def key(self, key, says=None):
        """`key` pressed once blik has the focus, and taken by a frame; `says` is the film's caption from now on."""
        if not wait_for(lambda: ui.focused_pid(self.drv) == self.b.pid, ui.WAIT):
            raise RuntimeError(f"the focus is not on blik: {key} not sent")
        n0 = len(self.b.out)
        if says is not None:
            self.said.append((time.time(), says))
        self.kb.tap(key)
        if not key_done(self.b, n0, ui.WAIT):
            raise RuntimeError(f"no frame took {key}")

    def still(self, quiet=ui.QUIET_S):
        if not drawing_stopped(self.b, quiet, ui.WAIT):
            raise RuntimeError("still drawing")


CULL = f'[targets]\n1 = "{SEEN}/Pictures/Print"\n2 = "{SEEN}/Pictures/Wallpapers"\n'


def stills(rig, kb, ptr, library):
    from PIL import Image
    keep = SEEN / KEEPERS
    videos = [str(keep / f"{v}.mp4") for v in VIDEOS]

    def tiles(s):
        if not wait_for(lambda: len(ui.first_frames(s.b)) >= len(videos), ui.WAIT):
            raise RuntimeError("a tile drew no video")
        why = ui.hover(s.b, s.drv, ptr, [(r"blik: tile \d+ buttons ", "blik: tile buttons hidden"),
                                         (r"blik: tile \d+ strip ", "blik: tile strip hidden")])
        if why:
            raise RuntimeError(why)

    def clips(s):
        if not wait_for(lambda: any(x.startswith("blik: clip transport show") for x in list(s.b.out)), ui.WAIT):
            raise RuntimeError("the clips did not start together")
        s.key("space")
        if not wait_for(lambda: any(x.startswith("blik: clip transport pause") for x in list(s.b.out)), ui.WAIT):
            raise RuntimeError("the clips did not stop on one frame")
        for _ in range(ZOOM_KEYS):
            s.key("alt+shift+equal")
        s.still()

    def grid(s):
        s.key("Return")
        n0 = len(s.b.out)
        s.key("t")
        # a quiet window is not enough: the videos' thumbnails come seconds after the others
        if not wait_for(lambda: any(x.startswith("blik: grid settled") for x in s.b.out[n0:]), ui.WAIT):
            raise RuntimeError("a tile of the grid has no picture")
    todo = {
        "viewer": ('[ui]\nchrome = "full"\n', [str(keep / "neuschwanstein.jpg")], lambda s: None, True),
        "grid": ('[ui]\nchrome = "minimal"\n[grid]\ncell = 236\n', [str(keep / "granite-cliffs.jpg")],
                 grid, True),
        "sort": ('[ui]\nchrome = "minimal"\n' + CULL, [str(keep / "tinder-fungus.jpg")],
                 lambda s: (s.key("t"), s.key("Tab"), s.key("c"), s.still(), s.key("1")), True),
        "compare": ('[ui]\nchrome = "toolbar"\n', [str(keep / "coast-clear-sky.jpg")], lambda s: s.key("d"), True),
        "tiles": ('[ui]\nchrome = "minimal"\n', ["--tiles=best", *videos], tiles, False),
        "details": ('[ui]\nchrome = "toolbar"\n[grid]\nshape = "details"\n', [str(keep / "granite-cliffs.jpg")],
                    lambda s: s.key("Return"), True),
        # the last one: its folder would stand in the tree of the others
        "clips": ("[ui]\nchrome = 'minimal'\n", ["--clip-screens"], clips, False),
    }
    only = set(filter(None, os.environ.get("STILLS", "").split(",")))
    for name, (cfg, args, act, quiet) in todo.items():
        if only and name not in only:
            continue
        if name == "clips":
            args = [*args, make_clips(library)]
        s = Stage(rig, kb, library, name, cfg, args)
        try:
            if name not in ("tiles", "clips"):
                s.still()
            act(s)
            if quiet:
                s.still()
            shot = SCRATCH / f"{name}.png"
            subprocess.run(["grim", str(shot)], env=s.drv, check=True, stdin=subprocess.DEVNULL)
        finally:
            s.b.stop()
        save(Image.open(shot).convert("RGB"), name)


def scenes(s):
    """The film, about 40 seconds."""
    def pace(secs):
        hold(secs, "measured: the film's pace")
    s.said.append((time.time(), "blik opens a picture and its folder"))
    pace(2.0)
    for i in range(7):
        s.key("Right", "Right: the next picture")
        pace(0.45)
    pace(0.6)
    s.key("i", "i: info")
    pace(2.4)
    s.key("i", "")
    s.key("t", "t: the folder tree, two folders have a number")
    s.key("Tab")
    pace(2.4)
    s.key("c", "c: keys 1 to 9 on")
    pace(1.4)
    s.key("1", "1: move to Print")
    pace(1.5)
    s.key("2", "2: move to Wallpapers")
    pace(1.5)
    s.key("u", "u: undo")
    pace(1.9)
    s.key("c", "")
    s.key("Return", "Enter: the folder as a grid")
    pace(2.6)
    s.key("Home", "Home, Right, Enter: the second picture")
    pace(0.4)
    s.key("Right")
    pace(0.4)
    s.key("Return")
    s.key("t")
    pace(1.2)
    s.key("d", "d: compare with the next picture")
    pace(1.8)
    for i in range(3):
        s.key("equal", "+: zoom, synchronized")
        pace(0.4)
    pace(2.0)
    s.key("d", "")
    s.key("Return", "Enter: the grid")
    pace(0.5)
    s.key("End", "End, Left, Enter: a video plays")
    for _ in range(3):
        s.key("Left")
    pace(0.6)
    s.key("Return")
    pace(4.0)
    s.key("Return", "Enter, Shift+W: the grid, then four videos side by side")
    pace(1.0)
    s.key("shift+w")
    if not wait_for(lambda: len(ui.first_frames(s.b)) >= len(VIDEOS), ui.WAIT):
        raise RuntimeError("the four videos did not start: " + " ".join(s.b.err[-3:]))
    pace(6.0)


def save(im, name):
    # a colour for every pixel as long as it fits: small red and blue letters blur without it
    out = OUT / f"{name}.jpg"
    cap = CLIPS_CAP if name == "clips" else STILL_CAP
    for q, colour in ((92, 0), (88, 0), (84, 0), (84, 2), (78, 2), (70, 2)):
        im.save(out, "JPEG", quality=q, subsampling=colour, optimize=True, progressive=True)
        if out.stat().st_size <= cap:
            print(f"picture {name}: {out.stat().st_size // 1024} KiB, quality {q}", flush=True)
            return
    raise SystemExit(f"demo: {name} stays over {cap} bytes")


def film_still(video, at):
    # the README's picture for the film: its frame at `at` seconds without the caption, with a play mark on it
    from PIL import Image, ImageDraw
    shot = SCRATCH / "film-still.png"
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-ss", f"{at:.2f}", "-i", str(video), "-frames:v", "1", str(shot)],
                   check=True)
    im = Image.open(shot).convert("RGB").crop((0, 0, *FILM))
    x, y, n = FILM[0] // 2, FILM[1] // 2, 4  # drawn four times as large, for smooth edges
    mark = Image.new("L", (160 * n, 160 * n), 0)
    draw = ImageDraw.Draw(mark)
    draw.ellipse((0, 0, 160 * n - 1, 160 * n - 1), fill=190)
    im.paste((20, 20, 24), (x - 80, y - 80), mark.resize((160, 160), Image.LANCZOS))
    mark.paste(0, (0, 0, *mark.size))
    draw.ellipse((2 * n, 2 * n, 158 * n, 158 * n), outline=255, width=4 * n)
    draw.polygon([(60 * n, 42 * n), (60 * n, 118 * n), (122 * n, 80 * n)], fill=255)
    im.paste((255, 255, 255), (x - 80, y - 80), mark.resize((160, 160), Image.LANCZOS))
    save(im, "film")


def moving():
    out = OUT / "film.webp"
    for quality in (60, 50, 40):
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-i", str(OUT / "film.webm"), "-vf", "fps=10,scale=800:-2:flags=lanczos",
                        "-c:v", "libwebp_anim", "-quality", str(quality), "-compression_level", "4", "-loop", "0", str(out)], check=True)
        if out.stat().st_size <= FILM_CAP:
            print(f"moving picture: {out.stat().st_size / 2**20:.2f} MiB, quality {quality}", flush=True)
            return
    raise SystemExit("demo: the moving picture stays over 4 MiB")


def film(rig, kb, library):
    raw = SCRATCH / "film-raw.mkv"
    drv = rig.driver_env()
    log = open(SCRATCH / "recorder.log", "w")
    rec = subprocess.Popen(["wf-recorder", "-D", "-r", "60", "-y", "-c", "libx264rgb", "-p", "preset=ultrafast", "-p", "crf=8",
                            "-f", str(raw)], env=drv, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
    s = None
    try:
        # its own word that it records: the file has no byte before some buffer is full, long after for a still screen
        said = SCRATCH / "recorder.log"
        if not wait_for(lambda: "Output #0" in said.read_text(), 10):
            raise RuntimeError("the recorder did not start: " + said.read_text()[-300:])
        s = Stage(rig, kb, library, "film", '[ui]\nchrome = "minimal"\n[grid]\ncell = 190\n' + CULL, [str(SEEN / KEEPERS / "granite-cliffs.jpg")])
        first = next(int(m[1]) for x in s.b.out if (m := re.match(r"blik: frame unix_ms=(\d+) ", x))) / 1000
        scenes(s)
        end = time.time()
    finally:
        if s:
            s.b.stop()
        rec.send_signal(signal.SIGINT)
        rec.wait(20)
        log.close()
    # the recorder may start after blik's first frame, so the clock is set by the first key, a new picture: in the
    # recording it is the first change from one bright frame to another
    w, h = 64, 36
    gray = subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-i", str(raw), "-t", "10", "-vf", f"scale={w}:{h},format=gray",
                           "-r", "60", "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    frames = [gray[i:i + w * h] for i in range(0, len(gray) - w * h + 1, w * h)]
    n = next(i for i, (a, b) in enumerate(zip(frames, frames[1:]), 1)
             if min(sum(a), sum(b)) > w * h * 40 and sum(abs(x - y) for x, y in zip(a, b)) > w * h * 10)
    zero = s.said[1][0] - n / 60  # the recording's second 0 on the clock
    start = max(0.0, first - zero)
    length = end - zero - start
    ass = SCRATCH / "film.ass"
    said = [(t - zero - start, text) for t, text in s.said] + [(length, "")]

    def stamp(t):
        t = max(t, 0)
        return f"{int(t // 3600)}:{int(t // 60 % 60):02}:{t % 60:05.2f}"
    ass.write_text(
        f"[Script Info]\nPlayResX: {FILM[0]}\nPlayResY: {FILM[1] + CAPTION}\n\n[V4+ Styles]\n"
        "Format: Name, Fontname, Fontsize, PrimaryColour, OutlineColour, Bold, Alignment, MarginV, Outline, Shadow\n"
        "Style: key,DejaVu Sans,24,&H00F0F0F0,&H00000000,0,2,11,0,0\n\n[Events]\nFormat: Start, End, Style, Text\n"
        + "".join(f"Dialogue: {stamp(a)},{stamp(b)},key,{text}\n" for (a, text), (b, _) in zip(said, said[1:]) if text))
    out = OUT / "film.webm"
    for crf in (38, 44, 50, 56):
        subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-ss", f"{start:.3f}", "-t", f"{length:.3f}", "-i", str(raw), "-vf",
                        f"fps=30,pad={FILM[0]}:{FILM[1] + CAPTION}:0:0:color=0x18181c,subtitles={ass}", "-an", "-map_metadata", "-1",
                        "-c:v", "libsvtav1", "-preset", "5", "-crf", str(crf), "-g", "300", "-pix_fmt", "yuv420p10le", str(out)],
                       check=True, stderr=subprocess.PIPE)
        if out.stat().st_size <= FILM_CAP:
            break
    else:
        raise SystemExit("demo: the film stays over 4 MiB")
    film_still(out, length - 2)
    moving()
    print(f"film: {length:.1f} s, {out.stat().st_size / 2**20:.2f} MiB, crf {crf}; captions: "
          + "; ".join(f"{a:.1f} {text}" for a, text in said if text), flush=True)


def main():
    if os.environ.get("SELFTEST"):
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__, arguments=True)
    what = sys.argv[1:] or ["stills", "film"]
    if set(what) - {"stills", "film", "moving"}:
        raise SystemExit("usage: demo-shots.py [stills] [film] [moving]")
    if what == ["moving"]:
        return moving()
    for tool in ("bwrap", "grim", "wf-recorder", "ffmpeg", "vips"):
        if not shutil.which(tool):
            raise SystemExit(f"demo: {tool} is missing")
    sys.path.insert(0, str(ui.KIT))
    from bench_kit import rig as kit_rig
    from bench_kit.vkbd import VirtualKeyboard, VirtualPointer
    OUT.mkdir(parents=True, exist_ok=True)
    for part in what:
        size = STILL if part == "stills" else FILM
        rig = kit_rig.Rig("blik-demo", SCRATCH / "rig", force=True)  # nothing is measured: a busy box may show it
        rig.up(gui=True, mode=f"{size[0]}x{size[1]}@60Hz", reserve=(0, 0))
        kb = ptr = None
        try:
            if (SCRATCH / "rig" / "library").exists():
                rig.scratch_rmtree(SCRATCH / "rig" / "library")
            library = make_library()
            kb = VirtualKeyboard(rig.driver_env())
            if part == "stills":
                ptr = VirtualPointer(rig.driver_env())
                stills(rig, kb, ptr, library)
            else:
                film(rig, kb, library)
        finally:
            for c in (kb, ptr):
                if c:
                    c.close()
            rig.down(quiet=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
