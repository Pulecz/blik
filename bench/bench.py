#!/usr/bin/env python
"""blik cross-viewer benchmark driver (sway / wlroots only). See bench/README.md for the method.

What it measures, from OUTSIDE the viewer (so every contender is measured the same way):
  open      t_map    window appears in the sway tree
            t_change first probe sample that differs from the pre-launch screen
            t_image  first probe sample with image CONTENT (off-centre region, non-uniform, stable)
  next      key press -> the next image's content on screen
  idle      CPU% + RSS of the viewer sitting still, focused; occluded = same on a hidden workspace;
            GPU memory (VRAM + GTT) of the process from /proc/<pid>/fdinfo (spike S10, R-9)
  zoom      (opt-in, viewers with a zoom_key) key press -> the zoomed picture on screen, per step,
            plus the process CPU time per step
  gallery   open a folder in the viewer's thumbnail mode -> first thumbnails on screen
  riffle    (opt-in) the next key held 10 s over a 200-picture folder: pictures a second on screen, keys
            dropped, gaps, settle after key up, memory growth (T-146, DESIGN 23)
  lut       (opt-in, blik only, the kit's rig) shift+l with an inverting LUT -> the changed picture on
            screen, on the fit copy and once zoomed in, beside blik's own `lut` stamp (T-167)
  cull      (opt-in, viewers with a cull_cmd) the cull key -> the file gone from the folder, and -> the
            next picture on screen; the driver moves the file back (T-067 part 3, DESIGN 33)

The probe is `grim` sampling one small off-centre region of the output in a loop (a sample every
~10-25 ms on this rig). Detection times are the mid-point of the grim call that saw the change; the
call duration is logged with every sample, so the resolution is a printed number, not a guess.

Safety: the driver never sends a key that can quit, delete or modify anything (the cull run's own key moves one file
inside the sandbox copy, and goes through the same key checks, T-426); every run ends with
SIGTERM (then SIGKILL) to the viewer's process group and waits for its window to vanish; a viewer that exits
early or never maps is recorded at once (one relaunch), never waited for; the bench workspace must be empty
before every launch (stray contenders are killed, anything else marks the run invalid); every synthetic key is preceded by a focus assertion (focused sway node pid ==
the viewer pid); images are disposable copies rebuilt from bench/images/<set>/ (the NAS through a symlink,
D-298) into bench/scratch/ on the local disk (a sentinel file guards the rebuild; a post-run integrity check flags any file a viewer touched, so no chmod is
ever needed or done); every viewer gets private XDG_* dirs under the scratch so the owner's real configs are
never touched.
"""
import argparse
import csv
import hashlib
import json
import locale
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import time
import tomllib
import uuid
from datetime import date
from pathlib import Path

import numpy as np
from PIL import Image, ImageOps

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
SENTINEL = ".blik-bench-sandbox"
IMAGES = HERE / "images"  # bench/images/<set>/: the files, gitignored, on the NAS through a symlink (D-298)
SETS = HERE / "sets"  # bench/sets/<set>.toml: each set's tracked first / second / files (D-298)
SCRATCH = HERE / "scratch"  # rebuilt copies + private XDG dirs; gitignored, on the repo's real filesystem
REGION = 96  # probe region edge, px (drops to 64 when the fitted image is narrower than 200 px)
IMAGE_SUFFIXES = (".jpg", ".jpeg", ".png", ".webp", ".avif", ".heic", ".heif", ".gif", ".jxl", ".tif", ".tiff",
                  ".bmp", ".svg")  # T-022 added tif / bmp / svg (the formats set)
STDDEV_TH = 8.0  # grayscale stddev above which a region holds "content"
CHANGE_TH = 6.0  # mean abs diff vs the baseline / previous image above which "something changed"
GRAB_RETRY_PAUSE_S = 1.0  # T-174: one grim timeout waits this long, then the grab is tried once more
REACH_OF = {"next": "next", "riffle": "next", "cull": "cull"}  # T-435: a timed metric's prefix -> its key's reach name
# D-120: today's probe squares stay unless images 1 and 2, in every way a viewer may draw them, keep
# this margin there (stddev above KEEP_STD, image 1 vs 2 mean difference above KEEP_DIFF).
KEEP_STD = STDDEV_TH + 2.0
# D-120: px a viewer's own bars move its picture down from the window centre (an X11 title bar is 31 px,
# oculante's toolbar 36, both on top). Squares that have to move are ranked over these offsets too.
SHIFTS = (0, 16, 32)
# D-123: px of a viewer's own chrome above and below its picture (XnViewMP on DP-1: menu, toolbar and tabs
# on top, a status bar below; its picture was about 3440x1266 at y 122 in a 3440x1416 window, journal
# 0114). The probe squares must hold content in the picture drawn inside that frame too.
CHROME = (122, 28)
KEEP_DIFF = 2 * CHANGE_TH
# Every contender's environment carries this variable with the batch's own token. A process is
# stopped only when it was started here (its recorded pid group) or its /proc environ carries the
# token: never by name (owner's global rule after unda's `pkill -x foot` closed every terminal,
# 2026-10-08; unda_handoff.md). The owner's own feh or imv, open on another workspace, is never touched.
TOKEN_VAR = "BLIK_BENCH_TOKEN"
# bench_kit (../bench_kit, journal 0099): the headless rig (`--rig headless`) and, since T-055, every probe
# both rigs share (sway's tree, the region probe, uinput keys, GPU memory, the owner canaries): one code path.
KIT = Path(os.environ.get("BENCH_KIT", HERE.parent.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
try:
    import bench_kit
    from bench_kit import rig as kit_rig_mod
    from bench_kit import uinput as kit_uinput
    from bench_kit.probes import gpumem as kit_gpumem
    from bench_kit.probes import region as kit_region
    from bench_kit.probes import window as kit_window
except ImportError as e:
    raise SystemExit(f"bench/bench.py needs bench_kit at {KIT} (BENCH_KIT=...): {e}") from None
bench_kit.require("0.4")
# The owner's processes whose pids are recorded before a batch and must all be alive after it.
CANARY_COMMS = ("foot", "claude")

FORBIDDEN_KEYS = {"q", "Escape", "x", "Delete", "Insert", "Return", "KP_Enter"}


def log(msg):
    print(f"bench: {msg}", file=sys.stderr, flush=True)


def sh(argv, **kw):
    return subprocess.run(argv, capture_output=True, text=True, **kw)


def swaymsg(*args):
    return kit_window.swaymsg(*args)


def sway_json(kind):
    return json.loads(kit_window.swaymsg("-t", kind))


def prev_border(config):
    """The `default_border` a sway config sets (the last line wins), else sway's own default, `normal`
    (sway(5)). D-122 puts it back after a batch on the owner's sway."""
    val = "normal"
    for line in config.splitlines():
        words = line.split("#", 1)[0].split()
        if words[:1] == ["default_border"] and len(words) > 1:
            val = " ".join(words[1:])
    return val


def blocks(gray, n=12):
    h, w = gray.shape
    return gray[: h - h % n, : w - w % n].reshape(h // n, n, w // n, n).mean(axis=(1, 3))


class GrabLost(RuntimeError):
    """T-174: a probe grab timed out twice in a row (grim gave no frame). The run it happened in is
    recorded invalid with this reason and the batch goes on with the next run."""


class HeldRows:
    """A run's rows until it is known whether the probe looked all through it (run_open_guarded)."""

    def __init__(self):
        self.rows = []

    def writerow(self, row):
        self.rows.append(row)

    def writerows(self, rows):
        self.rows.extend(rows)


class Probe(kit_region.RegionProbe):
    """bench_kit's region probe (T-055; hold() from each launch until the window maps, D-117) plus T-076's
    capture times per run: clear() keeps the (t_mid, duration) of the samples it drops, so a run's
    probe_capture_ms counts every capture since its mark (bench_kit:D-025)."""

    def __init__(self, region):
        super().__init__(region)
        self.cleared = []  # (t_mid, duration, region mean) of the samples clear() dropped, oldest first

    def clear(self):
        with self.lock:
            self.cleared.extend((s[0], s[1], s[2]) for s in self.samples)
            if len(self.cleared) > 200000:
                del self.cleared[:100000]
            self.samples.clear()

    def dur_mark(self):
        """A mark for durs_since: now (CLOCK_MONOTONIC s)."""
        return time.monotonic()

    def durs_since(self, mark):
        """The capture durations (s) of every sample whose middle is at or after `mark`."""
        with self.lock:
            return [c[1] for c in self.cleared if c[0] >= mark] + [s[1] for s in self.samples if s[0] >= mark]

    def trace_since(self, mark):
        """T-152: every sample since `mark` as (ms after it, capture ms, region mean), oldest first."""
        with self.lock:
            rows = [c[:3] for c in self.cleared if c[0] >= mark] + [s[:3] for s in self.samples if s[0] >= mark]
        return [(round((at - mark) * 1000, 1), round(d * 1000, 1), round(m, 2)) for at, d, m in rows]


def proc_comm(pid):
    try:
        return Path(f"/proc/{pid}/comm").read_text().strip()
    except OSError:
        return None


def tree_pids(pid):
    """pid and every descendant alive now, through /proc/<pid>/task/<tid>/children."""
    out, todo = [], [pid]
    while todo:
        p = todo.pop()
        out.append(p)
        try:
            for task in Path(f"/proc/{p}/task").iterdir():
                todo.extend(int(c) for c in (task / "children").read_text().split())
        except OSError:
            continue
    return out


def tree_usage(pid):
    """T-123: (VmHWM summed in kB, CPU ms summed, processes read) over pid's process tree; None when pid
    itself is gone. CPU is utime + stime + cutime + cstime, so a reaped child's CPU stays counted in its
    parent; a child that already exited is lost for the peak. Ticks are USER_HZ: 10 ms steps."""
    clk = os.sysconf("SC_CLK_TCK")
    hwm = ticks = n = 0
    for p in tree_pids(pid):
        try:
            st = Path(f"/proc/{p}/stat").read_text()
            status = Path(f"/proc/{p}/status").read_text()
        except OSError:
            if p == pid:
                return None
            continue
        fields = st[st.rindex(")") + 2 :].split()
        ticks += sum(int(x) for x in fields[11:15])
        for line in status.splitlines():
            if line.startswith("VmHWM:"):
                hwm += int(line.split()[1])
        n += 1
    return hwm, ticks * 1000 / clk, n


def xwayland_pid(display):
    """The pid of the Xwayland serving `display` (":1"), or None while it is not running (read-only).
    sway double-forks it, so it is known by the display on its command line, not by its parent."""
    if not display:
        return None
    for p in Path("/proc").iterdir():
        if p.name.isdigit() and proc_comm(p.name) == "Xwayland":
            try:
                if display.encode() in (p / "cmdline").read_bytes().split(b"\0"):
                    return int(p.name)
            except OSError:
                pass
    return None


class GpuLoad:
    """bench_kit 0.2.10's probes.gpuload over a batch (T-061, H-61, journal 0139's next lead): the GPU's busy share
    and the other programs' share on the display's GPU, counts only, never names. A 2 s reading before
    the batch and one window over it go into the manifest; it decides nothing. Without the kit's
    module or the device, the manifest records why and the batch runs as before."""

    def __init__(self, roots):
        self.mon, self.mark, self.error = None, None, None
        sys.path.insert(0, str(KIT))
        try:
            from bench_kit.probes import gpuload  # noqa: PLC0415 - kit 0.2.10
        except ImportError as e:
            self.error = f"bench_kit {KIT} has no probes.gpuload (0.2.10): {e}"
            return
        self.gpuload = gpuload
        try:
            self.before = gpuload.reading(2.0, roots)
            self.mon = gpuload.Monitor(roots).start()
            self.mark = self.mon.mark()
        except (OSError, RuntimeError) as e:
            self.error = f"gpuload: {e}"

    def start_doc(self):
        if self.error:
            log(f"WARNING: {self.error}")
            return {"error": self.error}
        log(f"gpuload {self.mon.describe()}: before the batch {self.gpuload.text(self.before)}")
        return {"device": self.mon.device, "before_2s": self.before}

    def end_doc(self):
        if self.error:
            return {"error": self.error}
        vals = self.mon.window(self.mark, self.mon.mark())
        self.mon.stop()
        log(f"gpuload over the batch: {self.gpuload.text(vals)} (monitor {self.mon.cost_ms()} ms a tick)")
        return {"device": self.mon.device, "batch": vals, "tick_ms": self.mon.cost_ms()}


# What `just bench-build` compiles in (justfile); the preflight refuses a blik without them.
BENCH_FEATURES = ("turbo", "heif", "libwebp", "jxl")


def seed_digest(seed):
    """sha256 over a seed dir's relative paths and bytes: changes when any seed file does."""
    h = hashlib.sha256()
    for f in sorted(p for p in seed.rglob("*") if p.is_file()):
        h.update(str(f.relative_to(seed)).encode() + b"\0" + f.read_bytes() + b"\0")
    return h.hexdigest()


def wait_for(pred, timeout, period=0.005):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        v = pred()
        if v is not None:
            return v
        time.sleep(period)
    return None


class Rig:
    """Everything about the machine that goes into the CSV header."""

    @staticmethod
    def describe():
        def pkg(name):
            r = sh(["pacman", "-Q", name])
            return r.stdout.strip() if r.returncode == 0 else f"{name} (not installed)"

        gov = Path("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        cpu = ""
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
        outs = [o for o in sway_json("get_outputs") if o.get("active")]
        mode = ", ".join(
            f"{o['name']} {o['current_mode']['width']}x{o['current_mode']['height']}@{o['current_mode']['refresh'] / 1000:.0f}Hz scale {o.get('scale', 1)}"
            for o in outs
        )
        return {
            "date": date.today().isoformat(),
            "host": Path("/etc/hostname").read_text().strip() if Path("/etc/hostname").exists() else os.uname().nodename,
            "kernel": os.uname().release,
            "cpu": cpu,
            "governor": gov.read_text().strip() if gov.exists() else "?",
            "sway": pkg("sway"),
            "mesa": pkg("mesa"),
            "grim": pkg("grim"),
            "wtype": pkg("wtype"),
            "output": mode,
        }


PLACEHOLDER = re.compile(r"\{(blik|file|dir|index|cull_config)\}")


def fill(tmpl, values):
    """Each word of `tmpl` with its placeholders replaced in one pass (T-427, auditer ce202a41ec2dff15): a value
    that holds a placeholder's text (a file named `a{dir}.jpg`) stays as it is, where chained replaces rewrote it."""
    return [PLACEHOLDER.sub(lambda m: str(values[m.group(1)]), a) for a in tmpl]


class Viewer:
    def __init__(self, name, spec, blik_bin):
        self.name = name
        self.spec = spec
        self.blik_bin = blik_bin
        self.bin = spec["bin"]
        self.next_key = spec["next_key"]
        self.zoom_key = spec.get("zoom_key")
        # T-022 / D-049: the key that shows a side panel (blik's folder tree); --panel-idle samples idle
        # CPU with it open. Viewers without one get no panel rows (n/a in the tables).
        self.panel_key = spec.get("panel_key")
        # T-426 (auditer 13b494c625ebdcce): the cull run's key goes through both checks too
        self.cull_key = spec.get("cull_key")
        for key in (self.next_key, self.zoom_key, self.panel_key, self.cull_key):
            if key in FORBIDDEN_KEYS:
                raise SystemExit(f"{name}: key {key!r} is forbidden")
            # earned 2026-10-08: panel_key "t" was missing from Keys.NAMES and crashed a run mid-way
            if key is not None and key not in kit_uinput.NAMES:
                raise SystemExit(f"{name}: key {key!r} has no evdev name in bench_kit.uinput.NAMES")

    def installed(self):
        exe = self.spec["cmd"][0].replace("{blik}", str(self.blik_bin))
        if self.spec["pkg"] == "self":
            return Path(exe).exists()
        # The package must be installed, not just a binary of that name: /usr/bin/imv on this box is
        # renameutils' interactive-move, not the imv viewer.
        return shutil.which(exe) is not None and sh(["pacman", "-Q", self.spec["pkg"]]).returncode == 0

    def version(self):
        if self.spec["pkg"] == "self":
            if not self.blik_bin.exists():
                return "missing"
            return sh([str(self.blik_bin), "--version"]).stdout.strip()
        r = sh(["pacman", "-Q", self.spec["pkg"]])
        return r.stdout.strip() if r.returncode == 0 else "?"

    def argv(self, key, file, dir_, index=1, cull_config=""):
        """{index} = 1-based position of {file} in the name-sorted folder (viewers that start at a NUMBER);
        {cull_config} = the config file of a `--cull` run (T-067 part 3)."""
        tmpl = self.spec.get(key)
        if not tmpl:
            return None
        return fill(tmpl, {"blik": self.blik_bin, "file": file, "dir": dir_, "index": index,
                           "cull_config": cull_config})


class Bench:
    def __init__(self, args):
        self.args = args
        self.reach_found = {}  # T-435: viewer -> {key name: bench_kit.reach.Key} from the batch's reach launch
        self.scratch = Path(args.scratch).expanduser().resolve()
        # T-067 part 4 (D-357): `--nas DIR` puts the set's copies and the gallery folder on the NAS; the
        # XDG dirs, the rig and the logs stay in the scratch.
        self.nas = Path(args.nas).expanduser().resolve() if args.nas else None
        self.img_root = self.nas or self.scratch
        # One disposable image dir per set, rebuilt from the set's source folder every invocation.
        self.img_dir = self.img_root / f"img-{args.set}"
        self.manifest = {}
        self.drift_events = 0
        self.token = uuid.uuid4().hex
        self.kit_rig = None
        if args.rig == "headless":
            self.start_headless()
        self.results_dir = HERE / "results"
        # BLIK_BIN: another build of blik, so a check can run while target/release/blik is held for a
        # pending run (T-083 waited on bench_kit's t081-dp1 that way).
        self.blik_bin = Path(os.environ.get("BLIK_BIN", REPO / "target" / "release" / "blik")).absolute()
        spec = tomllib.loads(Path(args.viewers_file).read_text())
        self.viewers = {k: Viewer(k, v, self.blik_bin) for k, v in spec.items()}
        self.ws_prev = None
        self.vram_before = {}
        self.probe = None
        self.region = None
        self.confirm_region = None
        self.rig = Rig.describe()
        self.cpus, self.rig["contender_cpus"] = self.contender_cpus(args.cpus)
        self.pin_checked = False
        # The default image set keeps the bare <date>-<host> names; another set gets a -<set> suffix so
        # two sets run on the same day never share a CSV, a proof dir, or a chart.
        self.set_name = args.set
        tag = (("" if args.set == DEFAULT_SET else f"-{args.set}") + ("-quick" if args.quick else "")
               + ("-headless" if self.kit_rig else "") + ("-nas" if self.nas else "")
               + (f"-{args.tag}" if args.tag else ""))
        self.rig["rig"] = "headless " + json.dumps(self.kit_rig.state()["gui"]) if self.kit_rig else "display (the owner's sway)"
        self.rig["no_net"] = "yes (bench_kit NO_NET)" if args.no_net else "no"
        self.rig["titlebar"] = ("none (the kit's sway-bench.conf)" if self.kit_rig
                                else "none (sway default_border none for the batch, D-122)")
        self.border_prev = None
        self.rig["probe"] = ("grim region probe, PAUSED from each launch until its window maps (D-117) and during idle / "
                             "occluded / panel windows (journal 0099)")
        # T-076 (bench_kit:D-025): a screen time is only as steady as the probe's capture; the kit's compare marks a
        # row `cap ` (not judged) when the run's median capture moved over 3 ms between the sides.
        self.rig["capture"] = "probe_capture_ms: open_t_image, open_t_map, open_t_change, next_t_image, probe_delta_internal"
        # bench_kit 0.3.1 (C-6, bench_kit:D-133): a viewer whose median fit is under 0.95 showed another picture, and its
        # screen times are shown untrusted, not judged (parity run 2: geeqie's open and oculante's next FAILs were so).
        # Scoped to the single-picture conditions (bench_kit 0.3.2, D-135, T-434): a grid is not the reference picture
        # (every viewer's gallery fit reads 0.35), so the gallery conditions are judged as before D-133.
        self.rig["fit"] = "open_ncc_fit 0.95: open_t_image, next_t_image: first-run, warm, file-cold, full-cold"
        self.rig["set"] = args.set
        self.rig["images_on"] = f"the NAS: {self.nas} (D-357)" if self.nas else "the scratch (local disk)"
        # T-062 (D-124): the seeds under bench/seed/blik*/ set `[ui] chrome = "minimal"`.
        self.rig["blik_chrome"] = "minimal (bench/seed/blik*/blik/config.toml)"
        self.csv_path = self.results_dir / f"{self.rig['date']}-{self.rig['host']}{tag}.csv"
        self.proof_dir = self.results_dir / f"{self.rig['date']}-{self.rig['host']}{tag}" / "proof"

    # ---------- setup ----------
    def scratch_rmtree(self, d):
        """Delete a dir the harness itself created: it must sit under the scratch, and the scratch must carry
        the sentinel. Anything else aborts - the harness never deletes outside its own sandbox."""
        d = Path(d).resolve()
        roots = [self.scratch] + ([self.nas] if self.nas else [])
        if not inside_sandbox(d, roots):
            raise SystemExit(f"refusing to delete {d}: not inside the sandbox {' or '.join(map(str, roots))}")
        shutil.rmtree(d, ignore_errors=True)

    def resolve_set(self):
        """`--set NAME` alone means bench/images/NAME + bench/sets/NAME.toml (D-298); --images DIR reads a
        SET.toml inside DIR when there is one; --first/--second override."""
        args = self.args
        src = Path(args.images).expanduser() if args.images else IMAGES / args.set
        meta = {}
        toml_path = src / "SET.toml" if args.images else SETS / f"{args.set}.toml"
        self.set_toml = toml_path  # the manifest records the toml this run read (D-298)
        if toml_path.exists():
            meta = tomllib.loads(toml_path.read_text())
        first = args.first or meta.get("first")
        second = args.second or meta.get("second")
        if not (first and second):
            raise SystemExit(f"no --first/--second and no {toml_path}")
        if not src.is_dir():
            raise SystemExit(f"image folder {src} missing (the NAS mounted? see bench/sets/README.md)")
        return src, first, second

    def prepare_images(self):
        """Rebuild bench/scratch/img-<set>/ from the source folder: disposable copies, plain file modes (no
        chmod, ever). Safety against a stray Delete inside a viewer = the copies are throwaway and
        `check_sandbox` flags any run during which a file changed."""
        src_dir, first, second = self.resolve_set()
        for root in {self.scratch, self.img_root}:
            root.mkdir(parents=True, exist_ok=True)
            (root / SENTINEL).touch()
        if self.img_dir.exists():
            self.scratch_rmtree(self.img_dir)
        self.img_dir.mkdir(parents=True)
        for f in sorted(src_dir.glob("*")):
            if f.suffix.lower() in IMAGE_SUFFIXES and f.is_file():
                shutil.copy2(f, self.img_dir / f.name)
        self.manifest = self.snapshot_sandbox()
        self.file1 = self.img_dir / first
        self.file2 = self.img_dir / second
        for f in (self.file1, self.file2):
            if not f.exists():
                raise SystemExit(f"missing test image {f}")
        names = sorted(self.manifest)
        i1, i2 = names.index(first), names.index(second)
        if i2 != i1 + 1:
            raise SystemExit(f"{second} must directly follow {first} in name order (got {names})")
        # {index} for viewers that start at a NUMBER (nsxiv -n): they sort with strcoll under the user's
        # locale, which is NOT bytewise order (en_CA: "bafk..." < "Screenshot..."; bytes: the reverse).
        # Earned 2026-09-01: the bytewise index opened the WebP instead of the PNG in nsxiv on pics2.
        locale.setlocale(locale.LC_COLLATE, "")
        collated = sorted(names, key=locale.strxfrm)
        self.index1 = collated.index(first) + 1
        if collated.index(second) != collated.index(first) + 1:
            raise SystemExit(f"{second} must directly follow {first} under locale collation too (got {collated})")
        self.image_size = self.ref_image(self.file1).size
        log(f"set {self.set_name} from {src_dir}: {len(names)} files, {self.file1.name} {self.image_size[0]}x{self.image_size[1]} -> {self.file2.name}; locale index {self.index1}")

    def ref_image(self, path):
        """The image as the probe's reference, in file pixels. PIL cannot read HEIC, JXL or SVG (the
        formats set): those go through ImageMagick into a scratch PNG (SVG at its own size, 96 dpi)."""
        try:
            return Image.open(path)
        except Exception:  # noqa: BLE001 - any PIL refusal: decode it another way, or fail below
            png = self.scratch / f"ref-{path.name}.png"
            if not png.exists():
                sh(["magick", f"{path}[0]", f"png:{png}"], check=True)
            return Image.open(png)

    def display_rect(self):
        """The (w, h) every viewer draws images 1 and 2 over, whatever it does: fit scaled up, small
        images at 1:1 (imv, feh, nsxiv: a 1 MP JPEG is 1224x813), the EXIF turn obeyed or not. All of
        them are centred, so the probe regions go inside the smallest; for two images larger than the
        window with no turn (g80-jpeg) that is the fitted rect itself, as before."""
        ww, wh = self.ws_rect[2], self.ws_rect[3]
        rects = []
        for f in (self.file1, self.file2):
            im = self.ref_image(f)
            iw, ih = im.size
            turned = im.getexif().get(0x112, 1) in (5, 6, 7, 8)
            for w, h in ((iw, ih), (ih, iw)) if turned else ((iw, ih),):
                fit = min(ww / w, wh / h)
                rects += [(w * fit, h * fit), (w * min(1.0, fit), h * min(1.0, fit))]
        return min(r[0] for r in rects), min(r[1] for r in rects)

    def snapshot_sandbox(self):
        return {p.name: (p.stat().st_size, p.stat().st_mtime_ns) for p in self.img_dir.iterdir()}

    def check_sandbox(self):
        """After a viewer run: anything missing, added, renamed, resized or rewritten in the image dir is drift.
        Returns the list of offending names ([] = clean) and rebuilds the dir when it is not clean."""
        now = self.snapshot_sandbox()
        drift = sorted(set(now) ^ set(self.manifest)) + sorted(n for n in now if n in self.manifest and now[n] != self.manifest[n])
        if drift:
            self.drift_events += 1
            log(f"SANDBOX DRIFT: {drift} - rebuilding {self.img_dir}")
            src_dir, _, _ = self.resolve_set()
            self.scratch_rmtree(self.img_dir)
            self.img_dir.mkdir(parents=True)
            for f in sorted(src_dir.glob("*")):
                if f.suffix.lower() in IMAGE_SUFFIXES and f.is_file():
                    shutil.copy2(f, self.img_dir / f.name)
            self.manifest = self.snapshot_sandbox()
        return drift

    def xdg(self, viewer):
        base = self.scratch / "xdg" / viewer.name
        env = dict(os.environ)
        for var, sub in (("XDG_CONFIG_HOME", "config"), ("XDG_CACHE_HOME", "cache"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state")):
            d = base / sub
            d.mkdir(parents=True, exist_ok=True)
            env[var] = str(d)
        if viewer.spec.get("home"):
            # Viewers that ignore XDG_CONFIG_HOME (XnViewMP writes $HOME/.config/xnviewmp directly) get a
            # private HOME; fonts/themes still resolve from /etc and /usr.
            home = base / "home"
            (home / ".config").mkdir(parents=True, exist_ok=True)
            env["HOME"] = str(home)
            env["XDG_CONFIG_HOME"] = str(home / ".config")
        seed = HERE / "seed" / viewer.name
        if not seed.exists() and viewer.bin == "blik":
            # A blik entry under another name (bench_kit's blik-d0 .. blik-d200) gets blik's seed: without it
            # every run shows the first-run chrome question over a dimmed picture (z20, 2026-10-16: fit 0.55-0.87).
            seed = HERE / "seed" / "blik"
        # The scratch XDG dirs live across batches; `.seeded` holds the seed's digest, so a changed seed lands
        # in the next batch (a bare marker kept the old one: strip_detect never reached blik, journal 0203).
        stamp = base / ".seeded"
        digest = seed_digest(seed) if seed.exists() else None
        if digest and (not stamp.exists() or stamp.read_text().strip() != digest):
            # oculante keeps its config.json under XDG_DATA_HOME (`seed_into = "data"` in viewers.toml)
            into = env["XDG_DATA_HOME"] if viewer.spec.get("seed_into") == "data" else env["XDG_CONFIG_HOME"]
            shutil.copytree(seed, Path(into), dirs_exist_ok=True)
            stamp.write_text(digest + "\n")
        env.update(viewer.spec.get("env", {}))
        env[TOKEN_VAR] = self.token
        return env

    def workspace_setup(self):
        ws = [w for w in sway_json("get_workspaces") if w.get("focused")]
        self.ws_prev = ws[0]["name"] if ws else None
        swaymsg("workspace", self.args.workspace)
        outs = [o for o in sway_json("get_outputs") if o.get("focused")]
        self.output = outs[0]["name"]
        wsrect = [w for w in sway_json("get_workspaces") if w["name"] == self.args.workspace][0]["rect"]
        self.ws_rect = (wsrect["x"], wsrect["y"], wsrect["width"], wsrect["height"])
        # Park the pointer INSIDE the workspace, bottom-left corner: with focus_follows_mouse the viewer
        # window (tiled to the whole workspace) then owns focus; the corner is far from the probe regions.
        wx, wy, ww, wh = self.ws_rect
        swaymsg("seat", "-", "cursor", "set", str(wx + 4), str(wy + wh - 4))
        self.pick_regions()

    def pick_regions(self):
        """Choose the probe region: inside the fitted image rect, off-centre, where the reference has the
        highest local contrast (a flat sky patch would never cross STDDEV_TH). Second-best far away = confirm."""
        wx, wy, ww, wh = self.ws_rect
        iw, ih = self.image_size
        scale = min(ww / iw, wh / ih)
        fw, fh = iw * scale, ih * scale
        fx, fy = wx + (ww - fw) / 2, wy + (wh - fh) / 2
        ref = self.ref_image(self.file1).convert("L").resize((max(1, int(fw)), max(1, int(fh))), Image.BILINEAR)
        ref = np.asarray(ref, dtype=np.float32)
        dw, dh = self.display_rect()
        dx, dy = wx + (ww - dw) / 2, wy + (wh - dh) / 2
        # A tall or very wide image fits as a thin sliver (a 1342x11035 PNG is 172 px wide here): shrink
        # the region so two of them still fit inside the sliver. The probe reads the size from the tuple.
        region_px = 64 if min(dw, dh) < 200 else REGION
        # The grid over the fitted rect first (the regions every batch before 2026-10-09 used), minus what
        # falls outside the shared rect; a grid over the shared rect only when fewer than two survive.
        def square(x, y):
            """(image 1's stddev there, the square, its crop) for a square inside both the fitted image 1
            and the shared rect, else None."""
            lx, ly = int(x - fx), int(y - fy)
            if lx < 0 or ly < 0 or lx + region_px > ref.shape[1] or ly + region_px > ref.shape[0]:
                return None
            if x < dx or y < dy or x + region_px > dx + dw or y + region_px > dy + dh:
                return None
            crop = ref[ly : ly + region_px, lx : lx + region_px]
            return float(crop.std()), (x, y, region_px, region_px), crop

        cands = []
        for gx, gy, gw, gh in ((fx, fy, fw, fh), (dx, dy, dw, dh)):
            for ry in (0.2, 0.3, 0.4, 0.6, 0.7, 0.8):
                for rx in (0.15, 0.25, 0.35, 0.65, 0.75, 0.85):
                    c = square(int(gx + rx * gw - region_px / 2), int(gy + ry * gh - region_px / 2))
                    if c:
                        cands.append(c)
            if len(cands) >= 2:
                break
        cands.sort(key=lambda c: -c[0])

        def far_from(r, pool, apart):
            return [c for c in pool if c[1] != r and (abs(c[1][0] - r[0]) > apart[0] or abs(c[1][1] - r[1]) > apart[1])]

        far = (min(600, fw / 2), min(400, fh / 2))
        region = cands[0]
        confirm = (far_from(region[1], cands, far) or cands[1:])[0]
        # D-120 (T-058): both squares must hold content in image 2 too, however a viewer draws it (imv, qView
        # and feh showed pics2's second image 1:1 and the square sat on a flat patch: next was never seen).
        # Today's squares stay when they do, so earlier batches stay comparable. A pair of one picture in two
        # formats differs nowhere; its next can never be seen, so the difference does not count there.
        score = self.square_scores([c[1] for c in cands])
        differs = any(v[1] > KEEP_DIFF for v in score.values())

        def good(sq):
            return score[sq][0] > KEEP_STD and (score[sq][1] > KEEP_DIFF or not differs)

        if not (good(region[1]) and good(confirm[1])):
            old = (region[1], confirm[1])
            # A finer grid over the shared rect, and a confirm square only clear of the probe square (two
            # sizes apart): pics2's sliver has its good squares 384 px apart, under the usual 400.
            fine = [c for c in (square(int(x), int(y)) for x in np.arange(dx, dx + dw - region_px + 1, 16)
                                for y in np.arange(dy, dy + dh - region_px + 1, 32)) if c]
            score = self.square_scores([c[1] for c in cands + fine], SHIFTS)
            # D-123: the chrome frame only filters; the ranking stays the window's, so a set whose squares
            # were already moved (pics2) keeps them while they hold content in the chrome frame too.
            rank = self.square_scores([c[1] for c in cands + fine], SHIFTS, chrome=False)
            pool = [c for c in cands + fine if good(c[1])] or cands + fine
            pool.sort(key=lambda c: -rank[c[1]][0])
            region = pool[0]
            confirm = (far_from(region[1], pool, far) or far_from(region[1], pool, (2 * region_px,) * 2) or pool[1:])[0]
            log(f"probe squares moved (D-120): {old} -> {(region[1], confirm[1])}; lowest stddev over both images "
                f"{score[old[0]][0]:.1f} / {score[old[1]][0]:.1f} -> {score[region[1]][0]:.1f} / {score[confirm[1]][0]:.1f}")
            if not (good(region[1]) and good(confirm[1])):
                log("WARNING: no two squares hold content in every way a viewer may draw both images; next may go unseen")
        self.region, self.region_ref = region[1], region[2]
        self.confirm_region = confirm[1]
        self.fit_rect = (fx, fy, fw, fh)
        log(f"probe region {self.region} (ref stddev {region[0]:.1f}), confirm {self.confirm_region}; fit rect {tuple(round(v) for v in self.fit_rect)}; shared rect {round(dw)}x{round(dh)}")

    def renderings(self, path, chrome=True):
        """`path` as a viewer may draw it in the workspace: (screen x, screen y, grayscale array, frame)
        when fitted (scaled up or down) and when only scaled down (small images 1:1), as stored and, with
        an EXIF orientation other than 1, turned (D-120); in the whole window (frame "window") and, with
        `chrome`, inside a viewer's own bars (frame "chrome", CHROME px off the top and bottom, D-123)."""
        wx, wy, ww, wh = self.ws_rect
        frames = [("window", wy, wh)] + ([("chrome", wy + CHROME[0], wh - CHROME[0] - CHROME[1])] if chrome else [])
        im = self.ref_image(path)
        ims = [im] + ([ImageOps.exif_transpose(im)] if im.getexif().get(0x112, 1) != 1 else [])
        out = []
        for frame, fy, fh in frames:
            for m in ims:
                iw, ih = m.size
                fit = min(ww / iw, fh / ih)
                for w, h in dict.fromkeys((max(1, int(iw * s)), max(1, int(ih * s))) for s in (fit, min(1.0, fit))):
                    g = np.asarray(m.convert("L").resize((w, h), Image.BILINEAR), dtype=np.float32)
                    out.append((wx + (ww - w) / 2, fy + (fh - h) / 2, g, frame))
        return out

    def square_scores(self, squares, shifts=(0,), chrome=True):
        """{square: (the lowest stddev over every rendering of images 1 and 2, the lowest mean difference
        between an image-1 and an image-2 rendering in the same frame)}, each whole-window rendering also moved
        down by `shifts` px (a viewer's own bars move its picture). A square outside a rendering scores 0."""
        one, two = self.renderings(self.file1, chrome), self.renderings(self.file2, chrome)

        def crop(r, sq, dy):
            x0, y0, g, _ = r
            x, y, w, h = sq
            lx, ly = int(x - x0), int(y - y0 - dy)
            if lx < 0 or ly < 0 or lx + w > g.shape[1] or ly + h > g.shape[0]:
                return None
            return g[ly : ly + h, lx : lx + w]

        out = {}
        for sq in squares:
            stds, diffs = [], []
            for dy in shifts:
                # The chrome frame already is a viewer's bars: it is not moved again.
                p1 = [(r, crop(r, sq, dy)) for r in one if dy == 0 or r[3] == "window"]
                p2 = [(r, crop(r, sq, dy)) for r in two if dy == 0 or r[3] == "window"]
                stds += [float(c.std()) if c is not None else 0.0 for _, c in p1 + p2]
                diffs += [float(np.abs(a - b).mean()) if a is not None and b is not None else 0.0
                          for r1, a in p1 for r2, b in p2 if r1[3] == r2[3]]
            out[sq] = (min(stds), min(diffs))
        return out

    def workspace_restore(self):
        swaymsg("workspace", self.args.workspace)
        if self.ws_prev:
            swaymsg("workspace", self.ws_prev)

    def titlebar_off(self):
        """D-122 (T-060): no sway titlebar on the bench's windows on the owner's sway, as on the headless
        rig. The owner's config sets no default_border (= normal), and sway drew its 31 px titlebar on
        some windows in some runs; those mapped 5-14 ms later (journal 0114). Only windows made from now
        on change: a window the owner opens during the batch has none either. main()'s finally restores
        it; after a SIGKILL, `swaymsg default_border normal` does."""
        prev = prev_border(sway_json("get_config")["config"])
        r = sh(["swaymsg", "default_border", "none"])
        if r.returncode != 0:
            raise SystemExit(f"swaymsg default_border none failed: {(r.stdout + r.stderr).strip()}")
        self.border_prev = prev
        log(f"sway default_border none for the batch (D-122); '{prev}' again at the end")

    def titlebar_restore(self):
        if not self.border_prev:
            return
        r = sh(["swaymsg", "default_border", *self.border_prev.split()])
        if r.returncode != 0:
            log(f"WARNING: restoring sway default_border failed ({(r.stdout + r.stderr).strip()}); "
                f"run: swaymsg default_border {self.border_prev}")
        else:
            log(f"sway default_border {self.border_prev} restored")
        self.border_prev = None

    # ---------- process control ----------
    def contenders_running(self):
        """Contenders already running before the batch (the owner's own copies): DETECTED by name and
        refused in preflight, never killed."""
        names = sorted({v.bin for v in self.viewers.values()})
        found = []
        for n in names:
            if sh(["pgrep", "-x", n]).returncode == 0:
                found.append(n)
        return found

    def start_headless(self):
        """`--rig headless`: bench_kit's private sway on the display's GPU, in the owner's output mode,
        with its own Xwayland and D-Bus. Every sway / grim / probe call of this driver follows SWAYSOCK and
        WAYLAND_DISPLAY, so the driver's own environment is pointed at the rig; contenders inherit it
        (plus their scratch XDG dirs). Keys then come from bench_kit's virtual keyboard - never uinput,
        which the owner's real sway would take."""
        self.kit = bench_kit
        self.kit_rig = kit_rig_mod.Rig("blik", self.scratch / "rig")
        st = self.kit_rig.up(gui=True)
        env = self.kit_rig.driver_env()
        for k in ("WAYLAND_DISPLAY", "SWAYSOCK", "DISPLAY", "XDG_RUNTIME_DIR"):
            if env.get(k):
                os.environ[k] = env[k]
        os.environ.pop("I3SOCK", None)
        os.environ["DBUS_SESSION_BUS_ADDRESS"] = f"unix:path={self.kit_rig.rt}/bus"
        os.environ[kit_rig_mod.TOKEN] = str(self.kit_rig.rt)
        log(f"headless rig up: sway {st['gui']['mode']} on {st['gui']['render_node']}, X {st['gui']['x11']}, bench_kit {bench_kit.describe()}")

    def contender_cpus(self, mode):
        """D-116: (the CPU set every contender is pinned to, its label). `big` = the L3 domain with the
        larger cache (the 9950X3D's 96 MB CCD), `small` = the smaller one, `all` = unpinned (None). The
        driver and its probes are never pinned. The 2026-10-09 night ran unpinned on both rigs."""
        if mode == "all":
            return None, "all (unpinned)"
        sys.path.insert(0, str(KIT))
        try:
            from bench_kit.rig import ccds, parse_cpus  # noqa: PLC0415
        except ImportError as e:
            raise SystemExit(f"--cpus {mode} needs bench_kit at {KIT} (BENCH_KIT=...): {e}")
        domains = ccds()
        if len(domains) < 2:
            log(f"--cpus {mode}: one L3 domain on this machine, contenders run unpinned")
            return None, f"all (unpinned: one L3 domain, --cpus {mode})"
        pick = (max if mode == "big" else min)(domains, key=lambda k: domains[k])
        return parse_cpus(pick), f"{mode}: {pick} (L3 {domains[pick] // 1024} MB)"

    def no_net_prefix(self):
        sys.path.insert(0, str(KIT))
        try:
            from bench_kit.rig import NO_NET  # noqa: PLC0415
        except ImportError as e:
            raise SystemExit(f"--no-net needs bench_kit at {KIT} (BENCH_KIT=...): {e}")
        return list(NO_NET)

    def our_pids(self):
        """Every process of our uid whose environment carries this batch's token: the contenders and
        whatever they started (helpers, a re-exec'd binary that left the process group)."""
        needle = f"{TOKEN_VAR}={self.token}".encode()
        pids = []
        for p in Path("/proc").iterdir():
            if not p.name.isdigit() or int(p.name) == os.getpid():
                continue
            try:
                if p.stat().st_uid == os.getuid() and needle in (p / "environ").read_bytes().split(b"\0"):
                    pids.append(int(p.name))
            except OSError:
                pass
        return pids

    def sweep(self, why):
        """SIGTERM, then SIGKILL, to every process proven ours by the token. Returns how many were left."""
        pids = self.our_pids()
        if not pids:
            return 0
        names = sorted({proc_comm(p) or "?" for p in pids})
        for sig in (signal.SIGTERM, signal.SIGKILL):
            for p in pids:
                try:
                    os.kill(p, sig)
                except ProcessLookupError:
                    pass
            if wait_for(lambda: True if not self.our_pids() else None, 2.0, 0.05):
                break
        left = self.our_pids()
        log(f"sweep {why}: {len(pids)} process(es) carrying the batch token ({', '.join(names)})" + (f", {len(left)} STILL ALIVE" if left else ""))
        return len(left)

    def terminate(self, proc, viewer):
        """SIGTERM then SIGKILL to the viewer's whole process group (it was started in its own session, so
        wrappers and helpers go with it), the token sweep as a second net (never a kill by name), then wait
        until sway no longer shows a window for the pid: a surface that lingers would tile the NEXT viewer
        beside it."""
        if proc.poll() is None:
            for sig, wait in ((signal.SIGTERM, 2), (signal.SIGKILL, 2)):
                try:
                    os.killpg(proc.pid, sig)
                except ProcessLookupError:
                    break
                try:
                    proc.wait(wait)
                    break
                except subprocess.TimeoutExpired:
                    continue
        self.sweep(f"after {viewer.name}")
        gone = wait_for(lambda: True if kit_window.find(proc.pid) is None else None, 2.0, 0.02)
        if gone is None:
            log(f"{viewer.name}: a window of pid {proc.pid} is still mapped 2 s after the kill")

    def workspace_windows(self):
        """Window nodes on the bench workspace (any pid): must be empty before every launch."""
        stack = [(sway_json("get_tree"), None)]
        found = []
        while stack:
            n, ws = stack.pop()
            if n.get("type") == "workspace":
                ws = n.get("name")
            if ws == self.args.workspace and n.get("pid") and (n.get("app_id") is not None or n.get("window_properties") is not None or n.get("shell")):
                found.append(n)
            for k in ("nodes", "floating_nodes"):
                stack.extend((c, ws) for c in n.get(k, []))
        return found

    def workspace_clear(self):
        """Returns "" when the bench workspace is empty, else a note for the CSV row. Only processes proven
        ours (the batch token) are killed; any other window is the owner's and stays (the run is noted)."""
        stray = self.workspace_windows()
        if not stray:
            return ""
        desc = "; ".join(f"pid={n.get('pid')} app_id={n.get('app_id')} class={(n.get('window_properties') or {}).get('class')}" for n in stray)
        log(f"stray window(s) on workspace {self.args.workspace} before launch: {desc} - sweeping the batch's own")
        self.sweep("stray window")
        if wait_for(lambda: None if self.workspace_windows() else True, 2.0, 0.05) is None:
            return "stray window before launch (not ours, left alone): " + desc
        return ""

    # ---------- probes ----------
    def grab(self, region):
        """kit_region.grab with one retry (T-174): on z20 grim gave no frame within 2 s right after a
        swayimg run, twice in B-46 / B-48, and the whole batch ended. A second timeout raises GrabLost."""
        try:
            return kit_region.grab(region)
        except RuntimeError as first:
            log(f"grab failed ({first}); retrying once in {GRAB_RETRY_PAUSE_S:.1f} s")
            time.sleep(GRAB_RETRY_PAUSE_S)
            try:
                return kit_region.grab(region)
            except RuntimeError as second:
                raise GrabLost(f"{first}; the retry: {second}") from second

    def baseline(self, n=5):
        s = []
        for _ in range(n):
            g, _, _ = self.grab(self.region)
            s.append(g)
        return np.median(np.stack(s), axis=0)

    def detect_image(self, probe, since, base, timeout, prev_image=None, proc=None):
        """Return (t_change, t_image, gray_at_image, sample_dur_max) or None on timeout / viewer exit.
        Change = differs from `base` (the empty workspace, or the previous image); content = stddev over the
        threshold and differing from `prev_image` if given, for two consecutive samples; then the confirm
        region must also hold content (a splash or a placeholder at the centre never covers both)."""
        t_change = None
        streak = 0
        seen = 0
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            samples = probe.snapshot()
            new = [s for s in samples[seen:] if s[0] >= since]
            seen = len(samples)
            for t_mid, dur, mean, std, gray in new:
                diff = float(np.abs(gray - base).mean())
                if t_change is None and diff > CHANGE_TH:
                    t_change = t_mid
                content = std > STDDEV_TH and diff > CHANGE_TH
                if content and prev_image is not None:
                    content = float(np.abs(gray - prev_image).mean()) > CHANGE_TH
                streak = streak + 1 if content else 0
                if streak >= 2:
                    cg, _, _ = self.grab(self.confirm_region)
                    if cg.std() > STDDEV_TH:
                        return t_change, t_mid, gray, max(s[1] for s in samples[-50:])
                    streak = 0
            if proc is not None and proc.poll() is not None:
                return None
            time.sleep(0.002)
        return None

    def window_of(self, proc, timeout):
        """(node, t_map) or (None, None) on timeout - or as soon as the viewer process has exited."""
        t_end = time.monotonic() + timeout
        while time.monotonic() < t_end:
            n = kit_window.find(proc.pid)
            if n:
                return n, time.monotonic()
            if proc.poll() is not None:
                return None, None
            time.sleep(0.004)
        return None, None

    def launch(self, argv, env, proc_out):
        """Own session = own process group, so terminate() can kill wrappers (imv's shell script execs the
        real binary; others fork helpers) in one go. Pinned to `--cpus` before exec (D-116); the set is
        read back from the started process, and a mismatch stops the batch."""
        cpus = self.cpus
        pre = (lambda: os.sched_setaffinity(0, cpus)) if cpus else None
        proc = subprocess.Popen(argv, env=env, stdout=proc_out, stderr=subprocess.DEVNULL, cwd=str(self.scratch),
                                start_new_session=True, preexec_fn=pre)
        try:
            got = os.sched_getaffinity(proc.pid)
        except ProcessLookupError:
            return proc  # exited at once: window_of reports it
        want = cpus or set(range(os.cpu_count() or 1))
        if got != want:
            os.killpg(proc.pid, signal.SIGKILL)  # its own session: the group is ours
            raise SystemExit(f"FAIL: contender pid {proc.pid} runs on CPUs {sorted(got)}, --cpus {self.args.cpus} wants {sorted(want)}")
        if not self.pin_checked:
            self.pin_checked = True
            log(f"pin check: contender pid {proc.pid} allowed on {len(got)} CPUs = {self.rig['contender_cpus']}")
        if self.kit_rig and self.args.no_net:
            # bench_kit 0.3.0 (C-20, bench_kit:D-125): NO_NET put before our own Popen is not checked by the kit; this
            # reads the namespace back (loopback only) and counts it in the manifest's rig_isolation. HOME is ours on
            # purpose (the viewers' own scratch XDG dirs, xdg()). The CPUs it reads are the bench's own set under every
            # --cpus (bench_kit 0.3.2, D-136, T-434), all of them when the contenders run unpinned.
            try:
                self.kit_rig.check_contender(proc.pid, private_home=False, cpus=want)
            except RuntimeError as e:
                os.killpg(proc.pid, signal.SIGKILL)  # its own session: the group is ours
                raise SystemExit(f"FAIL: {e}")
        return proc

    # ---------- one open run ----------
    def run_open_guarded(self, viewer, cond, run, writer, **kw):
        """run_open; a GrabLost inside it (T-174) ends only that run: the viewer stopped, the batch's own
        processes swept, the sandbox checked, one invalid row with the reason, and the batch goes on.
        A capture of the probe itself that failed inside the run (bench_kit 0.4.3, its T-129) leaves a hole
        of up to 3 s in which nothing looked: every row of that run is invalid, and the next run's resume()
        starts the probe again. Only an output found powered off (`probe.over`) ends the batch."""
        self.live = None
        held, began = HeldRows(), time.monotonic()
        try:
            self.run_open(viewer, cond, run, held, **kw)
        except GrabLost as e:
            log(f"{viewer.name} run {run}: run lost: {e}")
            self.probe.resume()
            if self.live is not None:
                self.terminate(self.live, viewer)
            self.sweep("grab lost")
            self.check_sandbox()
            held.writerow([viewer.name, viewer.version(), cond, "open_t_map", "ms", run, "", "no",
                           f"run lost: {e}"])
        finally:
            self.live = None
        holes = self.probe.failed(began, time.monotonic())
        if holes:
            why = f"screen unseen: {len(holes)} failed capture(s), the first {holes[0][0] - began:.1f} s in: {holes[0][2]}"
            log(f"{viewer.name} run {run}: {why}")
            for r in held.rows:
                r[7] = "no"
                r[8] = f"{r[8]}; {why}".strip("; ")
        writer.writerows(held.rows)
        if self.probe.over:
            raise SystemExit(f"probe died: {self.probe.error}")

    def run_open(self, viewer, cond, run, writer, keys=False, dwell_ms=1500, idle=False, occluded=False, grid=False, calibrate=False, zoom=False, lut=False, riffle=False, cull=False, reach_keys=None):
        file, dir_ = self.file1, self.img_dir
        cull = cull and not grid and bool(viewer.spec.get("cull_cmd"))
        cull_config = self.cull_setup(viewer) if cull else ""
        argv = viewer.argv("grid_cmd" if grid else ("cull_cmd" if cull else "cmd"), file,
                           dir_ if not grid else self.gallery_dir, index=self.index1, cull_config=cull_config)
        if self.args.no_net:
            # No network for any contender (bench_kit NO_NET: a user + network namespace with only loopback,
            # every capability dropped; the same pid, so the window is still found by it). XnViewMP 1.11.5
            # checked for updates despite updater=0 and put an "Update" dialog over the image (headless
            # calibrate, 2026-10-08); unda's strawberry fetched lyrics the same way.
            argv = self.no_net_prefix() + argv
        if argv is None:
            return
        env = self.xdg(viewer)
        note = viewer.spec.get("note", "")
        stray = self.workspace_clear()
        if stray:
            note += "; " + stray
        if cond == "file-cold":
            for f in (self.file1, self.file2):
                sh(["dd", f"if={f}", "iflag=nocache", "count=0", "status=none"])
                res = sh(["fincore", "-b", "-n", str(f)]).stdout.split()
                if res and res[0] != "0":
                    log(f"WARNING {f.name} still has {res[0]} bytes resident after nocache")
        elif cond == "full-cold":
            # T-145: an empty cache folder per run, so the GPU's shader cache (mesa keeps it under
            # XDG_CACHE_HOME) and the viewer's own caches start cold too, not only the page cache
            cache = Path(env["XDG_CACHE_HOME"])
            self.scratch_rmtree(cache)
            cache.mkdir(parents=True)
            if self.args.full_cold_sudo:
                # the owner's own run in their terminal: sudo asks for the password once per its timeout
                if subprocess.run(["sudo", "sh", "-c", "sync; echo 3 > /proc/sys/vm/drop_caches"]).returncode != 0:
                    raise SystemExit("bench: sudo drop_caches failed; the full-cold run stops")
            else:
                print("\n>>> owner step: run   sudo sh -c 'sync; echo 3 > /proc/sys/vm/drop_caches'   then press Enter here", flush=True)
                input()
        else:
            for f in (self.file1, self.file2):
                f.read_bytes()
        # blik's stdout goes to a FILE, not a pipe: `--verbose` prints the whole resolved list before the
        # window maps (439 KB for the 10,000-file gallery), and a 64 KB pipe nobody reads until the window
        # appears blocked blik forever ("no window within 60s", T-022 check run, 2026-10-08).
        self.blik_out = self.scratch / "blik-stdout.txt"
        to_file = viewer.spec["pkg"] == "self"
        # calibrate is a smoke pass: a viewer that needs more than 15 s to show a picture is broken, and a
        # dead one must not cost a minute. Cold + first runs of the batch keep the generous limits.
        timeout = 15 if calibrate else (60 if cond in ("file-cold", "full-cold") or run == 0 else 20)
        valid = not stray
        rows = []
        cap_mark = self.probe.dur_mark()
        self.trace_keys = []  # T-152: (key, CLOCK_MONOTONIC s) of this run, for --probe-trace

        def add(metric, unit, value, extra=""):
            # A row without a value is never valid (B-30: an unseen next was written valid=yes, journal 0190).
            ok = valid and value != ""
            # T-435: a timed key that did not reach the viewer in the batch's reach launch says so in its cells
            gap = self.reach_note(viewer, REACH_OF.get(metric.split("_")[0], ""))
            rows.append([viewer.name, viewer.version(), cond, metric, unit, run, (f"{value:.3f}" if unit == "ratio" else f"{value:.1f}") if isinstance(value, float) else value, "yes" if ok else "no", "; ".join(x for x in (note, extra, gap) if x).strip("; ")])

        for attempt in (1, 2):
            # D-117: no screen capture from here until the window maps - a window shows no pixels before.
            self.probe.hold()
            base = self.baseline()
            self.probe.clear()
            t0_unix = time.time()
            t0 = time.monotonic()
            self.vram_before = kit_gpumem.devices()
            # opened fresh per launch (a relaunch starts an empty stamp file); blik keeps its own descriptor
            proc_out = open(self.blik_out, "wb") if to_file else subprocess.DEVNULL
            proc = self.launch(argv, env, proc_out)
            self.live = proc  # T-174: what run_open_guarded stops when a grab is lost
            if to_file:
                proc_out.close()
            node, t_map = self.window_of(proc, timeout)
            if node is not None or proc.poll() is None or attempt == 2:
                break
            # Exited before a window: one relaunch, recorded (a viewer racing a compositor detail).
            log(f"{viewer.name} run {run}: exited with code {proc.returncode} before a window - relaunching once")
            note += f"; relaunched after early exit code {proc.returncode}"
        self.probe.resume()  # mapped, gave up, or exited: sample again
        if node is None:
            valid = False
            why = f"exited with code {proc.returncode} before a window" if proc.poll() is not None else f"no window within {timeout}s"
            log(f"{viewer.name} run {run}: {why}")
            # T-058: what sway shows instead, and whether the X server for $DISPLAY runs (no titles).
            wins = "; ".join(f"pid={n.get('pid')} app_id={n.get('app_id')} class={(n.get('window_properties') or {}).get('class')} "
                             f"shell={n.get('shell')}" for n in self.workspace_windows()) or "none"
            log(f"{viewer.name} run {run}: windows on the bench workspace: {wins}; Xwayland for DISPLAY={os.environ.get('DISPLAY')}: "
                f"pid {xwayland_pid(os.environ.get('DISPLAY'))}")
            add("open_t_map", "ms", "", why)
            self.terminate(proc, viewer)
            self.check_sandbox()
            writer.writerows(rows)
            return
        ident = f"app_id={node.get('app_id')} class={(node.get('window_properties') or {}).get('class')} shell={node.get('shell')} rect={node['rect']['width']}x{node['rect']['height']}"
        det = self.detect_image(self.probe, t0, base, timeout, proc=proc)
        if det is None:
            valid = False
            why = f"exited with code {proc.returncode} before image content" if proc.poll() is not None else f"no image content within {timeout}s"
            log(f"{viewer.name} run {run}: {why} ({ident})")
            self.fail_shot(viewer, cond, run, "open")
            add("open_t_map", "ms", (t_map - t0) * 1000, f"{ident}; {why}")
            self.terminate(proc, viewer)
            self.check_sandbox()
            writer.writerows(rows)
            return
        t_change, t_image, gray1, dur_max = det
        usage = tree_usage(proc.pid)  # T-123: read at once, the picture just reached the screen
        usage_unix_ms = time.time() * 1000  # T-156: the read-ahead decodes that landed before this read
        add("open_t_map", "ms", (t_map - t0) * 1000, ident)
        add("open_t_change", "ms", ((t_change or t_image) - t0) * 1000, ident)
        add("open_t_image", "ms", (t_image - t0) * 1000, f"{ident}; probe_period_max={dur_max * 1000:.0f}ms")
        # NCC of the detected region against the reference under a fit mapping: an informational sanity value.
        try:
            score = kit_region.ncc(blocks(gray1), blocks(self.region_ref))
        except Exception:  # noqa: BLE001
            score = float("nan")
        add("open_ncc_fit", "ratio", score, ident)
        if usage is None:
            add("open_vmhwm", "kB", "", "the viewer's process was gone at the read")
        else:
            hwm, cpu_ms, n = usage
            add("open_vmhwm", "kB", hwm, f"VmHWM of {n} process(es) when the picture was on screen")
            add("open_cpu_ms", "ms", cpu_ms, f"CPU time of {n} process(es), spawn -> picture on screen; 10 ms steps")
        log(f"{viewer.name} {cond} run {run}: map {((t_map - t0) * 1000):.0f} change {(((t_change or t_image) - t0) * 1000):.0f} image {((t_image - t0) * 1000):.0f} ms  ncc {score:.2f}  {ident}")
        if calibrate:
            time.sleep(0.5)
            shot = self.results_dir / f"calib-{viewer.name}.jpg"
            shot.parent.mkdir(parents=True, exist_ok=True)
            sh(["grim", "-o", self.output, "-t", "jpeg", "-q", "80", str(shot)])
            count = sum(1 for n in kit_window.windows() if n["pid"] == proc.pid)
            title = kit_window.find(proc.pid) or node
            log(f"calibrate {viewer.name}: title {title.get('name')!r}; toplevels for pid: {count}; screenshot {shot}")
        if viewer.spec["pkg"] == "self":
            # blik prints its own first-paint stamp: external - internal = the probe's latency.
            stamps = self.read_first_paint(proc, 2.0)
            internal = stamps.get("unix_ms")
            if internal is not None:
                delta = (t_image - t0) * 1000 - (internal - t0_unix * 1000)
                add("probe_delta_internal", "ms", delta, "external t_image minus blik's own first-paint stamp")
                log(f"blik internal first-paint +{internal - t0_unix * 1000:.0f} ms; probe saw it {delta:+.0f} ms later")
                # The O-13 split of that open (all from blik's --verbose stamps, ms since its main()):
                # blik's own start, the toolkit's steps (journal 0104; builds up to 0.6.53 only, T-017) up to
                # App::new, the first ui() frame, then decode / scale / upload of image 1.
                # `desc`, not `note`: the loop variable used to overwrite the run's note for every later row
                for key, metric, desc in (
                    ("t_run_native", "blik_t_run_native", "ms from main() to eframe::run_native (blik's own start: config, file list)"),
                    ("t_event_loop", "blik_t_event_loop", "ms from main() to the winit event loop (Wayland connection)"),
                    ("t_window", "blik_t_window", "ms from main() to the window created (its first configure)"),
                    ("t_wgpu_instance", "blik_t_wgpu_instance", "ms from main() to the wgpu instance (Vulkan loader, ICDs, layers)"),
                    ("t_wgpu_device", "blik_t_wgpu_device", "ms from main() to surface + adapter + device + surface configured"),
                    ("t_integration", "blik_t_integration", "ms from main() to eframe's EpiIntegration::new done"),
                    ("t_egui_winit", "blik_t_egui_winit", "ms from main() to egui_winit::State::new done (clipboard, input state)"),
                    ("t_app_new", "blik_t_app_new", "ms from main() to App::new (eframe + wgpu init done)"),
                    ("t_first_frame", "blik_t_first_frame", "ms from main() to the first ui() frame"),
                    ("decode_ms", "blik_decode_ms", "decode() wall time of the first image (worker thread)"),
                    ("read_ms", "blik_read_ms", "the part of decode_ms spent reading the first image's file (T-371)"),
                    ("scale_ms", "blik_scale_ms", "fit-scale wall time of the first image (worker thread)"),
                    ("upload_ms", "blik_upload_ms", "max_tex downscale + ColorImage + load_texture of the first image (UI thread)"),
                ):
                    if key in stamps:
                        add(metric, "ms", stamps[key], desc)
                # T-156: read-ahead decodes (blik's `landed ... center=0` lines) that landed before the peak read;
                # testpc's formats peak falls into two modes per run, the lead being this race (B-36)
                ahead = self.landed_before(usage_unix_ms)
                if ahead is not None:
                    add("open_ahead_done", "count", ahead, "read-ahead decodes landed before the open_vmhwm read (T-156)")
                if "decode_ms" in stamps:
                    log("blik stamps: " + " ".join(f"{k}={stamps[k]:.0f}" for k in ("t_run_native", "t_event_loop", "t_window", "t_wgpu_instance", "t_wgpu_device", "t_integration", "t_egui_winit", "t_app_new", "t_first_frame", "mono_ms", "decode_ms", "read_ms", "scale_ms", "upload_ms") if k in stamps))
        if reach_keys:
            # T-435: this launch only sends each timed key once (bench_kit.reach); no timed part runs in it
            self.run_reach(viewer, cond, run, proc, reach_keys, rows)
            self.terminate(proc, viewer)
            drift = self.check_sandbox()
            for r in rows if drift else ():
                r[7] = "no"
                r[8] = (r[8] + "; sandbox drift: " + " ".join(drift)).strip("; ")
            writer.writerows(rows)
            return
        if run == 1 and not grid:
            time.sleep(0.3)
            self.proof_dir.mkdir(parents=True, exist_ok=True)
            sh(["grim", "-o", self.output, "-t", "jpeg", "-q", "70", str(self.proof_dir / f"{viewer.name}-{cond}-open.jpg")])
        skip = (viewer.spec.get("skip_next") or {}).get(self.file1.name) if keys and not grid else None
        if skip:
            # T-058: a recorded exclusion (bench/viewers.toml skip_next), not a 10 s wait for a key the viewer drops
            log(f"{viewer.name} run {run}: next not measured after {self.file1.name} (skip_next: {skip})")
            rows.append([viewer.name, viewer.version(), cond, "next_t_image", "ms", run, "", "no", f"skip_next: {skip}"])
        elif keys and not grid:
            self.run_next(viewer, cond, run, proc, gray1, dwell_ms, add, timeout=8 if calibrate else 10)
        if idle and not grid:
            self.run_idle(viewer, cond, run, proc, add, occluded)
        if zoom and not grid and viewer.zoom_key:
            self.run_zoom(viewer, run, proc, add)
        if lut and not grid and viewer.spec["pkg"] == "self":
            self.run_lut(viewer, run, proc, add)
        if riffle and not grid:
            self.run_riffle(viewer, run, proc, add)
        if cull:
            self.run_cull(viewer, cond, run, proc, gray1, dwell_ms, add)
        durs = self.probe.durs_since(cap_mark)
        if self.args.probe_trace:
            # T-152: the probe's own frame times, to tell a viewer that never drew from a probe that never looked
            line = {"viewer": viewer.name, "cond": cond, "run": run,
                    "keys": [(k, round((t - cap_mark) * 1000, 1)) for k, t in self.trace_keys],
                    "samples": self.probe.trace_since(cap_mark)}
            with open(self.csv_path.with_suffix(".probe.jsonl"), "a") as fh:
                fh.write(json.dumps(line) + "\n")
        if durs:
            # T-076: the median grim duration of this run's samples (the last-50 max stays in the notes)
            add("probe_capture_ms", "ms", statistics.median(durs) * 1000, f"n={len(durs)}")
        self.terminate(proc, viewer)
        drift = self.check_sandbox()
        if drift:
            for r in rows:
                r[7] = "no"
                r[8] = (r[8] + "; sandbox drift: " + " ".join(drift)).strip("; ")
        writer.writerows(rows)

    def print_quick_tables(self):
        """The regression preset's answer: open / next / RSS medians per viewer from this run's CSV, plus
        blik's own stamps, printed to the terminal (plot.py's table code, no chart files)."""
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import plot  # noqa: PLC0415 - sibling module, imported late so bench.py never needs it otherwise
        _header, rows = plot.load(str(self.csv_path))
        data, invalid, versions = plot.aggregate(rows)
        for metric in ("open_t_image", "open_t_map", "next_t_image", "idle_rss", "open_vmhwm", "open_cpu_ms", "next_vmhwm", "next_cpu_ms"):
            if metric in data:
                print(plot.table(metric, data[metric], invalid, versions))
        stamps = [r for r in rows if r["viewer"] == "blik" and r["metric"].startswith("blik_") and r["valid"] == "yes"]
        if stamps:
            by = {}
            for r in stamps:
                by.setdefault(r["metric"], []).append(float(r["value"]))
            print("blik stamps (warm medians, ms): " + " ".join(f"{m[5:]}={statistics.median(v):.0f}" for m, v in sorted(by.items())))

    def fail_shot(self, viewer, cond, run, what):
        """T-058: a screenshot of the output when detection failed (no image content / next not seen),
        so the cause is read off the screen, not guessed. Next to the proof shots, gitignored."""
        self.proof_dir.mkdir(parents=True, exist_ok=True)
        shot = self.proof_dir / f"fail-{viewer.name}-{cond}-r{run}-{what}.jpg"
        sh(["grim", "-o", self.output, "-t", "jpeg", "-q", "70", str(shot)])
        log(f"{viewer.name} run {run}: failure screenshot {shot} (probe region {self.region}, confirm {self.confirm_region})")

    def read_first_paint(self, proc, timeout):
        """Read blik's --verbose stamps up to the first-paint line. Returns a dict: `unix_ms` + `mono_ms` +
        `decode_ms` / `scale_ms` / `upload_ms` from the first-paint line, and every `blik: t_<step>=` line
        before it (ms since blik's main(): t_run_native, t_app_new, t_first_frame; builds up to 0.6.53 also
        print the vendored eframe's t_event_loop / t_window / t_wgpu_instance / t_wgpu_device / t_integration /
        t_egui_winit, gone with T-017, D-212); empty when the line never came."""
        end = time.monotonic() + timeout
        seen = 0
        while time.monotonic() < end:
            buf = self.blik_out.read_bytes()
            if len(buf) > seen:
                seen = len(buf)
                stamps = {}
                for line in buf.decode(errors="replace").splitlines():
                    if line.startswith("blik: t_"):
                        key, _, val = line[len("blik: "):].partition("=")
                        try:
                            stamps[key] = float(val.split()[0])
                        except (ValueError, IndexError):
                            pass
                    if "first-paint unix_ms=" in line:
                        for field in line.split("first-paint", 1)[1].split():
                            key, _, val = field.partition("=")
                            try:
                                stamps[key] = float(val)
                            except ValueError:
                                pass
                        return stamps
            time.sleep(0.01)
        return {}

    def landed_before(self, unix_ms):
        """How many read-ahead decodes blik reported landed (`blik: landed unix_ms=... center=0`, T-156) at or
        before `unix_ms`; None for a blik that prints no such line (before T-156)."""
        lines = [line for line in self.blik_out.read_bytes().decode(errors="replace").splitlines()
                 if line.startswith("blik: landed ")]
        if not lines:
            return None
        n = 0
        for line in lines:
            f = dict(field.partition("=")[::2] for field in line.split()[2:])
            try:
                if f.get("center") == "0" and float(f["unix_ms"]) <= unix_ms:
                    n += 1
            except (KeyError, ValueError):
                continue
        return n

    def picture_landed(self, n):
        """T-153: blik's first `landed` line (T-156) for picture `n` (2, 3, ...) as (unix_ms at the end,
        decode_ms, center): ids are minted in list order, so picture n is picture 1's id + n - 1 (picture 1 =
        the first center=1 line); None when blik printed no such line."""
        rows = []
        for line in self.blik_out.read_bytes().decode(errors="replace").splitlines():
            if line.startswith("blik: landed "):
                f = dict(field.partition("=")[::2] for field in line.split()[2:])
                try:
                    rows.append((int(f["id"]), float(f["unix_ms"]), float(f["decode_ms"]), f["center"] == "1"))
                except (KeyError, ValueError):
                    continue
        first = next((r for r in rows if r[3]), None)
        if first is None:
            return None
        return next(((end, ms, center) for i, end, ms, center in rows if i == first[0] + n - 1), None)

    def run_reach(self, viewer, cond, run, proc, keys, rows):
        """T-435 (bench_kit.reach, bench_kit:D-129): each key the batch times, sent once in a launch of its own
        before the timed runs, so a key the viewer ignores is a named MISSING row, never an empty timed cell.
        `keys`: {name: key}. A cull key's move is undone before the sandbox check, as run_cull does."""
        from bench_kit import reach  # noqa: PLC0415 - only a batch that times keys needs it
        if kit_window.focused_pid() != proc.pid:
            found = [reach.Key(viewer.name, k, "not sent", None, "focus is not on the viewer") for k in keys]
        else:
            found = reach.check(viewer.name, keys, self.keys.tap, self.probe, alive=lambda: proc.poll() is None)
        if "cull" in keys:
            restore_culled(self.file1, self.scratch / "cull" / "target" / self.file1.name)
        for r in reach.rows(found, version=viewer.version(), condition=cond, run=run):
            rows.append([viewer.name, r["version"], r["condition"], r["metric"], r["unit"], r["run"], r["value"], r["valid"], r["note"]])
        self.reach_found[viewer.name] = {k.key: k for k in found}
        for k in found:
            log(f"{viewer.name} reach: {k.key} ({keys[k.key]}) {k.state}" + (f" in {k.ms:.0f} ms" if k.ms is not None else f": {k.note}"))

    def reach_note(self, viewer, name):
        """The note a timed cell carries when its key did not reach the viewer in the batch's reach launch."""
        k = self.reach_found.get(viewer.name, {}).get(name)
        return "" if k is None or k.state == "reached" else f"reach: {name} {k.state}"

    def run_next(self, viewer, cond, run, proc, gray1, dwell_ms, add, timeout=10):
        time.sleep(dwell_ms / 1000)
        if kit_window.focused_pid() != proc.pid:
            log(f"{viewer.name} run {run}: focus is not on the viewer - no key sent")
            add("next_t_image", "ms", "", f"dwell={dwell_ms}; focus guard failed")
            return
        base = self.grab(self.region)[0]
        self.probe.clear()
        before = tree_usage(proc.pid)
        key_unix_ms = time.time() * 1000  # T-153: against blik's `landed` stamps (unix ms)
        t_key = time.monotonic()
        self.trace_keys.append(("next", t_key))
        try:
            self.keys.tap(viewer.next_key)
        except Exception as ex:  # noqa: BLE001
            add("next_t_image", "ms", "", f"dwell={dwell_ms}; key injection failed: {ex}")
            return
        t_key_done = time.monotonic()
        det = self.detect_image(self.probe, t_key, base, timeout, prev_image=gray1, proc=proc)
        if det is None:
            why = f"exited with code {proc.returncode} after the key" if proc.poll() is not None else f"no change within {timeout}s"
            add("next_t_image", "ms", "", f"dwell={dwell_ms}; key={viewer.next_key}; {why}")
            log(f"{viewer.name} run {run}: next-image not detected ({why})")
            self.fail_shot(viewer, cond, run, "next")
            return
        _, t_img, gray2, dur_max = det
        after = tree_usage(proc.pid)
        add("next_t_image", "ms", (t_img - t_key) * 1000, f"dwell={dwell_ms}; key={viewer.next_key}; tap={(t_key_done - t_key) * 1000:.0f}ms; probe_period_max={dur_max * 1000:.0f}ms")
        if before is None or after is None:
            add("next_vmhwm", "kB", "", "the viewer's process was gone at a read")
        else:
            add("next_vmhwm", "kB", after[0], f"VmHWM of {after[2]} process(es) when the next picture was on screen")
            add("next_cpu_ms", "ms", after[1] - before[1], "CPU time of the tree, key -> next picture on screen; 10 ms steps")
        log(f"{viewer.name} {cond} run {run}: next {((t_img - t_key) * 1000):.0f} ms (dwell {dwell_ms})")
        # A third image within 1 s would mean auto-repeat / a double advance.
        time.sleep(1.0)
        g3 = self.grab(self.region)[0]
        if float(np.abs(g3 - gray2).mean()) > CHANGE_TH:
            add("next_t_image", "ms", "", "content changed again within 1 s (auto-repeat?) - run suspect")
        # T-153: read after the 1 s settle, so a read-ahead that starts at the key has landed
        if viewer.spec["pkg"] == "self":
            p2 = self.picture_landed(2)
            if p2 is not None:
                end, decode_ms, center = p2
                add("next_p2_start_ms", "ms", end - decode_ms - key_unix_ms,
                    "T-153: picture 2's decode start (its landed stamp minus decode_ms) minus the key; < 0 = before")
                add("next_p2_end_ms", "ms", end - key_unix_ms, "T-153: picture 2's decode end (landed stamp) minus the key")
                add("next_p2_ahead", "count", 0 if center else 1,
                    "T-153: 1 = picture 2 was decoded as read-ahead, 0 = only as the picture on screen")
            p3 = self.picture_landed(3)
            if p3 is not None:
                add("next_p3_start_ms", "ms", p3[0] - p3[1] - key_unix_ms,
                    "T-153: picture 3's read-ahead decode start minus the key; > 0 = after it, its CPU inside next_cpu_ms")

    def cpu_sample(self, pid, secs):
        def ticks():
            st = Path(f"/proc/{pid}/stat").read_text()
            fields = st[st.rindex(")") + 2 :].split()
            return int(fields[11]) + int(fields[12])

        clk = os.sysconf("SC_CLK_TCK")
        a = ticks()
        t0 = time.monotonic()
        time.sleep(secs)
        b = ticks()
        el = time.monotonic() - t0
        rss = ""
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                rss = int(line.split()[1])
        return (b - a) / clk / el * 100, rss

    def run_idle(self, viewer, cond, run, proc, add, occluded):
        self.probe.paused.set()
        try:
            self._run_idle(viewer, cond, run, proc, add, occluded)
        finally:
            self.probe.resume()

    def _run_idle(self, viewer, cond, run, proc, add, occluded):
        time.sleep(3.0)
        cpu, rss = self.cpu_sample(proc.pid, self.args.idle_secs)
        add("idle_cpu", "pct", cpu, f"{self.args.idle_secs}s after a 3s settle")
        add("idle_rss", "kB", rss, "VmRSS after the idle window")
        self.add_gpu_mem("idle", viewer, run, proc, add)
        if self.args.panel_idle and viewer.panel_key:
            if kit_window.focused_pid() != proc.pid:
                add("panel_idle_cpu", "pct", "", "focus guard failed before the panel key")
            else:
                self.keys.tap(viewer.panel_key)
                time.sleep(2.0)
                cpu, rss = self.cpu_sample(proc.pid, self.args.idle_secs)
                add("panel_idle_cpu", "pct", cpu, f"{self.args.idle_secs}s with the side panel open (key={viewer.panel_key})")
                add("panel_idle_rss", "kB", rss, "VmRSS with the side panel open")
                log(f"{viewer.name} run {run}: panel idle cpu {cpu:.1f}%")
                self.keys.tap(viewer.panel_key)  # closed again: the occluded sample below is the plain view
        if occluded:
            swaymsg("workspace", self.ws_prev or "1")
            time.sleep(1.0)
            cpu, _ = self.cpu_sample(proc.pid, self.args.idle_secs)
            swaymsg("workspace", self.args.workspace)
            add("occluded_cpu", "pct", cpu, f"{self.args.idle_secs}s on a hidden workspace")
            log(f"{viewer.name} run {run}: occluded cpu {cpu:.1f}%")

    def add_gpu_mem(self, phase, viewer, run, proc, add):
        """`<phase>_vram` / `_gtt` from fdinfo (valid=no-style note when above the card's total) and
        `<phase>_vram_dev_delta` = device VRAM used now minus just before the launch, per device that
        moved by more than 1 MiB (other processes add noise; the owner keeps the rig quiet)."""
        vram, gtt = kit_gpumem.process_kib(proc.pid)
        now = kit_gpumem.devices()
        card_max = max((t for _u, t in now.values()), default=0) // 1024
        if vram is None:
            add(f"{phase}_vram", "kB", "", "fdinfo not readable")
        else:
            odd = "; IMPLAUSIBLE: above the largest card's VRAM" if card_max and vram > card_max else ""
            add(f"{phase}_vram", "kB", float(vram), "resident VRAM over the process's DRM clients (fdinfo)" + odd)
            add(f"{phase}_gtt", "kB", float(gtt), "resident GTT (system RAM mapped for the GPU), same source")
        deltas = []
        for dev, (used, _total) in now.items():
            before = self.vram_before.get(dev, (used, 0))[0]
            d = (used - before) / 1024
            add(f"{phase}_vram_dev_delta", "kB", float(d), f"device {dev}: VRAM used now minus before the launch (sysfs)")
            deltas.append(f"{dev} {d / 1024:+.0f} MB")
        log(f"{viewer.name} run {run}: {phase} fdinfo vram {(vram or 0) / 1024:.0f} MB gtt {(gtt or 0) / 1024:.0f} MB; device delta " + ", ".join(deltas))

    def run_zoom(self, viewer, run, proc, add, timeout=5.0):
        """`--zoom-steps` taps of the zoom key, each after the screen settled: key -> the probe region
        changes, per step; the process CPU time over the whole sequence per step; GPU memory after."""
        if kit_window.focused_pid() != proc.pid:
            log(f"{viewer.name} run {run}: focus is not on the viewer - no zoom key sent")
            add("zoom_step", "ms", "", "focus guard failed")
            return
        clk = os.sysconf("SC_CLK_TCK")

        def ticks():
            st = Path(f"/proc/{proc.pid}/stat").read_text()
            f = st[st.rindex(")") + 2 :].split()
            return int(f[11]) + int(f[12])

        t_cpu = ticks()
        steps = 0
        for step in range(self.args.zoom_steps):
            time.sleep(0.4)
            if kit_window.focused_pid() != proc.pid:
                add("zoom_step", "ms", "", f"step {step}: focus guard failed")
                break
            ms = self.key_to_change(viewer.zoom_key, timeout)
            if ms is None:
                add("zoom_step", "ms", "", f"step {step}: no change within {timeout}s")
                continue
            steps += 1
            add("zoom_step", "ms", ms, f"step {step}; key={viewer.zoom_key}")
        if steps:
            cpu_ms = (ticks() - t_cpu) / clk * 1000 / steps
            add("zoom_cpu", "ms", cpu_ms, "process CPU time per zoom step (incl. the 0.4 s settle)")
            log(f"{viewer.name} run {run}: {steps} zoom steps, cpu {cpu_ms:.0f} ms/step")
            self.add_gpu_mem("zoom", viewer, run, proc, add)

    def key_to_change(self, key, timeout):
        """Tap `key` and wait for the probe region to differ from what it showed before the key: ms from the
        key to the mid-point of the first changed sample, None when nothing changed within `timeout` s."""
        base = self.grab(self.region)[0]
        self.probe.clear()
        t_key = time.monotonic()
        self.keys.tap(key)
        seen = 0
        while time.monotonic() < t_key + timeout:
            samples = self.probe.snapshot()
            for t_mid, _dur, _mean, _std, gray in samples[seen:]:
                if t_mid >= t_key and float(np.abs(gray - base).mean()) > CHANGE_TH:
                    return (t_mid - t_key) * 1000
            seen = len(samples)
            time.sleep(0.002)
        return None

    def repeat_info(self):
        """(repeat_delay ms, repeat_rate per s) sway gives the keyboard the bench types on (T-146): the
        kit's virtual keyboard on its rig, bench_kit's uinput device on a screen; None when sway lists
        neither."""
        for dev in sway_json("get_inputs"):
            if dev.get("type") != "keyboard" or "repeat_rate" not in dev:
                continue
            name = (dev.get("name") or "") + " " + (dev.get("identifier") or "")
            if ("virtual" in name.lower()) if self.kit_rig else ("bench-kit-keyboard" in name):
                return dev["repeat_delay"], dev["repeat_rate"]
        return None

    def run_riffle(self, viewer, run, proc, add, hold=10.0, settle=3.0, timeout=20.0):
        """T-146 (DESIGN 23): the next key held `hold` s; the probe region's changes during the hold and
        until `settle` s pass without one (at most `timeout` s after key up)."""
        if "+" in viewer.next_key:
            add("riffle_pps", "per_s", "", f"next key {viewer.next_key} has a modifier: not held")
            return
        rep = self.repeat_info()
        if rep:
            # a hold that makes more keys than the folder has pictures ends at the last one for a viewer that
            # stops there (blik; swayimg and qView wrap): the riffle would measure the folder, not the viewer
            delay, rate = rep
            planned = 1 + max(0, int((hold - delay / 1000) * rate))
            pics = sum(1 for p in self.img_dir.iterdir() if p.suffix.lower() in IMAGE_SUFFIXES)
            if planned >= pics:
                add("riffle_pps", "per_s", "", f"the hold makes {planned} keys, the folder has {pics} pictures: "
                    "use a bigger set (public-riffle has 300)")
                log(f"{viewer.name} run {run}: riffle refused: {planned} keys over {pics} pictures")
                return
        time.sleep(1.5)
        if kit_window.focused_pid() != proc.pid:
            add("riffle_pps", "per_s", "", "focus guard failed before the hold")
            return
        before = tree_usage(proc.pid)
        is_blik = viewer.spec["pkg"] == "self"
        n_shown0 = self.blik_shown()[0] if is_blik else 0
        out_at = self.blik_out.stat().st_size if is_blik else 0  # T-175: blik's lines from here on
        self.probe.clear()
        t_down = time.monotonic()
        unix_down_ms = time.time() * 1000
        self.keys.tap(viewer.next_key, hold=hold)
        t_up = time.monotonic()
        last_change = t_up
        changes = []  # t_mid of each sample that differs from the one before it
        prev, seen = None, 0
        while True:
            samples = self.probe.snapshot()
            for t_mid, _dur, _mean, _std, gray in samples[seen:]:
                if prev is not None and t_mid >= t_down and float(np.abs(gray - prev).mean()) > CHANGE_TH:
                    changes.append(t_mid)
                    if t_mid > t_up:
                        last_change = t_mid
                prev = gray
            seen = len(samples)
            now = time.monotonic()
            if now - max(last_change, t_up) >= settle or now - t_up >= timeout:
                break
            time.sleep(0.01)
        after = tree_usage(proc.pid)
        durs = [d for _t, d, _m, _s, _g in self.probe.snapshot()]
        period = statistics.median(durs) * 1000 if durs else 0.0
        during = [c for c in changes if c <= t_up]
        held = t_up - t_down
        add("riffle_pps", "per_s", len(during) / held,
            f"T-146: probe changes during the {held:.1f} s hold, per s; probe sample median {period:.0f} ms")
        if rep:
            delay, rate = rep
            keys = 1 + max(0, int((held - delay / 1000) * rate))
            add("riffle_keys", "count", keys, f"key events the hold makes: repeat_delay {delay} ms, repeat_rate {rate}/s")
            add("riffle_skipped", "count", max(0, keys - len(changes)),
                "keys minus the changes seen (a change the probe missed counts as skipped)")
            gaps = [b - a for a, b in zip([t_down] + during, during)]
            late = sum(1 for g in gaps if g > 2 / rate)
            add("riffle_late", "count", late, f"gaps over two key intervals ({2000 / rate:.0f} ms) during the hold")
            if gaps:
                add("riffle_gap_p95_ms", "ms", sorted(gaps)[int(0.95 * (len(gaps) - 1))] * 1000, "the gaps between changes during the hold")
        else:
            add("riffle_keys", "count", "", "sway lists no repeat_rate for the bench's keyboard")
        add("riffle_settle_ms", "ms", (last_change - t_up) * 1000, "key up -> the last change (0 = none after it)")
        if before and after:
            add("riffle_vmhwm_kb", "kB", after[0] - before[0], f"VmHWM growth over the riffle (before {before[0]} kB)")
            add("riffle_cpu_ms", "ms", after[1] - before[1], "CPU time of the tree over the hold and the settle")
        if viewer.spec["pkg"] == "self":
            n_shown, last_pos = self.blik_shown()
            add("riffle_shown_blik", "count", n_shown - n_shown0, f"blik's own `showing` lines over the riffle; the last at {last_pos}")
        # T-175: the per-picture record beside the CSV (counts and timings only, never a path)
        line = {"viewer": viewer.name, "run": run, "held_s": round(held, 3), "repeat": list(rep) if rep else None,
                "changes_ms": [round((c - t_down) * 1000, 1) for c in changes]}
        if is_blik:
            with open(self.blik_out, "rb") as fh:
                fh.seek(out_at)
                line["blik"] = riffle_lines(fh.read().decode(errors="replace"), unix_down_ms)
        with open(self.csv_path.with_suffix(".riffle.jsonl"), "a") as fh:
            fh.write(json.dumps(line) + "\n")
        log(f"{viewer.name} run {run}: riffle {len(during) / held:.1f}/s, {len(changes)} changes, settle "
            f"{(last_change - t_up) * 1000:.0f} ms, keys {rep}")

    def cull_setup(self, viewer):
        """T-067 part 3: the run's config file (the viewer's seed config plus its `cull_config`) and an empty
        target folder on the scratch's own filesystem, so the move is a rename. Returns the config's path."""
        cull = self.scratch / "cull"
        target = cull / "target"
        self.scratch_rmtree(target) if target.exists() else None
        target.mkdir(parents=True)
        # the seed the run's XDG config holds (env_for: the viewer's own, a blik entry falls back to blik's)
        seed = HERE / "seed" / viewer.name
        if not seed.exists() and viewer.bin == "blik":
            seed = HERE / "seed" / "blik"
        seed = seed / viewer.bin / "config.toml"
        text = seed.read_text() if seed.exists() else ""
        conf = cull / f"{viewer.name}.toml"
        conf.write_text(text + "\n# T-067 part 3: the cull run\n" + viewer.spec["cull_config"].replace("{cull_dir}", str(target)))
        return conf

    def run_cull(self, viewer, cond, run, proc, gray1, dwell_ms, add, timeout=10):
        """T-067 part 3 (DESIGN 33): the cull key on the picture on screen; the file gone from the folder (and in
        the target), then the next picture's content on screen; the file goes back before the sandbox check."""
        src = self.file1
        dst = self.scratch / "cull" / "target" / src.name
        time.sleep(dwell_ms / 1000)
        if kit_window.focused_pid() != proc.pid:
            add("cull_t_image", "ms", "", f"dwell={dwell_ms}; focus guard failed")
            return
        base = self.grab(self.region)[0]
        self.probe.clear()
        before = tree_usage(proc.pid)
        t_key = time.monotonic()
        self.trace_keys.append(("cull", t_key))
        try:
            self.keys.tap(viewer.cull_key)
        except Exception as ex:  # noqa: BLE001
            add("cull_t_image", "ms", "", f"key injection failed: {ex}")
            return
        moved = wait_moved(src, dst, t_key, timeout)
        add("cull_moved_ms", "ms", "" if moved is None else (moved - t_key) * 1000,
            f"key {viewer.spec['cull_key']} -> the file gone from the folder and in the target (a rename on one filesystem)"
            if moved is not None else f"the file did not move within {timeout} s")
        det = self.detect_image(self.probe, t_key, base, timeout, prev_image=gray1, proc=proc)
        if det is None:
            why = f"exited with code {proc.returncode} after the key" if proc.poll() is not None else f"no change within {timeout}s"
            add("cull_t_image", "ms", "", f"dwell={dwell_ms}; {why}")
            log(f"{viewer.name} run {run}: the picture after the cull not detected ({why})")
            self.fail_shot(viewer, cond, run, "cull")
        else:
            _, t_img, _gray2, dur_max = det
            after = tree_usage(proc.pid)
            add("cull_t_image", "ms", (t_img - t_key) * 1000,
                f"key {viewer.spec['cull_key']} -> the next picture on screen; probe_period_max={dur_max * 1000:.0f}ms")
            if before and after:
                add("cull_cpu_ms", "ms", after[1] - before[1], "CPU time of the tree, key -> next picture on screen; 10 ms steps")
            log(f"{viewer.name} {cond} run {run}: cull moved {((moved or t_key) - t_key) * 1000:.0f} ms, next on screen "
                f"{(t_img - t_key) * 1000:.0f} ms")
        restore_culled(src, dst)

    def blik_shown(self):
        """blik's `showing` lines so far (one per picture uploaded first, --verbose) and the last one's place
        in the list ("17/200"), from its stdout file."""
        n, pos = 0, ""
        for line in self.blik_out.read_bytes().decode(errors="replace").splitlines():
            if line.startswith("blik: showing "):
                n += 1
                m = re.search(r" \((\d+/\d+)\) ", line)
                pos = m.group(1) if m else pos
        return n, pos

    def lut_stamps(self):
        """blik's `blik: lut NAME WxH MS ms` lines (T-093, `--verbose`) as (width, height, ms)."""
        out = []
        for line in self.blik_out.read_bytes().decode(errors="replace").splitlines():
            f = line.split()
            if len(f) == 6 and f[:2] == ["blik:", "lut"] and f[5] == "ms" and "x" in f[3]:
                try:
                    w, h = (int(v) for v in f[3].split("x"))
                    out.append((w, h, float(f[4])))
                except ValueError:
                    continue
        return out

    def run_lut(self, viewer, run, proc, add, timeout=5.0):
        """T-167: shift+l with an inverting 17-point LUT, key -> the probe region changes, twice: on the fit
        copy, then after one zoom step (`=`, past the fit copy: blik decodes the full picture). blik's own
        stamp (the LUT's wall time on the window thread, and the size it ran on) beside each; shift+l again
        turns it off between the two. Needs the kit's keyboard (shift); the DP-1 uinput keys send none."""
        if not self.kit_rig:
            add("lut_fit_ms", "ms", "", "--lut needs the kit's rig keyboard (shift+l)")
            return
        luts = self.scratch / "xdg" / viewer.name / "config" / "blik" / "luts"
        luts.mkdir(parents=True, exist_ok=True)
        cube = luts / "invert.cube"
        if not cube.exists():
            steps = [i / 16 for i in range(17)]
            cube.write_text("LUT_3D_SIZE 17\n" + "".join(f"{1 - r:.6f} {1 - g:.6f} {1 - b:.6f}\n" for b in steps for g in steps for r in steps))
        for phase in ("fit", "zoom"):
            time.sleep(0.6)
            if phase == "zoom":
                if kit_window.focused_pid() != proc.pid:
                    add("lut_zoom_ms", "ms", "", "focus guard failed before the zoom key")
                    return
                self.keys.tap("equal")
                time.sleep(2.0)  # the full decode lands (about 100 ms) and uploads
            if kit_window.focused_pid() != proc.pid:
                add(f"lut_{phase}_ms", "ms", "", "focus guard failed before shift+l")
                return
            n0 = len(self.lut_stamps())
            ms = self.key_to_change("shift+l", timeout)
            # zoomed in, 0.6.55 puts the LUT on the fit copy first and again when the full decode lands
            # (about 0.6 s later): every stamp of this press is a row, in order
            time.sleep(1.5)
            new = self.lut_stamps()[n0:]
            sizes = ", ".join(f"{w}x{h}" for w, h, _ in new) or "none"
            add(f"lut_{phase}_ms", "ms", "" if ms is None else ms,
                f"T-167: shift+l -> the inverted picture on screen ({phase}); blik's stamps {sizes}")
            for k, (w, h, sms) in enumerate(new[:2]):
                add(f"lut_{phase}_stamp{k + 1}_ms", "ms", sms,
                    f"T-167: blik's own LUT time on the window thread, its {k + 1}. for this press, {w}x{h}")
            log(f"{viewer.name} run {run}: lut {phase} {'-' if ms is None else f'{ms:.0f}'} ms, stamps {new}")
            time.sleep(0.6)
            if kit_window.focused_pid() != proc.pid:
                return
            self.key_to_change("shift+l", timeout)  # off again: the plain picture back

    # ---------- top level ----------
    def preflight(self):
        free = min(shutil.disk_usage(r).free for r in {self.scratch, self.img_root}) / 2**30
        load = os.getloadavg()[0]
        running = self.contenders_running()
        fs = sh(["stat", "-f", "-c", "%T", str(self.scratch)]).stdout.strip()
        log(f"scratch {self.scratch} fs={fs} free={free:.1f}G load1={load:.2f} governor={self.rig['governor']}")
        up_d = float(Path("/proc/uptime").read_text().split()[0]) / 86400
        mem = dict(l.split(":", 1) for l in Path("/proc/meminfo").read_text().splitlines() if ":" in l)
        swap_mb = (int(mem["SwapTotal"].split()[0]) - int(mem["SwapFree"].split()[0])) // 1024
        if up_d > 1 or swap_mb > 0:
            # journal 0142: on DP-1 every viewer's screen time grows with uptime (13 ms capture fresh, 25 at 3.5 days)
            log(f"WARNING: up {up_d:.1f} days, {swap_mb} MB swapped: DP-1 screen times drift with uptime (journal 0142); "
                "compare only runs of one uptime band, or reboot first")
        ok = True
        if free < 10:
            log("FAIL: need >= 10 GB free on the scratch filesystem")
            ok = False
        if fs == "tmpfs":
            log("FAIL: scratch on tmpfs can never be file-cold")
            ok = False
        if load > 2.0:
            log("FAIL: 1-minute load above 2")
            ok = False
        if running:
            log(f"FAIL: contenders already running: {running} (single-instance handoff would time a no-op)")
            ok = False
        # blik is needed only when it runs: a `--viewers swayimg` batch goes on without it (bench_kit's
        # B-46 on laptop, 2026-11-06: the preflight raised FileNotFoundError on the missing binary).
        names = self.args.viewers.split(",") if self.args.viewers else list(self.viewers)
        if "blik" not in names:
            pass
        elif not self.blik_bin.exists():
            log(f"FAIL: {self.blik_bin} missing (just bench-build)")
            ok = False
        else:
            # The bench build has every decoder (`just bench-build`); a plain `cargo build` lacks heif and
            # libwebp, and blik then shows nothing for an AVIF / HEIC (2026-10-12, t068-check).
            ver = sh([str(self.blik_bin), "--version"]).stdout
            missing = [f for f in BENCH_FEATURES if f" {f}" not in ver.split("features:", 1)[-1].replace(")", " ")]
            if missing:
                log(f"FAIL: {self.blik_bin} lacks {', '.join(missing)} ({ver.strip()}): run `just bench-build`")
                ok = False
        for v in self.viewers.values():
            log(f"  {v.name:10} {'ok ' if v.installed() else 'ABSENT'} {v.version()}")
        # False-positive check: 5 s of probe on the empty workspace must show no change.
        try:
            base = self.baseline()
        except GrabLost as e:
            log(f"FAIL: the probe's grab timed out twice on the empty workspace: {e}")
            return False
        p = Probe(self.region)
        p.start()
        time.sleep(5)
        p.stop.set()
        s = p.snapshot()
        durs = [x[1] * 1000 for x in s]
        fired = [x for x in s if float(np.abs(x[4] - base).mean()) > CHANGE_TH]
        log(f"probe: {len(s)} samples in 5 s, period median {statistics.median(durs):.1f} ms max {max(durs):.1f} ms, false positives {len(fired)}")
        if fired:
            log("FAIL: the probe fired on an untouched screen (wallpaper animation? notification?)")
            ok = False
        return ok

    def main(self):
        self.prepare_images()
        self.results_dir.mkdir(exist_ok=True)
        # A group kill (the night script's `kill -- -PGID`) ends in the finally below too: the sweep, the
        # workspace and sway's default_border (D-122) are put back.
        signal.signal(signal.SIGTERM, lambda sig, frame: sys.exit(128 + sig))
        self.workspace_setup()
        try:
            if not self.preflight():
                if not self.args.force:
                    log("preflight failed (use --force to run anyway)")
                    return 1
            if self.args.preflight:
                return 0
            if not self.kit_rig:
                self.titlebar_off()
            names = self.args.viewers.split(",") if self.args.viewers else list(self.viewers)
            vs = []
            for n in names:
                v = self.viewers[n]
                if not v.installed():
                    log(f"skip {n}: not installed")
                    continue
                vs.append(v)
            if self.args.gallery:
                self.make_gallery_dir()
            # The rig manifest (journal 0097): everything that could make two runs differ, written next to
            # the CSV, so numbers years apart stay comparable.
            sys.path.insert(0, str(HERE))
            import manifest  # noqa: PLC0415 - sibling module
            m_start = manifest.capture("start")
            gpu = GpuLoad(self.kit_rig.our_pids() if self.kit_rig else ())
            m_start["gpuload"] = gpu.start_doc()
            canaries = kit_rig_mod.owner_canaries(CANARY_COMMS)
            self.resolve_set()
            m_static, m_packages = manifest.static(self.blik_bin, self.set_toml, self.args.viewers_file,
                                                   sys.argv, {v.name: v.version() for v in vs})
            new = not self.csv_path.exists()
            with open(self.csv_path, "a", newline="") as fh:
                if new:
                    for k, v in self.rig.items():
                        fh.write(f"# {k}: {v}\n")
                    fh.write("# metric units: ms | pct | kB | ratio; valid=no rows are kept for the record and excluded from the charts\n")
                w = csv.writer(fh)
                if new:
                    w.writerow(["viewer", "version", "condition", "metric", "unit", "run", "value", "valid", "note"])
                self.probe = Probe(self.region)
                self.probe.start()
                if self.args.next or self.args.calibrate or self.args.zoom or self.args.panel_idle or self.args.lut or self.args.riffle or self.args.cull:
                    if self.kit_rig:
                        from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
                        self.keys = VirtualKeyboard(os.environ)  # made before any contender starts
                    else:
                        self.keys = kit_uinput.Keys()
                else:
                    self.keys = None
                if self.args.calibrate:
                    for v in vs:
                        self.run_open_guarded(v, "calibrate", 0, w, keys=True, dwell_ms=self.args.dwell, calibrate=True)
                        fh.flush()
                    return 0
                # T-435: each key the batch times, sent once per viewer in a launch of its own first
                for v in vs:
                    reach_keys = {}
                    skip = (v.spec.get("skip_next") or {}).get(self.file1.name)
                    if (self.args.next or self.args.riffle) and not skip:
                        reach_keys["next"] = self.args.reach_key or v.next_key
                    cull_run = self.args.cull and bool(v.spec.get("cull_cmd"))
                    if cull_run:
                        reach_keys["cull"] = self.args.reach_key or v.cull_key
                    if reach_keys:
                        self.run_open_guarded(v, "reach", 0, w, cull=cull_run, reach_keys=reach_keys)
                        fh.flush()
                if self.args.reach_only:
                    self.probe.stop.set()
                    log(f"reach only: results appended to {self.csv_path}")
                    return 0
                conds = ["warm"]
                if self.args.cold:
                    conds.append("file-cold")
                if self.args.full_cold:
                    conds.append("full-cold")
                for cond in conds:
                    n = {"warm": self.args.runs, "file-cold": self.args.cold_runs, "full-cold": self.args.full_cold_runs}[cond]
                    # run 0 = first run (fresh caches / configs), recorded under its own condition name.
                    for run in range(0, n + 1):
                        for v in vs:  # round-robin: drift is shared, not attributed to one viewer
                            c = "first-run" if run == 0 and cond == "warm" else cond
                            if run == 0 and cond != "warm":
                                continue
                            do_idle = self.args.idle and cond == "warm" and 1 <= run <= self.args.idle_runs
                            do_zoom = self.args.zoom and cond == "warm" and 1 <= run <= self.args.idle_runs
                            do_lut = self.args.lut and cond == "warm" and run >= 1
                            do_riffle = self.args.riffle and cond == "warm" and run >= 1
                            do_cull = self.args.cull and cond == "warm" and run >= 1
                            self.run_open_guarded(v, c, run, w, keys=self.args.next, dwell_ms=self.args.dwell, idle=do_idle, occluded=do_idle and self.args.occluded, zoom=do_zoom, lut=do_lut, riffle=do_riffle, cull=do_cull)
                            fh.flush()
                if self.args.gallery:
                    for run in range(0, self.args.gallery_runs + 1):
                        for v in vs:
                            if v.spec.get("grid_cmd"):
                                self.run_open_guarded(v, "gallery-first-run" if run == 0 else "gallery-warm", run, w, grid=True)
                                fh.flush()
                self.probe.stop.set()
            log(f"results appended to {self.csv_path}")
            m_static["contender_cpus"] = {"mode": self.args.cpus, "cpus": self.rig["contender_cpus"], "driver": "unpinned"}
            m_static["probe"] = self.rig["probe"]
            m_static["rig"] = ({"kind": "headless", "bench_kit": self.kit.describe(), **self.kit_rig.state()["gui"]}
                               if self.kit_rig else {"kind": "display"})
            m_static["rig"]["titlebar"] = self.rig["titlebar"]
            dead = kit_rig_mod.canaries_dead(canaries)
            m_static["owner_canaries"] = {"recorded": len(canaries), "by_comm": {c: sum(1 for v in canaries.values() if v == c) for c in CANARY_COMMS}, "dead_after": dead}
            log(f"owner canaries: {len(canaries)} recorded ({', '.join(f'{c} {n}' for c, n in m_static['owner_canaries']['by_comm'].items())}), " + (f"{len(dead)} GONE: {dead}" if dead else "all alive"))
            m_end = manifest.capture("end", rig=self.kit_rig)
            m_end["gpuload"] = gpu.end_doc()
            mpath = manifest.write(self.csv_path, m_static, m_packages, m_start, m_end)
            log(f"rig manifest {mpath}" + ("" if m_static["kernel"]["match"] else " - WARNING: running kernel is not the installed one"))
            log(f"sandbox: {self.drift_events} drift event(s) during the batch" + (" - see valid=no rows" if self.drift_events else ""))
            if self.args.quick:
                self.print_quick_tables()
            return 0
        finally:
            self.sweep("end of batch")
            self.workspace_restore()
            self.titlebar_restore()
            if self.kit_rig:
                left = self.kit_rig.down(quiet=True)
                log(f"headless rig down ({left} processes left)")

    def make_gallery_dir(self):
        """The gallery folder under the scratch. With bench/images/many-10k (T-022: 10,000 DISTINCT JPEGs,
        `make-sets.py`) its first --gallery-count files are copied once; without it, the old fallback:
        hardlinks of the test JPEGs (10 inodes, ~60 MB - every file is in the page cache, which flatters
        decode). A marker file says which kind the folder is, so a switch rebuilds it."""
        d = self.img_root / "gallery"
        many = sorted((IMAGES / "many-10k").glob("img-*.jpg"))
        kind = "many-10k" if len(many) >= self.args.gallery_count else "hardlinks"
        marker = d / f".gallery-{kind}"
        if marker.exists() and len(list(d.glob("*.jpg"))) >= self.args.gallery_count:
            self.gallery_dir = d
            return
        if d.exists():
            self.scratch_rmtree(d)
        d.mkdir()
        marker.touch()
        if kind == "many-10k":
            for f in many[: self.args.gallery_count]:
                shutil.copy2(f, d / f.name)
            self.gallery_dir = d
            log(f"gallery dir {d}: {self.args.gallery_count} distinct files from many-10k")
            return
        srcs = sorted(self.img_dir.glob("*.JPG")) + sorted(self.img_dir.glob("*.jpg"))
        # hardlinks need the same filesystem, so copy the 10 sources once next to them.
        base = []
        for s in srcs:
            t = d / f"src-{s.name}"
            shutil.copy2(s, t)
            base.append(t)
        for i in range(self.args.gallery_count):
            os.link(base[i % len(base)], d / f"img{i:05d}.jpg")
        self.gallery_dir = d
        log(f"gallery dir {d}: {self.args.gallery_count} files")


DEFAULT_SET = "g80-jpeg"


def parse():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--set", default=DEFAULT_SET, help="image set = bench/images/<set>/ with bench/sets/<set>.toml; the default keeps bare <date>-<host> result names, any other value adds -<set> to the CSV, proof dir and charts")
    ap.add_argument("--images", default="", help="override the set's folder (jpg/png/webp/avif/heic/gif/jxl are copied into the scratch)")
    ap.add_argument("--first", default="", help="override the set's toml: the image opened")
    ap.add_argument("--second", default="", help="override the set's toml: must directly follow --first in name order")
    ap.add_argument("--scratch", default=str(SCRATCH), help="disposable copies + private XDG dirs; a REAL filesystem (file-cold needs one)")
    ap.add_argument("--nas", default="", help="T-067 part 4 (D-357): the set's copies and the gallery folder under "
                    "this folder on the NAS (made by the bench, a sentinel guards its deletes); the XDG dirs stay in "
                    "--scratch; file-cold drops only this PC's page cache, the NAS's own cache stays warm")
    ap.add_argument("--workspace", default="bench")
    ap.add_argument("--viewers", default="", help="comma list; default = every installed contender in viewers.toml")
    ap.add_argument("--viewers-file", default=str(HERE / "viewers.toml"), help="the viewer table (a spike brings its own, e.g. spikes/no_gpu/viewers.toml)")
    ap.add_argument("--tag", default="", help="appended to the CSV / proof names, so a spike's rows never mix with a published batch")
    ap.add_argument("--zoom", action="store_true", help="on the idle runs, also measure zoom steps for viewers with a zoom_key")
    ap.add_argument("--zoom-steps", type=int, default=10)
    ap.add_argument("--riffle", action="store_true", help="T-146: on every warm run, the next key held 10 s (use --set public-riffle)")
    ap.add_argument("--cull", action="store_true", help="T-067 part 3 (DESIGN 33): on every warm run, the viewer's cull key moves the picture on screen to a folder (viewers with a cull_cmd: blik); its own runs, never with --next or --riffle")
    ap.add_argument("--lut", action="store_true", help="T-167, blik only, the kit's rig: on every warm run, shift+l with an inverting LUT on the fit copy and zoomed in")
    ap.add_argument("--panel-idle", action="store_true", help="on the idle runs (needs --idle), also sample idle CPU with the side panel open, for viewers with a panel_key (D-049)")
    ap.add_argument("--runs", type=int, default=20, help="warm runs per viewer (plus run 0 = first-run)")
    ap.add_argument("--cold", action="store_true", help="add the file-cold condition")
    ap.add_argument("--cold-runs", type=int, default=10)
    ap.add_argument("--full-cold", action="store_true", help="add the owner-assisted full-cold condition (drop_caches between runs)")
    ap.add_argument("--full-cold-runs", type=int, default=5)
    ap.add_argument("--full-cold-sudo", action="store_true", help="T-145, the owner's own run only: bench.py runs the drop_caches sudo line itself before each full-cold run (sudo asks in the owner's terminal)")
    ap.add_argument("--next", action="store_true", help="measure next-image latency after each open")
    ap.add_argument("--reach-only", action="store_true", help="T-435: only the reach launch of each timed key "
                    "(with --next, --riffle or --cull), one per viewer, then stop")
    ap.add_argument("--reach-key", default="", help="T-435, a check of the check: send this key in the reach "
                    "launch instead of the viewer's own; a key that does nothing must read MISSING")
    ap.add_argument("--probe-trace", action="store_true", help="T-152: write every probe sample of every run (ms after the spawn, capture ms, region mean) and the next key's time to <csv>.probe.jsonl")
    ap.add_argument("--dwell", type=int, default=1500, help="ms between the image on screen and the next key")
    ap.add_argument("--idle", action="store_true", help="measure idle CPU + RSS after each warm open")
    ap.add_argument("--occluded", action="store_true", help="also measure CPU on a hidden workspace")
    ap.add_argument("--idle-secs", type=float, default=5.0)
    ap.add_argument("--idle-runs", type=int, default=3, help="measure idle/occluded on warm runs 1..N only")
    ap.add_argument("--gallery", action="store_true", help="gallery-open metric on a 10k-file folder")
    ap.add_argument("--gallery-runs", type=int, default=5)
    ap.add_argument("--gallery-count", type=int, default=10000)
    ap.add_argument("--calibrate", action="store_true", help="one instrumented run per viewer + screenshot, no CSV rows beyond condition=calibrate")
    ap.add_argument("--rig", choices=["display", "headless"], default="display",
                    help="display = the owner's sway and DP-1 (uinput keys, the owner's go); headless = bench_kit's private sway "
                         "on the display GPU (vkbd keys; nothing on the owner's display or input; numbers not published until parity)")
    ap.add_argument("--no-net", action="store_true",
                    help="every contender in its own network namespace with only loopback (bench_kit NO_NET): no update "
                         "checks or online fetches during a run (XnViewMP's update dialog covered its image)")
    ap.add_argument("--cpus", choices=["big", "small", "all"], default="big",
                    help="D-116: pin every contender to the CPUs of the larger-L3 CCD (big, the default), the smaller one, "
                         "or none (all: what a user sees); recorded in the CSV header and the manifest")
    ap.add_argument("--quick", action="store_true", help="the ~3 minute REGRESSION preset: blik + swayimg + qview, warm N=10, next + idle/RSS; writes <date>-<host>[-set]-quick.csv and prints the three tables at the end; --viewers / --runs override its parts")
    ap.add_argument("--preflight", action="store_true", help="checks only")
    ap.add_argument("--force", action="store_true", help="run even if preflight failed")
    a = ap.parse_args()
    if a.quick:
        # A preset, not a mode: the same runs as the published batch, fewer of them, three viewers, its own
        # CSV so it never mixes with a published batch. Run it before a feature lands (BENCHMARKS.md
        # "Regression preset"); the full batch stays per release.
        a.viewers = a.viewers or "blik,swayimg,qview"
        if a.runs == ap.get_default("runs"):
            a.runs = 10
        a.next = True
        a.idle = True
    if a.cull and (a.next or a.riffle):
        # T-067 part 3: the cull moves picture 1 away, which a next or riffle run of the same open reads
        ap.error("--cull runs alone: not with --next or --riffle (or --quick)")
    if (a.reach_only or a.reach_key) and not (a.next or a.riffle or a.cull):
        ap.error("--reach-only and --reach-key need a timed key: --next, --riffle or --cull")
    if a.reach_key and not a.reach_only:
        # the timed runs send the viewer's own key, so another key's reach must not note their cells
        ap.error("--reach-key runs with --reach-only")
    return a


def selftest_squares():
    """D-120 and D-123 on synthetic images, no display.
    - D-120: image 1 has its strongest texture on the left; image 2 is small (drawn 1:1 by viewers that do
      not upscale) and flat on its left half. Today's choice would sit on the left.
    - D-123: two full-window images with their strongest texture in the top rows. Today's choice would sit
      there, above the picture a viewer with chrome draws (it starts CHROME[0] px down).
    In both, the squares must move to where both images have content in every rendering."""
    import tempfile  # noqa: PLC0415

    global log
    rng = np.random.default_rng(1)
    top = rng.normal(128, 25, (800, 1200))
    top[:200] = rng.normal(128, 70, (200, 1200))
    cases = [("D-120", rng.normal(128, 20, (2000, 3000)), rng.normal(128, 40, (400, 600))),
             ("D-123", top, rng.normal(128, 25, (800, 1200)))]
    cases[0][1][:, :1500] = rng.normal(128, 60, (2000, 1500))
    cases[0][2][:, :300] = 128
    bad = 0
    for name, one, two in cases:
        with tempfile.TemporaryDirectory() as tmp:
            b = Bench.__new__(Bench)
            b.args = argparse.Namespace(workspace="bench")
            b.scratch = Path(tmp)
            b.ws_rect = (0, 0, 1200, 800)
            b.file1, b.file2 = Path(tmp) / "a.png", Path(tmp) / "b.png"
            for f, a in ((b.file1, one), (b.file2, two)):
                Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(f)
            b.image_size = (one.shape[1], one.shape[0])
            said = []
            log, saved = said.append, log
            try:
                b.pick_regions()
            finally:
                log = saved
            score = b.square_scores([b.region, b.confirm_region])
            ok = any("moved (D-120)" in m for m in said) and all(score[sq][0] > KEEP_STD for sq in score)
            bad += not ok
            print(f"squares selftest {name}: {'ok' if ok else 'FAIL'} (region {b.region}, confirm {b.confirm_region}, "
                  f"lowest stddev {min(v[0] for v in score.values()):.1f})")
    return 1 if bad else 0


def selftest_grab():
    """T-174 without a display: a grab that times out once is retried and returns; twice, it raises
    GrabLost, and run_open_guarded turns that into one invalid row and returns (the batch goes on). The
    probe's own captures (bench_kit T-129): one failed, or two in a row, cost the run they fall in and
    no other; an output found powered off ends the batch."""
    global GRAB_RETRY_PAUSE_S, log
    real, pause, saved = kit_region.grab, GRAB_RETRY_PAUSE_S, log
    real_off, real_retry = kit_region.output_off, kit_region.RETRY_S
    GRAB_RETRY_PAUSE_S = 0.0
    said = []
    log = said.append
    fails = {"left": 0}

    def fake(_region):
        if fails["left"] > 0:
            fails["left"] -= 1
            raise RuntimeError("grim gave no frame for 1,1 2x2 within 2.0 s")
        return np.zeros((2, 2)), 0.0, 0.0

    class Stub:
        over = False

        def __init__(self):
            self.calls = []

        def failed(self, _t0, _t1):
            return []

        def __getattr__(self, name):
            return lambda *a, **k: self.calls.append(name)

    class Viewer:
        name = "fake"

        def version(self):
            return "0"

    class Rows:
        def __init__(self):
            self.rows = []

        def writerows(self, rows):
            self.rows.extend(rows)

    bad = []
    try:
        kit_region.grab = fake
        b = Bench.__new__(Bench)
        b.region = (1, 1, 2, 2)
        fails["left"] = 1
        got = b.grab(b.region)
        if got[0].shape != (2, 2) or not any("retrying once" in m for m in said):
            bad.append("one timeout was not retried")
        fails["left"] = 2
        try:
            b.grab(b.region)
            bad.append("two timeouts did not raise GrabLost")
        except GrabLost as e:
            if "the retry" not in str(e):
                bad.append(f"GrabLost without both reasons: {e}")
        b.probe = Stub()
        b.terminate = lambda proc, viewer: said.append("terminated")
        b.sweep = lambda why: said.append(f"swept {why}")
        b.check_sandbox = lambda: []
        out = Rows()

        def lost_run(viewer, cond, run, writer, **_kw):
            b.live = "proc"
            fails["left"] = 2
            b.baseline()

        b.run_open = lost_run
        b.run_open_guarded(Viewer(), "warm", 3, out)
        row = out.rows[0] if len(out.rows) == 1 else None
        if row is None or row[3] != "open_t_map" or row[6] != "" or row[7] != "no" or not row[8].startswith("run lost: "):
            bad.append(f"the lost run's row: {out.rows}")
        if "terminated" not in said or "swept grab lost" not in said or b.probe.calls != ["resume"] or b.live is not None:
            bad.append(f"the lost run was not cleaned up: {said[-3:]}, probe {b.probe.calls}")

        # the probe's own captures: `fails` is what its thread meets next, `sampled` a look that worked
        off = {"name": None}
        kit_region.output_off = lambda _region, _env=None: off["name"]
        kit_region.RETRY_S = 0.01
        kit_region.grab = lambda region, _env=None: fake(region)
        fails["left"] = 0
        b.probe = Probe(b.region)
        b.probe.start()

        def until(what, cond):
            end = time.monotonic() + 5
            while not cond():
                if time.monotonic() > end:
                    raise RuntimeError(f"grab selftest: {what} never came")
                time.sleep(0.001)

        def watched_run(misses):
            def one(viewer, cond, run, writer, **_kw):
                b.probe.hold()
                b.probe.clear()
                failed = len(b.probe.failures)
                fails["left"] = misses
                b.probe.resume()
                until("a failed capture", lambda: len(b.probe.failures) == failed + misses)
                if misses < 2:
                    until("a sample", b.probe.snapshot)
                else:
                    until("the probe's error", lambda: b.probe.error or b.probe.over)
                writer.writerow([viewer.name, "0", cond, "open_t_image", "ms", run, "1.0", "yes", "n"])
            return one

        for run, (misses, valid) in enumerate([(0, "yes"), (1, "no"), (2, "no"), (0, "yes")]):
            out = Rows()
            b.run_open = watched_run(misses)
            b.run_open_guarded(Viewer(), "warm", run, out)
            row = out.rows[0] if len(out.rows) == 1 else [""] * 9
            if row[7] != valid or ("screen unseen" in row[8]) != (misses > 0):
                bad.append(f"{misses} failed captures: {out.rows}")
        out = Rows()
        b.run_open = watched_run(2)
        off["name"] = "OFF-1"
        try:
            b.run_open_guarded(Viewer(), "warm", 9, out)
            bad.append("an output powered off did not end the batch")
        except SystemExit as e:
            if "OFF-1" not in str(e) or [r[7] for r in out.rows] != ["no"]:
                bad.append(f"the powered-off output: {e}, rows {out.rows}")
        b.probe.stop.set()
    finally:
        kit_region.grab, GRAB_RETRY_PAUSE_S, log = real, pause, saved
        kit_region.output_off, kit_region.RETRY_S = real_off, real_retry
    print(f"grab selftest: {'ok' if not bad else 'FAIL ' + '; '.join(bad)} (8 cases)")
    return 1 if bad else 0


LANDED_RE = re.compile(r"^blik: landed unix_ms=(\d+) id=\d+ center=([01]) ok=([01]) decode_ms=([\d.]+)")
SHOWING_RE = re.compile(r"^blik: showing .* \((\d+)/(\d+)\) .* decode_ms=([\d.]+) scale_ms=([\d.]+) upload_ms=([\d.]+)")
FRAME_RE = re.compile(r"^blik: frame unix_ms=(\d+) since_ms=([\d.]+) keys=(\d+) repeats=(\d+)$")


def wait_moved(src, dst, t0, timeout):
    """T-067 part 3: the monotonic time at which `src` is gone and `dst` exists (polled every ms), None after
    `timeout` s from `t0`."""
    while time.monotonic() - t0 < timeout:
        if not src.exists() and dst.exists():
            return time.monotonic()
        time.sleep(0.001)
    return None


def restore_culled(src, dst):
    """Put a culled file back where the sandbox expects it (the driver's move, never the viewer's)."""
    if dst.exists() and not src.exists():
        os.rename(dst, src)


def inside_sandbox(d, roots):
    """True when `d` sits under one of `roots` and that root carries the sentinel (the bench made it): the
    only places the harness ever deletes (the scratch; with --nas the NAS folder too, D-357)."""
    return any(r in d.parents and (r / SENTINEL).exists() for r in roots)


def selftest_nas():
    """T-067 part 4 (D-357): the delete guard takes a folder under a root with the sentinel (the scratch or the
    NAS folder) and refuses the root itself, a folder outside both, and a root without the sentinel."""
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        scratch, nas, bare = Path(d) / "scratch", Path(d) / "nas", Path(d) / "bare"
        for r in (scratch, nas, bare):
            (r / "img-x").mkdir(parents=True)
        (scratch / SENTINEL).touch()
        (nas / SENTINEL).touch()
        roots = [scratch, nas]
        cases = [(scratch / "img-x", True), (nas / "img-x", True), (nas / "gallery" / "a", True),
                 (nas, False), (bare / "img-x", False), (Path(d) / "elsewhere", False)]
        bad = [str(p) for p, want in cases if inside_sandbox(p, roots) != want]
        # a root that lost its sentinel is no longer the bench's
        (nas / SENTINEL).unlink()
        if inside_sandbox(nas / "img-x", roots):
            bad.append("nas without its sentinel")
    print(f"nas selftest: {'ok' if not bad else 'FAIL ' + '; '.join(bad)} ({len(cases) + 1} cases)")
    return 0 if not bad else 1


def selftest_cull():
    """T-067 part 3: wait_moved sees a rename made 50 ms later, and restore_culled puts the same bytes back."""
    import tempfile
    import threading
    with tempfile.TemporaryDirectory() as d:
        src, dst = Path(d) / "a.jpg", Path(d) / "t" / "a.jpg"
        dst.parent.mkdir()
        src.write_bytes(b"\xff\xd8 picture")
        t0 = time.monotonic()
        threading.Timer(0.05, lambda: os.rename(src, dst)).start()
        moved = wait_moved(src, dst, t0, 2)
        took = None if moved is None else (moved - t0) * 1000
        late = wait_moved(Path(d) / "none", Path(d) / "t" / "none", time.monotonic(), 0.05)
        restore_culled(src, dst)
        back = src.read_bytes() == b"\xff\xd8 picture" and not dst.exists()
    ok = took is not None and 50 <= took < 80 and late is None and back
    print(f"cull selftest: {'ok' if ok else 'FAIL'} (moved after {took} ms, a file that never moves: {late}, "
          f"restored: {back})")
    return 0 if ok else 1


def riffle_lines(text, unix_down_ms):
    """T-175: blik's own per-picture lines of one riffle, numbers only (the location in a `showing` line is
    never kept). `landed`: [ms after key down, center (1 = the picture on screen, a read-ahead miss), ok,
    decode_ms] per decode that landed; `showing`: [place in the list, decode_ms, scale_ms, upload_ms] per
    picture blik put on screen, in order (the line has no time of its own); `frames` (T-187): [ms after key
    down, ms since the frame before, key presses, key repeats] per frame blik drew."""
    landed, showing, frames = [], [], []
    for ln in text.splitlines():
        m = FRAME_RE.match(ln)
        if m:
            frames.append([round(int(m.group(1)) - unix_down_ms, 1), float(m.group(2)), int(m.group(3)),
                           int(m.group(4))])
            continue
        m = LANDED_RE.match(ln)
        if m:
            landed.append([round(int(m.group(1)) - unix_down_ms, 1), int(m.group(2)), int(m.group(3)),
                           float(m.group(4))])
            continue
        m = SHOWING_RE.match(ln)
        if m:
            showing.append([int(m.group(1)), float(m.group(3)), float(m.group(4)), float(m.group(5))])
    return {"landed": landed, "showing": showing, "frames": frames}


def selftest_viewer_spec():
    """T-426, T-427: a cull_key outside the key checks stops the bench before a run; a file name holding a
    placeholder's text reaches the contender as it is."""
    base = {"bin": "x", "next_key": "space", "cmd": ["x", "{file}", "--dir={dir}"], "pkg": "self"}
    bad = []
    for key in ("q", "Delete", "no-such-key"):
        try:
            Viewer("v", dict(base, cull_key=key), Path("/b"))
            bad.append(f"cull_key {key} passed")
        except SystemExit:
            pass
    v = Viewer("v", dict(base, cull_key="1"), Path("/b"))
    got = v.argv("cmd", Path("/s/a{dir}{index}.jpg"), Path("/s"), 3)
    if got != ["x", "/s/a{dir}{index}.jpg", "--dir=/s"]:
        bad.append(f"argv {got}")
    print(f"viewer spec selftest: {'FAIL ' + '; '.join(bad) if bad else 'ok'} (3 refused keys, 1 file name)")
    return 1 if bad else 0


def selftest_riffle_lines():
    """T-175 on synthetic blik lines: the numbers kept, the location dropped, other lines ignored."""
    text = ("blik: landed unix_ms=1000250 id=7 center=0 ok=1 decode_ms=12.5\n"
            "blik: showing /tmp/x/p 1 (a).jpg (18/300) 1920x1080 texture 1920x1080 fit decode_ms=12.5 "
            "scale_ms=1.2 upload_ms=0.8\n"
            "blik: landed unix_ms=1000400 id=8 center=1 ok=0 decode_ms=40.0\n"
            "blik: frame unix_ms=1000452 since_ms=52.0 keys=0 repeats=1\n"
            "blik: why: frames 3\n")
    got = riffle_lines(text, 1000000.0)
    want = {"landed": [[250.0, 0, 1, 12.5], [400.0, 1, 0, 40.0]], "showing": [[18, 12.5, 1.2, 0.8]],
            "frames": [[452.0, 52.0, 0, 1]]}
    bad = got != want or "/tmp" in json.dumps(got)
    print(f"riffle lines selftest: {'FAIL ' + json.dumps(got) if bad else 'ok'} (2 landed, 1 showing, 1 frame)")
    return 1 if bad else 0


def selftest_border():
    """D-122's restore value, no sway needed: none set = normal, the last line wins, comments ignored."""
    cases = [("", "normal"), ("font pango:monospace 12\n", "normal"),
             ("default_border pixel 2\n# default_border none\n", "pixel 2"),
             ("default_border none\ndefault_border normal  # back\n", "normal"),
             ("  default_border none\n", "none"), ("default_floating_border none\n", "normal")]
    bad = [(c, want, prev_border(c)) for c, want in cases if prev_border(c) != want]
    print(f"border selftest: {'ok' if not bad else f'FAIL {bad}'} ({len(cases)} cases)")
    return 1 if bad else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--selftest-squares"]:
        sys.exit(selftest_squares())
    if sys.argv[1:] == ["--selftest-border"]:
        sys.exit(selftest_border())
    if sys.argv[1:] == ["--selftest-grab"]:
        sys.exit(selftest_grab())
    if sys.argv[1:] == ["--selftest-viewer-spec"]:
        sys.exit(selftest_viewer_spec())
    if sys.argv[1:] == ["--selftest-riffle-lines"]:
        sys.exit(selftest_riffle_lines())
    if sys.argv[1:] == ["--selftest-cull"]:
        sys.exit(selftest_cull())
    if sys.argv[1:] == ["--selftest-nas"]:
        sys.exit(selftest_nas())
    sys.exit(Bench(parse()).main())
