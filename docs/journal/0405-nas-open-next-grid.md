# 0405 - open, next and the grid from the NAS (T-067 part 4, B-87)

- **Date:** 2026-11-24
- **Commits:** see the git log for T-067 part 4 (bench.py's `--nas` with this entry)
- **Tier:** 2
- **Decisions:** D-357
- **Done when:** a method note in bench/README, its selftest, a first headless run, a BENCHMARKS
  row (T-067's done when, per measurement)

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-24: "T-067 part 4 can run, right?" Part 4 asks how fast the viewers open a
picture, step to the next and open a folder's grid when the pictures are on the NAS (an sshfs
folder) and not on this PC's own disk.

bench.py copies each set to a scratch folder before every batch, so the viewers only ever touch
copies. `--nas DIR` puts those copies, and the 10000-file grid folder, in a folder on the NAS
instead. The rest stays local: blik's config and cache folders, the rig and the logs. Then the same
batch runs twice, back to back on this PC: once from the local disk, once from the NAS.

## Concepts explained
- **The sentinel:** bench.py deletes only folders it made. It marks each place it writes with a
  sentinel file, and its delete guard refuses any folder outside a marked place. With `--nas` there
  are two marked places: the scratch and DIR. `--selftest-nas` checks seven cases of the guard.
- **Warm on sshfs is not warm:** the NAS is mounted with sshfs and without `kernel_cache`. FUSE then
  drops this PC's cached copy of a file each time it is opened, so even a "warm" run reads the
  picture over the network. A `file-cold` run drops this PC's cache first; the NAS's own cache
  stays warm either way, so no row here means "the NAS's disks spin up".

## Results (B-87)
Medians, local -> NAS:

| what | blik | qView | swayimg |
| --- | --- | --- | --- |
| picture on screen, warm | 91.1 -> 123.3 ms | 116.8 -> 125.7 | 140.5 -> 145.4 |
| picture on screen, file-cold | 102.2 -> 123.3 | 119.6 -> 124.4 | 140.3 -> 146.0 |
| next picture, warm | 28.6 -> 22.6 | 34.7 -> 33.4 | 35.8 -> 35.3 |
| grid of 10000, first screen | 233.3 -> 402.1 | (no grid) | 403.2 -> 401.6 |

- blik is still the fastest open from the NAS (123 against 126 and 145). It loses the most, though:
  32 ms against qView's 9 and swayimg's 5.
- blik's grid loses 169 ms and only ties swayimg's from the NAS, where swayimg loses nothing.
- blik's own decode stamp grows from 43 to 76 ms, while its CPU per open falls from 100 to 70 ms. So
  blik waits for reads; it does not work more. Where it waits is T-371.
- The next picture stays as fast or gets faster: blik's read-ahead has the neighbour on screen
  ready.

## Key files walked
- `bench/bench.py`:
  - `--nas` and `img_root`;
  - `inside_sandbox`, the delete guard over two roots;
  - `selftest_nas`.
- `bench/README.md` - the method note: what stays local, and the warm and cold limits.
- `bench/results/2026-11-24-desktop-public-camera-headless{,-nas}.csv`, their manifests (`images_on`
  names the NAS) and package lists; the proof shots stay untracked, as every batch's.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the two halves see the same box. They ran 19 minutes apart at load1 1.77 and 1.83,
  on the same uptime band, both rig-preflight ok. **Would break if:** the owner's apps loaded one
  half more than the other. The other viewers' small changes say the box held.
- **Assumed:** the NAS's own cache holds the 10 pictures in both halves. **Would break if:** the NAS
  evicted them, which only makes the NAS half slower for all three viewers alike.
- **Limit:** one NAS, one network, sshfs only (no NFS or SMB). Each condition has one batch.
- **Risk:** the bench wrote 4.3 GB on the owner's NAS, under blik_test/bench/nas-scratch.
  It stays until T-371 has run; a `--nas` run deletes only what it made.

## How to verify
- `python -I bench/bench.py --selftest-nas` prints `nas selftest: ok (7 cases)`.
- The two CSVs above, through any median: the numbers in the table.
