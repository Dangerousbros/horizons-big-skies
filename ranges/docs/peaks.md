# Peaks and volcanoes (after playtest 41)

James: "most summits are flat-topped cliffs; there are no true sharp peaks." This round adds a few landmark summits
over the existing ranges and some volcanoes, in `native/continents/peaks.rs`. Nothing else about the terrain changes:
the peaks are laid on the column after everything else (mod.rs `column_map`, after the soft summit cap), never on a
stream's ground or a still water's, and the rivers are untouched.

## Kinds

- **Horns** (Matterhorn-like): a steep pointed summit with three or four faces and sharp ridges (aretes) running down
  from the point. Each crowns the highest ground of its cell (`HORN`: 2,048-block cells, the massif 108+ over the
  sea), rising 55 to 80 over it.
  - After the review of 2c76a12 (a horn on a broad dome read as a small spire): a horn stands only where its massif
    falls away. On the ground as laid, the land 1.2 ridges out must stand at least 50 under its top on average
    (`HORN_FALL`), and at least 35 under it at 9 of 12 points round it.
  - On the highest massifs the point may be shorter (down to 35% of its rise), but only where the point and the fall
    together come to 110 (`HORN_SHOW`).
  - Horns and pyramids alike: the faces cut down into the massif between the ridges (a horn's by half its planned
    rise, a pyramid's by 0.42), so the ridges stand out from far down and the faces fall steep. The faces are steep, so the rock rule gives them bare rock. They're stepped in
  ragged ledges a few blocks high, where the snow lies. No tree grows on the raised summit.
- **Pyramids** (Everest-like): the greatest summits, on a coarser grid (`PYRAMID`: 4,096-block cells, massif 124+).
  Each stands clear above everything within 1.4 of its ridges' reach. They're broad four-ridged pyramids rising 75 to
  105, with long ridges and a snowy summit. No horn stands in a pyramid's cell.
- **Volcanoes**: a cone with a summit crater.
  - Inland sites (`VOLCANO`) are open ground clear of the streams, with no stream or sea within the cone's reach and
    the land about it fairly even. The cone stands 105 to 140 over its foot and blends into the land at its foot.
  - Volcanic islands (`ISLAND`) rise out of the deep open sea, summits 85 to 115 over the sea.
  - Cover (surface.rs `volcano_cover`): ash-grey tuff down the cone, with andesite and gravel in streaks; basalt and
    blackstone about the rim and in the crater; magma under the lava.
  - Active volcanoes have a lava pool filling the crater's floor, 3 deep over its lowest block (`LAVA_DEEP`), well
    under the rim. No lava runs down the sides.
  - (review of ff087c1: the island at 5610 1072 had no lava in the game, and the inland pool was a blob with its side
    showing over a step) The density's 4-block lattice smooths a small bowl. It had filled the island's crater floor
    3 blocks over the lava's level, so the decoration's lava found no room. Every crater is now cut block-exact in
    terrain.rs `fill_proto` (`peaks::crater_column`):
    - its air is cleared up to 16 over the rim (no lattice steps or spires);
    - its floor is laid to the column's height (the bowl flat-floored, power `BOWL` 4), with any gap under it filled;
    - its lava set from the floor up to the lava's top.
    A column holds lava only where its floor stands under the lava's top, and every column about it is cut to its
    own floor, as high or higher, so every lava block has lava or solid rock on its four sides and under it. The
    sense's `lava` is the same level, so it names lava the world really holds.
  - The crater's rock, from the pool out: magma blocks under the lava and in a ring about it; then a broken band of
    netherrack with patches of sulfur and a little cinnabar near the pool; then blackstone and basalt walls. A dormant
    crater is blackstone and basalt only. Plain sulfur and cinnabar are inert blocks (no block entity; sulfur cubes
    spawn by biome, not on sulfur). Potent sulfur is left out: it is a geyser block entity that makes mobs and players
    nauseous and throws them. No netherite, and no sulfur spikes.
  - Nothing grows or lies in a crater: no vanilla feature but its ores (terrain.rs `vanilla_feature_in_water`), and
    no scree fan, summit rubble, boulder or forest floor (fallen logs, stumps, moss) on a cone (scree.rs, summits.rs,
    boulders.rs, forest.rs). A scree fan had piled
    granite and cobble on the island's crater floor, over the lava.
  - Nothing burnable stands on a cone: no trees, plants or boulders (ecology `on_cone`, the vanilla feature veto,
    species spots).
  - Cold volcanoes are mostly dormant: no lava, and snow-capped above the snow line.
  - (after the review of 2c76a12: a true cone read as machine-made, its block steps as even rings) Each cone is
    uneven, all inside its reach. Its reach and profile vary round it (lopsided), and some have an old collapse scar
    down one flank. Wandering gullies and spurs run down the flanks, lumps lie over it, and an island's shore has
    coves and spurs. About the crater it stays the true cone, so the rim, the bowl and the lava are as before.
  - No sea arch (arch.rs) stands on a cone: one had stood out from an island's flank as a turfed block.
- Every summit stays under `TOP` (y 312, world height 320). It's eased in over its last 8 blocks, and a horn's or
  pyramid's rise is sized so its point finishes under that easing.
- Peaks keep clear of the geothermal sites. A site is found from the land without the peaks (`peaks::without`), so
  every site stands exactly where it did. No peak is sited within its reach of one (plus the site's own radius). The
  first draft had put a volcano on the Dead Sea patch at -3317 5339.
- **Cost.** In the first tick runs the weather's thread, reading a peak's columns on the server's tick, had chosen
  the sites about it: up to 8 ticks over 50 ms, and worldgen three times slower. A site chosen across a tile's edge
  had built the next tile (seconds). The fixes:
  - The cells lie on the tiles' grid, and each site and its reach stay inside its own cell. A column asks only its
    own cell of each grid, and choosing a site reads only its own tile.
  - A site is chosen once, then kept for its thread and in a cache shared by every thread.
  - The pack's reader never chooses a site; it only finds one already made.
  - Only an inland volcano looks for geothermal sites.
- Outside its crater a cone only raises the land, so its foot never cuts a stream's bank down.
- `RANGES_PEAKS=off` turns the peaks off.

## For Horizon Wilds: the `volcanoes` sense

`senses::Senses::volcanoes` lists every volcano within `VOLCANO_REACH` (3,000 blocks), nearest first. Each entry is a
`senses::Volcano` with:

- `x`, `z`: the crater's middle (world);
- `crater`: its radius (blocks);
- `rim`: the rim's height (y);
- `lava`: the lava's level (y; its top block is a block under it), or None for a dormant volcano;
- `island`: whether it stands in the sea;
- `distance`: how far away it is (blocks).

`senses::volcanoes_near(world, x, z, reach)` gives the same list for any reach.

## Counts (seed 20261112, within 7,000 blocks of the origin)

`ranges-preview peaks 20261112 7000` gives 4 horns, 2 pyramids, 1 inland volcano and 3 volcanic islands:

| Kind | Where (world x z) | Note |
|---|---|---|
| Horn | -2408 -2927, 3098 -4222, 3289 -3617, -5786 489 | summits 287 to 303 |
| Pyramid | -3492 3669, 4764 -5043 | summits about 303 |
| Volcano | 1057 2601 | active, lava at y 163 |
| Volcanic island | 6582 -1180 | active, lava at y 117 |
| Volcanic island | 5610 1072 | active, lava at y 126 |
| Volcanic island | -1582 6036 | active, lava at y 126 |

The grids: horns on 2,048-block cells (60% may hold one), pyramids, volcanoes and islands on 4,096-block cells, all on
the tiles' grid.

## Tools

- `ranges-preview peaks SEED R` lists the peaks within R of the origin (kind, place, rise, reach, crater, lava).
- `tools/scene.py --flat 0.22` gives a lower camera, so a peak's shape reads.
