"""H-200's three pictures: a card whose words are red and green as sRGB has them on Display P3's own red and green (one
colour each once cut to sRGB), a CC0 night photo developed from bench/images/public-raw in P3, a sky gradient.
usage: python -I pictures.py [DIR]; DIR holds photo-src.jpg, the photo's P3 pixels without a profile."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
ROOT = Path(__file__).resolve().parents[2]
HERE = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "bench/scratch/h193"
icc = Image.open(ROOT / "crates/blik-core/testdata/colour-p3.png").info["icc_profile"]
W, H = 1600, 1100
im = Image.new("RGB", (W, H)); d = ImageDraw.Draw(im); f = ImageFont.truetype("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", 300)
for k, (ground, ink, word) in enumerate((((255, 0, 0), (234, 51, 35), "RYBA"), ((0, 255, 0), (117, 251, 76), "MOST"))):
    y = k * H // 2
    d.rectangle((0, y, W, y + H // 2), fill=ground)
    d.text((W // 2, y + H // 4), word, font=f, fill=ink, anchor="mm")
im.save(HERE / "1-card.png", icc_profile=icc)
Image.open(HERE / "photo-src.jpg").save(HERE / "2-photo.jpg", quality=95, icc_profile=icc)
t = np.linspace(0, 1, W)[None, :, None]
sky = np.array([20, 60, 190]) * (1 - t) + np.array([120, 190, 250]) * t
Image.fromarray(np.repeat(sky.round().astype(np.uint8), H, 0)).save(HERE / "3-sky.png", icc_profile=icc)

