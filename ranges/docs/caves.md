# Fantasy caves for Ranges worlds: design (phase 1) and the deep tier as built (phase 2)

Branch `claude/ranges-caves`, from `claude/modpack-synergy` e6ba224, merged up to bcbd856. Sections 1 to 8 are the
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

## 9. The deep tier as built (phase 2)

The deep tier holds the six cave types below y -8. It lives in `continents/caves/deep/`:
- `mod.rs`: sites, caching, fill, decoration and senses;
- `river.rs`;
- `rooms.rs`: copper, crystal and mushroom;
- `variants.rs`: lush and deep dark.

The tier hooks into the shared `continents/caves/mod.rs`, which belongs to the upper tier's session (`claude/ranges-caves-upper`). That file was not edited here; its two stub commits were cherry-picked in.

### What is in the world

- **Sites.**
  - There is at most one site in each 512-block cell, with a 0.75 share and up to 5 tries for a spot.
  - A site is refused if it would sit:
    - within 160 blocks of the sea;
    - under ground lower than y 40;
    - over a cell edge;
    - in reach of a trial chamber or an ancient city.
  - Over a 16 km tile there are 102 to 108 sites (seeds 20261112, 7 and 424242). That is about 0.39 a km² of tile, or about one a km² of land, since land is roughly 40% of a tile.
  - Most cells without a site are sea: in the 20261112 tile, 553 of 1,089 cells are turned down for the sea and 392 by the share. The rest of the refusals are about 30 for structures (trial chambers come every 544 blocks or so) and 20 for the ground.

  | Type | 20261112 | 7 | 424242 |
  |---|---|---|---|
  | River | 13 | 24 | 25 |
  | Crystal | 24 | 19 | 24 |
  | Mushroom | 31 | 20 | 16 |
  | Copper | 20 | 22 | 24 |
  | Lush | 4 | 5 | 4 |
  | Deep dark | 16 | 12 | 11 |

  Lush caves appear only where vanilla's own lush caves biome lies under the site, so they stay the rarest.
- **Rivers.**
  - Each river is a tunnel 220–700 blocks long, falling 10–27 blocks in total through cascades.
  - A course never comes back within two tunnels' width of itself. Two stretches at different levels side by side would open one's water onto the other's air.
  - The water is still water, settled by vanilla's own fluid rules. A test walks every cascade and checks it against those rules.
  - The current is a y-band:
    - **The push.** The player and boats are pushed along the channel by `glue.rs` "ranges rivers".
    - **The drawn flow.** It comes from `flow.rs`'s `deep` grid below `DEEP_Y` (y -9).
    - **No mixing.** The surface current never acts on cave water, and the cave current never acts on the surface river above it.
- **Copper.** A gear hall 40–60 blocks long and 20–26 high, with near-upright walls, plus 1–3 further rooms and passages of old works.
  - **The gear train.** Two or three meshed wheels, radius 5.5–8.5, stand in the hall's last air before its long wall, clear of the floor.
    - Each has a rim and broad teeth of bright waxed cut copper, weathered spokes, a chiseled ring and a hub of nine lit copper bulbs.
    - Behind each wheel the wall is a dark well of polished deepslate and deepslate tiles, so the wheel's outline reads against it.
    - A fourth wheel stands on edge in the floor.
  - **Light.**
    - The bulbs in the hubs.
    - A row of copper lanterns on chains, four blocks out from the train and hanging to just over the wheels.
    - A loose grid of lanterns in every room.
    - The floor's dark share is measured when the site is planned, and the grid is thinned if it falls under 40%. Measured: 52–82% of each copper cave's floor stays at block light 0.
  - **Caps.** At most 1,200 copper-family blocks (measured: 466–803) and 60 lit bulbs (measured: 26–44).
    - There are no full copper blocks and no raw copper, golems or copper chests.
    - The cave's own copper ore is at most 40 a chunk.
- **Crystal.** A giant geode with amethyst, calcite and smooth basalt, and a still pool.
  - **Spires.** Five to nine slender spires lean in from the walls, radius 1.3–2.1 at the foot, so the chamber's volume reads. About 40% are wholly tinted glass, dark against the violet walls; the rest are amethyst with a glass tip.
  - **Light.** Clusters and buds grow on about a third of the hollow's inner faces, so the cave lights itself violet. Clusters and buds do not count as budding amethyst.
  - **Budding amethyst.** 28–50 a cave. The cap is 50.6: twice vanilla's mean of 25.3, which the probe measured.
- **Mushroom.** A grove of giant mushrooms with shroomlight and spore blossoms.
  - The glow is calibrated when the cave is planned, so at least half its floor stays at block light 0 (measured: 50–86%).
- **Lush.** A garden with pools and drip lines, a variant of vanilla's lush caves.
  - Our own cave vines hang from 2.5% of the vault, 2–5 blocks long.
  - About half the vault carries glow lichen in patches. The lichen shows the vault and halves the vines vanilla's own lush caves decoration hangs there: that decoration runs after ours, and its search upward stops at lichen.
- **Deep dark.** A sculk rift with a crevasse and a pillared hall, a variant of vanilla's deep dark.
  - There are no shriekers and no catalysts.
- **Not used:** chests, spawners, pale moss, potent sulfur and any change to the deepslate line.

### Proof

Every result below comes from the final build, the branch as committed. The frames are rendered from its plan and its own dumps.

| Check | Result |
|---|---|
| `features_probe` | **24/24**: vanilla's chunks are the same in two generators, and also after Continents |
| `server_tick` at spawn (`new`) | 725 ticks in 40 s, **0 over 50 ms** |
| `--tick-at` copper -2216,-165 | 759 ticks, 0 over 50 ms |
| `--tick-at` crystal -4300,-3924 | 757 ticks, 0 over 50 ms |
| Structures (`caves_probe`, 20 seeds) | **360 chunks about deep sites: the same structures with the deep caves off and on** |
| Fluid ticks (`caves_probe`) | **0 fluid ticks** on 3,701 planned river water blocks (4 rivers, the chunks at their cascades) |
| Copper ore (`caves_probe`, 24 chunks of 3 copper caves) | 2,381 with the deep caves off, 3,086 on: about 99 → 129 a chunk. Vanilla's mean is 126.9 a chunk |
| Budding amethyst, vanilla (`caves_probe`) | 7 geodes in 256 chunks: 8 to 51 each, mean 25.3 |
| `deep_caves` tests (7) | Pass, over 3 seeds and 300 or more sites: bounds, plan = fill, copper caps and dark floors, budding cap, rivers settled, sea and structure clearance, dark mushroom floors |
| Preview suite | All pass except the two known stale goldens: `tile_golden` and `ecology palette_meets_the_brief` |

Ticks at the other four types, re-run at the new site rate on this build (commit 65183dc). Each site ran twice: with the deep caves on, then off (`RANGES_CAVES=upper`, which keeps the upper tier). The worst tick is the server thread's longest tick in 40 s. Worldgen is the time to generate the 2,401 chunks round the site.

| Site | Deep caves | Ticks | Worst tick | Over 50 ms | Worldgen |
|---|---|---|---|---|---|
| Spawn (`new`) | on / off | 736 / 794 | 3.8 / 2.5 ms | 0 / 0 | 5.47 / 3.16 s |
| River -1888,-661 | on / off | 763 / 793 | 2.8 / 2.9 ms | 0 / 0 | 5.03 / 3.29 s |
| Mushroom 1910,751 | on / off | 764 / 794 | 2.9 / 3.0 ms | 0 / 0 | 3.01 / 3.03 s |
| Lush 3712,-5312 | on / off | 790 / 794 | 3.1 / 3.0 ms | 0 / 0 | 3.10 / 2.91 s |
| Deep dark 162,-1687 | on / off | 794 / 792 | 3.2 / 2.5 ms | 0 / 0 | 3.81 / 3.74 s |

The deep caves never bring a tick near 50 ms; the worst is 3.8 ms. They cost worldgen up to about 2 s more over those 2,401 chunks, at spawn and at the river, where the first of the sites round the player are planned. The runs are noisy: the caves-off `[off]` baseline itself took 4.12 s in the first run and 2.97 s in the second.

More detail on two of the results:
- **Post-processing marks on cave water.** The engine's generation leaves 8 post-processing marks on the cave water. When the chunk becomes full, each mark runs one fluid tick. Since the water is settled by vanilla's rules, those ticks change nothing.
- **Water replaced by decoration.** 4 of the planned water blocks are waterlogged glow lichen or sculk vein, placed later by vanilla's decoration.

**Frames** are in `docs/caves/`:
- `sites-map.png`: the sites over the relief.
- `copper-gears.png`: the gear train, looked at straight from across the hall. Left: lit at ambient 11, to show the shape. Right: lit honestly, by its own light alone.
- `copper-section.png`: a slice through the wheels' own plane, showing rims, teeth, spokes and hubs, meshed.
- `crystal-pool.png`: across the open chamber to the pool, lit the same two ways.
- For each type: `<type>-views.png` (four views lit at ambient 11 to show the shape), `<type>-section.png` and `<type>-level.png`.
- `engine-views.png`: six frames from the engine's own blocks, written out by `caves_probe` with `CAVES_DUMP` set, with vanilla's caves, ores and decoration round ours. The order is copper (aimed at the train), mushroom, river, crystal (across the pool), lush and deep dark. They are lit honestly, by block light alone.

The tools:
- `ranges-preview deep census|why|map|section|level|site|view|view-dump`. `site` adds the aimed showpiece frames and section for copper and crystal.
- `caves_probe`, run by `tools/build_modpack.py --caves-probe`.

### Gaps

- **Nothing was checked in the game.** Not checked: how the drawn flow and the push feel, the sounds and particles, monster spawns in the dark floors, and how the honest-light frames compare with the game's own brightness setting.
- **Dedicated servers.** The river current is computed on the client, from the map. A client joined to a dedicated server reads the map read-only and never plans a site, so it gets no deep current or drawn flow there. Single player and LAN hosts are fine.
- **Planning time.** A site takes 1–60 ms to plan; a crystal cave takes 150–280 ms, mostly in counting its budding amethyst. Copper caves now also flood their light once or a few times. Planning happens once per site on the generation threads and is cached. With three times the sites there is more of it, but no tick went over 50 ms.
- **Vanilla's own vines.** The lush garden still has vanilla's own cave vines. Its engine dump holds 395 vine tips over the whole region, most of them vanilla's, including vanilla's lush caves round the hall. The lichen halves them under our vault but cannot stop them.
- **Copper ore.** A copper cave's chunks end up about 30 ore a chunk above their vanilla count (about 99 → 129). That is still near vanilla's mean of 126.9, but it is higher than those chunks alone would hold.
- **Copper blocks.** The gears add up to 800 cut copper and copper-family blocks a site. Players can mine them. None crafts back to copper ingots by vanilla's recipes as I know them; that was not checked against the game's recipe data.
- **Merge conflict.** `tools/build_modpack.py` gains `caves_probe` here and `cave_probe` on `claude/ranges-caves-upper` (591d074). Both edit the same lines, so merging the two branches will conflict; keep both probes.

### Wilds

The Wilds brief is section 6. The deep tier's `Senses.cave` reports per column, and Wilds filters by the player's height.
