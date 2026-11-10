#!/usr/bin/env python
"""T-199, D-287 done-when: blik's brisque plugin within 1 point of OpenCV's
`cv2.quality.QualityBRISQUE` given the same pixels.

Runs blik-core's ignored test `brisque_dump_for_opencv`, which writes each test frame and the
512 px area copy of each CC0 photo of bench/images/public-camera (blik's own copy, the one the `i`
overlay measures) as PNG, with blik's score; then scores each PNG with cv2 (opencv 5.0.0, the
LIVE model in /usr/share/opencv5/quality) and prints both. Exit 1 when a pair differs by 1 point
or more, or fewer than 5 photos were compared.

  python -I scripts/brisque-check.py          (run it under bench_kit's busy.py: it builds)

The photos come from `python -I bench/fetch.py` + `python -I bench/make-sets.py --set
public-camera` (CC0, gitignored).
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import cv2

REPO = Path(__file__).resolve().parent.parent
MODEL = "/usr/share/opencv5/quality/brisque_model_live.yml"
RANGE = "/usr/share/opencv5/quality/brisque_range_live.yml"
TEST = "plugin::tests::wasm::brisque_dump_for_opencv"
FRAMES = {"noise", "sharp", "blurred", "gradient"}
MIN_PHOTOS = 5


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="blik-brisque-") as tmp:
        cmd = ["cargo", "test", "--offline", "-p", "blik-core", "--features", "wasm", "--lib",
               "--", "--ignored", "--exact", TEST]
        run = subprocess.run(cmd, cwd=REPO, stdin=subprocess.DEVNULL, check=False,
                             env={**os.environ, "BLIK_BRISQUE_DUMP": tmp})
        if run.returncode != 0:
            print(f"brisque-check: FAIL, the dump test exited {run.returncode}")
            return 1
        rows = [line.split("\t") for line in (Path(tmp) / "scores.tsv").read_text().splitlines()]
        q = cv2.quality.QualityBRISQUE_create(MODEL, RANGE)
        worst, photos, bad = 0.0, 0, 0
        print(f"{'picture':16s} {'blik':>9s} {'cv2':>9s} {'diff':>8s}")
        for name, blik in rows:
            img = cv2.imread(str(Path(tmp) / f"{name}.png"), cv2.IMREAD_COLOR)
            ref = float(q.compute(img)[0])
            diff = float(blik) - ref
            worst = max(worst, abs(diff))
            photos += name not in FRAMES
            bad += abs(diff) >= 1.0
            print(f"{name:16s} {float(blik):9.4f} {ref:9.4f} {diff:+8.4f}")
    ok = bad == 0 and photos >= MIN_PHOTOS
    print(f"brisque-check: {'PASS' if ok else 'FAIL'}, {photos} photos and "
          f"{len(rows) - photos} frames, the largest difference {worst:.4f} points"
          f"{'' if photos >= MIN_PHOTOS else f' (fewer than {MIN_PHOTOS} photos: fetch public-camera)'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
