# World scale: should the map's cell shrink from 250 blocks?

> **Out of date (corrected 2026-12-14).** This study was written on 2026-11-14, when the map was `N = 1024` cells of
> `CELL = 250` blocks (a 256 km tile) with `EDGE` 3,000 and `BLEND` 6,000. The map has since been rebuilt at a finer
> scale: today a tile is `N = 512` cells of `CELL = 32` blocks, **16,384 blocks (about 16 km) square**
> (`tile.rs`), with `EDGE` **300** and `BLEND` **500** blocks of open sea where tiles join (`mod.rs`; land keeps
> `MARGIN` 900 blocks from a tile's edge). So the map continues as sea between 16 km tiles, out to vanilla's world
> border. The numbers below are the study's, kept as it measured them.

The Continents map (`ranges/native/continents/tile.rs`) is a grid of `N = 1024` cells of `CELL = 250` blocks: a
256 km tile. The playtest on seed 20261112 found biomes 5 to 25 km across, and asked whether the cell should shrink to
about 100–125 blocks. This note says what that would change, measured with the preview tool where possible.
**`CELL` is unchanged in this branch.**

## How it was measured

A throwaway build with `CELL = 125.0` and `N = 2048` (the same 256 km tile, four times the cells), built into its own
target folder and never committed, compared with the current `CELL = 250` build of this branch (climate mosaic in).
Windows MSVC release, i9-11900KF, on a machine shared with other builds, so timings are one-sample and approximate.
Run with:

```powershell
ranges-preview bench 20261112 300000 1     # tile build time and peak memory (working set, sampled)
ranges-preview rivers 20261112             # tile 0 0's rivers
ranges-preview patches 20261112 -8000 0 40000 16 2000   # biome patch sizes (vanilla's own biome choice)
```

## Results

| | CELL 250 (N 1024) | CELL 125 (N 2048) | ratio |
|---|---:|---:|---:|
| Direct tile build | 13.7 s | 62.9 s | 4.6× |
| First column in an unmade tile (cold) | 11.2 s | 71.9 s | 6.4× |
| `rivers` report's tile build | 10.9 s | 49.3 s | 4.5× |
| Peak memory, bench (home tile + 2 more) | 636 MB | 2,639 MB | 4.1× |
| Warm column | 6.8 µs | 6.8 µs | 1.0× |
| River links / streams / rivers (flow ≥ 25 rain-km2) | 8,388 / 7,053 / 1,290 | 22,898 / 19,519 / 3,033 | 2.7× / 2.8× / 2.4× |
| Waterfalls / plunge pools | 220 / 785 | 461 / 1,524 | 2.1× / 1.9× |
| Oxbow lakes / washes / braided | 45 / 130 / 405 | 346 / 215 / 820 | 7.7× / 1.7× / 2.0× |
| River sinuosity (run over straight line) | 1.218 | 1.184 | |
| Basins | 2,514 | 4,005 | 1.6× |
| Largest basin | 1,265 km2 at 14732 42760 | 1,291 km2 at 14987 43629 | moved 0.9 km |
| Land biome run, median / p90 / length-weighted median | 416 / 1,792 / 1,552 blocks | 416 / 1,792 / 1,552 blocks | 1.0× |
| Climate zone run, length-weighted median | 3,648 blocks | 3,600 blocks | 1.0× |

(Warm-column times here are both from the loaded machine; the like-for-like comparison of this branch with the
previous code is in "Performance" below.)

## What a smaller cell would change

**Biome size: nothing, now.** With the climate mosaic (`ranges/native/continents/climate.rs`) the biomes' size is set
per column by noise of 400–1,800 blocks over the map's zones, not by the cell. Biome and zone sizes measured the same at
125 as at 250. Before the mosaic the cell did matter: every climate value was read bilinearly from the 250-block grid
with nothing finer, so biomes were 1.3–4.3 km (median and length-weighted median) with straight edges along cells.
Halving the cell alone would only have halved the worst of that.

**Thresholds in rain-km2** (`STREAM` 2.5, `RIVER` 25, `BROOK` 1, `WASH_FLOW` 25, `BRAID_FLOW` 10, `DELTA_FLOW` 100) are
areas, so they keep their meaning: flow is accumulated as `rain × CELL²/1e6` km2 a cell. What changes is resolution:
the smallest stream at 250 drains 40 cells, at 125 160 cells, so headwaters reach further up and a valley has more,
finer tributaries. The counts above (2.4–2.8× the rivers and streams) are that, plus the next point.

**The landscape itself is regenerated, not refined.** The erosion loop runs a fixed `STEPS = 60` with per-cell
constants: hillslope creep `D_HILL = 0.18` is a Laplacian in cells (so 4× weaker in blocks at half the cell), the
stream-power term divides by the receiver distance in blocks (2× stronger a step), and uplift `UMAX` is a step's.
At 125 the same 60 steps make a sharper-valleyed, more dissected land: 1.6× the basins, oxbows ×7.7 (more cells meander
past the cut-off threshold). Matching the 250 landscape would mean rescaling `D_HILL` by 4 and retuning `K`, `UMAX`
and `STEPS`, then checking relief and river counts again. Smoothing radii written in km (`2.0 / KM`, `1.5 / KM`,
`3.0 / KM`, the `box_mean` of 1,000 blocks, `box_min` of 4 km) and noise periods in km keep their size in blocks.

**`EDGE` and `BLEND`** (3,000 and 6,000 blocks of open ocean where tiles join) are in blocks and stay as they are; they
are 12 and 24 cells at 250, 24 and 48 at 125.

**Slopes and falls.** Rivers are planned cell to cell: level pools a whole block apart, the drops gathered into rapids,
cascades (`FALL` 10 blocks) and waterfalls. The slope classes (`1/50`, `1/170` rise over run) are per block, but a
cell's drop halves at 125, so more drops fall under a step and are gathered further. The measured result: 2.1× the
waterfalls, the tallest a little lower (36 against 41 blocks), and more plunge pools.

**Build time and memory.** Four times the cells costs 4.5–6.4× the time to make a tile (13.7 → 62.9 s direct; a player
walking into a new tile waits about 72 s instead of 11 s) and about 4× the memory (about 160 MB of grids a tile at 125
against 41 MB, plus river segments). That is the deciding cost: the game makes the home tile before the world loads,
and each neighbour on first approach.

**Saved coordinates.** Continents stay in place (their shapes come from noise in km), but every river, lake, basin,
delta, fall, arch and tarn is re-made and moves (the five largest basins moved 0.8–1.7 km; the home point
moves too, so the world's origin lands on different ground). Everything saved against seed 20261112 would need redoing:
`ranges/docs/test-camera.md`'s pose, the landform tour (`ranges/docs/landforms-tour`, `landform-climate.csv`), the
river, arch and tarn site lists in the docs, the column golden and the tile hashes.

## Recommendation

**Keep `CELL = 250`.** The biome-scale problem was reading the climate straight off the grid, and the mosaic fixes it
per column at a measured cost of about +35% a warm column. Shrinking the cell gives the same biome sizes for 4.5–6×
the tile build time, 4× the memory, a retune of the erosion constants and every saved coordinate re-found.

A smaller cell is worth revisiting only for the rivers: finer headwaters and more, shorter falls. If that is wanted,
try `CELL = 200` (`N = 1280`, 1.56× the cells) with `D_HILL` scaled by `(250/200)²`, before going to 125.

## Performance of the mosaic

Warm `World::column`, a million columns, best of four alternating runs on the loaded machine: 3,973 ns/column before
this branch, 5,358 ns/column with the mosaic (+35%). The mosaic reads 17 octaves of gradient noise a column; it has its
own noise (`climate::gradient`, gradients from a table of 16 directions) because `ops::perlin`'s cosine and sine at
each corner made it +100%. `World::raw` (cirque siting, called many times a column) reads the map's climate without
the mosaic.
