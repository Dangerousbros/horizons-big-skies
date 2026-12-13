# Landforms (stages 5 and 6)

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
| coast | sea cave (stage 6) | (in the column) | at the waterline of cliffed headlands |
| coast | cove (stage 6) | (no site) | where the shore's raggedness bites inland: a pocket beach between headlands |
| coast | sand spit (stage 6) | common | low coasts across an inlet's mouth |
| coast | river fan (stage 6) | common | at small rivers' mouths |
| coast | tidal inlet (stage 6) | (no site) | every mouth's channel cut on to the sea |
| water | ox-bow (stage 6) | common | flat floors beside rivers 6+ blocks wide |
| water | cascade, plunge pool (stage 6) | (no site) | falls of 12+ / 8+ blocks |
| rock | alcove, shallow cave (stage 6) | (in the column) | at the foot of the strata's walls |
| rock | slot gorge (stage 6) | (no site) | small streams in layered country |
| rock | natural bridge (stage 6) | landmark (arch) | over streams in sheer-walled gorges |
| rock | mesa (stage 6) | landmark | dry country |
| rock | outcrop (stage 6) | common | open ground |
| cold | ice tongue landmark (stage 6) | landmark | in the snows |

## Stage 6: the gaps closed

Stage 6 adds the forms stage 5 missed (sections above, and **Missed or cut** below), breaks up the frozen country,
rebalances the common sites and brings the landmarks closer.

### Undercuts: a hollow in the column

`column()` is a heightfield, so it can't hold rock over air. The choices were:

- a 3D carve field sampled from sites in the tile;
- a second heightfield;
- carrying the undercut in the column itself.

The last was chosen. Each `Column` now has a `hollow: [floor, roof]` (`carve.rs`), worked out from the column's own
map point like everything else in `column()`. Near terrain, far terrain, biomes and the tests therefore agree on it
without any new cache.

`terrain.rs` cuts the hollow in the 3D density through the existing `opening` field, the same `min` that cuts the
arches' holes. The column keeps its ground as the roof's top, so trees, plants and the far terrain read the heightfield
as before. The far terrain doesn't draw the undercut: it's a near-range form.

- **Alcoves and shallow caves.** These sit at the foot of the strata's walls. `tile::strata_wall` now also returns the
  wall a point lies on: how far up its riser, the height of its foot, the riser's rise, and the wall's height.
  - The floor is level with the bench below the wall. The roof is 4–8 blocks up, sloping down toward the back, and
    the alcove is 3–9 blocks deep.
  - Alcoves come in stretches along about 40% of a wall's length, from a 56-block noise. The deepest stretches are
    shallow caves.
  - An alcove is cut only where the ground follows the wall's own face (within 4 blocks), with at least 3 blocks of
    rock over the roof.
  - In front of an alcove, and on any knoll at the wall's foot, the face is cut back to the floor so the alcove opens.
  - The hollows follow the beds because they are measured from each wall's foot.
- **Sea caves.** These are the same mechanism at the waterline of a cliffed headland. The floor is at y 61, so the
  sea runs in. They are 6–16 blocks deep and 5–9 high, wherever a slow noise allows (about half the cliffed coast).

### Rock

- **Natural bridges** are a third arch kind (`arch.rs`, `Kind::Bridge`). Where a cell holds no sea or desert arch,
  candidates are walked onto the nearest stream. A bridge stands only where:
  - the stream lies in a sheer-walled gorge: each wall at least 60% of its height within 3 blocks of the span's foot,
    and at least 10 blocks over the water;
  - the gorge is 3.5 to 13 blocks wide;
  - the stream runs on under the span.

  The springing line is 3 blocks over the water. The crown fits under the lower wall top, and the walls themselves are
  the bridge's legs.
- **Slot gorges** are made in `column_map`. In layered country, stretches of small streams (half width ≤ 3, level
  over 75, not at a fall's pool or step) have their valley cones raised 6–16 blocks from a block or two past the water's
  edge. The sides there stand sheer, and the raise fades out 12–30 blocks out, so the cone never turns back down. The
  stretches come from a 420-block noise.
- **Mesas** are a dry-country landmark, half the dry landmarks.
  - They are 42–72 blocks across, 18–34 high, in two or three tiers each set back from the one below, with a talus
    skirt.
  - A stream through a mesa runs in a ravine: the rise fades to nothing within 1.5–7 blocks of the water.
  - Their sides are clad in rock like the buttes; the top keeps its country's own ground (sand, grass or
    terracotta), so a mesa reads as a table, not a blob of stone.
- **Outcrops** are a new common kind: a low tor-like slab of the rock (basalt in the volcanic country) on open ground.

### Coast

- **Coves.** The sea cliffs drop away where the shore's raggedness bites inland, leaving a pocket beach at the cove's
  head between cliffed headlands.
- **Sand spits.** These grow on low coasts across an inlet's mouth. A spit runs from one shore 55–75% of the way to the
  other and curves to a hook. It is a ridge of sand a block or so over the sea, narrowing to its tip. It is never laid
  within 24 blocks of a stream's water, so it never closes a mouth.
- **River fans.** Lobes of sand and gravel spread seaward from a small river's mouth, just over and just under the
  water. The river's own line out to sea is kept open.
- **Tidal inlets.** A mouth's channel is cut on to y 61 for 48 blocks past its last piece, through any bar across it.
  This opened seed 777's closed lagoon. Any other barrier lagoon at a mouth opens the same way. A lagoon with no stream
  is a lake.

### Water

- **Stepped cascades.** About half the falls of 12+ blocks come down in three steps over the last two stretches above
  the wall (`tile.rs`). The stream cuts a notch back into the bench above.
- **Plunge pools.** A fall of 8+ blocks now has a pool four pieces long, widened by a block for each 6 blocks of drop
  (up to 3).
- **Ox-bows.** A crescent of still water on the flat floor 20–44 blocks from a river at least 6 blocks wide. Its
  horns taper, its rim is held over its level, and it has a mud or clay bed and wet ground about it.

### Cold

`surface.rs` `snowfield` now blows exposed ground bare and keeps the snow in shelter:

- **Exposed ground goes bare:** gravel, stone, coarse dirt and packed ice, with a few drift lines of snow. This is
  where the ground's convexity, the patch noise and a windward (west-facing) slope add up past a threshold.
- **Hollows and lee slopes keep their snow.**
- **Rock bands** show through on steep ground (slope over 0.45) in 5-block bands that follow the height.
- **The thaw** (`ground/thaw`) now also clears vanilla's snow layer off coarse dirt and packed ice, and samples 768 columns a chunk rather than 192.
- **Ice tongues** were already blue ice down the middle and packed ice at the edges. A landmark ice tongue (45–80
  blocks long) now stands in the snows where no other landmark does.

### Commons and landmarks

**Commons.** Erratics and boulder fields were most of the common sites. Open ground now splits among:

| Kind | Share of open-ground draws |
|---|---|
| Outcrops | 13% |
| Erratics | 12% |
| Boulder fields | 12% |
| Nothing | the rest |

Other changes:
- Tors stand on lower ridges (over 2 blocks rather than 3).
- Ponds take floors up to slope 0.1 and shallower hollows.

**Landmarks.**
- Cells try 18 candidate points rather than 10, and hold a landmark at 97% chance rather than 95%.
- Buttes and mesas take dry ground up to slope 0.25.
- In the snows, a great ice tongue.
- From the tenth try on, where nothing else stands, a great tor on any knoll.

### Shape

- Strata beds are thicker, 22–54 blocks (were 20–46), so walls are taller.
- **Uplift.** Ground more than 20 blocks over the sea is raised a further 0.3 block per block above that
  (`UPLIFT`), so the uplands stand higher over the lowlands without lifting the coast or the cold lowland.
- **Valley sides up to the land (`SIDE`, after the playtest of e2773ec).** A channel's cone reaches 60 blocks
  (`tile::REACH`) and fades out over its last 10 (`tile::reach_fade`, 400 blocks over 10). In the uplifted high
  country a deep valley's cone still stood up to 100 blocks under the land there, so the fade cut the rest as a wall
  up to 8–30 blocks a block steep. The game's 4-block density lattice draws a face that steep as 1-block pillars,
  each its own height, running the full height of the cliff: the "vertical jaggedness" James saw at 286 221 −1868.
  - Now, where the land stands over the cones (`land`: the map lifted as `natural` is), the ground rises to it from
    the lowest cone. The rise starts as far in as needed to average 1.6 blocks a block (`SIDE`), at least 4 and
    at most 36 blocks before the fade. It is keyed to the distance to the nearest channel of all, so ground nearer a
    channel than that is as it was. A first try ramped each channel's own cone, and filled broad valleys between two
    streams by up to 90 blocks.
  - Only raises, never lowers; nothing within 14 blocks of a channel moves. `RANGES_LANDFORMS=-sides` turns it off.
  - Seed 20261112, 2000 × 2000 blocks: in the glacier country about (0, −2000), 3.6% of columns raised (1.9% by more
    than 20); in the three other regions checked, under 0.1%.
  - Lattice steps steeper than 5 blocks a block (a pillar face) around (0, −2000): 2,344 → 804, the steepest 27.5 → 8.5.
    At James's cliff (345 −1870, r 64): 54 → 10, steepest 19 → 6.5. The rest are strata risers and other faces, as
    steep as elsewhere in the world (6.8–8.8 at worst).
  - Engine proof (stage build of the fix): features_probe 24/24; server tick at 345 −1870, 0 ticks over 50 ms (max
    3.4 ms). Scene renders, before (`RANGES_LANDFORMS=-sides`) and after, in ranges-playtest-5\feedback as
    `44before-glacier-cliff-*` and `44after-glacier-cliff-*` (james 340 −1862, 672 680 −1744, 136 136 −1444).
    The full-height fluted walls are gone. Shorter fluted faces remain, a strata riser low on James's cliff and the
    lower face at 672: their map steps are 6–8 blocks a block, as steep as other faces in the world.
- Knolls in high country move the ground up to 22 blocks (was 16); the 14-block hummocks are 3.5–5.5 (were 2.5–5).
  Each now takes its own share of the room down to the channel (hummocks 0.75, knolls 0.5 of `DETAIL_DOWN`), not one
  share of their sum: the knolls' bigger reach had been flattening the small hummocks on low ground, which held seed
  1's slope median at 0. Within about 10 blocks of a channel the hummocks fade back to stage 5's size.
- The crag roughness on steep ground is stronger and coarser (`ROUGH` 1.25 at 12 blocks, was 0.9 at 10).
- A perched stream's bank hold is now level for 2.5 blocks past the water's edge before it tapers
  (`HOLD_FLAT`). Where a valley beside fell away fast, the taper had let the land within 4 blocks of the water stand
  under it.
- The relief rise also raised the drainage's ridge count (the test's limit holds), and the slot gorges add their own
  steep sides.

### Fixes found on the way

- A pond on low coastal ground (map height just under the sea's, the land raised over it) had its bowl cut but no
  water laid. The water now stands wherever the ground is over 63.5, as well as over the sea's map height.
- Where two still waters' sites overlap, a later bowl could cut through an earlier one's rim. Each rim is now
  re-held after all the sites are built, and the higher water stands.
- A hollow whose roof the summits' soft cap or a tile edge's blend brought under 3 blocks is not cut.

### Variety audit (contact sheets)

`ranges-preview audit SEED X Z SIZE STEP OUT.bin` dumps a square's ground, water, cover, biome and grove;
`tools/audit.py` lays them out as relief / cover / biome+grove panels beside an Eulyxian 1 km crop. Eighteen 1 km
squares on seeds 20261112 and 42 (meadow, badlands, snowfield, alpine, coast, jungle, taiga, old growth, volcanic,
mesa, hoodoos, lake, pond, tor, ice and dry country) were read for repetition. Found and fixed:

- **Dunes** were straight stripes at one spacing across whole squares. The wind's direction now wanders more, the
  spacing varies 18–27 blocks, the crests are warped at two scales, and dunes come in fields with bare ground between.
- **Strata walls** on gentle ground drew long straight lines (the planar dip). A 150-block warp now bends them.
- **Groves** had one size everywhere, which read as even leopard-spotting. A 700-block field now sets each region's
  grove size, from small copses to broad woods.
- **Mesa tops** were solid rock blobs (see above).

Seen and left:

- The ground cover's patch noise has one scale (period 14) everywhere. Changing it moves the measured ground shares,
  so it was left.
- In the alpine country the biomes follow the height tiers in bands. That is the palette's design (zone by height).

### Trees

- Secondary woods mix into fewer groves (`SECONDARY` 0.07–0.13, was 0.12–0.2), but more where the stand is old
  (`MIXED_OLD`), so the mix leans to one species per square with mixed old woods.
- Spruce's mature, tall pine and giant forms are 0.55 of their old height (`SPRUCE_TALL`), so the median comes down.
- Acacia's giants are 3× as likely (`ACACIA_GIANT`), for its tall tail.

## Measurements (stage 5)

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

## Measurements (stage 6)

`docs/status.md` holds every stage 6 figure, on four seeds, beside Eulyxian and the targets. In brief:
- **Shape:** slope median 0.50 on all four seeds. Steeper than 1 is 17.8–23.6% on three, but 12.7% on seed 1.
  Relief medians are 80–92.
- **Streams:** 0 land under water, 0 fins, 0 mouths blocked (seed 777's lagoon is open).
- **Snow:** frozen squares are at most 44% snow.
- **Spacing:** nearest landmark p90 is 439–537.
- **Cost:** +9 to +17% over the foundation.
- **Vanilla:** worlds are unchanged (24 of 24 chunks).
- **Tests:** all preview tests pass, and the column golden is regenerated.

## Terrain pass after playtest 5

`status.md` has the before and after figures. What changed for the landforms:
- **Sea cliffs** stand on twice the coast (`CLIFFED` −0.3..0, from −0.12..0.18): 6–10% of the coast's edge is a
  plunging cliff, from 0.1%. A cliff comes down to the land behind 14–40 blocks in from the waterline, so a low coast
  is not walled off.
- **Shore kinds** (`shore_kind`, a noise over 700 blocks): sand beaches, shingle (gravel with sand patches), boulder
  shores (cobblestone, mossy where it's wet, bare rock and shingle, with rocks up to 2.5 high on the beach and in the
  shallows), low rocky shores (bare rock, shingle in the hollows), and sand in the coves of a cliffed coast.
- **Hanging mouths:** a stream at most 1.6 half wide reaching a strongly cliffed coast holds its level 24 blocks back
  out to the coast and falls into the sea (6–7 blocks).
- **Spits:** where a spit site finds no far shore, 40% of the time a free spit 30–50 blocks long runs out with a
  strong hook (its own hashed draws: every other site stays where it was).
- **Summits and benches:** the strata fade over the high summits in half the country, and benches keep 30–60% of their
  bed's rise, so fewer mountains are mesas (flat-topped summits 21–36% of summits, from 31–44%).
- **Floodplains** beside the larger lowland rivers in some regions: broad flats between the valley walls.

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
  - sand spits and bars: tombolos to skerries, spits across inlets and (after playtest 5) free hooked spits off
    open low shores, 6–8 a tile;
  - streams meeting a sea cliff: the small ones fall into the sea since the terrain pass (5–14 a tile); larger ones
    still cut down to the sea;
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
