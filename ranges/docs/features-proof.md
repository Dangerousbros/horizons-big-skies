# Features proof: Ranges' own vegetation, ground features and biome choice

Branch `claude/ranges-features-proof-a69a07`, on the foundation stage (`5bb92e4`). Pinned engine `fdc87ae` (read only).
Seed 20261112. Vanilla blocks only, no progression changes. Playtest folder: `Horizons/ranges-playtest-3-features`.

This stage proves the route, in the running game, by which Ranges adds its own trees and ground features and
places them from its own terrain data. It also settles how Ranges chooses biomes. The content is deliberately tiny.

## What was built

One biome, **`ranges:riverwood`**: a copy of `minecraft:forest`, used only by Continents worlds. Ranges places it
from its own map, on temperate ground within 40 blocks of water and 3–60 blocks above the sea (6% of land on this
seed). It has the forest's own features plus:

| Item | What | Feature types | Placement |
| --- | --- | --- | --- |
| (a) new tree | **Great oak**: a 2×2 oak trunk 24–32 tall, a blob crown, trunk and leaf vines. Vanilla has no 2×2 oak. | `tree` (`giant_trunk_placer`, `blob_foliage_placer`, `trunk_vine`, `leave_vine`) | `rarity_filter` 2, `in_square`, `surface_water_depth_filter`, `heightmap` OCEAN_FLOOR, `biome`, `block_predicate_filter` (`would_survive` oak sapling) |
| (b) ground patch | **Mossy clearing**: a disk of podzol, coarse dirt and moss over the turf, with an andesite and a mossy cobblestone boulder | `sequence` of `disk` (`rule_based` provider, `weighted` fallback) and two `block_blob` | `rarity_filter` 3, `in_square`, `surface_water_depth_filter`, `heightmap` OCEAN_FLOOR_WG, `biome`; inside the sequence `heightmap` MOTION_BLOCKING and `offset` |
| (c) terrain-keyed | **Streamside azaleas**: azalea / flowering azalea bushes on a one-block oak stem, only on dry ground within 5 blocks of a *stream* (not the sea) | `tree` (`straight_trunk_placer`, `bush_foliage_placer`, `weighted` provider) | `count` 24, `in_square`, `surface_water_depth_filter`, `heightmap` OCEAN_FLOOR, `biome` + **Ranges' rule**, `would_survive` |
| trial | **Cliff ores**: coal, iron and copper seams in steep rock faces | `ore` (4 targets: tag and block matches, deepslate variants) | `count`, `in_square`, `heightmap` WORLD_SURFACE_WG, `offset` (uniform x/z ±2, y 0–12), `block_predicate_filter` (`all_of`, `matching_blocks`, `any_of` with offsets), `biome` + **Ranges' rule** |
| trial | **Fossil**: vanilla's fossil spine and skull templates on the surface | `template` | `rarity_filter` 24, `in_square`, `surface_water_depth_filter`, `heightmap` WORLD_SURFACE_WG, `biome` |

The three stage-4 groves (cherry and spruce stands added to vanilla's forest, flower forest, old-growth birch forest
and meadow by "swap" copies) were moved from code in `terrain.rs` into the same data files. They behave as before.

## Results

### In the game (playtest build, seed 20261112)

Read back with `tools/features_ingame.py` (blocks through `horizon-ctl blocks`, then a screenshot at each place):

| Place (`go.cmd`) | Read back | Shot |
| --- | --- | --- |
| `oak` | 2×2 oak trunk at -2825 -407, 27–28 logs per column, top log y 104; 201 vines in the box | [oak](features-proof/oak.jpg) |
| `azalea` | 137 azalea and 90 flowering azalea leaves along a stream (80 water blocks in the box) | [azalea](features-proof/azalea.jpg) |
| `clearing` | 33 podzol, 20 coarse dirt, 13 moss, 33 andesite, 5 mossy cobblestone at 646 101 -601 | [clearing](features-proof/clearing.jpg) |
| `fossil` | 37 bone blocks (a spine) at -2297..-2287 83 -123 | [fossil](features-proof/fossil.jpg) |
| `cliffore` | a steep face with exposed coal and copper (63 coal, 27 copper in the box). **Not proof of the trial:** the same copper is there with the trial off (vanilla's ore); see *What doesn't work* | [cliffore](features-proof/cliffore.jpg) |

A wider scan of 190×190 blocks of riverwood found two great oaks (both 2×2 trunks 26–28 tall).
[Riverwood](features-proof/riverwood.jpg) (`go.cmd riverwood`): the broadleaf riverwood with great oaks, beside
old-growth taiga across a stream. The preview's `biome` command gives `ranges:riverwood` at every proof place.

### Headless (`tools/probe/features_probe.rs`, 39 riverwood chunks, each generated and decorated in a 3×3 region)

| Measure | Own biomes on | Off (`RANGES_OWN_BIOMES=off`, same chunks) |
| --- | --- | --- |
| Ranges features the game can't decode | 0 | 0 |
| Picker agrees with Ranges' rule | 15,625 of 15,625 points (886 riverwood) | — |
| Oak logs more than 18 above the ground (great oaks) | 121 | 1 |
| Podzol / coarse dirt / moss / mossy cobblestone | 313 / 265 / 191 / 133 | 0 / 197 / 0 / 0 |
| Azalea + flowering azalea leaves | 317 + 232 (389 columns, **0** more than 8 blocks from water) | 0 |
| Bone blocks (fossils) | 60 | 0 |
| Coal / iron / copper ore within the counted window (ground −24 to +40) | 2,405 / 122 / 937 | 2,432 / 121 / 931 |
| …of which exposed to air within 20 of the ground | 20 / 3 / 21 | 12 / 3 / 21 |
| Feature roots placed / failed | 2,426 / 0 | 2,046 / 0 |

**The probe over-counts big trees.** It decorates one chunk whose neighbours are generated but not decorated, so
a great oak always finds clear air. In the game the neighbours' trees are already there, and a big tree needs a
clear column: the probe's first great oak (-2852 -461) is not in the game, while two others are. Use the probe for
"does it decode and place at all", and the game for density.

### Far terrain (LOD)

[Far](features-proof/far.jpg) (from -1700 175 -430, looking west across the riverwood 900–1300 blocks away) and
[near](features-proof/near.jpg) (from -2550 150 -430). No seam in colour or trees where the 32 near chunks end. This
is by construction: the far terrain's biome colours come from `surface_sample`, which asks the same biome source,
so the far terrain shows `ranges:riverwood` wherever the near chunks do. The riverwood's colours are the forest's,
so the eye can't tell it from forest at any distance. The far terrain's own decoration (trees in far tiles) runs
the same decoration plan from whole chunks.

### Vanilla worlds are unchanged

Two comparisons, both with seed 20261112:

1. **Headless, in one process** (`features_probe`): 24 chunks of a vanilla overworld, each generated and decorated in a
   3×3 region and hashed (block ids and biome names): vanilla, then a Continents world built and decorated, then
   vanilla again: **24 of 24 identical**, and 24 of 24 identical between two vanilla generators (determinism).
2. **In the game, against the unmodded pinned build.** Six 32×32 boxes, y -64 to 319, read back block by block
   (state included) at 0 0, 300 -200, -400 350, 800 600, -900 -700 and 1500 100:
   - the **official Nightly fdc87ae** (the launcher's own `horizon-client.exe`), a fresh vanilla world;
   - **this build**: a fresh vanilla world, then the Continents world (teleported into the riverwood), then a
     *second* fresh vanilla world, all in one game process (Save and Quit to Title between them).

   Leaving out water and lava, all three are **identical at all six boxes**. With fluids, a few blocks differ (6 to
   67 a box: water and lava flowing in caves, and stone where they meet). Two reads of the *same* world a minute
   apart differ the same way (61 water blocks at -400 350), so that is fluid flow after generation, not the
   generator. Random ticks were off (`random_tick_speed 0`) and mob spawning off for these reads.

The game log confirms the same-seed hand-over: `Ranges: building a Continents world (seed 20261112)`, then on the
second vanilla world `Ranges: seed 20261112 is a vanilla world's now`. (`horizon-ctl open WORLD` with no seed opens
a world that has no level.dat under a *random* seed. Pass the seed: `open WORLD 20261112`. A first attempt here
missed that and looked like a leak.)

The headless `vanilla_hash.rs` probe was also written to run in an unmodified stage (`stage-pristine`), but the
in-game comparison against the official binary replaced it; it was not run there.

### Cost

`features_probe`, final build, three runs with own biomes on, alternating with three runs with them off
(`RANGES_OWN_BIOMES=off`: no temperature code, no riverwood, so none of its features). Each figure is the time to
generate a 3×3 region and decorate its centre, averaged over the chunks. Another Horizon game was running on the
PC throughout.

| Sample | On (runs) | Off (runs) | Median change |
| --- | --- | --- | --- |
| 39 riverwood chunks | 112.1, 113.0, 110.3 ms | 110.3, 108.6, 96.6 ms | +3.5 ms (+3%) |
| 24 Continents chunks at vanilla's spots (mostly not riverwood) | 106.9, 106.7, 103.1 ms | 102.8, 102.4, 81.1 ms | +4.3 ms (+4%) |
| 24 vanilla chunks, same process | 78.1, 77.0, 75.1 ms | 76.4, 73.9, 78.1 ms | none |

The change is about the size of the noise (the third "off" run was 13–20% faster than the other two, as the
machine quietened). A fair reading is "a few per cent at most". Where it comes from: the temperature field now varies with y (the
riverwood stops 16 blocks under the ground), so it is evaluated per 3D sample rather than per column (each reads
the cached column), and the riverwood places 380 more feature roots per 39 chunks (2,426 against 2,046). The rule hook costs one
cached column read per `ranges:` feature test; `near_stream` reads up to 16 more. Vanilla is untouched.

## How it works

### Data into the bundle

```
ranges/native/worldgen/
  feature/NAME.json          -> ranges:NAME in the `features` bundle (configured features)
  placed_feature/NAME.json   -> ranges:NAME in `placed_features`
  biome/NAME.json            -> ranges:NAME in `biomes`: a copy of a vanilla biome, with placed features added
ranges/native/continents/ecology.rs   what grows where, from the map: biome rules and placement rules
ranges/native/hooks/biome_source.rs   the Continents biome source: swaps, and one entry per rule biome
ranges/native/hooks/feature_terrain.rs  the placement rule hook on the decoration's biome filter
```

`tools/build_native.py` packs every JSON file under `native/worldgen/{feature,placed_feature,biome}/` into
`terrain.rs` as `WORLDGEN: &[(kind, name, json)]` (a `r#"..."#` string per file, minified). It stops if a biome
chosen by rule in `ecology::BIOMES` has no biome file with `"chosen": "rule"`, or the other way round.
`terrain.rs`' RETURN on `WorldgenOverrides::apply` then adds them: `features` and `placed_features` get the entries
of their kind; `biomes` gets each biome built from its `copy_of`; `biome_tags` puts each copy in every tag its
vanilla biome is in; `rules` and `conditions` name the copy wherever they name the vanilla biome (`biome_is`).

A biome file:

```json
{"copy_of": "minecraft:forest", "chosen": "rule",
 "prepend": {"vegetal_decoration": ["ranges:mossy_clearing"]},
 "append": {"underground_ores": ["ranges:cliff_coal"], "vegetal_decoration": ["ranges:great_oak"]}}
```

`prepend`/`append` are keyed by vanilla's decoration step names (`raw_generation` … `top_layer_modification`).
`chosen` is `"swap"` (wherever vanilla's picker would put `copy_of`, the Continents biome source names the copy
instead) or `"rule"` (only where `continents::ecology` chooses it).

A content stage should follow this layout: one JSON per feature, placed feature and biome; rules in `ecology.rs`;
nothing worldgen-shaped in Rust strings. Nothing in a vanilla world names a `ranges:` biome, so the extra
registry entries are inert there (the vanilla comparisons above).

### Direct biome choice (recommended mechanism)

Ranges picks the riverwood from its own map through the **temperature code**:

1. The Continents density function `temperature` (Ranges' own, `terrain.rs` `Field::Temperature`, now 3D) returns
   the column's temperature, except where `ecology::biome(column, y)` holds, where it returns a code: 3.0 for the
   riverwood (`ecology::BIOMES`). Real temperatures stay below 1.5; codes start at 2.0 (`CODE_FLOOR`).
2. The Continents biome source (`biome_source` hook) gets one extra entry per rule biome: temperature exactly at
   its code, every other parameter over ±10 (any value). At temperature 3.0 that entry is an exact match, and every
   vanilla entry is at least 2 away (their temperatures end at 1.0). At a real temperature the code entry is at
   least 1.5 away, which in practice is always farther than vanilla's nearest entry. Measured: the picker and the rule agree at 15,625 of
   15,625 sample points.
3. Every biome lookup the game makes goes through that source: chunk biomes, structure placement, the decoration
   plan, `noise_biomes`, the far terrain's `surface_sample` colours. They all agree with no further hook.

The code is applied only from `SURFACE_DEPTH` (16) blocks below the ground upward, so cave biomes (lush caves,
dripstone, deep dark) stay vanilla's under the riverwood.

Rejected alternatives: a dedicated `presets` entry (the prepared bundle has no `presets.json`; the hook builds the
source itself anyway); rewriting stored chunk biomes after generation (`native_chunk_generate`): the decoration plan
and the surrounding biome region are built before it, so features wouldn't follow; a new climate parameter (the
picker has six fixed axes).

**Limits:**

- **Resolution 4×4×4.** Like every biome, the choice is made per quart (4 blocks) at the quart's centre, so the
  riverwood's edge is stepped by 4 blocks and can miss a feature 1–2 blocks from the line. Block-precise placement
  needs the placement rule below, not the biome.
- **One code per biome, any number of biomes.** Each new rule biome is one more `BIOMES` entry and one more
  parameter point. The rule runs for every quart sample near the surface (one cached column read and a few
  comparisons); cost below.
- **Client.** The client renders riverwood chunks with no errors and the forest's colours: grass, foliage, sky,
  fog, water, music and particles are copied with the biome JSON (`effects`). A content stage can give the biome its
  own colours in its file. Not checked: the biome's *name* on the client. 26.3's F3 screen hides the biome line by
  default, and `horizon-ctl state` doesn't report the biome.
- **Tags.** The copy is put in every biome tag its vanilla biome is in; for forest those are `is_forest`,
  `is_overworld`, `stronghold_biased_to`, `has_structure/abandoned_camp_forest` and `has_structure/trial_chambers`.
  Surface rules and conditions naming `minecraft:forest` name it too. Mob spawns and spawn costs are in the biome
  JSON and are copied. So structures, mobs and the ground behave as in forest.
- **Is a clone identical to its original?** In generation, yes, apart from its added features: same climate
  values, same tags, same surface, same spawns. It differs wherever the engine or a command looks a biome up *by
  name* rather than by tag:
  - `/locate biome ranges:riverwood` fails ("Can't find element ranges:riverwood in minecraft:worldgen/biome"):
    the command's registry is the vanilla list. `/locate biome minecraft:forest` doesn't find riverwood either.
  - Code that tests a biome's name (the stage-4 note: wolf variants are chosen by biome name) treats it as
    not-forest. A content stage that cares must add the copy to the matching tags or accept the difference.
  - Advancements that list biomes by name (Adventuring Time) don't count it.

### Terrain-keyed placement (recommended mechanism)

A **cancellable HEAD on the decoration's biome filter**,
`<World<'_> as PlacementContext>::biome_allows_feature` in `generator_decoration.rs` (`feature_terrain` hook). The
filter is asked for every `minecraft:biome` placement modifier, at the feature's own block position, with the
placed feature's identity. The hook:

1. looks the placed feature's name up (`world.decoration.names`); anything not `ranges:` continues untouched;
2. asks `terrain::feature_allowed(name, seed, position)`: the feature's rule (`ecology::placement`) on the
   Continents map of this world's seed (`world.world_seed()`);
3. returns `false` (not placed) where the rule fails; otherwise the normal biome check decides.

So a Ranges placed feature is written as ordinary JSON with an ordinary `minecraft:biome` modifier, and a rule in
`ecology.rs` adds the map's condition, block-precisely. In a vanilla world there's no Continents map, the rule is
`None`, and the biome check alone decides (and no vanilla biome lists a `ranges:` feature anyway).

Rules so far: `Streamside` (dry, `0 < to_water <= 5`, and the water is a stream's: a channel within
`ceil(to_water) + 1` blocks in one of 16 directions) and `Steep` (`ground_slope >= 1`).

Why this and not the alternatives:

| Mechanism | Verdict |
| --- | --- |
| A Ranges biome per condition (e.g. a "streamside" biome) | 4-block resolution; multiplies biomes; a biome is the wrong unit for "within 5 blocks of a stream" |
| `noise_based_count` / `noise_threshold_count` | vanilla's fixed noises, unrelated to Ranges' terrain |
| Placing blocks in `generate_proto`'s RETURN (where Ranges places water) | runs before decoration, outside the feature system: no trees, no cross-chunk writes, no `would_survive`; fine for ground blocks only |
| `native_chunk_load` + server tick placement | not part of generation: differs between near and far terrain, and order-dependent |
| **Biome-filter HEAD** | block-precise, vanilla features unchanged, one cached column read per test, only for `ranges:` features |

## What doesn't work, or only partly

- **Ores in exposed cliff faces: failed in practice.** The features decode and run, but place almost nothing:
  total coal, iron and copper in the 39 chunks are the same with the trial on or off (within ±1%), and exposed coal
  rose only from 12 to 20. The ore seen in the `cliffore` place is vanilla's. The cause is the placement:
  vanilla's modifiers can only move a feature vertically (`environment_scan`) or by an `offset`, and the position
  starts on top of the ground (`heightmap`), so very few tries land on rock that has air beside it; the
  `block_predicate_filter` then rejects the rest. It can't be steered onto a face. Two findings on the way: the
  map's `Column.slope` is the slope of the coarse 32-block height. It was below 1 on every face, so no column
  passed. The rule now uses `ecology::ground_slope`, the final ground's gradient over 4 blocks, which finds 982
  steep columns in those chunks. The biome-filter hook only answers yes or no; it can't move a position. For real
  face ores the options are:
  - a hook that moves the position onto the face (e.g. on the `offset` modifier, for `ranges:` features);
  - placing the seams in Ranges' own surface pass (`generate_proto` RETURN), where the faces are known;
  - accepting vanilla's own ores, which already show in faces as the strata cut them.
- **Template features: work with vanilla's templates only.** `minecraft:template` with `minecraft:fossil/spine_1`
  and `skull_1` placed (60 bone blocks headless, a spine in the game). Templates load from the prepared
  `worldgen/structure` directory or a data pack (`structure.rs` `StructureResources::template`); the bundle hook
  has no template map, so **Ranges cannot ship its own NBT** without a hook on that loader or a data pack. Blocker
  for custom structures from the mod alone; alternatives: a HEAD on `StructureResources::template` that serves
  embedded NBT for `ranges:` ids, or composite features (`sequence` of `block_column`/`simple_block`), or a data
  pack shipped beside the mod.
- **`/locate biome` and other commands** don't know Ranges' biomes (above).
- **Probe densities of big trees** are too high (above).

## Corrections to `features-research.md`

1. "Select a dedicated multi-noise preset in the Continents saved stem": not needed. The existing `biome_source`
   hook builds the Continents source itself from vanilla's entries, renaming swapped biomes and adding rule
   biomes, so no preset or saved-stem change is needed and old Continents worlds pick the copies up.
2. `features` and `placed_features` are listed as "optional, only when the file exists". The prepared bundle of
   the Nightly has both (`features.json`, 240 entries; `placed_features.json`, 273), and the hook adds to them.
3. "The pinned decoder has no `minecraft:random_patch` arm": true, and vanilla 26.3's own data has none either.
   Vanilla's patches are a placed feature with `count` + `offset` (or `in_square`) modifiers around a
   single-block feature (`patch_grass_forest`, `patch_berry_common`). Use that pattern rather than repeated
   placed-tree attempts.
4. Block state syntax: 26.3 data writes a state provider as `{"id": "minecraft:oak_log", "properties": {...}}`
   (a bare `{"id": ...}` for no properties), an `ore` target's `state` as a plain string, and `block_blob`'s
   `state` as a plain string. The research's `{"type":"minecraft:simple","state":{"Name":...}}` is the older form;
   the arch example was not run.
5. "use the map's slope … in a native placement hook": the map's `slope` is the coarse 32-block slope and misses
   every strata wall and stream cone. Use the final ground's gradient (`ecology::ground_slope`).
6. "a dedicated biome-source extension or a native placement hook": both exist now. The biome-source extension is
   the temperature code above; the placement hook is the biome-filter HEAD. Neither needs a seed check in the
   bundle hook, because the bundle entries are inert in vanilla worlds.
7. "Test Continents followed by vanilla on the same seed in one process": done, both headless and in the game
   (above). In a headless probe, build vanilla with `for_world_with_settings` and a vanilla stem, as the game does;
   `for_dimension` (no stem) after a Continents world with that seed is that world's (the far decoration's fix), so
   a probe built that way reports a false difference (0 of 24 identical).
8. "These examples … have not been run": the cherry and spruce patterns ran in stage 4 and again here
   (`native/worldgen/placed_feature/cherry_grove.json` etc.).

## Tests and tools

- `tools/preview/tests/ecology.rs`: the riverwood's rule and temperature field (codes out of reach of real
  temperatures, caves keep vanilla's, 6.0% of land); streamside points are beside a stream; the steep rule
  reads the final ground.
- `tools/probe/features_probe.rs` (+ `vanilla_hash.rs`): the headless probe above. Copy both into
  `stage/crates/horizon-world/examples/` and build `--example features_probe`.
- `tools/features_ingame.py`: reads the proof back from a running game (the playtest's `horizon-ctl`, its own
  control file), with screenshots.
- `RANGES_OWN_BIOMES=off` in the game's environment turns the rule biomes off (for cost comparisons).

`cargo test --offline --release --no-fail-fast --manifest-path ranges/tools/preview/Cargo.toml -- --include-ignored`
(MSVC environment loaded): all 19 tests in 8 targets pass, including `tile_golden` and `wide_ground_sweep`. The
goldens are unchanged: the riverwood doesn't change `Column`.

## Build

`python ranges/tools/build_native.py --out ranges.hnmod --bundle DIR`, then `horizon-mixins apply --workspace
horizon-native-work/src-fdc87ae --mods DIR --out horizon-native-work/stage-features` (22 injections: the
integration's 21 and `feature_terrain`), then in the stage with VS 2022 Build Tools' `vcvars64.bat`:
`cargo build --offline --locked --profile fast -p horizon-client --bin horizon-client -p horizon-client-lib --bin
horizon-ctl`, with `CARGO_TARGET_DIR=horizon-native-work/stage-features-target`.
