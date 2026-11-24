# S35 - jxl_module: RUN

**Status (2026-11-24):** run, PASS (RESULTS.md, journal 0374); designed 2026-11-20.
The criterion below was fixed before the first run (T-349, the owner: "spike in next session").

**Risk (T-347, D-338, DESIGN 37):** libjxl's soname moves with each minor release (0.12 ->
0.13 on 2026-11-20), and a linked blik then stops before its first line (POSTMORTEM
2026-11-20). DESIGN 37 moves libjxl into a module opened with dlopen at the first JPEG XL,
so a missing libjxl pauses JPEG XL alone. Before app code: does a cdylib built in the
workspace load, decode and unload as the design says, at the linked build's speed, and does
the binary start without libjxl?

**The program (spikes/jxl_module/, its own workspace, its own target/):**
- `jxlmod/`: a cdylib linked to libjxl through jpegxl-rs (the version blik-core pins). It
  exports `blik_jxl_vtable(abi: u32) -> *const Vtable`; the vtable decodes a buffer to RGBA8
  / RGBA16 with its ICC profile, and frees a result. Every function catches a panic and
  returns an error code.
- `host/`: a binary with no libjxl in its NEEDED list. It dlopens the module (`RTLD_NOW |
  RTLD_LOCAL`) at the first JPEG XL and decodes the T-105 fixtures through it. Without the
  module or libjxl it prints the paused line with dlerror's text and goes on.
- `linked/`: the same decode loop linked to jpegxl-rs directly, the reference.

**Measured (one run each; a second only if a result is unclear):**
1. `readelf -d host` names no libjxl. The host decodes every T-105 fixture through the
   module, with output byte for byte equal to `linked`'s.
2. With a scratch library directory that holds every library but libjxl (`LD_LIBRARY_PATH`
   plus a module whose libjxl cannot resolve), the host starts and prints "JPEG XL paused:
   libjxl.so.0.13 ..." with the missing name, exit 0.
3. Decode time per fixture through the module against `linked`: the median of 20 runs each,
   on one pinned core. PASS within 3 % or 1 ms, whichever is larger.
4. The module's size on disk, and the host's start (`--version`-like path) with the module
   never opened, against a host with no JPEG XL code at all.

**PASS** needs 1, 2 and 3. 4 is recorded, not judged. **FAIL** if a panic or an allocation
crosses the boundary wrongly (the vtable's free not used), or 3 misses its bar.

**Runs on:** this PC's build tools, or testpc while this PC is busy; no display, no owner
step.

Results go to RESULTS.md (`Verdict:` first).
