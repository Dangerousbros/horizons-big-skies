# Fantasy caves for Ranges worlds: design (phase 1) and the deep tier as built (phase 3: regions)

Branch `claude/ranges-caves`, from `claude/modpack-synergy` e6ba224, merged up to e2773ec. Sections 1 to 8 are the
design James approved, with his picks. **Section 9 is what was built, and its proof.**

James's ask: "copper caves with ancient gear structures, mushroom caves full of spores and glowing emissive,
underwater rivers which actually flow, giant crystal caves of amethyst and tinted glass and expand on the existing lush
caves and deep dark with variation and new features. The same rules apply, no new blocks, passive visual effects and
audio only for ambience and care in what we change about vanilla ore generation."

**Tiers (agreed with the upper-caves session, `claude/ranges-caves-upper`):** James wants the caves tiered: "surface
entrances aren't too unusual its only deeper than things get wacky".

- **The natural tier** belongs to the upper-caves session. It runs from the surface down to y 8: karst, lava tubes, ice
  caves, sea caves, the water table, and the sulfur caves under the geothermal sites.
- **The transition** runs from y 8 to y −8. The natural tier fades out and the fantasy tier fades in, by a smoothstep,
  through the shared `caves::tier_weight(y)`. Only passages and sparse hints go in this band: a little lichen, a copper
  stain. No set pieces.
- **The fantasy tier** is this branch. It lies below y −8, down to bedrock: the deepslate world. It never reaches the
  surface or the natural tier.

The band lines up with vanilla's deepslate change (y 0 to 8). Because the line is fixed in y, under mountains the
natural tier is simply taller.

**Handed to the upper tier:**
- the lush sinkholes and anything else that opens to the sky;
- the river mouths into sea caves;
- links to surface springs and hot springs.

**Shared code:**
- **`continents/caves/mod.rs`** is owned by the upper-caves session. It holds `tier_weight`, a per-chunk fill and
  per-block lookup, one decoration-time feature, each tier's `sites_near`, and one combined `Senses.cave` for Wilds.
  Each tier keeps out of the other's chambers in the band through `sites_near`.
- **`continents/caves/deep*.rs`** is this branch's.
- **`continents/caves/upper*.rs`** is theirs.
- **`terrain.rs`** gets one call in `fill_proto`.

**Preview tool:**
- They build `section` and `slice at y`.
- This branch adds the in-cave view and the engine `volume` dump on top of theirs.

Where the text below says otherwise, the tiers win.

**In short:**
- The caves are built during terrain generation, in the place where Ranges already cuts volcano craters block by block.
- Each cave type is a set of planned *sites*, worked out from the map the same way in every chunk.
- No biome changes, so mob spawns, structure placement and strongholds stay vanilla.
- Vanilla's ores are placed after the caves, at their usual depths and amounts. The only added ore is a capped amount of
  copper ore in copper caves.

## 1. How caves are made now

Under the map's ground, everything is vanilla's, driven by the map's values:

- **Shape.** A Continents world runs a copy of vanilla's overworld noise settings, `ranges:continents`. Its density
  functions are vanilla's own (`terrain.rs` `definition`), with three changes:
  - the ground and climate are read from the map;
  - the big "cheese" caves are kept `COVER` = 12 blocks under the map's ground (`min(sloped_cheese, cover)`);
  - the cave entrances get a *throat* (`THROAT`), so they open as narrow mouths.

  Spaghetti and noodle caves, aquifers, and the carvers (`cave`, `cave_extra_underground`, `canyon`) are vanilla's.
- **Cave biomes.** These come from vanilla's multi-noise picker (`worldgen/biome_parameters/overworld.json`), using
  the map's climate values. Those values are the same at every depth of a column. The `depth` value follows the map's
  ground through vanilla's `offset`. The 26.3 entries are:

  | biome | chosen where |
  |---|---|
  | `lush_caves` | humidity 0.7–1.0, depth 0.2–0.9 |
  | `dripstone_caves` | continentalness 0.8–1.0, depth 0.2–0.9 |
  | `sulfur_caves` | continentalness −0.19–0.55, erosion 0.45–1.0, weirdness −1.1 to −0.85, depth 0.2–0.9 |
  | `deep_dark` | erosion −1.0 to −0.375, depth 1.1 |

  In Ranges, humidity is the rain ranked into bands, continentalness is the distance to the sea, and erosion and
  weirdness come from the map's own fields. So lush caves lie under the wet west-facing country, and dripstone under the
  land farthest from the sea.

  One side effect: Ranges' *rule* biomes (riverwood) are chosen by a temperature code with any depth, so under them
  there are no cave biomes. That is how it is now, and this design doesn't change it.
- **Ores, geodes, dungeons and sculk.** These are each biome's vanilla decoration steps, run after the terrain.

### Where a cave layer can hook in

| Hook | When it runs | Used for |
|---|---|---|
| **`fill_proto`** (`terrain.rs`; the RETURN on `GeneratorWorker::generate_proto`) | After vanilla's noise, aquifers, surface and carvers. Before decoration and structures. One chunk at a time, block-exact. | Cutting each cave's volume, its walls, floors, water and set pieces. This is where the crater cut is (`peaks::crater_column`). |
| **A Ranges placed feature** `ranges:ground/caves` in the `underground_decoration` step of every biome. It is added the way `DETAIL` is added in `with_trees`, then built in `hooks/feature_terrain.rs`. | Decoration, after the ores. It can read and write the 3×3 chunks round it. | Anything that must sit on finished walls: glow lichen, hanging roots and vines, the sculk fringe, buds on faces. |
| **`Senses`** (`continents/senses.rs`, read by the bridge) | The game's window tick | Telling Wilds which cave is round the player (section 6). |
| **`flow.rs` and the glue's current** | Drawing and the window tick | The underground rivers' drawn current and push (section 2.3). |

The map side goes in **new files**: `continents/caves/` (the site plan, shapes and block choice, as pure functions
shared with `ranges-preview`). The edits to existing files are a few lines each:
- `terrain.rs`: the call in `fill_proto`, the feature name, and one push in `with_trees`;
- `feature_terrain.rs`: the dispatch;
- `senses.rs`: one field;
- `flow.rs` and `glue.rs`: a y-band for the current.

The plan is global and deterministic, like the craters'. A chunk asks which sites reach it, and writes only its own
blocks. A gear that spans four chunks is written by four chunks, which never disagree.

**What the cut overrides.** It writes after vanilla's caves and aquifers, so inside a site's volume our blocks win. At a
site's edge, any vanilla cave or aquifer water that touches our water is sealed with the local stone. `fill_proto` already
does this beside the sea (its step 7). Structures place after `fill_proto`, so their blocks always win over ours
(section 4).

## 2. The cave types

### Siting (all types)

- **Candidates.** There is one candidate site per 1024-block cell, jittered. Each candidate takes a type from the ground
  above it and the rock under it, or none.
- **Rejections.** A candidate is dropped if any of these hold:
  - it lies within 48 blocks (sideways) of the sea;
  - it comes within `COVER` + 8 = 20 blocks of the map's ground. The only openings are the ones named below;
  - it overlaps a vanilla cave biome volume it would clash with, predicted from the map's climate and vanilla's
    parameter list, as the preview's `biomes.rs` already does for the surface. Lush and deep dark are their own types;
    sulfur caves are always avoided;
  - it is within reach of a structure (section 4).
- **Rate.** About 60% of land cells pass. That gives roughly 100 sites per 16 km tile, about one within 600 blocks of
  anywhere. Measured per tile and tunable.

| type | share | depth (y) | under what surface |
|---|---|---|---|
| Copper caves | 25% | −56 to −8 | hills and mountains (ground 40+ over the sea), strata country first |
| Mushroom caves | 20% | −48 to −8 | wet lowland: humidity bands 3–4, forest, swamp and riverwood ground within 300 blocks of a stream |
| Crystal caves | 15% | −60 to −16 | high rock and the volcanic and geothermal country (`peaks`, `geothermal`) |
| Underground rivers | 25% | −56 to −8, falling downstream | self-contained: a spring out of the rock, then a run, then a sump (2.3) |
| Lush and deep dark variants | 15% | inside their vanilla biome, below y −8 only | wherever vanilla puts those biomes |

### 2.1 Copper caves: the old works

**Shape.** A chain of 2–4 chambers, 25–60 across and 15–35 tall, joined by passages 5–8 wide. The walls are stepped and
blocky, like worked rock. One chamber is the **gear hall**, 40–60 long.

**Walls.**
- Tuff and deepslate, with bands of copper ore in the walls.
- Weathered and oxidized cut copper, laid as worn facing in panels, not solid shells.
- Copper grates as catwalks over a drop in the gear hall.

Oxidation follows the damp: oxidized near drips and water, exposed or weathered higher up and dry. About a third of the
pieces are waxed, at the same stage, so the place keeps its look. The unwaxed pieces age further in play, as vanilla
copper does.

**The ancient gears** are machinery set half-buried in the walls, built only from vanilla blocks:
- **Wheels.** Gear wheels of radius 5–11, standing upright. The rim is cut copper; the teeth are chiseled copper and cut
  copper stairs every 3–4 blocks; the spokes are copper bars; the hub is chiseled copper.
- **Mounting.** Each wheel is sunk 30–60% into the rock.
- **Trains.** One hall has a train of 2–3 meshing wheels of different sizes, the teeth interlocking where they meet.
- **Axles and fittings.** Axles are lightning rods laid end to end (axis-oriented), or copper chain. Lit copper bulbs
  are set in the hubs; their stage gives light 15, 12, 8 or 4, a built-in glow. Copper lanterns hang on copper chain,
  with a few copper torches.

Gears are only seen, never turned: nothing moves and nothing is powered.

**Not used:**
- **Copper golem statues.** A statue can be brought back as a copper golem, which would add mobs.
- **Copper chests.** Golems sort into them, and any container falls under the structures rule.

No chests or spawners are proposed. A machine hall with one vanilla-loot chest is possible later, if James asks.

**Copper as a resource, per cave:**

| block | cap per cave | what a player gets |
|---|---|---|
| copper ore (added) | ≤ the vanilla copper ore of the chunks the cave spans, measured (a cave spans about 15–25 chunks) | at most double the local copper. Copper ore drops 2–5 raw copper |
| cut copper, slabs and stairs, chiseled copper, grates, bars, chain, lightning rods | ≤ 500 blocks together | these have no vanilla recipe back to ingots (to be checked against the game's recipes) |
| copper bulbs | ≤ 8 | light sources, no route back to ingots |
| full copper blocks, raw copper blocks | **none** | a copper block gives 9 ingots |

So a cave adds copper ore at most equal to what vanilla already put round it. The decoration can be mined, but not
smelted or crafted back into copper.

### 2.2 Mushroom caves: the glowing grove

**Shape.** One great chamber 50–110 across and 18–40 tall, with a domed roof, a few side grottos, and a floor that
undulates in shallow terraces.

**Floor.** Mycelium, with mud in the hollows, patches of podzol and rooted dirt, and small red and brown mushrooms.

**Giant mushrooms.** 4–12 per cave, built block-exact. They are larger than vanilla's huge mushrooms:
- stems of `mushroom_stem`, 2–3 thick and 8–22 tall;
- caps of red or brown mushroom block, 7–17 wide;
- shroomlight set in the gills under the caps, and hanging in clusters from the roof;
- `shelf_mushroom` on the stems and walls;
- a few small "toadstool" rings.

**Walls and roof.**
- Glow lichen over a share of the walls (light 7).
- A few spore blossoms on the roof. Vanilla's own spore blossom already draws falling spore particles without shaders.
- If James wants it: sparse pale moss carpet and pale hanging moss in one grotto.

**Light budget.** The cave should read as lit by its fungi, with dark between the caps. Light reaches 15 only at the
shroomlights. About half the floor stays at light 0.

**Spawns.**
- The biome is left as vanilla's, so the spawn list doesn't change. The `mushroom_fields` biome is never used: it
  has **no monster spawns at all**, and its list is the only thing that spawns mooshrooms.
- Mycelium doesn't change spawns. Mooshrooms need the mushroom fields' list; monsters spawn on mycelium in the dark
  as on stone.
- The glow does cut monster spawning on the lit floor, as glow berries do in lush caves and torches do anywhere. The
  dark floor left will be measured, with a target of 40% or more.
- Mycelium spreads and small mushrooms spread by vanilla's own rules. That is vanilla behaviour, not a change.

### 2.3 Underground rivers that flow

**Course.** Each river is a channel from somewhere to somewhere:
- **Head.** A rising spring out of a crack in the wall, or a fall out of a shaft from a higher chamber.
- **Run.** 200–900 blocks under the land, falling 10–40 blocks. Its level steps down in whole blocks, like the surface
  streams.
- **Mouth.** *(Tiers: in the fantasy tier the mouth is a sump below y −8. The two mouths below now belong to the
  upper tier. A deep river may later rise to meet a water-table point that the upper tier publishes in the band.)* One of two:
  - a **resurgence**: a flooded sump rising to the head of a surface stream (`landform::spring_near`). The stream on
    the map then visibly starts where the underground river comes up;
  - a **sea cave**: the channel comes out at sea level in a cliffed coast.

**Channel.** 3–7 wide and 2–3 deep, in a tunnel 6–14 tall. Gravel and sand bars, and a dry ledge on one side to walk
on.

**Hot springs.** Where a course passes within reach of a geothermal site, it gets a warm stretch:
- magma blocks *beside* the channel, never under the water, so there are no bubble columns pulling players down;
- calcite crusts;
- steam mist in Wilds.

No potent sulfur.

**Making it actually flow, without fluid ticks.** Vanilla flowing water loses a level each block and stops after 7
blocks. A real flowing river would need a 1-in-7 slope and would tick whenever disturbed. So the river is built in two
parts:
- **The runs** are still water source blocks, like the surface streams. The water is drawn moving downstream: `flow.rs`
  draws flowing water's texture turned along the current, without shaders. The water pushes the player and boats as
  the surface rivers do (the glue's `PUSH_PER_SPEED`). Both now read the map's 2D current. They get a y-band, so the
  current applies only inside the river's own water, not to a surface stream overhead.
- **The cascades** (drops of 1–4 blocks) are real vanilla falling and flowing water. Their settled states are worked
  out ahead and written already settled, so no fluid tick is scheduled. A cascade only ticks if a player breaks or places
  something there.

So the water really moves where it falls, looks like it runs and carries you everywhere else, and costs no fluid ticks.
That will be checked with `fluid_probe`: the scheduled fluid ticks after generation in river chunks should be zero, and
`--tick-at` at a cascade.

### 2.4 Giant crystal caves

**Shape.** A giant geode: a chamber 30–70 across, an ellipsoid with lumps.

**Shell.** Layered like a vanilla geode:
- smooth basalt outside, 2–3 thick;
- calcite, 1–2 thick;
- amethyst block inside.

There is an occasional cracked gap where a passage enters.

**Crystals.**
- Giant spires of amethyst block, 2–5 thick and 8–30 long, leaning from floor and roof. Some are cored and capped with
  tinted glass, so they read as prisms.
- Amethyst clusters and buds over the inner faces. Clusters give light 5; large, medium and small buds give 4, 2 and 1.
  So the cave is self-lit at a low, violet level.
- A still pool on the floor, with crystals standing in it.

**Budding amethyst is a renewable source**, so it is kept near vanilla's geode rate: **at most twice the budding blocks
of an average vanilla geode per crystal cave**. That average will be measured from vanilla's `amethyst_geode`, whose
inner layer is about 8% budding. Everything else is plain amethyst block.

Crystal caves are about 15 a tile, against vanilla geodes at about 1 per 24 chunks. So the world-wide budding total
rises by well under 1%.

Vanilla's own geodes still place in their usual step, unchanged.

### 2.5 Lush caves and deep dark, expanded

These go only inside the biome vanilla already chose there. The biome is unchanged, so vanilla's own decoration still
runs as well.

**Lush caves:**
- **Hanging gardens.** Rooted-dirt plugs in high ceilings, with curtains of hanging roots, cave vines with glow berries,
  azalea and moss on ledges.
- **Dripleaf lakes.** Clay-floored pools, 1–2 deep. Big dripleaf stands in them as stepping platforms, with small
  dripleaf at the edges.
- **Root-filled sinkholes.** A shaft up to daylight, rimmed with rooted dirt and moss, with roots hanging down it and a
  moss and azalea mound under it.
  - These are the one feature that **opens the surface**: at most 7 wide, only in a gentle hollow, never within 24
    blocks of water.
  - They touch the terrain session's ground, so they are **off until James and the terrain session agree**.
  - *(Tiers: sinkholes now belong to the upper-caves session.)*

**Deep dark:**
- **Crevasses.** Rifts 3–6 wide and 20–40 deep in the deep dark floor, lined with sculk and veins, with a few sculk
  sensors.
- **Sculk-wrapped ruins in other shapes.** A collapsed colonnade, a broken arch, a sunken stair, built from deepslate
  bricks and tiles, cracked, under sculk.
- **The sculk fringe.** Sculk and sculk veins reaching 8–24 blocks out from the deep dark's edge into the caves beside
  it, thinning out. It is laid at generation, not grown in play.

Not added:
- **Sculk shriekers.** A shrieker that can summon would add wardens.
- **New catalysts.**

Deep dark spawns nothing at all. The fringe outside it is plain blocks and changes no spawn list.

**Ancient cities are untouched.** No variant piece comes within 64 blocks of an ancient city's start. The starts are
worked out from vanilla's `ancient_city` structure set placement for the seed (section 4).

## 3. Ores

- Vanilla's ores are placed in `underground_ores`, after `fill_proto`. The biomes don't change, so every ore's depth
  range, count and size is vanilla's.
- Ore features replace only stone and deepslate (`stone_ore_replaceables` and `deepslate_ore_replaceables`). They never
  overwrite the caves' copper, amethyst, calcite or mushroom blocks.
- The caves do remove rock, as vanilla's caves do. Target: under 0.3% of the stone volume of a tile under y 50.
  Diamonds, ancient debris, redstone, lapis, gold and emerald lose at most that share, and gain nothing.
- The **only added ore is copper ore in copper caves**, capped as in 2.1.
- No other ore is used as decoration.
- Nether ores and ancient debris are untouched: the Nether stays vanilla.

**Proof (phase 2).** An ore census probe: each ore counted over the same chunks with the cave layer on and off (a
`RANGES_CAVES=off` switch, like `RANGES_FLUIDS`). The cave chunks and a whole-tile sample are reported separately.

## 4. Structures

| structure | why it stays put and findable |
|---|---|
| strongholds (and eyes of ender) | Placement is by seed and by biome. No biome changes, so the rings and positions are the same, and eyes lead to the same place. |
| mineshafts, trial chambers, ancient cities | Placed by seed and biome, unchanged. Their pieces are written after `fill_proto`, so they always win over the caves. |
| ancient cities | Kept 64+ blocks clear of all cave work, as in 2.5. |
| geodes, monster rooms | Vanilla's decoration steps, unchanged. A geode may form inside a cave site, as vanilla's do in caves. |

So that the caves don't run through structures:
- sites are skipped within reach of starts of the random-spread sets: trial chambers (spacing 34, separation 12) and
  ancient cities (spacing 24, separation 8). Those are computed from the seed as vanilla does;
- strongholds are biome-biased rings. A site under a stronghold's chunk is skipped if the decoration step can see the
  structure start (phase 2 checks whether the proto chunk exposes its starts). Otherwise the stronghold's pieces simply
  overwrite the cave, as they do vanilla's caves.

**Proof (phase 2).** For 20 seeds, the locate positions of every overworld structure with the cave layer on and off
must be identical.

## 5. Lost Realms (`gpt/lost-realms` 7e92b56, read-only)

Lost Realms has no worldgen. Its tower (`ruin.rs`, `tower.rs`) and shrines (`shrines.rs`) are placed at run time, on
the surface, in loaded chunks. They survey the `WorldSurface` heightmap for dry ground with at most 4 blocks of relief.
Nothing of it is underground today, so there is no overlap.

**The one touch point.** A lush sinkhole is an opening in the surface. Lost Realms' survey would already turn it down
(relief, open drop), and sinkholes are off by default.

**If Lost Realms adds underground dungeons**, the two can stay apart through one public query: `caves::sites_near(x, z,
r)` in `horizon_core::ranges_continents`. Its dungeon picker can avoid our volumes. Codex shouldn't have to read our
internals.

## 6. Wilds ambience: a brief for the Wilds session

This is a brief for the Wilds session, not work for this branch. Passive visuals and sound only, no shaders.

**What Wilds can read.** The biomes don't change, so Wilds can't tell these caves by biome. Ranges adds `Senses.cave`
(see the table below).

**`Senses.cave` fields:**

| field | meaning |
|---|---|
| `kind` | copper, mushroom, crystal, river, lush variant, deep dark variant, or none |
| `inside` | 0–1, how far inside the site's volume the player is |
| `water` | for rivers: the nearest channel's point, level, current and width |
| `cascades` | for rivers: the nearest cascades with their drop |
| `glow` | the main emissive colour |

Wilds' existing `habitat.rs` cave kinds stay for vanilla's caves.

**Effects for each cave:**

| cave | visuals (self-lit motes, drawn without shaders, like Wilds' existing motes) | sound (CC0 recordings only) |
|---|---|---|
| copper | dust drifting in the bulbs' light; a slow drip glint near the oxidized walls | deep metal creaks and ticks, one-shots every 20–60 s; drips on metal |
| mushroom | **spores**: slow, glowing, drifting motes in pale teal and orange, thick under the caps, sinking and swirling. These are the cave's signature. | a soft, damp hush; occasional "pops" and drips into mud |
| underground river | **mist** over the water, thicker at cascades; spray at the falls | the river's rush, loudness from width and current, echoing; the falls' roar by drop |
| crystal | glints: pinpoint sparkles on crystal faces near the player; faint violet motes | crystal hum, a soft tonal bed, and rare chimes. It must be a *recording* (glass, singing bowls, struck crystal), not synthesised. |
| lush variants | pollen and spores in sinkhole light; dust in **shafts of light** under sinkholes | dripping, distant water; birds faint down a sinkhole |
| deep dark variants | very sparse dark motes; nothing bright | near silence, a low rumble, far sculk clicks (vanilla's own sculk sounds play too) |

**Sounds needed.** None is on disk today:
- metal creak and groan;
- drips on metal and into mud;
- underground river rush, as a cave or tunnel recording;
- crystal or glass chime and hum.

Each needs a CC0 source that James approves before it is downloaded. The Wilds session should shortlist sources, as
it did for the river sounds, and ask.

## 7. Off-game proof: the preview tool and probes

`ranges-preview` reads only the map today: top-down views and a side `section` of ground, water and arches. Vanilla's
caves aren't in the map, so it can't show them. Two levels of proof:

**The plan, fast (in `ranges-preview`, using the shared `continents/caves`):**
- **`caves map SEED X Z SIZE`**: sites, types, river courses and cascades over the relief, for siting and rarity.
- **`caves section SEED X0 Z0 X1 Z1`**: a side slice of the cave layer's own blocks, coloured by block, with the map's
  ground over it.
- **`caves view SEED X Y Z YAW PITCH`**: a view inside a cave. It is a software voxel ray-cast of the planned blocks,
  lit only by the emissive blocks at their vanilla light levels, so it shows what the cave looks like with no shader. A
  frame for each type.

**The engine's own blocks, true (in the probes, release, no game launch):**
- **`fluid_probe ... volume X Y Z R`**: generates the region with the engine (noise, aquifers, carvers, `fill_proto`,
  decoration, structures) and dumps the blocks. The same ray-caster renders that dump. This shows our caves with
  vanilla's caves, ores and structures round them, as the game builds them.
- **Ore census**, structure locate comparison, and scheduled fluid ticks after generation (sections 2.3, 3 and 4).
- **`features_probe`**: 24/24 (vanilla worlds are untouched: the layer runs only in a Continents world, as the crater
  cut does).
- **`--tick-at`** inside one site of each type: no tick over 50 ms.
- The preview suite, plus new tests: plan determinism across chunk borders, caps (copper, budding, light), and no site
  within reach of the sea, the surface or a structure start.

## 8. What can't be done, or is weak

- **No cave biomes of our own.** New biomes would change spawns: a copy of a vanilla cave biome swaps the local spawn
  list, and the mushroom fields remove monsters entirely. So the caves are blocks, not biomes. The F3 screen shows the
  vanilla biome, and Wilds needs the new `Senses.cave`.
- **"Actually flows" is a hybrid.** Fully vanilla flowing rivers would be 1-in-7 staircases that tick when disturbed.
  The runs are still water drawn and pushing as currents; only the cascades are real flowing water. If James wants
  more real flow, short stepped "cascade rivers" can be all flowing water, at the cost of steep gradients.
- **Sinkholes touch the surface.** They are off until James and the terrain session agree.
- **Glow lowers spawns locally.** This is unavoidable with self-lit caves, and the same as lush caves. It is measured
  and kept to a dark-floor target.
- **Structures at generation: settled.** `fill_proto` can see them. `ProtoChunk::structures()` (`generator.rs`) lists
  every start whose pieces reach the chunk, with its bounding box, before `fill_proto` runs. Both tiers skip every block
  inside those boxes. Only a chunk's own list is visible, so a whole site is not dropped. Its blocks inside a structure
  are left out, and the structure's pieces, written later in decoration, fill them.
- **Generation cost.** The cut runs on the generation threads, once per chunk with sites. It is cheap per block, like
  the crater cut, but it will be timed in the chunk-generation and tick runs.
- **Copper recipes** (no route back to ingots) and the budding count of a vanilla geode are stated from vanilla
  knowledge. They are to be measured and checked against the game's data in phase 2.
- **The terrain session keeps changing the surface.** Sites read the map's height and water through the same `World`,
  so they follow it. The test pins only invariants, never coordinates.

## 9. The deep tier as built (phase 3: regions)

James played build 50ff1db and found the deep caves "way way to small and rare", looking "more like structures than
cave biomes". The crystal and lush caves looked like vanilla's but bigger, the mushroom cave lacked oomph, and copper
should change the caves round trial chambers instead of being "a big square with some gears in it". The rivers looked
great but were rare.

This pass makes the deep caves **regions**:
- cave biomes hundreds of blocks across, restyling vanilla's own caves;
- each (except copper) with a colossal cavern at its heart.

The code is in `continents/caves/deep/`:
- `region.rs` (new): where the regions lie, and the restyling of vanilla's caves inside them.
- `cavern.rs` (new): the heart caverns.
- `mod.rs`:
  - the fill, in this order: restyle, then hearts, then sites;
  - the senses;
  - the cell grid, which now holds only the rivers and the deep dark's rifts.
- `river.rs`: more rivers, and longer ones.
- `rooms.rs`: cut down to what the rifts still use. The old geode, grove and copper works are gone.
- `variants.rs`: the deep dark rifts and the sculk fringe. The old lush garden is gone.

The shared `continents/caves/mod.rs` was not touched.

### The regions

- **Lush, crystal and mushroom regions.**
  - They lie on a jittered grid of 512-block cells. 85% of cells try for one, at up to four spots, each of which must be:
    - over land at least 120 blocks from the sea;
    - under ground of y 40 or higher;
    - clear of vanilla's deep dark.
  - Each region picks its kind from the ground over it:
    - crystal under high and volcanic country;
    - mushroom and lush under wet country;
    - lush four times as likely where vanilla's lush caves lie.
  - A region's radius is 170–230 blocks. Its edge is warped by noise (up to 18% of the radius) and blends out over 48 blocks.
- **Copper regions.** One lies round every trial chamber, using the chamber starts vanilla's own placement gives from the seed. A start is skipped where the engine may find the deep dark at the chamber's height (y -40 to -20): the deep dark is the only overworld biome that refuses a chamber, so no copper region is styled round a chamber that is never built. It reaches 150 blocks from the start, blending out the same way. Where a copper region overlaps another region, the stronger wins, and copper wins a tie.
- **Where nothing is restyled.**
  - Under vanilla's deep dark.
  - Under vanilla's lush caves, for any region except a lush one.
  - Within 3 blocks of any structure piece's box (trial chambers, mineshafts, strongholds, ancient cities).
  - Above y -10. The restyling also tapers out over the 8 blocks under that.

### The restyling of vanilla's caves (`region.rs`)

It runs on every chunk of a region, as the chunk is generated (after vanilla's noise, aquifers and carvers, before any
feature). It reads the chunk from y -55 to y -10, then does four things.

1. **Widens the caves.** A solid block 1–3 steps from the air becomes air, by a lumpy 3-D noise scaled by the region's strength. It is left alone if any of these hold:
   - a fluid lies within 2 blocks (so no aquifer drains in);
   - it is ore, or another structure's block;
   - it is in a structure's margin.
2. **Restyles each surface** (a floor, vault or wall block facing the air), dithered by the region's strength, so the edge blends. Only plain ground is replaced (stone, deepslate, tuff, dirt and the like). Ore and structure blocks never are.
   - **Lush:**
     - Floors: moss over rooted dirt, with clay by water, and moss carpet, azalea, grass, ferns.
     - Vaults: moss and rooted dirt, hung with roots and glow-berry vines. High vaults (more than 7 blocks of air under them) carry glowstone and shroomlight clusters.
     - Walls: moss, with glow lichen.
     - Now and then, a giant jungle-log trunk runs from floor to vault, with mangrove roots at its foot and a crown of leaves under the vault.
   - **Crystal:**
     - Every surface becomes calcite, smooth basalt and amethyst, with amethyst buds and clusters on the amethyst.
     - About 1% of surfaces grow a **glass shard**, 4–14 blocks long and thick at its foot, leaning out of the rock. The glass is purple, light blue, magenta or clear, sometimes tinted.
     - A froglight or sea lantern is sunk in the rock behind each shard's foot, so the shard is lit from within, without shaders.
   - **Mushroom:**
     - Floors: mycelium, podzol and mud, with small mushrooms.
     - Vaults: brown mushroom block, mushroom stem, mycelium and a little shroomlight, with spore blossoms. Vanilla's spore particles make the haze.
     - Walls: overrun with mushroom block and stem.
     - Now and then, a giant mushroom (red dome or brown plate with shroomlight under it) stands in a tunnel.
   - **Copper:**
     - Walls: tuff, with veins of waxed cut copper.
     - Floors: tuff and polished tuff.
     - **Pipes**, lightning rods laid end to end, run along the vaults every 7 blocks, along the axis that points toward the trial chamber. There is a grate at every sixth block and a lit copper bulb at every ninth, so the tunnels are lit by their own pipes.
     - Copper lanterns hang on chains.
     - **Gear wheels**: see "The old machine" in section 10.
     - The copper is brighter (less weathered) nearer the chamber.
     - At most **48 copper blocks a chunk** (the plating may take only half of them, leaving the rest for pipes and bulbs), about a third of the copper vanilla's ore gives a chunk. Nothing touches the chamber: its boxes and a 3-block margin are kept clear.

### The hearts (`cavern.rs`)

Each lush, crystal and mushroom region tries for a heart: at its middle or up to 100 blocks off it, at up to seven spots. A heart is refused for:
- the sea all round it;
- a trial chamber or ancient city in reach.

Each heart is a cavern 85–165 blocks across. Its floor is near y -50 and its vault near y -12, so it holds about 40 blocks of air. Its shell keeps fluids out but leaves vanilla's tunnels open, so the restyled caves run straight into it. The floor under it is sealed, so nothing drains its lake.

- **Lush (Journey to the Center of the Earth):**
  - An underground lake, with lily pads and glowing sea pickles on its bed.
  - A forest of 8–12 giant trees of jungle and mangrove logs, up to 34 blocks tall, on buttress roots. Their branches end in leaf crowns, hung with long curtains of glow berries that light the floor.
  - Giant mushrooms among the trees.
  - A moss floor with azalea, ferns and glow lichen.
  - Overhead, a sky of glowstone and shroomlight clusters, with 4–8 hanging suns.
- **Crystal:**
  - 14–22 huge leaning shards, 10–44 blocks long and up to 9 blocks thick. They rise from the floor, hang from the vault and lean out of the walls.
  - The shards are six-sided prisms of purple, light blue, magenta or clear glass, each with a froglight or sea lantern core. A few are tinted and dark.
  - About 30 small shards are scattered round them.
  - Calcite and smooth basalt make up the floor and vault. Amethyst is an accent only: patches, and rings at the shards' feet.
- **Mushroom:**
  - A forest of 16–24 giant mushrooms, up to 35 blocks tall. The tall ones have two or three canopies in layers (a red dome or brown plate on top, brown plates under it).
  - Shroomlight under the caps, and spore blossoms under the caps and on the vault.
  - A mycelium, podzol and mud floor.
  - The glow is turned down until at least 30% of the floor is at block light 0, for vanilla's monsters. Measured: 48–57%.

### Rivers

The grid now holds only rivers and rifts, so every land cell tries for a river:
- the share went from 0.75 to 1;
- there are up to 10 spots a cell;
- courses are 280–800 blocks long.

The result is 59 river sites a tile (seed 20261112), up from 29 before this change and about 26 in build 50ff1db. That is about one river to every two land cells, or more than twice as common. Rivers keep out of hearts, but may run through a region's restyled caves. The look, the settled water and the current are unchanged.

### Proof

All from the engine build of this commit (merged up to `claude/modpack-synergy` e2773ec), unless marked.

| Check | Result |
|---|---|
| `features_probe` | **24/24** |
| Ticks, 40 s each (worst tick, over 50 ms) | spawn 2.8 ms, 0; copper 232,120: 3.0 ms, 0; crystal -148,-838: 3.3 ms, 0. The run before the copper fix also had lush 863,345: 3.2 ms, 0, and mushroom -1394,-1254: 3.7 ms, 0. **The worst tick in any run was 8.6 ms** (crystal) |
| A chunk's generation, 49 chunks round each kind's centre | 16.1 ms caves off, 12.3 ms on in this run; 14.4 / 14.6 ms and 10.8 / 15.0 ms in earlier runs. The cost is within the noise of the measure: at most about 4 ms a chunk |
| Structures' own blocks | **96 decorated chunks round trial chambers (with a mineshaft and an ancient city among them), 362,048 blocks inside their pieces: all the same, caves off and on** (4 seeds) |
| Structure lists | 1,080 chunks, the same caves off and on (20 seeds). This check is weak, see the gaps |
| Trial chambers | Over 3 seeds (20261112, 7, 424242), 120 starts each: **132 copper regions, 127 of them (96%) on a chamber the engine really builds** |
| Ore in 24 chunks of the regions | 10,651 caves off, 10,522 on (-1.2%) |
| Rivers | 0 fluid ticks on 3,576 planned water blocks; 39 became vanilla's waterlogged glow lichen |
| Preview: `deep_regions` (3), `deep_caves` (4) | Pass |
| Preview suite | All pass except the two known stale goldens, `tile_golden` and `ecology palette_meets_the_brief` |

**How common they are** (`deep_regions` census, seed 20261112, a 12.3 km square, regions counted by their centre):

| Kind | Regions | A km² | With a heart | Share of the land |
|---|---|---|---|---|
| Lush | 65 | 0.43 | 47 | 9% |
| Crystal | 82 | 0.54 | 60 | 11% |
| Mushroom | 81 | 0.54 | 58 | 12% |
| Copper | 185 | 1.23 | none | 11% |

37% of land points lie in a region. **From a random land point, the nearest region is 78 blocks away on average** (581 at worst). Flying at 10 blocks a second, that is about 8 seconds.

**How far a region reaches** (from the engine's level maps at y -16 to -48: the share of cave surfaces in the region's own blocks, by distance from its centre):

| Distance | Lush | Crystal | Mushroom | Copper |
|---|---|---|---|---|
| 0-40 | 54% | 87% | 88% | 70% |
| 40-80 | 54% | 80% | 47% | 69% |
| 80-120 | 48% | 64% | 32% | 66% |
| 120-160 | 45% | 49% | 17% | 19% |
| 160-200 | 7% | 5% | 12% | 0% |

The vanilla caves stay the connective tissue: the restyle only dresses and widens them.

**Frames**, in `docs/caves/`:
- `engine-views.png`: from the engine's own blocks, lit honestly by block light alone. Rows: lush heart and lush tunnel; crystal heart and crystal tunnel; mushroom heart and mushroom tunnel; a copper tunnel and a deep river.
- `regions-map.png`: the regions over the relief round spawn (4 km), tinted by kind (lush green, crystal violet, mushroom red, copper teal) and by strength. Hearts are white outlines, and rivers blue.
- `<kind>-level.png` (lush, crystal, mushroom, copper): the wide cutaway, the engine's blocks at y -16, -24, -32, -40 and -48 across each region.
- `river-*` and `dark-*` are from phase 2, and still current.

**Places to visit** (go.ps1 form: x y z yaw pitch, seed 20261112). Re-derived after phase 4's exact deep-dark rule
moved the hearts. Each was taken from the engine's decorated chunks: air at feet and head, a full floor block, and
inside its region's biome.
- Lush heart: `852 -46 368 -135 0`
- Lush tunnel: `918 -42 327 45 0`
- Crystal heart: `-1202 -49 1800 -45 0`
- Crystal tunnel: `-1172 -43 1781 90 0`
- Mushroom heart: `1808 -49 -1273 45 0`
- Copper, in the region's caves east of the trial chamber at 232,120: `306 -39 121 0 0` (in the chamber: `259 -21 110 180 0`)
- Deep river: `5262 -34 -5340 -135 0`

### Gaps

- **Nothing was checked in the game.**
- **The phase-2 structure check was empty.** Its probe made its worlds without structures, so the "360 chunks the same" in phase 2's proof compared empty lists. The probe now makes them with structures. Checking the installed phase-2 build the same way would mean staging that old commit and back-porting the probe: a full engine rebuild of the shared stage, and a forced recompile for the other sessions. It was not done. Phase 2's rooms kept off structures' boxes by the same guard the regions use now, and that guard is what this build's block check proves.
- **Structure lists can't show harm.** Which structures start is settled before the cave fill runs, so the list check can never differ. The block check above is the one that counts.
- **About one copper region in 25 has no chamber** (5 of 132 over 3 seeds; 568,-2920 on seed 20261112). The engine refused those starts for some reason other than the deep dark test here, probably its exact biome at the start piece. Their caves are styled as copper with nothing at the middle. Keying the regions off the engine's own starts would need the starts at fill time, which the fill hook does not give.
- **Rivers don't link regions.** They are planned per cell, not routed between regions.
- **Chunk borders.** The widening can't see a fluid in the next chunk, so on a border it may open rock beside water. Vanilla's own fluid rules then settle it.
- **Ore.** The restyle replaces ore-replaceable rock on cave surfaces, but never ore itself. Measured: ore -1.2%.
- **Copper is mineable.** There are at most 48 copper blocks a chunk, up to 120 at a chamber with the machine (section 10).
- **Dedicated servers** still get no river current; this is unchanged from phase 2.

### Wilds

Everything here goes through Horizon's own renderer and Wilds' own passes, never a shaderpack. The caves are already
lit by vanilla blocks without it; this only adds shimmer and haze.

**Where.** `caves::sites_near(world, x, z, r)` now returns a deep region as a `Site` of kind `Kind::Deep(n)` (n: 2
crystal, 3 mushroom, 4 copper, 5 lush) whose box spans the region's whole reach, y -53..-10. The strength at a column
is `caves::deep::region::at(world, x, z) -> Option<(Style, f64)>` (0..1, blending over 48 blocks at the edge, and 0
where vanilla's deep dark or, for non-lush kinds, vanilla's lush caves lie). A lush heart's lake comes in `Sense.lakes`.

1. **Crystal glow and shimmer.** The shards are stained glass (purple, light blue, magenta, clear) with froglight or sea
   lantern cores. Wanted: a slow shimmer on glass faces inside a crystal region. Brighten stained glass faces by a
   little emissive term that drifts with time and view angle, scaled by region strength, so the shards read as lit from
   within even where the block light is low. Leave tinted glass dark. Off outside crystal regions.
2. **Spore haze.** Mushroom regions have spore blossoms on the vaults and under caps, and vanilla already drifts their
   spores. Wanted: a thin pink-violet distance fog below y -10 in mushroom regions (fog colour about #9a6a9a, start
   near 24 blocks, scaled by region strength), and a few more drifting spore particles near the player. Keep it light:
   the floor must stay readable.
3. **Lush underground "daylight".** Lush hearts have glowstone and shroomlight "suns" 30 to 40 blocks up. Wanted: a warm
   haze (about #c8b070, faint) inside lush hearts, so the far vault glows like an overcast sky, and drifting
   leaf-and-pollen motes. A lapping-water sound at the heart's lake (`Sense.lakes`), and dripping.
4. **Copper works.** A faint metallic hum or ticking near lit copper bulbs and pipes in copper regions (CC0 recordings
   only, approved by James before any download). No visual change needed.
5. **Sounds.** Cave ambience per region kind: crystal (glassy ringing, very sparse), mushroom (soft wet pops), lush
   (water and distant birds is wrong underground: use drips and rustle), copper (creaks). All CC0 recordings, none
   generated; each download approved by James first.


## 10. The cave biomes, the settling, and keeping clear of the deep dark (phase 4)

James found that the regions weren't biomes, so F3, mob spawns and water colour ignored them, and vanilla's cave
biomes (sculk especially) overlapped them. He also found blocks floating in mid-air.

### Every region is a biome in its own cells (`caves/biome.rs`, `terrain.rs`, `hooks/biome_source.rs`)

Ranges already chooses its own biomes through the map's temperature field: a code that only one biome-source entry
can be nearest to. `caves/biome.rs` gives each column its cave bands (code, lowest y, highest y), for both tiers:

| Cells | Biome | Code | Water |
|---|---|---|---|
| Deep lush region | `minecraft:lush_caves` (vanilla's own) | 7.6 | vanilla's |
| Crystal region | `ranges:crystal_caves` | 7.65 | #8f80e0 |
| Mushroom region | `ranges:mushroom_caves` | 7.7 | #6b5873 |
| Copper region | `ranges:copper_caves` | 7.75 | #3da890 |
| Upper tier's ice caverns (`upper::ice_cavern_band`) | `ranges:ice_caves` | 7.55 | #3938c9 |

**Why these biomes.**
- Deep lush *is* lush caves, so it reuses vanilla's biome: its mobs (axolotls), its music, its decoration.
- No vanilla biome fits the other four. Each is a copy of `dripstone_caves`, the plainest cave biome. A copy keeps its
  tags, so structures and mob spawns behave as in a cave. It keeps vanilla's cave mob list and ores. Each copy:
  - **removes** the dripstone features;
  - **swaps** the large copper ore for vanilla's ordinary copper ore, in place, so the feature order is unchanged;
  - **merges** its own water colour.

  Ranges' biome files gained `remove`, `swap` and `merge` for this, and a `"chosen": "cave"` value.
- None of them appears in a vanilla world: the probe checks 256 vanilla chunks.

**Overlap.** A region owns its columns from clear of the deep dark (with a 6-block margin) up to y -8. In those
cells only its biome is chosen, so vanilla's lush and dripstone caves and their decoration can't land there.
- The deep dark wins over vanilla's surface entries (depth 1) where e² + (depth - 1.1)² < (depth - 1)². That is,
  past depth 1.05 + 5e², where e is how far the erosion is over -0.375 and the depth is (ground - y) / 128.
- The first try (depth 1, erosion under -0.345) missed the deep dark lower down. A trial chamber the deep dark turns
  away then started, which the probe caught.
- `region::dark_top` now follows the exact rule. As well, the biome source keeps vanilla's own table, and a cave code
  never goes on a cell that table gives the deep dark, so ancient cities and the structures it refuses stay as they
  are.

### Nothing hangs (`deep/settle.rs`)

The floating blocks had three causes:
- the widening cut rock loose block by block, leaving islands;
- a red mushroom's dome sat above its stem's top (the dome is centred under the cap). The stem now reaches into it,
  and the cap's box no longer clips the dome;
- decoration was left on rock that had gone.

After the fill, `settle` clears every body of rock cut off from the chunk's sides, floor and roof, and anything not
of the tier's writing. It then clears each decoration whose support is gone. `faults` counts both, for the tests and
the probe.

### Fluids by the chunk's sides

The widening can't see the next chunk's fluids, so within 2 blocks of a chunk's side it keeps 6 blocks from any
fluid, and it doesn't widen at all at or below y -50. That is a guess at the cause of the lava fall in screenshot 50,
which it doesn't prove.

### The old machine (`deep/machine.rs`)

James: the copper caves need gears he can spot, and "some redstone bits ... the vibe of a dwemmer ruin ... but lite".
The aim is caves that grew round an old machine, not a built ruin, densest near the trial chamber.

- **Nearness.** For each chunk, `near` = 1 − distance to the chamber / region radius. Density is 0.2 + 0.8 · near.
  The copper cap is 48 + 16 + 56 · near blocks a chunk, so up to 120 at the chamber.
- **Gears.** One in most chunks near the chamber, two at its door, about one in five far out. Radius 3 to 5.
  - On a floor a gear **stands upright, half sunk**, as if the cave grew round it. It has a toothed cut copper rim,
    copper spokes and open gaps between them. Its lower half stays in the rock, which holds it.
  - It is **lit**: a bulb at the hub, and bulbs in the upper rim (three on a big wheel, one on a small one). So the
    whole wheel shows across a dark hall.
  - On a wall or a vault a gear is laid on the rock face instead, where at least 80% of it fits.
  - Gears keep bright copper (exposed at most). Weathered green was lost against the tuff.
- **Conduits.** Lightning rods from floor to vault against a wall, with a grate every fourth block.
- **Bulbs** on the walls, lit seven times in ten.
- **Vents.** An aged copper grate (exposed, weathered or oxidized) over a magma block, with air over it. This is the
  signature Wilds reads for steam. A trial chamber's own grates over magma are unaged and sit under tuff bricks, so
  they never match.
  - Up to three a chunk near the chamber, thinning outward; every surface of the chunk is tried until they are
    placed. They go before the gears, so the copper cap never leaves them none.
  - A vent needs two blocks of headroom. It may sit in a floor, on a ledge or at a wall's foot.
  - The floor round it is levelled into a small pad: a side one block lower is filled with polished tuff where
    solid ground holds it. A side open to a drop stays open, so long as two sides are solid.
- **Redstone, sparingly.** Small veins of redstone blocks. A lit redstone torch, or a short dust run ending in an
  unpowered repeater. The dust follows the floor up or down a block a step; the repeater needs level ground.
- **Nothing is powered and nothing updates.**
  - No power source (redstone block or torch) is set within 3 blocks of wire, a repeater, a comparator or a bulb.
    The `Pen::quiet` check enforces this, and a placement that fails it is dropped.
  - Everything is set as at generation, so no block is marked for post-processing.
  - Every copper block is waxed.
- **Nothing floats.** Settle's holds cover redstone torches, wire, repeaters and comparators on floors, and wall
  torches on walls.

### Proof (engine build of 9732712, merged with synergy f654bf0)

- **`features_probe` 24/24.** Server ticks at spawn and four region centres: worst 4.3 ms, 0 over 50 ms.
- **The machine in 9 real copper chunks.**
  - Counts: gears' cut copper 129, bulbs 17, grates 31, rods 12, vents 1, redstone blocks 8, dust 0, repeaters 0,
    torches 1.
  - Within 3 of a power source: 0.
  - Block ticks 421, the same as caves off. Post-processing marks 1,068 (1,072 off).
- **Strongholds.** The nearest one on each of 4 seeds is complete with 12 end portal frames. 0 of 172 chunks
  differ, caves off and on.
- **Structures.**
  - Own blocks: 404 chunks. Only the 10 mineshaft chunks with lush growth differ.
  - Structure lists over 20 seeds: 1,080 chunks the same.
- **Hanging blocks** 0 / 0. Deep rivers: 60 of 3,649 not as planned, 0 fluid ticks.
- **Generation.** A chunk takes 15.5 ms with caves off, 16.5 ms on.
- **Off-game test** `copper_machine` (made-up halls, 2 seeds): 64 chunks near a chamber have 53 gears, 285 bulbs,
  49 vents, 224 redstone blocks, 91 dust, 52 repeaters and 16 torches. Far out, 5 chunks have 3 gears. All are
  waxed, quiet, inside the cap and settled.

### Gaps (the machine)

- **Few vents and little dust in the build of 9732712.** Across the 68 copper chunks of that build's dump there were
  15 vents (about 0.2 a chunk), 27 dust and 18 repeaters. The probe's 9 chunks are the chamber's own, mostly kept
  clear for the structure, so they show even less (1 vent, no dust). Two causes: vents came after the gears, which
  often used up the copper cap, and the vent and dust rules wanted flat floors. Both were changed after that build
  (see Vents and Redstone above). In the made-up halls, vents near the chamber went from 49 to 77 in 64 chunks.
  On that dump's real floors, the looser vent rule finds a spot in 70 of 73 machine chunks (53 before). The build
  of d20c4d0 had 31 vents in those 68 chunks (about 0.5 a chunk 32–64 blocks from the chamber). The rate was then
  raised to up to three a chunk, with every surface tried: 123 vents in the made-up halls' 64 near chunks (77
  before). Not yet proven in a build.
- **Vents can't be checked by eye off-game.** The preview draws a grate as a solid block, so a vent shows only as
  one copper block. In game, the magma's glow shows through the grate.

### Proof (engine build of cc28adc): the deep rivers' water by structures

The rivers' water keeps off a structure's **pieces** (and is turned to deepslate within `DRY_OF_STRUCTURES`, 2, of
one: a mineshaft refuses a piece with liquid within 1 of it). Everything else keeps off the start's **whole box**,
including the rivers' own air and bed, and the regions, hearts and rifts. A mineshaft's posts, plank pillars, rails
and cobwebs take their shape from the rock just outside its pieces. With river air carved inside the whole box, two
corridors on seed 20261115 (chunks -90,-309 and -90,-310) came out differently. Before, with whole boxes for
everything, a mineshaft's box (some 150 blocks across) took 29% of a river's water.

- Deep rivers: **3,649 planned water blocks, 60 not as planned (1.6%): 0 inside a structure piece, 0 within 2 of
  one.** 0 fluid ticks on them. Preview `rivers_get_all_their_water`: 65,450 planned, 4,503 kept dry by a piece,
  0 missed.
- `features_probe` 24/24. Ticks, 40 s at spawn and the four region centres: worst 9.2 ms, 0 over 50 ms.
- Structure lists: 1,080 chunks the same caves off and on (20 seeds).
- Structures' own blocks: 232 decorated chunks (round two trial chambers, and three river crossings of a structure,
  4 seeds), 411,065 blocks inside their pieces. **Not one structure block differs** (plank, fence, rail, torch,
  cobweb, log). 10 mineshaft chunks differ only in lush growth (184 blocks of moss, cave vines, grass, azalea,
  dripleaf and clay) in the corridors' air and on the rock about them. That is vanilla's lush-caves decoration, which
  runs in a lush region's biome as it does over any mineshaft in vanilla's own lush caves.
- Ancient cities are in the checked set (one, with a trial chamber). The probe has no stronghold finder, so no
  stronghold's blocks are checked.

### Proof (engine build of 9c56f15)

- `features_probe` 24/24. No tick over 50 ms: the worst is 4.1 ms, at the four region centres.
- Structure starts and pieces are identical with caves off and on, `with_structures=true`: 1,080 chunks round the
  sites, hearts and chambers over 20 seeds. The structures' own blocks are identical in 96 chunks (362,048 blocks,
  4 seeds), trial chambers with mineshafts and an ancient city among them.
- The engine's biome in every cell a region owns is the region's biome: lush 40,224 quarts, crystal 63,130, mushroom
  26,092, copper 18,543. None of them is lush, dripstone or deep dark caves.
- Hanging blocks in 36 decorated chunks of the regions and hearts: floating 0 / 0, unsupported 0 / 0 (caves off / on).
- A chunk's generation about the hearts: 11.9 ms off, 12.5 ms on.
- 40 of 41 copper regions sit on a chamber the engine starts.
- Biome maps at y -16 to -48: `caves/biome-<kind>.png`. Each region (coloured) sits in its own cells; the deep dark
  is dark blue.

### Gaps

- **Ice caverns.** 222 of the 9,747 quarts in the probed cavern's band stay deep dark, because the cavern runs down
  into cells vanilla gives the deep dark, and the guard keeps those cells vanilla's. Sculk can grow there. The fix is
  the upper tier's: keep caverns above `deep::region::dark_top`.
- The lava fall (screenshot 50) isn't reproduced off-game, so the chunk-side rule is unproven.

## 11. Deep lush life, slag streams and bigger vents (1.0 RC3)

James, after RC2: "we need sniffers to spawn down here along with axolotls and glow squid in the water integate the
ancient seed plants around", and for the copper caves "steam vents could be more dramatic, lava (slag metal) streams
would fit ... Some solid raw copper/raw iron blocks at the end of the channels is a slight reward".

### Why he saw no axolotls or glow squid

The engine's rules (fdc87ae `mobs/spawn_rules.rs`, `spawn_selection.rs`) and vanilla's lush caves spawn list:

- **Axolotls** (lush caves' `axolotls` list, 4–6 a group) spawn in water with clay under it and no conductor over it.
  The deep lush caves had plenty of such water (3,114 spots in the d20c4d0 build's lush dump). But the axolotls' cap
  is 5 a player, they spawn 24 blocks away at least, and they despawn far off. So few are ever about.
- **Glow squid** (`underground_water_creature`, 4–6) spawn in a water block at y 30 or under with a raw brightness of
  0: no block light at all. The deep lush water was lit almost everywhere: in that dump 14,175 of about 14,500 water
  blocks had block light, from the hearts' glowstone and shroomlight vaults, the glow berries and the sea pickles.
  Only 304 dark water blocks were left, in 29 chunks.
- **Sniffers** have no natural spawn in vanilla. The engine gives them no placement rule and no spawn rule
  (`no_restrictions`), so a plain spawn entry would put them wherever their box fits: in mid-air, in water.

### The pools (`deep/pools.rs`)

Deep round pools sunk in the deep lush regions' floors, tried in most chunks:

- radius 2 to 4 and **5 to 10 deep** (the biggest and deepest that fits), with a **clay bed**; a dip in the top
  fills too, and a clay lip is built where the floor round it falls a block;
- light falls by one a block (through water as through air), so the lower water is dark wherever the top is lit 7 or
  less: the glow squid's water;
- the water stays in: rock all round and under every pool, to its brim; wholly inside its chunk, two blocks from the
  sides; never near a structure (the guard). Set as worldgen sets it: no fluid ticks;
- the hearts' lake beds are now mostly clay (they were about a third).

### Sniffers (the `potential_spawns` hook, `glue.rs`)

`minecraft:lush_caves` is not changed. Ranges' hook on the engine's spawn list (NeoForge's `PotentialSpawns`) offers
a sniffer at a spot only when:

- the world is a Continents world, and the spot is in a deep lush region's own cells, at or under y -10;
- the spot has air at the feet and two blocks over them, a 3 x 3 of moss, clay or dirt under it, and the 3 x 3 at the
  feet and head clear (a sniffer is 1.9 wide);
- fewer than 2 sniffers are within 96 blocks.

It is offered among the **ambient** spawns (the bats', weight 2 against their 10, one or two a group). The creature
cap is full of the land's own animals in any world, so a creature entry would never spawn. The engine asks the hook
again at every spot of a group, so each sniffer stands on a floor. Adults, except that a group's second sniffer may
be a baby (vanilla's 5% for an ageable mob's group).

### The ancient plants

Torchflowers and pitcher plants grow on the moss: in the regions' caves about one moss floor in 80 has a torchflower
and one in 170 a pitcher plant (where it has two blocks of air); in the hearts about the same. No suspicious sand,
no sniffer eggs.

### The slag streams (`deep/slag.rs`)

Lava channels in the copper regions' floors, one in most chunks near the chamber, one in five far out:

- a stream wells up at a **fissure** (a magma block in the floor), runs 5 to 13 blocks along the floor, bending now
  and then, and ends in a small **pool** three blocks wide;
- its channel is cut into the floor: the lava is at the floor's own level, never higher;
- its **rim** is smooth basalt and blackstone, set where the floor was, or built up on rock where the floor fell
  away. Every block beside and under each lava block is rock, rim or lava, and over it is air or rock, so no lava can
  flow. No water is beside, over or under it;
- wholly inside its chunk (two from the sides), never near a structure; set as worldgen sets it: no fluid ticks;
- **4 in 10** streams have a block of **raw copper** (6 in 10 of those) or **raw iron** at the end, on the rim ahead
  of the pool.

### Bigger vents

Near the chamber a vent has a **chimney**: one or two more aged grates over it (where the air over it leaves two
blocks over the top). Far out three in ten have one. Near the chamber, and four in ten far out, the floor beside a
vent is a **bed of magma**.

### For Wilds: how to find them

- **A vent**: an aged waxed copper grate (exposed, weathered or oxidized) with air over it, over a column of aged
  grates (none to two) over a magma block. The steam rises from the top grate. A trial chamber's grates over magma
  are unaged and under tuff bricks, so they never match.
- **A slag stream**: lava blocks at a floor's level, with smooth basalt or blackstone beside them, in
  `ranges:copper_caves`. The stream's head is the magma block in the floor beside its first lava block, and its end
  is the three-wide pool (lava with lava on both sides across the stream).

### Proof (off-game)

- **Tests.** `lush_pools`: 87 made-up chunks of deep lush halls on 2 seeds, a pool in 49 of them, 12,044 water blocks
  (the hearts' lakes among them), each one held in by rock or water. Counted by the engine's rules: 1,919 axolotl
  spots, 2,813 water blocks six or more under a pool's top, 1,960 sniffer spots, 204 torchflowers and 105 pitcher
  plants, nothing floating. `copper_machine`: 64 chunks near a chamber with 123 vents, 177 chimney grates,
  477 magma blocks in beds and fissures, 358 lava blocks in streams and 12 raw blocks at their ends; every lava block
  has rock or lava beside and under it and air or rock over it; everything else as before (52 gears).
- **Game build** (bd56c88, seed 20261112): vanilla 24 of 24; ticks over 50 ms 0 (worst 6.7 ms at the copper cave
  232,120, 3.9 ms at deep lush 863,345); floating 0 / 0; strongholds 0 of 172 chunks differ; structures' own blocks
  only the same 10 lush mineshaft chunks as before; 1,080 structure chunks the same. Probe copper chunks: lava beside
  air or water 0, fluid ticks 0.
- **Deep lush dump** (y -64 to -9, spots by the engine's rules, light by a block-light flood from the emitters),
  d20c4d0 then bd56c88: water 14,831 / 15,982; axolotl spots 3,114 in 63 chunks / 4,571 in 73; glow squid spots
  (dark water) 304 in 29 chunks / 510 in 34; sniffer spots 385 in 48 / 254 in 46 (pools and plants take floor).
  Real floors are rougher than the test's halls: pools formed in fewer chunks than the test's 61 of 87.
- **Copper dump**: 96 slag lava blocks, none flowing, none beside or over air or water, no water touching; within
  lava's fire reach (3 aside, 4 up) one glow lichen and nothing else that burns; 1 raw block.
