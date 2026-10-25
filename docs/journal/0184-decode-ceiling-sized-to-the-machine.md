# 0184 - decode_max_mb sized to the machine at the first start

- **Date:** 2026-10-25
- **Commits:** (this) feat(config): the first config write sizes `decode_max_mb` to the RAM
- **Tier:** 2
- **Decisions:** D-203 (DESIGN 19.1)
- **Done when:** unit tests per RAM size (2, 8, 32, 64, 512 GB) and an unreadable RAM size ->
  2048; a headless first start in scratch XDG dirs writes the value into config.toml (proposed in
  the 0.6.51 report, the owner: "T-141 now")

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner asked for blik to "detect RAM size on first run and set the decode_max_mb
automatically per PC". The ceiling from journal 0183 is one number for every machine: 2048 MiB.
That is a lot on a 4 GB laptop and little on this 96 GB box. blik already writes a complete
config file once, at the first start (the chrome question, D-126) or on `blik init`. That write
now also reads the machine's RAM and puts an active line into `[perf]`:

    decode_max_mb = 23552  # a quarter of this machine's RAM (92 GiB), set at the first start

The rule is a quarter of the RAM. The RAM is counted in whole GiB, rounded up, because the
kernel reports a little less than what is installed: an 8 GB machine shows about 7.6 GiB. 7.6
rounds up to 8, so its value is 2048 rather than 1945. The value stays within the key's range,
256 .. 65536. This box has 96 GB installed and the kernel reports 92 GiB (part goes to the
integrated GPU), so it gets 23552. If /proc/meminfo cannot be read, the template is written as
shipped, which leaves the commented 2048 default. A config file that already exists is never
touched (create_new, as before). On machines that already have a config, a user who wants the
new value copies the line by hand.

The plan said "nearest 256 MiB". The first test showed that this gives 32 GB machines 7936,
because their kernel reports about 31.3 GiB. Counting whole GiB gives the round numbers a
person expects: 2048, 4096, 8192.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Reading the RAM.** Linux publishes it as text in `/proc/meminfo`, one line per value, e.g.
  `MemTotal:       96363216 kB`. blik finds that line, checks the unit is `kB`, and divides.
  Anything unexpected (no such line, not a number, another unit) gives "unknown", never a guess.
- **Replacing a marker in the template.** The shipped template has a fixed commented block,
  `# [perf]` followed by its keys. The first write swaps that exact block for one with `[perf]`
  active and the `decode_max_mb` line set; the other perf keys stay comments. The first-run
  answer does the same with `[ui] chrome` (D-126). A unit test checks the block appears exactly
  once in the template, so a later template edit cannot silently break the swap.
- **The RAM as an argument in tests.** The functions take the RAM as a parameter
  (`Option<u64>`), so the tests can pretend to be a 2 GB or a 512 GB machine. Only the public
  entry points read the real /proc/meminfo.

## Key files walked
- `crates/blik-core/src/config.rs`:
  - `mem_total_mib`, `ram_gib`, `decode_max_for_ram`, `machine_config`, `machine_ram_mib`;
  - `init_at` and `write_first_run_at` write the machine's template.
- `scripts/chrome-test.py` - `decode_max_for_this_box` (the same rule in Python); the first-run
  check reads the line back from the written config.
- `crates/blik-core/default-config.toml` - the key's comment says the first start writes it.

## Measured / checked (2026-10-25, desktop, MemTotal 96363216 kB)
- Unit tests: 1900 MiB -> 512, 7800 -> 2048, 15900 -> 4096, 32100 -> 8192, 64200 -> 16128
  (63 GiB; a 64 GB machine with 1.3 GiB reserved), 65100 -> 16384, 94104 -> 23552, 515000 ->
  65536 (the top), 200 -> 256 (the floor), unknown -> 2048. MemTotal parsing: the real line, no
  line, not a number, not kB, empty. The written template parses with no warnings and the other
  perf keys keep their defaults.
- `blik init` with scratch XDG dirs: `decode_max_mb = 23552  # a quarter of this machine's RAM
  (92 GiB), set at the first start`.
- `just chrome-test`: 34/34, including the new check that the first-run answer's config holds
  23552.
- `just test`, `just test-minimal`, clippy (package features + wasm, and
  `--no-default-features`) zero warnings, `just fmt-check`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a quarter of the RAM is a sane ceiling for one picture. **Would break if:** the
  grid's six workers meet six pictures at that size at once: 1.5 RAM in theory. T-142 explores
  decoding big pictures in less memory. **DESIGN bet:** D-203.
- **Assumed:** the RAM at the first start is the machine's RAM for good. **Would break if:** the
  config moves to another machine (a synced dotfiles repo) or the RAM changes; the line says
  which RAM it came from, so a reader can see it is stale. **DESIGN bet:** D-203.
- **Assumed:** /proc/meminfo exists (Linux). **Would break if:** blik runs elsewhere (the
  Windows try-build, T-071): it reads "unknown" and keeps 2048.

## How to verify
- `just test` (the tests named above), `just chrome-test`.
- With scratch dirs: `XDG_CONFIG_HOME=/tmp/x blik init`, then `grep decode_max_mb
  /tmp/x/blik/config.toml` shows a quarter of the machine's RAM in whole GiB.
