#!/usr/bin/env python
"""T-017 check: blik's CPU while idle and while its window is hidden (D-212, O-7).

eframe 0.36.1 spun one core on Wayland while a window waited for a frame callback that never came
(a hidden workspace); blik vendored the fix (egui PR #8398) until crates.io eframe 0.36.2 carried
it. This check runs blik (target/release/blik) in bench_kit's private headless sway, never the
owner's screen, once per renderer (glow, the package default with `video`, D-179; vulkan, wgpu's),
and reads blik's own CPU time from /proc over two windows:

  python -I scripts/idle-test.py            (or: just idle-test)

- idle: the picture shown, nothing pressed, IDLE_S seconds;
- hidden: the window moved to a workspace nobody shows (sway reports it not visible), IDLE_S seconds;
  then one socket question while hidden, and one once it is shown again.

Both must stay under LIMIT % of one thread. Nothing is asked over blik's socket during a window (a
question wakes the UI). Prints PASS / FAIL per check, exits non-zero on any FAIL. Every blik is
started here and stopped by its recorded pid; the rig stops what it started.
"""
import importlib.util
import json
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True  # importing compare-test's helpers leaves no __pycache__ in scripts/
_spec = importlib.util.spec_from_file_location("compare_test", Path(__file__).with_name("compare-test.py"))
ct = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ct)
check, wait_for, Blik, Ipc = ct.check, ct.wait_for, ct.Blik, ct.Ipc
suite_waits = ct.suite_waits
from suite_waits import drawing_stopped, hold  # noqa: E402 (compare-test put scripts/ on the path)

ROOT, KIT, BLIK = ct.ROOT, ct.KIT, ct.BLIK
SCRATCH = ROOT / "bench" / "scratch" / "idle"
ct.SCRATCH = SCRATCH
IDLE_S = float(os.environ.get("IDLE_S", "10"))
SETTLE_S = 2.0
LIMIT = 1.0  # % of one thread
TICK = os.sysconf("SC_CLK_TCK")


def cpu_s(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / TICK  # utime + stime


def ask(ipc, prop):
    """One socket question; a timeout is an answer too (None), not an exception."""
    try:
        return ipc.get(prop)
    except TimeoutError:
        return None


def share(pid, seconds):
    c0, t0 = cpu_s(pid), time.monotonic()
    hold(seconds, "measured: the CPU share over this window")
    return (cpu_s(pid) - c0) / (time.monotonic() - t0) * 100


def one(rig, window, renderer):
    env = rig.env_for("blik-idle", fresh=True)
    drv = rig.driver_env()
    rt = Path(env["XDG_RUNTIME_DIR"])
    pics = SCRATCH / "rig" / "pics"  # inside the rig's marked scratch, so it may remove it
    if pics.exists():
        rig.scratch_rmtree(pics)
    ct.make_pictures(pics)
    cfg = SCRATCH / f"idle-{renderer}.toml"
    cfg.write_text(f'[perf]\nrenderer = "{renderer}"\n')
    sock = rt / "blik-idle.sock"
    b = Blik(env, f"--input-ipc-server={sock}", "--config", str(cfg), str(pics / "1-red.png"))
    try:
        ipc = Ipc(sock)
        check(f"{renderer}: blik shows the picture", wait_for(lambda: ipc.get("playlist-pos") == 0))
        pid = b.proc.pid
        node = window.wait_window(pid, 10, drv)
        check(f"{renderer}: its window is in the rig's tree and visible", bool(node and node.get("visible")))
        drawing_stopped(b, 0.5, SETTLE_S * 3)  # idle: no frame for 0.5 s (the old fixed 2 s x 3 the timeout)
        idle = share(pid, IDLE_S)
        check(f"{renderer}: idle CPU under {LIMIT} % of a thread", idle < LIMIT, f"{idle:.2f} % over {IDLE_S:.0f} s")
        shown = next(w["name"] for w in json.loads(window.swaymsg("-t", "get_workspaces", env=drv)) if w["visible"])
        window.swaymsg(f"[pid={pid}]", "move", "container", "to", "workspace", "idle-hidden", env=drv)
        node = window.find(pid, drv)
        check(f"{renderer}: moved to a hidden workspace (sway: not visible)", bool(node) and not node.get("visible"))
        drawing_stopped(b, 0.5, SETTLE_S * 3)  # hidden: no frame for 0.5 s
        hidden = share(pid, IDLE_S)
        check(f"{renderer}: hidden CPU under {LIMIT} % of a thread", hidden < LIMIT, f"{hidden:.2f} % over {IDLE_S:.0f} s")
        print(f"  {renderer}: idle {idle:.2f} %, hidden {hidden:.2f} % of one thread")
        # T-163 / D-215: on vulkan a question to a hidden blik goes unanswered (0.6.53 too, before T-017): egui-wgpu's
        # pre_present_notify makes winit wait for a frame callback a hidden surface never gets, so no frame runs to
        # answer it. A written limit, reported, not failed; the check below fails once it is gone
        answer = ask(ipc, "playlist-pos")
        if renderer == "vulkan" and answer != 0:
            print(f"KNOWN {renderer}: blik answers its socket while hidden -- no answer in {ct.WAIT:.0f} s (D-215)")
        else:
            check(f"{renderer}: blik answers its socket while hidden", answer == 0,
                  "T-163 no longer reproduces" if renderer == "vulkan" else f"got {answer!r}")
        window.swaymsg(f"[pid={pid}]", "move", "container", "to", "workspace", shown, env=drv)
        check(f"{renderer}: shown again, blik answers its socket", wait_for(lambda: ask(ipc, "playlist-pos") == 0))
    finally:
        b.stop()


def main():
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not BLIK.exists():
        print(f"no {BLIK}: run `just bench-build` first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.probes import window  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-idle", SCRATCH / "rig")
    rig.up(gui=True)
    try:
        for renderer in ("glow", "vulkan"):
            try:
                one(rig, window, renderer)
            except Exception as e:  # noqa: BLE001 - reported as a FAIL, the next renderer still runs
                check(f"{renderer}: the run reached its end", False, f"{type(e).__name__}: {e}")
    finally:
        rig.down(quiet=True)
    failed = [n for n, ok in ct.RESULTS if not ok]
    print(f"\n{len(ct.RESULTS) - len(failed)}/{len(ct.RESULTS)} checks PASS"
          + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
