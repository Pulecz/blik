#!/usr/bin/env python
"""The rig manifest of a bench run (journal 0097): everything that could make two runs differ, so
numbers years apart stay comparable (owner, 2026-10-08: "log everything ... blik will have long
life so we need long term numbers").

Since T-055 the record is bench_kit's manifest (version 2: `tested`, `files_sha256`,
`contender_versions`, the kit's thermal and load readings), one code path with every other project
the kit measures; this file adds only what blik records beyond it: the GPU and decode libraries the
contenders draw with, each card's boot_vga / vbios, the amdgpu DPM level at start and end (H-39), the
build line, and `--diff`. Manifests written before T-055 (version 1: `blik`, `bench_files_sha256`,
`viewer_versions`) still diff: `--diff` reads only the keys both versions share.

bench.py calls `capture()` at the start and the end of a run and `write()` next to its CSV:
`<csv stem>.manifest.json` (the record) and `<csv stem>.packages.txt` (`pacman -Q`, whose sha256 is
in the JSON, so two rigs compare in one line). Process names only, never their arguments (an
argument can be a private path); the kernel command line has its root= UUID redacted (the kit's).

usage: python -I bench/manifest.py            print a manifest of the rig now (no run)
       python -I bench/manifest.py --diff A.manifest.json B.manifest.json
                                               what differs between two runs' rigs (and their .packages.txt)
       python -I bench/manifest.py --selftest  the diff on two synthetic manifests
"""

import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
KIT = Path(os.environ.get("BENCH_KIT", REPO.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
try:
    import bench_kit
    from bench_kit import manifest as kit
except ImportError as e:
    raise SystemExit(f"bench/manifest.py needs bench_kit at {KIT} (BENCH_KIT=...): {e}") from None
bench_kit.require("0.3")

# The kit records mesa, vulkan-radeon, vulkan-icd-loader, libdrm, sway, wlroots0.19, xorg-xwayland and the
# firmware; blik adds the rest of the GPU stack and the decoders and toolkits the contenders draw with (owner,
# 2026-10-11: "keep noting every package that could affect gpu, so not just kernel, mesa, radeon drivers and
# such"). Only installed ones are recorded.
GPU_PACKAGES = ["libglvnd", "llvm-libs", "spirv-tools", "wayland", "pixman", "grim"]
DECODE_PACKAGES = ["libjpeg-turbo", "libpng", "libwebp", "libavif", "dav1d", "aom", "libheif", "libjxl", "giflib",
                   "librsvg", "libtiff", "gdk-pixbuf2", "imlib2", "glycin", "gtk3", "gtk4", "qt5-base", "qt6-base"]
BUILD = "just bench-build (turbo, avif-out, heif, libwebp, png-squeeze, jxl, ipc, http, wasm, video, comics)"


def _out(argv):
    """stdout of a short query, or `? (why)`."""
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


def graphics_extra(graphics):
    """blik's additions to the kit's `graphics` record, in place: more packages, each card's boot_vga and vbios."""
    installed = set(_out(["pacman", "-Qq"]).split())
    for p in GPU_PACKAGES + DECODE_PACKAGES:
        if p in installed and p not in graphics["packages"]:
            graphics["packages"][p] = _out(["pacman", "-Q", p])
    for g in graphics["gpus"]:
        dev = Path("/sys/class/drm") / g["card"] / "device"
        g["boot_vga"], g["vbios"] = _read(dev / "boot_vga"), _read(dev / "vbios_version")
    return graphics


def gpu_state():
    """Per card: the amdgpu DPM level (the owner may hold it at high / profile_peak, H-39) and the
    current GFX clock line of pp_dpm_sclk (S = the core asleep)."""
    out = {}
    for card in sorted(Path("/sys/class/drm").glob("card[0-9]")):
        dev = card / "device"
        sclk = [l.strip() for l in _read(dev / "pp_dpm_sclk", "").splitlines() if l.strip().endswith("*")]
        out[card.name] = {"dpm_level": _read(dev / "power_dpm_force_performance_level", "?"), "sclk_now": sclk[0] if sclk else "?"}
    return out


def capture(phase, rig=None):
    """The part that can change during a run (start / end): the kit's, plus each card's DPM level. With `rig`
    (`--rig headless`), the kit's load reading of it goes in too (bench_kit 0.2.48's note, T-156)."""
    return {**kit.capture(phase, rig=rig), "gpu": gpu_state()}


def static(blik_bin, set_toml, viewers_file, argv, viewer_versions):
    """SET_TOML: the set toml the run read, bench/sets/<set>.toml or a --images folder's SET.toml (D-298)."""
    files = [HERE / "bench.py", HERE / "manifest.py", Path(viewers_file), HERE / "sets" / "SOURCES.toml",
             Path(set_toml)]
    doc, pk = kit.static("image_viewer_organizator", REPO, tested=blik_bin, files=files, argv=argv,
                         contenders=viewer_versions, probes=["region"], driver=HERE / "bench.py",
                         extra={"build": BUILD, "rustc": _out(["rustc", "--version"])})
    graphics_extra(doc["graphics"])
    return doc, pk


write = kit.write


def _packages_txt(manifest_path):
    f = Path(str(manifest_path).removesuffix(".manifest.json") + ".packages.txt")
    if not f.exists():
        return None
    # bench_kit 0.2.61 opens the file with a `# pacman -Q of the measuring machine ...` line naming
    # the box (bench_kit:D-119); its count and sum cover the plain lines below, and so does the diff
    return dict(l.split(" ", 1) for l in f.read_text().splitlines() if " " in l and not l.startswith("#"))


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
            # two boxes' lists: the kit's first line differs by its host and is no package
            head = f"# pacman -Q of the measuring machine (the one that ran the bench), host: box{i}; the manifest's"
            Path(tmp, f"r{i}.packages.txt").write_text(f"{head}\nmesa {mesa}\naom {aom}\nfoot 1.20\n")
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
