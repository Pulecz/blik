# 0093 - Why GL looked faster, and `[perf] renderer` (T-048, D-110)

- **Date:** 2026-10-08
- **Commits:** 36f6c7e (the bench switch), c2f956f (the table), this commit
- **Tier:** 2
- **Decisions:** D-110 (new), D-106, R-9, D2
- **Done when:** a bench run of the four configs on the owner's go + an owner ruling

> Plain English for an owner who does not read Rust fluently.

## What + why
S10 (journal 0088) found by accident that blik on OpenGL took 179 MB of graphics memory (VRAM)
against 298 on Vulkan, and started 86 ms sooner. Before making GL the default, we needed to know
why. Reading the wgpu source gave three bets:
- **VRAM:** wgpu's Vulkan backend reserves graphics memory in big blocks, 128-256 MB, unless told
  otherwise (`MemoryHints::Performance`). egui never tells it otherwise. With
  `MemoryHints::MemoryUsage` the blocks are 8-64 MB.
- **Start:** the Vulkan loader opens every installed driver. This machine has 14 (radv, lavapipe,
  Intel, ARM, ...), though only radv drives the card.
- **GL's hidden cost:** wgpu's GL backend copies the whole window once more every frame.

The bench ran blik four ways on DP-1 on the owner's go (BENCHMARKS, "T-048 renderer run"):
- **VRAM:** the block size explains it all. Vulkan with small blocks used 121 MB, less than GL
  (179) and well under the default (285). After 10 zoom steps: 166, 230 and 285 MB.
- **Start:** the driver scan costs about 33 ms (radv-only Vulkan, 99 ms against 132 to App::new).
  GL is still about 55 ms sooner than that. The rest is the Vulkan device setup itself, which
  small blocks don't change.
- **Next image and zoom:** the same in all four (29-37 ms, 11.5-12.5 ms a step); idle 0 %.

The owner ruled (D-110):
- the default is Vulkan with small blocks;
- `[perf] renderer` picks `"vulkan-performance"` (big blocks, the old behaviour) or `"gl"`;
- the config comment says the difference is small, and that big blocks may help a case that needs
  more VRAM at once.

The bench-only env variable from 36f6c7e is gone; the key replaces it. The bench table sets each
row's renderer through a seeded config file (`bench/seed/<row>/blik/config.toml`).

## Concepts explained
- **Why reserve memory in blocks.** Vulkan limits how many separate allocations a program may
  hold, so libraries grab a big block and carve textures out of it. A big block means fewer calls
  to the driver, but the whole block counts as used even when half of it is empty. blik's
  textures are a few photos and the UI, so the small blocks fit them better.
- **`vulkan` still falls back to GL.** The default keeps egui's choice of adapter: Vulkan where
  the machine has it, OpenGL where it doesn't. It only changes the memory request. `gl` forces
  OpenGL.

## Key files walked
- `crates/blik/src/main.rs`: `gpu_renderer` builds the wgpu setup for each setting; test
  `each_renderer_setting_builds_its_setup`.
- `crates/blik-core/src/config.rs`: `Renderer`, `perf_renderer_from_toml`; test
  `perf_renderer_parses_defaults_and_warns`.
- `crates/blik-core/default-config.toml`: the `renderer` comment with the numbers.
- `bench/viewers-t048.toml` and `bench/seed/blik-{vk,vk-radv,gl}/`: the rerunnable table.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** small blocks cost nothing on other cards. **Would break if:** an iGPU or an older
  card shows slower zoom or upload with them. **Check:** the Toshiba (H-4). The fallback is
  `renderer = "vulkan-performance"`. **DESIGN bet:** D-110.
- **Assumed:** the seeded config reaches blik exactly as the env variables did. **Would break
  if:** the seed lands in the wrong folder. Then the rows measure the default. UNVERIFIED until
  the next run of the table; the VRAM column shows it at once (121 against 285).
- **Assumed:** the 3440x1385 GL window is harmless. **Would break if:** it is GL presenting at a
  wrong size (a blurred frame). Not looked at; GL is opt-in now.
- The run started at load1 3.2. The harness gate is 2, and the owner overrode it ("no load for
  minutes now"): the 1-minute average was still decaying from the build. Each pair of rows ran
  back to back, so the comparison holds even if the absolute times are a little high.

## How to verify
- `just test`: the two tests above.
- `python bench/bench.py --viewers-file bench/viewers-t048.toml --tag t048 --runs 5 --next --idle
  --occluded --zoom --idle-runs 3` (the owner's go first): the VRAM column should repeat
  121 / 285 / 285 / 179 MB.
