#!/usr/bin/env python
"""The rig manifest of a bench run (journal 0097): everything that could make two runs differ, so
numbers years apart stay comparable (owner, 2026-10-08: "log everything ... blik will have long
life so we need long term numbers").

bench.py calls `capture()` at the start and the end of a run and `write()` next to its CSV:
`<csv stem>.manifest.json` (the record) and `<csv stem>.packages.txt` (`pacman -Q`, whose sha256 is
in the JSON, so two rigs compare in one line). Process names only, never their arguments (an
argument can be a private path); the kernel command line has its root= UUID redacted.

usage: python -I bench/manifest.py            print a manifest of the rig now (no run)
       python -I bench/manifest.py --diff A.manifest.json B.manifest.json
                                               what differs between two runs' rigs (and their .packages.txt)
       python -I bench/manifest.py --selftest  the diff on two synthetic manifests
"""

import hashlib
import json
import os
import re
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent


def _run(argv):
    try:
        r = subprocess.run(argv, capture_output=True, text=True, timeout=20)
    except (OSError, subprocess.TimeoutExpired) as e:
        return f"? ({e.__class__.__name__})"
    return r.stdout.strip() if r.returncode == 0 else f"? (exit {r.returncode})"


def _read(path, default="?"):
    try:
        return Path(path).read_text().strip()
    except OSError:
        return default


def _sha256(path):
    try:
        return hashlib.sha256(Path(path).read_bytes()).hexdigest()
    except OSError:
        return "?"


def _one_or_mixed(values):
    vals = sorted(set(values))
    return vals[0] if len(vals) == 1 else "mixed: " + ", ".join(vals)


def cpu_state():
    cpus = sorted(Path("/sys/devices/system/cpu").glob("cpu[0-9]*/cpufreq"))
    return {
        "governor": _one_or_mixed(_read(c / "scaling_governor") for c in cpus),
        "epp": _one_or_mixed(_read(c / "energy_performance_preference", "n/a") for c in cpus),
        "driver": _one_or_mixed(_read(c / "scaling_driver") for c in cpus),
        "boost": _read("/sys/devices/system/cpu/cpufreq/boost", "n/a"),
        "online_cpus": len(cpus),
    }


def machine_state():
    mem = {}
    for line in _read("/proc/meminfo", "").splitlines():
        k, _, v = line.partition(":")
        if k in ("MemTotal", "MemAvailable", "SwapTotal", "SwapFree"):
            mem[k] = int(v.split()[0]) // 1024  # MB
    temps = {}
    for hw in Path("/sys/class/hwmon").glob("hwmon*"):
        if _read(hw / "name") == "k10temp":
            for t in sorted(hw.glob("temp*_input")):
                label = _read(t.with_name(t.name.replace("_input", "_label")), t.name)
                temps[label] = int(_read(t, "0")) / 1000
    load = _read("/proc/loadavg").split()[:3]
    return {
        "time": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "uptime_s": int(float(_read("/proc/uptime", "0").split()[0])),
        "load": load,
        "mem_mb": mem,
        "cpu_temp_c": temps,
        "top_cpu_processes": _top_processes(),
    }


def _proc_ticks():
    out = {}
    for d in Path("/proc").iterdir():
        if not d.name.isdigit():
            continue
        try:
            st = (d / "stat").read_text()
        except OSError:
            continue
        comm = st[st.index("(") + 1 : st.rindex(")")]
        f = st[st.rindex(")") + 2 :].split()
        out[d.name] = (comm, int(f[11]) + int(f[12]))
    return out


def _top_processes(n=10, secs=1.0):
    """CPU use over the next `secs`, by process name only (never the arguments)."""
    clk = os.sysconf("SC_CLK_TCK")
    a = _proc_ticks()
    time.sleep(secs)
    b = _proc_ticks()
    rows = []
    for pid, (comm, t) in b.items():
        if pid in a:
            pct = (t - a[pid][1]) / clk / secs * 100
            if pct > 0:
                rows.append((pct, comm))
    rows.sort(reverse=True)
    return [f"{comm} {pct:.1f}%" for pct, comm in rows[:n]]


def kernel():
    running = os.uname().release
    installed = _run(["pacman", "-Q", "linux"])
    # pacman "linux 7.2.8.arch1-2" vs uname "7.2.8-arch1-2": compare with dots and dashes unified
    norm = lambda s: re.sub(r"[.-]", "", s)  # noqa: E731
    inst_ver = installed.split()[-1] if installed and not installed.startswith("?") else "?"
    cmdline = re.sub(r"(root=)(UUID=)?[^ ]+", r"\1<redacted>", _read("/proc/cmdline"))
    return {
        "running": running,
        "installed": installed,
        "match": norm(running) == norm(inst_ver),
        "cmdline": cmdline,
        "microcode": _run(["pacman", "-Q", "amd-ucode"]),
    }


# Packages named in the manifest itself (every package is in .packages.txt): the GPU and display stack, then
# the decoders and toolkits the contenders draw with (owner, 2026-10-11: "keep noting every package that
# could affect gpu, so not just kernel, mesa, radeon drivers and such"). Only installed ones are recorded.
GPU_PACKAGES = ["mesa", "vulkan-radeon", "vulkan-icd-loader", "libdrm", "libglvnd", "llvm-libs", "spirv-tools",
                "wayland", "pixman", "sway", "wlroots0.19", "xorg-xwayland", "grim"]
DECODE_PACKAGES = ["libjpeg-turbo", "libpng", "libwebp", "libavif", "dav1d", "aom", "libheif", "libjxl", "giflib",
                   "librsvg", "libtiff", "gdk-pixbuf2", "imlib2", "glycin", "gtk3", "gtk4", "qt5-base", "qt6-base"]


def graphics():
    installed = set(_run(["pacman", "-Qq"]).split())
    pkgs = [p for p in GPU_PACKAGES + DECODE_PACKAGES if p in installed]
    pkgs += sorted(p for p in installed if p.startswith("linux-firmware"))
    gpus = []
    for card in sorted(Path("/sys/class/drm").glob("card[0-9]")):
        dev = card / "device"
        gpus.append({
            "card": card.name,
            "pci": _read(dev / "uevent", "").split("PCI_SLOT_NAME=")[-1].split()[0] if "PCI_SLOT_NAME" in _read(dev / "uevent", "") else "?",
            "vram_total_mb": int(_read(dev / "mem_info_vram_total", "0")) // 1048576,
            "boot_vga": _read(dev / "boot_vga", "?"),
            "vbios": _read(dev / "vbios_version", "?"),
        })
    windows = []
    try:
        tree = json.loads(_run(["swaymsg", "-t", "get_tree", "-r"]))
        stack = [tree]
        while stack:
            node = stack.pop()
            if node.get("pid") and node.get("type") in ("con", "floating_con"):
                windows.append(node.get("app_id") or (node.get("window_properties") or {}).get("class") or "?")
            for k in ("nodes", "floating_nodes"):
                stack.extend(node.get(k, []))
    except (ValueError, TypeError):
        pass
    return {
        "packages": {p: _run(["pacman", "-Q", p]) for p in pkgs},
        "gpus": gpus,
        "outputs": _outputs(),
        "open_windows": {"count": len(windows), "by_app_id": dict(sorted(Counter(windows).items()))},
    }


def _outputs():
    try:
        outs = json.loads(_run(["swaymsg", "-t", "get_outputs", "-r"]))
    except ValueError:
        return "?"
    return [{
        "name": o.get("name"),
        "active": o.get("active"),
        "mode": f"{o['current_mode']['width']}x{o['current_mode']['height']}@{o['current_mode']['refresh'] / 1000:.3f}Hz"
        if o.get("current_mode") else None,
        "scale": o.get("scale"),
        "adaptive_sync": o.get("adaptive_sync_status"),
        "make_model": f"{o.get('make', '')} {o.get('model', '')}".strip(),
    } for o in outs]


def blik(blik_bin):
    git = lambda *a: _run(["git", "-C", str(REPO), *a])  # noqa: E731
    return {
        "describe": git("describe", "--tags", "--dirty", "--always"),
        "head": git("rev-parse", "HEAD"),
        "log": git("log", "-5", "--oneline").splitlines(),
        "status_short": git("status", "--short", "--untracked-files=no").splitlines(),
        "version": _run([str(blik_bin), "--version"]),
        "binary_sha256": _sha256(blik_bin),
        "binary_mtime": time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(Path(blik_bin).stat().st_mtime)) if Path(blik_bin).exists() else "?",
        "build": "just bench-build (turbo, avif-out, heif, libwebp, png-squeeze, jxl)",
        "rustc": _run(["rustc", "--version"]),
    }


def bench_files(set_dir, viewers_file):
    files = [HERE / "bench.py", HERE / "manifest.py", Path(viewers_file), HERE / "images" / "SOURCES.toml",
             Path(set_dir) / "SET.toml"]
    return {str(p.relative_to(REPO)) if p.is_relative_to(REPO) else str(p): _sha256(p) for p in files}


def packages():
    return _run(["pacman", "-Q"])


def gpu_state():
    """Per card: the amdgpu DPM level (the owner may hold it at high / profile_peak, H-39) and the
    current GFX clock line of pp_dpm_sclk (S = the core asleep)."""
    out = {}
    for card in sorted(Path("/sys/class/drm").glob("card[0-9]")):
        dev = card / "device"
        sclk = [l.strip() for l in _read(dev / "pp_dpm_sclk", "").splitlines() if l.strip().endswith("*")]
        out[card.name] = {"dpm_level": _read(dev / "power_dpm_force_performance_level", "?"), "sclk_now": sclk[0] if sclk else "?"}
    return out


def capture(phase):
    """The part that can change during a run (start / end)."""
    return {"phase": phase, **machine_state(), "cpu": cpu_state(), "gpu": gpu_state()}


def static(blik_bin, set_dir, viewers_file, argv, viewer_versions):
    cpu_model = next((l.split(":", 1)[1].strip() for l in _read("/proc/cpuinfo", "").splitlines() if l.startswith("model name")), "?")
    pk = packages()
    return {
        "manifest_version": 1,
        "host": _read("/etc/hostname", os.uname().nodename),
        "cpu_model": cpu_model,
        "kernel": kernel(),
        "graphics": graphics(),
        "blik": blik(blik_bin),
        "bench_files_sha256": bench_files(set_dir, viewers_file),
        "command": argv,
        "viewer_versions": viewer_versions,
        "packages_count": len(pk.splitlines()),
        "packages_sha256": hashlib.sha256(pk.encode()).hexdigest(),
    }, pk


def write(csv_path, static_part, pk, start, end):
    csv_path = Path(csv_path)
    stem = csv_path.with_suffix("")
    doc = {**static_part, "start": start, "end": end}
    Path(f"{stem}.manifest.json").write_text(json.dumps(doc, indent=1, sort_keys=False) + "\n")
    Path(f"{stem}.packages.txt").write_text(pk + "\n")
    return Path(f"{stem}.manifest.json")


def _packages_txt(manifest_path):
    f = Path(str(manifest_path).removesuffix(".manifest.json") + ".packages.txt")
    if not f.exists():
        return None
    return dict(l.split(" ", 1) for l in f.read_text().splitlines() if " " in l)


def diff(a_path, b_path):
    """What differs between the rigs of two runs, one line each: kernel, the named packages, GPUs,
    outputs, open windows by app, the GPU's DPM level, then every other changed package."""
    a, b = (json.loads(Path(p).read_text()) for p in (a_path, b_path))
    out = []

    def cmp(label, x, y):
        if x != y:
            out.append(f"{label}: {x} -> {y}")

    for k in ("running", "cmdline", "microcode"):
        cmp(f"kernel {k}", a.get("kernel", {}).get(k), b.get("kernel", {}).get(k))
    ga, gb = a.get("graphics", {}), b.get("graphics", {})
    pa, pb = ga.get("packages", {}), gb.get("packages", {})
    for k in sorted(set(pa) | set(pb)):
        cmp(f"package {k}", pa.get(k, "-"), pb.get(k, "-"))
    for k in ("gpus", "outputs"):
        cmp(k, ga.get(k), gb.get(k))
    wa, wb = ga.get("open_windows", {}), gb.get("open_windows", {})
    cmp("open windows", wa.get("count"), wb.get("count"))
    ba, bb = wa.get("by_app_id", {}), wb.get("by_app_id", {})
    for k in sorted(set(ba) | set(bb)):
        cmp(f"  open windows {k}", ba.get(k, 0), bb.get(k, 0))
    for card in sorted(set(a.get("start", {}).get("gpu", {})) | set(b.get("start", {}).get("gpu", {}))):
        cmp(f"{card} dpm_level at start", a.get("start", {}).get("gpu", {}).get(card, {}).get("dpm_level"),
            b.get("start", {}).get("gpu", {}).get(card, {}).get("dpm_level"))
    ka, kb = _packages_txt(a_path), _packages_txt(b_path)
    if ka is None or kb is None:
        out.append("other packages: a .packages.txt is missing")
    else:
        other = sorted(n for n in set(ka) | set(kb) if ka.get(n) != kb.get(n) and n not in set(pa) | set(pb))
        out.append(f"other packages changed: {len(other)}")
        out += [f"  {n}: {ka.get(n, '-')} -> {kb.get(n, '-')}" for n in other]
    return out


def selftest():
    """The diff on two synthetic manifests: one named package, one window count, one other package."""
    import tempfile  # noqa: PLC0415

    with tempfile.TemporaryDirectory() as tmp:
        docs = []
        for i, (mesa, foot, aom) in enumerate((("26.2.4", 25, "3.15.1"), ("26.2.4", 61, "3.15.2"))):
            m = {"kernel": {"running": "7.2.9"}, "graphics": {"packages": {"mesa": f"mesa {mesa}"}, "gpus": [],
                 "outputs": [], "open_windows": {"count": foot + 1, "by_app_id": {"foot": foot, "editor": i}}}}
            p = Path(tmp) / f"r{i}.manifest.json"
            p.write_text(json.dumps(m))
            Path(tmp, f"r{i}.packages.txt").write_text(f"mesa {mesa}\naom {aom}\nfoot 1.20\n")
            docs.append(p)
        got = diff(*docs)
    want = ["open windows: 26 -> 62", "  open windows editor: 0 -> 1", "  open windows foot: 25 -> 61",
            "other packages changed: 1", "  aom: 3.15.1 -> 3.15.2"]
    print(f"manifest selftest: {'ok' if got == want else f'FAIL {got}'}")
    return 0 if got == want else 1


if __name__ == "__main__":
    if sys.argv[1:2] == ["--selftest"]:
        sys.exit(selftest())
    if sys.argv[1:2] == ["--diff"] and len(sys.argv) == 4:
        print("\n".join(diff(sys.argv[2], sys.argv[3])) or "no difference")
        sys.exit(0)
    s, _ = static(REPO / "target" / "release" / "blik", HERE / "images" / "g80-jpeg", HERE / "viewers.toml", sys.argv, {})
    print(json.dumps({**s, "now": capture("now")}, indent=1))
