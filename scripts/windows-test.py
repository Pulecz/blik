#!/usr/bin/env python
"""blik on Windows, tested from here in one command (T-547, T-616): the zip of `just windows-zip`, unpacked, goes to the fleet's
Windows PC and is used there with keys and the mouse, part by part (PARTS): files moved, deleted and brought back; the views;
menus; compare; the collage; crop, export, rename, the clipboard, other programs; the filter; the slideshow; names with a
blank and other letters; the icon; the commands without a window; a link in a web page, clicked in Edge; clips, tiles, every format; DirectX 12, OpenGL and the
processor; and blik without its lib folder. What is checked is on the PC's disk, on its screen, in the window's title and in
blik's own --verbose lines. The PC is booked for the run and released after it; blik's folder there goes away again.

  python -I scripts/windows-test.py [--folder DIR] [--part A,B] [--shots DIR] [--break A,B] [--cut A]      (or: just windows-test)

--folder tests a folder as it is, target/windows/blik of `just windows-build` for one, instead of the zip.
--break puts one step of each of these parts wrong (BREAKS) and runs them alone: each must then FAIL (the test of this test).
--cut breaks the run off in the middle of a part (CUTS), after it changed the account: all must be as it was before.
Every run compares what the parts change in the account before and after it.
Exit 0: all passed. 1: a check failed. 2: the PC could not be used.
"""
import argparse
import base64
import gzip
import os
import re
import secrets
import shutil
import struct
import subprocess
import sys
import time
import tomllib
import urllib.parse
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT, EXARCH = ROOT.parent / "bench_kit", ROOT.parent / "exarch"
HOST, NAME = "winpc", "blik-windows-test"
# a name of its own: in the folder blik-windows-test an Edge that a run of 2026-12-29 left behind keeps its files
THERE = r"C:\exarch\work\blik-test"
# the same folder as another computer would have it
SHARE = THERE.replace("C:", r"\\localhost\C$")
FOLDER = ROOT / "target/windows/blik"
# who may do what in the folder that the files are sent to: administrators and the system all, the others read, and whoever owns a
# file there gets no more by that (exarch D-273)
CLOSED = "D:PAI(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)(A;OICI;RC;;;OW)"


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

# one start of blik a paragraph; pics holds p1 to p4; a folder opened again opens at the file shown last. Every part begins with
# all pictures as they were made and without settings (`session` puts `fresh NAME` before it), so each runs alone too (--part).
PARTS = {}
PARTS["files"] = rf"""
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
key shift+1
file {THERE}\kept\p3.png
key u
nofile {THERE}\kept\p3.png
title p3.png (2/3)
key shift+1
file {THERE}\kept\p3.png
sneak {THERE}\kept\p3.png
key u
then p3.png changed since the copy - kept
file {THERE}\kept\p3.png
quit
file {THERE}\local\blik\state\events.log
"""
PARTS["many"] = rf"""
many 1000 {THERE}\pics\p1.png {THERE}\heap
start -v --config {THERE}\plain.toml {THERE}\heap
title 0001.png (1/1000)
said watch ready
key ctrl+shift+m
bin count
key delete
said blik: cull trashing 1000
nofile {THERE}\heap\0001.png
nofile {THERE}\heap\1000.png
key u
said blik: cull undoing 1000
title 0001.png (1/1000)
file {THERE}\heap\1000.png
bin same
quit
"""
# a file larger than the bin and a bin that is switched off: Windows deletes for good there, the second time without a word (T-630).
# The other three are too large for one call of the shell
PARTS["bin"] = rf"""
small 60
pad {THERE}\pics\p2.png 70
pad {THERE}\pics\p3.png 25
pad {THERE}\pics\p4.png 25
start -v --config {THERE}\plain.toml {THERE}\pics\p1.png
title p1.png (1/4)
said watch ready
key ctrl+shift+m
bin count
key delete
said blik: cull trashing 4
said p2.png: larger than the Recycle Bin of C:\, 60 MB
title p2.png (1/1)
nofile {THERE}\pics\p1.png
nofile {THERE}\pics\p3.png
nofile {THERE}\pics\p4.png
key u
said blik: cull undoing 3
title p1.png (1/4)
file {THERE}\pics\p4.png
bin same
small none
key delete
said p2.png: the Recycle Bin of C:\ is switched off
file {THERE}\pics\p2.png
title p1.png (1/4)
quit

start -v --config {THERE}\plain.toml {SHARE}\pics\p1.png
title p1.png (1/4)
said watch ready
key delete
said p1.png: \\localhost\C$\ has no Recycle Bin
file {THERE}\pics\p1.png
key alt+c
then crop line
mouse drag 0.35 0.35 0.65 0.65
then crop frame
key enter
then file kept as is (no trash here
size {THERE}\pics\p1.png 640x400
quit
"""
PARTS["mouse"] = rf"""
start -v --config {THERE}\plain.toml {THERE}\pics\p1.png
title p1.png (1/4)
screen 0.5 0.5 aa2828
mouse left 0.5 0.5
title p2.png (2/4)
screen 0.5 0.5 288c50
mouse right 0.5 0.5
title p1.png (1/4)
mouse wheel 0.5 0.5
then picture drawn
mouse ctrlright 0.5 0.5
pick menu|Show info
then menu picked toggle_info
quit
"""
PARTS["views"] = rf"""
start -v --config {THERE}\tool.toml {THERE}\mix\a1.png
title a1.png (1/4)
click toolbar view_details
then details from 0: a1.png
pick details headings|Size
then details headings
then toolbar views at
click toolbar filter_videos
then details from 0: v1.mp4
click toolbar filter_any_kind
then details from 0:
click toolbar views
pick menu views|Rows
then chrome picked view_rows
then toolbar views at
click toolbar views
pick menu views|Grid
then chrome picked view_grid
then toolbar grid_names at
click toolbar grid_names
then grid names from 0:
click toolbar views
pick menu views|Details
then chrome picked view_details
quit
start -v --config {THERE}\tool.toml {THERE}\pics
title p1.png (1/4)
key enter
then details from 0: p1.png
quit
"""
PARTS["menus"] = rf"""
start -v --config {THERE}\menus.toml {THERE}\pics\p1.png
title p1.png (1/4)
click menu titles|View
pick menu View|Grid
then chrome picked view_grid
click menu titles|View
pick menu View|Picture
then chrome picked view_picture
click menu titles|Tools
over menu Tools|Compare
pick menu Tools|Compare
then compare on
key d
then compare off
key :
then palette opens
type view_details
key enter
then palette runs view_details
then details from 0: p1.png
quit
"""
PARTS["compare"] = rf"""
start -v --config {THERE}\tool.toml {THERE}\pics\p1.png
title p1.png (1/4)
click toolbar compare
then compare on
screen 0.25 0.5 288c50
screen 0.75 0.5 aa2828
click toolbar compare_swap
screen 0.25 0.5 aa2828
screen 0.75 0.5 288c50
hold toolbar compare_blink
then compare: the other one held
letgo
then compare: the other one let go
click toolbar compare_flip
screen 0.5 0.3 aa2828
screen 0.5 0.75 288c50
click toolbar compare
then compare off
screen 0.5 0.5 aa2828
quit
"""
PARTS["collage"] = rf"""
start -v --config {THERE}\tool.toml {THERE}\pics\p1.png
title p1.png (1/4)
key w
then collage on
screen 0.25 0.3 aa2828
click toolbar collage_layout_masonry
then collage layout masonry
click toolbar collage_fewer
then chrome picked collage_fewer
key w
then collage off
quit
"""
PARTS["edit"] = rf"""
start -v --config {THERE}\edit.toml {THERE}\edit\c1.jpg
title c1.jpg (1/2)
size {THERE}\edit\c1.jpg 640x400
key ctrl+c
then copied c1.jpg
clip picture 640x400
key ctrl+shift+c
then copied the path
clip text {THERE}\edit\c1.jpg
key alt+s
then export done shrink
file {THERE}\edit\export\c1.jpg
key alt+x
pick list|WebP
then export done
file {THERE}\edit\export\c1.webp
key alt+c
then crop line
mouse drag 0.35 0.35 0.65 0.65
then crop frame
key enter
then edit crop: written
notsize {THERE}\edit\c1.jpg 640x400
key u
then undo edit: 1/1 back
size {THERE}\edit\c1.jpg 640x400
key f2
then rename plan 1 images
key enter
then rename applied
nofile {THERE}\edit\c1.jpg
file {THERE}\edit\20261007_143205_c1.jpg
key u
then rename undone
file {THERE}\edit\c1.jpg
key e
file {THERE}\kept\handed.jpg
key o
pick list Open with|default app
then opened c1.jpg
came Photos
key ctrl+o
then dialog
key esc
then dialog cancelled
quit
"""
PARTS["filter"] = rf"""
start -v --config {THERE}\tool.toml {THERE}\mix\a1.png
title a1.png (1/4)
click toolbar view_grid
then grid shape
key ctrl+f
then filter bar at
type a2
then filter: a2, 1 of 4
key enter
said grid line: 1 of 1 | a2.png
quit
"""
PARTS["slideshow"] = rf"""
start -v --config {THERE}\plain.toml --image-display-duration=1 {THERE}\pics\p1.png
said shown index=1 kind=picture
said shown index=2 kind=picture
title p4.png (4/4)
quit
"""
PARTS["words"] = rf"""
start -v --config {THERE}\edit.toml "{THERE}\@SUMMER@\@CAT@ 1.png"
title @CAT@ 1.png (1/2)
key c
key 1
file {THERE}\kept\@CAT@ 1.png
nofile {THERE}\@SUMMER@\@CAT@ 1.png
key u
file {THERE}\@SUMMER@\@CAT@ 1.png
key ctrl+shift+c
clip text {THERE}\@SUMMER@\@CAT@ 1.png
key o
pick list Open with|another app, Windows asks
then opened @CAT@ 1.png
came OpenWith
quit
start -v --config {THERE}\plain.toml {THERE}\kept\kind.svgz
title kind.svgz (1/1)
key o
pick list Open with|default app
then opened kind.svgz
came OpenWith
quit
"""
PARTS["icon"] = rf"""
start -v {THERE}\pics
said first-run: icon blik-one-eye at
icon note
click first-run: icon blik-one-eye
then first-run: showing icon blik-one-eye
key 3
key enter
then first-run: chrome toolbar written
file {THERE}\local\blik\state\icon
icon other
quit
start -v {THERE}\pics
title p1.png (1/4)
said chrome toolbar
icon other
quit
"""
# it saves: in a file of its own, for the parts behind it read the plain one
PARTS["settings"] = rf"""
copy {THERE}\plain.toml {THERE}\saved.toml
start -v --config {THERE}\saved.toml {THERE}\pics\p1.png
title p1.png (1/4)
key ctrl+,
then settings open on look
click settings places|page:pictures
then settings page=pictures
click settings places|control:view.sort_reverse
then at=view.sort_reverse is="on" marks=", changed, not the default" unsaved=1
key ctrl+s
then settings saved 1
holds {THERE}\saved.toml sort_reverse = true
holds {THERE}\saved.toml chrome = "minimal"
title p1.png (4/4)
key ctrl+,
type keyboard shortcuts
key down
then at=keys is="Default"
key enter
then page=keys at=place
click settings places|file
then settings editor [keys]
came OpenWith
key esc
then at=keys is="Default"
key esc
then settings closed, 0 discarded
quit
"""
PARTS["commands"] = rf"""
run 0 --version
ran blik
run 0 --help
ran --help all
run 2 --nope
ran unknown flag
run 0 init
file {THERE}\roaming\blik\config.toml
run 0 theme grey
ran background
run 0 shrink -o {THERE}\out\shrink {THERE}\cli\c1.jpg
file {THERE}\out\shrink\c1.jpg
run 0 convert -o {THERE}\out\convert --to webp {THERE}\cli\c1.jpg
file {THERE}\out\convert\c1.webp
run 0 convert -o {THERE}\out\convert --to avif {THERE}\cli\c1.jpg
file {THERE}\out\convert\c1.avif
run 0 optimize -o {THERE}\out\optimize {THERE}\pics
file {THERE}\out\optimize\p1.png
run 0 strip -o {THERE}\out\strip {THERE}\cli\c1.jpg
file {THERE}\out\strip\c1.jpg
run 0 orient -o {THERE}\out\orient {THERE}\cli\turned.jpg
size {THERE}\out\orient\turned.jpg 400x640
run 0 rename --apply {THERE}\cli\c1.jpg
file {THERE}\cli\20261007_143205_c1.jpg
nofile {THERE}\cli\c1.jpg
run 0 undo
file {THERE}\cli\c1.jpg
run 0 datefolders --apply {THERE}\cli\c1.jpg
file {THERE}\cli\2026\2026-10-07\c1.jpg
run 0 undo
file {THERE}\cli\c1.jpg
run 0 fixext --apply {THERE}\cli\wrong.png
file {THERE}\cli\wrong.jpg
run 0 rawsplit --apply {THERE}\cli
file {THERE}\cli\RAW\pair.dng
run 0 check {THERE}\pics
run 1 check {THERE}\cli\cut.jpg
run 0 stats {THERE}\cli
ran 2026
run 0 dupes {THERE}\cli
ran c1.jpg
run 0 pack --cbz -o {THERE}\out\pack {THERE}\pics
file {THERE}\out\pack\pics.cbz
run 0 pack --pdf -o {THERE}\out\pack {THERE}\pics
file {THERE}\out\pack\pics.pdf
run 0 sheet -o {THERE}\out\sheet {THERE}\pics
file {THERE}\out\sheet\pics-sheet.jpg
run 0 sheet -o {THERE}\out\sheet {THERE}\clips\h264.mp4
file {THERE}\out\sheet\h264-sheet.jpg
run 1 recompress -o {THERE}\out\jxl {THERE}\cli\c1.jpg
ran 'cjxl' not found - install
"""
PARTS["links"] = rf"""
run 0 init
append {THERE}\roaming\blik\config.toml [links]
append {THERE}\roaming\blik\config.toml folders = ['{THERE}\linked']
run 0 link off
ran nothing answers
run 0 link on
ran answers blik:// links now
run 2 link blik://open?path=C:/windows
browse {THERE}\links.html
visit 0.3
marked {THERE}\linked\@CAT@, 1 & 2.png
visit 0.8
told outside the folders
leave
run 0 link off
ran no blik:// links any more
"""
PARTS["clips"] = rf"""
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
"""
PARTS["tiles"] = rf"""
start -v --config {THERE}\plain.toml --tiles {THERE}\clips\h264.mp4 {THERE}\clips\hevc.mkv
said tiles open 2 for 2 files
quit
"""
PARTS["formats"] = rf"""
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
then : written
changed {THERE}\more\d.jpg
key u
then undo edit: 1/1 back
same {THERE}\more\d.jpg
key right
title e.cbz
said shown index=4
quit
"""
PARTS["draw"] = rf"""
start -v --config {THERE}\dx.toml {THERE}\pics
title p1.png (1/4)
said Dx12)
said shown index=0
quit

start -v --config {THERE}\dx.toml {THERE}\clips\h264.mp4
title h264.mp4
said videos play on the OpenGL renderer
quit

watched -v --no-gpu {THERE}\pics
title p1.png (1/4)
said (Cpu, Dx12)
said shown index=0
quit
"""
PARTS["nolib"] = rf"""
rename {THERE}\blik\lib {THERE}\blik\away
start -v --config {THERE}\plain.toml {THERE}\pics
title p1.png (1/4)
said shown index=0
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
rename {THERE}\blik\away {THERE}\blik\lib
"""
# what --break PART puts wrong, so that the part must FAIL: (the step, what stands there instead)
BREAKS = {
    "files": ("1 = \"@SLOT@\"", "1 = \"@ELSEWHERE@\""),
    "many": ("key delete", "key right"),
    "bin": ("small 60", "small 80"),
    "mouse": ("mouse left 0.5 0.5", "mouse none 0.5 0.5"),
    "views": ("click toolbar filter_videos", "click toolbar filter_pictures"),
    "menus": ("pick menu Tools|Compare", "over menu Tools|Compare"),
    "compare": ("click toolbar compare_swap", "over toolbar compare_swap"),
    "collage": ("click toolbar collage_layout_masonry", "over toolbar collage_layout_masonry"),
    "edit": ("key ctrl+c", "key ctrl+shift+c"),
    "filter": ("type a2", "type b1"),
    "slideshow": ("--image-display-duration=1", "--image-display-duration=inf"),
    "words": ("key 1", "key 2"),
    "icon": ("click first-run: icon blik-one-eye", "over first-run: icon blik-one-eye"),
    "settings": ("click settings places|control:view.sort_reverse", "over settings places|control:view.sort_reverse"),
    "commands": ("run 0 undo", "run 0 --version"),
    "links": ("folders = ['{THERE}\\linked']", "folders = ['{THERE}\\pics']"),
    "clips": ("frames 175", "frames 17500"),
    "tiles": ("said tiles open 2 for 2 files", "said tiles open 3 for 3 files"),
    "formats": ("key alt+r", "key shift+m"),
    "draw": ("said Dx12)", "said Dx11)"),
    "nolib": ("rename {THERE}\\blik\\lib {THERE}\\blik\\away", "copy {THERE}\\pics\\p1.png {THERE}\\blik\\away"),
}

# what --cut PART does after which step: the driver stands still and is ended from here, or it fails outside of a step
CUTS = {"bin": ("small 60", "stall"), "links": ("run 0 link on", "throw")}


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
    """The program in `folder` goes over with what `fill(dir)` makes, does `steps` there (a text, or parts by name, of which each
    runs whatever became of the one before), and its files go away again. Returns the log's lines; the pictures of the `shot`
    steps and of the screen where a part failed are written into `shots`."""
    if not isinstance(steps, str):
        steps = "\n".join(f"fresh {name}\n{part.strip()}" for name, part in steps.items())
    busy = fleet("busy", HOST)
    if busy.returncode:
        refuse(f"{HOST} is taken: {(busy.stdout + busy.stderr).strip()}")
    send = ROOT / "bench/scratch/windows-test"
    if send.exists():
        shutil.rmtree(send)
    send.mkdir(parents=True)
    fill(send)
    # what the parts change waits here: `fresh` copies it anew for each
    (send / "made").mkdir()
    for d in [d for d in send.iterdir() if d.is_dir() and d.name not in ("made", "clips", "more")]:
        d.rename(send / "made" / d.name)
    shutil.copytree(folder, send / "blik")
    shutil.copyfile(ROOT / "scripts/windows-drive.ps1", send / "windows-drive.ps1")
    (send / "steps.txt").write_text("\n".join(ln for ln in steps.splitlines() if ln) + "\n", encoding="utf-8")

    until = time.strftime("%H:%M", time.localtime(time.time() + 600))
    held = fleet("hold", HOST, NAME, "--until", until, "--by", "blik")
    if held.returncode:
        refuse(f"{HOST} cannot be booked: {held.stderr.strip()}")
    env = {**os.environ, "EXARCH_CONFIG": str(Path.home() / "exarch-fleet/exarch-config"),
           "EXARCH_BUSY_ALLOW": f"bench-kit-hold-{NAME}"}

    def there(command):
        return call(["bin/exarch", "run", HOST, "--", command], EXARCH, env, 300)

    def account():
        """What the parts change in the account, as one text to compare: how large the bin is and whether it is on, and who
        answers blik:// links. None when the PC does not say."""
        got = there("$id = (Get-Volume -DriveLetter C).UniqueId -replace '^.*(\\{.*\\}).*$', '$1'; "
                    "foreach ($p in @(('Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\' + $id), 'MaxCapacity', 'NukeOnDelete'), "
                    "@('Software\\Classes\\blik', '', 'URL Protocol'), @('Software\\Classes\\blik\\shell\\open\\command', '')) { "
                    "$k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($p[0]); "
                    "if ($k) { foreach ($n in $p[1..9]) { '[' + $k.GetValue($n) + ']' } } else { 'no key' } }")
        return got.stdout.split() if got.returncode == 0 and got.stdout.strip() else None

    # only administrators write in this folder, and the shell here, which has all their rights, writes and deletes nowhere else:
    # in blik-test a program without them could put a link in the place of a folder (auditer, 2027-01-01). Nobody can guess its name
    # and make it first, and its list is there from its first moment
    closed = rf"C:\exarch\work\blik-sent-{secrets.token_hex(6)}"
    close = (rf"$list = New-Object Security.AccessControl.DirectorySecurity; $list.SetSecurityDescriptorSddlForm('{CLOSED}', 'Access'); "
             rf"[IO.Directory]::CreateDirectory('{closed}', $list) | Out-Null; exit [int](-not (Get-Acl {closed}).AreAccessRulesProtected)")
    # this one and what an earlier run left: a folder that belongs to the administrators is no work of anybody else
    sent_away = (r"foreach ($d in Get-ChildItem -Directory -Force C:\exarch\work -Filter 'blik-sent-*') { "
                 r"if (-not ($d.Attributes -band [IO.FileAttributes]::ReparsePoint) -and "
                 r"(Get-Acl -LiteralPath $d.FullName).GetOwner([Security.Principal.SecurityIdentifier]).Value -eq 'S-1-5-32-544') "
                 r"{ cmd.exe /d /c rd /s /q $d.FullName; if (Test-Path -LiteralPath $d.FullName) { exit 1 } } }")
    script = f"-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File {closed}\\windows-drive.ps1 {THERE}"
    said, before = [], None

    def away():
        """What a run left there, this one or an earlier one that was ended from outside: its programs end, what it changed is put
        back, and its folder goes. A program without rights does all that. A folder that the driver did not make is left alone.
        Returns why not, or nothing."""
        answer = f"back-{secrets.token_hex(6)}.txt"
        got = there(rf'if (Test-Path {THERE}) {{ if (((Get-Item -Force {THERE}).Attributes -band [IO.FileAttributes]::ReparsePoint) -or -not (Get-Acl {THERE}).AreAccessRulesProtected) '
                    rf'{{ "not a folder of this test: left alone"; exit 1 }}; C:\exarch\bin\open.ps1 powershell.exe "{script} -Back {answer}" C:\exarch\work; '
                    rf'$end = (Get-Date).AddSeconds(60); while ((Test-Path {THERE}) -and -not (Test-Path {THERE}\{answer}) -and (Get-Date) -lt $end) {{ Start-Sleep -Milliseconds 100 }}; '
                    rf'if (Test-Path {THERE}\{answer}) {{ Get-Content {THERE}\{answer}; exit 1 }}; if (Test-Path {THERE}) {{ "not put back: no answer, or not a folder of this test"; exit 1 }} }}')
        return f"FAIL {(got.stdout + got.stderr).strip()}" if got.returncode else ""

    try:
        if there(sent_away).returncode or there(close).returncode:
            refuse(f"{closed} cannot be made, or an older one does not go away")
        pushed = call(["bin/exarch", "push", HOST, str(send), closed], EXARCH, env)
        if pushed.returncode:
            refuse(f"the files did not go over: {(pushed.stdout + pushed.stderr).strip()}")
        wrong = away()
        if wrong:
            refuse(f"{THERE} is still there: {wrong}")
        before = account()
        if before is None:
            refuse(f"{HOST} does not say how its account is")
        run = there(f"$wrong = $null; [Management.Automation.Language.Parser]::ParseFile('{closed}\\windows-drive.ps1', [ref]$null, [ref]$wrong) | Out-Null; "
                    f"if ($wrong) {{ $wrong | ForEach-Object {{ \"FAIL the driver, line $($_.Extent.StartLineNumber): $($_.Message)\" }}; exit 1 }}; "
                    f"C:\\exarch\\bin\\open.ps1 powershell.exe \"{script} -From {closed}\" C:\\exarch\\work; $end = (Get-Date).AddSeconds(240); "
                    f"while (-not (Test-Path {THERE}\\log.txt, {THERE}\\stalled).Contains($true) -and (Get-Date) -lt $end) {{ Start-Sleep -Milliseconds 100 }}; "
                    f"[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Content -Encoding UTF8 {THERE}\\log.txt; if (Select-String -Quiet FAIL {THERE}\\log.txt) "
                    f"{{ \"blik said:\"; Get-Content {THERE}\\out.txt, {THERE}\\err.txt | Select-Object -Last 15 }}")
        pictures_of = re.findall(r"^shot (\S+)$", steps, re.M) + (["asks", "marked"] if "\nvisit " in steps else []) + [n for n in re.findall(r"^part (\S+) .*FAIL", run.stdout, re.M) if n in PARTS]
        for name in [*(f"{n}.jpg" for n in pictures_of), *(f"fail-{n}.{end}" for n in pictures_of for end in ("jpg", "txt")), "out.txt", "mpv.log"] if shots else ():
            got = there(f"[Convert]::ToBase64String([IO.File]::ReadAllBytes('{THERE}\\{name}'))")
            if got.returncode == 0:
                (shots / name).write_bytes(base64.b64decode(got.stdout))
        changed = "\nstall" in steps and account() != before
        said += [ln.strip() for ln in run.stdout.splitlines()] or [run.stderr.strip()]
        said += ["stalled in the middle"] if changed else []
    finally:
        wrong = [away()]
        if before is not None and account() != before:
            wrong.append("FAIL the account is not as it was: the bin or who answers blik:// links")
        if there(sent_away).returncode:
            wrong.append(f"FAIL {closed} does not go away")
        for line in filter(None, wrong):
            said.append(line)
            print(line, file=sys.stderr)
        fleet("release", HOST, NAME)
    return said


def dated(jpeg, turn=1):
    """The JPEG `jpeg` with a camera's date in it, 2026-10-07 14:32:05, and its orientation `turn`."""
    exif = b"II*\0" + struct.pack("<I", 8)
    exif += struct.pack("<H", 2) + struct.pack("<HHIHH", 0x112, 3, 1, turn, 0) + struct.pack("<HHII", 0x8769, 4, 1, 38) + bytes(4)
    exif += struct.pack("<H", 1) + struct.pack("<HHII", 0x9003, 2, 20, 56) + bytes(4) + b"2026:10:07 14:32:05\0"
    body = b"Exif\0\0" + exif
    return jpeg[:2] + b"\xff\xe1" + struct.pack(">H", len(body) + 2) + body + jpeg[2:]


# a folder and a file as people here name them; the repo itself holds ASCII only
SUMMER, CAT = "L\u00e9to 2026", "ko\u010dka"


def pictures(d):
    (d / "pics").mkdir()
    for i, rgb in enumerate([(170, 40, 40), (40, 140, 80), (60, 90, 200), (220, 140, 20)], 1):
        png(d / f"pics/p{i}.png", rgb)
    (d / "plain.toml").write_text('[ui]\nchrome = "minimal"\n[video]\nat_end = "stay"\n')
    (d / "dx.toml").write_text('[ui]\nchrome = "minimal"\n[perf]\nrenderer = "dx12"\n')
    (d / "tool.toml").write_text('[ui]\nchrome = "toolbar"\n')
    (d / "menus.toml").write_text('[ui]\nchrome = "menus"\n')
    there = THERE.replace("\\", "/")
    (d / "edit.toml").write_text(f'[ui]\nchrome = "minimal"\n[targets]\n1 = "{there}/kept"\n[open_with]\n'
                                 f'copy = ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "{there}/kept/hand.ps1", "{{path}}"]\n')
    media(d)
    for name in ("mix", "edit", "cli", SUMMER, "kept"):
        (d / name).mkdir()
    png(d / "mix/a1.png", (170, 40, 40))
    png(d / "mix/a2.png", (40, 140, 80), 400, 640)
    png(d / "mix/b1.png", (60, 90, 200), 900, 300)
    call(["ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=2", "-pix_fmt", "yuv420p", "mix/v1.mp4"], d)
    plain = (d / "more/d.jpg").read_bytes()
    for name, turn in (("edit/c1.jpg", 1), ("edit/c2.jpg", 1), ("cli/c1.jpg", 1), ("cli/turned.jpg", 6)):
        (d / name).write_bytes(dated(plain, turn))
    # a program for "open with"
    (d / "kept/hand.ps1").write_text(f"Copy-Item -LiteralPath $args[0] {THERE}\\kept\\handed.jpg\n")
    # a kind of picture that no program of Windows takes
    (d / "kept/kind.svgz").write_bytes(gzip.compress(b'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="40"><path fill="#a02828" d="M0 0h64v40H0z"/></svg>'))
    (d / "cli/wrong.png").write_bytes(plain)
    (d / "cli/cut.jpg").write_bytes(plain[:len(plain) // 2])
    for n in ("jpg", "dng"):
        (d / f"cli/pair.{n}").write_bytes(plain)
    # the upper half of the page leads to a file in the folder that is named, the lower one out of it
    (d / "linked").mkdir()
    (d / f"linked/{CAT}, 1 & 2.png").write_bytes((d / "pics/p1.png").read_bytes())
    ends = [urllib.parse.quote(f"{THERE}\\{f}", safe="/-._~") for f in (f"linked\\{CAT}, 1 & 2.png", "pics\\p1.png")]
    (d / "links.html").write_text("<!doctype html><title>links</title><style>*{margin:0}a{display:block;height:50vh;background:#246}a+a{background:#642}"
                                  "</style>" + "".join(f'<a href="blik://show?path={e}">.</a>' for e in ends))
    for n in (1, 2):
        (d / SUMMER / f"{CAT} {n}.png").write_bytes((d / f"pics/p{n}.png").read_bytes())


def parts_of(names, broken=False, cut=False):
    """The steps of the parts `names`, in PARTS' order; `broken`: one step of each put wrong; `cut`: the run breaks off there."""
    out = {}
    for name in (n for n in PARTS if n in names):
        text = PARTS[name]
        if broken:
            old, new = (x.replace("{THERE}", THERE) for x in BREAKS[name])
            assert old in text, f"BREAKS[{name}]: no such step"
            text = text.replace(old, new, 1)
        if cut:
            step, how = CUTS[name]
            assert f"\n{step}\n" in text, f"CUTS[{name}]: no such step"
            text = text.replace(f"\n{step}\n", f"\n{step}\n{how}\n", 1)
        slots = {"@SLOT@": f"{THERE}/kept", "@ELSEWHERE@": f"{THERE}/elsewhere"}
        for k, v in {**{k: v.replace("\\", "/") for k, v in slots.items()}, "@SUMMER@": SUMMER, "@CAT@": CAT}.items():
            text = text.replace(k, v)
        out[name] = text
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--folder", type=Path)
    ap.add_argument("--part", default="", help=f"these alone, by commas: {', '.join(PARTS)}")
    ap.add_argument("--break", dest="broken", default="", help="these alone, one step of each put wrong; each must FAIL")
    ap.add_argument("--cut", choices=CUTS, help="this part alone, broken off in the middle; the account must be as before")
    ap.add_argument("--shots", type=Path, help="write the pictures of the `shot` steps and what blik said last into this folder")
    a = ap.parse_args()
    folder = a.folder or unpacked()
    if not (folder / "blik.exe").is_file():
        refuse(f"no blik.exe in {folder}")
    began = time.monotonic()
    names = [n for n in (a.cut or a.broken or a.part).split(",") if n] or list(PARTS)
    if unknown := [n for n in names if n not in PARTS]:
        refuse(f"no part {', '.join(unknown)}; the parts: {', '.join(PARTS)}")
    lines = session(folder, parts_of(names, bool(a.broken), bool(a.cut)), pictures, a.shots)
    good = [ln for ln in lines if ln.startswith("ok ")]
    print("\n".join(ln for ln in lines if ln.startswith(("part ", "looked"))))
    if a.cut:
        off = "stalled in the middle" if CUTS[a.cut][1] == "stall" else "on purpose"
        good = any(off in ln for ln in lines) and not any("not put back" in ln or "the account is" in ln for ln in lines)
        print("\n".join(ln for ln in lines if not ln.startswith("ok ")))
        print(f"{'PASS' if good else 'FAIL'} windows-test: broken off in {a.cut}, and the account is as it was")
        return 0 if good else 1
    if a.broken:
        print("\n".join(ln for ln in lines if ln.startswith("FAIL")))
        blind = [n for n in names if not any(re.match(rf"part {n} .*FAIL$", ln) for ln in lines)]
        print(f"FAIL windows-test: a wrong step goes unseen in {', '.join(blind)}" if blind else
              f"PASS windows-test: {len(names)} parts, each fails with a step put wrong")
        return 1 if blind else 0
    if "DONE 0" in lines and not any(ln.startswith("FAIL") for ln in lines):
        print(f"PASS windows-test: {len(good)} steps, {len(names)} parts, in {time.monotonic() - began:.0f} s")
        return 0
    print("\n".join(ln for ln in lines if ln not in good and not ln.startswith(("part ", "looked"))))
    print(f"FAIL windows-test: {len(good)} steps passed")
    return 1


if __name__ == "__main__":
    sys.exit(main())
