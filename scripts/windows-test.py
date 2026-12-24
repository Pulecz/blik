#!/usr/bin/env python
"""blik on Windows, tested from here in one command (T-547): the zip of `just windows-zip`, unpacked, goes to the fleet's Windows
PC, opens a folder there, steps, shows the grid, moves a file to a numbered folder, undoes it, deletes, undoes that, follows its
folder and keeps a setting over a restart; two clips play to their end, every format of the lib folder opens, and all but it
without that folder; DirectX 12, OpenGL and the processor each draw once. What is checked is on the PC's disk, in the window's title and
in blik's own --verbose lines. The PC is booked for the run and released after it; blik's folder there goes away again.

  python -I scripts/windows-test.py [--folder DIR] [--shots DIR] [--break]      (or: just windows-test)

--folder tests a folder as it is, target/windows/blik of `just windows-build` for one, instead of the zip.

--break points key 1 at another folder than the check looks in: the run must then FAIL (the test of this test).
Exit 0: all passed. 1: a check failed. 2: the PC could not be used.
"""
import argparse
import base64
import os
import re
import shutil
import struct
import subprocess
import sys
import time
import tomllib
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT, EXARCH = ROOT.parent / "bench_kit", ROOT.parent / "exarch"
HOST, NAME = "winpc", "blik-windows-test"
THERE = rf"C:\exarch\work\{NAME}"
FOLDER = ROOT / "target/windows/blik"


def unpacked():
    """The folder in this version's zip, unpacked anew."""
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    file = ROOT / f"target/windows/blik-{version}-windows-x86_64.zip"
    if not file.is_file():
        refuse(f"no {file.name} in target/windows: run `just windows-zip` first, or name a folder with --folder")
    into = ROOT / "target/windows/unpacked"
    if into.exists():
        shutil.rmtree(into)
    with zipfile.ZipFile(file) as z:
        z.extractall(into)
    return into / file.stem

# one start of blik a paragraph; pics holds p1 to p4; a folder opened again opens at the file shown last
STEPS = rf"""
watched -v {THERE}\pics
title p1.png (1/4)
said (glow)
said watch ready 1 folder
key 4
key enter
file {THERE}\roaming\blik\config.toml
quit

append {THERE}\roaming\blik\config.toml [targets]
append {THERE}\roaming\blik\config.toml 1 = "@SLOT@"
append {THERE}\roaming\blik\config.toml [log]
append {THERE}\roaming\blik\config.toml events = true
start -v {THERE}\pics\p1.png
title p1.png (1/4)
said chrome full: menu bar
key right
title p2.png (2/4)
key left
title p1.png (1/4)
key enter
said grid shape
key enter
key c
key 1
file {THERE}\kept\p1.png
nofile {THERE}\pics\p1.png
title p2.png (1/3)
key u
file {THERE}\pics\p1.png
nofile {THERE}\kept\p1.png
title p1.png (1/4)
bin count
key delete
nofile {THERE}\pics\p1.png
title p2.png (1/3)
bin more
key u
file {THERE}\pics\p1.png
bin same
title p1.png (1/4)
key right
title p2.png (2/4)
key shift+delete
nofile {THERE}\pics\p2.png
title p3.png (2/3)
copy {THERE}\pics\p4.png {THERE}\pics\p0.png
title p3.png (3/4)
rename {THERE}\pics\p0.png {THERE}\pics\p9.png
said renamed 1 held
remove {THERE}\pics\p9.png
title p3.png (2/3)
quit

start -v --config {THERE}\plain.toml {THERE}\clips
title h264.mp4 (1/2)
said video core up
frames 175
key i
said hwdec d3d11va
key >
title hevc.mkv (2/2)
said shown index=1 kind=video
frames 350
key left
frames 480
quit

start -v --config {THERE}\plain.toml {THERE}\more
title a.jxl (1/5)
said shown index=0 kind=picture
key right
title b.heic (2/5)
said shown index=1 kind=picture
key right
title c.avif (3/5)
said shown index=2 kind=picture
key right
title d.jpg (4/5)
said shown index=3 kind=picture
note {THERE}\more\d.jpg
key alt+r
changed {THERE}\more\d.jpg
key u
same {THERE}\more\d.jpg
key right
title e.cbz
said shown index=4
quit

start -v --config {THERE}\plain.toml --tiles {THERE}\clips\h264.mp4 {THERE}\clips\hevc.mkv
said tiles open 2 for 2 files
quit

start -v --config {THERE}\dx.toml {THERE}\pics
title p3.png (2/3)
said Dx12)
said shown index=1
quit

start -v --config {THERE}\dx.toml {THERE}\clips\h264.mp4
title h264.mp4
said videos play on the OpenGL renderer
quit

watched -v --no-gpu {THERE}\pics
title p3.png (2/3)
said (Cpu, Dx12)
said shown index=1
quit

rename {THERE}\blik\lib {THERE}\blik\away
start -v --config {THERE}\plain.toml {THERE}\pics
title p3.png (2/3)
said shown index=1
quit
start -v --config {THERE}\plain.toml {THERE}\more\a.jxl
title a.jxl (1/5)
said JPEG XL needs the lib folder beside blik.exe
quit
start -v --config {THERE}\plain.toml {THERE}\clips\h264.mp4
title h264.mp4
said videos need the lib folder beside blik.exe: libmpv-2.dll is missing
quit
doubleclick {THERE}\more\e.cbz
box comic books need the lib folder beside blik.exe: libarchive-13.dll is missing
quit
doubleclick
title blik
quit
file {THERE}\local\blik\state\events.log
"""


def png(path, rgb, w=640, h=400):
    """A plain picture of one colour, without a library."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = (b"\0" + bytes(rgb) * w) * h
    head = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def call(args, cwd, env=None, secs=120):
    return subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True, stdin=subprocess.DEVNULL, timeout=secs)


def fleet(*args):
    return call([sys.executable, "-I", "tools/fleet.py", *args], KIT)


def refuse(why):
    print(f"windows-test: {why}", file=sys.stderr)
    sys.exit(2)


def media(d):
    """What the later steps open: two clips with sound, and a picture in each format that comes from a library."""
    clips, more = d / "clips", d / "more"
    clips.mkdir()
    more.mkdir()
    made = "testsrc2=s=1920x1080:r=30:d=6"
    for name, codec in (("h264.mp4", ["libx264", "-preset", "fast", "-pix_fmt", "yuv420p", "-c:a", "aac"]),
                        ("hevc.mkv", ["libx265", "-preset", "fast", "-pix_fmt", "yuv420p10le", "-x265-params", "log-level=error", "-c:a", "libopus"])):
        call(["ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", made, "-f", "lavfi", "-i", "sine=440:d=6", "-c:v", *codec, str(clips / name)], d)
    png(d / "one.png", (200, 60, 120))
    for args in (["cjxl", "--quiet", "one.png", "more/a.jxl"], ["heif-enc", "one.png", "-o", "more/b.heic"], ["heif-enc", "-A", "one.png", "-o", "more/c.avif"],
                 ["ffmpeg", "-nostdin", "-v", "error", "-i", "one.png", "more/d.jpg"]):
        call(args, d)
    with zipfile.ZipFile(more / "e.cbz", "w") as z:
        for n in ("1.png", "2.png"):
            z.write(d / "one.png", f"st\u00e1nky/{n}")
    (d / "one.png").unlink()
    missing = [n for n in ("clips/h264.mp4", "clips/hevc.mkv", "more/a.jxl", "more/b.heic", "more/c.avif", "more/d.jpg") if not (d / n).is_file()]
    if missing:
        refuse(f"this PC could not make {', '.join(missing)}")


def session(folder, steps, fill, shots=None):
    """The program in `folder` goes over with what `fill(dir)` makes, does `steps` there, and its files go away again. Returns the
    log's lines; the pictures of the `shot` steps are written into `shots`."""
    busy = fleet("busy", HOST)
    if busy.returncode:
        refuse(f"{HOST} is taken: {(busy.stdout + busy.stderr).strip()}")
    send = ROOT / "bench/scratch/windows-test"
    if send.exists():
        shutil.rmtree(send)
    send.mkdir(parents=True)
    fill(send)
    shutil.copytree(folder, send / "blik")
    shutil.copyfile(ROOT / "scripts/windows-drive.ps1", send / "windows-drive.ps1")
    (send / "steps.txt").write_text("\n".join(ln for ln in steps.splitlines() if ln) + "\n")

    until = time.strftime("%H:%M", time.localtime(time.time() + 600))
    held = fleet("hold", HOST, NAME, "--until", until, "--by", "blik")
    if held.returncode:
        refuse(f"{HOST} cannot be booked: {held.stderr.strip()}")
    env = {**os.environ, "EXARCH_CONFIG": str(Path.home() / "exarch-fleet/exarch-config"),
           "EXARCH_BUSY_ALLOW": f"bench-kit-hold-{NAME}"}

    def there(command):
        return call(["bin/exarch", "run", HOST, "--", command], EXARCH, env)

    clean = f"if (Test-Path {THERE}) {{ Remove-Item -Recurse -Force {THERE} }}"
    try:
        there(clean)
        pushed = call(["bin/exarch", "push", HOST, str(send), THERE], EXARCH, env)
        if pushed.returncode:
            refuse(f"the files did not go over: {(pushed.stdout + pushed.stderr).strip()}")
        drive = f"-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File {THERE}\\windows-drive.ps1 {THERE}"
        run = there(f"C:\\exarch\\bin\\open.ps1 powershell.exe \"{drive}\" {THERE}; $end = (Get-Date).AddSeconds(110); "
                    f"while (-not (Test-Path {THERE}\\log.txt) -and (Get-Date) -lt $end) {{ Start-Sleep -Milliseconds 100 }}; "
                    f"Get-Content {THERE}\\log.txt; if (Select-String -Quiet FAIL {THERE}\\log.txt) "
                    f"{{ \"blik said:\"; Get-Content {THERE}\\out.txt, {THERE}\\err.txt | Select-Object -Last 15 }}")
        for name in [*(f"{n}.jpg" for n in re.findall(r"^shot (\S+)$", steps, re.M)), "out.txt", "mpv.log"] if shots else ():
            got = there(f"[Convert]::ToBase64String([IO.File]::ReadAllBytes('{THERE}\\{name}'))")
            if got.returncode == 0:
                (shots / name).write_bytes(base64.b64decode(got.stdout))
    finally:
        there(clean)
        fleet("release", HOST, NAME)
    return [ln.strip() for ln in run.stdout.splitlines()] or [run.stderr.strip()]


def pictures(d):
    (d / "pics").mkdir()
    for i, rgb in enumerate([(170, 40, 40), (40, 140, 80), (60, 90, 200), (220, 140, 20)], 1):
        png(d / f"pics/p{i}.png", rgb)
    (d / "plain.toml").write_text('[ui]\nchrome = "minimal"\n[video]\nat_end = "stay"\n')
    (d / "dx.toml").write_text('[ui]\nchrome = "minimal"\n[perf]\nrenderer = "dx12"\n')
    media(d)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--folder", type=Path)
    ap.add_argument("--break", dest="broken", action="store_true")
    ap.add_argument("--shots", type=Path, help="write the pictures of the `shot` steps and what blik said last into this folder")
    a = ap.parse_args()
    folder = a.folder or unpacked()
    if not (folder / "blik.exe").is_file():
        refuse(f"no blik.exe in {folder}")
    began = time.monotonic()
    slot = f"{THERE}/{'elsewhere' if a.broken else 'kept'}".replace("\\", "/")
    lines = session(folder, STEPS.replace("@SLOT@", slot), pictures, a.shots)
    good = [ln for ln in lines if ln.startswith("ok ")]
    if "DONE 0" in lines:
        looked = next(ln for ln in lines if ln.startswith("looked")).split(";")[0]
        print(f"PASS windows-test: {len(good)} steps in {time.monotonic() - began:.0f} s; a new window was {looked}")
        return 0
    print("\n".join(ln for ln in lines if ln not in good))
    print(f"FAIL windows-test: {len(good)} steps passed before it")
    return 1


if __name__ == "__main__":
    sys.exit(main())
