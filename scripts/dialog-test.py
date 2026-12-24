#!/usr/bin/env python
"""T-079 acceptance test: File > Open..., Open folder... and Save a copy as... (D-145, DESIGN 18).

Runs blik (target/release/blik) in bench_kit's private headless sway - never the owner's screen -
with keys from the kit's virtual keyboard:

  python -I scripts/dialog-test.py            (or: just dialog-test)

Checks (T-079's done-when): ctrl+o opens the picker with its path line ready (D-149; a picture's
full path typed there opens it, `[ui] picker_path_line = false` waits for `/`); a typed folder and the
arrows pick a picture,
which opens within its folder at that picture; Esc cancels and changes nothing; ctrl+shift+o opens a
folder as the list, with its subfolders by default and only the folder with `[view]
open_folder_recursive = false` (D-146), and a folder over `[advanced] open_folder_limit` refused with
the list kept (D-148); ctrl+s saves the shown picture's bytes unchanged under its own name into a typed
folder, the list and the shown picture unchanged; the same name again is refused by the picker (it
comes back) and nothing is overwritten; `u` sends the copy to the trash and `U` brings it back; a
URL picture behind a login header (a controller-like `/blob/<hash>`, no extension) saves its bytes as
`<hash>.png` into Pictures; blik's keys do nothing while the picker is up; a comic book's path opens
the book and alt+Up then loads its folder at it (T-182, D-237). Prints PASS / FAIL per
check and exits non-zero on any FAIL.

Every blik is started here and stopped by its recorded pid; the rig stops what it started.
"""
import hashlib
import http.server
import importlib.util
import json
import os
import re
import shutil
import sys
import threading
import zipfile
from pathlib import Path

sys.dont_write_bytecode = True  # importing compare-test's helpers leaves no __pycache__ in scripts/
_spec = importlib.util.spec_from_file_location("compare_test", Path(__file__).with_name("compare-test.py"))
ct = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ct)
check, wait_for, Blik, Ipc, Screen = ct.check, ct.wait_for, ct.Blik, ct.Ipc, ct.Screen
suite_waits = ct.suite_waits
from suite_waits import drawing_stopped, frames_after, key_done  # noqa: E402 (compare-test put scripts/ on the path)


def line_at(b, pred, n0):
    """The index in b.out (from `n0`) of the first line `pred` takes, else the end."""
    return next((i for i in range(n0, len(b.out)) if pred(b.out[i])), len(b.out))

ROOT, KIT, BLIK = ct.ROOT, ct.KIT, ct.BLIK
SCRATCH = ROOT / "bench" / "scratch" / "dialog"
ct.SCRATCH = SCRATCH
TOKEN = "Bearer t0k-dialog-test"
KEYS = {"/": "slash", ".": "period", "-": "minus", "_": "shift+minus", " ": "space", "~": "shift+grave"}


def make_pictures(d, colours):
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    d.mkdir(parents=True, exist_ok=True)
    for i, rgb in enumerate(colours, 1):
        Image.new("RGB", (600, 400), rgb).save(d / f"{i}.png")


PREVIEW = re.compile(r"blik: dialog preview (.+): picture at (-?\d+),(-?\d+),(\d+),(\d+); (\d+ x \d+), [\d.]+ \w+; (.+)$")


def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()


class Blob(http.server.BaseHTTPRequestHandler):
    body = b""

    def do_GET(self):
        ok = self.headers.get("Authorization") == TOKEN and self.path == "/blob/abc123"
        code, body = (200, Blob.body) if ok else (401, b"")
        self.send_response(code)
        self.send_header("Content-Type", "image/png" if ok else "text/plain")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


def ipc_cmd(ipc, *args):
    ipc.rid += 1
    ipc.s.sendall(json.dumps({"command": list(args), "request_id": ipc.rid}).encode() + b"\n")


def run(rig, kb):
    env = rig.env_for("blik-dialog", fresh=True)
    rt = Path(env["XDG_RUNTIME_DIR"])
    home = Path(env["HOME"])
    base = SCRATCH / "rig"
    a, other, out, nest = base / "a", base / "other", base / "out", base / "nest"
    books = base / "books"
    for d in (a, other, out, nest, books):
        if d.exists():
            rig.scratch_rmtree(d)
    make_pictures(a, [(200, 40, 40), (40, 200, 40), (40, 40, 200)])
    make_pictures(other, [(200, 200, 40), (40, 200, 200), (200, 40, 200)])
    from PIL import Image  # noqa: PLC0415
    noise = Image.effect_noise((8000, 5000), 50).convert("RGB")
    noise.save(other / "z.png", compress_level=1)
    make_pictures(nest, [(90, 90, 90)])
    make_pictures(nest / "sub", [(160, 160, 160)])
    out.mkdir(parents=True)
    books.mkdir(parents=True)
    book = books / "b.cbz"
    with zipfile.ZipFile(book, "w") as z:  # T-182: a comic book of other's 2.png and 1.png, stored out of order
        for name in ("2.png", "1.png"):
            z.write(other / name, name)
    cfg = SCRATCH / "dialog.toml"
    cfg.write_text("# T-079 test: every default\n")
    sock = rt / "dialog.sock"
    b = Blik(env, f"--input-ipc-server={sock}", "--config", str(cfg), str(a))
    started = [b]
    try:
        ipc = Ipc(sock)
        path = lambda: ipc.get("path") or ""  # noqa: E731
        check("blik opens folder a at 1.png", wait_for(lambda: path().endswith("/a/1.png")))
        if not check("focus guard before keys", wait_for(lambda: ipc.get("focused") is True)):
            raise RuntimeError("blik is not focused - no key sent")

        def key(k):
            if ipc.get("focused") is not True:
                raise RuntimeError(f"focus lost before {k}")
            kb.tap(k)

        def type_text(text):
            # a capital is shift + its letter: a fleet box's run dir (mktemp, D-294) holds capitals
            for ch in text:
                key(KEYS.get(ch, f"shift+{ch.lower()}" if ch.isupper() else ch))

        def go_to(folder):
            """In the picker: `/` edits the path, the folder typed over it, Enter goes there."""
            n0 = len(b.out)
            key("slash")
            key_done(b, n0, 0.6)  # the path line took the key
            key("ctrl+a")
            type_text(str(folder))
            n0 = len(b.out)
            key("Return")
            key_done(b, n0, 1.2)
            drawing_stopped(b, 0.15, 1.2)  # the folder's listing loaded: the picker stopped drawing

        # ---- Open: a typed folder, the arrows, Enter ----
        n = len(b.out)
        key("ctrl+o")
        check("ctrl+o opens the picker", wait_for(lambda: any(l.startswith("blik: dialog open_file") for l in b.out[n:])))
        check("its path line is ready to type (D-149)", wait_for(lambda: "blik: dialog path line ready" in b.out[n:]))
        sides = [l for l in b.out[n:] if l.startswith("blik: dialog folders: ")]
        check("its side list is blik's Folders: Home first, no device lines (T-312)",
              len(sides) == 1 and sides[0].startswith("blik: dialog folders: Home") and "@" not in sides[0],
              str(sides))
        n0 = len(b.out)
        key("Right")
        key_done(b, n0, 0.9)  # Right's frame ran
        check("blik's keys do nothing while the picker is up (Right did not move)", path().endswith("/a/1.png"), path())
        go_to(other)
        big = other / "z.png"  # some 40 megapixels: it takes a second or more to read
        n0 = len(b.out)
        key("Down")
        key("Down")
        two = wait_for(lambda: next((m for l in b.out[n0:] if (m := PREVIEW.match(l)) and m[1] == "2.png"), None), 5)
        check(f"the highlighted picture stands at the right with its size and date ({two and two[0]})",
              two is not None and two[6] == "600 x 400" and two[7].startswith("file of 20"), str(b.out[n0:][-3:]))
        drawing_stopped(b, 0.15, 1.2)
        s = Screen(rig.driver_env())
        s.grab()
        x, y, w, h = (int(two[i]) for i in (2, 3, 4, 5)) if two else (0, 0, 1, 1)
        got = s.img.getpixel((s.x + x + w // 2, s.y + y + h // 2))
        check(f"its colour is the picture's ({got})", all(abs(p - q) <= 6 for p, q in zip(got, (40, 200, 200))) and w > 200)
        for _ in range(2):  # 3.png, then the big one
            key("Down")
        waits = wait_for(lambda: any(l.startswith(f"blik: dialog preview {big.name}: waits") for l in b.out[n0:]), 3)
        n1 = len(b.out)
        key("Up")
        three = wait_for(lambda: any((m := PREVIEW.match(l)) and m[1] == "3.png" for l in b.out[n1:]), 3)
        check("a picture still being read holds neither the list nor the next picture's preview",
              waits and three and not any((m := PREVIEW.match(l)) and m[1] == big.name for l in b.out[n0:]), str(b.out[n1:][-3:]))
        key("Up")
        key("Return")
        check("the picked picture opens within its folder at it (other/2.png)",
              wait_for(lambda: path().endswith("/other/2.png")) and ipc.get("playlist-count") == 4, path())

        # ---- Esc cancels ----
        n = len(b.out)
        key("ctrl+o")
        wait_for(lambda: any(l.startswith("blik: dialog open_file") for l in b.out[n:]))
        check("the folder before this one is under Recent at the side",
              wait_for(lambda: "blik: dialog recent: a" in b.out[n:], 1), str([l for l in b.out[n:] if "dialog" in l]))
        key("Escape")
        check("Esc cancels and changes nothing",
              wait_for(lambda: "blik: dialog cancelled" in b.out[n:]) and path().endswith("/other/2.png")
              and b.proc.poll() is None)

        # ---- Open: a picture's full path typed into the ready path line (D-149) ----
        n = len(b.out)
        key("ctrl+o")
        wait_for(lambda: "blik: dialog path line ready" in b.out[n:])
        frames_after(b, line_at(b, lambda x: x == "blik: dialog path line ready", n), 2, 1.2)  # its first frame drawn
        key("ctrl+a")
        # other/, not a/: blik reopens a folder at the last picture seen there (resume), and the save
        # checks below start from a/1.png
        type_text(str(other / "3.png"))
        key("Return")
        check("a picture's path typed into the path line opens it within its folder (other/3.png)",
              wait_for(lambda: path().endswith("/other/3.png")) and ipc.get("playlist-count") == 4, path())

        # ---- Open: a comic book's path opens the book, as Enter on it does (T-182, D-237) ----
        n = len(b.out)
        key("ctrl+o")
        wait_for(lambda: "blik: dialog path line ready" in b.out[n:])
        frames_after(b, line_at(b, lambda x: x == "blik: dialog path line ready", n), 2, 1.2)  # its first frame drawn
        key("ctrl+a")
        type_text(str(book))
        key("Return")
        check("a comic book's path opens the book (2 pages, page 1.png first)",
              wait_for(lambda: path() == f"{book}:1.png" and ipc.get("playlist-count") == 2), path())
        key("alt+Up")
        check("alt+Up from it loads the book's folder, the cursor on the book",
              wait_for(lambda: path() == str(book) and ipc.get("playlist-count") == 1), path())

        # ---- Open folder: with its subfolders by default (D-146) ----
        n = len(b.out)
        key("ctrl+shift+o")
        wait_for(lambda: any(l.startswith("blik: dialog open_folder") for l in b.out[n:]))
        go_to(nest)
        key("Return")
        check("ctrl+shift+o loads the folder with its subfolders by default (nest: 2 pictures)",
              wait_for(lambda: path().endswith("/nest/1.png") and ipc.get("playlist-count") == 2),
              f"{path()} {ipc.get('playlist-count')}")

        n = len(b.out)
        key("ctrl+shift+o")
        wait_for(lambda: any(l.startswith("blik: dialog open_folder") for l in b.out[n:]))
        go_to(a)
        key("Return")
        check("ctrl+shift+o: the picked folder becomes the list (a/1.png)",
              wait_for(lambda: path().endswith("/a/1.png")), path())

        # ---- Save a copy as: `~/...` typed before the name, then a full path ----
        key("Right")
        wait_for(lambda: path().endswith("/a/2.png"))
        home_out = home / "out-home"
        home_out.mkdir(parents=True, exist_ok=True)
        n = len(b.out)
        key("ctrl+s")
        check("ctrl+s opens the picker to save", wait_for(lambda: any(l.startswith("blik: dialog save_copy") for l in b.out[n:])))
        key("Home")
        type_text("~/out-home/")
        key("Return")
        first = home_out / "2.png"
        check("Home + ~/out-home/ + Enter saves the picture's own name there (~ is home)",
              wait_for(lambda: f"blik: saved {first}" in b.out[n:]) and first.exists(),
              str([l for l in b.out[n:] if "dialog" in l or "save" in l]))
        check("the copy is the picture's bytes, unchanged", first.exists() and sha(first) == sha(a / "2.png"))
        check("the list and the shown picture do not change",
              path().endswith("/a/2.png") and ipc.get("playlist-count") == 3)
        mtime = first.stat().st_mtime_ns if first.exists() else 0
        n = len(b.out)
        key("ctrl+s")
        wait_for(lambda: any(l.startswith("blik: dialog save_copy") for l in b.out[n:]))
        key("Home")
        type_text("~/out-home/")
        key("Return")
        check("the same name again is refused and the picker comes back in that folder",
              wait_for(lambda: any(l == f"blik: dialog save_copy in {home_out}" for l in b.out[n:]))
              and not any(l.startswith("blik: saved") for l in b.out[n:]))
        # the picker draws its first frame before it takes keys
        frames_after(b, line_at(b, lambda x: x == f"blik: dialog save_copy in {home_out}", n), 2, 1.5)
        key("Escape")
        wait_for(lambda: "blik: dialog cancelled" in b.out[n:])
        check("nothing was overwritten", first.exists() and first.stat().st_mtime_ns == mtime)
        key("u")
        check("u sends the copy to the trash", wait_for(lambda: not first.exists()),
              str([l for l in b.out[-6:]]))
        trashed = list((Path(env["XDG_DATA_HOME"]) / "Trash" / "files").glob("2*.png"))
        check("it is in the trash", len(trashed) == 1, str(trashed))
        key("shift+u")
        check("U brings it back", wait_for(lambda: first.exists()) and first.exists() and sha(first) == sha(a / "2.png"))

        # ---- `[view] open_folder_recursive = false`: only the folder ----
        b.stop()
        started.remove(b)
        flat = SCRATCH / "dialog-flat.toml"
        flat.write_text("[view]\nopen_folder_recursive = false\n\n[ui]\npicker_path_line = false\n")
        sock_flat = rt / "dialog-flat.sock"
        b = Blik(env, f"--input-ipc-server={sock_flat}", "--config", str(flat), str(a))
        started.append(b)
        ipc = Ipc(sock_flat)
        wait_for(lambda: "/a/" in (path() or ""))  # the folder opens where it was left, not on 1.png
        wait_for(lambda: ipc.get("focused") is True)
        n = len(b.out)
        key("ctrl+shift+o")
        wait_for(lambda: any(l.startswith("blik: dialog open_folder") for l in b.out[n:]))
        go_to(nest)
        key("Return")
        check("with open_folder_recursive = false it loads only that folder (nest: 1 picture)",
              wait_for(lambda: path().endswith("/nest/1.png")) and wait_for(lambda: ipc.get("playlist-count") == 1),
              f"{path()} {ipc.get('playlist-count')}")
        check("no config warning for the key", not any("open_folder_recursive" in l for l in b.out + b.err),
              str([l for l in b.err if "config" in l]))
        check("with picker_path_line = false the line waits for `/` (the picker's own look)",
              not any(l == "blik: dialog path line ready" for l in b.out)
              and not any("picker_path_line" in l for l in b.err))

        # ---- `[advanced] open_folder_limit`: a folder over it is refused, the list stays (D-148) ----
        b.stop()
        started.remove(b)
        capped = SCRATCH / "dialog-limit.toml"
        capped.write_text("[advanced]\nopen_folder_limit = 2\n")
        sock_cap = rt / "dialog-limit.sock"
        b = Blik(env, f"--input-ipc-server={sock_cap}", "--config", str(capped), str(nest))
        started.append(b)
        ipc = Ipc(sock_cap)
        wait_for(lambda: path().endswith("/nest/1.png"))
        wait_for(lambda: ipc.get("focused") is True)
        before = (path(), ipc.get("playlist-count"))
        n = len(b.out)
        key("ctrl+shift+o")
        wait_for(lambda: any(l.startswith("blik: dialog open_folder") for l in b.out[n:]))
        go_to(a)
        key("Return")
        check("a folder over [advanced] open_folder_limit (a: 3 > 2) is refused with a line",
              wait_for(lambda: any(l.startswith("blik: open_folder refused:") and "over 2 images" in l
                                   for l in b.out[n:])), str(b.out[n:][-4:]))
        check("the refused pick leaves the list as it was", (path(), ipc.get("playlist-count")) == before,
              f"{before} -> {(path(), ipc.get('playlist-count'))}")
        # D-150: the refusal is amber on a dark plate (the owner, H-64: "not in white letters. Not enough
        # contrast"). The status line sits at the window's bottom-left, over nest/1.png's grey (90, 90, 90).
        scr = ct.Screen(rig.driver_env())

        def plate_px():
            scr.grab()
            amber = plate = 0
            for px in range(scr.x, scr.x + 900, 2):
                for py in range(scr.y + scr.h - 40, scr.y + scr.h, 2):
                    r, g, b_ = scr.img.getpixel((px, py))
                    amber += r > 200 and 120 < g < 200 and b_ < 90
                    plate += r < 50 and g < 50 and b_ < 55
            return amber, plate

        # the grabs until the plate is drawn (the old fixed 0.4 s x 3 the timeout)
        amber, plate = suite_waits.grab_until(plate_px, lambda g: g[0] > 20 and g[1] > 200, 1.2)
        check("the refusal is amber text on a dark plate (D-150)", amber > 20 and plate > 200,
              f"amber px {amber}, plate px {plate}")
        n = len(b.out)
        key("ctrl+shift+o")
        wait_for(lambda: any(l.startswith("blik: dialog open_folder") for l in b.out[n:]))
        go_to(nest)
        key("Return")
        check("a folder at the limit opens (nest with its subfolder: 2)",
              wait_for(lambda: ipc.get("playlist-count") == 2)
              and not any(l.startswith("blik: open_folder refused") for l in b.out[n:]),
              f"{path()} {ipc.get('playlist-count')}")

        # ---- a URL picture behind a login header, no extension ----
        Blob.body = (other / "3.png").read_bytes()
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Blob)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            url = f"http://127.0.0.1:{server.server_address[1]}/blob/abc123"
            b.stop()
            started.remove(b)
            sock2 = rt / "dialog-url.sock"
            b = Blik(env, f"--input-ipc-server={sock2}", "--config", str(cfg),
                     f"--http-header-fields=Authorization: {TOKEN}", url)
            started.append(b)
            ipc = Ipc(sock2)
            check("the URL picture shows", wait_for(lambda: any(l.startswith(f"blik: showing {url}") for l in b.out)))
            wait_for(lambda: ipc.get("focused") is True)
            pictures = home / "Pictures"
            pictures.mkdir(parents=True, exist_ok=True)
            n = len(b.out)
            key("ctrl+s")
            check("Save a copy as starts in Pictures for a URL picture",
                  wait_for(lambda: any(l == f"blik: dialog save_copy in {pictures}" for l in b.out[n:])),
                  str([l for l in b.out[n:] if "dialog" in l]))
            key("Return")
            got = pictures / "abc123.png"
            check("the URL's bytes are saved, with the extension the bytes say (abc123.png)",
                  wait_for(lambda: got.exists()) and sha(got) == hashlib.sha256(Blob.body).hexdigest())
        finally:
            server.shutdown()

        # ---- T-575: q while the marked pictures are being turned waits for the last of them ----
        bulk = base / "bulk"
        if bulk.exists():
            rig.scratch_rmtree(bulk)
        bulk.mkdir(parents=True)
        Image.effect_noise((6400, 4800), 60).convert("RGB").save(bulk / "0.jpg", quality=92, subsampling=0)
        for i in range(1, 8):
            shutil.copyfile(bulk / "0.jpg", bulk / f"{i}.jpg")
        b.stop()
        started.remove(b)
        sock3 = rt / "dialog-bulk.sock"
        b = Blik(env, f"--input-ipc-server={sock3}", "--config", str(cfg), str(bulk))
        started.append(b)
        ipc = Ipc(sock3)
        check("blik opens the folder of eight photos", wait_for(lambda: ipc.get("playlist-count") == 8))
        wait_for(lambda: ipc.get("focused") is True)
        key("m")
        key("shift+g")
        check("the last photo is shown", wait_for(lambda: path().endswith("/7.jpg")))
        key("alt+shift+m")
        n = len(b.out)
        key("alt+r")
        key("q")
        waits = "blik: alert blik closes when the running file operation ends"
        check("q during a bulk turn says that blik waits", wait_for(lambda: waits in b.out[n:]), str(b.out[n:][-4:]))
        ended = wait_for(lambda: b.proc.poll() is not None, 60)

        def turned(p):  # its new size, and its last two bytes: decoding eight of these takes seconds
            with Image.open(p) as im:
                return im.size == (4800, 6400) and p.read_bytes()[-2:] == b"\xff\xd9"

        whole = [turned(p) for p in sorted(bulk.glob("*.jpg"))]
        check("then it ends by itself with every photo turned and whole, nothing beside them",
              ended and b.proc.returncode == 0 and whole == [True] * 8 and len(list(bulk.iterdir())) == 8,
              f"exit {b.proc.poll()}, turned {whole}, {sorted(p.name for p in bulk.iterdir())[:12]}")
    finally:
        for p in started:
            p.stop()


def main():
    ct.launch_ledger.part("dialog")
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: run `cargo build --release` first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-dialog", SCRATCH / "rig")
    rig.up(gui=True)
    kb = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        run(rig, kb)
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, the rig still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        rig.down(quiet=True)
    results = ct.RESULTS
    failed = [n for n, ok in results if not ok]
    ct.launch_ledger.report("dialog")
    print(f"\n{len(results) - len(failed)}/{len(results)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
