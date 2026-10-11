#!/usr/bin/env python
"""S19 timings through bench_kit's cmdbench (n = 5 round-robin): the blur native / wasmtime / wasmi on a
generated 24 MP frame, and the `noop` start of three host builds. Waits for a free box first.

  python -I spikes/wasm_filter/bench.py
"""
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KIT = ROOT.parent / "bench_kit"
sys.path.insert(0, str(KIT))
from bench_kit import cmdbench  # noqa: E402

SPIKE = Path(__file__).resolve().parent
PLUGIN = SPIKE / "plugin/target/wasm32-unknown-unknown/release/blik_spike_s19_plugin.wasm"
HOST = {v: SPIKE / f"host/target-{v}/release/wasm-host" for v in ("none", "wt", "wi")}
FULL = SPIKE / "host/target/release/wasm-host"
OUT = SPIKE / "results"


def stats(c, work, corpus):
    f = work / "stats.json"
    if not f.exists():
        return True, "", {}
    d = json.loads(f.read_text())
    extra = {k: (d[k], "ms") for k in ("internal_ms", "filter_ms", "copy_in_ms", "copy_out_ms", "compile_ms",
                                         "engine_ms", "instantiate_ms")}
    return True, d["checksum"], extra


def wait_free(max_min=30):
    end = time.time() + max_min * 60
    while time.time() < end:
        if subprocess.run([sys.executable, "-I", str(KIT / "tools/marker.py")], capture_output=True).returncode == 0:
            return True
        time.sleep(30)
    return False


def main():
    OUT.mkdir(exist_ok=True)
    corpus = OUT / "corpus"
    corpus.mkdir(exist_ok=True)
    (corpus / "none").write_text("the frame is generated in the host\n")
    free = wait_free()
    print("box free" if free else "box still busy after 30 min: running anyway (the monitor records it)")
    run = lambda mode: lambda w, c: [str(FULL), mode, str(PLUGIN), "--stats", str(w / "stats.json")]  # noqa: E731
    cs = [cmdbench.Contender(m, run(m), {"native": "rustc 1.99", "wasmtime": "wasmtime 49",
                                         "wasmi": "wasmi 2"}[m], stats) for m in ("native", "wasmtime", "wasmi")]
    cmdbench.run(cs, corpus, "blur-24mp", 5, OUT / "blur-24mp.csv", ROOT, project="blik")
    noop = [cmdbench.Contender(f"noop-{v}", (lambda p: lambda w, c: [str(p), "noop"])(p), v)
            for v, p in HOST.items()]
    cmdbench.run(noop, corpus, "start", 21, OUT / "start.csv", ROOT, project="blik")


if __name__ == "__main__":
    main()
