# S16 - busy_clients: do the desktop's other clients delay what the bench's probe sees?

**Question (T-061, journals 0117, 0118):** on DP-1 the probe saw blik's first frame
21.9-26.9 ms after blik's own stamp on 2026-10-09 and 26.9-35.7 ms on 2026-10-11; most
viewers' next image moved +2-9 ms with it. The headless rig did not move. The one recorded
difference between those days: the owner's open windows went 26 -> 62 (foot terminals 25
-> 61), all on hidden workspaces during a batch. The headless sway has no other clients.
The lead: many clients keep sway busy enough that frames reach the screen copy later
(spike S14's kind).

**What it runs:** `run.py` on bench_kit's headless rig, nothing on the owner's display.
- bench.py's own batch, unchanged: blik, swayimg and qView, g80-jpeg, 15 warm runs + run 0,
  `--next`, pinned as usual (D-116), `--no-net`, `--force` (the busy clients raise load1
  for a few seconds at start; both conditions take the same flag).
- With `--clients N`: N foot terminals on workspace `busy` of the rig's sway, started before
  the batch and hidden while it runs, as the owner's terminals are. Each prints a line and
  sets its title every 50 ms. They get an empty config dir and are stopped by their own
  process groups at the end; the rig's teardown is the second net.
- The CSV and manifest go to `spikes/busy_clients/results/`, never `bench/results/`.

## Commands (repo root)
```
python -I spikes/busy_clients/run.py --clients 0 --tag c0-r1
python -I spikes/busy_clients/run.py --clients 60 --tag c60-r1
python -I spikes/busy_clients/run.py --clients 0 --tag c0-r2
python -I spikes/busy_clients/run.py --clients 60 --tag c60-r2
python -I bench/compare.py spikes/busy_clients/results/*c0-r1.csv -- spikes/busy_clients/results/*c0-r2.csv
python -I bench/compare.py spikes/busy_clients/results/*c0-r[12].csv -- spikes/busy_clients/results/*c60-r[12].csv
```
About 4 minutes each run. Before it: no other project's rig or bench running, load1 < 1.5.

## Verdict rule
- **PASS for the lead:** the control (c0 vs c0) passes, and with 60 clients blik's
  `probe_delta_internal` and the viewers' `next_t_image` rise past the compare rule
  (max(5 %, 3 ms) and the larger IQR).
- **FAIL for the lead:** the control passes and 60 clients move neither. The cause is then
  elsewhere (T-061's next lead: the phase at 175 Hz), and DP-1 runs are needed.
- The control failing makes the run inconclusive.

Results: [RESULTS.md](RESULTS.md).
