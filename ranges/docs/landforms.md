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

MEASUREMENTS

## Missed or cut

CUTS
