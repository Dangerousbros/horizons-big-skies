# Ranges Continents

A world of large continents in an ocean, each with every major
climate and true river networks. It answers whether the next Ranges can be built "rivers first", so rivers
always run downhill to the sea or a lake, which noise terrain alone cannot do (Ranges' own terrain gives
catchments of at most about 20 km²).

```
python ranges/continents/continents.py OUT_DIR [--seed 1] [--size 1024] [--cell 250] [--steps 60] [--continents 6]
```

About three and a half minutes for the 256 km world below (seconds at `--size 256 --cell 1000`). It needs Python with numpy, scipy and Pillow.

![The world, seed 1](map.png)

How it is made:

- **Continents.** Large ellipses stretched roughly north-south, each with two to four lobes (peninsulas
  and bulges), their coasts warped and roughened by noise, an ocean between each. About 27% land. The one in the middle is the home continent (see "The spawn"); the red ring is where a
  new player starts.
- **Mountains.** Each continent has a main spine near its windward (west) coast and a lesser range inland
  at an angle, with hill country between and broad lowlands at the coasts.
- **Terrain from uplift and erosion.** The land rises with that pattern while rivers cut it down by the
  stream-power law (erosion grows with a river's water and its slope), solved implicitly as Braun &
  Willett (2013) do, with hollows filled by priority flood (Barnes et al. 2014). So valleys are where
  the rivers are, and the rivers join into networks. A few basins sink as the land rises round them:
  lakes, most in the mountains' foothills.
- **Rain.** A westerly wind takes up moisture over the sea and drops it where the ground rises under it.
  The windward slopes are soaked and the land in their lee lies in a rain shadow. Warm air carries more.
- **Temperature.** Each continent runs cold in its north to hot in its south, milder by the sea and
  colder with height, so every continent has hot-wet, hot-dry, cold-wet and cold-dry country.
- **Rivers.** The water each place gathers from the rain above it. A stream from about 4 km² of rain, a
  river from 25.

![The largest continent, close up](closeup.png)

`summary.json` gives each continent's area, its climates' shares, its river mouths and biggest basins,
its longest river and its lakes, and where a new player starts (see below). `climate.png` shows the four climates (green hot-wet, sand hot-dry, blue
cold-wet, grey cold-dry; white alpine; rivers blue).

## Vanilla's biomes

The map doesn't choose biomes itself. It gives each place vanilla's six climate values, and vanilla's own
biome list picks the biome. So every vanilla biome and structure still generates, and so do any biomes
data packs add. `biomes.py` simulates that choice on a map, using your Minecraft's own parameter list:

```
python ranges/continents/biomes.py OUT_DIR [--step 4] [--spawn-only]
```

| Climate value | From the map |
| --- | --- |
| temperature | the warmth at sea level (snow on the heights is the game's own, by altitude) |
| humidity | the rain, ranked over the land so every humidity band is used |
| continentalness | how far a place is from the coast; at sea, how far from land (mushroom islands in rare patches of the remotest ocean) |
| erosion | height and steepness (rugged mountains, flat lowlands); a coast is as rugged as the hills behind it, which gives stony shores |
| weirdness | noise (finer in the mountains), but the valley value along the rivers, so vanilla's river biome follows them |

On seed 1, all 56 overworld biomes appear: 52 on the surface and the four cave biomes below it. Each
continent has 31 to 42 of them. Of seven seeds, six had all 56; seed 2 had no windswept hills, the
rarest of them. These seven were simulated at a lower resolution than seed 1.

![Vanilla's biome choice on seed 1, each biome its own colour](biomes.png)

## The spawn

Vanilla's spawn search starts at 0 0. It looks up to 2,048 blocks out for the nearest place that is
inland (continentalness of at least -0.11) and not in a valley. If it finds none, it settles for the
closest match, which can be open ocean. On the first version of this map, the origin was in the sea
between continents, and the simulated search put the player there.

So there are two guarantees:

1. **A home continent at the origin.** The map's centre is the world's 0 0. The first continent goes
   there, one of the largest, recentred for the coast warp. Across 24 seeds, the origin was 17 to 34 km
   from the sea. The home continent was 3,500 to 13,600 km² and the largest landmass in 22 of them;
   in the other two it was 4,500 and 5,500 km². Vanilla's own search found land on the home continent
   in every seed, within about 1.5 km of the origin. Islands can't capture the spawn: the search
   prefers the nearest inland point, and there is always one within a few hundred blocks.
2. **The mod's own spawn.** This is the nearest place to the origin on the home continent that is good
   to start in: inland at least 3 km, temperate, lowland, gentle, and within 2 km of a river but not in it
   or in a lake. If no place meets all of that, the demands ease from the last one back. All five were met
   in 23 of 24 seeds; in the other, only "by a river" was eased. The spawn was 0 to 31 km from the origin.
   It is in `summary.json` and marked red on the map. In the game, the mod would report it as the
   generator's spawn origin, and vanilla's search would start there.

The second makes the spawn pleasant. The first is the safety net, in case a generator can't move the
origin.

## Rivers you can float down

Minecraft water is level. A pool of source blocks is still, and water flows only for a few blocks over an edge.
So `rivers.py` designs each river as a chain of level pools, each a whole block or more below the one upstream:

```
python ranges/continents/rivers.py OUT_DIR
```

- **The drops gather into knickpoints, as at a band of hard rock.** A pool keeps its level upstream, cutting
  down into the rising land, until the land stands a step above it. Then the river falls the whole step at
  once, leaving a gorge below the fall, as at Niagara. The step size depends on the slope and the rock:
  - steeper than 1 in 50: a waterfall of 10 to 35 blocks;
  - a moderate slope: a cascade of 3 to 8;
  - a gentle one: 1-block rapids.
- **Mountain brooks** from 1 km² of rain count as rivers where the land is steep, and run on to their river.
  Most of the waterfalls are where they leave the high country: hanging valleys.
- **Every river** reaches the sea or a lake and never rises on the way (the script checks this).
- **The current** is the Rivers mod's, because pool water is still. The mod pushes boats downstream at a speed
  set by the river's size and slope: about 2 blocks a second on the big lowland rivers, up to 4 in the
  mountains. This already works in Horizon. Engine patch 0013 makes `world.push-player` push the boat a
  player rides. In a test, a test mod's push of 0.02 a tick carried a boat 38 blocks in 10 seconds. With
  the push off, the boat drifted 2 blocks and stopped. You float down; you can't float up a fall.

On seed 1 there are about 2,000 km of river, with 348 waterfalls (83 of 30 blocks or more, the tallest
49), 673 cascades and 862 rapids. Every continent has waterfalls. The flattest has 6, the most mountainous
about 100. Each waterfall is listed in `rivers.json` with its place, height, lip height and flow, for the
generator. Skies finds falls in the world's blocks by itself and draws mist and a spray rainbow at each pool.

![Rivers by their current (deep blue slow, pale fast), waterfalls white, cascades orange](falls.png)

![Two long profiles: the land along each river and the water's stair](profile.png)

## In the game

The Python scripts here are the design. The game runs a Rust port of them in the engine
(`horizon_core::continents`, engine patch 0014), read through a new density function, `horizon:continents`.
Choose it with `terrain=continents` in settings.txt, or `play.cmd MyWorld continents`; `make_world.py --preset
continents` makes such a world on its own.

- **Tiles.** (Corrected 2026-12-14: the 256 km tile above is the Python design's.) The game's map is laid out in
  tiles of 512 cells of 32 blocks, 16,384 blocks (about 16 km) square (`tile.rs` `N`, `CELL`, `SIZE`), each made the
  first time the game needs it (a few seconds) and the same wherever generation starts. Each tile keeps its land at
  least 900 blocks from its edge (`MARGIN`), and the last 300 blocks of a tile are open sea 26 blocks deep, easing in
  over 500 more (`mod.rs` `EDGE`, `BLEND`, `EDGE_DEPTH`). **The map continues as sea between 16 km tiles**: a player
  who travels far meets open sea about every 16 km, then the next tile's land. Tiles go on to vanilla's world border
  (30 million blocks out); nothing else changes there.
- **The spawn.** The map is placed so the world's 0 0 is the best place to start in tile 0 0: the land cell nearest
  the tile's centre that is lowland (4 to 45 blocks up), 120 blocks or more from the sea, temperate and not on a
  stream; failing that, the nearest land; and if tile 0 0 had no land at all, the same search in the eight tiles round
  it (`mod.rs` `find_home`). Vanilla's spawn search starts there. `tests/release.rs` checks 50 seeds.
- **Vanilla, steered.** The preset is vanilla's overworld with six of its inputs read from the map: the ground's
  height, and continentalness, erosion, weirdness, temperature and humidity. Vanilla's biomes, caves, ores,
  structures and surface all follow. Vanilla's jagged peaks are kept at 0.4 of their height, as crags on the map's
  mountains.
- **Rivers to the block.** Each river's channel is cut into the terrain: a rounded bed, walls rising one block
  in 0.8, and banks built up a block above the water. The water itself is placed by the engine, from the
  `water_level` and `water_bottom` densities: each pool level, its top layers ticked so water at a lip pours over.
  Below a fall the gorge ends in a sheer headwall under the lip, and the stream above runs in solid ground to it.
  A spring's stream starts where the ground comes down to its water, not in a dead-end trench.
- **Lakes** fill to the map's lake level inside a natural shoreline drawn through their cells, over a bed that
  deepens from the shore, with a low rim outside it so no water spills. They take vanilla's river biome (or a
  swamp), with beaches round them, rather than an ocean's coral, wrecks and monuments.
- **The current.** Each river column also carries its current, downstream along the river at its designed speed
  and a little slower at the banks (`current_x` and `current_z`, blocks a second; still in lakes and the sea). The
  Rivers mod (`rivers/`) reads it where the player is, through `world.read-density` (engine patch 0015), and carries
  swimmers and boats along.

Tested in the game on seed 1: the tallest waterfall (39 blocks, at x 21287 z -95950) pours from a bamboo jungle
stream over its headwall into a gorge, with Skies' mist at its pool; the home lake has a clean shore, its outlet
river leaving from the south end; the spawn is on savanna 1 km from the origin. `continents_map` lists the five
tallest falls of a seed, at their in-game positions. In the stream above that fall the Rivers mod carried a player
southwest at about 3 blocks a second, over the lip and on down the river below, and pushed a boat downstream.
`continents_map --zoom` reports the current: on seed 1's falls about 9 in 10 of the flowing columns are still in
the river six blocks downstream.

`continents_map` (an engine example) draws a tile and zooms on any waterfall, from the same code the game runs:

```
cargo run --release -p horizon-world --example continents_map -- OUT [--seed 1] [--fall K SIZE] [--zoom X Z SIZE]
```
