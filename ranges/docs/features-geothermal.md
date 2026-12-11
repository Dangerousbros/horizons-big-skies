# Falls, surface lava and geothermal areas

James, after playtest 5: vanilla's water and lava falls out of sheer cliffs spoil the look of steep country, there are
so many of them. Fewer waterfalls, no lava falls, and no surface lava at all outside ruined portals and some small
geothermal areas (Yellowstone, Iceland or the Dead Sea, by the climate).

All of it is decoration: vanilla blocks, no new block, biome or progression, and a vanilla world's features unchanged
(features_probe: vanilla 24 of 24).

## Springs and lava (terrain.rs `vanilla_fluid_allowed`, hooks/feature_terrain.rs)

Vanilla's springs, at generation, are a single source block set in the rock; the game makes a fall of one when it runs
the fluid. Its lava lakes are holes of lava. The feature hook asks Ranges about each vanilla `spring_*` and
`lake_lava_*` before it is placed, reading the sky's height about it (the WORLD_SURFACE_WG heightmap):

| feature | kept |
|---|---|
| `lake_lava_surface` | never |
| `lake_lava_underground` | only 12 or more blocks under the lowest sky within 8 blocks |
| `spring_lava`, `spring_lava_frozen` | only 6 or more blocks under the lowest sky within 2 blocks |
| `spring_water` underground (the sky over it and about it) | always |
| `spring_water` at the sky (a cliff's face) | half of them within 10 blocks of the map's water (it feeds a stream or a pool), an eighth elsewhere |

`RANGES_FLUIDS=off` turns the filter off (for the measure). Underground springs and lava, and `rooted_sulfur_spring`,
are vanilla's own.

## Geothermal areas (continents/geothermal.rs, terrain.rs `geothermal_plan`)

James, after playing af98e45: rarer, but larger and more varied when they come; real geysers (the game's own: potent
sulfur over lava, water over it); magma-block hot springs; no leaves left hanging over a patch from trees placed
before it, and no "petrified" trees. The steam vents stay as they were.

**Rare and large.** One site a cell of 2048 blocks at most (85% of cells try), placed where the land suits it: a dry
middle, ground between y 66 and 200, a slope of at most 0.25, 16 blocks from the streams and r + 30 from the sea, and
the ground round it level enough (16 directions at 0.4, 0.7 and 0.95 of the radius: each sample within 0.12·r·f + 6
blocks of the middle's height, or the map's own water). Radius 120 to 200 blocks, its edge wobbling. Over the middle
20 km of 20261112: 20 sites, one per 21 km² (11 Yellowstone, 5 Iceland, 4 Dead Sea). Its kind is by the climate
(continents::ecology): Iceland in the frozen and cold classes, Yellowstone in temperate and warm, Dead Sea in arid.

**A kit, not a recipe.** Each site has its kind's must-have parts and then draws from that kind's options at random, 3
to 6 parts in all. A part counts only if it found room (the test checks the kit against what was placed). Over the 20
sites no two Yellowstone or Iceland kits are the same; the Dead Sea's are its five must-haves, now and then brine
pools.

| Kind | Always | Drawn from |
|---|---|---|
| Yellowstone | geysers | prismatic spring, travertine terraces, hot springs, mud pots, fumarole field, hot pools |
| Iceland | lava field, geysers | moss blankets, black sand, hot springs, steam field, lava fissures, hot pools |
| Dead Sea | salt flat, salt lake, polygon crust, salt pillars, mud shore | brine pools |

- **Geysers** (Yellowstone 1–4, Iceland 1–3). A basin 5 to 8 across, two blocks over the ground about it, on a
  sinter cone (Yellowstone calcite and white terracotta flecked orange; Iceland diorite and yellow terracotta). A
  runoff channel 14 to 30 blocks long runs from its edge downhill, yellow to orange to brown. In the basin's middle the
  vent column is the game's own geyser: from the top, three blocks of water, then `minecraft:potent_sulfur`, then a
  magma block (`potent_sulfur_state=dormant`: periodic eruptions) or, one geyser in five, a lava block
  (`continuous`). See below.
- **Prismatic spring** (Yellowstone). 12 to 18 across: deep in the middle over light blue terracotta, a light shelf, a
  yellow or sulfur rim, and yellow, orange and brown bands fanning out down the slope.
- **Terraces** (Yellowstone, where the ground below the spring falls 1.2 or more over 16 blocks). Shelves of 2 to 4
  calcite lobes, each a block or more under the one above.
- **Hot springs** (Yellowstone, Iceland, and alone between the sites). Pools 4 to 9 across, 1 or 2 blocks deep, over a
  magma-block floor, so bubble columns stand all through the water. (Magma's bubble columns pull down, not up: they
  show as a whirl of bubbles at the surface.)
- **Mud pots** (Yellowstone). 4 to 7 small pools of mud, 3 to 5 across, close together; in the middle of some a magma
  block with a bubble column over it.
- **Fumarole field / steam field.** A patch 20 to 34 across of sulfur and yellow terracotta ground (Iceland: the lava
  field's own), with 3 to 6 steam vents (a lit signal campfire over a hay bale, under a tuff or yellow terracotta block,
  as before).
- **Hot pools / brine pools.** 2 to 4 plain pools, the hot ones bubbling in the middle; brine pools are flush with the
  salt.
- **Lava field** (Iceland). Basalt, smooth basalt, blackstone and tuff ground lifting and falling a block or two (by
  a stream or the sea no more than the map's distance to the water less a block, so a stream's banks keep their
  height over it: the water probe's channels not full 32 back to 26);
  **moss blankets** and **black sand** (black concrete powder) flats are zones of it. **Lava fissures**: 2 to 4, lava a
  block under the ground with magma lips (the only open lava besides the continuous geysers' and ruined portals').
- **The Dead Sea** (reworked after the first sheet, which showed a white disc with a tiny pool and an even beige
  ring). The lake is the main thing: a still ellipse drawn out along the patch, 1.3 to 1.6 times as long as wide,
  its half-length 0.62 to 0.82 of the patch's radius, its edge wobbling, the largest of six ways it could lie; 34 to
  42% of the patch under water. Its water stands at the lowest ground it covers, so it is held by the ground; where
  the ground stands higher it is cut down to **shore terraces**, a step of 2 blocks every 6 out, easing off over the
  patch's last 30 blocks so no cliff stands at its edge. At the water, **crust shelves** of calcite and smooth quartz
  flush with it, then a shallow band a block deep, 3 to 6 deep in the middle. A Dead Sea is only placed where its
  lake fits: dry ground off the streams, within 24 blocks of level under the lake (a basin); a cell whose spots have
  none tries other spots, and they may make another kind. The **salt flat** about it is **cracked into polygons**
  4 to 8 across, each white concrete powder or calcite, the cracks a ridge of diorite or smooth quartz a block
  proud, with a smooth band of salt along the shore. **Salt pillars**: 4 to 9 calcite stacks 2 to 6 high capped with
  smooth quartz, most about the lake's edge, in and out of the water. **Mud shore**: mud and packed mud along the
  lake in stretches. The patch itself is drawn out along the lake (1.25 times) with a broad-lobed wobbling edge, and
  over its outer 25 to 50 blocks the salt breaks up into patches with the land between them its own: no fringe band.

In Yellowstone the white sinter now gathers about the parts (fading out 28 blocks past them, with a speckled fringe)
instead of filling a disc; between them the land shows through. The outer 15 to 25 blocks of every site break up into
outcrops and the land about it, as before.

**Lone hot springs.** Between the sites, 3 cells of 640 blocks in 10 have a lone magma hot spring (a pool 4 to 7
across, 1 or 2 deep, its rim, a little sinter about it) where the ground is level and dry, off the sea and the
streams, outside the arid climate and away from the big sites: one per 16 km² over the middle 24 km.

**The game's geyser.** Read from the pinned engine (`horizon-world/src/level/shapes.rs`, `potent_sulfur_state`, and the
client's `game/potent_sulfur.rs`), with the tags from the 26.3 resources' `worldgen/block_tags.json`:
- potent sulfur with no water over it is `dry`;
- with water over it and a block tagged `minecraft:causes_continuous_geyser_eruptions` (lava) under it, `continuous`;
- with water over it and a block tagged `minecraft:causes_periodic_geyser_eruptions` (magma block) under it,
  `dormant`, which a block entity's countdown turns `erupting` and back (its first wait set on its first tick by the
  water over it: 10 per block of water after the first, plus 15 to 30);
- otherwise `wet`.

The patch places the state the rule gives, and the engine re-checks it from the neighbours when the chunk is
promoted (the hook sets blocks for post-processing). `fluid_probe stack` reads the decorated columns back from the
engine: see the measures. **The eruption itself is not seen: in-game testing is paused.** Whether the block entity
starts ticking in a worldgen-placed block, and how high the water goes, are still to be checked in game.

**Trees.** Trees were being placed in the chunks round a patch after the patch's own chunk was done, so their crowns
hung over it (the jungle leaves in the playtest's screenshot), and what was left of their trunks in the patch read
as petrified trees. Now the feature hook refuses any tree, bush, vine, cocoa, bamboo, mangrove or fallen-log feature
(Ranges' own species, vanilla's trees as Ranges places them in the groves, `ranges:stock/NAME`, and vanilla's) whose
origin is within 12 blocks of a patch's edge, so none is placed over it, and the patch still clears plants, leaves and
logs, and above the ground any other loose block (cocoa, propagules, nests), from its columns, over a map stream that
crosses it too. (The first build of this missed both the stock trees and the columns over a stream: an oak crown was
left floating over a stream in the middle of a Yellowstone site.)

**The treeline.** A cleared ring would read as cut. So no tree is placed within a crown's reach of a patch (8 blocks
past its wobbling edge); past that the share of trees kept rises to all over 13 blocks, the ramp's start wandering
between 8 and 14 blocks out along the edge (continents::geothermal `tree_kept`). Over the 20 sites, the share kept by
blocks past the edge: 0% to 12, 15% at 12–16, 56% at 16–20, 91% at 20–24, all from 24. In the forest about the
Yellowstone at 3791 5159 the leaves cover none of the patch, 2% at 130 blocks from its middle (its edge wobbles
between about 105 and 165), 22% at 140, and the forest's own 35–40% from 150 out (the sheet's top panel). The species rings about the patch grow as before outside that margin. Iceland sites have 4 to 10
dead snags of their own near the edge: stripped spruce or birch logs 3 to 6 high, without leaves.

**Banks.** A pool's level comes from the map's ground, and the engine's ground can stand several blocks over it (the
first engine slice of the Iceland hot spring at -4332 -3243 had its water at y 72 at the foot of a shaft, the ground
beside it at 79 to 82). Now the ground about the pools is cut down: a pool's rim to a block over the highest water it
holds, and past the rims the banks rise 3 blocks in 4 from there (Iceland's ground lifts a block or two more), so a
pool sits in a shallow bowl. The test checks every site again on the map's ground raised 6 blocks: still every fluid
held, and 4 blocks out from every pool the ground at most 5 over its water.

**Sulfur.** This version has sulfur caves (`minecraft:sulfur_caves`, underground). The sites come from the map
(continents), which knows nothing of the engine's cave biomes, so they cannot be steered onto them without a second
pass through the engine's noise (they are rare under land: 13 of 576 chunks on a 512-block grid). Instead each chunk of
a patch asks the engine whether sulfur caves lie under it; there the Yellowstone rims and the Iceland ground take
sulfur. The "prefer sites over sulfur caves" ask is not done.

The patch is one placed feature (`ranges:ground/geothermal`, a no_op the hook replaces with the patch's blocks in the
chunk) at TOP_LAYER in every overworld biome; `RANGES_GEOTHERMAL=off` turns it off (and the tree margin with it). The
kinds side by side, and close-ups of a geyser and a hot spring: [geothermal/kinds.png](geothermal/kinds.png).

### After playtest 37 (the white slope in a canyon)

The white staircase down a canyon's wall, cut by a river into pillars, was an Iceland site's geyser cone: its sinter
spilled down the slope a block for every two out with no limit (24 blocks over the ground 36 out at -1408 -973), on a
site whose check had held only water to the middle's height. Now (geothermal.rs):

- a geyser's cone reaches CONE_REACH (6) blocks out and stands at most CONE_OVER (3) over the ground; its top is
  sinter streaked yellow and orange where the water runs, not specked;
- a site is checked at 24 angles by six radii, every point: off the sea, no stream's water and none within 4 blocks,
  slope under 0.6, and its ground within 0.12 of the distance (plus 6) of the middle's: none on a canyon's wall or
  across a river;
- a Yellowstone or Iceland patch is 24 to 40 blocks in radius (SMALL; 120 to 200 before): a few pools in a modest
  patch; the Dead Sea kind keeps its size (its own basin may hold water);
- every Yellowstone patch is built with its spring's travertine terraces where the ground falls 0.6 or more over 16
  blocks (1.2 before), its prismatic spring 4 to 7 across; a small patch may hold its spring and terraces alone, no
  geyser;
- the terraces' rims are banded by how far below the pool they stand: yellow at the lip, then orange, white
  terracotta and calcite down the steps.

Over the 419 km² the test scans: 26 sites (one per 16 km²): 17 Yellowstone (10 with terraces), 8 Iceland, 1 Dead
Sea; no cone over 3 blocks (`tests/geothermal.rs`, `ranges-preview geysers`). The canyon's floors and the benches under its walls read as the
country's woods and stony uplands, not plains (ecology.rs `gorge`, `WALL`).

Round 3b: a Yellowstone patch's terraces now cascade: the shelves stand lip to lip (0.8 blocks between terraces, 3.2
between other pools), lobes 1.6 to 2.4 across, each shelf a block under the one above, from 3 blocks below the spring;
banded along the flow, calcite by the vent, then white, yellow and orange terracotta further down (the order had run
the other way). At -4611 1418: water at 88, 87, 86, 85, 84, 83.

## Measures (seed 20261112)

`fluid_probe` (tools/probe), off = `RANGES_FLUIDS=off RANGES_GEOTHERMAL=off` (vanilla's springs and lava as they
were), on = this build. A spring is counted where it would make a fall: a source with no like fluid beside it and a
side open to lower ground under the sky (water only on dry land, off the map's streams, ponds and sea).

| Measure | Off | On |
|---|---|---|
| Water springs out of cliffs, 12 steepest squares (0.79 km²) | 19 (24.2 / km²) | 4 (5.1 / km², 21%) |
| Lava springs out of cliffs, same | 5 (6.4 / km²) | 0 |
| Surface lava columns outside the patches, same | 17 (21.6 / km²; a lake at y 293) | 0 |
| `lake_lava_surface` kept | all | 0 of 11 |
| Underground lava kept (`lake_lava_underground`, `spring_lava*`) | all | 93–98% |
| Underground water springs kept (`spring_water` asked 76800, kept 70181, 91%) | all | all under the sky's floor |
| Geothermal sites, middle 20 km (`tests/geothermal.rs`), before → now | | 81, one per 7.1 km², radius 55–95 → 20, one per 21 km², radius 120–200: 11 Yellowstone, 5 Iceland, 4 Dead Sea |
| Parts a site, now (no two Yellowstone or Iceland kits alike) | | 3 to 6: geysers 16 sites, hot pools 11, hot springs 9, mud pots 9, prismatic spring 9, fumaroles 6, … |
| Geysers (the game's: water, potent sulfur, magma or lava), same | | 39; 1 in 5 continuous (over lava) |
| Lone magma hot springs, same | | 33, one per 16 km² |
| Lava under the sky in the patches (Iceland fissures and continuous geysers), same | | 1006 blocks over 81 sites → 69 over 20 |
| Geyser vents read back from the engine (`fluid_probe stack`, 5 vents) | | 5 of 5: water ×3, `potent_sulfur` (`dormant` over magma 4, `continuous` over lava 1), the lava walled in |
| Tree blocks over the patches (5 dumped, the top block of each column inside the edge) | | 6 (an oak crown over a stream) → 0 |
| Trees (`tree_probe`, 16 squares) | 9.9% canopy | 9.8%; every square's forms the same; canopy down only in the 2 squares that touch a site (2.0 → 1.5%, 38.2 → 37.5%) |
| Decorated chunk, 4 squares on or by sites (-3000 -3000, -4523 -3403, -2600 -1900, 3130 -1730), alternating runs | 77.2 / 77.3 ms | 79.6 / 80.1 ms |
| Vanilla worlds after Continents (`features_probe`) | | 24 of 24 identical |

The cost: 2.6 ms a chunk (3%) on squares chosen on or by the sites; a patch covers about 0.4% of the land (π·160² in
21 km²), so over a world it is far smaller. Most patches are Yellowstone: the temperate and warm classes cover most of the dry, level land a site wants;
Dead Sea is rarest (arid land is mostly far from level ground at 66–200 or near the sea, and its lake wants a basin).

Not seen in game (testing paused): nor the geysers' eruptions, the steam vents' smoke through the block over them, the
treeline from the ground. Known looks: a map stream may cross a patch (it keeps its own water and banks; a pool beside
it is held by its own rim). The terraces show on sloping patches only.
