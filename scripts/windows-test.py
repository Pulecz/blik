#!/usr/bin/env python
"""blik on Windows, tested from here in one command (T-547): the program of `just windows-build` goes to the fleet's Windows PC,
opens a folder there, steps, shows the grid, moves a file to a numbered folder, undoes it, deletes, and keeps a setting over a
restart; DirectX 12, OpenGL and the processor each draw once. What is checked is on the PC's disk, in the window's title and
in blik's own --verbose lines. The PC is booked for the run and released after it; blik's folder there goes away again.

  python -I scripts/windows-test.py [--exe PATH] [--break]      (or: just windows-test)

--break points key 1 at another folder than the check looks in: the run must then FAIL (the test of this test).
Exit 0: all passed. 1: a check failed. 2: the PC could not be used.
"""
import argparse
import os
import shutil
import struct
import subprocess
import sys
import time
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT, EXARCH = ROOT.parent / "bench_kit", ROOT.parent / "exarch"
HOST, NAME = "winpc", "blik-windows-test"
THERE = rf"C:\exarch\work\{NAME}"
EXE = ROOT / "target/windows/x86_64-pc-windows-gnu/release/blik.exe"

STEPS = rf"""
start -v {THERE}\pics
title p1.png (1/4)
said Dx12)
said not watched: on Windows
key 4
key enter
file {THERE}\roaming\blik\config.toml
quit
append {THERE}\roaming\blik\config.toml [targets]
append {THERE}\roaming\blik\config.toml 1 = "@SLOT@"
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
key delete
nofile {THERE}\pics\p1.png
title p2.png (1/3)
key u
said restore it from the Recycle Bin
key shift+delete
nofile {THERE}\pics\p2.png
title p3.png (1/2)
quit
start -v --config {THERE}\gl.toml {THERE}\pics
title p3.png
said (glow)
said shown index=0
quit
start -v --no-gpu {THERE}\pics
title p3.png
said (Cpu, Dx12)
said shown index=0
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


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--exe", type=Path, default=EXE)
    ap.add_argument("--break", dest="broken", action="store_true")
    a = ap.parse_args()
    if not a.exe.is_file():
        refuse(f"no {a.exe}: run `just windows-build` first")
    busy = fleet("busy", HOST)
    if busy.returncode:
        refuse(f"{HOST} is taken: {(busy.stdout + busy.stderr).strip()}")
    began = time.monotonic()
    send = ROOT / "bench/scratch/windows-test"
    if send.exists():
        shutil.rmtree(send)
    (send / "pics").mkdir(parents=True)
    for i, rgb in enumerate([(170, 40, 40), (40, 140, 80), (60, 90, 200), (220, 140, 20)], 1):
        png(send / f"pics/p{i}.png", rgb)
    shutil.copyfile(a.exe, send / "blik.exe")
    shutil.copyfile(ROOT / "scripts/windows-drive.ps1", send / "windows-drive.ps1")
    (send / "gl.toml").write_text('[perf]\nrenderer = "glow"\n')
    slot = f"{THERE}/{'elsewhere' if a.broken else 'kept'}".replace("\\", "/")
    (send / "steps.txt").write_text(STEPS.strip().replace("@SLOT@", slot) + "\n")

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
        run = there(f"C:\\exarch\\bin\\open.ps1 powershell.exe \"{drive}\" {THERE}; $end = (Get-Date).AddSeconds(100); "
                    f"while (-not (Test-Path {THERE}\\log.txt) -and (Get-Date) -lt $end) {{ Start-Sleep -Milliseconds 100 }}; "
                    f"Get-Content {THERE}\\log.txt; if (Select-String -Quiet FAIL {THERE}\\log.txt) "
                    f"{{ \"blik said:\"; Get-Content {THERE}\\out.txt, {THERE}\\err.txt | Select-Object -Last 15 }}")
    finally:
        there(clean)
        fleet("release", HOST, NAME)
    lines = [ln.strip() for ln in run.stdout.splitlines()]
    good = [ln for ln in lines if ln.startswith("ok ")]
    if "DONE 0" in lines:
        print(f"PASS windows-test: {len(good)} steps in {time.monotonic() - began:.0f} s")
        return 0
    print("\n".join(lines[len(good):]) or run.stderr.strip())
    print(f"FAIL windows-test: {len(good)} steps passed before it")
    return 1


if __name__ == "__main__":
    sys.exit(main())

