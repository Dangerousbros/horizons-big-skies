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

## Species: landmark trees after playtest 5

James asked for real species with their own shapes, built from vanilla blocks, such as a baobab in the savanna.
Each one is a landmark: rare but findable, a few per km² of its biome. There are 18 species across 20 biomes.
No new blocks were added and progression is unchanged.

### How they are built

Each species is a placed feature `ranges:tree/WOOD/NAME`. Its configured feature is `minecraft:no_op`, so vanilla
never draws it. Its placement is count 1, `in_square`, the `OCEAN_FLOOR` heightmap, then `biome`. (Until the
rework below, a water-depth filter sat in that chain too: it threw the whole chunk away when the random spot it
tested was in a stream.)

The decoration hook (`hooks/feature_terrain.rs`) catches it at the biome check and asks
`continents::species::plan` (`native/continents/species.rs`) for a block list. That builder only reads blocks
through the world, not the map. It sets the blocks inside the decoration write zone and returns false, so
vanilla's own feature never runs.

The builder's random numbers are seeded from the world seed and the tree's position. Every chunk that builds the
same tree therefore gets the same blocks, and a tree never depends on which chunk decorates first.

Leaves are persistent. The tree doesn't stand where the placement's random spot fell. `ranges_terrain::species_plan`
tries the species' spots in the chunk, best first: 16 of them on a 4-block lattice, in order of the rule's chance
there (`ecology::landmark_spots`). At each one it finds the ground by looking down through air, plants, leaves and
water, then asks the builder. The builder checks its footing (soil, sand, water or stone, depending on the species)
and gives up if the footing fails, so the next spot is tried. The species' spots also skip the shared stream check
(`in_water`) that other trees use. The builders keep out of the water themselves, and that check threw away every
bald cypress standing in swamp water.

**The landmark rule (`ecology.rs`):**
- One chunk per cell is the candidate, chosen by hashing the seed, the cell and the species. A cell is 160 to 416
  blocks.
- That chunk keeps the tree with probability `live × habitat fit`, averaged over its 16 spots. So the chunk
  decides, once, and a chosen chunk nearly always grows its tree.
- The habitat fit is one of:
  - open: 1 − grove;
  - grove: grove;
  - old: old + ¼ grove;
  - wet: 0.35 + 0.65 wet;
  - exposed: 0.25 + 0.75 exposed;
  - any: 1.
- Landmarks are not counted as a stand's main wood, so they don't change the stand mix.
- The hardy ones (exposed, any) may stand on stony ground.

Each species has a far shape (log, leaves, height and crown), so it shows at range like every other form. The
data lives in `tools/trees.py` (`SPECIES`), which writes the feature files and the `LANDMARKS` table in
`continents/trees.rs`.

| Biome | Species | How it is built |
|---|---|---|
| savanna, savanna plateau | **baobab** | A bottle trunk of acacia wood, radius 2 to 2.6, 10 to 14 high, swelling then narrowing. 6 to 8 stubby acacia-log limbs carry flat tufts. |
| savannas | **umbrella thorn** | A forked trunk with 3 or 4 limbs reaching out 3.5 to 5. A flat top disc, radius 7 to 8.5, with a thin lower layer. |
| jungle | **kapok** | An emergent tree: a 3×3 trunk 34 to 42 high on 4 to 6 jungle-wood buttress fins, each 4 to 6 out and 6 to 9 up. Great limbs end in flat crowns, with vines. |
| jungle, sparse jungle | **banyan** | A jungle-wood trunk 10 to 13 high under a wide crown, radius 6.5 to 8. Aerial roots of mangrove roots and hanging roots drop from it, some thickened into jungle-log props. |
| swamp | **bald cypress** | Stands in water up to 3 deep or on wet ground. A broad flared spruce-wood foot, 5 to 7 across at the water line with 4 to 6 buttress ribs, narrows over 5 blocks to a straight single trunk 18 to 24 high. 7 to 12 knees (stumps of the same wood) rise 1 to 3 out of the water. A narrow crown of 3 or 4 flat jungle-leaf tiers sits near the top, each hung with short strands of pale hanging moss. |
| swamp, riverwood, forest | **weeping willow** | A stout oak trunk 6 to 8 high leaning toward the nearest water, with 5 to 7 limbs arching out under a low dome 11 to 13 across. Oak-leaf curtains fall 4 to 7 blocks all round the rim, to a block or two over the ground. |
| mangrove swamp | **red mangrove** | The trunk is raised 3 to 5 blocks over the water on 10 to 14 arching mangrove-root props (waterlogged in the water). They reach out 4.5 to 6.5 and then drop into the mud, wider than the modest round crown. |
| plains, sunflower plains, meadow | **English oak** | A short bole, 5 to 7 high, with 5 to 7 near-level limbs reaching 5 to 7.5, under a broad dome. |
| plains, meadow, riverwood | **Lombardy poplar** | A row of 4 to 6 columns of oak log and birch leaves, 12 to 16 high, 4 apart, so at least one block of air shows between their leaves. At least 2 must grow. |
| forest, flower and dappled forest | **beech** | A smooth grey bole of pale oak wood, upswept limbs and a big oak-leaf dome. |
| birch forests | **paper birch** | A clump of 3 to 5 leaning birch stems, 12 to 16 high, with narrow crowns. |
| dark forest | **yew** | A hollow, split dark-oak-wood shell with gnarled limbs and a dense spruce-leaf dome. |
| old growth taigas | **sequoia** | A mangrove-wood bole (red bark) 42 to 54 high, narrowing from radius 3.4 to 0.6. Bare to half height, then short spruce branches. |
| taiga, snowy taiga, old pine taiga | **Scots pine** | Spruce log low down, then stripped spruce log (the orange upper bark) to a flat-topped crown. |
| stony shore, beach, windswept hills (on the coast) | **Monterey cypress** | A gnarled spruce-wood trunk, two across at its foot, with a kink, leans away from the nearest water (off the sea). It splits into 4 or 5 nearly level limbs thrown downwind. The trunk is 6 to 8 high. Over the limbs sits a flat table crown of 2 or 3 thin layers, one block each, stacked with no gap. Each layer is smaller and further downwind than the one below, so the crown is sheared to one side: 2 or 3 high and 10 to 12 across, cut short on the windward side. It grows only on the coast proper, within about 100 blocks of the sea and below y 120. |
| badlands, windswept gravelly hills | **bristlecone** | Squat and gnarled: 9 to 10 high with its spikes, 7 to 11 across, every block joined to the tree. A 2×2 spruce-wood trunk 5 or 6 high steps aside once (the twist); its half away from the living side is pale stripped birch wood. A living leader and one living limb each carry one dense spruce tuft. A bleached dead limb goes the other way, ending in a stripped birch-log spike, with one more dead spike from the crown. |
| desert | **Joshua tree** | A candelabra on sand: 9 high every time, 9 to 11 across. A bare spruce-wood trunk 4 high forks into 2 bare spruce-log arms (1 in 5 trees has 3). Each arm goes out 2 and up 1, then forks into two that step out and rise 3, the last straight up. Each tip carries one small tuft, a plus of jungle leaves, so the wood shows: 4 to 5 tufts. Before this, the desert had no tree. |
| cherry grove | **weeping cherry** | Arching cherry-log limbs and a dome hung with cherry-leaf curtains. |

### Numbers (seed 20261112)

**Density** is the rule's own count over ±6000 blocks (`tree_probe species`): trees kept per km² of the species'
biome. Weeping cherry, bald cypress and red mangrove were counted over ±16000 because their biomes are rare.

**Built** comes from `tree_probe dump`. The probe decorates each candidate chunk twice, with and without species,
and diffs the two, so a neighbour's trunk is not counted. It is the count of candidates that grew a tree, against
the candidates dumped.

| Species | Per km² | Built / dumped | Height | Blocks |
|---|---|---|---|---|
| baobab | 5.6 | 5 / 5 | 15–19 | 261–365 |
| umbrella thorn | 6.9 | 4 / 4 | 10–11 | ~300 |
| kapok | 4.2 | 2 / 4 | 40 | 924–1054 |
| banyan | 5.1 | 3 / 3 | 14–16 | 513–801 |
| bald cypress | 17.9 | 1 / 1 | 20 | 173 |
| weeping willow | 3.2 | 4 / 4 | 9–11 | 220–279 |
| red mangrove | 6.8 | 2 / 3 | 11–13 | ~210 |
| English oak | 6.8 | 5 / 5 | 12–13 | 672–763 |
| Lombardy poplar | 2.7 | 1 / 1 | 20 | 276 |
| beech | 5.4 | 2 / 2 | 16 | 641–758 |
| paper birch | 3.4 | 5 / 5 | 19–20 | 254–361 |
| yew | 3.4 | 2 / 2 | 13 | ~590 |
| sequoia | 3.2 | 2 / 3 | 54–55 | 1305–1424 |
| Scots pine | 4.8 | 5 / 5 | 19–21 | 117–163 |
| Monterey cypress | 6.8 | 7 / 7 | 9–11 | 186–227 |
| bristlecone | 6.2 | 7 / 7 | 10–15 | 38–74 |
| Joshua tree | 5.8 | 8 / 8 | 8–15 | 22–71 |
| weeping cherry | 11.2 | 2 / 2 | 8–10 | 201–230 |

The rule's density is the number of candidates kept, not the number of trees grown. Over the top eight
candidates per species, fewer grew, because footing fails on slopes, gravel or a neighbour's trunk. For example,
baobab grew on 5 of 8, while Lombardy poplar and bald cypress each grew on 1 of 8.

**Stands before and after** come from `tree_probe` at 907e3a0 and after the change, on the same squares:

| Run | Canopy | Mix one / two / three+ | Forms |
|---|---|---|---|
| 16-square grid, before → after | 5.3% → 5.3% | 54 / 38 / 8 → 52 / 37 / 11 | 79 → 80 |
| 15 biome squares, before → after | 9.7% → 9.9% | 44 / 40 / 17 → 42 / 38 / 19 | |

**Cost** was measured over 5 squares and 1280 decorated chunks, alternating builds:
- before: 65.9, 65.0 and 65.3 ms a chunk;
- after: 64.9, 65.0 and 64.8 ms a chunk.

That difference is within noise: a species only builds in its one candidate chunk per cell.

**Vanilla worlds are unchanged**: `features_probe` gives 24 of 24 chunks.

**Contact sheet:** [`trees/new-forms.png`](trees/new-forms.png) (pairs in `trees/new-forms-pairs.json`, drawn by
`tools/tree_sheet.py`). Each species is shown from two sides a quarter turn apart, beside an old form from the same
biome. Every tree is drawn from the blocks the generator placed, using the diff dumps. These numbers and the
first sheet are from 97641d4. The rework below changed six species and the spot choice, and the sheet is now
redrawn from the reworked build.

### Weak or not done

- **Some chosen spots still don't grow** (see the rework below): about 1 in 15, mostly on cliffs and scree
  where none of a chunk's 16 spots holds the tree.
- **No old mangrove on the sheet.** The probe found no vanilla `mangrove/tree` at the dumped spots, so that panel
  reads "not found".
- **Far shapes are simple.** They are the usual far-tree shape (log, leaves, height and crown) placed by the same
  statistics as other forms, not each species' silhouette.
- **Not attempted:**
  - dragon's blood tree;
  - Italian cypress and stone pine (no Mediterranean biome);
  - juniper, hawthorn hedge, aspen and balsam fir (too close to existing forms);
  - desert ironwood.
- **Dropped:**
  - the first attempt's vanilla-placer variants: they only repeated the old shapes;
  - driftwood.
- **Not seen in game.** The game was not launched. The checklist in `ranges-playtest-5` lists a place for each
  species.

## Species rework (James's look at the sheet)

Six species didn't read as themselves on the first sheet, and some species grew at too few of their chosen spots.
Both are fixed. The new shapes are described in the table above. [`trees/rework.png`](trees/rework.png) draws the
six before (97641d4) and after (pairs in `trees/rework-pairs.json`), each from the blocks the generator placed.

- **Weeping willow:** the old dome was 9 across and its curtains were short and sparse. Now it is 11 to 13 across,
  on a taller trunk leaning to the water, with curtains of 4 to 7 blocks at 90% of the rim.
- **Red mangrove:** the props were hidden under the crown, in the mud. Now the trunk stands 3 to 5 over the water
  on 10 to 14 props that reach out past a smaller crown.
- **Bald cypress:** the pale block sticking up was a 6-block strand of pale hanging moss let down beside the
  trunk. The moss now hangs in short strands from the tier rims. The tree is 18 to 24 high on a buttressed flare
  with knees, its crown in flat tiers. (The old flat tiers drew narrow, because an ellipsoid half a block thick
  keeps only half its radius on its upper level; the tiers are now drawn as flat discs.)
- **Joshua tree:** it was 5 to 7 high, with one-block tufts. Now it is 8 to 9 high, with a shaggy trunk, two or
  three forks, 4 to 8 arms and spiky tufts.
- **Monterey cypress:** it was a blob. Now it is a gnarled, kinked trunk with 4 or 5 limbs under a layered table,
  thrown away from the nearest water.
- **Bristlecone:** it was 38 to 74 blocks of thin wood. Now it is squat (10 high, 12 with its spikes, and 10 to 12 across), 2×2 low
  down, with a white dead side and dead spikes.

**Why chosen spots didn't grow.** `tree_probe grow` takes each species' candidate chunks nearest the middle and
decorates them. Where the rule chose the species (the tally), it checks whether its wood was set (the diff with
species off), up to 20 chosen chunks a species, within 16000 blocks. The failures were:
- slopes: a rise of 4 to 50 across 7 blocks at the one random spot;
- gravel or stone under the trunk;
- a neighbour's trunk or leaves at the spot;
- for poplar and bald cypress, two filters ahead of the rule: the placement's water-depth filter, which drops the
  chunk if its random spot is in a stream, and the shared `in_water` check, which drops any tree whose spot is
  under the sea's level.

Now the chunk decides, the builder tries all 16 spots best first, and both filters are gone for species. Sequoia
(gravel in the old taiga) and the Joshua tree (terracotta at the desert's edge) may now stand on stony ground.

| Species | Grown / chosen before | After |
|---|---|---|
| baobab | 13 / 20 | 18 / 20 |
| umbrella thorn | 19 / 20 | 19 / 20 |
| kapok | 12 / 20 | 18 / 20 |
| banyan | 16 / 20 | 20 / 20 |
| bald cypress | 4 / 4 | 5 / 5 |
| weeping willow | 16 / 20 | 18 / 20 |
| red mangrove | 2 / 3 | 4 / 4 |
| English oak | 16 / 20 | 19 / 20 |
| Lombardy poplar | 16 / 20 | 19 / 20 |
| beech | 17 / 20 | 19 / 20 |
| paper birch | 18 / 20 | 20 / 20 |
| yew | 10 / 20 | 17 / 20 |
| sequoia | 7 / 20 | 18 / 20 |
| Scots pine | 17 / 20 | 19 / 20 |
| Monterey cypress | 16 / 20 | 16 / 20 |
| bristlecone | 19 / 20 | 19 / 20 |
| Joshua tree | 20 / 20 | 20 / 20 |
| weeping cherry | 3 / 3 | 2 / 3 |
| **all** | **251 / 310 (81%)** | **290 / 312 (93%)** |

- **The "1 in 8" in the first report** counted the rule's top candidates, many of which the rule never chose. Over
  chosen spots, poplar was at 16 of 20, not 1 in 8.
- **Few chosen spots** for bald cypress, red mangrove and weeping cherry: their biomes are rare in the middle 16000
  blocks of this seed.
- **What still fails:** Monterey cypress on cliffs (a rise of 10 to 30), and cherry, beech and willow on rock.
- **Density** is unchanged in expectation: the chunk's chance is the mean of its spots' chances, which is what the
  single random spot gave on average.

**Cost**, over the same 5 biome squares, alternating builds:
- before (97641d4): 108.5, 90.2 and 89.1 ms a chunk (mean 89.7);
- after: 90.8, 90.8 and 91.0 ms a chunk (mean 90.9).

The means leave out each build's first run, since the very first run of all was a cold start. That is about 1 ms a
chunk more (about 1%): the 16 spots' stands are worked out once in each candidate chunk. (These squares run
slower than in the first report's cost runs, about 90 ms against 65 ms, because other work was running on the
machine. Compare the two columns with each other, not with the earlier figures.)

**Vanilla worlds are unchanged** (24 of 24 chunks), and the preview tests pass. **Not seen in game.**

### Second fix: Joshua tree and bristlecone

After `trees/rework.png`, two of the six still read poorly.

- **Joshua tree** spread low like a bush. There was no placement offset: the cause was the arms. Each arm ran
  out about 2 blocks for every 1 up and forked up to three times. Its blocks massed 5 to 7 above the ground in
  a flat, sideways sprawl. Now a straight trunk of 4 forks into 2 or 3 arms that rise as much as they reach.
  Most fork again into a pair that turns straight up. That gives 4 to 6 arms, their tips 3 or more apart, so
  each spiky tuft stands on its own.
- **Bristlecone** looked messy, with a dark cluster at its foot. The tree was already one piece. The dark
  cluster was the ground: the sheet's tree (274 162 -1038) stood on a cliff edge 8 blocks high. Its foot
  could also hang 4 blocks of wood down a ledge. Its clutter came from doubled limbs, ragged tufts and bark
  mixed block by block. Now its footing must be fairly flat, and its foot goes down at most 2. The trunk is
  2×2 with one clean dead half. There is one living leader, one living limb and one dead limb, two dense tufts,
  and two dead spikes. The sheet now draws one on flat badlands (-462 65 4098), and go.cmd goes there.

Grown / chosen: Joshua tree 20 / 20 (was 20 / 20), bristlecone 19 / 20 (was 19 / 20). Every dumped tree of
both (six of them) is one 26-connected piece. Cost, same 5 squares, alternating builds: 59.3 ms a chunk
before, 59.3 after. Vanilla worlds are unchanged (24 of 24 chunks), and the preview tests pass. **Not seen in
game.**

### Third pass: Joshua tree

On the sheet, the second fix still read as a bush. It was about 5 high to the eye, with 1 or 2 blocks of trunk
showing under big leaf balls. Its 3×3 star tufts sat on short arms and hid them. Its arms were drawn as lines,
so they stepped up diagonally right under the tufts.

- **Height:** 9 every time. The trunk is 4. The first arms rise 1, the fork arms rise 3, and the tuft is one more
  on top. All 20 grown trees are 9 high.
- **Trunk:** 4 bare blocks. The dead leaves on it are gone, because they hid its foot.
- **Arms:** bare logs, placed block by block. Each first arm goes out 2 and up 1. Each fork arm steps out and up,
  then rises straight under its tuft. A tree has 2 first arms, or 3 in 1 of 5 trees. Most of them fork.
- **Tufts:** one plus of 5 leaves on each tip, with now and then a leaf on a corner. They are only at the tips.
- **No cut arms:** the whole frame (trunk and arms) is checked before any block is set. If a dune or rock is in
  the way, the tree is not built on that spot, and the builder tries the next one. In the first build of this
  pass, one of the 20 trees (-2734 5314) had an arm cut by a sand rise, which left 3 tufts floating.

The sheet now draws two Joshua trees, the second as its own panel. The first is the go.cmd tree (2770 85 466), and
the second is at 2994 78 4450. The sheet's pairs gained `jungle/joshua_2`. `tree_probe dump` now takes a
species' ground from the origin its builder chose, so it finds a tree under an overhang too. Before, it missed
the tree at -2734 87 5318.

Grown / chosen: Joshua tree 20 / 20 (was 20 / 20). All 20 are one 26-connected piece, 9 high and 9 to 11 across.
Cost over the same 5 squares, alternating builds: 58.3 ms a chunk before, 58.0 after. Vanilla worlds are unchanged
(24 of 24 chunks), and the preview tests pass. **Not seen in game.**

### James's notes after playing: patches, denser woods

James's in-game notes, with the fixes:

- **Poplar row:** the columns' leaves touched. The columns are now 4 apart. A row is 4 to 6 columns. In 30 grown
  rows, no leaf touches a leaf of the next column.
- **Monterey cypress:** the table had gaps in the middle and at the top. Each layer is now two thick, and the
  layers are stacked with no gap, so the crown reads as one solid layered mass. Only its rim is ragged. In 2412
  multi-block crown columns, 51 still have a gap, all under limb tufts.
- **Bristlecone:** the pale dead wood is now stripped birch wood, and its spikes are stripped birch logs.
- **More species, in patches:** each species' cell now holds one patch, around the cell's chosen chunk
  (`ecology::landmark_allows`, `landmark_patch`). A patch is the chunks within `radius` of that middle chunk
  (radius 1 is 3×3, and radius 2 is 5×5 less its corners). The middle chunk keeps its tree when the habitat suits
  it, and each other chunk keeps one with chance `fill`. A chunk may build up to `per` trees, `spacing` apart
  (`species_plan`). Groves, rows and scatters come from those numbers:

| Species | Cell | Radius | Fill | Per chunk | Spacing | Reads as |
|---|---|---|---|---|---|---|
| baobab | 288 | 2 | 0.08 | 1 | | scatter (giant) |
| umbrella thorn | 256 | 2 | 0.15 | 1 | | scatter |
| kapok | 192 | 1 | 0.2 | 1 | | repeated emergents (giant) |
| banyan | 288 | 1 | 0.3 | 1 | | grove |
| bald cypress | 192 | 1 | 0.3 | 2 | 8 | grove |
| weeping willow | 256 | 2 | 0.2 | 1 | | along streams |
| red mangrove | 256 | 1 | 0.3 | 2 | 6 | grove |
| English oak | 288 | 1 | 0.3 | 1 | | a few together |
| Lombardy poplar | 288 | 1 | 0.35 | 1 | | rows |
| beech | 192 | 1 | 0.35 | 2 | 12 | grove |
| paper birch | 192 | 1 | 0.3 | 2 | 7 | clumps |
| yew | 160 | 1 | 0.3 | 1 | | grove |
| sequoia | 256 | 1 | 0.3 | 2 | 12 | grove (giant) |
| Scots pine | 256 | 2 | 0.15 | 1 | | scatter |
| Monterey cypress | 128 | 1 | 0.5 | 1 | | a few together, on the coast |
| bristlecone | 288 | 2 | 0.15 | 1 | | scatter |
| Joshua tree | 256 | 2 | 0.15 | 1 | | scatter |
| weeping cherry | 160 | 1 | 0.3 | 1 | | a few together |

  The far view counts a patch's trees (`tree_chance` for a landmark is now the expected trees a chunk).
  Banyan's habitat is now grove: the jungle is nearly all grove now, so in the open it would almost never stand.
  `docs/trees/patches.png` draws six patches from the blocks placed: a sequoia grove, a mangrove grove, a bald
  cypress grove, poplar rows, a beech grove and paper birch clumps.
- **Jungle and dark forest canopy:** much denser. The grove bias is now 0.8 in jungle (was 0.1), 0.5 in bamboo
  jungle (was 0), 0.75 in dark forest (was 0.15) and 0.45 in pale garden (was 0.12). In a biome with a grove bias
  of 0.3 or more ("dense woods"), steep ground no longer counts as stony, and young, mature, tall-pine and giant
  trees are 1.6 times as likely. Other biomes are not changed.

**Density**, expected trees per km² of the species' biomes (`tree_probe species`, ±6000 blocks):

| Species | Before | After |
|---|---|---|
| baobab | 5.6 | 25.2 |
| umbrella thorn | 6.9 | 49.0 |
| kapok | 4.2 | 37.3 |
| banyan | 5.1 | 9.9 (measured before the change to grove) |
| bald cypress | 20.3 | 98.3 |
| weeping willow | 3.2 | 24.7 |
| red mangrove | 6.8 | 92.7 |
| English oak | 6.8 | 31.1 |
| Lombardy poplar (rows) | 2.7 | 16.2 |
| beech | 5.4 | 41.9 |
| paper birch (clumps) | 3.4 | 36.0 |
| yew | 3.4 | 32.6 |
| sequoia | 3.2 | 17.7 |
| Scots pine | 4.8 | 29.4 |
| Monterey cypress | 6.8 | 33.6 |
| bristlecone | 6.2 | 47.7 |
| Joshua tree | 5.8 | 60.1 |
| weeping cherry | 5.6 | 45.5 |

The giants stay the rarest for their size: sequoia 17.7, kapok 37.3 and baobab 25.2 a km², so one stands every
150 to 250 blocks in their biomes, and they are seen from nearly anywhere in them.

**Grow** (`tree_probe grow`, 20 cells a species over 16000 blocks, every chunk of the patch): 317 chunks chosen,
283 grew (89%), with 347 trees. Bald cypress, mangrove, beech, paper birch and sequoia build 1.5 to 2 trees a
chunk. Weak: Monterey cypress 12 of 20 and weeping cherry 8 of 18. Their patches reach snow, packed ice and bare
stone above y 200, where nothing should grow.

**Canopy**, share of land columns under leaves (15 standard squares):

| Family | Before | After |
|---|---|---|
| all land | 9.9% | 13.9% |
| dark woods | 33.3% | 68.9% |
| jungle (jungle, bamboo jungle) | 14.5% (with sparse) | 46.4% |
| sparse jungle | | 8.6% |
| temperate woods | 15.1% | 15.9% |
| taiga | 9.4% | 9.5% |
| swamp | 20.2% | 20.3% |
| savanna | 2.6% | 3.1% |
| plains | 2.6% | 2.7% |
| meadow and cherry | 1.4% | 1.8% |
| arid | 1.2% | 1.3% |
| upland | 0.6% | 0.6% |

On 8 squares chosen in jungle and dark forest, dark woods went from 28.9% to 59.4% and jungle from 16.2% to 46.6%.
Vanilla's own trees on the same terrain (`RANGES_TREES=off`) give 57.0% and 48.4%, so these woods now match
vanilla. Sparse jungle is 9.0% (vanilla 16.8%), which is left as it is. Inside the groves, the jungle is about 85%
under leaves and dark woods about 80%. The largest clump of joined canopy grew from 3684 columns to 10226.

`tree_probe` changes: `grow` checks every chunk of a patch and counts trees; `species` now gives expected trees
per km²; a new `stands` mode gives grove, stony, steep and burnt shares per family; jungle is split from sparse
jungle. The preview test checks every species' patch (radius at most 2, fill in 0 to 1, 1 to 3 trees a chunk).

The preview test's bound on the largest grove is now 4% of the land, not 2%: the largest grove is one jungle,
about 2.2% (25975 of 1.2 million samples), as a vanilla jungle would be. Cost over the same 5 squares, three
alternating rounds: 58.3 to 76.6 ms a chunk before, 60.6 to 73.1 after (best 58.3 against 60.6, so about 2 ms
more for several times the trees). Vanilla worlds are unchanged (24 of 24 chunks), and the preview tests pass.
**Seen only on the sheets, not in game.**

### Fixes after the patches: Monterey cypress, cherry, banyan

- **Monterey cypress:** on the sheet, the two-thick layers made a tall lumpy cube. The crown is now 2 or 3 thin
  layers, one block each, stacked with no gap. Each is smaller and further downwind than the one under it, so the
  table is sheared to one side. The limbs end just under it, and the lumpy tufts at their ends are gone. The trunk
  is 6 to 8 high (was 4 or 5), so it shows under the table. Every crown of the 6 harness trees and the 3 dumped
  ones is 2 or 3 high and 10 to 12 across.
- **Monterey on the coast only:** it grew at y 184 on bare inland stone. The exposed habitat now needs the coast:
  a stand's new `sea` is 1 within 60 blocks of the sea, fading to 0 at 110, and fades out between y 105 and 120.
  The coast is a thin strip, so its cell is now 128 (was 256), with fill 0.5 (was 0.35). Grown / chosen is 20 / 20
  (was 12 / 20), every one at y 64 to 68, on stony shore and beach. Its density is 65.7 trees a km² of its biomes,
  all on their coastal part. The sheets draw it at 678 66 422 (stony shore by the sea).
- **No species on snowfield:** a stand's new `snowy` is set where the ground is more than 8 above the snow line,
  which wobbles about 6 either way. No species stands there. The cherry groves straddle the snow line, and their
  patches reached snow, packed ice and bare rock above it. Weeping cherry is now 7 / 7 grown (was 8 / 18). Its
  density is 18.3 a km² (the 45.5 before counted spots where it could not grow). The cherry groves are rare in
  this seed (0.1 km² within ±6000), so 124 tries find only 7 chunks.
- **Banyan,** measured again in its jungle groves: 25.9 trees a km² (9.9 before the move, 5.1 before patches).
  20 / 20 grown.

Vanilla worlds are unchanged (24 of 24 chunks). Cost over the same 5 squares, three alternating rounds: 58.7 to
60.6 ms a chunk before, 56.5 to 58.6 after (no change past the noise). **Seen only on the sheets, not in game.**

### Cherry groves under the snow (terrain pass after playtest 5)

With the terrain pass's higher, rougher uplands the cherry groves lay wholly on snow, and none of the 40 candidate
chunks within 8000 grew a weeping cherry. The fix is in the groves, not the trees (`ecology.rs`): a cherry grove now
needs its ground 12 or more under the local snow line (`CHERRY_SNOW`, past the line's wobble), as vanilla's are high
grassy meadows, and it comes down onto the sunny temperate mid-slopes from tier 55 (`CHERRY_LOW`), below the
uplands (tier 95), which mostly lie within 12 of the snow line. Weeping cherry grows 12 / 12 chosen on 20261112 and
11 / 11 on 777 (y 124-173), its biomes 0.2 km² within ±6000 on each (0.1 before). The other 17 species grow exactly
as before on both seeds (107 / 111 and 110 / 114 in all with cherry, 95 / 99 and 99 / 103 without).

