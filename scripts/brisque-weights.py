#!/usr/bin/env python
"""T-199, D-287: OpenCV's BRISQUE model (the LIVE database's trained SVR) into blik's brisque
plugin, as plugins/brisque/src/brisque-live.bin (in src/, so blik-core's build.rs rebuilds the
plugin when it changes). Run once; the output is committed.

Reads the two files python-opencv installs (opencv 5.0.0-13, Apache-2.0):
  /usr/share/opencv5/quality/brisque_model_live.yml   the SVR: support vectors, alphas, rho, gamma
  /usr/share/opencv5/quality/brisque_range_live.yml   each feature's min and max row
and writes, little-endian:
  b"BRISQUE1"                 8 bytes
  u32 support vector count    (774)
  u32 feature count           (36)
  f64 gamma, f64 rho          the RBF kernel's gamma, the decision function's rho
  f32 min[36], f32 max[36]    the range file's two rows
  f64 alpha[n]                the decision function's alphas, in its sv_index order
  f32 sv[n][36]               the support vectors, in the same order
The sources' SHA-256 is checked first, so another model never turns into the same asset name.

  python -I scripts/brisque-weights.py [--check]
--check compares the written file with what the sources give and exits 1 on a difference.
"""
import hashlib
import struct
import sys
from pathlib import Path

import cv2
import numpy as np

MODEL = Path("/usr/share/opencv5/quality/brisque_model_live.yml")
RANGE = Path("/usr/share/opencv5/quality/brisque_range_live.yml")
SHA256 = {
    MODEL: "4c44c7eec9e5139830c0bb0e4a044c9cd351ba5bbc9e3798beca3243e2782ff4",
    RANGE: "a18427f4f7ad087524bd0d63389649a3899b51ca6d44a4d5f8d8171f1f914a9c",
}
OUT = Path(__file__).resolve().parent.parent / "plugins" / "brisque" / "src" / "brisque-live.bin"


def build() -> bytes:
    for path, want in SHA256.items():
        got = hashlib.sha256(path.read_bytes()).hexdigest()
        if got != want:
            sys.exit(f"brisque-weights: {path.name} has sha256 {got}, expected {want}")
    svm = cv2.ml.SVM_load(str(MODEL))
    if svm.getType() != cv2.ml.SVM_EPS_SVR or svm.getKernelType() != cv2.ml.SVM_RBF:
        sys.exit("brisque-weights: the model is not an RBF epsilon-SVR")
    sv = svm.getSupportVectors()
    rho, alpha, index = svm.getDecisionFunction(0)
    alpha = np.asarray(alpha, dtype=np.float64).ravel()
    index = np.asarray(index).ravel()
    fs = cv2.FileStorage(str(RANGE), cv2.FILE_STORAGE_READ)
    rng = fs.getNode("range").mat()
    fs.release()
    n, feats = sv.shape
    if rng.shape != (2, feats) or alpha.shape != (n,) or index.shape != (n,):
        sys.exit(f"brisque-weights: shapes sv {sv.shape} range {rng.shape} alpha {alpha.shape}")
    sv = np.ascontiguousarray(sv[index], dtype="<f4")
    out = b"BRISQUE1" + struct.pack("<IIdd", n, feats, svm.getGamma(), rho)
    out += np.ascontiguousarray(rng, dtype="<f4").tobytes()
    out += np.ascontiguousarray(alpha, dtype="<f8").tobytes()
    out += sv.tobytes()
    return out


def main() -> int:
    data = build()
    if "--check" in sys.argv[1:]:
        same = OUT.is_file() and OUT.read_bytes() == data
        print(f"brisque-weights: {OUT.name} {'matches' if same else 'DIFFERS from'} the sources")
        return 0 if same else 1
    OUT.write_bytes(data)
    print(f"brisque-weights: wrote {OUT.name}, {len(data)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
