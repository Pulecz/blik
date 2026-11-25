#!/usr/bin/env python
"""T-065 acceptance test: blik's collage, its slideshow and the progress bar (D-133, D-138, D-141).

Runs blik (target/release/blik) in bench_kit's private headless sway - its own Wayland socket on
the GPU, never the owner's screen - presses keys through the kit's virtual keyboard and reads the
window back with grim, probing pixels at the cell rectangles blik prints under --verbose:

  python -I scripts/collage-test.py            (or: just collage-test)

Checks (T-065's done-when): `w` opens; each of the four layouts shows every cell's picture at its
rectangle; the cursor moves with l / j / k (playlist-pos follows); + / - change the count; space /
backspace turn the page; Enter shows the cursor's picture full size and back; Delete is refused in the
collage; the slideshow turns pages (the cursor on the page's first picture) and `r` makes it roll one
cell at a time; the progress bar grows, stands still under `p` and resumes from there; `[` / `]` step
the interval; shuffle visits every picture once a round; a fade frame is a blend of two pictures; no bar
at `inf` or with `slideshow_progress = "never"`; the CPU of a slideshow with and without the bar; an
image set file (SET.toml) opens its list; `--selftest-collage` stays inside cache_mb; Esc closes.
blik's own IPC socket answers which picture is current and guards focus before every key. Prints PASS
/ FAIL per check and exits non-zero on any FAIL.

Every blik is started here and stopped by its recorded pid; the rig stops what it started.
"""
import importlib.util
import os
import re
import subprocess
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True  # importing compare-test's helpers leaves no __pycache__ in scripts/
_spec = importlib.util.spec_from_file_location("compare_test", Path(__file__).with_name("compare-test.py"))
ct = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ct)
check, wait_for, Blik, Ipc, Screen, near = ct.check, ct.wait_for, ct.Blik, ct.Ipc, ct.Screen, ct.near
suite_waits = ct.suite_waits
from suite_waits import grab_until, hold, key_done  # noqa: E402 (compare-test put scripts/ on the path)

ROOT, KIT, BLIK = ct.ROOT, ct.KIT, ct.BLIK
sys.path.insert(0, str(ROOT / "bench"))
from mpv_ipc import Ipc as EventIpc  # noqa: E402 - a second client that records the events (T-158)
SCRATCH = ROOT / "bench" / "scratch" / "collage"
ct.SCRATCH = SCRATCH  # Screen writes its shots here
# D-314 (T-276): installed-test runs the suites side by side with SUITE_TIMED=skip, then the timing checks
# alone with SUITE_TIMED=only: here the CPU of a slideshow with the bar
TIMED = os.environ.get("SUITE_TIMED", "all")

COLOURS = [(220, 40, 40), (40, 200, 40), (40, 40, 220), (220, 220, 40), (40, 220, 220), (220, 40, 220),
           (240, 140, 20), (120, 60, 200), (20, 120, 60), (200, 120, 160), (100, 100, 100),
           (160, 200, 100), (60, 140, 240), (140, 70, 30)]
SIZES = [(600, 400), (400, 600), (800, 400), (500, 500), (640, 360), (450, 600)]
BAR = (255, 255, 255)
LINE = re.compile(r"blik: collage (\w+) (\d+) cells cursor (\d+): (.*)")


def make_pictures(d):
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    d.mkdir(parents=True, exist_ok=True)
    for i, rgb in enumerate(COLOURS):
        Image.new("RGB", SIZES[i % len(SIZES)], rgb).save(d / f"{i + 1:02}.png")


def layout_line(b, since=0):
    """The newest `blik: collage <layout> <n> cells cursor <i>: x,y,w,h ...` line after `since`."""
    for line in reversed(b.out[since:]):
        m = LINE.match(line)
        if m:
            rects = [tuple(float(v) for v in r.split(",")) for r in m.group(4).split()]
            return m.group(1), int(m.group(2)), int(m.group(3)), rects
    return None


def cell_colours(screen, rects):
    screen.grab()
    return [screen.at(screen.x + x + w / 2, screen.y + y + h / 2) for x, y, w, h in rects]


def shows(screen, rects, first):
    """Every cell shows its picture: cell i is picture first + i."""
    seen = cell_colours(screen, rects)
    return all(near(c, COLOURS[first + i]) for i, c in enumerate(seen)), seen


def bar_length(screen):
    """Pixels of the progress bar's colour along the window's bottom row (the bar is 6 px here)."""
    y = screen.y + screen.h - 3
    return sum(near(screen.img.getpixel((x, y)), BAR, 30) for x in range(screen.x, screen.x + screen.w))


def cpu_ticks(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(fields[11]) + int(fields[12])  # utime + stime


def two_pictures(rig):
    """The fade's and the bar's folder: a red and a blue picture."""
    from PIL import Image  # noqa: PLC0415
    two = SCRATCH / "rig" / "two"
    if two.exists():
        rig.scratch_rmtree(two)
    two.mkdir(parents=True)
    Image.new("RGB", (600, 400), (230, 30, 30)).save(two / "a.png")
    Image.new("RGB", (600, 400), (30, 30, 230)).save(two / "b.png")
    return two


def bar_cpu(env, rt, two, kb, started, never_pct):
    """The CPU of a slideshow with the bar (no fade), against the fade run's without it when measured (a
    timing bar: alone after the parallel phase, D-314)."""
    bar = SCRATCH / "bar.toml"
    bar.write_text('[view]\nslideshow_secs = 1\nslideshow_progress = "always"\n')
    sock3 = rt / "blik-bar.sock"
    g = Blik(env, f"--input-ipc-server={sock3}", "--config", str(bar), str(two))
    started.append(g)
    ipc3 = Ipc(sock3)
    wait_for(lambda: ipc3.get("focused") is True)
    if ipc3.get("focused") is not True:
        raise RuntimeError("bar window not focused - no key sent")
    n0 = len(g.out)
    kb.tap("s")
    key_done(g, n0, 1.5)  # the slideshow started
    t0 = (cpu_ticks(g.proc.pid), time.monotonic())
    hold(4.0, "measured: the CPU share over 4 s of the slideshow")
    bar_pct = (cpu_ticks(g.proc.pid) - t0[0]) / os.sysconf("SC_CLK_TCK") / (time.monotonic() - t0[1]) * 100
    without = f"{never_pct:.1f} %" if never_pct is not None else "not measured alone"
    check(f"CPU of a slideshow: {bar_pct:.1f} % with the bar, {without} without (fade on)",
          bar_pct < 25.0, f"{bar_pct:.1f} %")
    ipc3.s.sendall(b'{"command":["quit"],"request_id":903}\n')
    wait_for(lambda: g.proc.poll() is not None, 5.0)


def timed_only(rig, kb):
    """SUITE_TIMED=only (D-314): the slideshow's CPU with the bar, alone."""
    env = rig.env_for("blik-collage", fresh=True)
    rt = Path(env["XDG_RUNTIME_DIR"])
    started = []
    try:
        bar_cpu(env, rt, two_pictures(rig), kb, started, None)
    finally:
        for p in started:
            p.stop()


def run(rig, kb):
    env = rig.env_for("blik-collage", fresh=True)
    drv = rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    pics = SCRATCH / "rig" / "pics"  # inside the rig's marked scratch, so it may remove it
    if pics.exists():
        rig.scratch_rmtree(pics)
    make_pictures(pics)
    cfg = SCRATCH / "collage.toml"
    cfg.write_text('[view]\nslideshow_secs = 2\nslideshow_progress_px = 6\n'
                   'slideshow_progress_color = "255,255,255"\n[collage]\ncount = 6\n')
    sock = rt / "blik-collage.sock"
    b = Blik(env, f"--input-ipc-server={sock}", "--config", str(cfg), str(pics))
    started = [b]
    try:
        ipc = Ipc(sock)
        pos = lambda: ipc.get("playlist-pos")  # noqa: E731
        check("blik opens the folder at 01", wait_for(lambda: pos() == 0 and ipc.get("playlist-count") == 14))
        if not check("focus guard before keys", wait_for(lambda: ipc.get("focused") is True)):
            raise RuntimeError("blik is not focused - no key sent")
        screen = Screen(drv)
        # T-158: a second client observes blik-collage, the playlist indexes on screen
        obs = EventIpc(sock)
        obs.cmd("observe_property", 9, "blik-collage")

        def seen():
            with obs.lock:
                return [e.get("data") for e in obs.events if e.get("name") == "blik-collage"]

        def on_screen(want, label):
            got = wait_for(lambda: seen() and seen()[-1] == want, 4.0)
            check(f"blik-collage {label}: an event {want}, get_property the same",
                  got and ipc.get("blik-collage") == want, f"events {seen()[-3:]}")

        on_screen([], "before the collage")

        def key(k):
            if ipc.get("focused") is not True:
                raise RuntimeError(f"focus lost before {k}")
            kb.tap(k)

        # ---- open, the four layouts ----
        key("w")
        check("w: collage on", wait_for(lambda: "blik: collage on" in b.out))
        for want in ("justified", "grid", "masonry", "featured"):
            if want != "justified":
                key("v")
            got = wait_for(lambda w=want: (lambda l: l if l and l[0] == w else None)(layout_line(b)))
            if not check(f"{want}: six cells laid out", got and got[1] == 6, str(got)):
                continue
            ok = wait_for(lambda g=got: shows(screen, g[3], 0)[0], 4.0, step=0.1)
            check(f"{want}: every cell shows its picture", ok, str(shows(screen, got[3], 0)[1]))
        key("v")
        wait_for(lambda: (layout_line(b) or ("",))[0] == "justified")
        on_screen(list(range(6)), "with the collage open")

        # ---- the cursor, the count, pages, full size ----
        key("l")
        check("l: the cursor moves to the next picture (playlist-pos 1)", wait_for(lambda: pos() == 1))
        key("j")
        check("j: the cursor moves a row down", wait_for(lambda: pos() not in (None, 1)), str(pos()))
        key("k")
        check("k: and back up", wait_for(lambda: pos() == 1), str(pos()))
        key("equal")
        check("+: seven a page", wait_for(lambda: (layout_line(b) or (0, 0))[1] == 7))
        on_screen(list(range(7)), "after +")
        key("minus")
        check("-: six a page", wait_for(lambda: (layout_line(b) or (0, 0))[1] == 6))
        on_screen(list(range(6)), "after -")
        key("space")
        check("space: the next page (the cursor on picture 7)", wait_for(lambda: pos() == 6), str(pos()))
        got = wait_for(lambda: (lambda l: l if l and l[2] == 0 and l[1] == 6 else None)(layout_line(b)))
        ok = got and wait_for(lambda: shows(screen, got[3], 6)[0], 4.0, step=0.1)
        check("space: the page shows pictures 7-12", ok, str(got and shows(screen, got[3], 6)[1]))
        on_screen(list(range(6, 12)), "after a page turn")
        key("BackSpace")
        check("backspace: the previous page", wait_for(lambda: pos() == 0), str(pos()))
        on_screen(list(range(6)), "after the page back")
        key("Return")
        check("Enter: the cursor's picture full size", wait_for(lambda: "blik: collage full size" in b.out))
        on_screen([], "with a cell full size")

        def centre_is(rgb):
            screen.grab()
            return near(screen.at(screen.x + screen.w / 2, screen.y + screen.h / 2), rgb)
        check("full size: the picture fills the window centre", wait_for(lambda: centre_is(COLOURS[0]), 4.0, 0.1))
        key("Return")
        check("Enter again: back to the page", wait_for(lambda: "blik: collage page" in b.out))
        on_screen(list(range(6)), "back on the page")
        n_quiet = len(seen())
        hold(1.0, "measured: 1 s in which no blik-collage event may come")
        check("blik-collage: no event while nothing changes (1 s)", len(seen()) == n_quiet, seen()[n_quiet:])
        trash_before = ct.trashed(env["HOME"])
        n0 = len(b.out)
        key("Delete")
        key_done(b, n0, 1.5)
        hold(0.5, "measured: 0.5 s after Delete in which no trash may happen (the trash runs on a worker, D-107)")
        check("Delete is refused in the collage (nothing in the trash, 14 pictures)",
              ct.trashed(env["HOME"]) == trash_before and ipc.get("playlist-count") == 14)

        # ---- the slideshow: pages ----
        n_steps = lambda: b.out.count("blik: collage slideshow step")  # noqa: E731
        key("s")
        check("s: a page turns after the interval", wait_for(lambda: n_steps() >= 1, 5.0))
        check("pages: the cursor on the new page's first picture (7)", wait_for(lambda: pos() == 6), str(pos()))
        got = wait_for(lambda: (lambda l: l if l and l[2] == 0 else None)(layout_line(b)))
        ok = got and wait_for(lambda: shows(screen, got[3], 6)[0], 4.0, step=0.1)
        check("pages: the new page shows pictures 7-12", ok)

        # ---- the progress bar: grows, stands still under p, resumes from there ----
        def grab_len():
            screen.grab()
            return bar_length(screen)
        # the two grabs fall inside one picture's time: a step between them (under the other suites' load
        # the first grab came late in a picture, 3438 then 1429 on testpc, T-241) takes a new pair on the
        # next picture, at most three pairs. T-315: the step's log line comes before the frame that resets
        # the bar, so a grab right after it can still show the old picture's full bar (3430 then 1403 on
        # testpc with no step between): the first grab waits for the new picture's bar, under half the
        # width (2 s a picture: 1.2 s of grabs covers the first 60 %)
        for _ in range(3):
            steps = n_steps()
            wait_for(lambda: n_steps() > steps, 5.0)
            s0 = n_steps()
            a1 = grab_until(grab_len, lambda n: 0 < n < 0.5 * screen.w, 1.2)  # the new picture's bar drawn
            hold(0.6, "measured: two grabs 0.6 s apart, the bar must grow between them")
            a2 = grab_len()
            if n_steps() == s0:
                break
        check("the bar grows over the picture's time", n_steps() == s0 and 0 < a1 < a2,
              f"{a1} then {a2}" + ("" if n_steps() == s0 else ", a step between the grabs in each of 3 pairs"))
        mid = wait_for(lambda: (lambda n: n if 0.45 * screen.w <= n <= 0.75 * screen.w else None)(grab_len()), 3.0, 0.05)
        key("p")
        wait_for(lambda: ipc.get("pause") is True, 0.9)
        p1 = grab_len()
        hold(0.8, "measured: two grabs 0.8 s apart while paused, the bar must stand still")
        p2 = grab_len()
        check("p: the bar stands still while paused", mid and abs(p1 - p2) <= 3, f"{p1} then {p2}")
        check("p: a controller sees pause = true", ipc.get("pause") is True)
        key("p")
        wait_for(lambda: ipc.get("pause") is False, 0.75)
        r1 = grab_len()
        check("p again: the bar continues from where it stood (not from 0)", r1 >= p2 - 3, f"{p2} then {r1}")

        # ---- [ / ] ----
        key("bracketleft")
        check("[: the interval 0.5 s longer", wait_for(lambda: "blik: slideshow_secs=2.5" in b.out))
        key("bracketright")
        check("]: and back", wait_for(lambda: b.out.count("blik: slideshow_secs=2.0") >= 1))

        # ---- rolling: one cell at a time ----
        key("r")
        steps = n_steps()
        wait_for(lambda: n_steps() > steps, 5.0)
        # the step's cell drawn: two grabs of the cells alike (the old fixed 0.5 s x 3 the timeout)
        l1 = layout_line(b)
        c1 = suite_waits.settled(lambda: cell_colours(screen, l1[3]), lambda x, y: x == y, 1.5)
        steps = n_steps()
        check("rolling: a step comes", wait_for(lambda: n_steps() > steps, 5.0))
        l2 = layout_line(b)
        c2 = suite_waits.settled(lambda: cell_colours(screen, l2[3]), lambda x, y: x == y, 1.5)

        def ids(cs):
            return sorted(next((i for i, k in enumerate(COLOURS) if near(c, k)), -1) for c in cs)
        s1, s2 = ids(c1), ids(c2)
        changed = len(set(s1) - set(s2))
        check("rolling: exactly one cell changed its picture", changed == 1 and len(s2) == 6, f"{s1} -> {s2}")
        n0 = len(b.out)
        key("s")
        key_done(b, n0, 0.9)  # s's frame ran: the slideshow stopped
        ev = seen()
        rolled = next(((a, c) for a, c in zip(ev, ev[1:]) if a and c and len(a) == len(c) == 6
                       and sum(x != y for x, y in zip(a, c)) == 1), None)
        check("blik-collage: a rolling step sends the indexes with one cell replaced in place",
              rolled is not None, ev[-4:])
        key("Escape")
        check("Esc: collage off", wait_for(lambda: "blik: collage off" in b.out))
        on_screen([], "after Esc")
        ev = seen()
        check("blik-collage: every event differs from the one before (none without a change)",
              all(a != c for a, c in zip(ev, ev[1:])), len(ev))
        obs.close()

        # ---- shuffle (single view): each picture once a round ----
        key("shift+s")
        for _ in range(3):
            key("bracketright")
        check("] x3: 0.5 s a picture", wait_for(lambda: "blik: slideshow_secs=0.5" in b.out))
        key("s")
        seq = [pos()]

        def record():
            p = pos()
            if p is not None and p != seq[-1]:
                seq.append(p)
            return len(seq) >= 14

        wait_for(record, 9.0, 0.03)  # each new position kept, until a round of 14
        check("shuffle: the first round shows each of the 14 pictures once",
              len(seq) == 14 and len(set(seq)) == 14, str(seq))
        check("shuffle: not the list order", seq != sorted(seq), str(seq))
        key("s")

        # ---- inf: no slideshow, no bar ----
        n0 = len(b.out)
        key("s")
        key_done(b, n0, 1.2)
        ipc.s.sendall(b'{"command":["set_property","image-display-duration","inf"],"request_id":900}\n')
        check("image-display-duration inf: no bar", grab_until(grab_len, lambda n: n == 0, 1.5) == 0)
        ipc.s.sendall(b'{"command":["quit"],"request_id":901}\n')
        check("quit: blik exits", wait_for(lambda: b.proc.poll() is not None, 5.0))

        # ---- the fade, `never`, an image set ----
        fade = SCRATCH / "fade.toml"
        fade.write_text('[view]\nslideshow_secs = 1\nslideshow_transition = "fade"\nslideshow_fade_ms = 1500\n'
                        'slideshow_progress = "never"\n')
        two = two_pictures(rig)
        sock2 = rt / "blik-fade.sock"
        f = Blik(env, f"--input-ipc-server={sock2}", "--config", str(fade), str(two))
        started.append(f)
        ipc2 = Ipc(sock2)
        wait_for(lambda: ipc2.get("focused") is True)
        screen2 = Screen(drv)
        if ipc2.get("focused") is not True:
            raise RuntimeError("fade window not focused - no key sent")
        kb.tap("s")
        check("fade: the slideshow moves on", wait_for(lambda: ipc2.get("playlist-pos") == 1, 4.0))
        hold(0.5, "measured: 0.5 s into the 1.5 s fade, its middle third")
        screen2.grab()
        c = screen2.at(screen2.x + screen2.w / 2, screen2.y + screen2.h / 2)
        check("fade: half way, the centre is a blend of red and blue", c[0] > 60 and c[2] > 60, str(c))
        check('slideshow_progress = "never": no bar while the slideshow runs', bar_length(screen2) == 0)
        never_pct = None
        if TIMED != "skip":  # D-314: the CPU shares are timing; the parallel phase leaves them out
            cpu_never = (cpu_ticks(f.proc.pid), time.monotonic())
            hold(4.0, "measured: the CPU share over 4 s of the slideshow")
            never_pct = (cpu_ticks(f.proc.pid) - cpu_never[0]) / os.sysconf("SC_CLK_TCK") / (time.monotonic() - cpu_never[1]) * 100
        ipc2.s.sendall(b'{"command":["quit"],"request_id":902}\n')
        wait_for(lambda: f.proc.poll() is not None, 5.0)
        if TIMED != "skip":
            bar_cpu(env, rt, two, kb, started, never_pct)

        # an image set file: its list, in its order
        st = SCRATCH / "rig" / "pics" / "SET.toml"
        st.write_text('files = ["03.png", "01.png", "02.png"]\n')
        sock4 = rt / "blik-set.sock"
        h = Blik(env, f"--input-ipc-server={sock4}", str(st))
        started.append(h)
        ipc4 = Ipc(sock4)
        check("SET.toml: its three pictures, in its order",
              wait_for(lambda: ipc4.get("playlist-count") == 3 and str(ipc4.get("path") or "").endswith("03.png")))
        ipc4.s.sendall(b'{"command":["quit"],"request_id":904}\n')
        wait_for(lambda: h.proc.poll() is not None, 5.0)
        st.unlink()

        # --selftest-collage: two pages decoded at cell size inside cache_mb
        r = subprocess.run([str(BLIK), "--selftest-collage", str(pics), "6"], env=env, capture_output=True,
                           text=True, timeout=120)
        last = (r.stdout.strip().splitlines() or [""])[-1]
        check("--selftest-collage: inside cache_mb", r.returncode == 0 and "(inside)" in last, last)
    finally:
        for p in started:
            p.stop()
        errors = [line for p in started for line in p.err if "panicked" in line]
        check("no panic on stderr", not errors, "; ".join(errors))


def bar_look_case(rig):
    """D-369 (T-370, DESIGN 41): the slideshow bar in uosc's look on a picture, with no colour set: a white fill
    from the left over a dark track one pixel taller, the grey background right above the track. A grey
    `[colors] background` and grey pictures, so the bottom edge is grey wherever the picture letterboxes; the
    slideshow runs by `--image-display-duration` (no key); a grab while the fill is between a quarter and four
    fifths of the width. Alone after `run`, so blik's window has the whole output."""
    from PIL import Image
    env = rig.env_for("blik-collage", fresh=True)
    drv = rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    d = SCRATCH / "rig" / "greybar"
    if d.exists():
        rig.scratch_rmtree(d)
    d.mkdir(parents=True)
    for n in ("g1.png", "g2.png"):
        Image.new("RGB", (800, 600), (128, 128, 128)).save(d / n)
    cfg = SCRATCH / "greybar.toml"
    cfg.write_text('[colors]\nbackground = "#808080"\n')
    sock = rt / "blik-greybar.sock"
    g = Blik(env, f"--input-ipc-server={sock}", "--config", str(cfg), "--image-display-duration=4", str(d / "g1.png"))
    try:
        if not check("bar look: first paint", wait_for(lambda: any(x.startswith("blik: first-paint") for x in g.out), 15)):
            return
        screen = Screen(drv)
        dark = lambda p: max(p) <= 45  # black at 90 % over grey
        white = lambda p: min(p) >= 200
        grey = lambda p: all(abs(c - 128) <= 30 for c in p)

        def read():
            """(white run from the left, the bar's bottom row y) of the lowest row with a run of 3 px or more."""
            screen.grab()
            px = screen.img.getpixel
            for y in range(screen.y + screen.h - 1, screen.y + screen.h - 40, -1):
                n = 0
                while n < screen.w and white(px((screen.x + n, y))):
                    n += 1
                if n >= 3:
                    return n, y
            return 0, None

        got = grab_until(read, lambda r: 0.25 * screen.w <= r[0] <= 0.8 * screen.w, 6)
        run, y = got
        if y is None:
            check("bar look: the bar found at the bottom edge", False, "no white run in the bottom 40 rows")
            return
        px = screen.img.getpixel
        x0, w = screen.x, screen.w
        fill = all(white(px((x0 + c, y))) and white(px((x0 + c, y - 1))) for c in range(1, run - 2, 5))
        past = [px((x0 + c, y)) for c in range(run + 4, w - 2, 5)]
        top = [px((x0 + c, y - 2)) for c in range(1, w - 2, 5)]
        above = [px((x0 + c, y - 3)) for c in range(1, w - 2, 5)]
        share = lambda xs, f: sum(f(p) for p in xs) / max(1, len(xs))
        check("bar look: a white fill from the left over a dark track one pixel taller (no colour set, D-369)",
              fill and share(past, dark) >= 0.95 and share(top, dark) >= 0.95 and share(above, grey) >= 0.95,
              f"fill {run}/{w} white {fill}, past it dark {share(past, dark):.2f}, the row above the fill dark "
              f"{share(top, dark):.2f}, the row above the track grey {share(above, grey):.2f}")
    finally:
        g.stop()


def main():
    ct.launch_ledger.part("collage")
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if TIMED not in ("all", "skip", "only"):
        print(f"SUITE_TIMED must be all, skip or only, not {TIMED!r}", file=sys.stderr)
        return 2
    if not BLIK.exists():
        print(f"no {BLIK}: run `cargo build --release` first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-collage", SCRATCH / "rig")
    rig.up(gui=True)
    kb = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        if TIMED == "only":
            timed_only(rig, kb)
        else:
            run(rig, kb)
            bar_look_case(rig)
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, the rig still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        rig.down(quiet=True)
    failed = [n for n, ok in ct.RESULTS if not ok]
    ct.launch_ledger.report("collage")
    print(f"\n{len(ct.RESULTS) - len(failed)}/{len(ct.RESULTS)} checks PASS"
          + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
