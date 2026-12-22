#!/usr/bin/env python
"""The rig manifest of a bench run (journal 0097): everything that could make two runs differ, so
numbers years apart stay comparable (owner, 2026-10-08: "log everything ... blik will have long
life so we need long term numbers").

Since T-055 the record is bench_kit's manifest, one code path with every other project the kit measures; since
bench_kit 0.4.4 the GPU and decode libraries, each card's boot_vga / vbios and the diff are the kit's too. This
file adds only the amdgpu DPM level at start and end (H-39), its line in the diff, and the build line.

bench.py calls `capture()` at the start and the end of a run and `write()` next to its CSV:
`<csv stem>.manifest.json` (the record) and `<csv stem>.packages.txt` (`pacman -Q`, whose sha256 is
in the JSON, so two rigs compare in one line). Process names only, never their arguments (an
argument can be a private path); the kernel command line has its root= UUID redacted (the kit's).

usage: python -I bench/manifest.py            print a manifest of the rig now (no run)
       python -I bench/manifest.py --diff A.manifest.json B.manifest.json
                                               what differs between two runs' rigs (and their .packages.txt)
       python -I bench/manifest.py --selftest  the diff on two synthetic manifests
"""

import hashlib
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
bench_kit.require("0.4.4")
sys.path.insert(0, str(REPO / "scripts"))
import names_check  # noqa: E402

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
    return doc, pk


def labelled(doc, pk, names):
    """A record and its package list with a private project's label in its name's place (D-388): process names, commit
    subjects, packages; the count and the checksum are those of the list as saved."""
    if not names:
        return doc, pk
    pk = names_check.label_packages(pk, names)
    doc = json.loads(names_check.label_text(json.dumps(doc), names))
    return {**doc, "packages_count": len(pk.splitlines()), "packages_sha256": hashlib.sha256(pk.encode()).hexdigest()}, pk


def write(csv_path, static_part, pk, start, end, **kw):
    """The kit's write of a labelled record."""
    names = names_check.rows()
    static_part, pk = labelled(static_part, pk, names)
    start, end = (json.loads(names_check.label_text(json.dumps(d), names or [])) for d in (start, end))
    return kit.write(csv_path, static_part, pk, start, end, **kw)


def diff(a_path, b_path):
    """What differs between the rigs of two runs, one line each: the kit's lines, then each card's DPM level at the
    start, which the kit leaves out with everything else of a run's start and end."""
    a, b = (json.loads(Path(p).read_text()).get("start", {}).get("gpu", {}) for p in (a_path, b_path))
    out = kit.diff(a_path, b_path)
    for card in sorted(set(a) | set(b)):
        x, y = (g.get(card, {}).get("dpm_level") for g in (a, b))
        if x != y:
            out.append(f"{card} dpm_level at start: {x} -> {y}")
    return out


def selftest():
    """The diff on two synthetic manifests: the kit's lines, then the DPM level's."""
    import tempfile  # noqa: PLC0415

    with tempfile.TemporaryDirectory() as tmp:
        docs = []
        for i, (mesa, foot, aom) in enumerate((("26.2.4", 25, "3.15.1"), ("26.2.4", 61, "3.15.2"))):
            m = {"kernel": {"running": "7.2.9"}, "graphics": {"packages": {"mesa": f"mesa {mesa}"}, "gpus": [],
                 "outputs": [], "open_windows": {"count": foot + 1, "by_app_id": {"foot": foot, "editor": i}}},
                 "start": {"gpu": {"card1": {"dpm_level": ("auto", "high")[i]}}}}
            p = Path(tmp) / f"r{i}.manifest.json"
            p.write_text(json.dumps(m))
            # two boxes' lists: the kit's first line differs by its host and is no package
            head = f"# pacman -Q of the measuring machine (the one that ran the bench), host: box{i}; the manifest's"
            Path(tmp, f"r{i}.packages.txt").write_text(f"{head}\nmesa {mesa}\naom {aom}\nfoot 1.20\n")
            docs.append(p)
        got = diff(*docs)
    want = ["graphics.open_windows.by_app_id.editor: 0 -> 1", "graphics.open_windows.by_app_id.foot: 25 -> 61",
            "graphics.open_windows.count: 26 -> 62", "other packages changed: 1", "  aom: 3.15.1 -> 3.15.2",
            "card1 dpm_level at start: auto -> high"]
    print(f"manifest selftest: {'ok' if got == want else f'FAIL {got}'}")
    names = [(1, "zorb", "a made-up tool", names_check.pattern("zorb"))]
    doc, pk = labelled({"top": ["zorb 9.0%"], "packages_count": 2, "packages_sha256": "old"}, "aom 1-1\nzorb 2-1", names)
    lab = (pk == "aom 1-1\na-made-up-tool 2-1" and doc["top"] == ["a made-up tool 9.0%"]
           and doc["packages_sha256"] == hashlib.sha256(pk.encode()).hexdigest())
    print(f"manifest selftest, labels: {'ok' if lab else f'FAIL {doc} {pk!r}'}")
    return 0 if got == want and lab else 1


if __name__ == "__main__":
    if sys.argv[1:2] == ["--selftest"]:
        sys.exit(selftest())
    if sys.argv[1:2] == ["--diff"] and len(sys.argv) == 4:
        print("\n".join(diff(sys.argv[2], sys.argv[3])) or "no difference")
        sys.exit(0)
    s, _ = static(REPO / "target" / "release" / "blik", HERE / "images" / "g80-jpeg", HERE / "viewers.toml", sys.argv, {})
    print(json.dumps({**s, "now": capture("now")}, indent=1))
