#!/usr/bin/env python
"""Build the generated bench image sets (T-022, D-114) from the downloaded sources.

usage: python -I bench/make-sets.py [--set NAME,...] [--rebuild] [--jobs N] [--check-next]

Needs `python -I bench/fetch.py` first (bench/images/_sources/) and the local encoders: vips,
magick, avifenc, heif-enc, cjxl, exiftool. Every output is deterministic: the same sources and
encoder versions give the same bytes (`--check` compares a run against the files there).

Sets (each bench/images/<set>/ folder gets its files, on the NAS through a symlink; its bench/sets/<set>.toml
is tracked and says which file opens first, D-298):
  jpeg-sizes  real camera JPEGs from 1 MP to a 162 MP panorama, plus a progressive one and one
              with EXIF orientation 6 (shown turned)
  formats     ONE 12 MP photo in every format blik reads (the decode-isolating metric: the same
              pixels, only the codec differs), plus real animated GIFs, an animated WebP, SVGs, a
              transparent PNG and a 96 MP PNG
  many-10k    10,000 DISTINCT JPEGs of 1-4 MP (crops and scales of the 20 masters, quality 70-95,
              half with metadata kept) - the many-file folder for scan / grid / thumbnails, about
              7 GB. The old --gallery made 10,000 hard links to 10 files: 10 inodes, all cached.
  public-camera, public-sizes, public-formats  (T-068, D-153) the same roles as g80-jpeg,
              jpeg-sizes and formats from CC0 / public-domain sources only (the cc0-* entries and
              the PD / CC0 extras of SOURCES.toml), for published numbers and proof shots
  public-strips  (T-084) tall comic-style strips stacked from the CC0 camera frames, 1600 px wide
  public-riffle  (T-146, DESIGN 23) 300 distinct 4-12 MP crops of the ten CC0 camera photos, for the
              held-key riffle (more pictures than a 10 s hold makes keys)
  public-raw  (T-053, D-286) nine CC0 camera RAW files from SOURCES-raw.toml, one per format
  public-videos-1  (T-127, D-189) six CC0 videos (3 x 4K, 3 x Full HD) from SOURCES-videos.toml,
              20 s each, as their source stream and as H.264, HEVC 10-bit and AV1 (ffmpeg with
              libx264, libx265, libsvtav1); not built by default (--set public-videos-1)
  public-videos-2  (T-127 batch 2, T-131) two portrait CC0 clips in the same four codecs, and the
              media-server variants of a 30 s H.264 cut (chapters, two audio tracks, SRT, VobSub);
              needs Pillow for the VobSub bitmaps; not built by default
A set folder that already holds its files is left alone; --rebuild deletes the generated files of
the named sets first (never anything in _sources/).
"""

import argparse
import concurrent.futures
import hashlib
import os
import random
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
IMAGES = HERE / "images"  # the files, gitignored, on the NAS through a symlink (D-298)
SET_TOMLS = HERE / "sets"  # each set's tracked toml and the SOURCES lists (D-298)
SRC = IMAGES / "_sources"


def sh(*argv):
    r = subprocess.run([str(a) for a in argv], capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"make-sets: {' '.join(str(a) for a in argv)}\n{r.stderr.strip()}")
    return r.stdout


def src(name):
    p = SRC / name
    if not p.exists():
        raise SystemExit(f"make-sets: {p} missing - run `python -I bench/fetch.py` first")
    return p


def vips_size(path):
    return int(sh("vipsheader", "-f", "width", path)), int(sh("vipsheader", "-f", "height", path))


def copy(name, out):
    shutil.copyfile(src(name), out)


def jpeg_sizes(d):
    sh("vips", "thumbnail", src("master-01.jpg"), f"{d / 'a-1mp.jpg'}[Q=90]", 1224)
    copy("master-03.jpg", d / "b-12mp.jpg")
    copy("master-16.jpg", d / "c-22mp.jpg")
    copy("huge-01.jpg", d / "d-50mp.jpg")
    copy("huge-02.jpg", d / "e-60mp.jpg")
    copy("pano-01.jpg", d / "f-pano-75mp.jpg")
    copy("extreme-01.jpg", d / "g-pano-162mp.jpg")
    sh("vips", "jpegsave", src("master-05.jpg"), d / "h-progressive-12mp.jpg", "--Q", 90, "--interlace")
    copy("master-11.jpg", d / "i-exif-orientation-6.jpg")
    sh("exiftool", "-q", "-overwrite_original", "-n", "-Orientation=6", d / "i-exif-orientation-6.jpg")
    return "a-1mp.jpg", "b-12mp.jpg", "1 MP to a 162 MP panorama; progressive; EXIF orientation 6"


def formats(d):
    master = src("master-03.jpg")  # 4288x2848, 12.2 MP
    png = d / "02-png8.png"
    sh("vips", "copy", master, f"{png}[compression=6,strip]")
    sh("vips", "jpegsave", png, d / "01-jpeg.jpg", "--Q", 90, "--keep", "none")
    # no date / time chunks: magick stamps the write time, which made the file differ on every rebuild
    sh("magick", png, "-depth", 16, "-define", "png:compression-level=6", "-define", "png:exclude-chunks=date,time",
       d / "03-png16.png")
    sh("vips", "webpsave", png, d / "04-webp-lossy.webp", "--Q", 90)
    sh("vips", "webpsave", png, d / "05-webp-lossless.webp", "--lossless")
    sh("avifenc", "-q", 70, "-s", 6, "-j", 8, png, d / "06-avif.avif")
    sh("heif-enc", "-q", 70, png, "-o", d / "07-heic.heic")
    sh("cjxl", "-d", "1.0", "-e", 7, png, d / "08-jxl.jxl")
    sh("cjxl", "--lossless_jpeg=1", d / "01-jpeg.jpg", d / "09-jxl-from-jpeg.jxl")
    sh("vips", "tiffsave", png, d / "10-tiff.tif", "--compression", "deflate")
    sh("magick", png, "BMP3:" + str(d / "11-bmp.bmp"))
    copy("png-02.png", d / "12-png-alpha.png")
    copy("gif-03.gif", d / "13-gif-anim.gif")
    copy("gif-01.gif", d / "14-gif-anim-big.gif")
    sh("magick", src("gif-03.gif"), "-coalesce", "-quality", 80, d / "15-webp-anim.webp")
    copy("svg-01.svg", d / "16-svg-big.svg")
    copy("svg-02.svg", d / "17-svg.svg")
    copy("png-01.png", d / "18-png-96mp.png")
    copy("png-03.png", d / "19-png-31mp.png")
    return "01-jpeg.jpg", "02-png8.png", "one 12 MP photo in every format + animations, SVG, alpha, a 96 MP PNG"


def many(d, jobs, count=10000):
    masters = [src(f"master-{i:02d}.jpg") for i in range(1, 21)]
    sizes = [vips_size(m) for m in masters]
    rng = random.Random(22)  # T-022: fixed, so the same files every time
    shapes = [(4, 3), (3, 2), (16, 9), (3, 4), (2, 3), (1, 1)]
    plan = []
    for i in range(count):
        k = i % len(masters)
        w0, h0 = sizes[k]
        mp = min(4.0, max(1.0, rng.lognormvariate(0.7, 0.35)))  # median about 2 MP, like the owner's folder
        aw, ah = rng.choice(shapes)
        h = int((mp * 1e6 * ah / aw) ** 0.5)
        w = int(h * aw / ah)
        shrink = 2 if (w0 // 2 >= w * 1.2 and h0 // 2 >= h * 1.2 and rng.random() < 0.6) else 1
        sw, sh_ = w0 // shrink, h0 // shrink
        w, h = min(w, sw), min(h, sh_)
        left, top = rng.randrange(sw - w + 1), rng.randrange(sh_ - h + 1)
        q = rng.randrange(70, 96)
        keep = "all" if rng.random() < 0.5 else "none"
        out = d / f"img-{i:05d}.jpg"
        plan.append(["vips", "extract_area", f"{masters[k]}[shrink={shrink}]", f"{out}[Q={q},keep={keep}]",
                     left, top, w, h])
    with concurrent.futures.ThreadPoolExecutor(jobs) as ex:
        for n, _ in enumerate(ex.map(lambda a: sh(*a), plan), 1):
            if n % 1000 == 0:
                print(f"  many-10k: {n}/{count}", flush=True)
    return "img-00000.jpg", "img-00001.jpg", "10,000 distinct JPEGs, 1-4 MP, quality 70-95"


def public_camera(d):
    """g80-jpeg's role: ten 17.7 MP camera JPEGs from one camera, 01 and 02 consecutive shots."""
    for i in range(1, 11):
        copy(f"cc0-camera-{i:02d}.jpg", d / f"cc0-camera-{i:02d}.jpg")
    return "cc0-camera-01.jpg", "cc0-camera-02.jpg", "ten 17.7 MP camera JPEGs (CC0, one camera), name order; second directly follows first"


def public_riffle(d, jobs):
    """T-146 (DESIGN 23): 300 distinct JPEGs for the held-key riffle, cut from the ten CC0 camera
    photos (4 to 12 MP crops, quality 85 to 92, a fixed seed); neighbours never come from one photo."""
    masters = [src(f"cc0-camera-{i:02d}.jpg") for i in range(1, 11)]
    sizes = [vips_size(m) for m in masters]
    rng = random.Random(146)
    plan = []
    for i in range(300):
        k = (i * 3) % len(masters)  # 0 3 6 9 2 5 8 1 4 7: a neighbour is always another photo
        w0, h0 = sizes[k]
        mp = rng.uniform(4.0, 12.0)
        aspect = w0 / h0
        h = min(h0, int((mp * 1e6 / aspect) ** 0.5))
        w = min(w0, int(h * aspect))
        left, top = rng.randrange(w0 - w + 1), rng.randrange(h0 - h + 1)
        q = rng.randrange(85, 93)
        plan.append(["vips", "extract_area", masters[k], f"{d / f'riffle-{i:03d}.jpg'}[Q={q},keep=none]",
                     left, top, w, h])
    with concurrent.futures.ThreadPoolExecutor(jobs) as ex:
        list(ex.map(lambda a: sh(*a), plan))
    return "riffle-000.jpg", "riffle-001.jpg", "300 distinct 4-12 MP crops of the ten CC0 camera photos, quality 85-92"


def public_sizes(d):
    """jpeg-sizes' role from CC0 sources: 1 MP to a 155 MP panorama, progressive, EXIF orientation 6."""
    sh("vips", "thumbnail", src("cc0-12mp.jpg"), f"{d / 'a-1mp.jpg'}[Q=90]", 1224)
    copy("cc0-12mp.jpg", d / "b-12mp.jpg")
    copy("cc0-24mp.jpg", d / "c-24mp.jpg")
    copy("cc0-50mp.jpg", d / "d-50mp.jpg")
    copy("cc0-58mp.jpg", d / "e-58mp.jpg")
    copy("cc0-pano-79mp.jpg", d / "f-pano-79mp.jpg")
    copy("cc0-pano-155mp.jpg", d / "g-pano-155mp.jpg")
    sh("vips", "jpegsave", src("cc0-12mp.jpg"), d / "h-progressive-12mp.jpg", "--Q", 90, "--interlace")
    copy("cc0-camera-03.jpg", d / "i-exif-orientation-6.jpg")
    sh("exiftool", "-q", "-overwrite_original", "-n", "-Orientation=6", d / "i-exif-orientation-6.jpg")
    # T-186: the next goes to c-24mp, another scene; a-1mp is b-12mp scaled down, so a -> b was invisible at
    # fit size (B-58). It starts at b-12mp, its neighbour: from a-1mp bench.py refused the set (B-104). Only
    # the set's toml changes: no box has to rebuild its copy of the set.
    return "b-12mp.jpg", "c-24mp.jpg", "1 MP to a 155 MP panorama (CC0); progressive; EXIF orientation 6"


def public_formats(d):
    """formats' role: the CC0 12 MP master in every format, plus PD / CC0 animations, SVGs and PNGs."""
    master = src("cc0-12mp.jpg")  # 4000x3000, 12 MP
    png = d / "02-png8.png"
    sh("vips", "copy", master, f"{png}[compression=6,strip]")
    sh("vips", "jpegsave", png, d / "01-jpeg.jpg", "--Q", 90, "--keep", "none")
    sh("magick", png, "-depth", 16, "-define", "png:compression-level=6", "-define", "png:exclude-chunks=date,time",
       d / "03-png16.png")
    sh("vips", "webpsave", png, d / "04-webp-lossy.webp", "--Q", 90)
    sh("vips", "webpsave", png, d / "05-webp-lossless.webp", "--lossless")
    sh("avifenc", "-q", 70, "-s", 6, "-j", 8, png, d / "06-avif.avif")
    sh("heif-enc", "-q", 70, png, "-o", d / "07-heic.heic")
    sh("cjxl", "-d", "1.0", "-e", 7, png, d / "08-jxl.jxl")
    sh("cjxl", "--lossless_jpeg=1", d / "01-jpeg.jpg", d / "09-jxl-from-jpeg.jxl")
    sh("vips", "tiffsave", png, d / "10-tiff.tif", "--compression", "deflate")
    sh("magick", png, "BMP3:" + str(d / "11-bmp.bmp"))
    copy("png-02.png", d / "12-png-alpha.png")  # public domain
    copy("gif-03.gif", d / "13-gif-anim.gif")  # public domain
    copy("cc0-gif-anim-big.gif", d / "14-gif-anim-big.gif")  # CC0
    sh("magick", src("gif-03.gif"), "-coalesce", "-quality", 80, d / "15-webp-anim.webp")
    copy("svg-01.svg", d / "16-svg-big.svg")  # CC0
    copy("svg-02.svg", d / "17-svg.svg")  # public domain
    copy("png-01.png", d / "18-png-96mp.png")  # public domain (NASA)
    # 31 MP PNG made from a CC0 photo (formats' 19 came from a CC BY-SA one)
    sh("vips", "thumbnail", src("cc0-58mp.jpg"), f"{d / '19-png-31mp.png'}[compression=6,strip]", 6680)
    return "01-jpeg.jpg", "02-png8.png", "the CC0 12 MP photo in every format + PD / CC0 animations, SVG, alpha, a 96 MP PNG"


def public_strips(d):
    """T-084 (D-156, D-174, D-177): comic-style tall strips from the CC0 camera frames, 1600 px wide
    (the owner's typical strip, the controller's counts), each frame 1600x1200, stacked top to
    bottom:
    - a: 5 frames with 40 px white gutters, 1600x6160 PNG (a strip under the 8192 px texture limit);
    - b: 10 frames with gutters, 1600x12360 JPEG (over the limit);
    - c: 10 frames touching, 1600x12000 JPEG (no gutter: T-113's hard case);
    - d: one camera photo, so a strip's next picture is an ordinary one."""
    tmp = d / "_frames"
    tmp.mkdir()
    frames = []
    for i in range(1, 11):
        f = tmp / f"f{i:02d}.v"
        sh("vips", "thumbnail", src(f"cc0-camera-{i:02d}.jpg"), f, 1600)
        frames.append(str(f))
    sh("vips", "arrayjoin", " ".join(frames[:5]), d / "a-strip-5-gutters.png", "--across", 1, "--shim", 40,
       "--background", 255)
    sh("vips", "arrayjoin", " ".join(frames), f"{d / 'b-strip-10-gutters.jpg'}[Q=90]", "--across", 1, "--shim", 40,
       "--background", 255)
    sh("vips", "arrayjoin", " ".join(frames), f"{d / 'c-strip-10-touching.jpg'}[Q=90]", "--across", 1)
    copy("cc0-camera-01.jpg", d / "d-photo.jpg")
    shutil.rmtree(tmp)
    return ("a-strip-5-gutters.png", "b-strip-10-gutters.jpg",
            "tall strips from CC0 frames, 1600 px wide: 5 and 10 frames with gutters, 10 touching, then a photo")


# T-127, D-189: each CC0 source cut to its first 20 s, in the codecs a viewer meets. The source's own
# stream (VP9, VP8 or AV1 in WebM) is copied; the rest are re-encoded with a keyframe every 2 s.
VIDEO_CUT = "20"
VIDEO_BATCH1 = ["v4k-kalem-boat", "v4k-crewe-train", "v4k-drachenberg-morning",
                "vhd-supertree-night", "vhd-granvia-snow", "vhd-leningradskaya-aerial"]


def video_variants(src, d, stem, cut_s=VIDEO_CUT):
    """`stem`-source.webm (stream copy), -h264.mp4, -hevc10.mkv, -av1.mkv from one CC0 source."""
    cut = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i", src, "-t", cut_s,
           "-map", "0:v:0", "-map", "0:a:0?"]
    gop = ["-force_key_frames", "expr:gte(t,n_forced*2)"]
    sh(*cut, "-c", "copy", d / f"{stem}-source.webm")
    sh(*cut, *gop, "-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p",
       "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", d / f"{stem}-h264.mp4")
    sh(*cut, *gop, "-c:v", "libx265", "-preset", "medium", "-crf", "22", "-pix_fmt", "yuv420p10le",
       "-x265-params", "log-level=error", "-c:a", "copy", d / f"{stem}-hevc10.mkv")
    # SVT-AV1 takes its own keyframe interval (keyint=2s: keyframes at 0, 2.07, 4.07 s on a 59.94 fps cut)
    sh(*cut, "-c:v", "libsvtav1", "-preset", "8", "-crf", "32", "-pix_fmt", "yuv420p",
       "-svtav1-params", "keyint=2s", "-c:a", "copy", d / f"{stem}-av1.mkv")


def public_raw(d):
    """T-053 (D-286): one CC0 camera RAW per format blik opens by its embedded preview, as fetched."""
    names = [e["name"] for e in tomllib.loads((SET_TOMLS / "SOURCES-raw.toml").read_text())["file"]]
    for name in names:
        copy(name, d / name)
    return (names[0], names[1], "nine CC0 camera RAW files from raw.pixls.us, one per format (CR2, CR3, NEF, "
            "ARW, RW2, ORF, RAF, PEF, DNG), as the cameras wrote them")


def public_videos_1(d):
    """T-127 batch 1 (D-189): three 4K and three Full HD CC0 sources x four codecs, 20 s each."""
    for stem in VIDEO_BATCH1:
        src = SRC / f"{stem}.webm"
        if not src.exists():
            raise SystemExit(f"make-sets: {src.name} missing - python -I bench/fetch.py --manifest "
                             "bench/sets/SOURCES-videos.toml")
        print(f"make-sets: public-videos-1: {stem}", flush=True)
        video_variants(src, d, stem)
    return ("v4k-crewe-train-h264.mp4", "v4k-crewe-train-hevc10.mkv",
            ("CC0 videos, 20 s cuts: 3 x 4K + 3 x Full HD, each as its source stream (VP9, VP8 or AV1), "
             "H.264, HEVC 10-bit and AV1, a keyframe every 2 s"))


# T-127 batch 2: two portrait clips with sound, the drone pass cut to 60 s, in batch 1's four codecs.
VIDEO_BATCH2 = [("vport-fireworks", "20"), ("vport-puerta-drone", "60")]
# T-131 (tayang's media-server checks): re-muxes of one H.264 cut of the gull clip, 30 s.
MEDIA_CUT = "30"
MEDIA_CUES = [  # the session's own text (T-131): one cue per chapter or so, the last near the end
    (1.0, 4.0, "A herring gull in the rain."),
    (5.0, 9.0, "blik bench, batch 2: subtitle track one."),
    (11.0, 15.5, "Two lines in one cue:\nthe second line is longer than the first."),
    (21.0, 24.0, "Chapter 3 starts at 20 s."),
    (26.5, 29.5, "The last cue, half a second before the end."),
]
MEDIA_CHAPTERS = [(0, "Rain"), (10, "Wings"), (20, "Dance")]


def srt_text(cues):
    def ts(t):
        ms = round(t * 1000)
        return f"{ms // 3600000:02}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02},{ms % 1000:03}"
    return "".join(f"{i}\n{ts(a)} --> {ts(b)}\n{text}\n\n" for i, (a, b, text) in enumerate(cues, 1))


def spu_rle(rows):
    """DVD subpicture run-length code of `rows` (lists of 2-bit values), one byte-aligned line each."""
    out = bytearray()
    for row in rows:
        nib = []
        x = 0
        while x < len(row):
            v, n = row[x], 1
            while x + n < len(row) and row[x + n] == v and n < 255:
                n += 1
            code, width = (n << 2) | v, 1 if n < 4 else 2 if n < 16 else 3 if n < 64 else 4
            nib += [(code >> (4 * k)) & 0xF for k in reversed(range(width))]
            x += n
        if len(nib) % 2:
            nib.append(0)
        out += bytes((nib[k] << 4) | nib[k + 1] for k in range(0, len(nib), 2))
    return bytes(out)


def spu_packet(rows, x, y, secs):
    """One subpicture unit: the bitmap at (x, y), shown at once and hidden after `secs`."""
    top, bottom = spu_rle(rows[0::2]), spu_rle(rows[1::2])
    w, h = len(rows[0]), len(rows)
    ctrl = 4 + len(top) + len(bottom)
    seq2 = ctrl + 24
    area = bytes([x >> 4, ((x & 0xF) << 4) | ((x + w - 1) >> 8), (x + w - 1) & 0xFF,
                  y >> 4, ((y & 0xF) << 4) | ((y + h - 1) >> 8), (y + h - 1) & 0xFF])
    s1 = (b"\x00\x00" + seq2.to_bytes(2, "big") + b"\x01"
          + b"\x03\x32\x10"  # pixel values 3 2 1 0 -> palette 3 2 1 0 (1 white text, 2 black edge)
          + b"\x04\x0F\xF0"  # alpha: 3 clear, 2 and 1 opaque, 0 clear
          + b"\x05" + area + b"\x06" + (4).to_bytes(2, "big") + (4 + len(top)).to_bytes(2, "big") + b"\xff")
    s2 = round(secs * 90000 / 1024).to_bytes(2, "big") + seq2.to_bytes(2, "big") + b"\x02\xff"
    body = top + bottom + s1 + s2
    return (4 + len(body)).to_bytes(2, "big") + ctrl.to_bytes(2, "big") + body


def ps_packs(spu, pts):
    """The subpicture unit in 2048-byte MPEG-2 program stream packs (private stream 1, substream 0x20)."""
    def scr(t):
        return bytes([0x44 | ((t >> 27) & 0x38) | ((t >> 28) & 0x03), (t >> 20) & 0xFF,
                      ((t >> 12) & 0xF8) | 0x04 | ((t >> 13) & 0x03), (t >> 5) & 0xFF,
                      ((t << 3) & 0xF8) | 0x04, 0x01])
    stamp = bytes([0x21 | ((pts >> 29) & 0x0E), (pts >> 22) & 0xFF, ((pts >> 14) & 0xFE) | 1,
                   (pts >> 7) & 0xFF, ((pts << 1) & 0xFE) | 1])
    out, at = bytearray(), 0
    while at < len(spu):
        head = b"\x81\x80\x05" + stamp if at == 0 else b"\x81\x00\x00"
        room = 2048 - 14 - 6 - len(head) - 1
        n = min(room, len(spu) - at)
        left = room - n
        if 0 < left < 6:  # too small for a padding packet: carry the last bytes to the next pack
            n -= 6 - left
        pes = head + b"\x20" + spu[at:at + n]
        pack = b"\x00\x00\x01\xba" + scr(pts) + b"\x01\x89\xc3\xf8" + b"\x00\x00\x01\xbd"
        pack += len(pes).to_bytes(2, "big") + pes
        pad = 2048 - len(pack)
        if pad:
            pack += b"\x00\x00\x01\xbe" + (pad - 6).to_bytes(2, "big") + b"\xff" * (pad - 6)
        out += pack
        at += n
    return bytes(out)


def vobsub(cues, size, stem):
    """`stem`.idx + `stem`.sub: each cue drawn in DejaVu Sans Bold, white with a black edge, centred
    above the bottom of a `size` frame. No GUI program (POSTMORTEM 2026-11-05)."""
    from PIL import Image, ImageDraw, ImageFont
    font = ImageFont.truetype("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", 44)
    sub, lines = bytearray(), []
    for a, b, text in cues:
        probe = ImageDraw.Draw(Image.new("L", (1, 1)))
        box = probe.multiline_textbbox((0, 0), text, font=font, stroke_width=3, align="center")
        l, t, r, btm = (round(v) for v in box)  # Pillow 13 gives floats
        img = Image.new("L", (r - l + 8, btm - t + 8), 0)
        draw = ImageDraw.Draw(img)
        draw.fontmode = "1"  # no antialiasing: only the three values below
        draw.multiline_text((4 - l, 4 - t), text, font=font, fill=255, stroke_width=3, stroke_fill=128,
                            align="center")
        w, h = img.size
        px = img.tobytes()
        rows = [[1 if v == 255 else 2 if v == 128 else 0 for v in px[k * w:(k + 1) * w]] for k in range(h)]
        x, y = (size[0] - w) // 2, size[1] - 60 - h
        ms = round(a * 1000)
        lines.append(f"timestamp: {ms // 3600000:02}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02}:{ms % 1000:03}, "
                     f"filepos: {len(sub):09x}")
        sub += ps_packs(spu_packet(rows, x, y, b - a), round(a * 90000))
    pal = ", ".join(["000000", "ffffff", "000000", "808080"] + ["000000"] * 12)
    Path(f"{stem}.sub").write_bytes(sub)
    Path(f"{stem}.idx").write_text(
        "# VobSub index file, v7 (do not modify this line!)\n"
        f"size: {size[0]}x{size[1]}\norg: 0, 0\nscale: 100%, 100%\nalpha: 100%\nsmooth: OFF\n"
        "fadein/out: 0, 0\nalign: OFF at LEFT TOP\ntime offset: 0\nforced subs: OFF\n"
        f"palette: {pal}\ncustom colors: OFF, tridx: 0000, colors: 000000, 000000, 000000, 000000\n"
        "langidx: 0\nid: en, index: 0\n" + "\n".join(lines) + "\n")


def media_variants(src_path, d, stem, tmp):
    """T-131: chapters, two audio tracks, a text and a bitmap subtitle track, each over one H.264 cut."""
    q = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", "-y"]
    base = tmp / f"{stem}-base.mkv"
    sh(*q, "-i", src_path, "-t", MEDIA_CUT, "-map", "0:v:0", "-map", "0:a:0",
       "-force_key_frames", "expr:gte(t,n_forced*2)", "-c:v", "libx264", "-preset", "medium", "-crf", "20",
       "-pix_fmt", "yuv420p", "-c:a", "copy", base)
    meta = tmp / "chapters.txt"
    ends = [t for t, _ in MEDIA_CHAPTERS[1:]] + [int(MEDIA_CUT)]
    meta.write_text(";FFMETADATA1\n" + "".join(
        f"[CHAPTER]\nTIMEBASE=1/1000\nSTART={t * 1000}\nEND={e * 1000}\ntitle={name}\n"
        for (t, name), e in zip(MEDIA_CHAPTERS, ends)))
    keep = ["-map", "0:v", "-map", "0:a", "-c", "copy"]
    sh(*q, "-i", base, "-i", meta, "-map_chapters", "1", *keep, d / f"{stem}-chapters.mkv")
    sh(*q, "-i", base, "-map", "0:v", "-map", "0:a", "-map", "0:a", "-c:v", "copy", "-c:a:0", "copy",
       "-c:a:1", "aac", "-b:a:1", "160k", "-ac:a:1", "2", "-metadata:s:a:0", "title=Source",
       "-metadata:s:a:1", "title=AAC stereo", "-disposition:a:0", "default", "-disposition:a:1", "0",
       d / f"{stem}-2audio.mkv")
    srt = tmp / f"{stem}.srt"
    srt.write_text(srt_text(MEDIA_CUES))
    sh(*q, "-i", base, "-i", srt, *keep, "-map", "1:s", "-c:s", "srt", "-metadata:s:s:0", "language=eng",
       d / f"{stem}-srt.mkv")
    vobsub(MEDIA_CUES, (1920, 1080), tmp / stem)
    sh(*q, "-i", base, "-i", tmp / f"{stem}.idx", *keep, "-map", "1:s", "-c:s", "copy",
       "-metadata:s:s:0", "language=eng", d / f"{stem}-dvdsub.mkv")


def public_videos_2(d):
    """T-127 batch 2 (D-189) with T-131's media-server variants."""
    tmp = d / "_tmp"
    tmp.mkdir(exist_ok=True)
    try:
        for stem, cut in VIDEO_BATCH2 + [("vhd-gull-rain", None)]:
            src_path = SRC / f"{stem}.webm"
            if not src_path.exists():
                raise SystemExit(f"make-sets: {src_path.name} missing - python -I bench/fetch.py --manifest "
                                 "bench/sets/SOURCES-videos.toml")
            print(f"make-sets: public-videos-2: {stem}", flush=True)
            if cut:
                video_variants(src_path, d, stem, cut)
            else:
                media_variants(src_path, d, stem, tmp)
    finally:
        shutil.rmtree(tmp)
    return ("vport-fireworks-h264.mp4", "vport-fireworks-hevc10.mkv",
            ("CC0 videos, batch 2: two portrait clips with sound (20 s, and the drone pass 60 s) in the four "
             "codecs of batch 1; the gull clip cut to 30 s of H.264 with chapters, two audio tracks, an SRT "
             "track and a VobSub (dvdsub) track"))


SETS = {"jpeg-sizes": jpeg_sizes, "formats": formats, "many-10k": many,
        "public-camera": public_camera, "public-sizes": public_sizes, "public-formats": public_formats,
        "public-strips": public_strips, "public-videos-1": public_videos_1, "public-videos-2": public_videos_2,
        "public-riffle": public_riffle, "public-raw": public_raw}


# the sets whose first -> second is a measured next (bench.py --next): the two must look different at fit size
NEXT_SETS = ("public-camera", "public-sizes")
SCENE_MIN = 10.0  # mean grey difference at 64x48, of 255 (T-186: a-1mp against b-12mp, one photo, was 3.1)


def grey_64x48(path, tmp):
    """The picture at 64x48 (vips thumbnail, EXIF turned), grey (Rec. 601 weights), as 3072 numbers."""
    out = tmp / (path.stem + ".ppm")
    sh("vips", "thumbnail", path, out, 64, "--height", 48, "--size", "force")
    b, end, seen = out.read_bytes(), 0, []
    while len(seen) < 3:  # P6, "W H", the max value; vips writes a comment line among them
        nl = b.index(b"\n", end)
        if not b.startswith(b"#", end):
            seen.append(b[end:nl])
        end = nl + 1
    w, h = map(int, seen[1].split())
    px = b[end:end + w * h * 3]
    return [(px[i] * 299 + px[i + 1] * 587 + px[i + 2] * 114) / 1000 for i in range(0, len(px), 3)]


def scene_difference(a, b):
    with tempfile.TemporaryDirectory() as t:
        ga, gb = grey_64x48(a, Path(t)), grey_64x48(b, Path(t))
    return sum(abs(x - y) for x, y in zip(ga, gb)) / len(ga)


def not_next(names, first, second):
    """Why `second` is not the picture after `first` in name order, or '' (B-104: T-186 chose a pair with
    another file between, and every run of public-sizes ended at bench.py's own check)."""
    names = sorted(names)
    if first not in names or second not in names:
        return f"{first} or {second} is not in the set"
    i, j = names.index(first), names.index(second)
    return "" if j == i + 1 else f"{second} does not directly follow {first} in name order"


def selftest_next():
    """The pair of every tracked set that lists its files, and the pair T-186 had chosen."""
    bad, sets = [], 0
    for p in sorted(SET_TOMLS.glob("*.toml")):
        t = tomllib.loads(p.read_text())
        if "first" in t and "files" in t:
            sets += 1
            why = not_next(t["files"], t["first"], t["second"])
            if why:
                bad.append(f"{p.stem}: {why}")
    if not not_next(["a", "b", "c"], "a", "c") or not not_next(["a", "b"], "b", "a") or not_next(["b", "a"], "a", "b"):
        bad.append("not_next")
    print(f"next pair selftest: {'FAIL ' + '; '.join(bad) if bad or not sets else 'ok'} ({sets} sets, 3 pairs)")
    return 1 if bad or not sets else 0


def check_next(d, name, first, second):
    if name not in NEXT_SETS:
        return
    why = not_next([p.name for p in d.iterdir()], first, second)
    if why:
        raise SystemExit(f"make-sets: {name}: {why}")
    diff = scene_difference(d / first, d / second)
    print(f"make-sets: {name}: {first} -> {second} differ by {diff:.1f} of 255 at 64x48 (> {SCENE_MIN:.0f} needed)")
    if diff <= SCENE_MIN:
        raise SystemExit(f"make-sets: {name}: the next from {first} to {second} would be invisible at fit size")


def write_set_toml(d, name, first, second, note):
    files = sorted(p.name for p in d.iterdir())
    src = ("SOURCES-videos.toml\n# (T-127, D-189)" if name.startswith("public-videos")
           else "SOURCES-raw.toml\n# (T-053, D-286)" if name == "public-raw" else "SOURCES.toml\n# (T-022, D-114)")
    lines = [(f'# Image set "{name}" - generated by `python -I bench/make-sets.py` from bench/sets/{src}. '
              f"The files are in bench/images/{name}/ (gitignored, the NAS, D-298); this file is tracked."),
             f'first = "{first}"', f'second = "{second}"', f'note = "{note}"', f"count = {len(files)}"]
    if len(files) <= 40:
        lines.append("files = [" + ", ".join(f'"{f}"' for f in files) + "]")
    if name.startswith("public-videos"):
        # the bytes a copy on another box must match (encoders differ by version, so a rebuild may not)
        lines.append("\n[sha256]")
        lines += [f'"{f}" = "{h}"' for f, h in digest_all(d).items()]
    (SET_TOMLS / f"{name}.toml").write_text("\n".join(lines) + "\n")


def digest_all(d):
    return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(d.iterdir())}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--set", default=",".join(k for k in SETS if not k.startswith("public-videos")),
                    help="comma list (default: every picture set; the video sets only by name)")
    ap.add_argument("--rebuild", action="store_true", help="delete the named sets' generated files first")
    ap.add_argument("--check", action="store_true", help="rebuild into a scratch folder, compare the bytes")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    ap.add_argument("--check-next", action="store_true",
                    help="only check that each built next set's first and second differ at fit size (T-186)")
    ap.add_argument("--selftest-next", action="store_true", help="each tracked set's pair is two neighbours (B-104)")
    args = ap.parse_args()
    if args.selftest_next:
        return selftest_next()
    if args.check_next:
        for name in [n for n in args.set.split(",") if n in NEXT_SETS]:
            t = tomllib.loads((SET_TOMLS / f"{name}.toml").read_text())
            check_next(IMAGES / name, name, t["first"], t["second"])
        return 0
    for name in args.set.split(","):
        if name not in SETS:
            raise SystemExit(f"make-sets: no set {name} (have {', '.join(SETS)})")
        d = IMAGES / name
        if args.check:
            tmp = HERE / "scratch" / f"make-sets-check-{name}"
            shutil.rmtree(tmp, ignore_errors=True)
            tmp.mkdir(parents=True)
            fn = SETS[name]
            fn(tmp, args.jobs) if name in ("many-10k", "public-riffle") else fn(tmp)
            a, b = digest_all(d), digest_all(tmp)
            same = sum(1 for k in a if b.get(k) == a[k])
            differ = sorted(k for k in a if b.get(k) != a[k])
            print(f"make-sets: {name}: {same} of {len(a)} files byte-identical on a rebuild"
                  + (f"; differ: {', '.join(differ)}" if differ else ""))
            shutil.rmtree(tmp)
            continue
        d.mkdir(parents=True, exist_ok=True)
        present = list(d.iterdir())
        if present and not args.rebuild:
            print(f"make-sets: {name}: {len(present)} files there, left alone (--rebuild to redo)")
            continue
        for p in present:
            p.unlink()
        print(f"make-sets: {name} ...", flush=True)
        fn = SETS[name]
        first, second, note = fn(d, args.jobs) if name in ("many-10k", "public-riffle") else fn(d)
        write_set_toml(d, name, first, second, note)
        check_next(d, name, first, second)
        n = sum(1 for _ in d.iterdir())
        mb = sum(p.stat().st_size for p in d.iterdir()) / 1e6
        print(f"make-sets: {name}: {n} files, {mb:.0f} MB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
