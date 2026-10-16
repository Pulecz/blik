#!/usr/bin/env python
"""T-116 acceptance test: videos inside blik through libmpv (D-179, D-180), headless.

Runs blik in bench_kit's private headless sway with its private PipeWire (never the owner's screen or
sound), on the glow renderer, with scratch config folders. The list mixes CC0 pictures (public-camera)
and spike S22's generated clips (testsrc2 + a tone, `sh spikes/libmpv_embed/make-clips.sh`). Keys go
through the kit's virtual keyboard and the right click through its virtual pointer, each after a focus
guard; what each did is read back over blik's own mpv JSON socket, which passes a video's properties to
libmpv. A second part plays the 4K60 clips in blik and in mpv (`--vo=gpu`, the renderer libmpv uses) for
dropped frames and CPU; a third starts with `[plugins] video = false`.

BLIK=<a blik> picks the binary (default target/release/blik). usage: python -I scripts/video-test.py
"""

import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SCRATCH = ROOT / "bench" / "scratch" / "video"
CLIPS = ROOT / "bench" / "scratch" / "s22" / "clips"
PICS = ROOT / "bench" / "images" / "public-camera"
BLIK = Path(os.environ.get("BLIK", ROOT / "target" / "release" / "blik")).absolute()
RESULTS = []
PLAY_S = 12.0
TICK = os.sysconf("SC_CLK_TCK")


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(f"{'PASS' if ok else 'FAIL'}  {name}{('  -- ' + str(detail)) if detail != '' else ''}", flush=True)
    return ok


def wait_for(pred, timeout=10.0):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        v = pred()
        if v:
            return v
        time.sleep(0.02)
    return pred()


def cpu_ticks(pid):
    f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])


class Ipc:
    """An mpv JSON IPC client (blik's socket or mpv's)."""

    def __init__(self, path, timeout=15):
        end = time.monotonic() + timeout
        while True:
            try:
                self.s = socket.socket(socket.AF_UNIX)
                self.s.connect(str(path))
                break
            except OSError:
                if time.monotonic() > end:
                    raise
                time.sleep(0.05)
        self.replies = {}
        self.events = []
        self.lock = threading.Lock()
        self.rid = 0
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        buf = b""
        while True:
            try:
                chunk = self.s.recv(65536)
            except OSError:
                return
            if not chunk:
                return
            buf += chunk
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                try:
                    msg = json.loads(line)
                except ValueError:
                    continue
                if "request_id" in msg and "event" not in msg:
                    with self.lock:
                        self.replies[msg["request_id"]] = msg
                elif msg.get("event") == "property-change":
                    with self.lock:
                        self.events.append(msg)

    def cmd(self, *args, timeout=5):
        self.rid += 1
        rid = self.rid
        self.s.sendall(json.dumps({"command": list(args), "request_id": rid}).encode() + b"\n")
        return wait_for(lambda: self.replies.get(rid), timeout) or {"error": "no reply"}

    def get(self, name):
        r = self.cmd("get_property", name)
        return r.get("data") if r.get("error") == "success" else None

    def close(self):
        self.s.close()


class Proc:
    def __init__(self, argv, env):
        self.out = []
        self.proc = subprocess.Popen(argv, env=env, cwd=SCRATCH, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                     text=True, start_new_session=True)
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        for line in self.proc.stdout:
            self.out.append(line.rstrip("\n"))

    def lines(self, prefix):
        return [x for x in self.out if x.startswith(prefix)]

    def stop(self):
        """By the recorded pid only (never by name)."""
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(5)


def window_rect(drv, pid):
    """The window of `pid` in the rig's sway: x, y, width, height."""
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    nodes = [tree]
    while nodes:
        n = nodes.pop()
        if n.get("pid") == pid:
            r = n["rect"]
            return r["x"], r["y"], r["width"], r["height"]
        nodes += n.get("nodes", []) + n.get("floating_nodes", [])
    raise RuntimeError(f"no window for pid {pid}")


def pixels(drv, x, y, w, h):
    """RGB bytes of a screen region (grim's PPM, header dropped)."""
    out = subprocess.run(["grim", "-t", "ppm", "-g", f"{x},{y} {w}x{h}", "-"], env=drv, capture_output=True,
                         check=True).stdout
    return out.split(b"\n", 3)[3]


def differ(a, b):
    """Mean absolute difference of two equal regions, every 5th byte."""
    n = min(len(a), len(b))
    return sum(abs(a[i] - b[i]) for i in range(0, n, 5)) / max(1, len(range(0, n, 5)))


def focused_pid(drv):
    tree = json.loads(subprocess.run(["swaymsg", "-t", "get_tree"], env=drv, capture_output=True, text=True,
                                     check=True).stdout)
    stack = [tree]
    while stack:
        n = stack.pop()
        if n.get("focused"):
            return n.get("pid")
        stack += n.get("nodes", []) + n.get("floating_nodes", [])
    return None


def config(name, extra="", renderer="glow"):
    c = SCRATCH / f"{name}.toml"
    c.write_text(f'[ui]\nchrome = "minimal"\n\n[perf]\nrenderer = "{renderer}"\n\n'
                 f'[targets]\n1 = "{SCRATCH / "target1"}"\n' + extra)
    return c


def make_mix():
    """a-photo.jpg, b-clip.mkv (1080p60 H.264), c-photo.jpg: copies, so a move never touches the sources."""
    mix = SCRATCH / "mix"
    shutil.rmtree(mix, ignore_errors=True)
    shutil.rmtree(SCRATCH / "target1", ignore_errors=True)
    mix.mkdir(parents=True)
    (SCRATCH / "target1").mkdir()
    shutil.copy(PICS / "cc0-camera-01.jpg", mix / "a-photo.jpg")
    shutil.copy(CLIPS / "h264-1080p60.mkv", mix / "b-clip.mkv")
    shutil.copy(PICS / "cc0-camera-02.jpg", mix / "c-photo.jpg")
    return mix


def keys_part(rig, kb, ptr):
    drv = rig.driver_env()
    mix = make_mix()
    sock = SCRATCH / "blik.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("keys")), f"--input-ipc-server={sock}",
              str(mix / "a-photo.jpg")], rig.env_for("blik-video", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        check("the list holds the video between the pictures (playlist-count 3)",
              wait_for(lambda: ipc.get("playlist-count") == 3, 5), ipc.get("playlist-count"))
        wait_for(lambda: b.lines("blik: showing "), 10)

        def tap(k, settle=0.4):
            if focused_pid(drv) != b.proc.pid:
                raise RuntimeError(f"blik is not focused - {k} not sent")
            kb.tap(k)
            time.sleep(settle)

        tap("Right")
        loaded = wait_for(lambda: b.lines("blik: video load "), 8)
        check("Right on the picture before it opens the video", loaded, b.out[-3:])
        playing = wait_for(lambda: (ipc.get("time-pos") or 0) > 0.5, 10)
        check("the video plays (time-pos over IPC moves)", playing, ipc.get("time-pos"))
        hw = ipc.get("hwdec-current")
        check("hardware decoding (hwdec-current)", hw not in (None, "no"), hw)
        check("it plays with sound (mute no, an audio track)", ipc.get("mute") is False
              and ipc.get("current-ao") not in (None, ""), (ipc.get("mute"), ipc.get("current-ao")))
        tap("space")
        check("space pauses (mpv's key)", ipc.get("pause") is True, ipc.get("pause"))
        tap("space")
        check("space resumes", ipc.get("pause") is False, ipc.get("pause"))
        ipc.cmd("set_property", "pause", True)
        check("IPC set_property pause reaches the video", ipc.get("pause") is True, ipc.get("pause"))
        ipc.cmd("seek", 10, "absolute+exact")
        time.sleep(0.4)
        # a media library organizer observes time-pos (its watch progress): property-change events follow the video
        ipc.cmd("set_property", "pause", False)
        ipc.cmd("observe_property", 7, "time-pos")
        time.sleep(1.0)
        with ipc.lock:
            seen = [e.get("data") for e in ipc.events if e.get("id") == 7]
        nums = [x for x in seen if isinstance(x, (int, float))]
        check("observe_property time-pos: events follow the video (>= 10 a second, rising)",
              len(nums) >= 10 and nums[-1] > nums[0], f"{len(nums)} events, {nums[:1]} .. {nums[-1:]}")
        ipc.cmd("unobserve_property", 7)
        ipc.cmd("set_property", "pause", True)
        ipc.cmd("seek", 10, "absolute+exact")
        time.sleep(0.4)
        check("IPC seek reaches the video", abs((ipc.get("time-pos") or 0) - 10) < 0.2, ipc.get("time-pos"))
        for key, want in (("Right", 15), ("Left", 10), ("Up", 28), ("Down", 0)):
            tap(key)
            pos = ipc.get("time-pos")
            if pos is None:
                time.sleep(0.6)
                pos = ipc.get("time-pos")
            check(f"{key} seeks (mpv's binding)", pos is not None and abs(pos - want) < 2.1, pos)
        ipc.cmd("seek", 10, "absolute+exact")
        time.sleep(0.3)
        f0 = ipc.get("estimated-frame-number")
        tap("period")
        f1 = ipc.get("estimated-frame-number")
        check(". steps one frame", f0 is not None and f1 == f0 + 1, (f0, f1))
        tap("comma")
        check(", steps one back", ipc.get("estimated-frame-number") == f0, ipc.get("estimated-frame-number"))
        tap("m")
        check("m mutes (mpv's key on a video)", ipc.get("mute") is True, ipc.get("mute"))
        tap("m")
        check("m unmutes", ipc.get("mute") is False, ipc.get("mute"))
        v0 = ipc.get("volume")
        tap("9")
        check("9 lowers the volume by 2", ipc.get("volume") == v0 - 2, (v0, ipc.get("volume")))
        tap("0")
        check("0 raises it back", ipc.get("volume") == v0, ipc.get("volume"))
        tap("l")
        a = ipc.get("ab-loop-a")
        check("l sets A of the A-B loop", a not in (None, "no"), a)
        tap("l")
        tap("l")  # A, B, then cleared
        tap("1")
        check("1 unarmed is mpv's (contrast -1), nothing moves",
              ipc.get("contrast") == -1 and (mix / "b-clip.mkv").exists(), ipc.get("contrast"))
        tap("2")
        n = len(b.lines("blik: marked "))
        tap("ctrl+m")
        check("Ctrl+M marks the video", wait_for(lambda: len(b.lines("blik: marked ")) > n, 3), b.out[-2:])
        tap("ctrl+m")
        # the right click, mpv's MBTN_RIGHT cycle pause, inside the window
        ipc.cmd("set_property", "pause", False)
        x, y = ptr.size[0] // 2, ptr.size[1] // 2
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError("blik is not focused - right click not sent")
        ptr.move_to(x, y)
        ptr.click("right")
        time.sleep(0.4)
        check("right click pauses (mpv's binding)", ipc.get("pause") is True, ipc.get("pause"))
        ptr.click("right")
        time.sleep(0.4)
        check("right click resumes", ipc.get("pause") is False, ipc.get("pause"))
        # the wheel: mpv 0.41's WHEEL_UP / WHEEL_DOWN add volume 2 / -2
        ipc.cmd("set_property", "volume", 50)
        time.sleep(0.3)
        ptr.scroll(-1)
        time.sleep(0.5)
        up = ipc.get("volume")
        check("wheel up raises the volume by 2 (mpv's binding)", up == 52, up)
        ptr.scroll(1)
        time.sleep(0.5)
        check("wheel down lowers it back", ipc.get("volume") == 50, ipc.get("volume"))
        ipc.cmd("set_property", "volume", 100)
        # Enter: blik's grid, the video stops; Enter again plays it again
        loads = len(b.lines("blik: video load "))
        tap("Return", settle=0.8)
        tap("Return", settle=0.8)
        again = wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        check("Enter to the grid and back plays the video again", again, b.out[-3:])
        wait_for(lambda: (ipc.get("time-pos") or -1) >= 0, 8)
        # a media library organizer's osd-overlay panel (its rating line) shows over a video as over a picture; the panel
        # is small in the region: 2.8 with it, 0.0 without (0.6.43 before the fix drew none)
        ipc.cmd("set_property", "pause", True)
        time.sleep(0.4)
        wx, wy, _, _ = window_rect(drv, b.proc.pid)
        before = pixels(drv, wx + 10, wy + 10, 360, 70)
        ipc.cmd("osd-overlay", 42, "ass-events", "{\\b1}Title{\\b0}\\N3 stars")
        time.sleep(0.5)
        shown = differ(before, pixels(drv, wx + 10, wy + 10, 360, 70))
        ipc.cmd("osd-overlay", 42, "none", "")
        time.sleep(0.5)
        gone = differ(before, pixels(drv, wx + 10, wy + 10, 360, 70))
        check("osd-overlay (a media library organizer's panel) draws over the video and goes", shown > 1.0 and gone < 0.5,
              f"with {shown:.1f}, after none {gone:.1f}")
        ipc.cmd("set_property", "pause", False)
        # the end: keep-open holds the last frame; Right there goes to the next file
        ipc.cmd("seek", 100, "absolute")
        at_end = wait_for(lambda: ipc.get("eof-reached") is True, 8)
        check("the video stops on its last frame (keep-open)", at_end, ipc.get("eof-reached"))
        shown = len(b.lines("blik: showing "))
        tap("Right")
        nxt = wait_for(lambda: [x for x in b.lines("blik: showing ")[shown:] if "c-photo" in x], 8)
        check("Right at the end goes to the next picture", nxt, b.out[-3:])
        # on a picture Left is blik's previous; on the video `<` (blik's, reserved) leaves it
        loads = len(b.lines("blik: video load "))
        tap("Left")
        back = wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        check("Left on the picture after it goes back into the video", back, b.out[-3:])
        wait_for(lambda: (ipc.get("time-pos") or -1) >= 0, 8)
        shown = len(b.lines("blik: showing "))
        tap("shift+comma")
        prev = wait_for(lambda: [x for x in b.lines("blik: showing ")[shown:] if "a-photo" in x], 8)
        check("< on the video goes to the picture before it", prev, b.out[-3:])
        loads = len(b.lines("blik: video load "))
        tap("Right")
        back = wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        check("Right on that picture opens the video again", back, b.out[-3:])
        wait_for(lambda: (ipc.get("time-pos") or -1) >= 0, 8)
        shown = len(b.lines("blik: showing "))
        tap("shift+period")
        nxt = wait_for(lambda: [x for x in b.lines("blik: showing ")[shown:] if "c-photo" in x], 8)
        check("> on the video goes to the picture after it", nxt, b.out[-3:])
        loads = len(b.lines("blik: video load "))
        tap("Left")
        wait_for(lambda: len(b.lines("blik: video load ")) > loads, 8)
        wait_for(lambda: (ipc.get("time-pos") or -1) >= 0, 8)
        # armed, 1 moves the video into target 1; u undoes it
        tap("c")
        tap("1", settle=1.0)
        moved = wait_for(lambda: (SCRATCH / "target1" / "b-clip.mkv").exists(), 5)
        check("armed, 1 moves the video into target 1", moved and not (mix / "b-clip.mkv").exists())
        tap("u", settle=1.0)
        check("u brings it back", wait_for(lambda: (mix / "b-clip.mkv").exists(), 5))
        tap("q")
        try:
            b.proc.wait(8)
            check("q quits blik", True)
        except subprocess.TimeoutExpired:
            check("q quits blik", False, "still running")
    finally:
        if ipc:
            ipc.close()
        b.stop()
    errs = [x for x in b.out if "panicked" in x or "video render:" in x]
    check("no panic and no render error", not errs, errs[-3:])


def play(argv, env, sock, clip):
    """Play `clip` PLAY_S seconds; dropped + delayed frames and the CPU of the process."""
    p = Proc(argv, env)
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or 0) > 1.0, 15)
        d0 = (ipc.get("frame-drop-count") or 0) + (ipc.get("vo-delayed-frame-count") or 0)
        c0, t0 = cpu_ticks(p.proc.pid), time.monotonic()
        time.sleep(PLAY_S)
        c1, t1 = cpu_ticks(p.proc.pid), time.monotonic()
        d1 = (ipc.get("frame-drop-count") or 0) + (ipc.get("vo-delayed-frame-count") or 0)
        fps = ipc.get("container-fps") or 60
        hw = ipc.get("hwdec-current")
        ipc.close()
        return {"drops": d1 - d0, "frames": round(fps * PLAY_S), "cpu": (c1 - c0) / TICK / (t1 - t0) * 100,
                "hwdec": hw, "clip": clip.name}
    finally:
        p.stop()


def load_part(rig):
    """D-179's bars on the 4K60 clips: dropped frames at most 1 %, CPU within 1.5x mpv --vo=gpu's."""
    for name in ("hevc-2160p60", "av1-2160p60", "h264-1080p60"):
        clip = CLIPS / f"{name}.mkv"
        sock = SCRATCH / "load.sock"
        sock.unlink(missing_ok=True)
        conf = config("load")
        blik = play([str(BLIK), "--config", str(conf), f"--input-ipc-server={sock}", "--single", str(clip)],
                    rig.env_for(f"blik-video-{name}", fresh=True), sock, clip)
        sock.unlink(missing_ok=True)
        mpv = play(["mpv", "--no-config", "--vo=gpu", "--hwdec=auto-safe", f"--input-ipc-server={sock}",
                    "--keep-open=yes", "--osc=yes", "--terminal=no", str(clip)],
                   rig.env_for(f"mpv-video-{name}", fresh=True), sock, clip)
        bar = 0.01 if "2160" in name else 0.005
        check(f"{name}: dropped + delayed frames at most {bar:.1%} of {blik['frames']}",
              blik["drops"] <= bar * blik["frames"], f"blik {blik['drops']}, mpv {mpv['drops']}")
        ratio = blik["cpu"] / max(mpv["cpu"], 0.1)
        check(f"{name}: CPU within 1.5x mpv --vo=gpu's", ratio <= 1.5,
              f"blik {blik['cpu']:.1f} %, mpv {mpv['cpu']:.1f} % of a core = {ratio:.2f}x, hwdec {blik['hwdec']}")


def off_part(rig):
    """`[plugins] video = false`: the list holds the pictures only."""
    mix = make_mix()
    sock = SCRATCH / "off.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--config", str(config("off", "\n[plugins]\nvideo = false\n")),
              f"--input-ipc-server={sock}", str(mix / "a-photo.jpg")], rig.env_for("blik-video-off", fresh=True))
    try:
        ipc = Ipc(sock)
        check("video = false: the list holds the two pictures only",
              wait_for(lambda: ipc.get("playlist-count") == 2, 5), ipc.get("playlist-count"))
        ipc.close()
    finally:
        b.stop()


def profile_part(rig, kb):
    """`--mpv-config=DIR --mpv-profile=NAME` (a media library organizer's flags): the folder's input.conf, the profile's
    options and the script the profile adds all reach the video (a made-up folder, not the owner's)."""
    mix = make_mix()
    mpv = SCRATCH / "mpv-dir"
    shutil.rmtree(mpv, ignore_errors=True)
    (mpv / "lua").mkdir(parents=True)
    (mpv / "lua" / "blik-test.lua").write_text('mp.set_property("user-data/blik-test", "loaded")\n')
    (mpv / "mpv.conf").write_text(f"[blik-test]\nvolume=37\nscripts-append={mpv / 'lua' / 'blik-test.lua'}\n")
    (mpv / "input.conf").write_text("k cycle pause\n")
    sock = SCRATCH / "prof.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("prof")), f"--input-ipc-server={sock}",
              f"--mpv-config={mpv}", "--mpv-profile=blik-test", str(mix / "b-clip.mkv")],
             rig.env_for("blik-video-prof", fresh=True))
    ipc = None
    try:
        ipc = Ipc(sock)
        wait_for(lambda: (ipc.get("time-pos") or -1) > 0, 15)
        check("--mpv-profile: the profile's option (volume 37)", ipc.get("volume") == 37, ipc.get("volume"))
        check("--mpv-profile: the script it adds runs",
              wait_for(lambda: ipc.get("user-data/blik-test") == "loaded", 5), ipc.get("user-data/blik-test"))
        drv = rig.driver_env()
        if focused_pid(drv) != b.proc.pid:
            raise RuntimeError("blik is not focused - k not sent")
        ipc.cmd("set_property", "pause", False)
        kb.tap("k")
        time.sleep(0.4)
        check("--mpv-config: the folder's input.conf (k pauses)", ipc.get("pause") is True, ipc.get("pause"))
    finally:
        if ipc:
            ipc.close()
        b.stop()


def vulkan_part(rig):
    """`renderer = "vulkan"`: a video cannot play there; blik says why and stays up."""
    mix = make_mix()
    sock = SCRATCH / "vk.sock"
    sock.unlink(missing_ok=True)
    b = Proc([str(BLIK), "--verbose", "--config", str(config("vk", renderer="vulkan")),
              f"--input-ipc-server={sock}", str(mix / "b-clip.mkv")], rig.env_for("blik-video-vk", fresh=True))
    try:
        said = wait_for(lambda: b.lines("blik: videos play on the OpenGL renderer"), 8)
        check("renderer = vulkan: a video says it needs glow", said, b.out[-3:])
        ipc = Ipc(sock)
        check("renderer = vulkan: blik stays up on the video", ipc.get("playlist-count") == 3
              and b.proc.poll() is None, ipc.get("playlist-count"))
        ipc.close()
    finally:
        b.stop()


def main():
    if not BLIK.exists():
        print(f"no {BLIK}: run `just bench-build` first", file=sys.stderr)
        return 2
    if not (CLIPS / "h264-1080p60.mkv").exists():
        print("no S22 clips: sh spikes/libmpv_embed/make-clips.sh", file=sys.stderr)
        return 2
    if not (PICS / "cc0-camera-01.jpg").exists():
        print("no public-camera set: python -I bench/make-sets.py --set public-camera", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard, VirtualPointer  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-video", SCRATCH / "rig")
    rig.up(gui=True, audio=True)
    kb = ptr = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        ptr = VirtualPointer(rig.driver_env())
        for part in (lambda: keys_part(rig, kb, ptr), lambda: load_part(rig), lambda: off_part(rig),
                     lambda: profile_part(rig, kb), lambda: vulkan_part(rig)):
            try:
                part()
            except Exception as e:  # noqa: BLE001 - a FAIL row, the next part still runs
                check("a part ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        if ptr:
            ptr.close()
        rig.down(quiet=True)
    failed = [n for n, ok in RESULTS if not ok]
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
