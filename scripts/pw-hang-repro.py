#!/usr/bin/env python
"""T-324: libmpv's pipewire audio start hanging a core where no PipeWire server answers (T-318, D-326), outside
blik. One round is one process: three libmpv cores (ctypes, libmpv.so.2) start one file each at the same moment,
with `ao=pipewire,null` and an empty XDG_RUNTIME_DIR, so pipewire's connect fails ("Host is down") and its
cleanup runs in three cores at once. A core that reaches `playback-restart` within 10 s is a hit; a round with a
core that never does stops itself with SIGUSR1, and gdb, its parent (yama ptrace_scope 1 lets only a parent
trace), prints every thread's backtrace. `audio` only (`vid=no`), so the round loads no GPU and plays nothing
on the box's own sound: the null output takes the audio.

usage: [PW_HANG_AO=LIST] python -I scripts/pw-hang-repro.py OUT_DIR [ROUNDS] [CLIP]
  PW_HANG_AO: the cores' `ao` list, default `pipewire,null`; D-326's list `pulse,alsa,oss,jack,openal,sdl,sndio`
  reaches the same hang through ALSA's default device where that is PipeWire's ALSA plugin (pipewire-alsa)
  OUT_DIR/round-N/: gdb.log (the backtraces of a hung round), core-K.log (libmpv's own log of each core)
  one line per round, a count at the end; CLIP defaults to blik's generated h264 test clip (make-clips.sh)
"""

import ctypes
import os
import re
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CLIP = ROOT / "bench" / "scratch" / "s22" / "clips" / "h264-1080p60.mkv"
CORES = 3
WAIT_S = 10.0
EVENT_SHUTDOWN, EVENT_PLAYBACK_RESTART = 1, 21


class Event(ctypes.Structure):
    _fields_ = [("event_id", ctypes.c_int), ("error", ctypes.c_int), ("reply_userdata", ctypes.c_uint64),
                ("data", ctypes.c_void_p)]


def one_round(out, clip):
    """The round itself, run under gdb: exit 0 when every core played; SIGUSR1 to itself when one never did."""
    mpv = ctypes.CDLL("libmpv.so.2")
    mpv.mpv_create.restype = ctypes.c_void_p
    mpv.mpv_set_option_string.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_char_p]
    mpv.mpv_initialize.argtypes = [ctypes.c_void_p]
    mpv.mpv_command.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_char_p)]
    mpv.mpv_wait_event.argtypes = [ctypes.c_void_p, ctypes.c_double]
    mpv.mpv_wait_event.restype = ctypes.POINTER(Event)
    mpv.mpv_terminate_destroy.argtypes = [ctypes.c_void_p]
    handles = []
    for k in range(CORES):
        h = mpv.mpv_create()
        ao = os.environ.get("PW_HANG_AO", "pipewire,null")
        for key, val in (("config", "no"), ("terminal", "no"), ("vid", "no"), ("ao", ao),
                         ("log-file", str(out / f"core-{k}.log")), ("msg-level", "all=v")):
            if mpv.mpv_set_option_string(h, key.encode(), val.encode()) < 0:
                raise SystemExit(f"pw-hang-repro: option {key}={val} refused")
        if mpv.mpv_initialize(h) < 0:
            raise SystemExit("pw-hang-repro: mpv_initialize failed")
        handles.append(h)
    start = threading.Barrier(CORES)
    played = [False] * CORES

    def core(k):
        h = handles[k]
        args = (ctypes.c_char_p * 3)(b"loadfile", str(clip).encode(), None)
        start.wait()  # the three loads within a millisecond, as blik's tiles start
        mpv.mpv_command(h, args)
        until = time.monotonic() + WAIT_S
        while (left := until - time.monotonic()) > 0:
            ev = mpv.mpv_wait_event(h, left).contents
            if ev.event_id == EVENT_PLAYBACK_RESTART:
                played[k] = True
                return
            if ev.event_id == EVENT_SHUTDOWN:
                return

    threads = [threading.Thread(target=core, args=(k,)) for k in range(CORES)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    print(f"pw-hang-repro: played {sum(played)} of {CORES}", flush=True)
    if not all(played):
        os.kill(os.getpid(), signal.SIGUSR1)  # gdb stops here and prints every thread
        return 1
    for h in handles:
        mpv.mpv_terminate_destroy(h)
    return 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--one":
        return one_round(Path(sys.argv[2]), Path(sys.argv[3]))
    out = Path(sys.argv[1])
    rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 100
    clip = Path(sys.argv[3]) if len(sys.argv) > 3 else CLIP
    if not clip.is_file():
        raise SystemExit(f"pw-hang-repro: {clip} missing (sh spikes/libmpv_embed/make-clips.sh)")
    hung = 0
    t0 = time.monotonic()
    for n in range(1, rounds + 1):
        d = out / f"round-{n}"
        d.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="pw-hang-") as runtime:
            env = {k: v for k, v in os.environ.items()
                   if k not in ("PIPEWIRE_RUNTIME_DIR", "PIPEWIRE_REMOTE", "PULSE_SERVER", "DEBUGINFOD_URLS")}
            env["XDG_RUNTIME_DIR"] = runtime  # empty: no PipeWire socket where a client looks
            cmd = ["gdb", "-nx", "-batch", "-ex", "set debuginfod enabled off", "-ex", "handle SIGUSR1 stop print",
                   "-ex", "run", "-ex", "thread apply all bt", "-ex", "kill",
                   "--args", sys.executable, "-I", str(Path(__file__).resolve()), "--one", str(d), str(clip)]
            with open(d / "gdb.log", "w") as log:
                r = subprocess.run(cmd, cwd=d, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                   timeout=120, check=False)
        text = (d / "gdb.log").read_text(errors="replace")
        stopped = "SIGUSR1" in text
        hung += stopped
        played = re.search(r"played (\d) of", text)
        print(f"round {n} of {rounds}: played {played.group(1) if played else '?'} of {CORES}, gdb exit "
              f"{r.returncode}{', HUNG: backtraces in ' + str(d / 'gdb.log') if stopped else ''}, "
              f"{time.monotonic() - t0:.0f} s in", flush=True)
    print(f"pw-hang-repro: {hung} of {rounds} rounds hung")
    return 0


if __name__ == "__main__":
    sys.exit(main())
