# Biome palettes and ground (stages 1 and 2)

Branch `claude/ranges-features-proof-a69a07`. Built on the features proof (`ea32fe7`), with
`claude/ranges-foundation-11512f` (`689570b`) merged in. Pinned engine `fdc87ae` (read only). Seed 20261112, plus
seeds 1, 42 and 777 for the biome measures. Vanilla blocks only, no progression changes. Playtest folder:
`Horizons/ranges-playtest-4`.

Before the stages:

- The foundation branch is merged, and all preview tests pass after the merge.
- The failed cliff-ore trial and the fossil trial are removed. Their mechanisms stay: data-driven features, the
  placement rule hook, and `Rule::Steep`.

## Stage 1: biomes from the land

### How it works

Ranges now chooses **every land biome itself**, in `native/continents/ecology.rs` (`surface`). It uses the
temperature-code route proven in stage 0:

- Near the surface, the map's temperature field reads the chosen biome's code instead of the temperature.
- The Continents biome source has one entry per palette biome, at its code.
- Every biome lookup (chunks, structures, far terrain, F3, `/locate`) goes through that picker.
- Below 16 blocks under the ground, the caves keep vanilla's biomes. The sea keeps vanilla's ocean biomes.
- The headless probe checked the game's picker against the palette at 22 square centres on land: it matched
  at **22 of 22**.

The **climate zone** comes from the column:

- **Temperature class** (frozen, cold, temperate, warm, hot) uses vanilla's bands. It is read at the column's
  **strata tier** rather than its ground: the lapse is applied to the tier's height. So a band changes at a wall,
  not half way up a bench.
- **Wet or dry** is humidity at or above 0, or below it.

The zone gives a palette. The column's place picks the member, in this order:

1. **Shore**: within 14 blocks of the sea and under 5 blocks above it.
   - Beach, or snowy beach in frozen country.
   - Stony shore where the ground is steep or faces the westerly wind.
   - Mangrove on flat hot or warm wet coasts.
   - Mushroom fields on small islets.
2. **River**: only on wide water (water 4 blocks out on every side). The banks of small streams take the
   biome around them, so streams do not cut every patch in two.
3. **Arid country** (hot and dry, or the hottest and driest of the warm zone):
   - desert on the low ground;
   - badlands on its hills (tier at or above 70, or the map slope over 0.32) and in "mesa country" (regional
     noise at about 1.4 km), a stream's banks there included;
   - wooded badlands in patches;
   - eroded badlands on crags and summits.

   After playtest 6, whose deserts were spotty and edged by thin strips of savanna:
   - Aridity is read from `Column::dry`: the map's own temperature and humidity plus a noise over 2400 blocks
     (`climate::DRY`), not the per-column mosaic (±0.15 / ±0.2 over 600–700 blocks), which broke a desert into
     specks.
   - The arid cut is wider (temperature 0.36, humidity −0.06; it was 0.42 and −0.12).
   - A **dry fringe** (`ecology::dry_fringe`, aridity within 0.08 of the cut) edges the arid country before any
     other slot: badlands or wooded badlands on hills and slopes, savanna plateau on level middle ground, windswept
     savanna, then savanna.
   - The lowland's desert speckle is gone.
   - No dry edge is a circle (after the deserts.jpg review). The rain field is smoothed round about a lone massif,
     so the dry humidity drew a green country with a perfect arc for an edge (near 3500 5300 on 20261112). The
     dry humidity is now read through its own warp (`climate::DRY_WARP`, 420 blocks at 1500), plus a noise at
     650 blocks (`DRY_MID`).
     - Mesa country is warped by 320 blocks at 900, with a finer noise at 260 and 90 blocks (it drew smooth
       ovals).
     - The hill tier wanders by ±26 at 260 blocks and ±14 at 70 (`ARID_HILL_WOBBLE`).
     - Both steepness tests (0.32 in the arid country, 0.22 in the fringe) wander by ±0.2 at 90 blocks
       (`STEEP_WOBBLE`).
     - The preview's `arcs` scan fits circles to connected biome edges. On 20261112 it went from 11 places to 2,
       and none of the 2 is a dry edge; 777 has 6. All 8 that remain are green pairs (forest, taiga, plains,
       birch, swamp, riverwood) with radius 200–330 over 58–118°: pieces of the mosaic's smooth patch edges and
       hillside contours.
   - The fringe's reach varies (`ecology::fringe_reach`): 0.08 × (1 + 4.5 × noise at 420 blocks), clamped to
     0–3×. So the fringe is absent in places and widens into tongues elsewhere.
     - Width where the arid country meets other land (`deserts` scan), p10 / p50 / p90:
       - 20261112: 0 / 96 / 256 became 0 / 80 / 336 blocks; "none" went from 13% to 25%.
       - 777: 0 / 96 / 336 became 0 / 96 / 448; "none" went from 14% to 24%.
   - The sand's orange streaks (a noise stretched 70 by 9 along the axes, which drew parallel stripes) are now
     drifts: a noise at 40 blocks, warped by ±30 over 80, laying red sand or terracotta.
4. **Valley floor**: near a stream (up to 28 blocks from it), flat, and on a low tier.
5. **Summit / upland**: by tier, with thresholds per family.
   - Uplands: 70 blocks above the sea in cold country, 95 in temperate, 110 in warm.
   - Summits: 150, 175 and 190.
6. **Woodland**: on the map slope over 0.16, or on shaded (north-facing) ground. Otherwise **open lowland**.

Inside a slot:

- Variants (sunflower plains, flower forest, old-growth birch, dappled forest, and so on) come from noise at about
  500 blocks.
- Specials come from noise at about 900 blocks, but only where they fit:
  - cherry grove on sunny temperate uplands;
  - pale garden in shaded wet woods;
  - ice spikes on frozen dry flats;
  - bamboo jungle on jungle slopes.
- Aspect is used as follows:
  - sun-facing uplands become meadow or cherry grove;
  - shaded slopes become dark forest or pale garden;
  - windward slopes become windswept savanna, windswept hills or stony shore.

### The palette

All of these are **vanilla biomes, named as such**, so `/locate`, advancements and name-based behaviour work. The
one exception is `ranges:riverwood`, a forest copy that already has Ranges' features (great oak, mossy clearing,
streamside azaleas) and will take more. Stage 0's four "swap" copies are gone: forest, flower forest, old-growth
birch forest and meadow, which renamed vanilla biomes and added cherry and spruce stands. With them gone, those
biomes are vanilla's own again.

| Zone | Shore | Valley floor | Lowland (open) | Woodland / shade | Upland | Summit | Specials |
| --- | --- | --- | --- | --- | --- | --- | --- |
| frozen | snowy beach, stony shore | snowy taiga | snowy plains, snowy taiga | snowy taiga | snowy slopes (dry), grove (wet) | frozen peaks, jagged peaks (crags) | ice spikes |
| cold dry | beach, stony shore | taiga | taiga, old-growth pine taiga | old-growth pine taiga | windswept gravelly hills, meadow (sunny) | snowy slopes, jagged peaks | |
| cold wet | beach, stony shore | old-growth spruce taiga | taiga | old-growth spruce taiga | windswept forest, meadow (sunny) | snowy slopes, jagged peaks | |
| temperate dry | beach | **ranges:riverwood**, plains | plains, sunflower plains | birch forest, old-growth birch forest | meadow, windswept hills (exposed), cherry grove (sunny) | stony peaks | cherry grove |
| temperate wet | beach | **ranges:riverwood**, swamp (very wet, flat) | forest, flower forest | forest, dappled forest, dark forest (shade) | meadow, taiga, windswept hills | stony peaks | pale garden (shaded wet woods), mushroom islets |
| warm dry | beach | plains | savanna; desert in the arid part | savanna, windswept savanna (exposed) | savanna plateau | stony peaks | arid country: desert, badlands |
| warm wet | beach, mangrove | swamp, sparse jungle | plains, sparse jungle | jungle, bamboo jungle | forest | stony peaks | mangrove coast |
| hot dry | beach | savanna | desert | badlands, wooded badlands | wooded / eroded badlands | eroded badlands | mesa country |
| hot wet | beach, mangrove | jungle, mangrove swamp | jungle, sparse jungle | jungle, bamboo jungle | sparse jungle | stony peaks | |

Rivers (river, frozen river) are on wide water in every zone.

### Numbers (preview tool, `ranges-preview tile SEED 0 0 16384`: one whole 16 km tile)

Runs are measured as in Eulyxian's `stats.py`: rows and columns every 64 blocks, biome every 4, and a run counts
where more than 70% of it is land. "Smoothed" first takes the majority of the 5 samples about each one (20 blocks),
so a single lattice point's flicker is not counted as a patch.

| | seed 20261112 | 1 | 42 | 777 | Eulyxian | target |
| --- | --- | --- | --- | --- | --- | --- |
| run median, smoothed (raw) | 64 (44) | 64 (44) | 60 (40) | 68 (44) | 80 | 60–150 |
| run p90, smoothed (raw) | 240 (200) | 232 (196) | 228 (188) | 236 (200) | 336 | < 450 |
| distinct biomes on the tile's land | 45 | 44 | 47 | 44 | (not measured here) | ≥ 30 |

The biome counts include a few ocean biomes at the land's edge (2–6 per seed). Without them, every seed has at
least 38 land biomes.

**Patches** (4-connected on a 32-block grid), as share of land, then the largest patches in km²:

| seed | cold (frozen + cold) | temperate | warm (warm + hot) | desert | badlands (3 kinds) | jungle (3 kinds) |
| --- | --- | --- | --- | --- | --- | --- |
| 20261112 | 34%: 17.3, 9.9 | 22%: 11.8, 1.5, 1.2 | 44%: 35.6 | 6.7%: 1.0, 0.6, 0.5 | 3.7%: 0.3, 0.3 | 19%: 5.0, 4.8, 2.4 |
| 1 | 28%: 7.4, 6.1, 2.6 | 34%: 16.3, 3.0, 2.7 | 39%: 17.2, 10.9 | 3.3%: 1.0, 0.3 | 2.6%: 0.9, 0.2 | 20%: 8.5, 2.6, 2.3 |
| 42 | 30%: 12.7, 5.0, 2.5 | 32%: 7.8, 5.8, 4.1 | 39%: 27.0, 1.5 | 5.7%: 1.5, 0.9 | 4.5%: 1.1, 0.4 | 13%: 1.5, 1.4, 1.4 |
| 777 | 33%: 19.2, 4.6 | 27%: 9.9, 5.4 | 40%: 29.3, 1.8 | 7.4%: 4.4, 0.5 | 4.2%: 1.0, 0.5 | 16%: 8.3, 1.2 |

- Every temperature family has places of many km².
- Desert, badlands and jungle are all recognisable areas. The arid country is 7–12% of land, and a single desert
  reaches 1–4 km².
- Badlands patches stay small, at most 1.1 km², because the grid's patch count cuts them along every stream.
  In the game, the badlands and desert read as one country with a sandstone mesa. See the screenshot
  `desertedge.jpg`.

![relief, the palette's biomes, Eulyxian's biomes](palette-ground/biomes-beside-eulyxian.jpg)

**By eye**, with the relief on the left, our biomes (4 km about the origin) in the middle and Eulyxian's on the
right:

- Biome edges sit on the terrain: the coast ring, valley floors along the streams (magenta: riverwood), bands up
  the massif (green forest, then grey uplands and slopes, then lilac peaks), and the treeline at the tiers.
- Eulyxian's are blobbier and more varied within a band; ours are more regular.
- This 4 km square is mostly cold and temperate. The warm and hot palettes show in the measures above and in
  the playtest's desert edge.

## Stage 2: ground and rock

### How it works

All of it is in the surface rule, which reads Ranges' map fields (`native/continents/surface.rs`). The far terrain
uses the same rule, so it shows the same surface.

- **Dry land's cover** (`land_cover`, the `cover` field, new codes 10–13 in the rule) works in this order:
  1. **Scree** of gravel, cobblestone, or mossy cobblestone in wet warm country: at a wall's foot (ground 5 blocks
     away more than 6 above) and on ground nearly steep enough to be bare (slope over 0.7).
  2. **Bare rock** (the strata's own rock): high and steepish (tier over 95, slope over 0.4), or slopes facing the
     westerly wind near the sea.
  3. **Shore shingle** (gravel among the sand).
  4. **Stream banks** (within 3 blocks): gravel bars, sand, mud in warm wet country, clay, and moss.
  5. **Wet flats** near water: mud in the warm country; moss and clay elsewhere.
  6. **Shaded slopes**: moss, podzol in the cold, rooted dirt.
  7. **Dry or sunny slopes**: coarse dirt, gravel.
  8. A little everywhere: podzol and coarse dirt in the cold; coarse and rooted dirt elsewhere.

  Frozen ground and ground above the snow line keep their snow. The arid country keeps its sand and terracotta,
  except for rock on its slopes. Patches are ragged blobs a dozen blocks across (two octaves of noise). The noise
  only decides the patch shape; the terrain decides which blocks are allowed.
- **Rock bands**: the strata beds already followed the climate. Temperate, cold and humid-warm country now each
  have a second suite by region (2.5 km noise):
  - a granite and diorite country;
  - a dark volcanic country (deepslate, basalt, tuff);
  - an andesite and granite country.

  So one range's walls are not banded like the next. Basalt is new in `ROCKS`.
- **Ore seams**: lenses of coal, iron or copper, 3 blocks long and 1 high, in the dark bed only. A seam needs a
  face column (slope ≥ 1) and a block open to the air beside it, so it sits where the face is known, as the brief
  asked. There are none in desert or badlands rock.
- **Concrete powder: not used.** No place came up where its colour did a job that terracotta or calcite did not
  already do. The rule is ready for it if one does.

### Numbers (headless, the game's own generator: `tools/probe/ground_probe.rs`)

The probe took 22 land squares of 64 blocks across the map. It generated and decorated every chunk in each square
(352 chunks, 3×3 each), then read the ground block of each land column: the top block under any plant, leaf, log
or snow layer, with snow layers counted as snow.

| ground block | Ranges | Eulyxian |
| --- | --- | --- |
| grass block | **32.5%** | 33% |
| snow | 19.1% | 9% |
| podzol | 10.7% | (low) |
| coarse dirt | 9.4% | 4% |
| sand | 8.1% | 8% |
| terracotta (all colours) | 6.8% | (some) |
| gravel | 3.0% | 9% |
| bare rock (stone, andesite, granite, deepslate, calcite, diorite, sandstone) | 5.2% | stone 11% plus others |
| cobblestone and mossy cobblestone | 1.4% | (some) |
| rooted dirt, dirt | 1.9% | |
| moss | 0.4% | 2.4% |
| mud | 0.3% | 3.6% |

- Grass at 32.5% is inside the 30–40% target.
- **Blocks over 3% per 64-block square: median 4.** The target was at least 4–5; Eulyxian's typical square has 5.
  - Per square: 1, 1, 1, 1, 1, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 6, 7, 7, 8, 10.
  - The five 1s are squares wholly in snow or desert sand.
- **Surface ore**, per chunk:

  | | Ranges' seams | all of that ore in the chunk (vanilla's, underground) |
  | --- | --- | --- |
  | coal | 0.14 | 219 |
  | iron | 0.06 | 97 |
  | copper | 0.01 | 118 |

  That is about 0.05% of vanilla's ore in the same chunks. A seam is counted where the block is ore and the strata
  field gives an ore there. Where there are faces, the seams show: in game there are 4 coal blocks in one lens at
  the `seam` place.

What falls short of Eulyxian:

- There is less bare stone and gravel, and more snow and podzol. The snow is the frozen biomes' own (13% of land
  is frozen class); the podzol is mostly the old-growth taigas' own.
- Mud and moss are scarce.
- Raising rock and gravel would mean more cover on mid slopes. Mud and moss would need wetter flats than this
  map's valley floors usually are.

## Cost

The probe timed decorated chunks (3×3 generated each) on the same 352 chunks, in two runs of each setting, with
nothing else running:

- **Both stages on: 131.0 ms a chunk** (129.9 and 132.1).
- **Both stages off** (`RANGES_OWN_BIOMES=off RANGES_GROUND=off`, the same build): **120.6 ms a chunk** (118.4 and
  122.7).
- That is **+8.6%**, against the limit of +25%.

"Off" is the foundation's terrain with vanilla's biome picker and the foundation's surface, not a separate
foundation build. The fields are memoised per block. The palette is computed once per column in the density
volume.

## Vanilla worlds

The same playtest binary opened a vanilla world with the same seed, after the Continents world had been played in
the same process. I read six 32×32 boxes over the full height (`readboxes.py`) and compared them with the official
Nightly `fdc87ae`:

- **Five boxes were identical**, block by block.
- At the sixth, 4 blocks differ: water in the official world, stone in ours. That is lava that flowed onto still
  water after generation; fluids are not part of generation.
- The probe's vanilla-only hashes are as before.

## Tests

The preview tests are extended. The full suite (`-- --include-ignored`) passes.

- `ecology::palette_is_chosen_from_the_map`:
  - every land column gets a palette biome;
  - the codes are distinct and out of reach of any temperature;
  - the code applies only to 16 blocks under the ground.
- `ecology::palette_meets_the_brief` (ignored; it needs the launcher's prepared biome parameters): on an 8 km
  square, it checks the run median and p90, the biome count, 1 km² patches per family, and that desert, badlands
  and jungle are present.
- `ground::land_cover_follows_the_land`:
  - cover is 15–65% of land (20.5% measured), with at least 6 kinds and none over a quarter;
  - no cover on steep ground;
  - scree only under a wall or on steepish ground.
- `ground::seams_are_few_and_in_faces`: seams are only in open face blocks, and under 2% of them
  (0.44% measured).

## In the game (playtest 4)

`go.cmd <place>` jumps there. The screenshots are in `palette-ground/` and in the playtest folder:

- `mountain`: forest at the foot, then open uplands, then snow and peaks.
- `coast`: the beach ring and banded rock behind.
- `cliff`: a diorite, calcite, tuff and andesite wall with a coal seam.
- `seam`: the seam close up.
- `scree`: cobblestone and gravel at a wall's foot in birch forest.
- `wetvalley`: a riverwood valley floor with gravel and sand banks.
- `desertedge`: desert, badlands terracotta and a sandstone mesa.
- `strandflat`: the cold coast.
- `cliffwarm`: a granite wall with copper seams.
- `far`: the desert edge from 750 blocks; the far terrain shows the same materials.

![desert edge](palette-ground/desertedge.jpg)
![scree](palette-ground/scree.jpg)
![banded cliff with a coal seam](palette-ground/cliff.jpg)

## What was missed or is weak

- **Ground variety per square** is median 4, the bottom of the 4–5 target. Snow-only and sand-only squares pull it
  down.
- **Rock and gravel** are below Eulyxian's shares; **snow and podzol** are above them; **mud and moss** are scarce.
- **Badlands** patches measure at most about 1 km² on the grid, though they read as one country in game.
- **Rare specials** barely appear: mushroom fields, ice spikes and savanna plateau are under 0.1% of land.
  Windswept hills is under 0.5%.
- **Concrete powder** was not used.
- The **strandflat** place shows the coast's forest more than the flat shelf.
- The playtest shots were taken in **spectator** mode, so go.cmd now sets spectator.
- **Swap groves removed**: the four stage-0 copies are removed, along with their cherry, spruce and meadow-cherry
  stands. This follows the brief's "name the vanilla biome" and "no new trees yet". The groves can return as
  features of `ranges:` copies later.
