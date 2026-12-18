# Hydrology on Java: the port plan

Branch `claude/java-port`, from the public `main` (eb16851, Hydrology 1.0). James wants Ranges, Big Skies and Horizon
Wilds on Java Edition, on Fabric, as soon as possible. This document is the plan three parallel sessions work from:
who works where, the rules, what each Rust area becomes in Java, and what each of the 27 engine patches needs.

How to build and test is in [`../java/README.md`](../java/README.md). The feasibility proof this starts from is in
`java/ranges/PROOF-RESULTS.md` and `java/wilds/PROOF-RESULTS.md` (and the proof's own repository,
`Horizons/java-proof`).

## 1. Where things stand (2026-12-16)

- **The skeleton:** a Gradle multi-project under `java/` (`ranges`, `big-skies`, `wilds`, `pack-tests`), one
  version catalog, one shared convention, the wrapper, `env.ps1` and `test.ps1`.
- **Ranges:** the proof's map core (`horizons.ranges.map`: the whole 16 km tile build and `column()` without landforms) and its
  first generator (`horizons.ranges.mc`: `RangesChunkGenerator`, `RangesBiomeSource`, the world preset `ranges:ranges`). Its
  nine golden tiles match the Rust tree's `tile_hashes.txt` bit for bit, as part of every build.
- **Wilds:** the proof's wind in plants under Sodium 0.9.4 (shader patch, five Sodium hooks, two vanilla ones), its
  headless check and its client gametest.
- **Big Skies:** an empty mod (it says it is on), with its API.
- **The cross-mod API:** interfaces, data types and stubs (`horizons.ranges.api`, `horizons.bigskies.api`), and the optional-dependency
  bridges in Big Skies and Wilds.
- **The safety tests:** vanilla worlds unchanged (24 chunks), the server tick in a Ranges world, the mods without
  each other, the map against Rust. All green; the numbers are in section 8.

## 2. Who works where

| Session | Owns | Also may touch |
|---|---|---|
| **Ranges** | `java/ranges/` (all of it, `horizons.ranges.api` included) | `docs/java-port.md` section 4.1 |
| **Big Skies** | `java/big-skies/` | section 4.2 |
| **Wilds** | `java/wilds/` | section 4.3 |
| **Shared** (change only by agreement, and say so in the commit) | `java/gradle/` (versions, the convention), `java/pack-tests/`, `java/settings.gradle`, `java/build.gradle`, `java/README.md`, this file's sections 1 to 3, 5 to 8 | |

- **The API packages are contracts.** `horizons.ranges.api` belongs to the Ranges session, and `horizons.bigskies.api` to the Big
  Skies session; the consumers read them. Add to them freely. Change or remove something only with the consumer's
  session told: the `degradedTogether` test fails on a broken link.
- Each session commits on its own branch (`claude/java-port-ranges`, `-skies`, `-wilds`, from `claude/java-port`);
  merging into `claude/java-port` is the coordinating session's.
- **Gradle runs in parallel are safe across worktrees**, since each worktree has its own `.gradle` and `build`. Two
  Gradle runs share the proof's `GRADLE_USER_HOME` cache, which Gradle locks itself. The server runs of `pack-tests` use
  each worktree's own `pack-tests/run/`.

## 3. The rules

- **Follow the Rust names and structure** so a port can be checked against its original:
  - one Java class or package per Rust module;
  - the same names in camelCase, and the same constants;
  - the same order of floating-point operations, with `float` for `f32` and `double` for `f64`;
  - the Rust file it ports named in each class's javadoc.

  Numeric code gets a parity check against Rust output, as `mapCheck` does for the tiles. The Rust preview's tests
  (`ranges/tools/preview/tests`) are the oracle. Where they hash a result, hash the same way in Java and compare with
  the Rust golden.
- **Plain English** in docs, comments and commit messages.
- **Fabric first.** Use Fabric API where it has the hook, and a mixin where it doesn't. Keep mixins small, and check
  their targets headlessly, as Wilds does.
- **Visuals work without shader packs**, as on Horizon. Under a pack, a mod's visuals may step aside but must not
  break it.
- **Vanilla worlds untouched:** `vanillaUnchanged` 24/24. Ranges changes only worlds made with its preset.
- **Vanilla blocks only:** no new blocks, items or entities. Hydrology's one gameplay addition (sniffers in the deep
  lush caves) comes with Ranges' caves.
- **Each mod works alone:** `degradedAlone` stays green, and the other mods stay optional (`suggests`, never
  `depends`).
- **Server tick:** no tick over 50 ms (`serverTick`). Nothing of the pack may make the server thread wait for a map
  tile. This is section 9 of `modpack-synergy.md`, again.
- **Testing:**
  - `powershell -File java\test.ps1` must pass before each commit that touches code.
  - Never run the client for play. A client gametest opens a window, so only with James's agreement.
  - Stop any process you started, by its own id. Never run `gradlew --stop` (the Gradle home is shared: it stops every session's daemon).
- **Downloads:** only what Gradle and Loom resolve for these modules on these versions. No other JDK. CC0 sound
  recordings are already in the repository (`horizon-wilds/mod/api/data/sounds`).

## 4. The porting map

Each Rust area, its Java home and the session that owns it. Line counts are from `wc -l`, to show the size of each
job. "Ported" means it is in `java/` now. "Not needed" means Java has no equivalent need. **(Q)** marks an open
question, listed in section 6.

### 4.1 Ranges (`java/ranges`, the Ranges session)

**The map core, `ranges/native/continents/` (about 24,000 lines):**

| Rust | Lines | What | Java home | Status |
|---|---|---|---|---|
| `mod.rs` | 1,378 | the world: home, warp, tile cache, `column()` | `horizons.ranges.map.World`, `Column` | ported: the full `column()`, landforms on, matches Rust's `column_golden` 0x4999d95b361a2ea8; the read-only tile list |
| `ops.rs` | 510 | hashes, RNG, noise, distance transforms, filters | `horizons.ranges.map.Ops` | ported |
| `tile.rs` | 1,624 | the 16 km tile: land, uplift and erosion, rivers, climate | `horizons.ranges.map.TileGen`, `Tile`, `Beds` | ported (9/9 Rust tiles) |
| `climate.rs` | 177 | the climate mosaic | `horizons.ranges.map.Climate` | ported |
| `isles.rs` | 270 | tropical islands | `horizons.ranges.map.Isles` | ported |
| `landform.rs`, `peaks.rs`, `carve.rs`, `arch.rs` | 2,357 | landforms, summits and volcanoes, undercuts, arches | `horizons.ranges.map.Landform`, `Peaks`, `Carve`, `Arch` | ported; sites, site columns, hollows, arches, world helpers match Rust |
| `senses.rs` | 722 | the senses for the other mods | `horizons.ranges.map.Senses`, behind `horizons.ranges.api` (`MapRanges`) | ported; the reader runs on its own low-priority thread |
| `surface.rs` | 805 | ground materials | `horizons.ranges.map.Surface` + `horizons.ranges.mc` | ported |
| `ecology.rs`, `plants.rs`, `trees.rs`, `species.rs` | 2,966 | what grows where; the tree library | `horizons.ranges.map.Ecology`, `Plants`, `Trees`, `Species`; `horizons.ranges.mc.Features`, `Decoration` | ported; the tables frozen in `resources/ranges/tables` (Q4, `java/ranges/TABLES.md`) |
| `detail.rs`, `boulders.rs`, `glaciers.rs`, `summits.rs`, `scree.rs`, `forest.rs`, `rivers.rs`, `shores.rs` | 3,194 | the small-scale detail | `horizons.ranges.map.Detail`, `Boulders`, `Glaciers`, `Summits`, `Scree`, `Forest`, `Rivers`, `Shores` | ported |
| `geothermal.rs` | 1,439 | hot ground, geysers, springs | `horizons.ranges.map.Geothermal` | ported; sites and blocks match Rust |
| `caves/` (`mod.rs`, `biome.rs`, `upper/` 12 files, `deep/` 10 files) | 8,922 | natural caves and the fantasy caves | `horizons.ranges.map.caves`, `.upper`, `.deep`; `mc.Fill` | ported |

**The Ranges glue, `ranges/native/`:**

| Rust | Lines | What | Java home | Status |
|---|---|---|---|---|
| `terrain.rs` | 2,233 | worldgen hooks: fill, surface rule, detail plan, far water | `horizons.ranges.mc` (`RangesChunkGenerator`, `Fill`, `Features`, `Decoration`, `MapDensity`, `Biomes`) | ported; the far-terrain parts are replaced by Distant Horizons (Q8) |
| `glue.rs` | 707 | client and server host, fallback water, the seed to the client | `horizons.ranges.mc` (`Hello`, `Spawns`, `TileAhead`) + `mc.client` (`RangesClient`, `RiverCurrent`) | ported: the join payload (Q3), the rivers' current, the deep lush caves' sniffers. The fall-back water fill is not needed (the fill runs in generation) |
| `flow.rs` | 173 | rivers drawn running (the fluid mesher) | `horizons.ranges.mc.client.FlowMap` + `FlowingFluidMixin` | ported (Q6): a still source's sprite turns downstream where a river runs; the mesher's view only |
| `commands.rs` | 36 | `/ranges` | `horizons.ranges.mc.Commands` | ported (`/ranges`, `status`, `river`) |
| `hooks/` (25 files), `horizon-mixin.toml` | 554 | Horizon's injection stubs | Fabric events and mixins | not needed as files; the far-terrain hooks are not needed at all |
| `worldgen/` (292 JSON files) | | trees, plants, biomes as worldgen data | `src/main/resources/data/ranges/worldgen` | frozen as data (Q4); the rest written by `gradlew :ranges:dataGen`, checked by `mapCheck` |
| (new on Java) | | the world type in Create World | `data/minecraft/tags/worldgen/world_preset/normal.json`, a lang entry "Ranges", default selection with a config option to keep vanilla's Default | done (Q12): `RangesConfig` `default-world-type`, `CreateWorldDefaultMixin` |
| `api/` (`lib.rs`, `watch.rs`) | 456 | the face Ranges shows the others; a stall watch | `horizons.ranges.api` | done: `MapRanges` replaces the stub on a Ranges world. `watch.rs` is not needed (Java has the server watchdog and profilers) |

**Ranges' tools:**

| Rust | What | Java home | Status |
|---|---|---|---|
| `tools/preview/tests` (`tile_golden`, `column_golden`, `caves`, `senses`, `reader`, ...) | the oracle | `java/ranges/src/headless` | `tile_golden` ported as `mapCheck`. Port each test beside its feature |
| `tools/preview/src` (renders, scans, measures) | dev renderer | `horizons.ranges.proof.Render` | port only what is needed to show work |
| `tools/probe` | in-game probes | `pack-tests` | reference; `ranges_lod` and `lod_fill` are not needed |
| `ranges/continents/` (Python prototype), `make_world.py`, `docs/` | history | | reference only |

### 4.2 Big Skies (`java/big-skies`, the Big Skies session)

| Rust | Lines | What | Java home | Status |
|---|---|---|---|---|
| `skies/mod/src/lib.rs` | 1,301 | the mod's core: weather state, settings | `horizons.bigskies.Skies` (common, behind `SkiesHost`) | **ported** (claude/java-skies) |
| `skies/mod/src/sim.rs` | 1,196 | weather systems drifting with the wind | `horizons.bigskies.sim` (common, no Minecraft) | **ported**: bit-identical to Rust over seven game days (`headlessCheck`) |
| `skies/mod/src/land.rs` | 348 | the land under the sky (from Ranges) | `horizons.bigskies.land` | **ported**; land.rs tests 7/7 (`LandCheck`) |
| `skies/mod/src/falls.rs` | 341 | waterfalls near the player, from the blocks | `horizons.bigskies.Falls` | **ported** |
| `skies/mod/src/noise.rs` | 165 | seeded noise | `horizons.bigskies.sim.Noise` | **ported** (its own, as in Rust) |
| `skies/mod/shaders/skies.wgsl` | 1,719 | the sky, clouds, fog, rain, rainbow, aurora (one post pass) | GLSL in `assets/big_skies/shaders/post` | **ported**; drawn by `SkyPass` (Q1 solved) |
| `skies/native/glue.rs` | 1,194 | client and server halves; vanilla weather in step; the climate read | `server/SkiesServer`, `server/SkiesConsole`, `client/SkiesGlue`, `net/SkiesNet` | **ported** (column reads from the client's own chunks) |
| `skies/native/post.rs` | 1,124 | Horizon's post pass (from Orbital Laser, MIT) | | not needed as code (**Q1**) |
| `skies/native/commands.rs` | 236 | `/skies` | `client/SkiesCommand`, `SkiesSettings` + `client/SkiesScreen` (the buttons) | **ported** (client command; the console's queued for the host's sky, as on Horizon) |
| `skies/native/api/` | 194 | `weather()` for Wilds; the land bridge | `horizons.bigskies.api`, `horizons.bigskies.land` | interfaces, stub and bridge done |
| `skies/native/engine/horizon_sdk.rs` | 931 | Horizon's native SDK | | not needed (its `Weather`, `LandHere` types are in Java now) |
| `skies/native/hooks/`, `horizon-mixin.toml`, `skies/tools` | | Horizon packaging and build | | not needed |

### 4.3 Horizon Wilds (`java/wilds`, the Wilds session)

All under `horizon-wilds/mod/api/src/`.

| Rust | Lines | What | Java home | Status |
|---|---|---|---|---|
| `wind.rs`, `data/flora.wgsl` | 594 | wind in plants | `horizons.wilds.Wind`, `WindMath`, the Sodium shader patch | ported (proof): the game's own plants sway |
| `lib.rs` | 2,236 | the hooks; one reading of the place drives all | `horizons.wilds.Wilds` (State, Settings, tick, frame, sense, read_land, read_sky), `client.WildsClient`, `client.WildsHost` | ported (`LibCheck`); `/wilds` commands, `config/wilds.properties` |
| `env.rs`, `cave.rs`, `flight.rs`, `habitat.rs` | 1,913 | the place: hour, weather, wind, canopy, cave depth, flight, habitat | `horizons.wilds.env` | ported (`HabitatCheck`, `CaveCheck`, `EnvCheck`, `FlightCheck`) |
| `scan.rs` | 873 | the block scan round the player | `horizons.wilds.scan`, `client.LandScan` | ported (`ScanCheck`) |
| `soundscape.rs`, `synth.rs`, `sampler.rs`, `room.rs`, `rivers.rs`, `bank.rs`, `bank_files.rs`, `audio.rs` | 4,258 | the soundscape and its mixer | `horizons.wilds.audio`, `client.audio` | ported on Minecraft's sound engine (static beds, seek mixin, EFX echo); headless checks pass; not heard in game; the limiter on the voices' gains, once a tick, from an estimate of the peak |
| `data/sounds/` (138 CC0 recordings, `NOTICE.md`) | | the recordings | `assets/wilds/sounds` (OGG) | converted, all 138, credits in `NOTICE.md` |
| `motes.rs`, `sprites.rs`, `volcano.rs`, `data/motes.wgsl` | 2,617 | pollen, fireflies, foam, embers, smoke | `horizons.wilds.motes`, `client.render.MotesPass` (one batched pass) | ported (`MotesGameTest`) |
| `beach.rs` | 327 | shells and starfish, drawn | `horizons.wilds.beach` | ported (`BeachGameTest`: 37 finds of 7 kinds) |
| `water.rs`, `data/water.wgsl`, `data/sea.wgsl` | 1,657 + shaders | waves and the water look | `horizons.wilds.water` (Sodium water quads tagged as the plants are; the look a pass of its own) | ported (Q5): `client.render.WaterLook`, `SeaMesh`, `client.WaterMaps` (`WaterGameTest`) |
| `slag.rs`, `data/slag.wgsl` | 378 + shader | molten slag in the copper caves | `horizons.wilds.slag`, `client.render.SlagPass` | ported with the 1.0.1 fix dddb89b (`SlagCheck`, `SlagGameTest`) |
| `render.rs`, `render/scenes.rs`, `data/*.wgsl` (the rest) | 3,730 + shaders | Wilds' draw passes; off-game test scenes | `horizons.wilds.client.render` | ported: one hook after `LevelRenderer.render` (Q5); test scenes are client gametests; the undergrowth (plant pass, flora.wgsl, light.wgsl) is `FloraPass` (`FloraCheck`, `FloraGameTest`) |
| `engine_check.rs`, `watch.rs` | 303 | Horizon engine test; stall watch | | not needed |
| `horizon-wilds/preview`, `tools/`, `dev/` | | the sprite sheet, WAVs and scenes off-game; build and sound tools | `java/wilds/src/headless` | port the checks that guard loudness and timing |

### 4.4 Not part of the Java port

- `rivers/` (Horizon Rivers): not one of Hydrology's three mods. Ranges' `flow.rs` came from it.
- `deprecated/`: Natural Lighting, retired.
- `launcher/`, `tools/` (the Horizon modpack build), `engine/` (see section 5), `play.cmd`, `add-to-launcher.cmd`,
  `settings.txt`: Horizon only.

## 5. The engine patches

`engine/patches/` holds 27 patches to Horizon (Nightly `fdc87ae`) that the pack needed. Java has no engine to patch.
Each patch is either a Fabric API call, a mixin, or not needed. They were classified by their subject and summary,
and by which of the mods calls the capability. None was ported.

| # | Patch | What it does | On Java | Owner |
|---|---|---|---|---|
| 1 | Far terrain: smooth ground | draws the far terrain's coarse tiles as a sloped surface | not needed: Horizon's own far terrain (LOD). Java has none built in (Distant Horizons is a separate mod; **Q8**) | none |
| 2 | Worldgen: a world's `horizon-worldgen` folder | lets a save carry its own noises, density functions and presets | not needed: Java datapacks and world presets do this; Ranges ships its preset in its jar | none |
| 3 | World loading: the world's own seed wins | keeps a pre-made world's seed over `--seed` | not needed: Horizon's launcher quirk | none |
| 4 | Shader packs: rebind the world blit | a mod's post pass shows under a shader pack | not needed as such; part of **Q1** (Big Skies' sky under Iris) | none |
| 5 | Far terrain: close smooth-ground seams | skirts between far tiles; remesh on change | not needed (far terrain) | none |
| 6 | Graphics: `farTerrain` smooth only when it says so | setting parse | not needed (far terrain) | none |
| 7 | Worldgen: bundled data only for the bundled generator | stops bundled biomes leaking into a custom biome source | not needed: Java loads each dimension's generator and biome source from its preset | none |
| 8 | height_map: leave failed samples out | a dev tool's statistics | not needed (Horizon dev tool) | none |
| 9 | Mods: `world.read-climate` | a mod reads the generator's biome and climate at any columns, loaded or not | not needed as a patch: Big Skies' server half calls `BiomeSource.getNoiseBiome` with the level's `RandomState` sampler itself, a slice a tick, through `RangesApi.readBuilt` on a Ranges world; the answer goes to the client by Fabric networking | big_skies |
| 10 | Mod passes: `frame.time.x` | the seconds since start, for a post pass | not needed as a patch: the mod passes its own time uniform; part of **Q1** | big_skies |
| 11 | height_map: `--raw` | dev tool | not needed | none |
| 12 | height_map: `--biomes` | dev tool | not needed | none |
| 13 | Mods: `world.push-player` pushes the boat | a river's push carries the boat ridden | not needed for Hydrology (only Horizon Rivers calls it). If Rivers is ever ported: `Entity.getRootVehicle().addDeltaMovement` on a tick event | none |
| 14 | Worldgen: the Continents map, `horizon:continents` density, water | the map as a density function and the rivers' water fill | not needed as a patch: Ranges is its own `ChunkGenerator` on Java (`RangesChunkGenerator`, done in the proof), so the map, the water and the surface are its own code | ranges |
| 15 | Continents: each river's current, `world.read-density` | river currents as density functions; a mod reads named density functions | not needed: on Java Ranges reads its own map (`Column.currentX`/`Z`); other mods get currents through `Senses.flow()`. Only Horizon Rivers called `read-density` | ranges |
| 16 | Aurora: sun and moon shadows | Horizon's built-in shading path ("Aurora", its renderer, not the northern lights) | not needed: Java has no Aurora (shadows are a shader pack's job) | none |
| 17 | Aurora: dynamic lights | per-pixel held lights under Aurora | not needed | none |
| 18 | Aurora: water with waves, reflections | Aurora's water | not needed; Wilds' own water look is **Q5** | none |
| 19 | Aurora: sunrays | Aurora post pass | not needed | none |
| 20 | Aurora: bloom and grade | Aurora post pass | not needed | none |
| 21 | Aurora: `render.set-lighting` | a sky mod tells Aurora (and any pack) its sky's light and colours | not needed for Aurora. Telling Iris packs (as `frame.mods[0..2]` does on Horizon) would be Iris custom uniforms (**Q9**) | big_skies (if wanted) |
| 22 | Aurora: steady water far off | Aurora's water at a distance | not needed | none |
| 23 | Mods: `commands.usage` | a mod's sub-commands suggested in chat | Fabric API: Brigadier trees through `CommandRegistrationCallback` (server) and `ClientCommandRegistrationCallback` (client) complete as you type with no patch | ranges, big_skies, wilds |
| 24 | Far terrain: keep tiles for a return | far-terrain cache | not needed (far terrain) | none |
| 25 | Far terrain: a return samples the seam fresh | far-terrain seams | not needed (far terrain) | none |
| 26 | Soft biome edges: colours over 30 blocks, surface edge blend | wide grass, leaf and water colour blending; interlocking surface edges | colours: not needed at first (vanilla's Biome Blend option goes to 7; wider would be a mixin on vanilla's and Sodium's colour blending, **Q10**). Surface edges: Ranges' own surface code, since it is its own generator | ranges |
| 27 | Mods: `render.set-water-flow` | still-water tops drawn with the flowing sprite, downstream | mixin on Sodium's fluid renderer (and vanilla's `LiquidBlockRenderer` without Sodium) to draw river tops flowing; part of **Q6** | ranges |

So on Java, **four patches still map to real work**: 9 (Big Skies' climate read, plain vanilla calls), 23 (commands,
Fabric API), 26 (optional colour blending, a mixin) and 27 (rivers drawn running, a Sodium mixin). Patches 14 and 15
become Ranges' own generator. The far terrain (1, 5, 6, 24, 25), Aurora (16 to 22), the dev tool (8, 11, 12) and the
Horizon-only loading fixes (2, 3, 4, 7) are not needed.

## 6. Questions: decided and open

Decided 2026-12-16 by the coordinating session, as James's plan for the first Java release. Q1 stays open; Q5 is decided (by the Wilds session).

1. **Q1. How Big Skies draws the sky and Wilds draws its passes on 26.4 without a shader pack. OPEN.**
   - On Horizon both are post passes over the world (WGSL) that read its depth.
   - On Java 26.4 the renderer is new: Mojang's 26.x pipeline, which also gives Sodium 0.9 its terrain path. The
     candidates are:
     - a custom render pipeline at Fabric's world-render events;
     - vanilla's post-effect chains;
     - replacing the vanilla sky and cloud renderers by mixin.
   - **Each session proves its own render path first**, before building on it, as the wind was proved:
     - the Big Skies session for the sky, clouds, fog and rain;
     - the Wilds session for its own passes.

     The WGSL is rewritten in GLSL. Also to settle: what each does under Iris.

   **Big Skies: DECIDED and proved, 2026-12-16** (`claude/java-skies`; `java/big-skies/docs/q1-proof-*.png`).
   - **Chosen: Big Skies' own two-stage pass, run by a mixin right after the level's frame graph.**
     - **The hook:** `LevelRendererMixin` injects into `LevelRenderer.render` just after `FrameGraphBuilder.execute`.
       At that point the world (terrain, entities, water, particles) is in the main target with its depth, and the
       hand and the HUD are not drawn yet. This is Horizon's `native_world_drawn`.
     - **The camera:** `GameRendererMixin` takes the level's projection as the world was drawn with it (bob, hurt
       tilt and nausea included).
     - **The pass:** `horizons.bigskies.client.render.SkyPass`, as on Horizon (`skies/native/post.rs`).
       1. It copies the world's colour.
       2. `skies_half` draws the sky, clouds, fog and far rain into two RGBA16F pictures half the window's size,
          reading the world's depth.
       3. `skies_join` joins them over the world with the near effects, writing the main target.
     - **The data:** the mod's words (the grid, the noise volume, falls, rain cover, floors, vents) go in a
       `RGBA32_UINT` texel buffer, the same kind Mojang's terrain uses. The frame and the sixteen parameters go in
       one std140 block laid out as post.rs `FrameUniform`. The GLSL is in `assets/big_skies/shaders`.
   - **Why this and not the others:**
     - **Fabric's `LevelRenderEvents`** (END_MAIN and the rest) fire inside vanilla's open main render pass. On 26.4's
       renderer ("renderpearl", Vulkan by default) a texture copy or a render pass of our own can't run there.
     - **Vanilla's post-effect chains** take only textures and fixed uniforms. They have no data buffer of 400 KB and
       no per-frame camera, and they run after the hand.
     - **Replacing vanilla's sky and cloud renderers** draws before the terrain, without its depth. The sky would
       then not fog the land, the rain would not stop at roofs, and lightning would not stand behind hills.
     - The hook chosen needs two small mixins, and it uses only Mojang's public device API: `CommandEncoder`,
       `RenderPass`, `RenderPipeline`, texel buffers and timestamp queries.
   - **Proof** (`gradlew :big-skies:runClientGameTest`; Vulkan, RTX 3080, Sodium 0.9.4, no shader pack, 960x540):
     - the pass ran on every frame;
     - the distance read from the depth at a stone wall 39.5 blocks off was 39.2 blocks, within the test's one
       grey step;
     - the sky read no depth;
     - the data word drew its band in the sky;
     - the proof pass costs 0.05 ms of GPU time (mean of 301 frames, from timestamp queries).
   - **Checked headlessly:** the shaders compile to SPIR-V with the game's own `GlslCompiler`, for both depth
     conventions (`:big-skies:headlessCheck`).
   - **Not yet run:** the OpenGL backend, AMD and Intel drivers.
   - **Under Iris (not installed, as it is not approved):** Big Skies leaves its pass off while a shader pack is
     active. This follows the convention: the player's pack draws the sky.
   - **Shared with Wilds:** the same hook and conventions, not shared code, since each mod must work alone. Big Skies'
     mixin has priority 900, so the sky is drawn first and Wilds' passes go over it. The Wilds session was told
     2026-12-16.
   - **Draw order, settled 2026-12-16 by Horizon's own order:** Horizon draws Big Skies' pass first and Wilds' passes
     after it (`horizon-wilds/mod/api/src/render.rs`: "after the world and its post pass"). On Java, Big Skies runs
     inside `LevelRenderer.render` and Wilds after `levelRenderer.render(...)` in `GameRenderer.renderLevel`, which
     gives the same order with no shared hook.
   - **Iris:** `ShaderPacks` asks Iris's public API (`IrisApi.isShaderPackInUse`) by reflection. While a pack is in
     use, the pass is off and vanilla's clouds, fog and rain are left alone. This is not run, because Iris is not
     installed.
2. **Q2. Wilds' sound. DECIDED: Minecraft's sound engine.**
   - Use custom `SoundInstance`s, with streaming for the long beds and OpenAL effects for the echo.
   - Why: it works with the game's volume sliders, its device handling and mods such as Sound Physics, and it needs
     no audio stack of the pack's own.
   - **The exception:** if the Wilds session finds a concrete thing the sound engine can't do, it must say so (what,
     and why) before building a stream of its own.
3. **Q3. The seed to the client. DECIDED: a payload on join.**
   - The server sends the world's seed and its generator (Ranges or not) to the client in a Fabric payload as the
     player joins. Rust's `ranges:hello` and `glue.rs client_seed` do the same.
   - The client builds its own read-only senses from that, as on Horizon. Its reader builds no tile and only reads
     tiles already built.
   - **Without the payload** (a server without Ranges, or a vanilla world), the client degrades: Ranges' features
     are off, and `RangesApi.seed()` is empty.
   - Why: it keeps the senses off the server thread and off the network, as on Horizon.
4. **Q4. Generated tables. DECIDED: freeze the outputs.**
   - Covers what `ranges/tools/plants.py` and `trees.py` generate (`plants.rs`, `trees.rs`) and the JSON in
     `ranges/native/worldgen/`. These go into Java as resources and data, checked against 26.4's formats.
   - The Python generators stay in the repository untouched.
   - The Ranges session adds a note (in `java/ranges/`) on how to regenerate the tables and bring them over again.
   - Why: it is the quickest way, and it keeps one source of the tables.
5. **Q5. Wilds' water look. DECIDED AND PROVEN (Wilds session, 2026-12-16): a pass of Wilds' own after the world is
   drawn, as on Horizon.** This covers the reflections, the glitter path, foam and the far-water map.
   - **The hook:** a mixin on vanilla `GameRenderer.renderLevel()`, right after its call to `LevelRenderer.render`
     (the whole frame graph: sky, terrain, water, entities, particles, clouds, weather) and before the hand and the
     HUD. That is Horizon's `world_drawn`. It takes the level's projection (view bob included) and the camera from the
     method's locals (MixinExtras `@Local`). It is a vanilla class: Sodium replaces the chunk renderer inside
     `LevelRenderer`, not this call, so the hook is the same with or without Sodium.
   - **The pass:** the main target's colour is copied to a texture of Wilds' own (a pass can't read what it draws
     into). Its depth is sampled directly: the main target's textures allow it, and the pass attaches only the
     colour. One full-screen triangle with a `RenderPipeline` of Wilds' own (`wilds:core/water_look`, GLSL 330 like
     vanilla's) draws into the main colour. 26.4 compiles a mod's pipeline on first use (the fallback
     `PipelineCache`), so nothing is registered. The water map goes up as an `RGBA32_FLOAT` texture, and the
     uniforms in a `MappableRingBuffer`. The depth is reverse Z (cleared to 0), and the NDC z follows
     `RENDERPEARL_DEPTH_IS_ZERO_TO_ONE`, as vanilla's `screentriangle.vsh` does.
   - **Why this way:**
     - It reads both the picture and its depth after everything translucent is in, which the water look needs.
     - Fabric's `LevelRenderEvents` hand over the open main render pass, whose colour is the attachment, so a pass
       there can't read the picture.
     - Vanilla's `PostChain`s are data-driven: they can't take Wilds' map texture or per-frame uniforms without the
       same plumbing.
     - Tagging water quads in Sodium (as the wind does) can move the surface, but not reflect the shore or lay foam
       by the map.
   - **Proof** (`gradlew :wilds:runClientGameTest -PwildsTests=water`; Vulkan, RTX 3080, Sodium 0.9.4, no shader
     pack): moving glints drawn on a pool from the depth and a water-height map.
     - 98.0 % of the pixels the pass changed were water.
     - Frames 5 ticks apart differ by 16.0 % with the look on, and by 1.0 % with it off (the game's own animated
       water texture).
     - The pass costs the GPU 0.020 ms a frame at 960x540 (timestamp queries round it), and the render thread
       0.014 ms.
   - **Under Iris:** the hook still runs after the pack's world. Whether to step aside under a pack is settled with the
     full look.
   - The notes for the Big Skies session (the same plumbing for Q1) are in the side-session notes,
     `wilds-render-path.md`.
6. **Q6. Rivers drawn running** (patch 27, `flow.rs`). **DECIDED: wanted, not release-blocking.**
   - The work is a mixin on Sodium 0.9.4's fluid renderer, plus vanilla's `LiquidBlockRenderer` for games without
     Sodium.
   - Owner: the Ranges session. The Wilds session may help, since it already patches Sodium.
7. **Q7. The sky in multiplayer. DECIDED: as on Horizon for the first release.**
   - Each player runs their own sky. `/skies` behaves as it does on Horizon, admin commands included.
   - A shared multiplayer sky is for later.
8. **Q8. Distant Horizons. DECIDED: James approved the Distant Horizons API** (the API jar only, not the DH mod).
   - Ranges depends on `maven.modrinth:distanthorizonsapi:7.3.0` compile-only, and runs without DH.
   - With DH installed, each Ranges overworld gets `horizons.ranges.mc.dh.RangesDistantGenerator`: DH's far terrain
     drawn from Ranges' map (ground, water, top block, biome). `distant-horizons=full` in `config/ranges.properties`
     leaves DH on Ranges' own chunk generator instead.
   - **Done (run with the DH mod, 2026-12-17).** James approved the full DH mod for testing only:
     `maven.modrinth:distanthorizons:3.4.1-26.4` is a `gametestRuntimeOnly` dependency of Ranges' client game test,
     never a dependency of the mod and never bundled. The test (`gradlew :ranges:runClientGameTest`) makes a Ranges
     world, checks Ranges' far generator registers, and shoots the coast from y 230 with DH on and off
     (`java/ranges/renders/dh-on.png`, `dh-off.png`). The far terrain meets the near terrain without a seam and runs to
     the horizon (coast, sea and mountains thousands of blocks off), and the frame and server tick cost nothing once DH
     has settled. Far data is given as DH data sources at any detail (API chunks were never merged into DH's coarse
     levels, so only about 380 blocks showed). Details in `docs/java-ranges.md` section 3.
9. **Q9. Telling shader packs** the sky's light and Wilds' wind (Horizon's `frame.mods`, Iris custom uniforms).
   **DECIDED: after the first release.**
10. **Q10. Soft biome edges** (the colour blend of patch 26). **DECIDED: after the first release.** Vanilla's Biome
    Blend stands in until then.
11. **Q11. Package names. DECIDED AND DONE:** `horizons.ranges`, `horizons.bigskies`, `horizons.wilds` and
    `horizons.packtests`, with the APIs in `horizons.ranges.api` and `horizons.bigskies.api`. The mod ids stay
    `ranges`, `big_skies` and `wilds`. Why: one root for the pack, done while it was cheap.
12. **Q12. The world type. DECIDED: Ranges is listed and is the default.**
    - Create World lists `ranges:ranges` as **"Ranges"**, through the `minecraft:normal` world-preset tag and a
      language entry.
    - Ranges is the default selection, as Ranges takes over Default on Horizon.
    - A config option keeps vanilla's Default as the default instead.
    - Owner: the Ranges session. `vanillaUnchanged` still applies, because a world made with vanilla's presets must
      stay vanilla.

## 7. The safety tests, and their first results

All run by `powershell -File java\test.ps1` (`gradlew verifyAll`); results of 2026-12-16 on the i9-11900KF, with
other sessions busy beside it. See section 8 for the numbers.

- **The map against Rust** (`:ranges:mapCheck`): 9/9 golden tiles identical to the Rust hashes (`tile_hashes.txt`,
  regenerated 2026-12-14 on 88ca848; the continents code is unchanged since). The base-column grid matches its
  golden.
- **Wilds' headless check:** passes (Sodium hooks, shader anchors, SPIR-V compiles, std140 layout, sway maths).
- **The mods without each other:** `degradedAlone` and `degradedTogether` pass.
- **Vanilla worlds unchanged** (`vanillaUnchanged`): see section 8.
  - **How it works:** a dedicated server with only the test harness, then one with Ranges, Big Skies and Wilds as
    well. Both use seed 20261112 and the vanilla preset.
  - **What it checks:** each generates the same 24 chunks: 20 overworld chunks from spawn to 16 km, 2 in the Nether
    and 2 in the End. Each chunk is hashed with every block state, biome cell and block entity, and all 24 must match.
  - **Why a server run and not a Fabric gametest:** the gametest server always plays a flat world (seed 0,
    `WorldPresets.FLAT_ALL_DIMENSIONS`, `GameTestServer`), so it can't generate a vanilla-preset world.
  - **Making it repeatable.** Vanilla alone is not repeatable chunk for chunk: two runs of vanilla alone differed in
    12 of 24 chunks. A chunk's final blocks depend on the order in which it and its eight neighbours run their
    FEATURES step (overlapping ores and trees), and that order follows thread timing. One worldgen thread
    (`max.bg.threads=1`) was not enough: 1 of 24 still differed (two coal ore blocks at a chunk edge), as did 7 of 24
    when the 3 x 3 was loaded at once. So the probe decorates each chunk's 3 x 3 neighbourhood itself, one chunk at
    a time in a fixed order: a chunk's FEATURES step needs only TERRAIN round it, so nothing else decorates
    meanwhile. Only then does it take the chunk to FULL and hash it, before it has ever ticked. With that, two plain
    runs and two modded runs gave the same 24 hashes, all four.
- **Server tick** (`serverTick`): see section 8. It ticks a Ranges world with the pack while new chunks generate. Only
  Ranges' generator runs in it so far. Big Skies' server half and Ranges' reader join it when ported.

## 8. Results log

(filled in by each run that matters; newest first)

**2026-12-16, after the package rename (Q11)**:
- `java\test.ps1` exited 0 in 3 min 42 s.
- mapCheck 9/9 and the base columns as recorded; Wilds' headless check passed; degradedAlone and degradedTogether
  passed.
- vanillaUnchanged **24/24**.
- serverTick: mean 2.04 ms, p99 8.92 ms, max 22.03 ms, 0 over 50 ms.
- The client gametest was not rerun. The rename left its wiring alone: `horizons.wilds`, its mixin config and its
  gametest entrypoint are unchanged.

**2026-12-16, the skeleton** (`powershell -File java\test.ps1`: exit 0, 2 min 39 s, warm cache; i9-11900KF with
other sessions busy):

| Test | Result |
|---|---|
| `:ranges:mapCheck` | 9/9 Rust golden tiles identical (each 3.3 to 6.5 s); base columns `b4cd62929715c1a8` as recorded |
| `:wilds:headlessCheck` | passed (all checks "ok") |
| `degradedAlone`, `degradedTogether` | passed |
| `vanillaUnchanged` | **24/24** identical (seed 20261112). Before it went into the suite: two runs without the pack and two with it gave the same 24 hashes |
| `serverTick` | 600 ticks after 200 warm-up in a Ranges world, new chunks generating: mean 1.98 ms, p99 11.74 ms, max 24.76 ms, **0 over 50 ms** |
| `:wilds:runClientGameTest` (run once after the move, by agreement; opens a window) | passed: changed pixels 12.97 % (wind on, t0 vs t3), 12.84 % (t3 vs t6), 0.00 % (wind off), 23.93 % (on vs off). The proof had 13.70, 12.80, 0.00 and 24.10 % |

What these do not yet prove:

- `serverTick` covers 60 chunks of travel from spawn. It may not cross into a new map tile, so a cold tile build
  during play is not yet covered. It should travel further once the reader and Big Skies' server half exist.
- `vanillaUnchanged` checks only what is saved in the chunk: blocks, biomes and block entities. It does not check
  entities, or anything outside the 24 chunks (structures that start far off are covered only where they reach these
  chunks).
