# Landforms (stage 5)

Stage 5 aims for something worth looking at every 150–250 blocks of travel, and a landmark every 600–800. Each one
sits where the land explains it: a stack off a cliffed headland, a pond on a flat floor, a tor on a ridge, an ice
tongue down a high hollow.

Everything that changes the ground's shape is built inside `World::column()` (`native/continents/landform.rs`, called
from `mod.rs`). The near terrain, the far terrain, the water and the biomes all read `column()`, so they agree. Only
the boulders are an ordinary placed feature, and they don't change the ground. Vanilla blocks only, and no ores.

`RANGES_LANDFORMS=off` turns all of it off. `RANGES_LANDFORMS=-coast,-rock` turns those families off, to measure
what each one costs.

## How it works

### Sites

Sites sit on two grids of the *map* (the warped plane the tile lives in):

- **Common sites:** about 45% of the 128-block cells hold one. Each keeps within 28 blocks of its centre, and its
  centre sits at least that far inside its cell.
- **Landmarks:** almost every 576-block cell offers one, where the land suits. Each keeps within 96 blocks.

Because a site never reaches outside its own cell, a column only asks its own two cells. Each cell's site is chosen
once per thread and cached (`landform::site`). It is read from `World::base_at_map`, the column without landforms:

- the kind comes from what stands there: sea off a cliff, a low inlet head, a flat valley floor, a high hollow, a
  ridge, dry country, the volcanic rock region;
- the ground about it sets the size and the levels.

A site keeps 8 blocks (plus its reach) clear of every stream. Sea sites also keep clear of every mouth. So the
drainage invariants hold: no fins, no water over its banks, mouths open.

### In `column()`

After the strata and before the lip clamp:

1. **Crag roughness** (`landform::crag`, everywhere, never at the streams):
   - ridged steps up to about 4.5 blocks on ground steeper than about 0.3;
   - a fine roughness of about a block everywhere, so open ground isn't left as smooth terraces.

   Both are limited to 40% of the way down to the water below (the same `room` that limits the hummocks).
2. **Dunes** in the dry country: long ridges across a slowly turning wind, up to 3 blocks high.
3. **The two sites' forms** (`landform::shape`), described below.

Still water (ponds, tarns, lakes, hot pools, spring pools) comes back as a level and a bed. It fills only below that
level and keeps `channel = u32::MAX`, so it is never mistaken for a stream.

Its level sits a block under the lowest ground found on three rings that follow the pool's wobbly outline, out to 4
blocks past it. Any sea or stream on those rings rejects the site. The ground just past the outline is also clamped
to at least the level. So the water can't stand over its rim.

Islands in small rivers (`landform::island`) come from a slow noise in the middle of wide, unfalling reaches. They
need no site.

The bank fix (stage 5): where a stream runs above the land beside it (a perched reach, or the upper pool at a fall),
the bank used to be held only on its first column. That left a one-column levee, which is what the streams test
counted as a "ridge". Now the bank is held at the water's level just past its edge, then tapers down at 0.8 blocks per
block over 6 blocks (`HOLD` in mod.rs). The taper is left out at mouths, so the sea's shore stays open.

### Cover and boulders

- `surface::land_cover` asks `landform::cover` first on non-steep ground:
  - tors, erratics, buttes and hoodoos are bare rock;
  - basalt crags have a basalt top;
  - ice tongues are blue ice down the middle and packed ice at the edges, with snow crevasses;
  - scoured ridges are stone and gravel, with snow left in hollows;
  - salt marsh is mud, clay and moss;
  - spring pools are surrounded by mossy, muddy ground.

  New surface rule codes: 19 is magma under hot pools, 20 is basalt, 21 is blue ice.
- **Boulders** are three `minecraft:block_blob` features (`ranges:rock/boulder`, `mossy_boulder` and
  `stone_boulder`), at 3 tries a chunk in the local-modifications step of every Ranges land biome.
  `ecology::Rule::Rock` keeps one where `landform::scatter` says:
  - 90% in a boulder field;
  - 50% about a tor;
  - 25% in an erratic's apron.

  The kind follows the climate: mossy where it's wet, andesite where it's dry or cold, cobble otherwise.

## The families

| Family | Kind | Tier | Where |
|---|---|---|---|
| coast | sea stacks | common, landmark | off cliffed coasts, 10–36 blocks out, as tall as the land behind |
| coast | skerry (+ tombolo) | common | off low coasts; a sand bar to the shore when within 20 blocks |
| coast | salt marsh | common | low flat ground at a sheltered inlet head (cover) |
| water | pond | common | flat valley floors and strandflats, mud or clay bed |
| water | tarn | common | high hollows (it freezes in the cold biomes) |
| water | spring pool | common | at a stream's head: pool, wet ground, gravel |
| water | bench lake | landmark | flat benches walled by the strata |
| water | hot pool | common, rare | the volcanic rock country, magma bed |
| water | river island | (no site) | wide, unfalling small-river reaches |
| rock | tor | common, landmark | ridges: stepped blocky stacks |
| rock | basalt crag | common, landmark | ridges in the volcanic rock country: columns a cell across |
| rock | erratic | common | a lone rock on open ground |
| rock | boulder field | common | open ground (boulders) |
| rock | hoodoos | common | dry country: thin pillars |
| rock | butte | landmark | dry country: sheer walled flat top with a talus skirt |
| rock | dunes, crag roughness | (no site) | dry country; steep ground everywhere |
| cold | ice tongue | common | down high hollows above the snow line (cover) |
| cold | scoured ridge | common | ridges above the snow line (cover) |

## Measurements

Measured off-game: the preview crate's `landforms`, `measure` and `streams` commands, and the headless probes
`tree_probe` and `ground_probe`. Each tile figure covers the middle 80% of tile 0 0. `docs/landforms/map_views.png`
shows one of each kind from above (`ranges-preview landforms SEED --views DIR`).

### Counts per km² of land

| Kind | 20261112 | 42 | 777 | 1 |
|---|---:|---:|---:|---:|
| land, km² | 82 | 81 | 81 | 82 |
| **coast** | 0.39 | 0.54 | 0.66 | 0.44 |
| sea stacks (common + landmark) | 0.06 | 0.14 | 0.11 | 0.12 |
| skerry | 0.32 | 0.36 | 0.42 | 0.29 |
| salt marsh | 0.01 | 0.05 | 0.12 | 0.02 |
| **water** | 2.45 | 3.09 | 3.81 | 2.50 |
| pond | 1.03 | 1.28 | 2.20 | 1.01 |
| spring pool | 1.32 | 1.61 | 1.40 | 1.27 |
| tarn | 0.05 | 0.07 | 0.11 | 0.11 |
| bench lake (landmark) | 0.04 | 0.09 | 0.04 | 0.11 |
| hot pool | 0.01 | 0.04 | 0.06 | 0 |
| **rock** | 23.95 | 24.11 | 23.40 | 25.43 |
| boulder field | 9.28 | 9.77 | 9.20 | 9.87 |
| erratic | 9.65 | 8.80 | 9.25 | 10.06 |
| tor (common + landmark) | 2.75 | 3.21 | 2.73 | 3.72 |
| hoodoos | 1.75 | 1.77 | 1.61 | 1.33 |
| basalt crag (common + landmark) | 0.20 | 0.28 | 0.31 | 0.22 |
| butte (landmark) | 0.32 | 0.28 | 0.31 | 0.24 |
| **cold** | 2.82 | 2.68 | 2.37 | 2.49 |
| ice tongue | 1.57 | 1.16 | 1.30 | 1.31 |
| scoured ridge | 1.25 | 1.53 | 1.08 | 1.18 |
| arches (existing) | 0.11 | 0.18 | 0.10 | 0.12 |
| falls of 6+ blocks | 11.6 | 12.2 | 9.1 | 11.2 |

River islands: 255 river pieces on seed 20261112 hold one.

### Spacing

| Seed | Nearest notable thing, median / p90 | Nearest landmark, arch or fall of 10+, median / p90 |
|---|---|---|
| 20261112 | 74 / 137 | 490 / 1003 |
| 42 | 72 / 137 | 446 / 1226 |
| 777 | 74 / 138 | 526 / 1220 |
| 1 | 71 / 134 | 453 / 968 |

The brief's target is a median under 200 for the nearest notable thing (met). The landmarks fall short of "every
600–800 of travel" in the big cold and dry interiors, which is what the p90 of about 1 km reflects.

### The ground's shape (beside Eulyxian)

| Seed | Slope median | Steeper than 1 | Steeper than 2 | Relief within 256, median / p90 |
|---|---:|---:|---:|---|
| Eulyxian | 0.50 | 20% | – | 95 / 188 |
| 20261112 (stage 4) | 0.00 | 9.5% | 3.2% | 73 / 146 |
| 20261112 | 0.50 | 14.4% | 4.1% | 74 / 147 |
| 42 | 0.50 | 15.3% | 5.5% | 75 / 155 |
| 777 | 0.50 | 19.5% | 6.9% | 68 / 135 |
| 1 | 0.00 | 9.8% | 3.6% | 76 / 141 |

The crag roughness lifts the median to Eulyxian's on three seeds. Seed 1 is flatter, and its median stays at 0. Relief
within 256 is unchanged: the landforms are local.

### Streams and foundation invariants (`ranges-preview streams`, all bank columns)

| Seed | Fins | Land under water (one side) | Raised by lip clamp > 1 | Ridges | Mouths blocked |
|---|---:|---:|---:|---:|---:|
| 20261112 | 0 | 0 | 0 | 194 | 0 of 927 |
| 42 | 0 | 0 | 0 | 181 | 0 of 933 |
| 777 | 0 | 1 | 0 | 176 | 3 of 899 (the closed lagoon) |
| 1 | 0 | 0 | 0 | 153 | 0 of 854 |

Seed 777's blocked mouths and its one land-under-water case are the same with `RANGES_LANDFORMS=off`: the existing
lagoon, not the landforms.

Ridges were 674–853 a tile before stage 5 (the test's count, half these pieces). The test now counts 84.

The bank taper raises 13,495 bank columns (3.3% of all bank columns) by more than a block. `raised`, which the
streams test reads, is still the lip clamp's alone: the taper is a graded bank, not a one-column levee. Read the test's
"0 raised" with that in mind.

All preview tests pass. The column golden is regenerated.

### Plants (ground_probe, 24 squares, seed 20261112)

| | Stage 4 | Stage 5 | Target |
|---|---:|---:|---|
| plant-topped land | 18.3% | 21.2% | 21–25% |
| tall grass | 0.25% | 2.5% | 2–3% |
| dry grasses in savanna and badlands | ~0.6% | 2.4% | ~2% |
| distinct plants per 64-square, p90 | 11 | 14 | ≥ 14 |
| dandelion, poppy, cornflower, oxeye, bluet, orange tulip | 0.01–0.26% | 0.12–0.36% | ~0.1% each |

The other flowers (tulips, allium, blue orchid, peony and so on) are 0.03–0.05%. They grow in few biomes.

The flower bands were the main fault. The band field gathered about its middle, so the flower whose band sat there
(dandelion) took most meadows. The field is now wrapped round several times, and the bands are wider.

### Cost (tree_probe, 1536 decorated chunks, 3x3 generated each)

| | ms a decorated chunk |
|---|---:|
| stage 4, everything on / off | 84.7 / 68.5 (+24%) |
| stage 5, everything on | 73.9 |
| stage 5, landforms off | 70.8 |
| stage 5, everything off | 67.6 (+9%) |

Where the time went (`RANGES_PROF=1`): `column()` was computed about twice per generated column, because the
4096-slot cache thrashed between the density, surface and rule reads. Each tree and plant rule also recomputed the
stand (30 µs).

- The column cache is now 16384 slots: 6.6M column calls became 3.0M.
- The stand is now cached per 4-block cell.
- Landform siting costs 0.16 s over the whole run (about 2700 sites). Shaping costs 0.27 µs a column.
- The crag roughness costs about 0.8 µs a column.

The far terrain reads the same `column()`. It wasn't timed on its own.

## Not verified in game (paused by James)

One in-game round was taken before the pause. It showed the butte (sheer, banded), hoodoos, boulder blobs, a skerry,
a spring pool, a hot pool, a bench lake from near and far, scoured ridges, and the far stacks. It also showed small
rock forms as dirt-sided pillars. The fix for that (cover codes 22 and 23, rock 16 blocks down) passed the preview
tests and a native build, but was **not verified in game (paused by James)**. Also not verified in game:

- river islands;
- the wider hoodoos and basalt columns;
- ice tongues, which were hidden under the snow layer in the one shot taken;
- ponds and tarns, which were hidden by trees and rock in their shots;
- the near sea stacks;
- the far terrain's view of every family.

## Missed or cut

- **Coast:**
  - sea caves and further sea arches: only the existing arches;
  - coves with pocket beaches: the foundation's ragged shore has coves, but nothing new was added;
  - sand spits and bars: only tombolos to skerries;
  - streams meeting a sea cliff still leave a gap rather than falling into the sea;
  - the seed-777 closed lagoon is unchanged.
- **Water:**
  - ox-bows, backwaters and deltas: a delta implementation exists on `claude/ranges-deltas-48310a`, and main's older
    oxbow and delta work was dropped by the foundation rebuild (3e0dd13);
  - plunge pools and cascades: only the existing falls and pools;
  - frozen tarns are just tarns in cold biomes, frozen by vanilla.
- **Rock:**
  - overhangs, alcoves and open caves;
  - notch ravines and slot gorges;
  - natural bridges beyond the existing desert arches;
  - mesas are buttes only;
  - talus aprons are the stage 2 scree plus a butte's skirt.
- **Cold:**
  - ice on shaded stream margins;
  - frozen squares are still 51–93% snow (ground_probe), so the ice tongues and scoured ridges didn't break them up
    enough.
- **Counts and spacing:**
  - landmarks every 450–530 blocks (median) but about 1 km at p90;
  - boulder fields and erratics make up most of the common sites;
  - seed 1's slope median stays at 0.
