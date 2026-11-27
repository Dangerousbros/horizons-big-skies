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

One site a cell of 1024 blocks at most (9 cells in 10 try), placed where the land suits it: dry land at least r + 30
blocks from the sea and 16 from the streams, ground between y 66 and 200, fairly level (the ground at half and nine
tenths of the radius within 14f + 4 blocks of the middle's). Radius 55 to 95 blocks, its edge wobbling. Its kind by the
climate (continents::ecology):

- **Iceland** (frozen and cold classes): basalt, smooth basalt, blackstone and tuff ground lifting and falling a block
  or two; over its outer 15 to 25 blocks it breaks up into outcrops of that rock (some a block proud), moss and gravel,
  and the land about it shows through, the edge wobbling more than the others'. 3 to 6 hot pools of all sizes (water
  over magma, bubbling), 2 or 3 fissures 8 to 18 blocks long (lava a block under the ground with magma lips: the only
  lava under the sky besides ruined portals), and 1 or 2 steam vents: a lit signal campfire over a hay bale buried
  under a tuff block, gravel about it (its smoke is meant to rise through the block; not seen in game).
- **Yellowstone** (temperate and warm): calcite, diorite and white terracotta about one signature **prismatic
  spring** 9 to 15 across, a little up the slope from the middle: deep in the middle (4 blocks of water over light
  blue terracotta), a shallow light shelf about it (1 to 2 blocks of water over diorite and calcite), a yellow rim, and
  yellow, orange and brown runoff bands fanning out down the slope (out to 3 times its radius downhill, half its
  radius uphill). Below it, where the ground falls 1.5 or more over 16 blocks (26 of 57 patches), **travertine
  terraces**: 4 to 7 shelves down the slope, each 2 to 4 lobes of a block of water on calcite run together into a
  scalloped edge, each shelf a block or more under the one above, their lips cream terracotta flecked orange, off the
  map's streams. Besides: a geyser's vent or two (a calcite cone, its water over the ground, bubbling) and 2 to 5
  smaller pools of all sizes, half of them hot, orange, yellow and brown rimmed.
- **Dead Sea** (arid): a white salt flat of white concrete powder and calcite, now and then smooth quartz, about a
  still lake with a ragged edge; white crust shelves (calcite and quartz, flush with the water) and a shallow block of
  water over crust step into its edge.

Pools keep 3.2 blocks apart edge to edge (a terrace shelf's own lobes excepted), so every pool's water is held: its
rim stands a block over the highest water it holds, wherever the ground is lower. The rim band is 1.6 blocks wide,
and 3.2 about the Dead Sea's lake: that lake's wobbly edge could thin a 1.6-block band under a block, and its water
then stepped past (one site, after the dry edges moved it). The
fissures' lava is walled in by its lips (tools/preview/tests/geothermal.rs checks every fluid block of every site
over 576 km² on the map's ground).

**Sulfur.** This version has sulfur caves (`minecraft:sulfur_caves`, underground). The ask was to put the areas over
them where they are. They are rare under land: sulfur blocks lie in 13 of 576 chunks on a 512-block grid over the
middle 12 km (fluid_probe `FLUID_SULFUR`). The sites come from the map (continents), which knows nothing of the engine's
cave biomes, so they cannot be steered onto them without a second pass through the engine's noise. Instead each chunk
of a patch asks the engine whether sulfur caves lie under it (the biome at y -48 to 32): there the Yellowstone rims
and the Iceland ground take sulfur. 3 of the 61 sites in that square have sulfur caves under them (one Yellowstone is
on the sheet, its rims yellow with sulfur). The other sites stand on the map's own choice of land, without regard to
caves: the "otherwise above deep caves" fallback is not done.

The patch is one placed feature (`ranges:ground/geothermal`, a no_op the hook replaces with the patch's blocks in the
chunk) at TOP_LAYER in every overworld biome; `RANGES_GEOTHERMAL=off` turns it off. The kinds side by side:
[geothermal/kinds.png](geothermal/kinds.png).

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
| Geothermal sites, middle 24 km (`tests/geothermal.rs`) | | 81, one per 7.1 km²: 57 Yellowstone, 19 Iceland, 5 Dead Sea |
| Lava under the sky in the patches (all in Iceland fissures) | | 1006 blocks over 81 sites |
| Decorated chunk, 4 squares (2 steep, 2 over sites), alternating runs | 142.5 / 157.4 ms | 124.5 / 122.5 ms |
| Vanilla worlds after Continents (`features_probe`) | | 24 of 24 identical |

The cost: none measurable (the vanilla features skipped save more than the patches' blocks cost). Most patches are
Yellowstone: the temperate and warm classes cover most of the dry, level land a site wants; Dead Sea is rarest (arid
land is mostly far from level ground at 66–200 or near the sea).

Not seen in game (testing paused). Known looks: a map stream may cross a patch (it keeps its own water and banks; a
pool beside it is held by its own rim). The terraces show on sloping patches only; a level Yellowstone has its spring, vents and pools.
