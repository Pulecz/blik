# 0570 - four wishes on a branch: the first half

- **Date:** 2026-12-26
- **Commits:** the commits of T-600, T-601, T-602 and the arithmetic of T-604, on the branch `next`
- **Tier:** 2
- **Tasks:** T-600, T-601, T-602, T-604
- **Decisions:** D-496 to D-500 (DESIGN 56)
- **Done when:** the four rows' lines; what is new to look at waits for the owner's yes to its drawing (D-401)

## What + why
The media library organizer sent four wishes of the owner's. They are built on a local branch, `next`, because 0.7.0
waits on `main` for its stamp and the public copy is made from `main` (D-496).

**A layout without a cut** (T-604, the arithmetic only). The letter asked for a layout that always fills the window and
cuts up to 10 % off a tile for it. The owner did not want any cut, and wanted to zoom: from 12 open tiles to 8, 6, 4, 3
and 2 and back.

Without a cut the question is which way to pack shapes that are given. `mosaic.rs` cuts the window in two again and again,
and each way to do that is a tree. A tree has one shape however large it is drawn, so whether it fits the window is known
at once. Each tile has a wish for a share of the window, falling with its number, and the best tree is the one with the
largest sum of wish times the logarithm of the area. The logarithm matters: no tile can vanish, since the logarithm of
nothing is infinitely bad.

The first try had a rule in place of the wish: no tile larger than one before it. With mixed shapes it squeezed the last
tiles to a line and left two thirds of the window black with three upright and wide ones. The wish does it without a rule.

What it covers of the owner's window, 3440 x 1440, against `best`:

| Tiles shown | mixed shapes, mosaic | best | all 16:9, mosaic | best |
|---|---|---|---|---|
| 12 | 98 % | 70 % | 97 % | 96 % |
| 8 | 97 % | 50 % | 98 % | 68 % |
| 6 | 95 % | 67 % | 96 % | 91 % |
| 4 | 79 % | 55 % | 96 % | 72 % |
| 3 | 90 % | 80 % | 92 % | 92 % |
| 2 | 96 % | 45 % | 69 % | 69 % |

It takes 9 ms for 12 tiles and 17 ms for 99, once each time a shape changes.

## Concepts explained
- **Dynamic programming:** the best tree for tiles 1 to 6 is made of a best tree for 1 to k and one for the rest. So the
  best trees of all short runs are made first and kept, and nothing is worked out twice. That is only right because the
  worth of a tree is a sum over its parts.
- **Why a logarithm turns a product into that sum:** a tile's share of the window is its share of its block, times the
  block's share of the next one, and so on. The logarithm of a product is the sum of the logarithms.

## Key files walked
- `crates/blik-core/src/mosaic.rs` - `mosaic`, `Runs::made_of` - the trees; `Runs::place` - where the tiles lie.
- `crates/blik-core/src/tiles.rs` - `zoomed` - the next number of tiles.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two tiles that change seats at most four places apart find a good enough order. **Would break if:** a list
  has all its upright tiles at one end; then some black stays. **DESIGN bet:** D-497.

## How to verify
`cargo test -p blik-core --lib -- mosaic zoom_goes`
