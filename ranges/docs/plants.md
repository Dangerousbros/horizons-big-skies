# Plants and ground cover (stage 4)

Stage 4 aims for small plants and ground that feel planted by hand. Each biome gets a palette of vanilla plants.
They are laid in drifts and communities chosen by the land, not sprinkled evenly. This stage also closes the
ground shortfalls left by stage 2: single-block snowfields and deserts, too little mud and moss on wet ground, and
too little bare rock on mid slopes.

Everything uses vanilla blocks and vanilla features. Vanilla worlds are unchanged (see "Vanilla" below).
`RANGES_PLANTS=off` turns the plant library off; `RANGES_GROUND=off` turns off the ground cover, as before.

## How it works

### The library, in data (`tools/plants.py`)

`tools/plants.py` writes three things:

- `native/worldgen/feature/plant/` and `placed_feature/plant/`: 42 plants, each as a placed feature named
  `ranges:plant/NAME`;
- `native/continents/plants.rs`: each plant's *community*, and each biome's palette (plant, weight).

Each plant is a **patch**:

1. a few patch centres per chunk (`count`, or `rarity_filter` for rates under one);
2. the `minecraft:biome` filter, which is where the Ranges rule runs (as for the trees);
3. then 10–48 tries scattered about the centre, each kept only where the plant can stand (air, `would_survive`).

Because the rule runs once per centre, a kept centre becomes a drift of one species. A dropped centre leaves bare
ground. Most plants use vanilla's own configured features (grass, taiga and jungle grass, dry grass, wildflowers,
pink petals, tall grass, large fern, sunflower, bush, the mushrooms, leaf litter, berry bushes, sugar cane, lily
pads, dripleaf, firefly bush, vines, glow lichen, dead bush, cactus, pumpkin, melon). Single flowers, the tall
flowers, fern, moss carpet and seagrass are simple inline features.

The palettes run from 6 plants (the bare snowfields and shores) to 24 (flower forest). Counting only land plants,
leaving out the water and cliff communities that every wet or rocky biome shares, most palettes hold 8 to 16.

### Communities (`continents/ecology.rs`, `plant_chance`)

A plant's patch centre is kept with a probability made of three parts:

- its community's fit to the land there;
- a slow **lushness** field (150-block fbm, raised by stream wetness and humidity), so bare, sparse and lush
  ground alternate;
- the biome's weight for it.

The site is read from the stand (stage 3) once per 4-block cell and cached per thread.

| Community | Grows | Plants |
|---|---|---|
| Grass | everywhere with soil, most in the open, less under canopy and on dry ground | short, taiga and jungle grass |
| Meadow | open sunny ground away from wood edges, in **single-species drifts**: one shared 45-block field gives each flower its own band of values, so neighbouring drifts are different flowers; where a second, slower field is high, the drifts run together into mixed meadow | the small flowers, wildflowers, pink petals, sunflower |
| Edge | wood edges, a little in the open, each in its own 30-block drift field | tall grass, lilac, rose bush, peony, bush |
| Shade | under the groves, at their edges and on shaded (north-facing) slopes, each in its own drift field | fern, large fern, both mushrooms, moss carpet, leaf litter, sweet berry, lily of the valley |
| Water | by streams; 1.6× along rivers (water across) | sugar cane (next to water), lily pad, small dripleaf, firefly bush, seagrass |
| Cliff | rock faces (ground slope ≥ 0.9), at any height from 62 to 240 | vines, glow lichen |
| Arid | arid ground, and sunny dry slopes elsewhere | dry grass, dead bush, cactus |
| Rare | open lush soil | pumpkin, melon |

The library is appended to each biome's vegetal step after the trees (`terrain::with_trees`), in one global order.
The feature hook lets the rule decide, without vanilla's quart-biome check, as for the tree forms. Vanilla's own
plant features in each biome are kept.

Offshore plants (kelp, seagrass, sea pickles, warm coral) are vanilla's: the sea keeps vanilla's biomes. Hanging
roots come with the vanilla azalea trees that stage 3 places. Cactus flowers come with vanilla's cactus feature.

### Ground (`continents/surface.rs`, `land_cover`)

New cover codes, mapped to blocks in `terrain::surface_rule`:

| Code | Block |
|---|---|
| 14 | packed ice |
| 15 | red sand |
| 16 | sandstone |
| 17 | terracotta |
| 18 | stone (a snowfield outcrop, as one rock) |

- **Snowfields** (frozen country, or above the snow line) were all snow. Now (`snowfield`) they have:
  - rock outcrops on steepish ground and knolls;
  - wind-scoured ground of gravel, bare rock and packed ice, where the snow lies only in **drift lines** (long
    stripes across the wind);
  - packed ice in flat hollows.

  Vanilla's freeze step lays a snow layer over every rock in the frozen biomes. So a small placed feature,
  `ranges:ground/thaw`, runs after it in the cold biomes of a Ranges world. It lifts the layer off bare rock and
  gravel, so the scoured ground shows.
- **Deserts** (`desert`) were all sand. Now they have:
  - rock on slopes;
  - gravel pans on the flats;
  - sandstone pavement;
  - long streaks of red sand and terracotta along the wind;
  - coarse scrub ground, and coarse dirt along the dry washes (their beds are stage 2's).
- **Wet ground**: wet flats now reach farther from water (60 blocks, humidity over 0.05), with more moss. Mud now
  appears in temperate country as well as warm, and **stream mouths** are mud and clay where they meet the sea.
- **Mid slopes** (rise over run 0.3–1.0): bare rock and gravel among the turf.

Concrete powder accents were allowed but not used. Moss is already common, and nothing else needed the colour.

### Far terrain

The far terrain's LOD draws only trees (and chorus), for vanilla as well. Small plants appear only on the far
tiles near the camera, which are really decorated and so pass through the same hooks. The far terrain's ground
comes from the same surface rule as the near terrain, so the new ground (ice, outcrops, desert streaks and pans)
matches at any distance.

The one difference: the thaw feature is a decoration, so on undecorated far tiles a scoured snowfield shows its
bare ground without vanilla's snow layer. That is how it looks near the camera too, once thawed.

## Numbers

All numbers come from the game's own generator, using `tools/probe/ground_probe.rs`:

- 22 squares of 64 blocks, land at the centre, on a grid across the map;
- 352 decorated chunks;
- 86,877 land columns.

"Plant-topped" means the top block over the ground is a plant (snow, leaves, logs and roots don't count).

| Measure | Before (stage 3) | Ranges | Target | Eulyxian |
|---|---|---|---|---|
| Plant-topped land | 10.5% | **18.3%** | 18–28% | 23% |
| Distinct plant blocks per 64-square, p10 / median / p90 | 4 / 5 / 9 | **4 / 8 / 11** | median ≥ 8 | 3 / 10 / 19 |
| Ground blocks over 3% of a square, median | 4 | **5** | 5 | |
| Squares with only one such block | 3 | **0** (least is 2) | none | |
| Grass block share of land | 34.8% | **34.8%** | 30–40% | |
| Snow share of land | 24.8% | 20.2% | | |

Top plants, as a share of land columns:

| Plant | Ranges | Eulyxian |
|---|---|---|
| short grass | 11.6% | 12% |
| fern | 2.3% | 2% |
| vines | 0.9% | 0.4% |
| leaf litter | 0.7% | 1.4% |
| dry grasses (short and tall) | 0.6% | 2% |
| dead bush | 0.3% | 0.75% |
| tall grass | 0.25% | 2.7% |
| dandelion | 0.26% | ~0.1% |
| wildflowers | 0.17% | |
| moss carpet | 0.14% | after pink petals |
| other flowers, each | 0.01–0.04% | ~0.1% |

30 plant kinds grew across the squares.

Plant-topped share by square ranges widely:

- snowfields: 0–6%;
- old-growth taiga and woods: 5–17% (canopy columns can't be plant-topped);
- plains, meadow and savanna: 19–37%;
- jungles: 29–41%;
- deserts: 9–11%.

**Cost.** Six squares, 1,536 decorated chunks, the same chunks each time. One warm-up run was dropped. Then four
rounds were run, alternating the three builds:

| Build | ms per decorated chunk | Mean |
|---|---|---|
| All on | 84.8, 85.5, 84.8, 83.7 | 84.7 |
| `RANGES_PLANTS=off` | 85.4, 83.4, 84.1, 85.4 | 84.6 |
| All stages off (`RANGES_PLANTS=off RANGES_TREES=off RANGES_OWN_BIOMES=off RANGES_GROUND=off`) | 67.7, 68.9, 69.0 | 68.5 |

The last all-off round (95.9) ran while a build was linking, so it was dropped.

- All on is **+24%** over the foundation, within +25%.
- The plant library costs nothing measurable: its rule is cached per cell, and most plant tries fail quickly.
- The rise from stage 3's +18% comes mostly from the far-tree hook and the denser stage 3 forms (wind-cut, palms),
  and from a faster foundation run this day (68.5 against 71.7 ms).

**Vanilla.**

- `features_probe`: vanilla's overworld hashed, then a Continents world generated, then vanilla again gave
  **24 of 24** chunks identical.
- In game, a fresh vanilla world (seed 20261112) was generated twice with the stage 4 game, and six fixed boxes
  were read each time (32×384×32 blocks, water and lava left out):
  - the first world matched the stage 2 build and the official Nightly at 5 of 6 boxes;
  - the second matched them at 3 of 6.

  The two worlds from the **same build** differ from each other at the same boxes: a whole tree placed differently
  at -400 350, one grass/dirt block at 300 -200, two amethyst buds at 800 600. In-game generation order varies from
  run to run, and so do these features. The Ranges hooks do nothing in a vanilla world: the rule hooks return at
  once, and the biome hook is active only while a Continents world is decorated. The deterministic probe above is
  the reliable check.

## In game

Spectator, at noon, in a fresh Continents world on seed 20261112 (`docs/plants/`):

| Scene | Camera | Shot |
|---|---|---|
| Meadow by a village: flower drifts of dandelion and cornflower in grass | -5280 186 3088 | ![meadow](plants/meadow.jpg) |
| A single-species drift: oxeye daisies on a grassy rise | 3817 101 1685 | ![drift](plants/drift.jpg) |
| Valley woodland: leaf litter and grass under oak and birch, mid-slope rock | -164 130 -310 | ![woodland](plants/woodland.jpg) |
| Jungle floor: leaf litter, ferns and a poppy under the canopy | -5970 101 992 | ![jungle](plants/jungle.jpg) |
| Badlands desert: dry grass, sandstone pavement, terracotta streaks, a wash with sugar cane | 5920 105 5234 | ![desert](plants/desert.jpg) |
| Snowfield: scoured gravel and rock in drift lines, outcrops | -416 173 -3898 | ![snowfield](plants/snowfield.jpg) |
| Plains slope: grass, coarse dirt, mid-slope gravel, a stream gorge | -1824 141 2416 | ![slope](plants/slope.jpg) |

## Not met, or weak

- **Plant-topped share is at the bottom of the band**: 18.3% against 18–28% (Eulyxian 23%). The snowfields and the
  dense woods hold it down.
- **Distinct plants per square are narrower than Eulyxian's**: p90 11 against 19. Flowers each reach only about
  0.01–0.04% of land against Eulyxian's ~0.1%, and tall grass 0.25% against 2.7%. Raising the flower and tall-grass
  rates is the next lever.
- **Dry grasses are low**: 0.6% against 2%. Savanna and badlands could take more.
- **Water plants hardly register in the measure** (sugar cane 0.00% of land columns). The measure counts land
  columns, and reeds and lily pads stand at the water's edge or on it. They grow at the riversides in game
  (see the desert wash), but their rate was not measured on its own.
- **Snowfield breaks are modest.** Snow is still 53–93% of the frozen squares. The thaw can only show rock and
  gravel where the cover rule put them, and those stay a small share.
- **The in-game vanilla read is not deterministic** (see "Vanilla" above).
