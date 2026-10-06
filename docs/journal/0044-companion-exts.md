# 0044 - Companions are a config list; JSON sidecars travel with their image (T-024)

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-056
- **Done when:** parser + warning tests, companion tests for both JSON names, never another
  image; ships with T-020 in 0.6.2.

> Plain English for an owner who does not read Rust fluently.

## What + why
When blik moves, copies or trashes an image, files that belong to it go along: its `.xmp`,
the RAW half of a RAW+JPEG pair (journal 0026). The owner keeps JSON metadata next to
images, named both ways - `image-1245.json` and `image-1245.jpeg.json` - and `json` was not
in blik's fixed list, so those files stayed behind when the image was culled.

Now the list is a config key, `[cull] companion_exts`, whose default is the old list plus
`json`. The "full name" form (`<image>.<ext>`, the gallery-dl and darktable style) used to
cover only `.xmp`; it now covers `.json` too. An image type in the list (say `png`) is
dropped with a warning: a companion must never be another image of the folder, or moving one
photo would quietly take another with it.

## Concepts explained (Rust)
- `CompanionRule` replaces the old on / off flag in the cull functions: it carries the list,
  and "off" is simply the empty list - one value instead of a flag plus a global constant.

## Key files walked
- `crates/blik-core/src/fileops.rs` - `CompanionRule`, `companions(image, listing, rule)`.
- `crates/blik-core/src/cull.rs` - the cull ops take `&CompanionRule`.
- `crates/blik-core/src/config.rs` + `default-config.toml` - `companion_exts`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a same-stem `.json` next to an image always belongs to it. **Would break
  if:** a folder holds an unrelated `name.json` beside `name.jpg` (a project file) - it
  would move with the photo; the owner can drop `json` from the list. **DESIGN bet:** D-056.

## How to verify
- `make test`: `fileops::tests::json_sidecars_in_both_name_styles_and_a_custom_list`,
  `config::tests::companion_exts_parse_drop_images_and_off_wins`; `--selftest-cull` on a
  generated sandbox passes.