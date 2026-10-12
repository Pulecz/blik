#!/usr/bin/env python
"""T-062 acceptance test: chrome modes, the menu bar, the toolbar and the first-run question
(D-124, D-125, D-126, D-144).

Runs blik (target/release/blik) in bench_kit's private headless sway - never the owner's screen -
with keys from the kit's virtual keyboard and clicks from wlrctl's virtual pointer:

  python -I scripts/chrome-test.py            (or: just chrome-test)

Checks (T-062's done-when, H-58): each of the four `[ui] chrome` modes shows its bars (menus / full:
the five menus, toolbar / full: 17 buttons, minimal: neither); an unknown mode warns and runs minimal;
in `toolbar` F10 shows the menu bar and F10 and Esc hide it (Esc does not quit); a click on the
toolbar's Next runs the same command as the key; View > Chrome's command switches for the session;
the first interactive start with no config asks, 1-4 picks, writes the config once (create_new) and
the next start does not ask; Esc answers minimal; a config that cannot be written leaves a status line
and the question comes back; a controller-driven start (`--input-ipc-server`) never asks; 10 headless
minimal starts are no slower than the installed blik's (BLIK_OLD, default /usr/bin/blik;
`none` skips it). Prints PASS
/ FAIL per check and exits non-zero on any FAIL.

Every blik is started here and stopped by its recorded pid; the rig stops what it started.
"""
import importlib.util
import json
import os
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True  # importing compare-test's helpers leaves no __pycache__ in scripts/
_spec = importlib.util.spec_from_file_location("compare_test", Path(__file__).with_name("compare-test.py"))
ct = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ct)
check, wait_for, Blik, Ipc, Screen = ct.check, ct.wait_for, ct.Blik, ct.Ipc, ct.Screen

ROOT, KIT, BLIK = ct.ROOT, ct.KIT, ct.BLIK
BLIK_OLD = Path(os.environ.get("BLIK_OLD", "/usr/bin/blik"))
SCRATCH = ROOT / "bench" / "scratch" / "chrome"
ct.SCRATCH = SCRATCH
CHROME = re.compile(r"blik: chrome (\w+): menu bar (.+); toolbar (\w+)$")
BUTTON = re.compile(r"blik: toolbar (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$")
MENUS = "File Edit View Go Help"


def make_pictures(d):
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    d.mkdir(parents=True, exist_ok=True)
    for i, rgb in enumerate(((200, 40, 40), (40, 200, 40), (40, 40, 200), (200, 200, 40))):
        Image.new("RGB", (600, 400), rgb).save(d / f"{i + 1}.png")


def chrome_line(b, since=0):
    for line in reversed(b.out[since:]):
        m = CHROME.match(line)
        if m:
            return m.group(1), m.group(2), m.group(3)
    return None


def buttons(b):
    out = {}
    for line in b.out:
        m = BUTTON.match(line)
        if m:
            out[m.group(1)] = tuple(int(v) for v in m.groups()[1:])
    return out


def ipc_cmd(ipc, *args):
    ipc.rid += 1
    ipc.s.sendall(json.dumps({"command": list(args), "request_id": ipc.rid}).encode() + b"\n")


def blik_focused(drv):
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True).stdout)
    found = []

    def walk(n):
        if n.get("app_id") == "blik" and n.get("focused"):
            found.append(n)
        for c in n.get("nodes", []) + n.get("floating_nodes", []):
            walk(c)
    walk(tree)
    return bool(found)


def virtual_pointer(drv):
    """A pointer that lives for the whole test (zwlr_virtual_pointer_v1), on the wire code of the kit's
    virtual keyboard. `wlrctl pointer` makes a new device per call and drops it on exit, so the client
    binds the pointer after the click is gone (seat0 showed no device): every click was lost."""
    from bench_kit import vkbd  # noqa: PLC0415

    class VirtualPointer(vkbd.VirtualKeyboard):
        def __init__(self, env, width, height):  # noqa: PLW0231 - its own setup, the wire methods reused
            path = os.path.join(env["XDG_RUNTIME_DIR"], env["WAYLAND_DISPLAY"])
            self.sock = vkbd.socket.socket(vkbd.socket.AF_UNIX, vkbd.socket.SOCK_STREAM)
            self.sock.connect(path)
            self.sock.settimeout(5)
            self.next_id, self.rbuf, self.globals = 2, b"", {}
            self.size = (width, height)
            registry = self._new()
            self._send(1, 1, vkbd._u32(registry))
            self.roundtrip(registry=registry)

            def bind(iface, version):
                name = next((n for n, (i, _) in self.globals.items() if i == iface), None)
                if name is None:
                    raise vkbd.WaylandError(f"the compositor offers no {iface}")
                oid = self._new()
                self._send(registry, 0, vkbd._u32(name) + vkbd._str(iface) + vkbd._u32(version, oid))
                return oid
            seat = bind("wl_seat", 1)
            manager = bind("zwlr_virtual_pointer_manager_v1", 1)
            self.ptr = self._new()
            self._send(manager, 0, vkbd._u32(seat, self.ptr))  # create_virtual_pointer(seat, id)
            self.roundtrip()
            time.sleep(0.3)  # the client binds the new pointer

        def _now(self):
            return int(time.monotonic() * 1000) & 0xFFFFFFFF

        def move_to(self, x, y):
            w, h = self.size
            self._send(self.ptr, 1, vkbd._u32(self._now(), int(x), int(y), w, h))  # motion_absolute
            self._send(self.ptr, 4)  # frame
            self.roundtrip()

        def click(self, button=0x110):  # BTN_LEFT
            for state in (1, 0):
                self._send(self.ptr, 2, vkbd._u32(self._now(), button, state))  # button
                self._send(self.ptr, 4)
                self.roundtrip()
                time.sleep(0.05)

        def close(self):
            self._send(self.ptr, 8)  # destroy
            self.sock.close()

    out = json.loads(subprocess.run(["swaymsg", "-t", "get_outputs"], env=drv, capture_output=True,
                                    text=True).stdout)[0]["rect"]
    return VirtualPointer(drv, out["width"], out["height"])


def click(pointer, x, y):
    pointer.move_to(x, y)
    time.sleep(0.15)
    pointer.click()


def stop(b, started):
    b.stop()
    if b in started:
        started.remove(b)


def run(rig, kb):
    drv = rig.driver_env()
    pics = SCRATCH / "rig" / "pics"
    if pics.exists():
        rig.scratch_rmtree(pics)
    make_pictures(pics)
    started = []

    def config(name, text):
        f = SCRATCH / f"{name}.toml"
        f.write_text(text)
        return str(f)

    def start(env, *args):
        b = Blik(env, *args)
        started.append(b)
        return b

    def key(k, guard):
        if not guard():
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)

    try:
        # ---- the four modes and an unknown one, each from its own config, driven over the socket ----
        env = rig.env_for("blik-chrome", fresh=True)
        rt = Path(env["XDG_RUNTIME_DIR"])
        want = {"minimal": ("hidden", "hidden"), "menus": (MENUS, "hidden"),
                "toolbar": ("hidden", "17"), "full": (MENUS, "17")}
        for mode, (menu, tool) in want.items():
            sock = rt / f"chrome-{mode}.sock"
            b = start(env, f"--input-ipc-server={sock}", "--config",
                      config(mode, f'[ui]\nchrome = "{mode}"\n'), str(pics))
            got = wait_for(lambda: chrome_line(b))
            check(f"{mode}: menu bar {menu}, toolbar {tool}", got == (mode, menu, tool),
                  f"{got} exit {b.proc.poll()} {b.err[-4:]}")
            stop(b, started)
        sock = rt / "chrome-bad.sock"
        b = start(env, f"--input-ipc-server={sock}", "--config", config("bad", '[ui]\nchrome = "bars"\n'), str(pics))
        got = wait_for(lambda: chrome_line(b))
        check("an unknown mode warns and runs minimal",
              got == ("minimal", "hidden", "hidden") and any("[ui] chrome" in e for e in b.err),
              f"{got} {b.err[-3:]}")
        stop(b, started)

        # ---- toolbar: F10, Esc, a click on Next, the session switch ----
        sock = rt / "chrome-toolbar.sock"
        b = start(env, f"--input-ipc-server={sock}", "--config", config("toolbar", '[ui]\nchrome = "toolbar"\n'),
                  str(pics))
        ipc = Ipc(sock)
        guard = lambda: ipc.get("focused") is True  # noqa: E731
        check("toolbar: blik opens at picture 1, focused",
              wait_for(lambda: ipc.get("playlist-pos") == 0) and wait_for(guard))
        wait_for(lambda: chrome_line(b))
        key("F10", guard)
        check("F10 shows the menu bar over the picture",
              wait_for(lambda: "blik: menu bar shown" in b.out and (chrome_line(b) or ("",))[1] == MENUS))
        floats = wait_for(lambda: next((int(float(l.split("=")[1])) for l in reversed(b.out)
                                        if l.startswith("blik: menu bar floats at y=")), None))
        check("in toolbar mode it floats below the toolbar, not over it (H-59)", floats and floats >= 20, str(floats))
        key("Escape", guard)
        check("Esc hides it again, and blik keeps running",
              wait_for(lambda: "blik: menu bar hidden" in b.out) and b.proc.poll() is None)
        key("F10", guard)
        key("F10", guard)
        check("F10 twice: shown, then hidden", wait_for(lambda: b.out.count("blik: menu bar hidden") == 2))
        rects = wait_for(lambda: (lambda r: r if "next" in r else None)(buttons(b)))
        if check("the toolbar logs its 17 buttons", rects and len(rects) == 17, str(rects)):
            screen = Screen(drv)
            x, y, w, h = rects["next"]
            pointer = virtual_pointer(drv)
            try:
                click(pointer, screen.x + x + w // 2, screen.y + y + h // 2)
            finally:
                pointer.close()
            check("a click on the toolbar's Next shows picture 2 (as the Right key does)",
                  wait_for(lambda: ipc.get("playlist-pos") == 1) and "blik: chrome picked next" in b.out,
                  str(ipc.get("playlist-pos")))
            key("Right", guard)
            check("the Right key then shows picture 3", wait_for(lambda: ipc.get("playlist-pos") == 2))
        since = len(b.out)
        ipc_cmd(ipc, "blik", "chrome_full")
        check("chrome_full switches for the session: both bars",
              wait_for(lambda: chrome_line(b, since) == ("full", MENUS, "17")), str(chrome_line(b, since)))
        ipc_cmd(ipc, "blik", "chrome_minimal")
        check("chrome_minimal: no bars", wait_for(lambda: chrome_line(b, since) == ("minimal", "hidden", "hidden")))
        faded = len(b.out)
        check("its information line fades after 5 s (H-59)",
              wait_for(lambda: "blik: status faded" in b.out[faded:], 8.0))
        held = len(b.out)
        ipc_cmd(ipc, "blik", "undo")
        time.sleep(6.5)
        check("an alert ('nothing to undo') does not fade", "blik: status faded" not in b.out[held:])
        check("the session switch wrote no config", not any((Path(env["XDG_CONFIG_HOME"]) / "blik").glob("config.toml")))
        stop(b, started)

        # ---- the first-run question ----
        fresh = rig.env_for("blik-first-run", fresh=True)
        cfg_file = Path(fresh["XDG_CONFIG_HOME"]) / "blik" / "config.toml"
        sock = Path(fresh["XDG_RUNTIME_DIR"]) / "chrome-ipc-fresh.sock"
        b = start(fresh, f"--input-ipc-server={sock}", str(pics))
        wait_for(lambda: chrome_line(b))
        time.sleep(0.5)
        check("a controller-driven start with no config never asks",
              "blik: first-run: asking the chrome mode" not in b.out and not cfg_file.exists())
        stop(b, started)
        b = start(fresh, str(pics))
        check("the first interactive start with no config asks",
              wait_for(lambda: "blik: first-run: asking the chrome mode" in b.out))
        focus = lambda: blik_focused(drv)  # noqa: E731
        wait_for(focus)
        key("3", focus)
        check("3 shows toolbar behind the question and writes nothing yet (H-59)",
              wait_for(lambda: "blik: first-run: showing toolbar" in b.out
                       and (chrome_line(b) or ("",))[0] == "toolbar") and not cfg_file.exists())
        key("Return", focus)
        check("Enter writes the shown choice",
              wait_for(lambda: "blik: first-run: chrome toolbar written" in b.out) and cfg_file.exists())
        text = cfg_file.read_text() if cfg_file.exists() else ""
        check("the written config is the full template with [ui] chrome = \"toolbar\"",
              '[ui]\nchrome = "toolbar"\n' in text and "[keys.viewer]" in text)
        check("toolbar shows at once", wait_for(lambda: chrome_line(b) == ("toolbar", "hidden", "17")),
              str(chrome_line(b)))
        stop(b, started)
        mtime = cfg_file.stat().st_mtime_ns
        b = start(fresh, str(pics))
        check("the next start does not ask and keeps toolbar",
              wait_for(lambda: chrome_line(b) == ("toolbar", "hidden", "17"))
              and "blik: first-run: asking the chrome mode" not in b.out)
        check("and leaves the config untouched", cfg_file.stat().st_mtime_ns == mtime)
        stop(b, started)

        esc_env = rig.env_for("blik-first-run-esc", fresh=True)
        esc_file = Path(esc_env["XDG_CONFIG_HOME"]) / "blik" / "config.toml"
        b = start(esc_env, str(pics))
        wait_for(lambda: "blik: first-run: asking the chrome mode" in b.out)
        wait_for(focus)
        key("Escape", focus)
        check("Esc answers minimal, writes it and does not quit",
              wait_for(lambda: "blik: first-run: chrome minimal written" in b.out) and b.proc.poll() is None
              and '[ui]\nchrome = "minimal"\n' in (esc_file.read_text() if esc_file.exists() else ""))
        stop(b, started)

        # A config folder that cannot exist (under a file): the answer holds, a status line says so.
        bad_env = rig.env_for("blik-first-run-bad", fresh=True)
        blocker = Path(bad_env["HOME"]) / "not-a-folder"
        blocker.write_text("x")
        bad_env["XDG_CONFIG_HOME"] = str(blocker / "config")
        for attempt in (1, 2):
            b = start(bad_env, str(pics))
            check(f"unwritable config, start {attempt}: asks",
                  wait_for(lambda: "blik: first-run: asking the chrome mode" in b.out))
            if attempt == 1:
                wait_for(focus)
                key("2", focus)
                key("Return", focus)
                check("the answer holds for the session without a file",
                      wait_for(lambda: any(l.startswith("blik: first-run: chrome menus not written:") for l in b.out))
                      and wait_for(lambda: chrome_line(b) == ("menus", MENUS, "hidden")))
            stop(b, started)

        # ---- minimal costs nothing: 10 headless starts against the installed blik ----
        if os.environ.get("BLIK_OLD") == "none":
            print("start check skipped (BLIK_OLD=none: the package test, where the installed blik is the one tested)")
        elif BLIK_OLD.exists():
            empty = config("empty", "# T-062 start check: every default\n")
            times = {"new": [], "old": []}
            for i in range(10):
                for which, binary in (("new", BLIK), ("old", BLIK_OLD)) if i % 2 == 0 else (("old", BLIK_OLD), ("new", BLIK)):
                    ct.BLIK = binary
                    b = start(env, "--config", empty, str(pics))
                    ok = wait_for(lambda: any(l.startswith("blik: showing ") for l in b.out))
                    t = next((int(l.split("=")[1]) for l in b.out if l.startswith("blik: t_first_frame=")), None)
                    if ok and t is not None:
                        times[which].append(t)
                    stop(b, started)
            ct.BLIK = BLIK
            new, old = statistics.median(times["new"] or [0]), statistics.median(times["old"] or [0])
            print(f"start: t_first_frame median new {new} ms, installed {old} ms "
                  f"(n {len(times['new'])} / {len(times['old'])})")
            check("10 minimal starts no slower than the installed blik (median, 5 % + 3 ms slack)",
                  len(times["new"]) == 10 and new <= old * 1.05 + 3, f"{new} vs {old}")
        else:
            check(f"no installed blik at {BLIK_OLD} to compare starts with", False)
    finally:
        for b in started:
            b.stop()


def main():
    if not BLIK.exists():
        print(f"no {BLIK}: run `cargo build --release` first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-chrome", SCRATCH / "rig")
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
    print(f"\n{len(results) - len(failed)}/{len(results)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
