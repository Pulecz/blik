"""H-201's picture as a still HDR10 clip: three white cards of 100, 203 and 400 nits, a lamp of 440 nits that fades into a
dark evening sky, grey steps from 0.5 to 400 nits. Made from numbers, so what it should look like is known.
usage: python -I picture.py OUT.mkv"""
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

W, H = 1920, 1080
FONT = "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf"
CARDS = [(100, "100 nits"), (203, "203 nits: paper white"), (400, "400 nits")]
STEPS = [0.5, 1, 2, 5, 10, 25, 50, 100, 203, 300, 400]


def pq(nits):
    y = (np.clip(nits, 0, None) / 10000) ** (2610 / 16384)
    return ((3424 / 4096 + 2413 / 128 * y) / (1 + 2392 / 128 * y)) ** (2523 / 32)


def scene():
    """Light in nits, BT.2020."""
    y, x = np.mgrid[0:H, 0:W].astype(float)
    down = np.clip(y / 760, 0, 1)[..., None]
    light = np.array([0.6, 1.0, 4.0]) * (1 - down) + np.array([14.0, 9.0, 7.0]) * down
    r = np.hypot(x - 960, y - 210)
    lamp = np.array([1.0, 0.86, 0.62])
    light += lamp * (90 * np.exp(-r / 55) + 12 * np.exp(-r / 220))[..., None]
    core = np.clip((92 - r) / 3, 0, 1)[..., None]  # a soft rim
    light = light * (1 - core) + 440 * lamp * core
    words = Image.new("L", (W, H))
    draw = ImageDraw.Draw(words)
    for i, (nits, name) in enumerate(CARDS):
        x0 = 90 + i * 600
        light[440:740, x0:x0 + 540] = nits
        draw.text((x0 + 270, 590), name, font=ImageFont.truetype(FONT, 40), fill=255, anchor="mm")
    for i, nits in enumerate(STEPS):
        x0 = round(i * W / len(STEPS))
        light[840:, x0:round((i + 1) * W / len(STEPS))] = nits
    ink = np.asarray(words)[..., None] / 255
    return light * (1 - ink) + 0.5 * ink


def main(out):
    raw = np.round(pq(scene()) * 65535).astype("<u2").tobytes()
    light = "master-display=G(8500,39850)B(6550,2300)R(35400,14600)WP(15635,16450)L(10000000,1):max-cll=440,120"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb48le", "-s", f"{W}x{H}", "-i", "-",
                    "-vf", "scale=in_range=pc:out_range=tv:out_color_matrix=bt2020nc,format=yuv420p10le,setpts=PTS-STARTPTS,"
                    "loop=loop=299:size=1,fps=5",
                    "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc", "-color_range", "tv",
                    "-c:v", "libx265", "-preset", "medium", "-x265-params",
                    f"log-level=error:qp=4:hdr10=1:repeat-headers=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:range=limited:{light}",
                    out], input=raw, check=True)


if __name__ == "__main__":
    main(sys.argv[1])
