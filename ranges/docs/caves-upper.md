# Caves, upper tier

Branch `claude/ranges-caves-upper`, cut from `claude/modpack-synergy` at e6ba224, with a5373f1 (the new build script)
merged in. Phase 1 (sections 1–8 below) was the design. James approved it as *"Approve with your picks"*, and phase 2
built it. Section 0 says what was built and where it differs from the design. Section 7 has the proof.

## 0d. Desert caves: sandy galleries, dune chambers, cactus pits and oases

Branch `claude/ranges-desert-caves`, from `claude/modpack-synergy` 4da012c. James asked for this:

> we dont have any underground desert biomes, would be cool to have sandy caves with dry winds and cacti pits.
> Underground oasis' and such also.

The design is in `research/biome-synergy.md` part B. The code is in `native/continents/caves/upper/desert.rs` and
`upper/support.rs`. The changes to existing files are a few lines: the module, `Kind::Desert` and three new wall
materials in `upper/mod.rs` and `caves/mod.rs`, and the two biome bands in `caves/biome.rs`.

### Where they are

The desert caves lie under a regional share of the arid country (`desert::province`). That share is about a third of
the desert and badlands columns on the test seed. They keep away from water, rivers and the sea, and from volcanoes.

### The four kinds

- **Sandy galleries.**
  - A wind-cut network of passages about 30 blocks under the ground, 4 to 9 wide and 3 to 6 high.
  - Sand drifts up their sides on a sand floor laid over sandstone.
  - Walls and roof are sandstone in level bands of plain, smooth and cut sandstone, with a rare chiseled block.
  - Under badlands they are red sandstone and terracotta bands instead.
  - Hollows (tafoni) are weathered into the walls' feet.
- **Dune chambers.**
  - Domes 16 to 30 blocks across, in about half of the 80-block cells.
  - Ridged dunes up to about 4 blocks high, each a sandstone core under a 2-block skin of sand.
  - Each chamber takes its palette from its middle, so none comes out half red and half yellow.
- **Cactus pits.**
  - Sunken sandy bowls open to the sky, 12 to 24 blocks across and 4 to 8 deep.
  - They take the karst sinkholes' rim rules: dry, gentle ground, no water within 16 blocks, the sea at least 64 away.
  - Cacti sit on a 4-block grid, so no two ever touch, each with air on all four sides.
  - Also dead bushes and bone blocks.
  - Sandstone is lined 9 blocks deep under them.
- **Oases.** Under the desert only, never badlands.
  - A dome 30 to 48 blocks across, at least 12 blocks under the ground.
  - A sealed pool 2 to 4 deep, with a skylight straight over it. Daylight falls on the water and the banks, and
    anyone who drops in lands in water.
  - A spring falls into the pool from a notch in the wall, the same settled fall the springs use.
  - Grass, coarse dirt, podzol and moss on the banks, with short grass, ferns and azalea.
  - Sugar cane only where its block has water beside it; lily pads on the pool.
  - 3 to 7 palms of jungle log, 5 to 9 tall, each stepping once toward the water, with a crown of persistent
    jungle leaves.

All blocks are vanilla, with no chests, loot, spawners or mobs.

### Biomes

| Biome | Code | Where |
|---|---|---|
| `ranges:desert_caves` | 7.8 | the province's cave level: from 7 under the galleries' floor to 14 over it |
| `ranges:oasis_caves` | 7.85 | the oasis dome, from 3 under the pool's bed to 3 over the roof |

- Both are copies of `minecraft:dripstone_caves`, made the same way as the deep caves' biomes: dripstone removed,
  large copper ore swapped for ordinary. So they spawn vanilla cave mobs and no husks. Only the water colour differs.
- They come after the ice band and before the sulfur band in `caves/biome.rs` `bands()`, which now holds 4 bands.
- The deep regions lie below y −8 and don't overlap them.
- These ids go to the Wilds session for the dry winds and blown sand. Wilds does that work, not this branch.

### Sand never hangs

James: "No floating sand or gravel: everything that falls needs support."

1. **When cut:** floors are sand over sandstone, dunes are sandstone cores, and roofs and walls are sandstone.
   Where two shapes overlap in one column, sand that would hang over the other's air becomes sandstone or is left
   out (`desert::support`).
2. **At decoration, after the whole tier** (`upper/support.rs`): vanilla's caves and carvers can open under the
   tier's blocks after the fill. Any sand, red sand or gravel of the desert, karst or hall spans left over air, water
   or lava then becomes sandstone, red sandstone or andesite, working upward.

### Proof

- **Off-game** (`tests/caves.rs`, `desert_caves_hold_their_sand_and_water`): on 4 seeds, every block of the desert
  caves about each oasis and pit was checked.
  - Every sand block rests on something.
  - Every water block has rock on its sides and below.
  - Every cut near the surface is a pit or a skylight.
  - Per seed: 0 to 4 oases, 1 to 8 pits and 29 to 136 dune chambers within 4 km.
- **The cover test** (`caves_keep_their_cover_but_at_their_entrances`) has a desert arm: pits and skylights are the
  only entrances.
- **Engine build of d0f4137:**
  - `features_probe` 24/24 identical;
  - no tick over 50 ms anywhere, including at the oasis (−2058 2789) and at a cactus pit (−2381 2738), max 3.2 ms;
  - desert pyramids 3, desert villages 3 and desert ruined portals 3 within 12 chunks of the caves, all the same
    with caves off and on (no trail ruins near them; desert wells are a feature, which the probe can't name);
  - biomes at the nearest oasis: 472 oasis and 7438 desert-cave quarts in their bands, 0 wrong and 0 outside;
  - no `ranges:*` biome in vanilla worlds;
  - cacti and sugar cane that can't stand: 0;
  - ores −3.5% against caves off, as before.
- **Floating sand and gravel** (cave_probe, the c809902 build):
  - The d0f4137 build had more with caves on in the pit chunks (39 vs 28) and the sinkhole chunks (51 vs 34). The
    support pass and the deeper pit lining fixed the desert classes:

    | Class | On | Off |
    |---|---|---|
    | cactus pit | 27 | 28 |
    | dunes | 9 | 11 |
    | gallery | 46 | 46 |
    | oasis | 17 | 18 |

  - Across all classes: 1447 on, 1496 off.
  - Blocks that float only with caves on: 107, against 156 only with caves off. Every one of the 40 listed is gravel,
    none is sand.
  - The gravel comes in small clusters at the roofs and walls of the other upper caves (caverns, halls, karst,
    island tubes). It reads as vanilla's gravel ore blobs exposed where a cave opens beside them.
  - Sinkhole (43 vs 34), spring, sea, land and hall chunks still have a few more with caves on.
  - Decoration sees gravel as solid rock, like stone, so the support pass can't find it. That needs a way to tell
    loose blocks apart in the shared `Cell` (see Gaps).
- **That build otherwise:**
  - `features_probe` 24/24;
  - no tick over 50 ms (max 4.0 ms at the oasis);
  - the structures and the biome counts as above;
  - the stale-build check clean;
  - a decorated region costs 1.43 times caves off (1.42 before the support pass).

### Renders

The renders are in `docs/caves-upper/desert/`, made with `ranges-preview inside desert SEED X Z PREFIX`. The dune
chamber and gallery views are lit by torches, set in the view as a player would set them. The oasis and pit views
are lit by daylight only.

- `s1-gallery.png`: a sandy gallery.
- `s1-dunes.png`: a dune chamber.
- `s1-pit.png`: a cactus pit from its rim.
- `s1-oasis.png`: the oasis pool from its bank.
- `s1-oasis-sky.png`: the oasis, up toward its skylight.

### Gaps

- **Vanilla gravel left hanging:** some of vanilla's gravel blobs exposed by the other upper caves still hang over air
  with caves on, a few per class. A `Cell::Loose` in the shared cell map would let the support pass set them in
  stone. Hydrology has been asked whether to do it here or as a follow-up.
- **The preview's look:** it draws water almost clear, plants as cubes, and the ground over the caves as stone, not
  the desert's sand.
- **The oasis is dim** away from its skylight, as any skylit cave is in the game without shaders.
- **Not built:** the "if time allows" items, dry riverbeds below ground and buried ruins or fossil walls.

## 0c. The ice caverns, round 3: no meltable ice, lit by daylight (James on 84daa99)

James played 84daa99: *"Glacier caves are completely broken as the sea lanterns melt the normal ice block. Why not
illuminate with shafts of natural light and switch the ice to the type that doesnt melt (compacted)."*

Plain `ice` melts at block light above 11, and next to a torch the player places. `packed_ice` and `blue_ice` never
melt. Section 0b's lanterns and clear-ice glow panes are superseded by what this section describes.

### Ice: packed ice and blue ice only

Every place in `upper/` that set `minecraft:ice` now sets packed ice (the body) or blue ice (the accents):

| Where | Before | Now |
|---|---|---|
| `Mat::IceWall`, the cavern's sheath (`mod.rs`) | clear ice in thin courses | packed ice, banded with blue |
| `Mat::IcePillar`, pillars and icicles | mostly clear ice | packed ice, blue bands |
| `Mat::FrozenFall` | clear ice runs | packed ice, blue runs |
| `ice::sheath`, the cold country's speckle | a third clear ice | packed ice, blue ice deeper in |
| `ice.rs`, a cave pool's frozen top | ice | packed ice |
| `cavern.rs`, the roof, floor, gallery and wall glow panes, grotto roofs | clear ice over sea lanterns | blue-ice patches (wall, roof, grotto) or nothing (floor, gallery) |

Nothing in the tier places `frosted_ice`. The glacier tunnel and `glaciers.rs` already used packed and blue ice
only. Outside the caves, the rivers' and shores' winter ice (`rivers.rs`, `shores.rs`) is surface ice, open to the
sky, where vanilla's own ice melts the same way. It isn't touched.

### Light: daylight shafts, no glowing blocks

Every sea lantern is gone from the caverns: the pillar cores, the bridge underside, the roof, floor and gallery spots,
the wall glow and the grotto roofs.

Daylight now comes down **shafts** (`Cavern::shafts`, `[x, z, radius, floor]`, built in `cavern::make`). Each shaft is
a throat straight down from the glacier's surface, through the rock and the ice, to the floor it lights. Its rock is
lined with banded packed ice, it has a sinkhole-like funnel and snow lip at the top, and a snow drift sits under it
where the light falls.

The shafts are placed in this order, each kept 3 blocks clear of the others:

1. **The chasms' first** (between the bridges, else beside one), so the light falls past the bridges into the gallery.
2. **The great chamber:** up to seven, radius 4–6, set across the chamber among the pillar forest.
3. **The grottos:** one each, radius 2.

Pillars, icicles and frozen falls are left out of a shaft's column, so its light reaches the floor.

Every shaft and every crevasse follows the sinkhole rules (`rim()`, after `karst::sink_in`):
- no water at it, and none within 16 blocks;
- the sea at least 48 blocks away;
- not on a volcano;
- the ground within 3 blocks of level all round its rim.

So a shaft never cuts into a river, lake, coast or crater. Each shaft cuts to ground + OVERCUT, so it counts as an
entrance (`upper::entrance`), and `detail.rs` puts no glacier ice or plug over it. Shafts are reported to `sense` as
openings, like skylights and crevasses.

**Lit, across the ten caverns within 8 km of seed 20261112's spawn:**

| | Lit |
|---|---|
| Chasms (and so their galleries) | 13 of 14 |
| Grottos | 26 of 36 |
| Shafts per cavern | 4–11 |

**Left dim** (no glowing blocks added, as asked):
- the chasm of the cavern at −2452 −4585: its chamber floor is at 16, under deep rock, and no safe rim was found;
- the grottos whose rim failed, 10 of 36;
- the narrows;
- the halls between the chamber and the way in, where they have no crevasse. Each cavern has 2–4 crevasses, which
  open to the sky.

### Biomes

The deep caves session makes the cave regions real biomes. For the ice caverns it can call two functions on
`upper::cavern`:
- `band(world, x, z)` gives the heights a cavern holds in a column, cached a chunk at a time;
- `inside(world, x, y, z)` tests a single block.

This tier changes only blocks.

### Over the deep dark (the deep caves session, on 74c1b50)

The cave biomes never take a deep-dark cell, to keep ancient cities and trial chambers as vanilla makes them. One
cavern, at −487 −1863 to −356 −1527, dipped into 222 deep-dark quarts. There sculk could grow in its ice.

Every cavern now keeps over the deep dark. `cavern::dark_top` mirrors `deep/region.rs`'s rule: the deep dark wins
past depth 1.05 + 5e² under the ground, where e is the erosion over −0.375. A floor is never lower than DARK_CLEAR (9)
over the deep dark's top anywhere across its width, so its biome band (floor − 2) stays clear by at least 7.

How each part keeps over it:
- **The walk:** stops where the deep dark rises under it.
- **The great chamber:** its floor is raised over the deep dark. Where the roof still leaves it 45 tall, it is raised
  up to 12 more, to make room for a chasm.
- **A chasm:** its bottom stays over the deep dark under the chasm itself, and it may be as shallow as 8 blocks.
- **The galleries beyond a chasm:** not cut in a column where the deep dark is close.
- **The grottos:** skipped where they would reach it.

`band` never reports below the limit.

Cost, on seed 20261112:
- 5 of the 9 caverns keep a chasm, 6 chasms in all. Before, all 10 caverns had one, 14 chasms in all.
- The other 4 lie close over the deep dark, with no room for one.
- One cavern is gone.
- The showcase cavern at −399 −3672 keeps its chasm and bridges. Its floor rose from 74 to 98, so it is 45 tall
  instead of 69.

The renders above are of the cavern as it is now.

`ice_caverns_keep_over_the_deep_dark` checks every 2nd column of every cavern on four seeds. In each one, the band
starts over the deep dark's top, and the tier cuts no cavern air at or under it.

### Proof

- **Melt test** (`tests/caves.rs` `no_ice_that_melts`): four seeds (20261112, 777, 4242, −90210), three caverns each.
  It covers every block the tier places in the chunks round their halls, grottos and shafts: the spans and the
  decoration (dripstone, the cold sheath, the palette fade). It also checks 20,000 points of the sheath's palette.
  **No plain ice or frosted ice** in about 8.2 million placed blocks.
- **`ice_caverns_are_destinations`** now also asserts every cavern has a daylight shaft.
- **Renders from inside** (`ranges-preview inside tour 20261112 -437 -3764`, light: daylight from the sky above the
  box, spread like vanilla's, no block light at all):
  - `caves-upper/inside/daylight-light-*.png`: each shaft's light from the clearest spot on the floor 14–30 off;
  - `daylight-sky-*.png`: up each shaft to the sky;
  - `daylight-chamber`, `-bridge`, `-chasm`, `-pillars`, `-hall`, `-grotto`, `-narrows`: the tour, with no lanterns.

![light-3](caves-upper/inside/daylight-light-3.png)
![light-2](caves-upper/inside/daylight-light-2.png)
![sky-0](caves-upper/inside/daylight-sky-0.png)
![bridge](caves-upper/inside/daylight-bridge.png)

**Engine (build 22, from a119a57):**

| Check | Result |
|---|---|
| features_probe | 24 of 24 vanilla chunks identical; Ranges features the game can't run: 0 |
| Ticks, ordinary run | 0 over 50 ms (Skies' work max 4.3 ms) |
| Ticks at the great chamber (−399 −3672) | 0 over 50 ms (Skies' work max 14.0 ms) |
| Skylights | 18 of 18 open into their tubes |
| Sinkholes | 5 of 5 open into their chambers |
| Structures | the same, on and off |
| Ores, all | −3.7% (−3.4% before) |
| Fluid ticks | 477 on / 478 off |
| stage.lock | held 28 s |

## 0b. The ice caverns, round 2 (Hydrology's review of cc0a00b)

**Shape** (`upper/cavern.rs`). Each cavern now swells and narrows along its length.
- **Great chamber.** One near the middle, 52–84 tall and 63–71 wide. Its floor is sunk so the roof keeps 12 blocks of rock under the ground. The floor ramps down into it and back out at no more than 3 blocks a step.
- **Pillar forest.** In the chamber, ice pillars 3–9 across stand on a jittered 14-block lattice. They flare at foot and head and have sea lanterns in their cores.
- **Narrows.** One or two, 11–13 wide, where curtains of frozen falls from both walls leave a passage of about 6.
- **Chasms and galleries.** A chasm crosses the chamber, and long caverns get a second one. Each drops 14–24 blocks into a lower gallery that runs 5 steps either side of the chasm and is wider than it, so it is seen through the chasm. The chamber's chasm has two blue-ice bridges, the other one; every bridge has sea lanterns set in its underside.
- **Grottos.** Two to five domed side grottos, 10–24 across, off the walls.
- **Glow.** Broad patches of the walls and roof are clear ice with sea lanterns behind, ringed with blue ice. Blue ice and packed ice stop light in the game and clear ice lets it through, so the lit panes are clear ice. Floor lanterns under ice are denser, and denser again in the chamber.
- **Sheath.** The walls are mostly packed ice and blue ice, with clear ice only in thin courses: a wall of clear ice showed the dark rock behind it.
- **Pointed dripstone.** It hangs from the bare stone patches in the roof, 1–3 long, and now and then rises from bare stone underfoot (`cavern::decorate`).

The test `ice_caverns_are_destinations` lists 8 caverns within 8 km. Each has a chamber of at least 45 tall and 56 wide, at least one chasm, and two or more grottos.

**Views from inside** (`ranges-preview inside`, a new ray-caster for this tier, `tools/preview/src/view.rs`).
- **Lighting.** It is lit as the game lights blocks without a shader: block light from lanterns spread a level a block, through air, clear ice and snow layers, and daylight from the sky down the same way. Clear ice is drawn see-through.
- **Eye.** It is at standing height, moved to the roomiest spot within 6 blocks.
- **Sources.** `inside tour SEED X Z PREFIX` frames each showpiece of the nearest cavern from the map's own blocks. `inside dump` draws an engine dump from `cave_probe` with `CAVE_PROBE_DUMP=x,y,z,r,h`.

The views below are of the cavern at -437 -3764, from the map's blocks:

| | |
|---|---|
| ![hall](caves-upper/inside/map-hall.png) hall, looking toward the chamber | ![chamber](caves-upper/inside/map-chamber.png) the chamber from its near end |
| ![bridge](caves-upper/inside/map-bridge.png) across a bridge (lit beneath), the gallery's glow below | ![chasm](caves-upper/inside/map-chasm.png) down the chasm from its rim |
| ![pillars](caves-upper/inside/map-pillars.png) up into the pillar forest and icicles | ![grotto](caves-upper/inside/map-grotto.png) into a grotto |
| ![narrows](caves-upper/inside/map-narrows.png) the narrows' curtains | |

The same cavern from the engine's own blocks (build 21, a `cave_probe` dump), with vanilla's caves and all decoration:

| | |
|---|---|
| ![hall](caves-upper/inside/engine-hall.png) hall | ![chamber](caves-upper/inside/engine-chamber.png) chamber |
| ![bridge](caves-upper/inside/engine-bridge.png) the chamber's two bridges over the chasm | ![pillars](caves-upper/inside/engine-pillars.png) pillars and icicles |

**Glacier face** (James's spot, 286 221 -1868: a cliff about 115 tall, at x 346 and z -1808, rendered from engine dumps).
- **Before:** the 50ff1db rule laid over the engine's blocks.
- **Caves off:** Ranges' surface alone.
- **After:** the current build.

The old rule speckled every rock face beside air under the map's ground, with no test for open air. That made the barcode.

My first fix (cc0a00b) still iced faces under the cliff's overhangs. Now the cold-cave ice also skips any air within 4 blocks of a column open to the sky. The cliff's vertical fluting is Ranges' own cliff, the same with the caves off, so it is not ice.

| before (50ff1db's rule) | caves off | after (build 21) |
|---|---|---|
| ![before](caves-upper/inside/glacier-before.png) | ![off](caves-upper/inside/glacier-caves-off.png) | ![after](caves-upper/inside/glacier-after.png) |

In the box round the face, Ranges' own glacier has 7,976 packed or blue ice blocks. The old rule added about 6,300 more. Now the caves add 420, all in roofed caves: the two short bands at the left of "after" are inside a cave mouth in the cliff.

**Proof (build 21, from 2637c77, which merges synergy e2773ec; `--probe --server-tick --cave-probe`)**

| Check | Result |
|---|---|
| features_probe | 24/24 |
| Ticks over 50 ms | 0 |
| Worst tick, ordinary run | 5.6 ms |
| Worst tick at the great chamber (-399 -3672) | 6.4 ms |
| Worst tick at the glacier face (316 -1840) | 5.6 ms |
| Worst tick at the volcano (1141 2481) | 3.8 ms |
| Skylights | 18/18 open |
| Sinkholes | 5/5 open |
| Structures | the same on and off |
| Ores, all | −3.4% (thinned only; the largest rise is 0.06 a chunk) |
| Fluid ticks | 478 on, 478 off |
| Cave tests | 11 passed, 1 ignored |

**Places for go.ps1**

```
cavern-way-in   = "-355 175 -3799"   # the passage down into the cavern
cavern-chamber  = "-422 90 -3690"    # the great chamber's near end
cavern-bridge   = "-388 77 -3684"    # the edge of the chamber's chasm, its bridges in front
glacier-face    = "286 221 -1868"    # James's spot; face the cliff to the north-east
```

**Gaps**

- The views are this tier's own ray-caster, not the game. Light levels follow vanilla's spread, but the game's smooth lighting and textures differ.
- The full preview suite was not re-run this round. It was stopped to keep the machine free for the engine build. The cave tests pass.

## 0a. James's feedback on 50ff1db (build 18)

**1. Volcanoes are no longer hollowed by vanilla's caves.**

Across a volcano's cone and a margin, vanilla's noise caves are shut in the density, so the cone is solid rock
apart from the lava tubes and skylights. This is `terrain.rs` together with `upper::volcano_solid`.
- **Weight.** The weight is 1 on the cone and fades to 0 between 0.72 and 0.97 of its reach, so there is no wall where vanilla's caves come back.
- **Cheese and spaghetti.** The cave cover is raised to the ground.
- **Noodles.** They are floored by a new `solid` field.
- **Throat.** The throat term shuts the switch.
- **Cave biomes.** None are placed there: the band is plains, so no lush or dripstone caves, and the tubes' own palette is basalt and blackstone.
- **Carver holes.** Anything vanilla's carvers still open under the cone's top is filled with stone (`solidify_cones`), outside structure boxes.
- **Ores.** All ores are −2.8% with the caves on against off, and no ore class rose by more than 0.12 a chunk. They are thinned where rock is solid, not added.

![before](caves-upper/engine/volcano-before.png)
![after](caves-upper/engine/volcano.png)

The section runs west to east at z 2481, through James's view at 1141 2481.
- **Before:** the cone's top is a vanilla void.
- **After:** the cone is solid stone.

**2. Glacier faces.** The barcode came from this tier's `ice.rs`. It iced every face beside air under the map's ground with a random 40% packed and 6% blue ice, and that included open cliff faces. Now it ices only faces with rock overhead (in caves, not on cliffs). It lays smooth bands: ice, packed ice and blue ice in level courses that wander with a broad noise, in masses about 13 blocks across. Ranges' glacier surface (`glaciers.rs`) already used smooth noise and is unchanged.

**3. The great ice caverns** (`upper/cavern.rs`). *Superseded by 0b.* This is the first round, kept for the record. The caverns were reshaped in round 2, so the sizes and the slices below are the old shape. Section 0b has the current caverns and views from inside. There were 9 within 8 km of the middle.
- **Size and route.** Most run 380 blocks along a mountain's side under the cold country. They are 25–41 tall and 26–34 wide, with a vaulted roof and a bowl floor.
- **Ice.** The walls and roof are sheathed in banded ice, packed ice and blue ice, with rock showing in patches.
- **Pillars and icicles.** Great pillars, 5–10 across, flare at their foot and head. Icicles hang from the roof, up to half its height.
- **Frozen falls, ledges, chasms.** Frozen falls pour down the walls, packed-ice ledges with snow run along them, and one or two chasms 9–16 deep are crossed by blue-ice bridges.
- **Floor.** It is snow, drifted.
- **Light without shaders.** Sea lanterns sit behind ice panes in the roof and floor and in the pillars' cores. Two to four crevasses let daylight in from the glacier.
- **The way in.** A passage climbs from its upper end out to the hillside.

*The first round's cavern, superseded by section 0b:*

![across, first round](caves-upper/engine/cavern-across.png)
![along, first round](caves-upper/engine/cavern-along.png)
![slice at the floor + 4, first round](caves-upper/engine/cavern-slice.png)

**4. Joins with vanilla's caves** (`upper/blend.rs`).
- **At the fill.** Fins of rock left between our cuts and vanilla's (a block open on 4 of its 6 sides) are cut away, so the joins are widened and rounded. This is never done next to the tier's water or lava.
- **At decoration.** Cave faces within 14 blocks past a tube's wall take basalt, smooth basalt and blackstone, and past a cavern's wall its ice. The share falls with distance, in broad noise patches, so the palette fades into vanilla's stone instead of stopping at a face.

The first round's cavern slice above shows vanilla tunnels meeting the cavern. The joins' code is unchanged in round 2.

**Proof (build 18, `--probe --server-tick --cave-probe`)**

| Check | Result |
|---|---|
| features_probe | 24/24 |
| Ticks, 4 places (volcano 1141 2481, cavern -380 -3658, karst 1957 1678, island 839 -9660) | 0 over 50 ms; worst 11.5 ms (cavern) |
| Skylights | 18/18 open |
| Sinkholes | 5/5 open |
| Structures | the same on and off |
| Ores, all | −2.8% |
| Cave tests | 11 passed, 1 ignored (census) |

`ice_caverns_are_destinations` lists the caverns.

**Places for go.ps1**

```
volcano   = "1141 104 2481"    # the cone James saw, now solid
cavern    = "-358 175 -3797"   # the way in to the ice cavern (walk down it)
cavern-in = "-380 145 -3658"   # inside, mid-cavern
```

**Gaps**

- The ice fix (2) has not been rendered at James's spot, 286 221 -1868. The code no longer touches faces open to the sky.
- Pointed dripstone where stone shows in the cavern is not placed.
- The go.ps1 heights are estimates from the map's floor. Use `/tp` with `~` if needed.

## 0. What was built (phase 2)

**James's picks:**

- Sulfur caves under the geothermal sites, with sulfur stone and spikes but **no potent sulfur pools**:
  `minecraft:sulfur_pool` is filtered in Continents worlds only (`hooks/feature_terrain.rs`).
- The deepslate line stays at vanilla's fixed y 0–8.
- The tier line as agreed: the natural tier at full weight down to y 8, a smoothstep to y −8, fantasy below.

**The files.** All the cave code lives in new files under `ranges/native/continents/caves/`.

| File | What it does |
|---|---|
| `caves/mod.rs` | The shared hook for both tiers (frozen; Fantasy caves has it): `tier_weight`, `Kind`, `Cell`, the `Chunk` view, `fill_chunk`, `decorate`, `sites_near`, `block`, `Sense`. `RANGES_CAVES=off\|upper\|deep` switches tiers off for probes. |
| `caves/deep.rs` | An empty stub. Fantasy caves replaces it with a `deep/` folder. |
| `caves/upper/mod.rs` | Spans per column (cut, fill, line, seal), their materials, the column cache, the sulfur-cave biome under geothermal sites, the decoration entry. |
| `caves/upper/karst.rs` | Karst provinces, passage levels, chambers, sinkholes, dripstone and calcite decoration. |
| `caves/upper/tubes.rs` | Lava tubes down the volcanoes' flanks, inland and on the volcanic islands, with skylights and a lava pool at the top. |
| `caves/upper/ice.rs` | Tunnels at the beds of valley glaciers, and packed and blue ice on cave walls in cold country (at decoration). |
| `caves/upper/sea.rs` | Sea passages running inland from the sea caves, flooded to the sea's level. |
| `caves/upper/halls.rs` | Halls under high relief, with a rubble floor and an exit passage. |
| `caves/upper/table.rs` | The water table: cave air at the level of the nearest stream or sea becomes still water, and underground falls where one lake stands 1–4 over the next. |
| `caves/upper/springs.rs` | Springs and underground falls, at decoration: a resurgence spring's channel into a valley bank, 2 over the stream, pouring out into it; a fall from a notch in a cave wall, 2–4 over the floor, into a pit. |

The few lines in existing files:

- `continents/mod.rs`: `pub mod caves;`.
- `continents/senses.rs`: the `Senses.cave` field.
- `terrain.rs`:
  - the `fill_caves` call at the top of `fill_proto`;
  - the `ranges:ground/caves` decoration step (step 7, underground decoration);
  - the cave-biome code in the temperature field;
  - the sulfur-cave biome in `own_biomes`.
- `hooks/feature_terrain.rs`: the decoration dispatch, and the `sulfur_pool` filter.
- `tools/build_native.py`: it now joins `continents/` subfolders that have their own `mod.rs`.
- `tools/build_modpack.py`: `--cave-probe [DIR]`.
- The preview: `section --caves`, `slice`, `caves --places` (`src/caves.rs`), and the tests in `tests/caves.rs`.

**Where the build differs from the design:**

- **No dripstone-caves biome in karst.** Vanilla's `dripstone_caves` swaps `ore_copper` for `ore_copper_large`, which
  is an ore change. Karst gets its own dripstone and calcite decoration instead, from vanilla blocks.
- **Vanilla aquifer water is left as it is.** The water table only adds still water, in cave air at the level of
  the nearest stream or the sea:
  - the floor under it must lie within 6 blocks;
  - the water must not touch open air inside the chunk.

  It never removes water, so vanilla's aquifers keep their own lakes.
- **Springs and underground falls build themselves** (`springs.rs`). A first version waited for a cave lake beside a
  stream or across a step of the table; a census over 13,312 chunks found none of either, so each now makes its
  own room:
  - **a resurgence spring:** where a stream's bank rises 3 or more over the channel for 3 blocks, a 1-wide channel
    runs 3 blocks into the bank, 2 over the stream's water: still water in it, open air over it, and a lip pouring
    into the stream. Where one can be is the map's (`springs::site`); the blocks then decide.
  - **an underground fall:** in about a third of the chunks whose caves (vanilla's or the tier's) have room, water
    spouts from a one-block notch in a wall, 2–4 over the floor, and falls into a one-block pit in the floor. It
    needs rock round the pit and the notch, and 10 blocks of ground over the lip.
- **Falls and springs are written settled.**
  - The sources lie in rock on rock: a channel or notch open only above or at its lip, a pit open only upward.
  - Each lip is `water[level=1]` beside its source, with falling water (`water[level=8]`) under it, on water.
  - Nothing is marked for postprocessing and no fluid tick is scheduled. A lip over water spreads no further, and
    neither does falling water over water.
  - Every drop is 4 blocks or less.
  - Section 7 has the engine's fluid-tick counts.
- **Lava tubes as built (3.2):**
  - **Roof:** 6 or more blocks of roof over every column of a tube, except at a skylight. Each step reads the lowest
    ground across the tube's width, and the tube ends where its roof would get thinner.
  - **Inland volcanoes:** a tube starts at 0.45 of the cone's reach and falls at most 3 blocks a 3-block step.
  - **Islands:** an island's dry land is only a ring from its crater (about 0.13 of the reach) to its shore (about
    0.45). So a tube starts just past the crater, with 9–12 blocks of roof.
    - It may fall 4 a step, because the cones fall 1–2 blocks a block.
    - It runs on to 6 blocks short of the shore.
    - Island tubes are steep chutes, not galleries.
  - All 15 island volcanoes within 12 km of the middle have 1–3 tubes (`docs/caves-upper/island-tube.png`).
- **Glacier tunnels (3.3)** follow the ridge of the ice across the flow:
  - the ice is no thinner than on either side 5 blocks off, and a block thicker than the thinner side 10 off;
  - the tunnel is about 4 wide and up to 4 high (`glacier-across.png`);
  - it ends where the ridge fades, often inside the ice rather than at a portal.
- **`Sense.falls` lists the springs** (from the map, so it's exact where the blocks allow one). The underground
  falls depend on the blocks of each cave, vanilla's included, so the map can't list them: Wilds should treat
  flowing or falling water it finds near the player underground as a fall.
- **Lowland cheese isn't turned down.** Vanilla's caves under the plains are as before; the cover and throat do that
  job already.
- **`Sense` is per column**, not a "kind of cave around the player". Wilds gets lakes and openings within
  `SENSE_REACH` (48 blocks).
- **The folders:** each tier lives in its own folder (`caves/upper/`, `caves/deep/`), so the two sessions never edit
  the same file.

James: *"i like the idea of tiering caves, surface entrances aren't too unusual its only deeper than things get
wacky."* The upper tier runs from the surface down to the tier boundary. Its caves should be believable, and shaped
by the land above them. The deep fantasy tier (copper and gears, glowing mushrooms, underground rivers, giant
crystals, bigger lush caves and deep dark) belongs to the Fantasy caves session on `claude/ranges-caves`.

## 1. How caves work under Ranges now

- **Vanilla's caves, kept under a lid.** Vanilla's noise caves are the cheese, spaghetti and noodle caves, plus the
  `cave` and `canyon` carvers. In `terrain.rs` `definition("terrain")`, vanilla's big-cave switch reads
  `min(sloped_cheese, cover)`. No big cave comes within `COVER` (12) blocks of the map's ground.
- **The throat** (`THROAT`, stronger on flat ground) tames vanilla's entrances. They become hillside mouths and
  narrow shafts, not pits (`foundation.md`, *The cover over the caves*).
- **Undercuts** (`carve.rs`, `Column::hollow`): alcoves and shallow caves at the foot of strata walls, and sea caves
  6–16 blocks deep at cliffed headlands with the floor at y 61 (`landforms.md`). Each is a single span per column.
- **`fill_proto`** (`terrain.rs`) is the RETURN on `GeneratorWorker::generate_proto`. It runs after noise fill,
  aquifers, surface rules and carvers, and before any feature (engine `generator.rs:3753`; features are
  `decorate`, :3913).
  - It already cuts blocks exactly: the volcano craters (`peaks::crater_column`), the streams, and the sea's `SEAL`.
  - Anything set there is seen by ore placement, geodes and structure pieces, which all run later.
- **The water.** Vanilla's aquifers fill caves to noise-chosen levels around the sea. Lava appears only near the
  bottom of the world.
  - Map streams stand above the sea, where the aquifers put no water. `fill_proto` adds the streams' water and seals
    6 blocks under every stream and the shallow sea.
  - There is no underground water table that relates to the rivers.
- **Cave biomes** come from vanilla's multi-noise entries, with depth 0.2–0.9:
  - `lush_caves`: humidity 0.7 or more;
  - `dripstone_caves`: continentalness 0.8 or more;
  - `sulfur_caves`: continentalness 0.8 or more, or continentalness −0.19 to 0.55 with erosion 0.45 or more and
    weirdness −0.85 or less;
  - `deep_dark`: deep.

  Ranges already overrides the `temperature` field near the surface with its own biome codes
  (`ecology::field_value`). The same trick can choose a cave biome under a column.

**Where the upper tier hooks in.** Two things, both in new files under the map code:

1. **Block-exact carving in `fill_proto`**, done the way the craters are, so the shapes don't depend on the 4×8×4
   density lattice. It runs first in `fill_proto`, before the crater cut and the water pass. Those passes then still
   seal every stream and the sea over the new caves, which keeps `pit_probe`'s "streams over a gap" at zero.
2. **One `ecology::field_value` branch** for the cave biomes: sulfur under the hot sites and dripstone in karst
   (section 2.7).

Vanilla's own caves stay as the background. The upper tier adds the land-shaped systems and the water table on top
of them, and makes chambers taller under high relief. It does not replace vanilla's noise.

## 2. The shared hook and the tier boundary

**Agreed with Fantasy caves (`claude/ranges-caves`).** On top of what follows, they agreed or asked for:

- **The band:** the deep tier puts no set pieces in the y 8 to −8 band, only passages and sparse hints.
- **What the upper tier owns:** everything that opens to the sky (lush sinkholes too), sea-cave mouths, and the
  links to surface springs and hot springs. Deep rivers stay self-contained below y −8.
- **What `mod.rs` will hold (this session owns it, and the `fill_proto` call):**
  - a per-chunk entry, `fill_chunk(world, x0, z0, min_y, max_y, set)`, with `block(x, y, z)` kept for the preview;
  - a second registration point at decoration time: one placed feature, `ranges:ground/caves`, in
    `underground_decoration` beside `DETAIL`, which dispatches to both tiers;
  - `upper::sites_near` and `deep::sites_near`, so each tier keeps out of the other's chambers;
  - one combined `Senses.cave` field for Wilds.
- **The preview:** this session builds `section --caves` and `slice`. Fantasy caves adds an in-cave ray-cast view
  and an engine volume dump on top of them.

The original proposal follows.

- **Tier boundary, in absolute y:**
  - the natural tier at full weight from the surface down to y 8;
  - a smoothstep handover from y 8 to y −8;
  - fantasy at full weight below y −8, down to bedrock.
- **Why there:**
  - It matches vanilla's deepslate change (a gradient from y 0 to 8, confirmed in the 26.3 `rules.json`), so
    "fantasy" reads as "the deepslate world".
  - Trial chambers (y −40 to −20) and the ancient city (y −27) fall in the fantasy tier.
  - Under mountains the natural tier is simply taller, often 150+ blocks.
  - One function, `caves::tier_weight(x, z, y) -> (upper, deep)`, holds the numbers.
- **Deepslate following the land:** a possible extension, not proposed as a default. The deepslate line (and the
  tier line with it) would ride ±8 blocks with the land's height smoothed over 256 blocks: up under ranges, down
  under the sea. It changes only which ores are the deepslate variant, not ore counts. It is held back because it
  moves the fantasy tier's floor plan, so Fantasy caves has to agree first.
- **The shared folder:** `ranges/native/continents/caves/`. It lives inside the map code so that `ranges-preview`
  (which includes `continents/mod.rs` by `#[path]`) renders and tests the same shapes without the engine.
  - `caves/mod.rs` is the small shared registration point: `tier_weight`, and a `fill(world, chunk-view)` that calls
    `upper::fill` and then `deep::fill`.
  - `caves/upper*.rs` belongs to this session; `caves/deep*.rs` to Fantasy caves.
  - `terrain.rs` gets one call at the top of `fill_proto`, and `ecology.rs` gets one branch in `field_value`.
  - The first phase-2 commit lands `mod.rs` with an empty `deep` stub, so Fantasy caves can cherry-pick it.
- **The preview tool:** `ranges-preview section … --caves` colours cave air by source (vanilla, karst, tube, ice,
  sea, hall, water table), and a new `slice <seed> y x0 z0 x1 z1 out.png` draws a top-down plane. The tool is shared,
  and whichever session lands first builds it.
- **Engine proof:** a new `cave_probe`, next to `pit_probe` and using the engine's own generator. It gives
  cross-sections of real chunks, entrance counts and ore counts.

## 3. The cave types, tied to the land

Every type is a pure function of the map (`Column`, the strata, peaks, glaciers, geothermal sites, streams), as
`carve.rs` is. Near terrain, the preview and the tests therefore agree. Each one runs only where its land is, so most
chunks do no extra work beyond the water table.

### 3.1 Karst: under calcite country

- **Where:** columns whose strata beds near the surface include calcite (`surface::ROCKS[3]`, the third bed kind
  in the temperate, cold and humid-warm suites; the dry and hot suites have none), with humidity over about −0.2.
  Karst needs water, so none forms in deserts.
- **Solution passages** follow the bedding, as real ones do along limestone bedding planes and joints.
  - On two or three bed levels about 12–20 blocks apart, passages run where a slow, ridged 2D noise is near zero
    (a maze of joint-guided passages).
  - They are 3–6 wide and 2–5 high, with round tubes at and below the water table and taller, narrow canyon passages
    cut down from them above it.
  - The levels step down toward the nearest valley, the way real cave levels track old river levels.
- **Chambers** where passages cross: 8–16 across.
  - Dripstone blocks and pointed dripstone (vanilla's) on the roof and floor.
  - Calcite flowstone on the floor and walls.
  - Still pools where a chamber dips under the water table.
- **Flooded chambers:** everything under the water table is water, as sumps (section 3.5).
- **Sinkholes:** the rare surface entrance.
  - At most one per about 256 × 256 blocks of karst.
  - Only on gentle ground (slope under 0.3), away from streams (`to_water` over 12), and over a passage within 20
    blocks.
  - A cover-collapse doline: a shallow funnel 8–14 across and 3–5 deep, its sides at the soil's own angle, with grass
    or moss down them and a throat 3–4 wide at the bottom. The throat drops at most 10 blocks onto a rubble and
    gravel cone in a chamber.
  - No sheer pit: the funnel is the edge you see first.

### 3.2 Lava tubes: from the volcanoes

- **Where:** each volcano from `peaks::volcanoes_near` (seed 20261112: inland at 1057 2601; islands at 6582 −1180,
  5610 1072 and −1582 6036). Each gets 2–4 tubes.
- **The path:** a tube starts under the upper flank (cone t about 0.3) and runs down the map's fall line, with a
  gentle meander. It ends between 1.2 and 1.6 cone radii out, on the land at the foot. On islands it stops 12 or more
  blocks short of the sea.
- **The depth:** the tube follows the ground 6–10 blocks down, roof to surface. That is real tubes' habit, and it
  keeps the roof whole.
- **The section:** a flattened ellipse 5–9 wide and 4–6 high, with a flat floor and a lava shelf (a 1-block bench
  along one wall).
- **The rock:**
  - basalt and smooth basalt lining the walls, 1 block thick;
  - blackstone patches;
  - a floor of basalt with magma-block spots.
- **Lava:** restrained, as at the craters. At most one walled lava pool, a few blocks across and 1 deep, at the
  vent end of each tube. No lava falls and no flowing lava. Magma blocks give the glow elsewhere.
- **Skylights:** the tube's entrances. Each tube gets 1–3 where the roof is thinnest, on the flank and never near
  the crater.
  - A collapsed hole 3–5 across, ragged-edged, over a rubble cone of basalt and tuff.
  - The rubble cone reaches high enough that the drop onto it is 4–6 blocks.
  - Many real tubes are entered only this way.
- **Interior:** always dry (above the water table). The tube's lower end may finish as a low collapse mouth in the
  foot slope.

### 3.3 Ice caves: under glaciers and cold peaks

- **Glacier caves:**
  - Under valley glaciers (`glaciers::ice` thick enough, its valley flag set), a meltwater tunnel runs along the
    glacier's bed from the snout upstream for 40–120 blocks.
  - The mouth is the classic portal at the snout, the entrance.
  - The roof and walls are packed ice with blue-ice bands in the ice itself. The floor is the rock bed, with a
    shallow stream on gravel that is the same water as the meltwater stream at the snout.
  - Where the map's ice is too thin to hold a 4-block tunnel with 3 blocks of roof, the tunnel stops.
- **Cold rock caves:** above the snow line (`surface::snow_line`) and under cold peaks, a cave's skin is iced within
  about 24 blocks of its mouth, applied to vanilla's caves and the halls alike.
  - Packed ice replaces 30–60% of the air-facing stone; blue ice is rarer, in the deepest pockets.
  - Water under the table is ice at its top block.
  - Snow layers lie on floors at the mouth.

### 3.4 Sea caves, expanded

- Today's sea caves stay as they are: a 6–16 block undercut.
- On about a third of them (a slow noise), a passage carries on from the back inland for 20–48 blocks.
  - It is 4–7 wide, and the roof falls from 6–9 down to 3.
  - The floor rises from y 58 under water to a small sand-and-gravel beach at the back, at y 63–64.
  - The sea fills it to y 62, so it is lit only from the mouth.
- They form only where the headland's rock holds 5+ blocks of roof the whole way, and they stop at any stream.
- No blowholes. A blowhole would be a pit opening to the sky.

### 3.5 A coherent water table

- **The surface:** a water-table height W(x, z) on a 16-block grid, cached the way the tiles are, and interpolated
  between grid points.
  - Near the water, W starts from the nearest stream, lake or sea level, found by a ring search over
    `cached_column`.
  - It rises under the land as a subdued copy of it: `W = W_water + k·(ground − W_water)`, with k about 0.25.
  - k drops to about 0.08 in karst, which drains well.
  - W is always kept at least `COVER` under the ground.
- **What it does (upper tier only, weighted by `tier_weight`):**
  - Any cave air below W becomes still water: vanilla's caves, the karst, the halls and the sea caves alike.
  - Vanilla aquifer water standing above W becomes air.
  - Under mountains W lies far down, so their caves are dry. Under lowlands, caves near the river level are flooded
    to the river's level.
- **Under the sea:** the sea's own flooding in `fill_proto` stays in charge; there the table is the sea.
- **Springs:**
  - Where W meets a valley side (a karst passage or vanilla cave at W within 3 blocks of a steep face over a
    stream), a small resurgence mouth opens 2–3 wide, with its water marked to pour out into the stream.
  - Where W steps between grid cells inside one connected passage, the upper water is marked to pour. That makes an
    underground waterfall, as the surface falls already do.
- **Risk:**
  - Static water that sits on a level step pours once it gets a block update.
  - Each step is one grid cell's difference, capped at 4 blocks, so the worst case is a short fall into the lower
    pool.
  - The ring search must be cached, or it costs tick time.

### 3.6 Cave size following the relief

- **Halls under high relief:** where the land's relief (max − min within 256 blocks) passes about 80, at most one
  big chamber per 128 × 128 cell.
  - A flattened ellipsoid 16–40 across and 12–30 high.
  - Its roof sits 30 or more under the surface, and its floor at least 12 above the tier line.
  - It has a breakdown floor: boulders of the strata's rock and gravel.
  - It links to the nearest vanilla cave by a short passage.
  - The hall's size scales with the relief.
- **Calmer caves under flat lowland:** vanilla's cheese is turned slightly down there through the same `cover`
  field (a deeper soft cover, 16–20 blocks under the plains). Lowland caves are then smaller and fewer.
- **The deepslate boundary:** see section 2. It is kept at vanilla's y 0–8 unless Fantasy caves agrees to the land
  following it.

### 3.7 Cave biomes: sulfur under the hot sites, dripstone in karst

- **The mechanism:** below the surface depth, `ecology::field_value` returns, in a few places, a code that
  `biome_source.rs` maps to a vanilla cave biome. It is the same mechanism Ranges' own surface biomes use, with one
  new entry per code.
- **Sulfur caves under geothermal sites:** from the cave depth down to y 8, within each site's reach
  (`geothermal::reach`), the biome is `minecraft:sulfur_caves`. Each site then asks the engine, as it does now, and
  finds sulfur caves under every patch. That closes the open "prefer sites over sulfur caves" ask in
  `features-geothermal.md`.
  - **Note:** sulfur caves' own vanilla features place `minecraft:potent_sulfur` (`sulfur_pool`). It is a gameplay
    block: nausea in a box over it, and it launches entities.
  - That block is vanilla's own, from vanilla's biome, so the rule allows it. Still, it would sit under every hot
    site, a few chunks each (sites are at most one per 2048² cell). Vanilla's sulfur caves elsewhere stay as they
    are, so the total grows by about 0.1% of chunks.
  - **Question for James:** sulfur caves under the sites as described (vanilla features included), or the sulfur
    stone and spikes only, without the pools of potent sulfur? The second means filtering `sulfur_pool` in Ranges'
    feature filter, which is easy.
- **Dripstone caves in karst:** in karst country, the passages' depths take `minecraft:dripstone_caves`. Vanilla's
  pointed dripstone and dripstone blocks then come from its own features, and the karst code adds only calcite
  flowstone.

### 3.8 Entrances

- **Allowed:**
  - hillside mouths (vanilla's, as tamed now);
  - sinkholes (karst only);
  - lava-tube skylights;
  - glacier portals;
  - sea caves;
  - resurgence springs.
- **Not allowed:** open pits on flat ground.
- **The count:** measured with `pit_probe` (deep openings, large openings, open shafts) against Ranges today. The
  target is no more than +20% openings per km² on average. Sinkholes and skylights are counted separately: sinkholes
  at most 1 per 256² in karst, and each tube's skylights at 3 or fewer.
- **Against vanilla:** the openings per km² are also compared with a vanilla world on the same probe grid, using
  `vanilla_hash`'s world. Vanilla has many more pits.

## 4. Ores and structures

**Ores** (26.3's placed features, read from the exported `worldgen/placed_features.json`).

| Ore | Height | Per chunk |
|---|---|---|
| coal | trapezoid 0..192 | 20 |
| coal | uniform 136..top | 30 |
| iron | trapezoid 80..384 | 90 |
| iron | trapezoid −24..56 | 10 |
| iron | 0..72 | 10 small |
| copper | trapezoid −16..112 | 16 + 16 large |
| gold | −64..32 | 4 |
| gold | 32..256 (badlands) | 50 extra |
| lapis | −32..32 | 2 |
| lapis | 0..64 | 4 buried |
| emerald | trapezoid −16..480 | 100 (mountain biomes) |
| redstone, diamond | deep tier | |

Granite, diorite and andesite blobs and the copper ore veins (noise router, roughly y 0–50) also lie in the upper
band.

- **Order:** all of it places after `fill_proto`, so the upper tier never removes an ore. What it can do is take away
  stone the ores would have replaced. That is what vanilla's caves do too.
- **The budget:** the carved volume added in the upper tier is kept under about 2% of its stone per chunk, measured.
  The basalt, calcite and ice linings (1 block thick) are counted with it, because ores replace only the stone and
  deepslate tags.
- **The check:** `cave_probe` counts every ore block per chunk over the probe grid, with decoration on:
  - Ranges with the upper tier;
  - Ranges with it off (`RANGES_CAVES=off`);
  - vanilla.

  The pass mark is each ore within ±3% of Ranges-off. Ranges-off against vanilla is reported too: today's ground is
  higher than vanilla's, so the upper-band ores already differ.
- **Structures:**
  - Mineshafts, strongholds and buried and trail structures place as structure pieces after `fill_proto`. They cut
    through our caves the way they cut through vanilla's, and are never suppressed.
  - On top of that, neither tier carves inside a structure's box. `fill_proto` can already see the chunk's
    structure starts: `ProtoChunk::structures()` (engine `generator.rs` ~866) lists every start whose pieces reach
    the chunk, with its box. Each block is checked against that list, which is exact within the chunk. This was
    found by Fantasy caves.
  - Trial chambers (y −40..−20) and the ancient city (y −27) are deep-tier ground.
  - Geodes (y up to 30, 1 in 24 chunks) are features and place after us.
  - `cave_probe` also lists the structure starts on the probe grid, Ranges against Ranges-off, which must be
    identical: starts don't read caves, so a difference would mean a bug.

## 5. Codex's Lost Realms (`gpt/lost-realms`, read-only)

- Its tower and shrines are placed at runtime on the surface (`tower.rs`, `shrines.rs`). A site needs dry support at
  every foundation column and at most 4 blocks of relief.
- Nothing of it is underground, so there is no shared code or shared depth.
- The one contact: a site's survey will skip ground over a sinkhole or skylight. Its foundation check already
  rejects air under a footprint, so no change is needed on either side.

## 6. Wilds ambience: a brief for the Wilds session (not built here)

Passive, without shaders, with CC0 recordings only. Ranges exposes what Wilds needs through `senses.rs`, as it does
for falls and volcanoes. **Built:** `Senses.cave` (`continents/caves/mod.rs` `Sense`) covers every cave within
`SENSE_REACH` (48 blocks) of the column:

- `lakes: Vec<([f32; 3], f32)>`: still cave water. The centre (with y at the water's top) and the reach in blocks:
  karst chambers under the table, and the sea passages.
- `openings: Vec<([f32; 3], f32, [f32; 3])>`: openings to the sky. The centre, the size, and the facing as a unit
  vector:
  - sinkholes and tube skylights face up;
  - sea passages face out to sea.
- `falls: Vec<([f32; 3], f32)>`: the springs within reach, each its lip and drop (2). The underground falls in caves
  aren't listed (section 0); Wilds finds them by their water.
- **What kind of cave the player is in:** ask `caves::sites_near(world, x, z, r)`. Each `Site` has a `kind` (karst,
  tube, ice, sea, hall; `Deep(n)` for the fantasy tier) and a box. A player inside no box is in vanilla's caves.

Wilds picks by the player's height: everything is per column, at every depth. Both tiers fill the same `Sense`, so
the fantasy tier's lakes and falls come through the same field.

What Wilds does with it:

1. **Dripping water and echo.**
   - Drip particles from ceiling blocks over still water and in karst. Vanilla's pointed dripstone already drips;
     Wilds adds drips from flat ceilings.
   - Sparse CC0 drip one-shots, denser in karst and absent in lava tubes.
   - The echo is a reverb send on cave sounds, scaled by the open volume around the player. This needs a check that
     Horizon's audio can do it; otherwise use dry plus a quiet delayed copy.
2. **Mist over underground lakes:** low, slow, translucent particle sheets a block over `lakes` water, with the
   steam visuals' technique. Thicker in cold and ice caves; none in tubes.
3. **Light beams through mouths and skylights:** additive, vertex-coloured quads from each `openings` entry, angled
   by the sun and faded by the time of day and the weather (Big Skies' cloud cover). No shaders.
4. **Underground waterfalls:** the surface falls' CC0 loop, low-passed and with more reverb, at `falls`, and
   quieter for small springs.

## 7. Off-game proof (phase 2)

Seed 20261112 throughout. The engine runs come from `python tools/build_modpack.py --probe --server-tick --tick-at
1957,1678 --tick-at 1219,2519 --tick-at 414,-2008 --tick-at 839,-9660 --cave-probe ranges/docs/caves-upper/engine`
on this branch's head (build 9). The caves-off tick runs are the same command run with `RANGES_CAVES=off`.

**Preview suite** (`cargo test --offline --release --no-fail-fast --manifest-path ranges/tools/preview/Cargo.toml --
--include-ignored`): 51 passed, 2 failed. The two failures are the known stale ones, `tile_golden` and ecology's
`palette_meets_the_brief`. The cave tests (`tests/caves.rs`) all pass, 9 of 9, plus one census run by hand:

- `tiers_hand_over_smoothly`: the weights sum to 1 and rise steadily from y −8 to 8.
- `caves_keep_their_cover_but_at_their_entrances`: no cut comes within `COVER` (12) of the ground, except at a
  sinkhole's throat or a skylight.
- `tubes_keep_their_roof_but_at_skylights`: at the inland volcano (1057 2601) and an island (814 −9725), every column
  of a tube keeps 6 or more blocks of roof, except within reach of a skylight.
- `no_cave_under_a_stream_or_under_the_tier_line`: nothing is cut within `SEAL` under a stream or below y 10.
- `sinkholes_are_rare_and_on_gentle_ground`.
- `the_table_follows_the_nearest_water`.
- `the_preview_block_agrees_with_the_spans`.
- `the_water_settles`: the water table over three windows; no still water over or beside air in the chunk, every
  lip and falling block on water, no drop over 4.
- `a_fall_pours_settled`: a cave built across a 4-block step of the table (448 −960, levels 70 and 66) pours over 5
  lips into the lower lake, every block settled.
- `falls_and_springs_census` (`--ignored`, run by hand): over 41,201 chunks (two dense windows of karst and hills,
  and every sixth chunk across 16 km), with the map's ground and streams and the tier's caves: 371 chunks with an
  underground fall, 14 with a spring (of 31 the map allows), and every block they set checked settled. (Vanilla's
  caves, which the engine adds, give the falls more room there.)

**Census** (`ranges-preview caves 20261112 -4000 -4000 4000 4000 --places`, 64 km²):

| What | Count |
|---|---|
| Karst | 8.8% of the land |
| Water table | 90.5% of the land |
| Sinkholes | 5 |
| Karst chambers | 527 |
| Lava tubes | 4 at the inland volcano, with 9 skylights (this census predates the island tubes: all 15 island volcanoes within 12 km have 1–3) |
| Halls | 232 |
| Sea passages | 37 |

Places to visit:
- a sinkhole at 1957 80 1678;
- a tube skylight at 1219 74 2519;
- a glacier cave at −2200 137 −3976;
- a hall at −2217 −3894.

**Renders.** Each preview render is drawn from the map alone: the tier's own caves, with no vanilla caves. Sections
are vertical, along the line given (one column a block along it). Slices are flat, at one y.

| File (`docs/caves-upper/`) | What | Pixels a block |
|---|---|---:|
| `tube-section.png` | across the inland volcano's tube at its skylight: 1179..1259 at z 2519, y 58..104. Only the skylight reaches the sky: the tube's left end stays 6 under the soil, with no opening there | 4 |
| `tube-along.png` | along a tube from its top: 1152 2598 to 1262 2458, y 50..115 | 3 |
| `tube-slice-76.png` | the inland volcano's tubes at y 76: x 980..1240, z 2440..2700 | 2 |
| `island-tube.png` | along a tube of the island volcano at 814 −9725: 842 −9700 to 843 −9630, y 40..110 | 4 |
| `sinkhole-section.png` | through the sinkhole at 1957 1678: 1903..2011 at z 1678, y 40..100 | 4 |
| `karst-slice-52.png`, `karst-slice-60.png` | karst about that sinkhole at y 52 and 60: x 1880..2040, z 1600..1760 | 2 |
| `sea-section.png` | along a sea passage from the sea in: −268 −558 to −330 −538, y 50..85 | 6 |
| `sea-slice-61.png` | that passage at y 61: x −360..−230, z −610..−480 | 3 |
| `glacier-section.png` | along a glacier tunnel to the ice's end: 380 −2006 to 445 −2008, y 262..305 | 5 |
| `glacier-across.png` | across it: 414 −2036 to 414 −1980, y 262..300 | 5 |
| `hall-section.png` | through a hall: −2290..−2140 at z −3894, y 60..150 | 3 |

The preview's colours:

| Colour | Means |
|---|---|
| pale blue | sky |
| brown | soil, the top 4 blocks of the ground |
| mid grey | stone |
| dark grey-blue | deepslate (under y 4) |
| pale yellow | karst air |
| orange | lava-tube air |
| violet | hall air |
| teal | sea-passage air |
| near-white | glacier-tunnel air |
| white | any other cave air |
| light blue | glacier ice |
| blue | water (the sea, streams, sea passages) |
| bright blue | the water table's lakes |
| bright orange | lava |
| dark grey | basalt (tube walls) |
| near-black | blackstone |
| gravel grey | gravel and rubble |
| sand | sand |
| green | grass and moss |

The engine's sections (`docs/caves-upper/engine/`, from `cave_probe`) are drawn from the engine's real, decorated
blocks, vanilla's caves included. Each is 3 pixels a block, along the line `cave_probe` prints:

- `tube.png`, `sinkhole.png`, `karst.png` and `hall.png`;
- `glacier.png`: along the longest glacier tunnel found;
- `glacier-across.png`: across that tunnel;
- `sea.png`: along the longest sea passage.

The engine sections' colours:

| Colour | Means |
|---|---|
| pale blue | sky |
| cream | underground air, any cave |
| blue | water |
| orange | lava |
| dark grey | basalt |
| light blue | packed ice and ice |
| deep blue | blue ice |
| white | snow |
| off-white | calcite |
| tan | dripstone |
| dark grey-blue | deepslate and tuff |
| gravel grey | gravel and cobblestone |
| sand | sand |
| green | grass and moss |
| brown | dirt |
| red | any ore |
| mid grey | stone and everything else |

**`features_probe`:** "vanilla after Continents: 24 of 24 chunks identical to vanilla first."

**`cave_probe`.** It measures 166 chunks: 60 on a land grid, 20 karst, 5 sinkhole, 15 tube, 4 island tube, 7
glacier, 9 sea, 10 hall, 10 table step, 10 spring, and 16 over real structure starts. Each is decorated in its 3×3
region, with structures on. "On" is the caves, "off" is `RANGES_CAVES=off` in the same binary, and "vanilla" is a
vanilla world.

| Per chunk | Vanilla | Off | On | On/off |
|---|---:|---:|---:|---:|
| coal ore, y ≥ 8 | 68.7 | 231.9 | 228.1 | −1.7% |
| copper ore, y ≥ 8 | 80.6 | 92.6 | 91.5 | −1.2% |
| iron ore, y ≥ 8 | 39.5 | 82.2 | 81.7 | −0.6% |
| lapis ore, y ≥ 8 | 8.1 | 8.9 | 8.7 | −1.5% |
| emerald ore, y ≥ 8 | 0.04 | 2.17 | 2.13 | −1.7% |
| gold, redstone, diamond, every ore under y 8 but coal | | | | ±0.0% |
| **all ores** | 337.7 | 551.9 | 546.3 | **−1.0%** |
| cave air, y ≥ 8 | 764 | 2456 | 2722 | +10.8% |
| cave water, y ≥ 8 | 1559 | 119 | 129 | +7.9% |
| cave lava, y ≥ 8 | 1.5 | 1.7 | 2.2 | +26% |

Coal under y 8 is the one ore row over ±3%: 0.81 to 0.75 a chunk.

- **Openings** (40,430 dry columns): 242 open columns against 202 with caves off; 71 openings against 64 (+11%,
  inside the +20% target); large openings 2 and 2.
- **Ways in, in the engine's decorated blocks** (build 14, `cave_probe`'s skylight check): **18 of 18 skylights**
  at four volcanoes, inland and island, are open from the sky down into their tube, the rubble cone's top 2 or more
  under the roof; **5 of 5 sinkholes** are open down into their chamber. Before the fix (review after merge 31ee379)
  none of the skylights was: four faults, each fixed and committed:
  - the rubble cone rose to 5 under the ground, above a tube's roof (6–9 under): it now stays 2.5 under the roof;
  - Ranges' detail step filled them as vanilla trap shafts (`detail.rs` `plug_shafts`): the tier's entrances
    (`caves::upper::entrance`) are now left alone, and no detail block is built in them;
  - the engine's surface is interpolated from a 4-block lattice and on a steep cone stood up to 8 over the map's
    ground, past the cut (ground + 2): the openings now cut to ground + 12 (`OVERCUT`; a cut takes only solid
    blocks, so it stops at the sky);
  - on a snowy peak the surface's snow block counted as ice, which cuts leave: a sinkhole's or skylight's cut now
    takes it.
  Openings after the fix: 70 against 64 with caves off (+9%); open columns 277 against 202.
- **Falls and springs, in the engine:** flowing water 47 blocks on against 4 off, falling water 70 against 4 (the
  4 are vanilla's own). **Fluid ticks scheduled: 283 on, 283 off**, so the caves' water schedules none.
  Postprocessing marks: 33,892 on against 33,206 off (+2%). The tier marks nothing (no `pour` call is made); the
  extra marks are vanilla's own generation marking fluids beside the extra cave air.
- **Still water underground beside air** (water that would move if updated): 226 on against 198 off. Most of it is
  vanilla's aquifers in both. The first engine run had 262 against 164: the cuts opened aquifer water. Every cut now
  leaves a block that would touch water or lava, and the table keeps its lakes off the chunk's edge.
- **Structures:** 16 chunks over real starts (41 mineshafts, 27 ancient cities, 12 trial chambers, a trail ruin, two
  villages, a camp, ruins, portals and a shipwreck reaching the probe's chunks). The structures are the same on and
  off. Of 846,225 blocks inside their boxes, one differs: an open block at −1918 5 −3989 with the caves on. The
  tier's own writes (the fill and the decoration) all skip every structure box. That block is in the band where the
  cave biome changes, so it is most likely a vanilla cave plant placed differently there (the probe counts plants as
  open). That is not verified block by block.
- **Time:** a decorated region takes 290.8 ms on and 243.4 ms off, against 68.6 ms for vanilla. That is with
  structures on, and the structure chunks (ancient cities, trial chambers) are heavy.

**Server tick** (60 s a mode; 2401 chunks generated round the point). "Skies' work" is Big Skies' climate read on
the server thread.

| Run | Caves on: max | p99 | Caves off: max | Over 50 ms | Worldgen (on) |
|---|---:|---:|---:|---:|---:|
| spawn | 3.4 ms | 0.9 ms | 3.2 ms | 0 | 3.22 s |
| karst, 1957 1678 | 3.0 ms | 0.7 ms | 3.1 ms | 0 | 3.07 s |
| tubes, 1219 2519 | 5.6 ms | 1.1 ms | 3.1 ms | 0 | 2.99 s |
| glacier, 414 −2008 | 3.4 ms | 1.0 ms | 4.2 ms | 0 | 3.87 s |
| island tube, 839 −9660 | 5.3 ms | 1.5 ms | 2.9 ms | 0 | 3.04 s |

**The 33 ms tick was the caves'.** The worst tick in the earlier runs, 33.9 ms, was at spawn. With
`RANGES_CAVES=off` the same site's worst was 3.2 ms, and every site's 2.9–4.2 ms, against 26–48 ms with the caves
on. Big Skies' climate read went through the cave biome, and the cave biome chose geothermal sites on a cold
thread. Now the cave biome answers nothing on the pack's read-only reader (Big Skies wants the land's climate) and
is only asked for blocks from y 0 to 20 under the ground.

The first build also failed this check, on worldgen: 30 s at spawn and 5 ticks over 50 ms (worst 158 ms). The tube
lookup asked `peaks::volcanoes_near` for 1400 blocks round each chunk, which chose up to 50 volcano sites a thread.
Tubes now look up only their own volcano cell (`peaks::volcanoes_in_cell`) and end at its edge; offline that takes
5 ms for the 2401 chunks round spawn, from 22.8 s.

What the upper tier costs offline, per chunk on one thread:

| Part | Cost |
|---|---:|
| Preparing the shapes | about 0.1 ms |
| The column spans | about 0.1 ms |
| The water table and the cave biome | about 0.2–0.3 ms |

## 8. What can't be done, or is weak

- **Springs are rare.** Ranges' streams mostly lie in gentle valleys, and a spring needs a bank 5 over the stream's
  water within 3 blocks: about 14 in 41,201 sampled chunks of the model. Underground falls are common (about one
  chunk in a hundred, more in karst). Neither has been seen in game.
- **The water table's own falls** (a cave across a step of the table) are built and tested, but rare: none in the
  census.
- **Vanilla's own caves aren't reshaped one by one.** They are only lidded (as before), flooded at the table and
  iced in cold country.
  - Aquifer water is never removed.
  - Lowland cheese isn't turned down.
- **One block in a structure box differs** between caves on and off (section 7), likely a vanilla cave plant in the
  changed cave biome. Not checked block by block.
- **Glacier tunnels show in pieces in a flat slice**, because the tunnel follows the sloping bed. The sections along
  and across them (`glacier-section.png`, `glacier-across.png`, and the engine's `glacier.png`) show them whole.
- **Island tubes are short, steep chutes.** An island's dry land is a narrow ring, so its 1–3 tubes are 6–15 steps
  long and fall up to 4 a step.
- **Halls are not linked** to vanilla's caves. Each has one exit passage, which may end blind.
- **Echo** depends on what Horizon's audio supports. That is for the Wilds session to find out.
- **Shared script, noted for the merge:** Fantasy caves' `--caves-probe` and this branch's `--cave-probe` add lines
  at the same places in `tools/build_modpack.py`. It's a small textual conflict.
