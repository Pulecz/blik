#!/usr/bin/env python
"""T-062 acceptance test: chrome modes, the menu bar, the toolbar and the first-run question
(D-124, D-125, D-126, D-144).

Runs blik (target/release/blik) in bench_kit's private headless sway - never the owner's screen -
with keys from the kit's virtual keyboard and clicks from wlrctl's virtual pointer:

  python -I scripts/chrome-test.py            (or: just chrome-test)

Checks (T-062's done-when, H-58): each of the four `[ui] chrome` modes shows its bars (menus / full:
the six menus, toolbar / full: 20 buttons, minimal: neither); an unknown mode warns and runs minimal;
in `toolbar` F10 shows the menu bar on the very top with the toolbar below it (D-147), F10 and Esc
hide it and the toolbar moves back (Esc does not quit); in `minimal` it floats at y=0; a click on the
toolbar's Next runs the same command as the key; View > Bars' command switches for the session;
the first interactive start with no config asks, 1-4 picks, writes the config once (create_new, with
`[perf] decode_max_mb` a quarter of the RAM, T-141) and
the next start does not ask; Esc answers minimal; a config that cannot be written leaves a status line
and the question comes back; a controller-driven start (`--input-ipc-server`) never asks; 10 headless
minimal starts are no slower than the installed blik's (BLIK_OLD, default /usr/bin/blik;
`none` skips it); `?` in one grid (T-305); the grid's cells on 1000 files (T-307): + / = / - and
ctrl+wheel step them, no thumbnail decoded again inside a tier, each step drawn within
STEP_US_BUDGET a picture, the cell under the pointer kept under it; marks (T-329): alt+shift+m a range either
way, ctrl+shift+m inverts, shift+click in the grid, each set moved to a target and read on disk; the
view per picture (T-333): `[view] remember = "session"` draws a zoomed picture at its zoom again after
next and back, off by default, a file rewritten meanwhile fitted; `[open_with]` with `copy = true`
(T-335): e makes `1 (edit).png`, lists it after its original, shows it, and shows a stand-in editor's
save; JPEG XL's module (T-347): blik links no libjxl, a JPEG XL shows through the module, and with
libjxl hidden `--version` says jxl-paused, `recompress` and the viewer name the library; the command
palette (T-332): `:` opens it in the viewer, the grid, compare and the collage, ctrl+p too, typed words
leave their rows, Enter runs one, an empty line shows the last run first, a whole id comes first, Esc
closes without quitting, a blocked row's Enter names its reason, digits go to a picture, the box keeps
its size from its first frame, a theme by name, each typed key's match time printed; file names in the
palette (T-336) on 58 generated names: a name's piece finds it with a name that starts with it first,
any case, Enter goes to it, a command's words still run the command, past 50 rows the rest counted,
the box's size unchanged; `START_BENCH=1` runs only blik's start to its window's map (T-439, START_RUNS
opens, mpv beside it); `PALETTE_BENCH=1` runs only the 100000-name timing (image_viewer_organizator:
B-85), the worker's match and the window thread's longest palette frame; the stats plate (T-339) on
three generated JPEGs with set EXIF and a PNG: `stats report` + Enter shows `blik stats`'s exact lines
for the list, then for two marked, the box the same size from its first frame, Esc closes it; colour
management for the session (T-340): a Display P3 card's colour on screen managed, plain after
`colour management` + Enter, managed again after a second; a config with errors (T-355) stops the
start in a window of its own, stderr naming the file, the line and the key, q exits 2, and the template
with every setting on starts clean; the list follows its folder (T-326): a
picture copied in joins the grid within a second and a deleted one leaves, the shown picture kept,
`[files] watch = false` starts no watch, and a folder on an sshfs mount made here (sshfs -o passive
over a local sftp-server, no network) is named not watched. Prints PASS / FAIL per check and exits
non-zero on any FAIL.

Every blik is started here and stopped by its recorded pid; the rig stops what it started.
"""
import hashlib
import importlib.util
import json
import os
import re
import shutil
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
suite_waits = ct.suite_waits
from suite_waits import frames_after, grid_places, hold  # noqa: E402 (compare-test put scripts/ on the path)

ROOT, KIT, BLIK = ct.ROOT, ct.KIT, ct.BLIK
BLIK_OLD = Path(os.environ.get("BLIK_OLD", "/usr/bin/blik"))
SCRATCH = ROOT / "bench" / "scratch" / "chrome"
ct.SCRATCH = SCRATCH
CHROME = re.compile(r"blik: chrome (\w+): menu bar (.+); toolbar (\w+)$")
BUTTON = re.compile(r"blik: toolbar (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$")
MENUS = "File Edit View Go Tools Help"
# T-307 (D-324): one grid step on 1000 files, the grid's part of its frame, in ms, per box (`uname -n`;
# a box's numbers are its own, as in suite-budgets.txt): its first measurement x 1.5. 2026-11-15: desktop
# 0.3 / 0.1 / 1.7 ms, testpc 0.2 / 0.1 / 3.7 ms; the slow one is the step back to the kept 256 tier,
# which uploads that tier's textures. A box with no row FAILs the check until its first run is recorded.
# 2026-12-22 (T-512): per picture on the screen, since a grid in the folder's shape shows more of them. The
# same budgets over the square cells they were measured with: 78 on desktop, 70 on testpc. Old and new blik in
# turns: 0.067 and 0.068 ms a picture.
STEP_US_BUDGETS = {"desktop": 2600 / 78, "testpc": 5600 / 70}
STEP_US_BUDGET = STEP_US_BUDGETS.get(os.uname().nodename)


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


def buttons(b, since=0):
    out = {}
    for line in b.out[since:]:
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


def click(b, pointer, x, y):
    n0 = len(b.out)
    pointer.move_to(x, y)
    frames_after(b, n0, 2, 0.45)  # the window ran a frame after the motion: the button is hovered
    pointer.click()


def decode_max_for_this_box():
    """T-141's rule, from /proc/meminfo: a quarter of the RAM counted in whole GiB, 256..65536."""
    kb = int(re.search(r"^MemTotal:\s+(\d+) kB$", Path("/proc/meminfo").read_text(), re.M).group(1))
    gib = (kb // 1024 + 1023) // 1024
    return min(max(gib * 256, 256), 65536)


def levels_picture(path):
    """D-318's picture: 256 x 64, every red level along a row, green and blue mixed by row and column."""
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    img = Image.new("RGB", (256, 64))
    img.putdata([(x, (x + 4 * y) % 256, (3 * x + y) % 256) for y in range(64) for x in range(256)])
    img.save(path)
    return img


def find_exact(shot, src):
    """(differing bytes, the largest difference, the picture's top-left on screen) of `src` inside the
    screen grab `shot`, placed where its first row shows byte for byte; None when that row shows nowhere
    (a scaled or a sub-pixel placed picture)."""
    sw, sh = shot.size
    sb, pb = shot.tobytes(), src.tobytes()
    row = len(pb) // src.height
    for y in range(sh - src.height + 1):
        line = sb[y * sw * 3:(y + 1) * sw * 3]
        x = line.find(pb[:row])
        while x >= 0 and x % 3:
            x = line.find(pb[:row], x + 1)
        if x < 0:
            continue
        x //= 3
        n, big = 0, 0
        for k in range(src.height):
            a = sb[((y + k) * sw + x) * 3:((y + k) * sw + x) * 3 + row]
            b = pb[k * row:(k + 1) * row]
            for u, v in zip(a, b):
                n += u != v
                big = max(big, abs(u - v))
        return n, big, (x, y)
    return None


def stop(b, started):
    b.stop()
    if b in started:
        started.remove(b)


FILES_RE = re.compile(r"blik: palette files '(.*)' (\d+) of (\d+) shown of (\d+) names in (\d+) us, first (.+)$")
FRAMES_RE = re.compile(r"blik: palette frames (\d+) longest (\d+) us$")


def name_files(d, names):
    """`names` in `d`, each a hard link to one small PNG (10^5 of them cost one picture's bytes)"""
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    d.mkdir(parents=True)
    seed = d.parent / f"{d.name}-seed.png"
    Image.new("RGB", (64, 48), (90, 120, 150)).save(seed)
    for n in names:
        os.link(seed, d / n)


def palette_files(rig, kb, drv, started, d, queries):
    """T-336: open `d`, type each query (a key a character) and wait for its file line; returns the
    blik, the per-query (query, shown, total, names, us, first) and the box's closing frame line"""
    env = rig.env_for("blik-chrome-files", fresh=True)
    conf = SCRATCH / "files.toml"
    conf.write_text('[ui]\nchrome = "minimal"\n')
    b = Blik(env, "--config", str(conf), str(d))
    started.append(b)
    wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out), 30)
    wait_for(lambda: blik_focused(drv), 5)

    def key(k):
        if not blik_focused(drv):
            raise RuntimeError(f"blik is not focused - {k} not sent")
        kb.tap(k)
    results = []
    for query in queries:
        n0 = len(b.out)
        key("shift+semicolon")
        wait_for(lambda: any(line.startswith("blik: palette opens") for line in b.out[n0:]))
        got = None
        for i, ch in enumerate(query):
            key({" ": "space", "_": "shift+minus", "-": "minus"}.get(ch, ch.lower() if ch.islower() or not ch.isalpha()
                                                                      else f"shift+{ch.lower()}"))
            typed = query[:i + 1]
            got = wait_for(lambda: next((m.groups() for line in b.out[n0:] if (m := FILES_RE.match(line))
                                         and m.group(1) == typed), None), 10)
            if got:
                results.append(got)
        results.append(("final", query, got))
    return b, results


def run(rig, kb):
    drv = rig.driver_env()
    if os.environ.get("PALETTE_BENCH"):
        palette_bench(rig, kb, drv)
        return
    if os.environ.get("START_BENCH"):
        start_bench(rig, drv)
        return
    pics = SCRATCH / "rig" / "pics"
    if pics.exists():
        rig.scratch_rmtree(pics)
    make_pictures(pics)
    started = []

    def config(name, text):
        f = SCRATCH / f"{name}.toml"
        f.write_text(text)
        return str(f)

    def start(env, *args, cwd=None):
        b = Blik(env, *args, cwd=cwd)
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
                "toolbar": ("hidden", "20"), "full": (MENUS, "20")}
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
        top = (wait_for(lambda: buttons(b).get("next")) or (0, -1))[1]
        since = len(b.out)
        key("F10", guard)
        check("F10 shows the menu bar",
              wait_for(lambda: "blik: menu bar shown" in b.out and (chrome_line(b) or ("",))[1] == MENUS))
        below = wait_for(lambda: (lambda r: r if r and r[1] > top else None)(buttons(b, since).get("next")))
        check("in toolbar mode the menu bar takes the very top and the toolbar moves below it (H-60, D-147)",
              below is not None and top >= 0
              and not any(l.startswith("blik: menu bar floats") for l in b.out[since:]),
              f"next at y={top}, then {below}")
        since = len(b.out)
        key("Escape", guard)
        check("Esc hides it again, and blik keeps running",
              wait_for(lambda: "blik: menu bar hidden" in b.out) and b.proc.poll() is None)
        back = wait_for(lambda: (lambda r: r if r and r[1] == top else None)(buttons(b, since).get("next")))
        check("the toolbar moves back up when the menu bar hides", back is not None, str(buttons(b, since).get("next")))
        key("F10", guard)
        key("F10", guard)
        check("F10 twice: shown, then hidden", wait_for(lambda: b.out.count("blik: menu bar hidden") == 2))
        rects = wait_for(lambda: (lambda r: r if "next" in r else None)(buttons(b)))
        if check("the toolbar logs its 20 buttons", rects and len(rects) == 20, str(rects)):
            screen = Screen(drv)
            x, y, w, h = rects["next"]
            from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
            pointer = VirtualPointer(drv)  # one device for the whole click (kit 0.2.10, journal 0135)
            try:
                click(b, pointer, screen.x + x + w // 2, screen.y + y + h // 2)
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
              wait_for(lambda: chrome_line(b, since) == ("full", MENUS, "20")), str(chrome_line(b, since)))
        ipc_cmd(ipc, "blik", "chrome_minimal")
        check("chrome_minimal: no bars", wait_for(lambda: chrome_line(b, since) == ("minimal", "hidden", "hidden")))
        faded = len(b.out)
        check("its information line fades (H-59; by its length, T-451)",
              wait_for(lambda: "blik: status faded" in b.out[faded:], 8.0))
        since = len(b.out)
        key("F10", guard)
        floats = re.compile(r"blik: menu bar floats at y=(\d+), its titles end at x=(\d+), its plate at x=(\d+)$")

        def floating():
            return next((m.groups() for line in b.out[since:] if (m := floats.match(line))), None)
        got = wait_for(floating)
        check("in minimal F10's menu bar floats at the very top (y=0), moving nothing",
              got is not None and got[0] == "0", str(b.out[since:][-4:]))
        check("its plate ends 4 px after its last menu title, not egui's 600 px area (T-306)",
              got is not None and int(got[2]) - int(got[1]) == 4, str(got))
        key("Escape", guard)
        wait_for(lambda: "blik: menu bar hidden" in b.out[since:])
        held = len(b.out)
        ipc_cmd(ipc, "blik", "undo")
        hold(6.5, "measured: 6.5 s, past the 5 s fade (H-59), in which the alert must stay")
        check("an alert ('nothing to undo') does not fade", "blik: status faded" not in b.out[held:])
        check("the session switch wrote no config", not any((Path(env["XDG_CONFIG_HOME"]) / "blik").glob("config.toml")))
        stop(b, started)

        # ---- the first-run question ----
        fresh = rig.env_for("blik-first-run", fresh=True)
        cfg_file = Path(fresh["XDG_CONFIG_HOME"]) / "blik" / "config.toml"
        sock = Path(fresh["XDG_RUNTIME_DIR"]) / "chrome-ipc-fresh.sock"
        b = start(fresh, f"--input-ipc-server={sock}", str(pics))
        wait_for(lambda: chrome_line(b))
        frames_after(b, 0, 3, 1.5)  # the first frames drawn: a first-run question would be up by now
        check("a controller-driven start with no config never asks",
              "blik: first-run: asking the chrome mode" not in b.out and not cfg_file.exists())
        stop(b, started)
        b = start(fresh, str(pics))
        check("the first interactive start with no config asks",
              wait_for(lambda: "blik: first-run: asking the chrome mode" in b.out))
        focus = lambda: blik_focused(drv)  # noqa: E731
        wait_for(focus)
        rows_re = re.compile(r"blik: first-run: (\w+) at (-?\d+),(-?\d+),(\d+),(\d+)$")
        rows = lambda: {m[1]: tuple(map(int, m.groups()[1:])) for x in b.out if (m := rows_re.match(x))}  # noqa: E731
        wait_for(lambda: len(rows()) == 4)
        suite_waits.drawing_stopped(b, 0.3, 5)
        screen = Screen(drv)
        screen.grab()
        looks = {}
        for name, (x, y, _, h) in rows().items():
            # the little picture of the row, FIRST-A: 84 x 50 px at 6,6
            at = (screen.x + x + 6, screen.y + y + 6)
            looks[name] = screen.img.crop((*at, at[0] + 84, at[1] + 50)).tobytes()
        check("its four rows have four different little pictures (T-507)",
              len(looks) == 4 and len(set(looks.values())) == 4, str(rows()))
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
        want = decode_max_for_this_box()
        got = re.search(r"^decode_max_mb = (\d+)  # a quarter of this machine's RAM", text, re.M)
        check(f"and [perf] decode_max_mb sized to this machine's RAM (T-141): {want}",
              got is not None and int(got.group(1)) == want, got.group(0) if got else "no line")
        check("toolbar shows at once", wait_for(lambda: chrome_line(b) == ("toolbar", "hidden", "20")),
              str(chrome_line(b)))
        stop(b, started)
        mtime = cfg_file.stat().st_mtime_ns
        b = start(fresh, str(pics))
        check("the next start does not ask and keeps toolbar",
              wait_for(lambda: chrome_line(b) == ("toolbar", "hidden", "20"))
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

        # ---- T-302: a picture that cannot open says so on the amber plate, once per visit; its folder's
        # name is wider than the tree, for T-308 below ----
        long_name = "a-folder-whose-name-is-much-wider-than-the-tree-panel-is-by-default"
        alert = SCRATCH / "rig" / long_name
        if alert.exists():
            rig.scratch_rmtree(alert)
        alert.mkdir(parents=True)
        (alert / "damaged.jpg").write_bytes(b"\xff\xd8\xff\xe0" + bytes(64))
        (alert / "fine.png").write_bytes((pics / "1.png").read_bytes())
        b = start(env, "--config", config("alert", '[ui]\nchrome = "minimal"\n'), str(alert / "damaged.jpg"))
        head = "blik: alert cannot open: damaged.jpg - "

        def alerts():
            return [line for line in b.out if line.startswith(head)]
        got = wait_for(lambda: alerts())
        line = alerts()[0] if got else ""
        check("a damaged JPEG: 'cannot open: NAME - REASON' on the alert plate, one line, the keys named (T-302)",
              got and "\\n" not in line and line.endswith(" - right / left the next / previous picture"),
              f"{line!r} {b.out[-3:]}")

        def focus():
            return blik_focused(drv)
        wait_for(focus)
        since = len(b.out)
        key("Right", focus)
        moved = wait_for(lambda: any(l.startswith("blik: showing ") for l in b.out[since:]))
        settled = moved and suite_waits.drawing_stopped(b, 0.3, 5)  # the shown picture's frames ran
        check("Right goes on to the next picture, and the line is not raised there",
              settled and len(alerts()) == 1, f"{len(alerts())} alert lines, {b.out[since:][-3:]}")
        key("Left", focus)
        check("Left back to it raises the line again", wait_for(lambda: len(alerts()) == 2),
              f"{len(alerts())} alert lines")

        # ---- T-308: the tree cuts a name wider than itself with `...` and shows it whole on hover ----
        cut = re.compile(rf"blik: tree name cut: {re.escape(long_name)} at (\d+),(\d+)$")

        def cut_at():
            # the last place said: the line comes again when the row moves (T-319)
            places = [tuple(map(int, m.groups())) for line in b.out if (m := cut.match(line))]
            return places[-1] if places else None
        key("t", focus)
        at = wait_for(cut_at) and suite_waits.drawing_stopped(b, 0.3, 5) and cut_at()
        check("t: the tree cuts the loaded folder's long name (T-308)", bool(at), str(b.out[-3:]))
        if at:
            from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
            screen = Screen(drv)
            pointer = VirtualPointer(drv)
            try:
                pointer.move_to(screen.x + at[0], screen.y + at[1])
                check("the pointer on it shows the whole name",
                      wait_for(lambda: f"blik: tree tooltip: {long_name}" in b.out, 5), str(b.out[-3:]))
            finally:
                pointer.close()
        stop(b, started)

        # ---- T-305: `?` in words, one key column for every group, a scroll bar seen at 1280x720 ----
        b = start(env, "--config", config("help", '[ui]\nchrome = "minimal"\n'), str(pics))
        help_re = re.compile(r"blik: help (\d+) rows, key column at x=(\d+(?:\.\.\d+)?), scroll bar (shown|none)$")

        def help_line():
            return next((m.groups() for line in b.out if (m := help_re.match(line))), None)
        # T-321: each shown frame's box (`blik: help frame N WxH at x,y`, the first 12 of an opening)
        frame_re = re.compile(r"blik: help frame \d+ (\d+x\d+) at (-?\d+,-?\d+)$")

        def help_frames(n0):
            return [m.groups() for line in b.out[n0:] if (m := frame_re.match(line))]

        def help_held(n0, what):
            """the pointer moved until 6 frames were said (each move draws one; the line stops at 12, so
            a move past that would only wait); every frame since n0 the same box"""
            from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
            wait_for(lambda: help_frames(n0))
            screen = Screen(drv)
            pointer = VirtualPointer(drv)
            try:
                for i in range(6):
                    n1 = len(help_frames(n0))
                    if n1 >= 6:
                        break
                    pointer.move_to(screen.x + 40 + i * 30, screen.y + 40 + i * 20)
                    wait_for(lambda: len(help_frames(n0)) > n1, 2)
            finally:
                pointer.close()
            got = help_frames(n0)
            check(f"{what}: the help's box the same size and place from its first frame (T-321)",
                  len(got) >= 4 and len(set(got)) == 1, f"{len(got)} frames, {sorted(set(got))}")
        wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out))
        wait_for(focus)
        n0 = len(b.out)
        key("shift+slash", focus)
        got = wait_for(help_line)
        check("?: the help in one grid, its key column at one x, the scroll bar shown (T-305)",
              bool(got) and int(got[0]) >= 1 and ".." not in got[1] and got[2] == "shown",
              f"{got} {b.out[-3:]}")
        help_held(n0, "?")
        n1 = len(b.out)
        key("shift+slash", focus)
        wait_for(lambda: len(b.out) > n1 and suite_waits.drawing_stopped(b, 0.3, 5))
        n0 = len(b.out)
        key("shift+slash", focus)
        help_held(n0, "? again")
        stop(b, started)
        b = start(env, "--grid", "--config", config("help", '[ui]\nchrome = "minimal"\n'), str(pics))
        wait_for(lambda: any(line.startswith("blik: grid settled") for line in b.out), 20)
        wait_for(focus)
        n0 = len(b.out)
        key("shift+slash", focus)
        help_held(n0, "? in the grid")
        stop(b, started)

        # ---- T-307: the grid's cells on + / = / - and ctrl+wheel, thumbnails by tier, 1000 files ----
        many = SCRATCH / "rig" / "many"
        if many.exists():
            rig.scratch_rmtree(many)
        many.mkdir(parents=True)
        for i in range(1000):  # hard links: 1000 files in milliseconds, each its own grid item
            os.link(pics / f"{i % 4 + 1}.png", many / f"{i:04d}.png")
        b = start(env, "--grid", "--config", config("grid", '[ui]\nchrome = "minimal"\n'), str(many))
        cell_re = re.compile(r"blik: grid cell (\d+) px, tier (\d+), by (\w+)"
                             r"(?:, anchor cell \d+ at y=(-?\d+) -> (-?\d+))?, drawn in ([\d.]+) ms$")
        settled_re = re.compile(r"blik: grid settled, cell (\d+) px, tier (\d+), (\d+) cells on screen, "
                                r"thumbnails decoded (\d+)$")

        def lines(rx, since):
            return [m.groups() for line in b.out[since:] if (m := rx.match(line))]

        def step(do, cell):
            """`do` (a key or a wheel notch), then its cell line and the settled line at `cell` after it."""
            n0 = len(b.out)
            do()
            got = wait_for(lambda: next((c for c in lines(cell_re, n0) if c[0] == str(cell)), None), 10)
            done = wait_for(lambda: next((s for s in lines(settled_re, n0) if s[0] == str(cell)), None), 15)
            return got, done
        first = wait_for(lambda: next(iter(lines(settled_re, 0)), None), 15)
        check("grid: 1000 files open at cell 160, tier 256, every cell on screen shown (T-307)",
              bool(first) and first[:2] == ("160", "256") and int(first[2]) >= 100, f"{first} {b.out[-3:]}")
        wait_for(focus)
        d0 = int(first[3]) if first else -1
        up1, s1 = step(lambda: key("equal", focus), 200)
        check("= : cells 200, the same tier, no thumbnail decoded again",
              bool(up1 and s1) and up1[1:3] == ("256", "key") and int(s1[3]) == d0, f"{up1} {s1} from {d0}")
        times = [float(up1[5])] if up1 else []
        up2, _ = step(lambda: key("equal", focus), 250)
        times += [float(up2[5])] if up2 else []
        up3, s3 = step(lambda: key("equal", focus), 313)
        check("= twice more: cells 313, the 512 tier, its thumbnails decoded",
              bool(up3 and s3) and up3[1] == "512" and int(s3[3]) > d0, f"{up3} {s3} from {d0}")
        d3 = int(s3[3]) if s3 else -1
        down, s4 = step(lambda: key("minus", focus), 250)
        check("- : cells 250 at the 256 tier again, its thumbnails still kept (none decoded)",
              bool(down and s4) and down[1] == "256" and int(s4[3]) == d3, f"{down} {s4} from {d3}")
        times += [float(down[5])] if down else []
        shown = int(s4[2]) if s4 else 0
        most = round(STEP_US_BUDGET * shown / 1000, 1) if STEP_US_BUDGET else None
        print(f"      grid steps drawn in {times} ms, {shown} pictures on screen (budget {most} on {os.uname().nodename})")
        check(f"each step (two inside a tier, one back to the kept tier) drawn in {most} ms or less",
              most is not None and len(times) == 3 and max(times) <= most,
              f"{times} ms, {shown} pictures" if most is not None else f"no step budget for {os.uname().nodename}: "
              f"record its first run x 1.5 a picture in STEP_US_BUDGETS ({times} ms, {shown} pictures)")
        from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
        screen = Screen(drv)
        pointer = VirtualPointer(drv)
        try:
            pointer.move_to(screen.x + screen.w // 2, screen.y + screen.h // 2)

            def notch(n):
                if not focus():
                    raise RuntimeError("blik is not focused - the wheel not sent")
                with kb.held("ctrl"):
                    pointer.scroll(n)
            wup, _ = step(lambda: notch(-1), 313)
            check("ctrl+wheel up a notch: cells 313, the cell under the pointer stays under it",
                  bool(wup) and wup[2] == "wheel" and wup[3] is not None and abs(int(wup[3]) - int(wup[4])) <= 1,
                  str(wup))
            wdown, _ = step(lambda: notch(1), 250)
            check("ctrl+wheel down a notch: cells 250 again, by the wheel",
                  bool(wdown) and wdown[2] == "wheel", str(wdown))
        finally:
            pointer.close()
        stop(b, started)
        rig.scratch_rmtree(many)

        # ---- T-329 (D-341 R1): alt+shift+m marks a range, ctrl+shift+m inverts, shift+click in the grid;
        # each set of marks is moved to target 1 and read back on disk ----
        marks = SCRATCH / "rig" / "marks"
        target = SCRATCH / "rig" / "marks-target"
        for d in (marks, target):
            if d.exists():
                rig.scratch_rmtree(d)
            d.mkdir(parents=True)
        for i in range(8):  # a.png .. h.png
            os.link(pics / f"{i % 4 + 1}.png", marks / f"{chr(97 + i)}.png")
        sock = rt / "chrome-marks.sock"
        b = start(env, f"--input-ipc-server={sock}", "--config",
                  config("marks", f'[ui]\nchrome = "minimal"\n[cull]\narm_on_start = true\n[targets]\n1 = "{target}"\n'),
                  str(marks))
        ipc = Ipc(sock)

        def focus():
            return blik_focused(drv)

        def at(pos):
            ipc_cmd(ipc, "set_property", "playlist-pos", pos)
            return wait_for(lambda: ipc.get("playlist-pos") == pos)

        def said(k, line):
            n0 = len(b.out)
            key(k, focus)
            return wait_for(lambda: line in b.out[n0:], 5)

        def names(d):
            return sorted(f.name for f in d.iterdir())
        wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out), 15)
        wait_for(focus)
        ok = at(1) and said("m", "blik: marked 1")
        ok = ok and at(4) and said("alt+shift+m", "blik: marked 4 (range +3)")
        check("alt+shift+m marks b .. e, from the last marked to the shown one", bool(ok), str(b.out[-3:]))
        ok = at(0) and said("alt+shift+m", "blik: marked 5 (range +1)")
        check("alt+shift+m backwards marks a, from e (the range's end) to the shown one", bool(ok), str(b.out[-3:]))
        ok = said("ctrl+shift+m", "blik: marked 3 (inverted)")
        key("1", focus)
        moved = wait_for(lambda: names(target) == ["f.png", "g.png", "h.png"], 10)
        check("ctrl+shift+m inverts: 1 moves exactly f, g and h", bool(ok and moved),
              f"{names(target)} {b.out[-3:]}")
        # the grid: m on the cursor's cell (a), shift+click on c, 1 moves a, b and c
        n0 = len(b.out)
        key("Return", focus)
        cells = wait_for(lambda: grid_places(b.out[n0:]), 15)
        ok = bool(cells) and at(0) and said("m", "blik: marked 1")
        shifted = None
        if ok:
            from bench_kit.vkbd import VirtualPointer  # noqa: PLC0415
            x, y, w, h = cells[2]  # c.png
            screen = Screen(drv)
            pointer = VirtualPointer(drv)
            try:
                n1 = len(b.out)
                pointer.move_to(screen.x + x + w // 2, screen.y + y + h // 2)
                frames_after(b, n1, 2, 0.45)  # the window ran a frame after the motion, as `click` waits
                n1 = len(b.out)
                if not focus():
                    raise RuntimeError("blik is not focused - the shift+click not sent")
                with kb.held("shift"):
                    # the kit's keyboard and pointer are two Wayland clients, so sway can take the click
                    # first (1 FAIL in 6 runs, 2026-11-24): click once blik drew after the shift press
                    n2 = len(b.out)
                    shifted = frames_after(b, n2, 1, 2)
                    pointer.click()
                ok = shifted and wait_for(lambda: "blik: marked 3 (range +2)" in b.out[n1:], 5)
            finally:
                pointer.close()
        # T-360 (D-355): blik's own line names the shift it saw at the press and at the release
        seen = [ln for ln in b.out if ln.startswith("blik: grid click shift")][-1:]
        print(f"NOTE  T-360 {seen}", flush=True)
        check("in the grid shift+click on c marks a .. c", bool(ok), f"{cells} shifted {shifted} {seen} {b.out[-3:]}")
        key("1", focus)
        moved = wait_for(lambda: names(marks) == ["d.png", "e.png"], 10)
        check("1 then moves a, b and c; d and e stay", bool(moved), f"{names(marks)} {names(target)}")
        stop(b, started)
        for d in (marks, target):
            rig.scratch_rmtree(d)

        # ---- T-333 (D-341 R3): `[view] remember = "session"`: zoom picture 1, next, back, the zoom is back
        # where it is drawn; off by default; a file rewritten meanwhile opens fitted ----
        views = SCRATCH / "rig" / "views"
        if views.exists():
            rig.scratch_rmtree(views)
        make_pictures(views)
        drawn_re = re.compile(r"blik: picture drawn centre (-?\d+),(-?\d+) half (\d+)x(\d+) quarters (\d+)$")

        def drawn(since=0):
            got = [m.groups() for line in b.out[since:] if (m := drawn_re.match(line))]
            return got[-1] if got else None

        def shown_at(pos):
            """the socket moves to `pos`; True once blik showed it and stopped drawing (its last frame on
            screen)"""
            n0 = len(b.out)
            ipc_cmd(ipc, "set_property", "playlist-pos", pos)
            return (wait_for(lambda: ipc.get("playlist-pos") == pos)
                    and wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out[n0:]), 10)
                    and suite_waits.drawing_stopped(b, 0.3, 5))

        for name, remember in (("remember", True), ("default", False)):
            sock = rt / f"chrome-views-{name}.sock"
            text = '[ui]\nchrome = "minimal"\n' + ('[view]\nremember = "session"\n' if remember else "")
            b = start(env, f"--input-ipc-server={sock}", "--config", config(f"views-{name}", text), str(views))
            ipc = Ipc(sock)
            wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out), 15)
            suite_waits.drawing_stopped(b, 0.3, 5)
            wait_for(focus)
            fit = drawn()
            n0 = len(b.out)
            key("equal", focus)
            key("equal", focus)
            zoomed = wait_for(lambda: (d := drawn(n0)) and int(d[2]) > int(fit[2]) * 1.15 and d, 5)
            ok = bool(fit and zoomed) and shown_at(1) and shown_at(0)
            back = drawn()
            recalled = any(line.startswith("blik: view recalled zoom 2.250") for line in b.out)
            if remember:
                check(f"remember = session: picture 1 zoomed {zoomed}, next and back, drawn at its zoom again ({back})",
                      ok and back == zoomed and recalled, f"fit {fit} zoomed {zoomed} back {back} {b.out[-3:]}")
                # picture 1 zoomed again, its file rewritten while picture 2 shows: back at fit
                n1 = len(b.out)
                key("equal", focus)
                wait_for(lambda: (d := drawn(n1)) and d != back, 5)
                ok = shown_at(1)
                from PIL import Image  # noqa: PLC0415 (only the test needs it)
                Image.new("RGB", (600, 400), (10, 10, 10)).save(views / "1.png")
                n2 = len(b.out)
                ok = ok and shown_at(0)
                again = drawn()
                check(f"a picture rewritten meanwhile opens fitted ({again} against {fit})",
                      ok and again == fit and not any(line.startswith("blik: view recalled") for line in b.out[n2:]),
                      f"{again} {fit} {b.out[-3:]}")
            else:
                check(f"remember off (the default): back at picture 1 it is fitted ({back})",
                      ok and back == fit and not recalled, f"fit {fit} zoomed {zoomed} back {back}")
            stop(b, started)
        rig.scratch_rmtree(views)

        # ---- T-335: `[open_with]` with `copy = true` (the shipped swappy example's form): e makes
        # `1 (edit).png` beside 1.png, lists it right after its original and shows it; the stand-in editor
        # saves it when the test says so (a FIFO, no sleep) and blik shows the saved picture ----
        ow = SCRATCH / "rig" / "openwith"
        if ow.exists():
            rig.scratch_rmtree(ow)
        make_pictures(ow / "pics")
        from PIL import Image  # noqa: PLC0415 (only the test needs it)
        saved = ow / "saved.png"
        Image.new("RGB", (300, 300), (240, 240, 20)).save(saved)  # square: drawn in another shape than 3:2
        fifo = ow / "save-now"
        os.mkfifo(fifo)
        standin = ow / "standin.sh"
        standin.write_text(f'#!/bin/sh\n# the stand-in editor: waits for the test, then saves over its file\n'
                           f'read _ < "{fifo}"\ncp "{saved}" "$1"\n')
        sock = rt / "chrome-openwith.sock"
        text = ('[ui]\nchrome = "minimal"\n[open_with]\n'
                f'standin = {{ command = ["sh", "{standin}", "{{path}}"], copy = true }}\n')
        b = start(env, f"--input-ipc-server={sock}", "--config", config("openwith", text), str(ow / "pics"))
        ipc = Ipc(sock)
        try:
            wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out), 15)
            wait_for(focus)
            copy = ow / "pics" / "1 (edit).png"
            key("e", focus)
            made = wait_for(lambda: copy.exists(), 5)
            count = wait_for(lambda: ipc.get("playlist-count") == 5, 5)
            pos, path = ipc.get("playlist-pos"), ipc.get("path")
            check(f"e with copy = true makes 1 (edit).png and shows it next to 1.png ({path}, at {pos})",
                  bool(made and count) and pos == 1 and str(path).endswith("/1 (edit).png"),
                  f"{path} {pos} {b.out[-3:]}")
            n0 = len(b.out)
            with open(fifo, "w") as f:  # the stand-in saves now
                f.write("save\n")
            # the picture on screen takes the saved one's square shape (blik reloads a watched file)
            reloaded = wait_for(lambda: (d := drawn(n0)) and d[2] == d[3] and d, 10)
            check(f"the stand-in's save is shown: the copy drawn square now ({reloaded}), the original untouched",
                  bool(reloaded) and Image.open(ow / "pics" / "1.png").size == (600, 400),
                  str([ln for ln in b.out[n0:] if not ln.startswith(("blik: frame ", "blik: why"))][:8]))
            names = []
            for i in range(5):  # the list read over the socket, after the save (a move ends the watch)
                ipc_cmd(ipc, "set_property", "playlist-pos", i)
                wait_for(lambda: ipc.get("playlist-pos") == i)
                names.append(Path(str(ipc.get("path"))).name)
            check(f"the copy is listed right after its original ({names})",
                  names == ["1.png", "1 (edit).png", "2.png", "3.png", "4.png"], str(names))
        finally:
            try:  # a stand-in still waiting (a FAIL before the save) gets its line and ends
                fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK)
                os.write(fd, b"end\n")
                os.close(fd)
            except OSError:
                pass
            stop(b, started)
        rig.scratch_rmtree(ow)

        # ---- T-356 (D-354): `copy = "png"` on a JPEG (the shipped satty example's form): e makes
        # `1 (edit).png` on a worker, upright (the JPEG is stored 600 x 400 with EXIF orientation 6), lists it
        # right after 1.jpg and shows it; the stand-in saves a square PNG over it (a FIFO, no sleep), blik
        # shows the save, the JPEG's bytes stay as they were. T-362 (D-356): when the stand-in exits, the
        # save goes back as `1 (edit).jpg` in the PNG's place and the PNG is deleted; on 2.jpg the stand-in
        # exits without a save and `2 (edit).png` is deleted and leaves the list ----
        ow = SCRATCH / "rig" / "openwithpng"
        if ow.exists():
            rig.scratch_rmtree(ow)
        (ow / "pics").mkdir(parents=True)
        exif = Image.Exif()
        exif[0x0112] = 6
        Image.new("RGB", (600, 400), (200, 40, 40)).save(ow / "pics" / "1.jpg", quality=90, exif=exif.tobytes())
        Image.new("RGB", (600, 400), (40, 200, 40)).save(ow / "pics" / "2.jpg", quality=90)
        jpeg_sum = hashlib.sha256((ow / "pics" / "1.jpg").read_bytes()).hexdigest()
        saved = ow / "saved.png"
        Image.new("RGB", (300, 300), (240, 240, 20)).save(saved)
        fifo = ow / "save-now"
        os.mkfifo(fifo)
        standin = ow / "standin.sh"
        standin.write_text(f'#!/bin/sh\n# the stand-in PNG-only editor: "save" saves over its file and waits for\n'
                           f'# the next line to exit; any other line exits without a save\n'
                           f'case "$1" in *.png) ;; *) echo "standin: only png" >&2; exit 1 ;; esac\n'
                           f'read cmd < "{fifo}"\n'
                           f'if [ "$cmd" = save ]; then cp "{saved}" "$1"; read _ < "{fifo}"; fi\n'
                           f'# saves, and the file says it is as old as before\n'
                           f'if [ "$cmd" = quiet ]; then touch -r "$1" "{ow}/time"; cp "{saved}" "$1"; touch -r "{ow}/time" "$1"; fi\n')
        sock = rt / "chrome-openwithpng.sock"
        text = ('[ui]\nchrome = "minimal"\n[open_with]\n'
                f'standin = {{ command = ["sh", "{standin}", "{{path}}"], copy = "png" }}\n')
        b = start(env, f"--input-ipc-server={sock}", "--config", config("openwithpng", text), str(ow / "pics"))
        ipc = Ipc(sock)
        try:
            wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out), 15)
            wait_for(focus)
            copy = ow / "pics" / "1 (edit).png"
            n0 = len(b.out)
            key("e", focus)
            made = wait_for(lambda: "blik: open_with png copy 1 (edit).png" in b.out[n0:], 10)
            count = wait_for(lambda: ipc.get("playlist-count") == 3, 5)
            pos, path = ipc.get("playlist-pos"), ipc.get("path")
            size = Image.open(copy).size if copy.exists() else None
            check(f"e with copy = \"png\" on a JPEG makes 1 (edit).png, upright {size}, shown next to 1.jpg "
                  f"({path}, at {pos})",
                  bool(made and count) and size == (400, 600) and pos == 1 and str(path).endswith("/1 (edit).png"),
                  f"{size} {path} {pos} {b.out[-3:]}")
            n1 = len(b.out)
            with open(fifo, "w") as f:  # the stand-in saves now
                f.write("save\n")
            reloaded = wait_for(lambda: (d := drawn(n1)) and d[2] == d[3] and d, 10)
            same = hashlib.sha256((ow / "pics" / "1.jpg").read_bytes()).hexdigest() == jpeg_sum
            check(f"the stand-in's PNG save is shown ({reloaded}), the JPEG's bytes unchanged ({same})",
                  bool(reloaded) and same,
                  str([ln for ln in b.out[n1:] if not ln.startswith(("blik: frame ", "blik: why"))][:8]))
            n2 = len(b.out)
            with open(fifo, "w") as f:  # the stand-in exits
                f.write("close\n")
            back = wait_for(lambda: "blik: open_with back 1 (edit).jpg" in b.out[n2:], 10)
            jpg = ow / "pics" / "1 (edit).jpg"
            head = jpg.read_bytes()[:2] if jpg.exists() else b""
            jsize = Image.open(jpg).size if jpg.exists() else None
            listed = wait_for(lambda: str(ipc.get("path")).endswith("/1 (edit).jpg"), 5)
            pos, count = ipc.get("playlist-pos"), ipc.get("playlist-count")
            same = hashlib.sha256((ow / "pics" / "1.jpg").read_bytes()).hexdigest() == jpeg_sum
            check(f"at the stand-in's exit the save goes back as 1 (edit).jpg {jsize}, in the PNG's place "
                  f"(at {pos} of {count}), the PNG deleted, the JPEG unchanged ({same})",
                  bool(back and listed) and head == b"\xff\xd8" and jsize == (300, 300) and pos == 1
                  and count == 3 and not copy.exists() and same,
                  f"{head} {jsize} {pos} {count} {copy.exists()} {b.out[n2:][-4:]}")
            ipc_cmd(ipc, "set_property", "playlist-pos", 2)
            wait_for(lambda: str(ipc.get("path")).endswith("/2.jpg"), 5)
            copy2 = ow / "pics" / "2 (edit).png"
            n3 = len(b.out)
            key("e", focus)
            made2 = wait_for(lambda: "blik: open_with png copy 2 (edit).png" in b.out[n3:], 10)
            with open(fifo, "w") as f:  # the stand-in exits without a save
                f.write("quit\n")
            removed = wait_for(lambda: "blik: open_with png removed 2 (edit).png" in b.out[n3:], 10)
            count = wait_for(lambda: ipc.get("playlist-count") == 3, 5)
            check("the stand-in exits without a save: 2 (edit).png is deleted and leaves the list, no jpg written",
                  bool(made2 and removed and count) and not copy2.exists()
                  and not (ow / "pics" / "2 (edit).jpg").exists(),
                  f"{copy2.exists()} {ipc.get('playlist-count')} {b.out[n3:][-4:]}")
            ipc_cmd(ipc, "set_property", "playlist-pos", 2)
            wait_for(lambda: str(ipc.get("path")).endswith("/2.jpg"), 5)
            n4 = len(b.out)
            key("e", focus)
            made3 = wait_for(lambda: "blik: open_with png copy 2 (edit).png" in b.out[n4:], 10)
            with open(fifo, "w") as f:
                f.write("quiet\n")
            stays = wait_for(lambda: "blik: open_with png stays 2 (edit).png" in b.out[n4:], 10)
            check("the stand-in saves and sets the old time again: 2 (edit).png stays with what was saved",
                  bool(made3 and stays) and copy2.exists() and copy2.read_bytes() == saved.read_bytes(),
                  f"{copy2.exists()} {b.out[n4:][-4:]}")
        finally:
            try:  # a stand-in still waiting (a FAIL before the save) gets its line and ends
                fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK)
                os.write(fd, b"end\n")
                os.close(fd)
            except OSError:
                pass
            stop(b, started)
        rig.scratch_rmtree(ow)

        # ---- T-347 (D-338, DESIGN 37): JPEG XL through libblik_jxl.so. blik links no libjxl, the module
        # does; with libjxl hidden (a copy of blik beside a copy of the module that needs libjxl.so.0.99,
        # the 2026-11-20 case), --version says jxl-paused, recompress refuses naming the library, and the
        # viewer starts and names it for the picture ----
        jx = SCRATCH / "rig" / "jxlmod"
        if jx.exists():
            rig.scratch_rmtree(jx)
        (jx / "pics").mkdir(parents=True)

        def needed(f):
            out = subprocess.run(["readelf", "-d", str(f)], capture_output=True, text=True).stdout
            return re.findall(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]", out)
        linked = needed(BLIK)
        check(f"blik links no libjxl ({len(linked)} libraries linked)",
              bool(linked) and not any(n.startswith("libjxl") for n in linked), str(linked))
        module = (Path("/usr/lib/blik") if str(BLIK) == "/usr/bin/blik" else BLIK.parent) / "libblik_jxl.so"
        mod_needed = needed(module) if module.exists() else []
        jxl_libs = [n for n in mod_needed if n.startswith("libjxl")]
        check(f"the module links libjxl ({jxl_libs})", any(n.startswith("libjxl.so") for n in jxl_libs), str(module))
        ver = subprocess.run([str(BLIK), "--version"], capture_output=True, text=True, timeout=30).stdout
        check("blik --version: jxl, not jxl-paused", " jxl " in f"{ver.strip()} " and "jxl-paused" not in ver, ver)
        pic = jx / "pics" / "a.jxl"
        pic.write_bytes((ROOT / "crates" / "blik-core" / "testdata" / "jxl-lossless.jxl").read_bytes())
        b = start(env, "--config", config("jxlmod", '[ui]\nchrome = "minimal"\n'), str(pic))
        shown = wait_for(lambda: next((ln for ln in b.out if ln.startswith("blik: showing ") and " 32x24 " in ln),
                                      None), 15)
        check("a JPEG XL is shown through the module (32x24)", bool(shown), str(b.err[-3:]))
        stop(b, started)
        hidden = jx / "bin"
        hidden.mkdir()
        copy = hidden / "blik"
        fd = os.open(copy, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o755)  # executable at creation: no chmod
        with os.fdopen(fd, "wb") as f:
            f.write(BLIK.read_bytes())
        # each libjxl NEEDED name swapped in the module's string table for one of the same length that
        # no box has (libjxl.so.0.13 -> libjxl.so.9.99): no tool needed, so any fleet box runs it
        data = module.read_bytes()
        fakes = {}
        for n in jxl_libs:
            head, ver = n.split(".so.", 1)
            fakes[n] = f"{head}.so.{re.sub(r'[0-9]', '9', ver)}"
            data = data.replace(n.encode() + b"\0", fakes[n].encode() + b"\0")
        fake = next((f for n, f in fakes.items() if n.startswith("libjxl.so.")), "libjxl.so.?")
        made = hidden / "libblik_jxl.so"
        made.write_bytes(data)
        ver = subprocess.run([str(copy), "--version"], capture_output=True, text=True, timeout=30).stdout
        check(f"libjxl hidden ({fake}): --version says jxl-paused",
              needed(made) == [fakes.get(n, n) for n in mod_needed] and "jxl-paused" in ver,
              f"{needed(made)} {ver}")
        rc = subprocess.run([str(copy), "recompress", "--restore", "-o", str(jx / "out"), str(pic)],
                            capture_output=True, text=True, timeout=30)
        check(f"libjxl hidden: recompress --restore exits 1 naming {fake}",
              rc.returncode == 1 and f"JPEG XL paused: {fake}" in rc.stderr, f"{rc.returncode} {rc.stderr[-300:]}")
        old = ct.BLIK
        ct.BLIK = copy  # ct.Blik starts ct.BLIK
        try:
            b = start(env, "--config", config("jxlmod-hidden", '[ui]\nchrome = "minimal"\n'), str(pic))
        finally:
            ct.BLIK = old
        said = wait_for(lambda: next((ln for ln in b.err if ln.startswith("blik: cannot decode ")
                                      and f"JPEG XL paused: {fake}" in ln), None), 15)
        up = b.proc.poll() is None and bool(wait_for(lambda: any(ln.startswith("blik: frame ") for ln in b.out), 10))
        check(f"libjxl hidden: the viewer starts and names {fake} for the picture", bool(said) and up,
              f"{b.err[-3:]} exit {b.proc.poll()}")
        stop(b, started)
        rig.scratch_rmtree(jx)

        # ---- D-318 (T-245): a picture at 100 % shows its own pixels, byte for byte ----
        exact = SCRATCH / "rig" / "exact"
        if exact.exists():
            rig.scratch_rmtree(exact)
        exact.mkdir(parents=True)
        src = levels_picture(exact / "levels.png")
        b = start(env, "--config", config("exact", '[ui]\nchrome = "minimal"\n\n[keys.viewer]\nf7 = "scale_actual"\n'),
                  str(exact / "levels.png"))
        shown = wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out))

        def focus():
            return blik_focused(drv)
        wait_for(focus)
        key("F7", focus)
        seen = []

        def same():
            scr = Screen(drv)
            scr.grab()
            seen[:] = [find_exact(scr.img, src), (scr.w, scr.h)]
            return seen[0] is not None and seen[0][0] == 0
        check("a 256 x 64 picture of every level at 100 % shows byte for byte on screen (D-318)",
              shown and wait_for(same, 4, step=0.1), f"(differing bytes, largest, at) and the window: {seen}")
        stop(b, started)

        # ---- T-332 (D-330 .. D-333): the command palette ----
        b = start(env, "--config", config("palette", '[ui]\nchrome = "minimal"\n'), str(pics))
        wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out))

        def focus():
            return blik_focused(drv)
        wait_for(focus)
        opens_re = re.compile(r"blik: palette opens in (\w+), (\d+) rows, (\d+) blocked$")
        match_re = re.compile(r"blik: palette '(.*)' (\d+) of (\d+) rows in (\d+) us, first (.+)$")
        pframe_re = re.compile(r"blik: palette frame \d+ (\d+x\d+) at (-?\d+,-?\d+)$")
        match_us = []

        def opened(n0):
            return next((m.groups() for line in b.out[n0:] if (m := opens_re.match(line))), None)

        def matched(n0, query):
            return next((m.groups() for line in b.out[n0:] if (m := match_re.match(line)) and m.group(1) == query),
                        None)

        def said(n0, text):
            return any(line == text for line in b.out[n0:])

        empty = []

        def palette(how="shift+semicolon"):
            """open the palette with `how`; its opening line's (mode, rows, blocked); the empty line's
            match in `empty`"""
            n0 = len(b.out)
            key(how, focus)
            got = wait_for(lambda: opened(n0))
            empty[:] = [wait_for(lambda: matched(n0, ""))]
            return got

        def type_in(text):
            """each character a key; every key's match is said (its time kept for the B-n)"""
            n0 = len(b.out)
            for i, ch in enumerate(text):
                key("space" if ch == " " else ch, focus)
                got = wait_for(lambda: matched(n0, text[:i + 1]))
                if got:
                    match_us.append(int(got[3]))
            return matched(n0, text)

        def closed_by(k, line, what):
            n0 = len(b.out)
            key(k, focus)
            return check(what, wait_for(lambda: said(n0, line)), str(b.out[-3:]))
        n0 = len(b.out)
        got = palette()
        check(f": opens the palette in the viewer, every command a row ({got})",
              bool(got) and got[0] == "viewer" and int(got[1]) >= 190 and int(got[2]) >= 1, str(b.out[-3:]))
        got = type_in("zoom in")
        check(f"typing 'zoom in' leaves its rows, zoom_in first ({got})", bool(got) and got[4] == "zoom_in")
        frames = [m.groups() for line in b.out[n0:] if (m := pframe_re.match(line))]
        check("the palette's box the same size and place from its first frame through 7 keys (T-321)",
              len(frames) >= 6 and len(set(frames)) == 1, f"{len(frames)} frames, {sorted(set(frames))}")
        closed_by("Return", "blik: palette runs zoom_in", "Enter runs the row: zoom_in")
        palette()
        got = empty[0]
        check(f"an empty line shows the command run last first ({got})", bool(got) and got[4] == "zoom_in")
        got = type_in("fit")
        check(f"'fit': the whole id first, then its other rows ({got})",
              bool(got) and got[4] == "fit" and int(got[1]) >= 2)
        n1 = len(b.out)
        key("Escape", focus)
        gone = wait_for(lambda: said(n1, "blik: palette closed"))
        drawn = wait_for(lambda: any(line.startswith("blik: frame ") for line in b.out[n1:]), 5)
        check("Esc closes the palette and does not quit (Esc alone quits the viewer)",
              gone and drawn and b.proc.poll() is None, f"{b.out[-3:]} exit {b.proc.poll()}")
        palette()
        got = type_in("compare swap")
        check(f"'compare swap' finds its row while compare is off ({got})", bool(got) and got[4] == "compare_swap")
        closed_by("Return", "blik: alert compare_swap: compare is closed (d opens it)",
                  "a blocked row's Enter: its reason on the plate (D-333)")
        palette()
        got = type_in("3")
        check(f"'3': go to picture 3 first ({got})", bool(got) and got[4] == "picture 3")
        closed_by("Return", "blik: palette goes to picture 3 of 4", "Enter goes to picture 3")
        got = palette("ctrl+p")
        check(f"ctrl+p opens it too, in the viewer ({got})", bool(got) and got[0] == "viewer")
        type_in("theme black")
        closed_by("Return", "blik: theme black (shipped)", "'theme black' + Enter: the black theme, by name")
        for open_key, mode, close_key in (("Return", "grid", "Return"), ("d", "compare", "d"),
                                          ("w", "collage", "w")):
            n1 = len(b.out)
            key(open_key, focus)
            wait_for(lambda: frames_after(b, n1, 1, 2))
            got = palette()
            check(f": opens the palette in the {mode} ({got})", bool(got) and got[0] == mode, str(b.out[-3:]))
            closed_by("Escape", "blik: palette closed", f"Esc closes it in the {mode}")
            n1 = len(b.out)
            key(close_key, focus)
            wait_for(lambda: frames_after(b, n1, 1, 2))
        check("blik still runs after every palette key", b.proc.poll() is None, str(b.err[-3:]))
        if match_us:
            ordered = sorted(match_us)
            print(f"palette match: median {statistics.median(ordered)} us, max {ordered[-1]} us over "
                  f"{len(ordered)} typed keys (image_viewer_organizator:B-84's numbers)")
        stop(b, started)

        # ---- T-336 (D-347): file names in the palette, on 58 generated names ----
        names = [f"beach-{i:02d}.png" for i in range(1, 56)] + ["Sunset-Beach.png", "x-zeb.png", "zebra.png"]
        d = SCRATCH / "rig" / "names"
        if d.exists():
            rig.scratch_rmtree(d)
        name_files(d, names)
        b, _ = palette_files(rig, kb, drv, started, d, [])

        def tap(k):
            key(k, lambda: blik_focused(drv))

        def ask(query):
            """`:` and `query`; its file line and its command line"""
            n0 = len(b.out)
            tap("shift+semicolon")
            wait_for(lambda: any(line.startswith("blik: palette opens") for line in b.out[n0:]))
            for ch in query:
                tap({" ": "space", "-": "minus"}.get(ch, f"shift+{ch.lower()}" if ch.isupper() else ch))
            files = wait_for(lambda: next((m.groups() for line in b.out[n0:] if (m := FILES_RE.match(line))
                                           and m.group(1) == query), None), 5)
            rows = wait_for(lambda: next((line for line in b.out[n0:]
                                          if line.startswith(f"blik: palette '{query}' ")), None), 5)
            return n0, files, rows

        def enter_shows(name):
            n1 = len(b.out)
            tap("Return")
            went = wait_for(lambda: next((line for line in b.out[n1:] if line.startswith("blik: palette goes to file ")),
                                         None), 5)
            shown = wait_for(lambda: any(line.startswith("blik: showing ") and f"/{name} (" in line
                                         for line in b.out[n1:]), 5)
            return went, shown
        # blik's list order: the names sorted; zebra.png is the last, x-zeb.png the one before it
        n0, files, rows = ask("zeb")
        check(f"'zeb': two file rows, zebra.png (starts with it) before x-zeb.png, no command row ({files})",
              files is not None and files[1:4] == ("2", "2", "58") and files[5] == "file 58"
              and rows is not None and " 0 of " in rows, str(b.out[-3:]))
        went, shown = enter_shows("zebra.png")
        check(f"Enter goes to the first file row: zebra.png shown ({went})",
              went == "blik: palette goes to file 58 of 58" and shown, str(b.out[-3:]))
        n0, files, rows = ask("SUNSET")
        went, shown = enter_shows("Sunset-Beach.png")
        check(f"'SUNSET' (any case) finds Sunset-Beach.png and Enter shows it ({files}, {went})",
              files is not None and files[1:3] == ("1", "1") and went is not None and shown, str(b.out[-3:]))
        n0, files, rows = ask("beach")
        frames = [m.groups() for line in b.out[n0:] if (m := re.match(r"blik: palette frame \d+ (\d+x\d+) at "
                                                                     r"(-?\d+,-?\d+)$", line))]
        check(f"'beach': 50 of its 56 shown, the rest counted on one more line ({files})",
              files is not None and files[1:4] == ("50", "56", "58") and files[5] == "file 1", str(b.out[-3:]))
        check("the box keeps its size and place with 50 file rows (T-321)",
              len(frames) >= 4 and len(set(frames)) == 1, f"{len(frames)} frames, {sorted(set(frames))}")
        n1 = len(b.out)
        for _ in range(4):
            tap("Page_Down")  # 14 lines a press: the last of the 50 at the fourth
        seen = wait_for(lambda: "blik: palette '+ 6 more' line in view" in b.out[n1:], 5)
        check("Page Down x4 to the last file row: the '+ 6 more' line comes into view with it", seen,
              str([ln for ln in b.out[n1:] if "palette" in ln][-3:]))
        n1 = len(b.out)
        tap("Escape")
        closed = wait_for(lambda: next((m.groups() for line in b.out[n1:] if (m := FRAMES_RE.match(line))), None), 5)
        check(f"Esc closes it; the window thread's longest palette frame said ({closed})", closed is not None)
        n0, files, rows = ask("zoom in")
        n1 = len(b.out)
        tap("Return")
        ran = wait_for(lambda: "blik: palette runs zoom_in" in b.out[n1:], 5)
        check(f"a command's words still run the command first ({files})",
              ran and files is not None and files[1:3] == ("0", "0"), str(b.out[-3:]))
        check("no file name in blik's palette lines", not any(
            n.lower().removesuffix(".png") in line.lower() for line in b.out
            if line.startswith("blik: palette ") and not line.startswith("blik: palette '")
            for n in ("zebra.png", "x-zeb.png", "Sunset-Beach.png")), "")
        stop(b, started)

        # ---- T-339 (D-348): the stats plate, its lines the CLI's ----
        from PIL import Image  # noqa: PLC0415 (only the test needs it)
        sd = SCRATCH / "rig" / "stats"
        if sd.exists():
            rig.scratch_rmtree(sd)
        sd.mkdir(parents=True)
        for i, (when, iso) in enumerate((("2026:03:01 10:00:00", 100), ("2026:03:01 11:00:00", 400),
                                         ("2026:03:02 09:00:00", 800))):
            exif = Image.Exif()
            exif[0x010F] = "TestCam"  # Make
            exif[0x0110] = "T-1"  # Model
            ifd = exif.get_ifd(0x8769)
            ifd[0x9003] = when  # DateTimeOriginal
            ifd[0x8827] = iso  # ISO
            Image.new("RGB", (640 + i * 16, 480), (60 * i, 90, 120)).save(sd / f"s{i + 1}.jpg", exif=exif.tobytes(),
                                                                           quality=90)
        Image.new("RGB", (300, 200), (10, 200, 10)).save(sd / "s4.png")

        def cli(*files):
            out = subprocess.run([str(BLIK), "stats", *map(str, files)], capture_output=True, text=True, timeout=60,
                                 env=env)
            return out.stdout.rstrip("\n").splitlines()
        b = start(env, "--config", config("stats", '[ui]\nchrome = "minimal"\n'), str(sd / "s1.jpg"))
        wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out), 15)
        wait_for(lambda: blik_focused(drv), 5)
        report_re = re.compile(r"blik: stats report of (\d+) files in \d+ ms, (\d+) lines$")
        sframe_re = re.compile(r"blik: stats frame \d+ (\d+x\d+) at (-?\d+,-?\d+)$")

        def plate():
            """`:`, `stats report`, Enter: the report line's (files, lines), the report's lines, where it began"""
            n0 = len(b.out)
            key("shift+semicolon", lambda: blik_focused(drv))
            wait_for(lambda: any(line.startswith("blik: palette opens") for line in b.out[n0:]))
            for ch in "stats report":
                key("space" if ch == " " else ch, lambda: blik_focused(drv))
            wait_for(lambda: any(line.startswith("blik: palette 'stats report' ") and line.endswith("first stats_report")
                                 for line in b.out[n0:]), 5)
            n1 = len(b.out)
            key("Return", lambda: blik_focused(drv))
            got = wait_for(lambda: next((m.groups() for line in b.out[n1:] if (m := report_re.match(line))), None), 15)
            want = int(got[1]) if got else 0
            wait_for(lambda: sum(line.startswith("blik: stats | ") for line in b.out[n1:]) >= want, 5)
            told = [line[len("blik: stats | "):] for line in b.out[n1:] if line.startswith("blik: stats | ")]
            return got, told, n1
        got, told, n1 = plate()
        want = cli(*sorted(sd.iterdir()))
        check(f"`stats report` + Enter: the list's 4 files, the report's {len(told)} lines blik stats's own ({got})",
              bool(got) and got[0] == "4" and told == want and len(want) >= 6, f"{told} vs {want}")
        wait_for(lambda: sum(bool(sframe_re.match(line)) for line in b.out[n1:]) >= 4, 5)
        frames = [m.groups() for line in b.out[n1:] if (m := sframe_re.match(line))]
        check("the stats box the same size and place from its first frame (T-321)",
              len(frames) >= 4 and len(set(frames)) == 1, f"{len(frames)} frames, {sorted(set(frames))}")
        n2 = len(b.out)
        key("Escape", lambda: blik_focused(drv))
        closed = wait_for(lambda: "blik: stats closed" in b.out[n2:], 5)
        drawn = wait_for(lambda: any(line.startswith("blik: frame ") for line in b.out[n2:]), 5)
        check("Esc closes the box, blik runs", bool(closed and drawn) and b.proc.poll() is None, str(b.out[-3:]))
        n2 = len(b.out)
        key("m", lambda: blik_focused(drv))
        key("Right", lambda: blik_focused(drv))
        wait_for(lambda: any(line.startswith("blik: showing ") and "/s2.jpg (" in line for line in b.out[n2:]), 10)
        key("m", lambda: blik_focused(drv))
        wait_for(lambda: "blik: marked 2" in b.out[n2:], 5)
        got, told, n1 = plate()
        want = cli(sd / "s1.jpg", sd / "s2.jpg")
        check(f"m on two, `stats report`: the marked 2, blik stats s1.jpg s2.jpg's lines ({got})",
              bool(got) and got[0] == "2" and told == want, f"{told} vs {want}")
        key("Escape", lambda: blik_focused(drv))
        wait_for(lambda: "blik: stats closed" in b.out[n1:], 5)
        stop(b, started)

        # ---- T-355 (D-340): a config with errors stops the start, in a window of its own too ----
        cenv = rig.env_for("blik-config", fresh=True)
        bad = config("refused", '[view]\nsortt = "size"\nrecursive = "yes"\n')
        b = start(cenv, "--config", bad, str(pics))
        shown = wait_for(lambda: "blik: config refused, 2 error(s) shown" in b.out)
        check("a config with an unknown key and a wrong kind stops the start: its window opens, no picture",
              shown and not any(line.startswith("blik: showing ") for line in b.out), str(b.out[-3:]))
        want = [f"blik: config: {bad}:2: [view] sortt is not a blik setting",
                f"blik: config: {bad}:3: [view] recursive must be true or false, not a string"]
        check("stderr names the file, the line and the key of each", all(w in b.err for w in want),
              str(b.err[-4:]))
        wait_for(lambda: blik_focused(drv))
        key("q", lambda: blik_focused(drv))
        try:
            code = b.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            code = None
        check("q closes the window and blik exits 2", code == 2, f"exit {code}")
        stop(b, started)
        # the template with every setting on (each `# ` taken off, `##` prose dropped) starts clean
        tmpl = (ROOT / "crates" / "blik-core" / "default-config.toml").read_text().split("\n")
        on = "\n".join(line[2:] if line.startswith("# ") else ("" if line.startswith("#") else line)
                       for line in tmpl)
        b = start(cenv, "--config", config("all-on", on), str(pics))
        got = wait_for(lambda: chrome_line(b) and any(line.startswith("blik: showing ") for line in b.out))
        check("the template with every setting on starts and shows a picture, no config line on stderr",
              bool(got) and not any(line.startswith("blik: config") for line in b.err),
              str([line for line in b.err if "config" in line][:3]))
        stop(b, started)

        # ---- T-326 (D-349): the list follows its folder ----
        wd = SCRATCH / "rig" / "watch"
        if wd.exists():
            rig.scratch_rmtree(wd)
        wd.mkdir(parents=True)
        src = SCRATCH / "rig" / "watch-src"
        if src.exists():
            rig.scratch_rmtree(src)
        src.mkdir(parents=True)
        for name, rgb in (("a", (200, 40, 40)), ("c", (40, 200, 40)), ("e", (40, 40, 200))):
            Image.new("RGB", (600, 400), rgb).save(wd / f"{name}.png")
        Image.new("RGB", (600, 400), (200, 200, 40)).save(src / "b.png")
        joined_re = re.compile(r"blik: watch joined (\d+) left (\d+) renamed \d+ held \d+ hidden left \d+ "
                               r"\(list (\d+)\) unix_ms=(\d+)$")
        cells_re = re.compile(r"blik: grid settled, cell \d+ px, tier \d+, (\d+) cells on screen")
        # started on a relative path, as h164's step 13 did (T-361: the list's watch/a.png never met the
        # watch's absolute name, so a deleted file stayed listed on 0.6.118 .. 0.6.120)
        b = start(env, "--grid", "--config", config("watch", '[ui]\nchrome = "minimal"\n'), "watch/c.png",
                  cwd=wd.parent)
        ready = wait_for(lambda: "blik: watch ready 1 folder" in b.out, 15)
        three = wait_for(lambda: any((m := cells_re.match(line)) and m.group(1) == "3" for line in b.out), 15)
        check("a folder's list is watched (`blik: watch ready 1 folder`), its grid of 3 settled",
              bool(ready and three), str(b.out[-4:]))
        n0 = len(b.out)
        t0 = time.time()
        shutil.copyfile(src / "b.png", wd / "b.png")
        got = wait_for(lambda: next((m.groups() for line in b.out[n0:] if (m := joined_re.match(line))), None), 10)
        late = (int(got[3]) - t0 * 1000) if got else None
        four = wait_for(lambda: any((m := cells_re.match(line)) and m.group(1) == "4" for line in b.out[n0:]), 10)
        shows = [line for line in b.out[n0:] if line.startswith("blik: showing ")]
        check(f"a picture copied in joins within a second ({late:.0f} ms), the grid shows 4, the shown c.png stays"
              if late is not None else "a picture copied in joins within a second",
              bool(got) and got[:3] == ("1", "0", "4") and late is not None and late <= 1000 and bool(four)
              and all("/c.png (" in line for line in shows), f"{got} {late} {four} {shows}")
        n1 = len(b.out)
        os.remove(wd / "a.png")
        got = wait_for(lambda: next((m.groups() for line in b.out[n1:] if (m := joined_re.match(line))), None), 10)
        three = wait_for(lambda: any((m := cells_re.match(line)) and m.group(1) == "3" for line in b.out[n1:]), 10)
        shows = [line for line in b.out[n1:] if line.startswith("blik: showing ")]
        check("a file deleted by another program leaves the list and the grid (blik started on watch/c.png, "
              "a relative path, T-361), the shown c.png stays",
              bool(got) and got[:3] == ("0", "1", "3") and bool(three) and all("/c.png (" in line for line in shows),
              f"{got} {three} {shows}")
        stop(b, started)
        b = start(env, "--config", config("nowatch", '[ui]\nchrome = "minimal"\n[files]\nwatch = false\n'),
                  str(wd))
        wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out), 15)
        check("[files] watch = false: no watch (`blik: watch off ([files] watch = false)`)",
              "blik: watch off ([files] watch = false)" in b.out and not any(line.startswith("blik: watch ready")
                                                                            for line in b.out), str(b.out[-4:]))
        stop(b, started)
        # an sshfs mount made here, no network: sshfs -o passive over a local sftp-server's pipes
        msrc, mnt = SCRATCH / "rig" / "sshfs-src", SCRATCH / "rig" / "sshfs-mnt"
        for d in (msrc, mnt):
            if d.exists() and not os.path.ismount(d):
                rig.scratch_rmtree(d)
            d.mkdir(parents=True, exist_ok=True)
        Image.new("RGB", (600, 400), (90, 90, 90)).save(msrc / "m.png")
        a_r, a_w = os.pipe()
        b_r, b_w = os.pipe()
        sftp = subprocess.Popen(["/usr/lib/ssh/sftp-server"], stdin=b_r, stdout=a_w)
        fs = subprocess.Popen(["sshfs", "-o", "passive", "-f", f"x:{msrc}", str(mnt)], stdin=a_r, stdout=b_w)
        for fd in (a_r, a_w, b_r, b_w):
            os.close(fd)
        try:
            mounted = wait_for(lambda: os.path.ismount(mnt) and (mnt / "m.png").exists(), 10)
            b = start(env, "--config", config("sshfs", '[ui]\nchrome = "minimal"\n'), str(mnt))
            wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out), 15)
            off = "blik: watch off: not watched: an sshfs or other FUSE mount"
            check("a folder on sshfs is named not watched (`not watched: an sshfs or other FUSE mount`)",
                  bool(mounted) and off in b.out and not any(line.startswith("blik: watch ready") for line in b.out),
                  f"mounted {mounted} {b.out[-4:]}")
            stop(b, started)
        finally:
            subprocess.run(["fusermount3", "-u", str(mnt)], capture_output=True, timeout=30)
            fs.wait(10)
            sftp.wait(10)

        # ---- T-340: colour management on / off for the session, on a Display P3 card ----
        # (200, 100, 0) tagged Display P3 shows (215, 93, 0) in sRGB (journal 0292); unmanaged its bytes
        card = SCRATCH / "rig" / "colour" / "card.png"
        card.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / "crates" / "blik-core" / "testdata" / "colour-p3.png", card)
        b = start(env, "--config", config("colour", '[ui]\nchrome = "minimal"\n'), str(card))
        wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out))
        wait_for(lambda: blik_focused(drv))

        def centre():
            suite_waits.drawing_stopped(b, 0.3, 5)
            scr = Screen(drv)
            scr.grab()
            return scr.img.getpixel((scr.x + scr.w // 2, scr.y + scr.h // 2))

        def near(px, want, tol):
            return all(abs(a - w) <= tol for a, w in zip(px, want))

        def colour_switch(state):
            n0 = len(b.out)
            key("shift+semicolon", lambda: blik_focused(drv))
            wait_for(lambda: any(line.startswith("blik: palette opens") for line in b.out[n0:]))
            for ch in "colour management":
                key("space" if ch == " " else ch, lambda: blik_focused(drv))
            want = re.compile(r"^blik: palette 'colour management' \d+ of \d+ rows in \d+ us, "
                              r"first colour_management_toggle$")
            first = wait_for(lambda: any(want.match(line) for line in b.out[n0:]))
            n1 = len(b.out)
            key("Return", lambda: blik_focused(drv))
            said = wait_for(lambda: f"blik: colour management {state} (this session)" in b.out[n1:])
            # the picture decoded again and uploaded: its showing line comes back (forget_decoded)
            shown = wait_for(lambda: any(line.startswith("blik: showing ") for line in b.out[n1:]), 5)
            return bool(first and said and shown)
        on = centre()
        check(f"colour management on: the P3 card shows (215, 93, 0) within 3 ({on})", near(on, (215, 93, 0), 3))
        ok = colour_switch("off")
        off = centre()
        check(f"`colour management` + Enter: off for the session, the card drawn again as its bytes ({off})",
              ok and near(off, (200, 100, 0), 1), str(b.out[-4:]))
        ok = colour_switch("on")
        again = centre()
        check(f"again: on, the card managed again ({again})", ok and near(again, (215, 93, 0), 3), str(b.out[-4:]))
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


def palette_bench(rig, kb, drv):
    """image_viewer_organizator:B-85 (T-336): 100000 names in four families, five queries typed a
    key at a time; the worker's match per key, the names read on the window thread, its longest
    palette frame"""
    d = SCRATCH / "rig" / "names-100k"
    if d.exists():
        rig.scratch_rmtree(d)
    names = [f"{fam}{i:05d}.png" for i in range(25000) for fam in ("IMG_", "DSC_", "holiday-2019-", "scan-")]
    name_files(d, names)
    started = []
    try:
        queries = ["img_", "0042", "holiday-2019-1", "dsc_2499", "nothing"]
        b, results = palette_files(rig, kb, drv, started, d, queries[:1])
        read = next((line for line in b.out if line.startswith("blik: palette files read ")), None)
        lowered = next((line for line in b.out if line.startswith("blik: palette files lowered ")), None)
        per_key = [int(r[4]) for r in results if r[0] != "final"]
        longest = []
        for q in queries[1:]:
            n0 = len(b.out)
            kb.tap("Escape")
            got = wait_for(lambda: next((m.groups() for line in b.out[n0:] if (m := FRAMES_RE.match(line))), None), 5)
            if got:
                longest.append(int(got[1]))
            _, more = palette_files_again(b, kb, drv, q)
            per_key += [int(r[4]) for r in more if r[0] != "final"]
            results += more
        n0 = len(b.out)
        kb.tap("Escape")
        got = wait_for(lambda: next((m.groups() for line in b.out[n0:] if (m := FRAMES_RE.match(line))), None), 5)
        if got:
            longest.append(int(got[1]))
        finals = [r for r in results if r[0] == "final"]
        for r in finals:
            print(f"query '{r[1]}': {r[2][1] if r[2] else '?'} of {r[2][2] if r[2] else '?'} shown")
        print(f"names read on the window thread: {read}")
        print(f"names lowered on the worker: {lowered}")
        if per_key:
            s = sorted(per_key)
            print(f"worker match per key: median {statistics.median(s)} us, max {s[-1]} us over {len(s)} keys")
        print(f"window thread's longest palette frame per opening: {longest} us")
        # the numbers in the check's own line: a passing suite's output stays on a fleet box
        s = sorted(per_key) or [0]
        shown = "; ".join(f"'{r[1]}' {r[2][1] if r[2] else '?'} of {r[2][2] if r[2] else '?'}" for r in finals)
        read_us = read.rsplit(" in ", 1)[1] if read else "?"
        low_us = lowered.rsplit(" in ", 1)[1] if lowered else "?"
        check(f"B-85: {len(names)} names read on the window thread in {read_us}, lowered on the worker in {low_us}; "
              f"worker match per key median {statistics.median(s)} us, max {s[-1]} us over {len(per_key)} keys; "
              f"the window thread's longest palette frame per opening {longest} us; {shown}",
              len(finals) == len(queries) and all(r[2] for r in finals))
    finally:
        for b in started:
            b.stop()


def start_bench(rig, drv):
    """T-439 (the media library organizer's bench of 2026-12-14): blik's start to its window's map, the time its run on testpc
    put at 360 ms against mpv's 130. START_RUNS (9) opens of one picture with a socket, each on a fresh HOME, timed
    from the spawn: sway's `new` window event (a subscription opened before the spawn) and blik's own --verbose
    stamps, split into spawn to main() (exec and the dynamic loader: first-paint's unix_ms less its mono_ms), main()
    to the toolkit's start (`t_run_native`: config, file list), the toolkit's start to App::new (`t_app_new`: the
    window, the GPU, egui), App::new to the first frame with the picture (`first-paint`). mpv on the same picture
    the same way, when it is installed. Then the organizer's own start replayed (a socket, no file, its flags, its
    22 setup commands each awaited, as its client sends them), each reply timed. Medians and every run printed, and
    in the checks' lines: a passing suite's output stays on a fleet box."""
    import threading  # noqa: PLC0415

    pics = SCRATCH / "rig" / "start-pics"
    if pics.exists():
        rig.scratch_rmtree(pics)
    make_pictures(pics)
    pic = sorted(pics.iterdir())[0]
    runs = int(os.environ.get("START_RUNS", "9"))

    def subscribe():
        """sway's window events on its IPC socket (i3's protocol: `i3-ipc`, a little-endian length and type, JSON),
        each `new` window's pid with the monotonic time its event arrived. Live once sway answered the subscribe
        (swaymsg's monitor mode prints no answer, so it cannot say when it listens)."""
        import socket  # noqa: PLC0415
        import struct  # noqa: PLC0415

        sock = socket.socket(socket.AF_UNIX)
        sock.settimeout(5)
        sock.connect(drv["SWAYSOCK"])

        def read_exact(n):
            buf = b""
            while len(buf) < n:
                part = sock.recv(n - len(buf))
                if not part:
                    raise OSError("sway closed its IPC socket")
                buf += part
            return buf

        def message():
            head = read_exact(14)
            if head[:6] != b"i3-ipc":
                raise OSError(f"not an i3-ipc message: {head[:6]!r}")
            n, kind = struct.unpack("<II", head[6:])
            return kind, json.loads(read_exact(n))

        payload = b'["window"]'
        sock.sendall(b"i3-ipc" + struct.pack("<II", len(payload), 2) + payload)  # 2: SUBSCRIBE
        _, reply = message()
        if reply.get("success") is not True:
            sock.close()
            raise RuntimeError(f"start bench: sway refused the window subscription: {reply}")
        sock.settimeout(None)
        maps = {}

        def pump():
            while True:
                try:
                    _, msg = message()
                except (OSError, ValueError):
                    return
                t = time.monotonic()
                if msg.get("change") == "new":
                    maps.setdefault(msg.get("container", {}).get("pid"), t)
        threading.Thread(target=pump, daemon=True).start()
        return sock, maps

    def one(argv, env):
        ev, maps = subscribe()
        try:
            t0, u0 = time.monotonic(), time.time() * 1000
            proc = subprocess.Popen(argv, env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
                                    start_new_session=True)
            ct.launch_ledger.started(proc.pid, Path(argv[0]).name)
            out = []
            threading.Thread(target=lambda: [out.append(x.rstrip("\n")) for x in proc.stdout], daemon=True).start()
            mapped = wait_for(lambda: proc.pid in maps, 10)
            painted = "--verbose" not in argv or wait_for(lambda: any(x.startswith("blik: first-paint ") for x in out), 10)
            row = {"map": (maps[proc.pid] - t0) * 1000 if mapped else None, "painted": bool(painted)}
            for x in out:
                if m := re.match(r"blik: (t_run_native|t_app_new)=(\d+)$", x):
                    row[m[1]] = float(m[2])
                elif x.startswith("blik: first-paint "):
                    kv = dict(f.split("=", 1) for f in x.split()[2:] if "=" in f)
                    row["first_paint"] = float(kv["mono_ms"])
                    row["to_main"] = float(kv["unix_ms"]) - float(kv["mono_ms"]) - u0
            return row
        finally:
            if proc.poll() is None:
                proc.terminate()  # its own pid, recorded at the spawn
                try:
                    proc.wait(3)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
            ev.shutdown(2)  # SHUT_RDWR: the pump thread's recv returns empty and the thread ends
            ev.close()

    # The organizer's own start of a viewer (its internal/mpv: spawner, launch, dialWait, then its setup), replayed:
    # a socket and no file, its flags, then every setup command sent alone and its reply awaited before the next,
    # as its client does: observe_property x5 (blik-collage a sixth on blik), keybind x14 (its picture keys on
    # blik), loadlist, set_property playlist-pos. Its play request answers after the last reply.
    keys = ["1", "2", "3", "4", "5", "c", "j", "k", "Tab", "a", "n", "Alt+w", "F8", "Shift+ENTER"]

    def setup_commands(collage):
        cmds = [["observe_property", i, p] for i, p in ((1, "time-pos"), (2, "playlist-pos"), (4, "focused"),
                                                        (5, "pause"), (7, "duration"))]
        if collage:
            cmds.append(["observe_property", 6, "blik-collage"])
        cmds += [["keybind", k, f"script-message organizer key {n}"] for n, k in enumerate(keys)]
        return cmds

    class Sync:
        """One client as the organizer's: a command, then its reply read (events skipped), then the next; a blocking
        read, so each reply is timed as it comes."""

        def __init__(self, path):
            import socket  # noqa: PLC0415

            def connect():
                c = socket.socket(socket.AF_UNIX)
                try:
                    c.connect(str(path))
                    return c
                except OSError:
                    c.close()
                    return None
            self.s = wait_for(connect, 10, 0.001)
            if self.s is None:
                raise RuntimeError(f"start bench: no connection to {path.name}")
            self.s.settimeout(5)
            self.buf, self.rid = b"", 0

        def cmd(self, *args):
            self.rid += 1
            self.s.sendall(json.dumps({"command": list(args), "request_id": self.rid}).encode() + b"\n")
            while True:
                while b"\n" in self.buf:
                    line, self.buf = self.buf.split(b"\n", 1)
                    try:
                        msg = json.loads(line)
                    except ValueError:
                        continue
                    if msg.get("request_id") == self.rid:
                        return msg
                try:
                    chunk = self.s.recv(65536)
                except OSError:
                    return {"error": "no reply"}
                if not chunk:
                    return {"error": "closed"}
                self.buf += chunk

        def burst(self, cmds, t0):
            """Every command in one write, then each reply's time (ms after t0) in request order; None for one
            that never came."""
            first = self.rid + 1
            self.s.sendall(b"".join(json.dumps({"command": c, "request_id": first + i}).encode() + b"\n"
                                      for i, c in enumerate(cmds)))
            self.rid += len(cmds)
            got = {}
            while len(got) < len(cmds):
                while b"\n" in self.buf:
                    line, self.buf = self.buf.split(b"\n", 1)
                    try:
                        msg = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(msg.get("request_id"), int) and first <= msg["request_id"] <= self.rid:
                        got[msg["request_id"]] = ((time.monotonic() - t0) * 1000, msg)
                if len(got) == len(cmds):
                    break
                try:
                    chunk = self.s.recv(65536)
                except OSError:
                    break
                if not chunk:
                    break
                self.buf += chunk
            return [got.get(first + i, (None, {"error": "no reply"})) for i in range(len(cmds))]

        def close(self):
            self.s.close()

    def replay(argv, env, sock, collage, burst=False):
        listing = Path(env["XDG_RUNTIME_DIR"]) / "start-list.m3u"
        listing.write_text("".join(f"{p}\n" for p in sorted(pics.iterdir())))
        cmds = setup_commands(collage) + [["loadlist", str(listing), "replace"], ["set_property", "playlist-pos", 0]]
        ev, maps = subscribe()
        ipc = proc = None
        try:
            t0 = time.monotonic()
            proc = subprocess.Popen(argv, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                    start_new_session=True)
            ct.launch_ledger.started(proc.pid, Path(argv[0]).name)
            row = {"sock": None, "replies": [], "done": None, "map": None, "errors": 0}
            if not wait_for(lambda: sock.exists(), 10, 0.001):
                return row
            row["sock"] = (time.monotonic() - t0) * 1000
            ipc = Sync(sock)
            if burst:
                got = ipc.burst(cmds, t0)
                row["replies"] = [at for at, _ in got if at is not None]  # a missing reply leaves done unset
                row["errors"] = sum(r.get("error") not in ("success", None) for _, r in got)
                row["done"] = max(row["replies"]) if len(row["replies"]) == len(cmds) else None
            else:
                for c in cmds:
                    r = ipc.cmd(*c)
                    row["replies"].append((time.monotonic() - t0) * 1000)
                    row["errors"] += r.get("error") not in ("success", None)
                row["done"] = row["replies"][-1]
            if wait_for(lambda: proc.pid in maps, 10):
                row["map"] = (maps[proc.pid] - t0) * 1000
            return row
        finally:
            if ipc:
                ipc.close()
            if proc and proc.poll() is None:
                proc.terminate()  # its own pid, recorded at the spawn
                try:
                    proc.wait(3)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
            ev.shutdown(2)
            ev.close()

    def med(rows, k):
        v = [r[k] for r in rows if r.get(k) is not None]
        return statistics.median(v) if v else None

    blik_rows = []
    for n in range(runs):
        env = rig.env_for("blik-start", fresh=True)
        sock = Path(env["XDG_RUNTIME_DIR"]) / "start.sock"
        blik_rows.append(one([str(BLIK), "--verbose", f"--input-ipc-server={sock}", str(pic)], env))
    mpv_rows = []
    mpv = shutil.which("mpv")
    if mpv:
        for n in range(runs):
            env = rig.env_for("mpv-start", fresh=True)
            sock = Path(env["XDG_RUNTIME_DIR"]) / "start-mpv.sock"
            mpv_rows.append(one([mpv, "--no-config", "--terminal=no", f"--input-ipc-server={sock}", str(pic)], env))
    for who, rows in (("blik", blik_rows), ("mpv", mpv_rows)):
        for n, r in enumerate(rows):
            print(f"start {who} run {n + 1}: " + " ".join(f"{k}={v:.1f}" if isinstance(v, float) else f"{k}={v}"
                                                         for k, v in r.items()), flush=True)
    m = {k: med(blik_rows, k) for k in ("to_main", "t_run_native", "t_app_new", "first_paint", "map")}

    def f(v):
        return "?" if v is None else f"{v:.1f}"

    parts = (f"spawn to main() {f(m['to_main'])}, main() to the toolkit {f(m['t_run_native'])}, the toolkit to "
             f"App::new {f(None if m['t_app_new'] is None or m['t_run_native'] is None else m['t_app_new'] - m['t_run_native'])}, "
             f"App::new to the first paint {f(None if m['first_paint'] is None or m['t_app_new'] is None else m['first_paint'] - m['t_app_new'])}")
    summary = (f"start to map, medians of {runs}: blik {f(m['map'])} ms ({parts}; first paint at {f(m['first_paint'])} "
               f"after main()); mpv {f(med(mpv_rows, 'map')) if mpv_rows else 'not installed'} ms")
    print(summary, flush=True)
    # the numbers in the check's own line too: a passing suite's output stays on a fleet box (as palette_bench)
    spread = (f"blik map min {f(min((r['map'] for r in blik_rows if r['map'] is not None), default=None))} max "
              f"{f(max((r['map'] for r in blik_rows if r['map'] is not None), default=None))} ms")
    check(f"start bench: every one of {runs} blik runs mapped and painted"
          + (", every mpv run mapped" if mpv else "") + f"; {summary}; {spread}",
          all(r["map"] is not None and r["painted"] for r in blik_rows) and all(r["map"] is not None for r in mpv_rows),
          [r for r in blik_rows + mpv_rows if r["map"] is None or not r["painted"]][:3])

    # the organizer's start replayed, blik with the flags it passes a blik of 0.6.133's features
    # each viewer twice: the commands one at a time (the organizer's way), then all in one write (a burst)
    rep = {"blik": [], "mpv": [], "blik burst": [], "mpv burst": []}
    for burst in (False, True):
        for n in range(runs):
            env = rig.env_for("blik-replay", fresh=True)
            rt = Path(env["XDG_RUNTIME_DIR"])
            rep["blik burst" if burst else "blik"].append(replay(
                [str(BLIK), f"--input-ipc-server={rt / 'replay.sock'}", "--image-display-duration=inf", "--keys=mpv",
                 f"--log-file={rt / 'replay-mpv.log'}"], env, rt / "replay.sock", True, burst))
        if mpv:
            for n in range(runs):
                env = rig.env_for("mpv-replay", fresh=True)
                rt = Path(env["XDG_RUNTIME_DIR"])
                rep["mpv burst" if burst else "mpv"].append(replay(
                    [mpv, "--no-config", "--terminal=no", "--idle=yes", f"--input-ipc-server={rt / 'replay-mpv.sock'}"],
                    env, rt / "replay-mpv.sock", False, burst))
    lines = []
    for who, rows in rep.items():
        if not rows:
            continue
        for n, r in enumerate(rows):
            gaps = [b - a for a, b in zip([r["sock"] or 0] + r["replies"], r["replies"])]
            print(f"replay {who} run {n + 1}: sock={f(r['sock'])} first reply={f(r['replies'][0] if r['replies'] else None)} "
                  f"done={f(r['done'])} map={f(r['map'])} errors={r['errors']} per command "
                  f"{' '.join(f'{g:.1f}' for g in gaps)}", flush=True)
        per = [b - a for r in rows if r["replies"] for a, b in zip(r["replies"], r["replies"][1:])]
        # each command's own gap (from the reply before it; the first's from the connection), median over the runs
        full = [r for r in rows if len(r["replies"]) == len(rows[0]["replies"]) and r["sock"] is not None]
        each = [statistics.median(r["replies"][i] - (r["replies"][i - 1] if i else r["sock"]) for r in full)
                for i in range(len(rows[0]["replies"]))] if full else []
        lines.append(f"{who}: socket at {f(med(rows, 'sock'))}, {len(rows[0]['replies'])} commands answered at "
                     f"{f(med(rows, 'done'))}, map at {f(med(rows, 'map'))} ms, a command's reply after the last "
                     f"median {f(statistics.median(per) if per else None)} max {f(max(per, default=None))} ms, "
                     f"refused {sum(r['errors'] for r in rows)}, each command's gap "
                     + " ".join(f"{g:.1f}" for g in each))
    replayed = "the organizer's start replayed, medians of " + str(runs) + ": " + "; ".join(lines)
    print(replayed, flush=True)
    check(f"start bench: every replay answered its commands and mapped; {replayed}",
          all(r["done"] is not None and r["map"] is not None for rows in rep.values() for r in rows),
          [r for rows in rep.values() for r in rows if r["done"] is None or r["map"] is None][:2])


def palette_files_again(b, kb, drv, query):
    """one more query in the running blik (the bench's)"""
    n0 = len(b.out)
    if not blik_focused(drv):
        raise RuntimeError("blik is not focused - : not sent")
    kb.tap("shift+semicolon")
    wait_for(lambda: any(line.startswith("blik: palette opens") for line in b.out[n0:]))
    results = []
    got = None
    for i, ch in enumerate(query):
        if not blik_focused(drv):
            raise RuntimeError(f"blik is not focused - {ch} not sent")
        kb.tap({" ": "space", "_": "shift+minus", "-": "minus"}.get(ch, ch))
        typed = query[:i + 1]
        got = wait_for(lambda: next((m.groups() for line in b.out[n0:] if (m := FILES_RE.match(line))
                                     and m.group(1) == typed), None), 10)
        if got:
            results.append(got)
    results.append(("final", query, got))
    return b, results


def main():
    ct.launch_ledger.part("chrome")
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: run `cargo build --release` first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    import bench_kit  # noqa: PLC0415
    bench_kit.require("0.4")  # vkbd.VirtualPointer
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
    ct.launch_ledger.report("chrome")
    print(f"\n{len(results) - len(failed)}/{len(results)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
