# Trees (stage 3)

Branch `claude/ranges-features-proof-a69a07`, on stages 1 and 2 (`77c85c5`). Pinned engine `fdc87ae` (read only).
Seed 20261112. Vanilla blocks only, no progression changes. No playtest folder yet (the branches are combined first).

Stage 3 makes the world's trees read as planted by the land: a library of 85 tree forms, kept or dropped one by
one by where they would stand, with vanilla's own trees kept only inside groves.

## How it works

### The library, in data

`tools/trees.py` writes the library. Change that script, not its output. It writes:

- `native/worldgen/feature/tree/WOOD/FORM.json`: 85 configured trees in vanilla's own formats (`minecraft:tree`,
  `minecraft:fallen_tree`, `minecraft:block_column`), named `ranges:tree/WOOD/FORM`.
- `native/worldgen/placed_feature/tree/...`: each form placed with a count of candidates per chunk. A sapling
  survival check is applied to every form except these:
  - palms need sand;
  - wind-cut forms may also root in sand, gravel or coarse dirt;
  - swamp forms may stand in up to 2 blocks of water.
- `native/continents/trees.rs`: the tables that the rule, the biomes and the far terrain read.

The library uses only vanilla placers and decorators. No native feature was needed.

| Wood | Forms (kind) |
|---|---|
| oak | shrub, young, round, broad, fancy (mature), giant (2×2, vines, bees), snag, fallen (mushrooms, moss), stump, pollard (broken top), windswept, thicket (leaves only), swamp (mangrove roots in water, hanging roots), willow (streamside, trailing vines) |
| birch | shrub, young, slim, tall (mature), giant, snag (shelf fungus), fallen, stump, broken, windswept, streamside |
| spruce | shrub, creeping, stunted (krummholz), young, cone, pine (mature), bare pine (tall bare trunk), giant (2×2, podzol), snag, fallen, stump, windswept |
| dark oak | shrub, young, low, high (mature), giant (vines, moss floor), snag, fallen, stump |
| jungle | bush, young (cocoa), tree, tall (mature, 2×2), giant (to about 40), snag, fallen, stump, palm (bent trunk on warm sand) |
| acacia | shrub, young, fork, parasol (mature), giant (branching), snag (stripped), fallen, stump, windswept |
| cherry | shrub, young, tree, tall (mature), giant, fallen, stump |
| mangrove | shrub, young, tree (mature), giant (to about 48, hanging roots), snag, fallen |
| pale oak | young, tree (mature), giant (pale moss), snag, fallen, stump |
| azalea | bush, tree (streamside, hanging roots), old (giant) |

Vanilla's giant red and brown mushrooms are placed by the same rule, in dark old growth.

### Stands: the rule (`continents/ecology.rs`)

Every candidate passes the placement-rule hook (`biome_allows_feature`). The rule is `Rule::Tree(form)`, and
`tree_chance` decides from the **stand** at that block (`ecology::stand`):

- **Grove**: a 48-block noise, plus the biome's bias. It is raised by wet ground and shelter (ground below the mean
  of a ring 28 blocks out), and lowered by exposure and steep slopes. A sharp threshold makes woods in clumps, and
  a 24-block noise cuts glades into them.
- **Edge**: the band just outside a grove. Shrubs, young trees and leaf thickets taper the wood out.
- **Old growth**: in a grove, sheltered or by a stream, on gentle ground below the high country. Giants, snags,
  fallen logs and giant mushrooms are concentrated here.
- **Streamside**: within about 14 blocks of a stream. Willows, azaleas, swamp trees, and more dead wood.
- **Exposed**: ridges (ground above its ring), the coast's first 50 blocks, and high steep slopes. Wind-cut forms
  and pollards grow here.
- **Treeline**: krummholz from tier 50, thinning to nothing by tier 230.
- **Open ground**: occasional lone mature trees, more on hilltops, plus scattered shrubs.
- **Burnt patches**: a rare 260-block noise. Only snags, stumps and fallen logs, and no live trees.
- **Stony ground** (stage 2's scree, gravel, bare rock, or anything steep): no trees except shrubs, krummholz and
  wind-cut forms.

The chance is the kind's chance at the stand times the biome's weight for that form (`trees::BIOMES`: each wood's
weight, shared among its forms of a kind).

### Biomes keep their names

The brief expected `ranges:` copies of most land biomes. Instead, each biome is changed only where a Continents
world's decoration is planned:

- A new hook on `GeneratorData::biome_json` (`hooks/biome_trees.rs`) is active only while the existing `decoration`
  hook plans a Continents world (`terrain::decorating`).
- While active, it hands the planner Ranges' version of each biome:
  - vanilla's tree features (`trees::STOCK`, 26 of them) renamed to `ranges:stock/NAME`, which are copies of the
    same placed features. Their rule (`Rule::Stock`) keeps them only inside groves;
  - the library's forms for the biome, appended to its vegetal step in one global order.

So every biome keeps its vanilla name, tags, spawns, music, `/locate biome` and the Adventuring Time advancement,
with nothing to work around. Everything vanilla trees carry stays, inside the groves:

- cocoa;
- bee nests;
- creaking hearts (resin);
- mangrove propagules;
- leaf litter;
- poplars in dappled forests.

This keeps each biome recognisable: jungle is still the densest, dark forest still dark, taiga, savanna and cherry
still read as themselves. A vanilla world never sees any of it.

The stage-0 trials `great_oak` and `streamside_azalea` are removed; the library replaces them. Riverwood keeps only
its mossy clearings.

### Snow under the woods (a stage 2 change)

Stage 2 laid snow blocks over all ground above its snow line. A tree cannot root in a snow block, so above that line
no tree grew, stock or library: at -400 -400, none of 26 kept grove trees grew. Now `surface::snow` leaves
the ground bare under woods: in a grove (above 0.5), on its edge (above 0.3), or in a treeline patch. The snow
layer on top stays, so the woods still read as snowy. With `RANGES_TREES=off` the stage 2 snow is unchanged.

### Far terrain

Close to the camera, the far terrain's tiles are really decorated, so they already pass through the same hooks as
the near terrain. Beyond them, the LOD draws trees with `Vegetation::apply`. A HEAD hook on it (`hooks/far_trees.rs`)
takes over in a Continents world. It does the same drawing as vanilla (a trunk span and a crown span per column),
but takes its list of trees from `terrain::far_cell`, one 4-block cell at a time:

- the biome's stock trees, scaled by the share `ecology::stock_chance` keeps there;
- each library form at `FORMS` count × `ecology::tree_chance`, so lone trees, giants, wind-cut trees, palms,
  krummholz and shrubs stand where the near rule puts them.

Each form's far shape (log, leaves, height, spread, crown radius) is written by `tools/trees.py` into the `FAR` table.
Dead wood and huge mushrooms have no far shape, so they are left out. The cells are cached per thread.

![far](trees/far.jpg)

The same view from -2352 175 -2450, looking north. Top: render distance 8, so almost all of it is far terrain.
Bottom: render distance 32. The woods, their edges and the open ground match.

## Numbers

All numbers come from the game's own generator, using `tools/probe/tree_probe.rs`:

- 16 squares of 256 blocks on a grid across the map;
- 3,840 decorated chunks;
- 97 ha of land (968,583 land columns).

Canopy means a land column whose top block over the ground is leaves (snow layers looked through). A form counts as
grown only where a log, leaves, roots or mushroom stands just above the ground at its spot, not merely where the
rule kept it.

| Measure | Ranges | Eulyxian |
|---|---|---|
| Canopy share of land | **9.7%** (was 10.2) | ~9% |
| Canopy clump size (columns), median / p90 / p99 | 7 / 60 / 402 (was 15 / 78 / 316) | 6 / 56 / ~500 |
| Leaf species per 64-block square with trees: one / two / three or more | 43% / 38% / 19% (was 35 / 52 / 14) | 50% / 25% / 25% |
| Distinct forms grown per 256-block square, wooded squares (canopy ≥ 5%) | 13–46 (median 27) | at least 12 |
| Fallen logs per hectare | 1.6 | "common" |
| Stumps per hectare | 9.8 | "common" |

The second round brought these changes:

- **Clumps.** Young trees and shrubs now gather at grove edges instead of being scattered across open ground.
- **Species mix.** Each of a biome's secondary woods now grows in its own band of a 90-block patch field, so a
  grove is mostly one wood with others beside it, not every wood mixed together.
- **Taiga canopy.** Taiga biases were lowered a little.
- **Exposed coasts.** Wind-cut forms may now root on stone, sandstone, the strata rocks, scree, red sand,
  terracotta and snow blocks. Palms were added to the jungles, savanna and mangrove swamp. In the measured squares,
  wind-cut trees grew 124 times (was 12) and palms 63 times (was 0).

Across all squares, 77 distinct forms grew: 60 of the library's and 17 of vanilla's stock. Open squares grew
fewer: frozen peaks 5, savanna 10 and 15, desert 0 and 4.

Canopy by biome family:

| Family | Canopy |
|---|---|
| Temperate woods | 18.9% |
| Taiga | 15.8% |
| Jungle | 20.7% |
| Dark woods | 37.8% (a small sample) |
| Upland | 4.5% |
| Plains | 4.2% |
| Savanna | 1.7% |
| Arid | 0% |

Canopy height over the ground, p10 / p50 / p90 / p99, per column:

| Leaves | Ranges | Eulyxian |
|---|---|---|
| oak | 1 / 4 / 12 / 16 | 2 / 7 / 11 / 15 |
| birch | 3 / 6 / 8 / 14 | 3 / 7 / 14 / 16 |
| dark oak | 4 / 8 / 10 / 13 | 3 / 8 / 12 / 17 |
| jungle | 2 / 11 / 26 / 31 | 3 / 8 / 25 / 40 |
| spruce | 3 / 7 / 15 / 25 | 1 / 3 / 16 / 31 |
| acacia | 3 / 7 / 10 / 13 | 1 / 4 / 12 / 23 |
| azalea | 1 / 6 / 15 / 17 | 1 / 3 / 5 / 18 |
| cherry (own squares) | 8 / 9 / 18 / 32 | 7 / 14 / 19 / 22 |
| mangrove (own squares) | 9 / 15 / 21 / 39 | 2 / 21 / 35 / 48 |
| pale oak (own square) | 7 / 9 / 10 / 25 | 6 / 8 / 10 / 16 |

The rare woods were measured in their own squares, found by palette biome with `TREE_FIND`:

- cherry grove at -3456 3536 and -5904 2848 (canopy 9.0% and 8.5%);
- mangrove swamp at -4160 4592 and 1088 5648 (canopy 28.8% and 33.1%);
- a pale garden inside the dark forest at -2432 -1472 (canopy 28.7%).

The cherry library forms were lengthened (shrub 4 up to giant 16 blocks of trunk). The cherry median stays low
because vanilla's own stock cherry trees, which the grove keeps, are short.

**Cost** (measured before the far-tree hook and stage 4; see docs/plants.md for the cost now). Six squares, 1,536 decorated chunks, the same chunks each time. One warm-up run was dropped. Then four
rounds were run, alternating the three builds:

| Build | ms per decorated chunk (four rounds) | Mean |
|---|---|---|
| All on | 85.7, 84.1, 83.8, 84.7 | 84.6 |
| `RANGES_TREES=off` | 75.1, 75.5, 75.6, 75.4 | 75.4 |
| All stages off (`RANGES_TREES=off RANGES_OWN_BIOMES=off RANGES_GROUND=off`) | 72.3, 71.9, 71.3, 71.4 | 71.7 |

All on is **+18%** over the foundation (within +25%). The trees alone cost +12%, partly because more trees
now grow, and growing a tree is the expensive part. Stages 1 and 2 cost +5% on this machine on this day.

**Vanilla.**

- `features_probe`: vanilla's overworld hashed, then a Continents world generated, then vanilla again gave 24 of
  24 chunks identical.
- In game: a fresh vanilla world (seed 20261112, `minecraft:overworld`) was generated in the stage 3 game, and six
  fixed boxes of 32×384×32 blocks were read and compared with water and lava left out. All 6 matched the stage 2
  build. Against the official Nightly, 5 of 6 matched, as in stage 2; the sixth differs where lava flowed onto still
  water.
- One earlier read of the same build also differed in two leaf-litter blocks, one amethyst bud and one kelp. A
  fresh world on the same build did not repeat them, so they come from timing, not from the build.

## In game

Spectator, at noon, in a fresh Continents world on seed 20261112 (`docs/trees/`):

| Scene | Where | Shot |
|---|---|---|
| Streamside stand: willows, azaleas, a giant mushroom along a mountain stream | -21 88 -2389 | ![streamside](trees/streamside.jpg) |
| Old-growth valley: dark woods by a lake, snags standing | -835 89 -2500 | ![old growth](trees/oldgrowth.jpg) |
| Forest edge: the wood thins to shrubs and young trees, a lone birch snag | -946 103 -2500 | ![edge](trees/edge.jpg) |
| Treeline: spruce thinning to krummholz up a snowy slope | -1686 172 -2500 | ![treeline](trees/treeline.jpg) |
| Windswept coast: two wind-cut oaks on a sandy, rocky shore | 1838 69 -1750 | ![coast](trees/coast.jpg) |
| Lone specimen: a round oak alone on an open hillside | 2239 122 -957 | ![lone](trees/lone.jpg) |
| Grove with three species: oak, dark oak and birch, with spruce beyond | -2352 80 -2315 | ![three woods](trees/threewoods.jpg) |
| Dead wood: stumps and a moss-topped fallen log among spruce by a stream | -2388 102 -4570 | ![dead wood](trees/deadwood.jpg) |

## Not met, or weak

- **Species mix is still two-heavy.** One / two / three or more is 43 / 38 / 19 against 50 / 25 / 25. The biome's
  stock trees still mix into most groves alongside a secondary wood.
- **Oak and spruce sizes are still off.** Oak p50 is 4 against 7, held down by its many shrubs and bushes. Spruce
  p50 is 7 against 3. Acacia lacks its tall tail (p99 13 against 23).
- **Cherry is short and pale oak's tail is tall.** Cherry p50 is 9 against 14, because of vanilla's stock cherries.
  Pale oak p99 is 25 against 16, from the old-growth giants.
- **Mangrove runs small.** p50 is 15 against 21, and p99 39 against 48.
- **Huge mushroom height is not set.** It comes from vanilla's own feature, which has no height setting.
- **The far terrain has no dead wood or mushrooms**, which are too small to read at that range anyway.
