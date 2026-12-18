# Ranges on Java: hand-over

Branch `claude/java-ranges` (from `claude/java-port`). Minecraft 26.4, Fabric Loader 0.20.1, Fabric API 0.169.4+26.4,
JDK 25. Everything is in `java/ranges/`, except the shared changes listed under "Shared files".

## 1. What is ported

All of the released Rust Ranges (`ranges/native`) now runs in Java:

- **The map** (`horizons.ranges.map`, about 24,000 Rust lines): the tiles, climate, isles, the full `column()` with
  landforms, peaks and volcanoes, undercuts and arches, surface, ecology, plants, trees and species, the small-scale
  detail (boulders, glaciers, summits, scree, forest floors, river bars and jams, shores), geothermal ground, both
  cave tiers (upper: halls, karst, sea caves, ice, desert, tubes; deep: regions, caverns, rivers, pools, slag) and the
  senses.
- **The generator** (`horizons.ranges.mc`): `RangesChunkGenerator` wraps vanilla's noise generator (26.4 makes it
  final) and adds Ranges' own parts:
  - the map as density functions (`ranges:continents`) and surface fields (`ranges:field`);
  - Ranges' biomes as real Java biomes, at their temperature codes in `RangesBiomeSource`;
  - the water fill, the crater lava and the caves, run after vanilla's terrain;
  - the trees, plants, detail, caves and geothermal ground as features, gated by `BiomeFilterMixin`;
  - structures re-sited onto the land (the sites work: `Sites`, `StructureSites`);
  - sniffers in the deep lush regions.
- **The game around it:**
  - the join payload (Q3);
  - `/ranges` commands;
  - "Ranges" listed in Create World and selected by default, with `default-world-type=vanilla` to keep vanilla's
    Default (Q12);
  - the rivers' current carrying boats and swimmers;
  - rivers drawn running (Q6);
  - Distant Horizons' far terrain drawn from the map (Q8), run with the DH mod in a client game test.
- **The API** (`horizons.ranges.api`): `MapRanges` answers Big Skies and Wilds on a Ranges world, from a reader thread
  that only reads tiles already built. One contract change: `Flow.at` now rounds half away from zero, as Rust's does.
- **Frozen data (Q4):** the tree and plant tables are in `src/main/resources/ranges/tables` (`TABLES.md` says how to
  regenerate them). The worldgen JSON is under `src/main/resources/data`; `gradlew :ranges:dataGen` writes the
  generated part, and `mapCheck` fails if the two drift.

## 2. Parity with Rust

`gradlew -p java :ranges:mapCheck` compares the Java with goldens written by the Rust code. Each area has a probe
crate in `java/ranges/rust-probe/<area>` with a README that gives its regeneration command.

All checks pass on the merged branch (`mapCheck: PASS`). Seed 20261112 unless said:

| Check | What it compares | Result |
|---|---|---|
| tiles | the nine golden tiles (seeds 20261112, 42, -7) | 9/9 match |
| columns | Rust's `column_golden`, the full column with landforms | `4999d95b361a2ea8` matches |
| landforms | 268 sites, 1,340 site columns, 113 hollows, 525 peak lines, 67 arch lines, 409 world-helper lines | all match |
| ecology (7 checks) | tables, 95 species x plans, 4,533 surface lines, 2,809 stands, 15,376 cover and 1,361 field lines, 4,660 allow lines, 468 landmarks, 2,596 columns | all match; 8 f32 values within 4 ulp (the Windows C runtime's `sinf`, documented) |
| detail | 34 chunks' plans (glaciers, summits, scree, forest, rivers, jams, pools, shores, boulders, geothermal, a cave mouth, dunes); 11 grids | 34/34 and 11/11; glacier ice quantised to 1/1024 (documented). An extra sweep of 3,252 chunks found no difference |
| geothermal | 9 sites and 3 lone springs, their blocks, places and 45 vents; sound invariants | exact, but one double 8 ulp off (`atan2`, documented) |
| senses | the arithmetic on 8,248 Rust columns; the reader end to end | exact |
| caves, upper | 7 cases (tube, karst, sea, hall, cavern, desert, oasis), 53 chunks, both tiers on | 439/439 lines |
| caves, deep | 64 regions, 64 sites, 37 chunks (settled and unsettled), 181 points | all exact |
| sites | structure re-siting choices; vanilla's untouched | pass |
| dataGen | the 114 generated data files against a fresh run | 0 differ |

Two kinds of floating-point difference come from Rust using the Windows C runtime's maths, which does not always
round correctly. `RustTrig` gives the two ring angles where Rust's `sin` differs from Java's; elsewhere the checks
allow the documented ulps. Upper caves: Rust's own settle order is not stable (a hash map), so that check hashes
what a fill leaves, not the order of its calls.

## 3. Performance

Measured on this machine (16 threads), seed 20261112. Rust figures come from the probes' own timers on the same
machine.

| What | Java | Rust |
|---|---|---|
| A map tile (built once, then shared) | 1.2 to 1.5 s warm, 2.7 s the first in a JVM | 2.6 to 2.9 s (this machine, under the same load) |
| Detail plan, warm | 25 to 38 ms a chunk | 33 to 35 ms a chunk |
| Upper caves fill, warm (tube, karst, sea, hall, cavern, desert, oasis) | 2.2, 14.8, 0.2, 0.7, 4.5, 6.5, 9.7 ms a chunk | 2.1 to 2.4, 2.4 to 4.5, 0.4 to 0.8, 1.0 to 1.2, 5.8 to 6.8, 6.0 to 6.9, 4.4 to 4.9 |
| Deep caves fill, settled | 4.0 ms cold, 2.1 to 2.3 ms warm a chunk | 2.8 cold, 5.5 warm |
| Geothermal | 1.0 ms a chunk over a site, 0.012 elsewhere | (not timed) |
| Server start (`Done`), with the 12 tiles round spawn built at start on Ranges' pool | 18 to 31 s (31 s when other sessions loaded the machine) | |

**The server tick (`serverTick`).** A ticking area of radius 6 moves east one chunk every 10 ticks (32 blocks a
second, a fast flight) through new land. Ranges is told where it goes as it would be for a player, so the next map
tile is built on Ranges' own pool while ticks are timed. The same test runs on a vanilla world with no pack, same
seed and speed, started 640 blocks west of vanilla's nearest trial chamber, as the baseline (`runTickVanilla`).

- **The pass rule** (the orchestrator's decision, 2026-12-16). A sampler records the server thread's stack 30 ms into
  every slow tick. A tick over 50 ms fails unless its stack is vanilla's trial-chamber wait: a trial chamber's vault
  or trial spawner, at the leading edge of the ticking area, calls `setChanged`, which reads the block beside it
  (`Level.updateNeighbourForOutputSignal`). In 26.4 the guard `hasChunkAt` answers by ticket level, so the read makes
  the server thread wait while that chunk finishes generating. Those waits are reported beside vanilla's, not
  failed. Any tick with the pack's code on its stack, or any other stack, fails. Ranges does not change when vaults or
  spawners make chunks generate (no mixin).
- **Results** (quiet machine, after the speed-ups below):

| Run | Trial-chamber waits (count, longest, mean) | Other ticks over 50 ms | Mean tick |
|---|---|---|---|
| Ranges, before the column cache | 4, 179 ms, 150 ms | 0 | 2.5 ms |
| Ranges, with the column cache (three runs) | 3 to 4, 90 to 216 ms, 78 to 153 ms | 0 | 2.3 to 3.7 ms |
| Ranges, the final `test.ps1` (with `claude/java-port` merged) | 4, 142 ms, 102 ms | 0 | 2.5 ms |
| Vanilla, no pack | 5 to 6, 78 to 142 ms, 62 to 96 ms (109 ms, 79 ms in the final run) | 0 | 2.9 to 3.8 ms |

  Ranges has fewer waits than vanilla. Each is now 1.2 to 1.6 times vanilla's (2.2 to 3.2 times before the column
  cache), and no tick reaches 220 ms. A collector pause inside a trial chamber's wait fails the tick only when the
  pause is what took it past 50 ms.
- A "trial" start cannot compare like for like in a Ranges world: `findNearestMapStructure` gives vanilla's place,
  and Ranges re-sites structures.
- **Speed-ups made for it** (all bit-exact, `mapCheck` PASS after each):
  - **Map tile:** the flood pops a presorted stream instead of a radix queue; the erosion factor, channel passes,
    channel runs, `Ops.distance` and `Climate.spreadToSea` run by rows in parallel. 2.8 to 5.3 s became 1.2 to 1.5 s.
  - **Deep caves:** cached dark tops, settle arrays, lattice lookups and cheaper distance tests. 9 to 11 ms a chunk
    became 2.1 to 4.0 ms.
  - **A shared column cache.** Each chunk's stages (density, surface rule, fill, biomes, features) run on different
    worker threads, so a column was built 2.5 times on average. Each `World` now keeps a second-level table behind
    the per-thread cache: 64 x 64 = 4,096 chunk slots (slot `cx & 63, cz & 63`), each with 256 columns published once
    with no locks. **Its size is fixed: at most 4,096 chunks, 1,048,576 columns, about 130 MB per world at most**, and
    it never grows past that, however long the flight. A thread that only reads (the senses) keeps the old path. Columns
    built per run fell from 2.86 M to 1.33 M, and the workers' share in column reads from 18% to 10%.
  - Earlier: the tile-ahead pool's tile index, a start edge whose tile is unbuilt, `TileAhead.ahead` for movers that
    are not players, and memoised 2D surface fields (slope and cover).

**Distant Horizons (Q8).** The client game test (`gradlew :ranges:runClientGameTest`, source set `gametest`) runs
the real DH mod 3.4.1 for 26.4 (test runtime only, never a dependency or bundled) with Sodium. It makes a Ranges world
(seed 20261112), checks Ranges' far generator registered, flies to (-192, 230, -4600) looking south over the coast
toward the mountains 3,000 blocks off, sets DH's distance to 256 chunks and waits until DH stops asking for data, then
30 s more. It measures 15 s of frames and server ticks, shoots `renders/dh-on.png` at noon, turns DH's rendering off
and does the same (`dh-off.png`).

| | Frames | Server tick |
|---|---|---|
| DH on, while it generates | 312 fps (slowest second 99 fps) | mean 4.0 ms, max 239 ms, 1 tick of 300 over 50 ms |
| DH on, settled | 30 fps (the game's cap for a window not in focus) | mean 2.1 ms, max 4.2 ms |
| DH off | 30 fps (the same cap) | mean 2.2 ms, max 3.3 ms |

- **Build time and cost.** DH settled 361 s after it was turned on. Ranges' generator made 7,978 data sources of
  64 x 64 columns (7,677 at one block a column, 301 coarser): 72 ms each, 571 s of generator time in all, on DH's own
  threads.
- The far terrain meets the near terrain with no seam, and the coast, the open sea and the snowy ranges run to the
  horizon. 71.5% of the pixels differ between the two shots.
- **Fixed by the test:**
  - **Far land missing past about 380 blocks** (found by Big Skies). The generator returned API chunks. DH 3.4.1
    stores an API chunk's data at block detail but never marks it to be merged into the coarser levels it draws far
    away: its database held block-level data 9 km wide and almost nothing coarser. The generator now returns DH data
    sources (`API_DATA_SOURCES`, `generateLod`), which DH marks both ways, at any detail from 1 to 512 blocks a
    column: one map read a column at the column's middle.
  - **The open sea** is drawn to sea level (vanilla's aquifers fill it in the game's chunks; the map holds only
    rivers, lakes and the shallow sea).
  - **Heights:** a data source's heights are relative to the level's bottom. (API chunks wanted absolute heights,
    whatever the API's comment said.)
- The slow tick falls while DH builds; once DH has settled it costs nothing either way.

## 4. Renders

Seed 20261112, the same five places as the Rust renders, in `java/ranges/renders/` (`rust-*.png` beside
`java-*.png`):

- Java's are drawn from the blocks of a real server (`gradlew :ranges:runRender`). Rust's come from
  `ranges-preview`, which shades the map's height. So the two styles differ, and comparing pixels says nothing.
- **Coast** (-192, -4416), **river mouth** (4249, 1511), **mountain range** (289, -1317) and **volcanic island**
  (5610, 1072): the same coastline and bay, the same river and its mouth, the same island with its crater and the
  atoll ring to the south-east, and the same valleys and rivers among the high ground.
- **Cave** (-1466, 58, -806): `java-cave.png` is `ranges-preview inside dump` of the server's blocks, from Rust's own
  eye (-1465.5, 56.6, -809.5). The same pillars stand in the same places.
- **Block by block.** The caves-upper probe's new `box` command writes Rust's map volume for the same box, and the
  comparison puts the two in step: at no offset, and below y 80 fewer than 1,000 cells are open in Rust but solid in
  Java.
- **What the Java render adds:** vanilla's noise caves (cheese, spaghetti, noodle). Ranges keeps them under its
  cover depth in Rust too (`terrain.rs`), but Rust's `inside` view draws only the map's upper tier, so they are
  absent there. Also the deep tier, and the surface's trees and blocks.

## 5. Shared files changed

- **`java/pack-tests` `TickCheck`** (all changes said in their commits):
  - It starts 6,800 blocks west of the first map-tile edge whose tile is not built yet (`pack_tests.lead`), so
    the tile beyond is asked for and built while ticks are timed.
  - It tells Ranges where its area moves by reflection (`TileAhead.ahead`), as a player would be. It counts tiles
    from the warm-up's end, and fails if none was built.
  - Each slow tick is listed with the collectors' pause time in it.
  - `PACK_TESTS_STACKS=1` prints the server thread's stack, and the busy threads', in each tick past 30 ms.
  - `pack_tests.start=spawn` keeps the old start.
  - The pass rule above: a sampler is always on, slow ticks are sorted into the pack's code, a trial chamber's wait
    or other, and only the first and the last fail. `pack_tests.start=trial` starts 640 blocks west of the nearest
    trial chamber.
- **`java/pack-tests/build.gradle`:** a run `runTickVanilla` (no pack, `run/tick-vanilla`, the same test from the trial
  start). `serverTick` runs both, prints both, and compares their trial-chamber waits. `-PtickStart` passes the start.
- **`java/ranges/build.gradle`:** a `gametest` source set for the DH client test. The DH mod is `gametestRuntimeOnly`
  only, and the Ranges mod still runs without DH.
- **`docs/java-port.md`:** only the Ranges rows of section 4.1 and Q8.

## 6. Gaps

- **Trial-chamber waits** remain, as in vanilla (section 3): fewer than vanilla's, each up to 1.6 times as long.
- **Speed.** The first tile in a JVM takes about 2.7 s (JIT warm-up). The cold deep-cave fill is 4.0 ms a chunk
  against Rust's 2.8. Both run off the server thread.
- **Collector pauses.** The column cache keeps up to about 130 MB of columns alive. On a loaded machine, some
  `serverTick` runs, both before and after it, saw one to three collector pauses of 40 to 140 ms, failed as
  "other". The final quiet run had none.
- **`/ranges river`** now takes 26.4's own position arguments (`/ranges river`, `<x y z>` or `<x z>` as a column):
  26.4 refuses Brigadier's bare integers.
- **A dedicated server's default level type is unchanged.** Q12's default applies to Create World only.
- **API contract:** `Flow.at` rounds half away from zero, as Rust does. The Big Skies and Wilds sessions read it.
- **Unchecked directly:**
  - `TileGen` does not honour Rust's troughs environment switch (the default is ported);
  - `Arch.sites` is checked only through the columns and the landforms checks;
  - the deep tier's pours are never used.
- **Housekeeping:** the landforms agent's Gradle 9.8.2 download sits unused in the default user Gradle home
  (`~/.gradle/wrapper/dists`) and can be deleted.

## 7. RC1 playtest faults (2026-12-17)

James's world: seed 249553791840570277. The seed is in `data/minecraft/world_gen_settings.dat`; `level.dat` holds a
different number. Each fault was compared with Rust at that seed.

1. **Speckled surface on hills near a "village"** (a pillager outpost at 1088, -944; ground at y 147 to 156, in old
   growth spruce taiga). **Not a port fault.** It is Ranges' own shattered-summits rubble (`summits.rs`,
   `Summits`): a flattish top 60 or more blocks over the sea becomes gravel, rock and weathered rock with frost-split
   blocks and snow patches.
   - **Detail plan:** the Rust detail probe and Java agree on 100 chunks out of 100.
   - **Horizon's own generator** (`scene_probe`, fdc87ae) builds the same 160 x 160 square:
     - 90% of the columns have the same top block at the same height;
     - the block counts are within 3%: snow block 4,507 against 4,470, deepslate 3,287 against 3,203, gravel 2,849
       against 2,797.
   - Changing the look was a design question. Java has since changed it on its own (see "Where Java now differs
     from Horizon").
2. **Desert and oasis caves** (1751 60 4950). **Not a port fault.** Java's blocks match Rust's map in a 192 x 128 x 192
   box:
   - every space Rust leaves open is open in Java (41,313 blocks);
   - the oasis pool, palms and banks are the same.
   - James stood in a vanilla noise cave that breaks into the gallery. At 1751 60 4950 Rust's map is solid stone.
   - The upper tier never closes vanilla's caves, on Horizon too (`terrain.rs`, `caves-upper.md` 0d). So vanilla
     caves keep their stone walls where they meet a desert cave.
   - **Open question:** the vanilla caves open 26 to 32% of the rock 16 to 39 blocks deep in this desert box, against
     10 to 14% in a Horizon save of another seed. Java's cave settings are a straight copy of Rust's, so this is
     likely regional, but no Horizon save has a desert-caves area to confirm it.
3. **`/locate biome` missed mushroom caves and stalled the server for 9 to 18 s.** Fixed.
   - **Why it missed them:** vanilla samples each column only at heights 64 blocks apart, starting from the
     player's height. Ranges' cave biomes are bands a few tens of blocks tall. From y 60 the samples (60, -4) never
     reach the deep regions, which run up to y -8.
   - **Why it stalled:** every sample ran the full cave bands on the server thread, mostly `Desert.near`.
   - **The fix:** `RangesBiomeSource.findClosestBiome3d` handles searches for the biomes the cave bands choose. It
     walks vanilla's spiral, reads each column's bands, and probes inside the band nearest the player's height, then
     confirms with the resolver. `Biome.bandsOf` computes only the kinds asked for, and `Desert.mayHold` is an exact
     cheap test. Real chunks are bit-identical.
   - **After:** mushroom, crystal and copper caves are found in under 0.6 s where they were not found before. Desert
     caves take 1.3 s instead of 8.9 s, and oasis caves 0.03 to 1.9 s instead of 15 to 16 s. A search that finds
     nothing at all can still take up to 8 s, building map tiles over the search area.
4. **Underground rivers rare.** **Not a port fault.** Java's deep-tier river sites match Rust's exactly: at James's
   seed, 25 rivers in the same 9.2 x 9.2 km square, about 0.3 per km² (much of it is sea). In James's
   roughly 16 km² explored, 5 river sites reach his chunks and all 5 are built with their water. They are deep
   (water at y -17 to -42) and sealed, and only reachable where a vanilla cave breaks into the tunnel (3 to 7% of its
   columns).
5. **The "unbuilt map tile 0 0" warning at world creation.** It was harmless:
   - vanilla's spawn finder samples the density round 0 0 while the level is made, before any chunk, so the home
     tile is built there (about 5 s of the start);
   - the warning now fires only once the server has started.
6. **Frame rate while flying over new land.**
   - **Fixed:** the tile build's parallel rows ran at normal priority, competing with the render thread. They now run
     at the tile-ahead thread's low priority.
   - **Not measured:** the frame rate itself was not measured in game.

## 8. Where Java now differs from Horizon

- **Vanilla's caves inside every special cave region are part of the region** (`map/caves/Restyle.java`,
  `deep/Region.face`; James's RC1 note at 1751 60 4950, "sandstone ledges inside a grey vanilla cave").
  - **Why the cave there was so big:** not a fault of ours. With Ranges' caves switched off (`-PrenderCaves=off`)
    vanilla's caves alone open 28% of the rock 16 to 39 blocks under the ground in the 192 x 192 box round his spot,
    against 3 to 10% in seven other boxes at his seed (a second desert, badlands, karst, two plains, a crystal and a
    mushroom region). It is one of vanilla's giant cheese caves, about 150 blocks across at y 48 to 64. Ranges' own
    caves add only 2 points there, and none of our density changes (cover, throat, noodle floor, calm) can open rock.
  - **Thinned:** inside the desert caves' and the karst's country (their provinces, blended over the edge), the
    map's new density field `thin` raises vanilla's big caves' density by up to 0.3 (DataGen adds it to the cheese
    sum; it fades out over the tier line, y 8 to -8, so the deep regions keep their widened caves). Spaghetti and
    noodle tunnels and the carvers are left as the ways between. Openness 16 to 39 under the ground: James's box 30.5%
    -> 10.2%, the second desert 11.0% -> 7.3%, badlands 6.4% -> 5.9%, karst 3.6% -> 3.2%; the boxes outside the
    provinces are unchanged.
  - **Restyled:** at the caves' decoration, the bare rock round vanilla's cave air or water (stone, deepslate, tuff,
    granite, diorite, andesite, dirt and gravel; never ore or any other block) takes the desert caves' palette from
    the ground's top 5 blocks down to the tier line: banded sandstone on walls and roofs, sand on floors (sandstone
    where nothing would hold the sand up), and under badlands red sandstone, the terracotta bands and red sand. It
    thins out in broad patches across the province's edge. In James's box the cave faces went from 17% sandstone or
    sand to 88% (the rest: ore, the surface's band, the province's edge).
  - **Renders** (`java/ranges/renders/rc1-desert-*`, `ranges-preview inside dump` of real server blocks with
    torches added on the floors): `caves` is James's view south (the after is from 8 blocks south, his spot is
    now rock); `gallery` is the same eye (1717 60 4920, facing west) before and after; `oasis` is a slice through the
    oasis's pool (x-y plane at z 4980; black air, grey stone, tan sandstone and sand, orange the badlands' bands).
  - **Every other region too.** Measured on real server blocks at his seed (a 192 x 192 box inside each, counting
    only the region's own heights and only faces under a roof): the share of vanilla-cave faces that were still plain
    stone, deepslate, tuff, granite, diorite or andesite, before -> after:

    | Region | Box (x z, y) | Before | After |
    |---|---|---|---|
    | Desert caves (James's box) | 1751 4950, 60 | 75% | 0% |
    | Copper (old works) | -1465 5526, -20 | 61% | 22% (41% -> 8% if tuff counts as the works' rock) |
    | Karst | -949 5850, 180 | 47% | 13% |
    | Crystal | 791 5526, -20 | 46% | 12% |
    | Cold country | -4249 -1050, 190 | 43% | 10% |
    | Deep dark (vanilla's) | -601 5814, 30 | 40% | 8% |
    | Mushroom | -1705 5622, -20 | 30% | 13% |
    | Sulfur | 2519 2982, 30 | 21% | 21% (already one place: left alone) |
    | Lush (deep) | -1705 -474, -20 | 10% | 5% |
    | Ice caverns | 1655 3558, 130 | 10% | 10% (already one place: left alone) |

    The faces the regions' own decoration left bare now take the region's rock: the karst's flowstone (calcite
    sheets, dripstone in the roofs) under its cover; the cold country's packed and blue ice, snow on the floors,
    within 24 blocks under the ground fading out over 8 more and never on a face open to the sky; in a deep region
    its own rock from `Region.face` (lush moss, clay, rooted dirt; crystal calcite, basalt, amethyst; mushroom
    mycelium, podzol, mud, mushroom blocks; copper tuff, polished tuff, tuff bricks, never copper) inside its band and
    owned heights; and in vanilla's deep dark (its biome) sculk over the deepslate. Each thins out in broad patches
    with the region's strength at its edge. Never ore, never a growth, light or copper; a volcano's cone is skipped
    (not hollowed, not relined); nothing is opened; the restyle stays 2 blocks off every structure piece (a
    mineshaft, a trial chamber). The cheese thinning stays on the desert caves and karst only: elsewhere vanilla's
    big caves do not swamp the region's own (the deep regions widen them on purpose; the cold country box is 2% open
    16 to 39 blocks under the ground; the sulfur box's 10 to 20% is mostly its own sulfur caves, already 79% its palette).
  - **Renders** of the most changed deep region: `rc1-crystal-before/after.png`, a slice through the crystal
    region (x-y plane at z 5551 round 791 -20 5526; black air, grey stone and deepslate, white calcite, dark grey
    basalt, purple amethyst): the vanilla caves in the band (middle left) go from bare rock to lined.
  - **Render options:** `gradlew :ranges:runRender -PrenderSeed=... -PrenderPlaces="name,x,z,size,y,cave;..."
    -PrenderCaves=off -PrenderOut=DIR -PrenderPort=N` (defaults: seed 20261112's places, as before).

- **Shattered summits read as natural ground, not noise** (RC1 note 1; `Summits`, and `Scree`'s faces). Horizon
  picks each column's rubble, its frost-split block and its snow on its own, so a high top became a salt and pepper of
  single blocks with 1-block bumps everywhere. Java keeps the rubbly tops but draws each part from slow noise:
  - rubble lies in patches several blocks across, each of one stuff (gravel, weathered rock or rock);
  - snow lies flush in the ground (no step at its edge), in drifts on the shaded slopes and toward the snow line;
  - frost-split blocks stand in low slabs on bare rock only, never in a wood or on gravel or snow;
  - every mask is cleaned of lone blocks: a column takes it only if two of its four neighbours do, and a lone gap in
    a patch is filled;
  - a tor's weathered blocks and a scree face's stuff come in patches too.

  At James's seed, in the 160 x 160 square round the outpost (1040..1199, -1040..-881), from real server blocks:
  - columns whose ground block differs from all four neighbours: 15.4% before, 2.0% after;
  - neighbour pairs of different blocks: 47% before, 25% after;
  - lone bumps (a column higher than all four neighbours): 1,126 before (974 of them one block high), 59 after;
  - rubble columns (gravel, deepslate, cobbled deepslate): 8,185 before, 6,568 after; snow block 4,386 before, 5,364
    after.

  Renders: `java/ranges/renders/rc1-summits-before.png` and `rc1-summits-after.png` (a view from the south over a
  top-down map). They were made with `gradlew :ranges:runRender -PrenderSeed=249553791840570277
  -PrenderPlaces=summits:1120:-960:160 -PrenderPort=25891`, which now also writes each place's column tops. The
  before run matches James's save on 98.7% of the square's columns.

  Goldens regenerated from Java's output (marked in the files): `detail-plan.txt` lines summit, summit2, scree,
  scree2, river, river2 and rocky (the last four hold scree cones), and `detail-grids.txt` line summits.height.

- **Underground rivers players meet (`deep/Ways.java`, RC1 note 4).** Horizon's deep rivers run sealed at y -17 to
  -42 and are reached only where a vanilla cave happens to break in. On Java each river now has ways to it:
  - **Passages:** every 60 to 110 blocks along the course a passage leaves the walkway through the tunnel wall and
    climbs, winding, at a walkable grade (one block up for every one to five along: a jump at most) to y 8 to 40, and
    ends in a small chamber. On the way it breaks into the vanilla caves and the upper tier. Only rock and ore are cut:
    never beside water or lava, never in a structure's pieces, never under a volcano, never beside the tunnel below its
    water, and only inside the river's own 512-block cell.
  - **Sinkholes:** where the course runs under level, dry ground 12 to 96 blocks from a surface river or lake (and on
    half of the other rivers, on dry ground), a funnel 11 to 17 blocks across opens and a rough shaft drops into the
    tunnel's roof over the channel. Beside water, a spring pours from the shaft wall under the funnel straight into the
    channel: a way down, and (swimming) up. No surface water is cut into, so no surface river drains.
  - **More rivers:** a cell with no site after its 10 tries gets 10 more (`Deep.LAX_TRIES`) for a shorter river alone
    (55 to 140 points, `River.LAX_POINTS0/1`), with vanilla's lush and dripstone caves allowed round its water (never
    the deep dark or sulfur caves). The deep dark's rifts, the regions and their hearts are untouched.
  - **Numbers at James's seed** (the 9.2 x 9.2 km square round 0, 2000; 145 land cells, 38 km²): rivers 25 → 52
    (0.66 → 1.37 per km² of land; 11.3 → 19.7 km of river), with 199 passages (19.2 km) and 40 sinkholes (34 with a
    spring). From a random point on land, the nearest way (a passage above y 0 or a sinkhole) is a median 364 blocks
    away; 87% of points have one within 800 blocks (a 2 km² area round them) and 97% within 1,130 (4 km²). Before, the
    river courses themselves were a median 717 blocks away (54% and 70%), and sealed. So a player who explores 2 to 4
    km² of caves almost always has a river's way in that area. (With 5 extra tries instead of 10: 40 rivers, 74% and
    88%.)
  - **Real server blocks** round the river at 1741, -258 (384 x 384): cave blocks above y 0 within a 96-block walk of
    the river's water 21,010 → 35,278; within 192, 181,810 → 247,526; the open sky reached after 2 blocks (the
    sinkhole) where before it was not reached within 250. The river at 309, -296 was already joined to big vanilla
    cheese caves (within 128 blocks' walk: 221,092 → 237,047 above y 0), and gains its sinkhole. Of the 17,441 blocks
    the first river's ways plan, all but about 90 rock blocks (kept beside water, or by a mineshaft) are open in the
    world.
  - **Renders** (`java/ranges/renders/`): `rc1-rivers-before.png` and `-after.png` (river at 1741, -258: plan of the
    caves joined to the river's water, coloured by the walk from it, blue near to red at 250 blocks, other caves grey;
    beside it three of its passages unrolled, from 16 blocks inside the tunnel up, y -50 to 60), and
    `rc1-rivers-sinkhole.png` (its sinkhole at 1716, -159: section with the spring's fall, and the top view with the
    surface river to the west). Made with `gradlew :ranges:runRender -PrenderSeed=249553791840570277
    -PrenderPlaces=r1630,1741,-258,384,flood;s1630,1716,-159,160,flood;t1630,1716,-159,96,top [-PrenderWays=off]`
    (Render's places, `RenderCaves`; `-PrenderWays=off` plans the ways but cuts none, for the before).
  - **Goldens regenerated from Java** (each marked in its header): `caves-deep-sites.txt` (the second round's rivers;
    river boxes grown to hold their ways), `caves-deep-chunks.txt` and `caves-deep-points.txt` (the ways' blocks, the
    new rivers, Wilds' openings and falls), and the 11 `sites` lines of `caves-upper.txt` (both tiers' site boxes).
    Regions, tiles, columns, detail and every other area are unchanged.
  - **RC3 fault: a sinkhole with no river at its foot (James, seed -6103709017890052448, `/ranges locate river` →
    131 76 2860).** The shaft had been cut only through rock, never beside fluid, so a vanilla aquifer pocket at y 32
    to 37 stayed in it: the spring's fall stopped on it and the shaft looked closed. Now (`Ways.shaft`) the shaft's
    planned blocks are opened whatever they hold (rock, ore, water, lava), except the river's own channel and
    structures' pieces, and any water or lava left beside the opened shaft is turned to stone, so nothing pours in or
    drains out. Also: rivers keep off structures' **pieces** only (they kept off a mineshaft's whole start box, which
    left rock over the water under that shaft), and a sinkhole is never sited within 128 blocks of a village's centre
    (a village path had covered one funnel). `-PrenderWays=old` gives the RC3 shaft for comparison.
  - **Underground rivers run higher (James's design change, 2026-12-17).** Half of the rivers (`River.HIGH_SHARE`)
    are tried at a water level of y 14 to 36 (`HIGH0/HIGH1`, bed at least y -4, never over y 44) instead of -17 to
    -42, so a player meets them in ordinary caves. A river is lifted only where every 4th point of its course and a
    ring of 10 blocks round it pass (`River.highSuits`): at least 18 blocks of rock over its roof under the ground and
    under any surface water's bed; no sea or coast within the sea clearance; no volcano or glacier ice; vanilla's
    noise caves and aquifers allowed only as in the lax deep check; no overlap with the upper tier's caves or sites;
    and structures' pieces kept off as below. Otherwise it stays deep. A high river never breaks the surface except at
    its sinkhole, never meets a surface river, lake or sea, and its shaft is sealed against aquifers as above.
    Horizon's rivers all stay deep; this is Java only.
  - **The ways check** (`mc/WaysCheck.java`, gradle `:ranges:waysCheck`, part of `check`) starts a fresh server at
    James's RC3 seed. For every river starting in the 3 x 3 km square round 0 0 (and round his sinkhole), it walks
    on the real blocks from inside each sinkhole's funnel and from each passage's top chamber to the river's water
    (air, water and blocks with no collision; never lava). It also confirms every sinkhole shaft is open right across
    at every height. Any way that doesn't reach water fails, a geode's included.
    Two fixes came out of it. Vanilla's amethyst geodes are placed after the fill and closed two passages
    (725 30 884, 737 34 1276), so `Features` keeps them 16 blocks off every passage and sinkhole (`Deep.nearWays`).
    Behind the first geode, a mineshaft's corridor had walled off the same passage: the ways kept a block off every
    structure piece. They now cut through a mineshaft's pieces, as vanilla's caves do, and keep off all others.
    Result: 13 rivers (6 high) and 60 ways in the square, none failed;
    round the sinkhole, 1 river (high) and 4 ways, all reach the water. Before the shaft fix the sinkhole at 121 2856 failed:
    plugged at y 32 to 37.
  - **Numbers after (riverReach, 10 x 10 km round each place, land = ground at or over sea level, a way = a sinkhole
    or a passage top at or above y 0):**
    | Seed | Rivers (high) | Land within 500 / 1000 of a way | Median / 90th | Nearest from spawn |
    |---|---|---|---|---|
    | James's RC3 -6103709017890052448, round 0 0 | 65 → 75 (35) | 63.5% → 68.8% / 92.3% → 92.6% | 381 → 340 / 918 → 888 | sinkhole rim -106 76 285, 304 blocks |
    | RC1 249553791840570277, round 0 2000 | 62 → 66 (29) | 62.3% → 64.2% / 93.1% → 93.4% | 373 / 885 | sinkhole rim 912 75 2742, 1176 blocks |
    | RC2 2121785244108835989, round 0 0 | 70 → 78 (30) | 68.4% → 72.3% / 98.0% → 99.0% | 331 / 726 | sinkhole rim 115 103 -387, 404 blocks |

    Every seed meets "90% of land within about 1000 blocks"; James's spawn has a sinkhole within 500. Levels now run
    -42 to 36. gradlew :ranges:riverReach -PreachArgs="SEED X Z HALF" (headless).
  - **Renders** (`java/ranges/renders/`, a view from inside on the real blocks, `RenderView`, mode
    `view:yaw:pitch`, lit evenly): `rc3-sinkhole-131-2860-down-the-shaft.png` (from the funnel's rim looking down the
    open shaft, the spring falling); `rc3-sinkhole-foot-at-the-river.png` (from the river at the shaft's foot, y 31);
    `rc3-high-river-121-2829-lush-cave.png` and `rc3-high-river-186-2783.png` (the same high river, y 27 to 30,
    running through ordinary and lush caves); `rc3-high-river-side.png` (its caves joined to the water, side view).
    `gradlew :ranges:runRender -PrenderSeed=-6103709017890052448 -PrenderPlaces=sinkrim,130,2856,80,77,view:90:45;
    tunnel1,121,2829,90,32,view:-121:5`.
  - **Salt lakes** are made only in Horizon's Dead Sea geothermal kind, which needs an arid climate at the basin. James's
    world has almost none: 1.1 km² of arid land in the 10 x 10 km round spawn, 11.4 of 311 km² in 32 x 32 km, and one
    salt lake in that 32 km square (at -10928 -14865): about 0.3 per 100 km² of land. RC2's seed has 2 within 5 km
    (about 4 per 100 km²). By design: rare outside deserts, as in Horizon. Not changed.

- **Nothing left standing on nothing (`mc/Supports`, `SupportCheck`; RC2 note: floating grass at 2418 54 2040, in
  ranges:oasis_caves beside the oasis pool).**
  - **The cause there:** one of vanilla's tunnels (not a river's way: the map opens nothing there) runs under the east
    side of the oasis's lawn and comes up through its floor at y 50. The oasis's floor is laid only on rock (its grass
    block "lines" the ground), but its grass tufts are set in any air over it, so four tufts stood over the tunnel's
    mouth, and the pool drained into it (the flowing water James saw). Horizon did the same: there the carvers came after
    the fill and cut the floor from under the tufts.
  - **Every other way found** (counted on real server blocks, below; the first two traced to their code, the rest
    by what the blocks show): the desert's dead bushes, set on sand that the desert's support (planned from the same
    blocks) then turns to sandstone where it hangs over a hole, or on the walls' smooth sandstone; the restyle and the
    deep regions' faces turning the floor under a fern or grass to clay, sand or sandstone where the floor has open
    air beside it (the restyle is planned from the blocks before the caves' plants are set, and sees a plant only as
    "not rock"); grass, flowers and tall grass on gravel, granite, tuff, cobblestone or sand at the surface, the
    ground changed under them after they were set (which pass, not traced one by one); vines and hanging roots left on
    air or under leaves once a neighbouring chunk's decoration, done after their own chunk's, changed what held them;
    glow lichen on a block a neighbouring chunk's mineshaft made a cobweb; a big dripleaf on stone.
  - **The fixes:** the oasis's floor is now laid over vanilla's holes too (a span sealing air at the floor, so the
    lawn is whole and the pool keeps its water; sand left over a hole is set in sandstone by the desert's support, as
    before); and every chunk, at the end of its decoration (with the geothermal patches, Ranges' last feature), sweeps
    its own blocks and each neighbour already decorated, taking away every block that isn't a full block and whose own
    `canSurvive` (vanilla's rule for that block) is false, and then whatever hung from it; a plant in water leaves its
    water. It only takes plants and attached blocks away: it never opens the ground. Thinning (cheese caves) changes
    only density, so it adds no way of its own; the ways' passages and sinkholes are cut at the fill, before any plant.
  - **Kept to vanilla's write radius** (RC3 log: 30,055 "Detected unsafe terrain read ... distance: 2", all from
    `ranges:ground/geothermal`). A chunk's decoration may read and write only the 3 x 3 of chunks round it (26.4's
    `WorldGenRegion`: `getBlockState`, `getFluidState`, `getHeight` and `findBlocksIn` further off log that error;
    `setBlock` further off logs "Detected setBlock in a far chunk" and is refused). The sweep asked `canSurvive` of a
    neighbour's edge blocks, which looked one block into the next chunk out. Now it asks it only of blocks at least one
    block in from the 3 x 3's edge (the whole chunk itself; a neighbour but for its outer column, which the chunk on that
    side sweeps at its own decoration), in one queue over the chunk and its decorated neighbours, so a removal in one
    finds what it unsupports in another whatever the order. Scaffolding (whose `canSurvive` looks 7 blocks off; never
    set by worldgen) is left out. The decoration's block looks (`Features.readable`) also read nothing past the 3 x 3.
    `supportCheck` now fails on any such line in its server log, and `:pack-tests:serverTick` and `vanillaUnchanged` on
    any in theirs. Before (235c4e9): 913 lines in supportCheck's run, about 250 in serverTick's Ranges run; after: 0.
  - **The check** (`gradlew :ranges:supportCheck`, part of `check`, so of `verifyAll`): a Ranges server at James's RC2
    seed 2121785244108835989 generates 112 x 112 blocks round each place (7 x 7 chunks) and counts, in the inner 80 x
    80, every height, the blocks whose `canSurvive` is false. Places: James's oasis spot, the desert caves (2488 2200),
    the crystal (2664 2312), mushroom (264 56) and copper (264 392) regions, vanilla's lush caves (1928 2520), a summit
    of jagged peaks (-1064 -88), and the sinkhole (118 -397) and a passage's top chamber (208 -306) of the deep river
    nearest 0 0 with a sinkhole. Before (b9eced2's behaviour, `-Psupports=off`): 56 (James's spot 9: his 4 tufts over
    the tunnel and 5 dead bushes on sandstone; lush 25; the passage's box 12; mushroom 4; copper 4; sinkhole 2). After:
    0 in every box. At his spot the lawn is now whole over the tunnel, the tufts stand on grass, and the tunnel is dry.
  - **Golden regenerated from Java** (marked in its header): the oasis case's 5 `fill` and 2 `decorate` lines in
    `caves-upper.txt` (the floor now sealed over the probe's holes, so the decoration finds more floor to stand on). Everything else unchanged.

- **`/ranges locate <kind>`** (`map/Locate.java`, `mc/Commands.java`; James's ask: a locate for the underground rivers
  and the other places `/locate` can't find). Horizon had none. The kinds, each tab-completed: `river`, `sinkhole`,
  `rift` (deep dark rifts), `heart` (a deep region's great cavern), `lava_tube`, `karst`, `sea_cave`, `hall` (the
  halls under high ground), `volcano`, `volcanic_island`, `geothermal`, `geyser`, `hot_spring`, `salt_lake`,
  `waterfall`, `glacier`, `summit` (shattered summits), `arch`. The cave regions and cave biomes (lush, crystal,
  mushroom, copper, ice, desert, oasis, sulfur caves) are biomes, and `/locate biome` already finds them.
  - **The answer** is vanilla's: "The nearest underground river is at [x, y, z] (N blocks away)", the green
    coordinates suggesting `/tp @s x y z`, then which part it is. It names a place a player can stand: a sinkhole's or
    skylight's or crater's rim, a cave's floor, a pool's edge, the top of the ice. A river is aimed at its sinkhole's
    rim, else the chamber at the top of its nearest passage, else its water. Where the chunk is loaded, the height is
    settled on the real blocks.
  - **Never on the server thread.** The search runs on a thread of its own, one at a time, and hands its answer back.
    It reads the map's own lists, nearest cell first, within 6,400 blocks: the deep tier's site cells, the regions, the
    peaks' cells, the geothermal and lone-spring cells, the tiles' falls, the karst, hall, sea-cave and arch cells.
    Glaciers and summits are sampled on a 32- and 24-block lattice. Its columns are kept out of worldgen's shared cache
    (`World.apart`). Sea caves take a first look (`Locate.undercut`, kept per cell) and pass over a cave whose undercut
    misses all of a quarter of the columns Sea reads.
  - **Times** (headless, the map tile built, from 0 0 at seed 2121785244108835989 and from 0 2000 at James's seed
    249553791840570277, first search / repeated): most kinds under 0.25 s; river 1.4 / 0.0 and 0.24 / 0.0 s; rift 0.6 /
    0.0 s; lava tube 0.04 and 2.3 / 0.0 s; sea cave 0.9 and 5.3 / 0.02 s (its nearest is 3.9 km off); glacier 0.6 / 0.25
    and 2.3 / 1.4 s (up to 4.5 s on a busy server); arch 1.5 / 0.8 and 2.4 / 1.5 s. On a real server the times were
    alike. The searches run one at a time, so a second `/ranges locate` waits for the first.
  - **Weak spots.** A cirque glacier's point is the thickest ice the map gives, but a rock outcrop may stand through the
    ice there: the check accepts it when a quarter or more of the 9 x 9 columns round it are iced. A waterfall under a
    glacier's ice is passed over (the ice buries it). A sea cave whose undercut misses the first look is passed over.
  - **Checked on real servers** (`gradlew :ranges:runRender -PrenderSeed=N -PrenderPlaces=NAME,X,Z,6400,locate`,
    `mc/LocateCheck`): every kind found from three places at the two seeds, its chunks generated and the real blocks
    read: the standing place open over solid ground or water, and the place it vouches for what it says (open to the sky
    down a sinkhole's shaft to y -28 to -44, or to y 10 to 36 for a high river, a pool's water, a crater under its rim, a cave's roof, ice).
