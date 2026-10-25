# S23 - keyframe_slideshow: RUN

**Risk (T-125, D-186):** a video's grid cell could cycle a few of its keyframes while it is
hovered or selected, if they can be gathered fast enough. blik's grid draws a video's cell with a
libmpv core in software (one per grid worker, D-186), so that is the path measured; S17's libav
tool (spikes/video_preview, `video-preview preview`) runs beside it as the other candidate.

**Criterion (written before the run, the plan of 2026-10-25):** PASS if one core has 6 keyframes
of the worst S22 clip ready at grid size (256 px) within 1 s of its start, the core's creation and
the file's load included.

**What the session runs** (from the repo root; the S22 clips come from
`sh spikes/libmpv_embed/make-clips.sh`, 30 s each, H.264 / HEVC / AV1, 1080p and 4K, HDR10 and HLG):
```
python -I ../bench_kit/tools/marker.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --manifest-path spikes/keyframe_slideshow/Cargo.toml
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/video_preview/Cargo.toml
python -I ../bench_kit/tools/busy.py -- sh spikes/keyframe_slideshow/run.sh
python -I spikes/keyframe_slideshow/summary.py spikes/keyframe_slideshow/results/<date>.jsonl
```
`keyframe-slideshow CLIP [plain|fast] [PX] [THREADS]`: one process per run; the file loaded at
1/16 of its length, then keyframe seeks (`absolute-percent+keyframes`) to 3/16 .. 15/16; each
frame rendered fit into PX. `plain` = the grid core's options (video.rs `ThumbCore`); `fast` adds
thumbfast's (po5/thumbfast: `vd-lavc-skiploopfilter=all`, `vd-lavc-fast`, small demuxer buffers,
`sws-scaler=fast-bilinear`); THREADS = `vd-lavc-threads` (run.sh: 0 for plain, 2 for fast).

Nothing here takes the display or the owner's files. Results: RESULTS.md.
