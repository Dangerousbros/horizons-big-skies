# Features through the worldgen bundles

Source revision `fdc87ae`. The bundle hook can add resources, and the saved generator can select a biome
source that uses them. A global edit to a vanilla biome changes that biome in other worlds as well.

## What reaches the hook

`generator.rs::read_bundle` calls `WorldgenOverrides::apply` for these prepared files:

| Required | Optional, only when the file exists |
|---|---|
| `biomes`, `block_tags`, `biome_tags`, `conditions`, `carvers` | `fluid_tags`, `presets`, `features`, `placed_features` |
| `noises`, `densities`, `rules`, `settings`, `world_presets` | `feature_tags`, `state_providers`, `processor_lists`, `structures`, `structure_sets`, `template_pools` |

The generator also calls `apply` with an empty base for `dimensions` and `dimension_types`. Prepared
biome-parameter reports read from `biome_parameters/` enter separately as fallbacks for `presets`.
Structure template NBT takes the separate template loader. `overrides.rs::KINDS` describes pack file
routing, which differs from the list of actual `apply` calls.

Configured features are `features` (pack folder `worldgen/feature` in 26.3). Placed features are
`placed_features`. A biome's `features` is a list of decoration steps. Each step can reference placed
IDs, an array of those IDs or a tag. `generator_decoration.rs::Decoration::new` builds the ordered plan
from the possible biomes of the selected source and resolves its roots through `FeatureCatalog`.

## Keep vanilla worlds vanilla

`horizon-client/src/vanillagen.rs::shared_data_with` caches `GeneratorData` by prepared directory and
`WorldgenOverrides` value, before selecting the world's seed and saved generator stem. The bundle
hook gets a bundle name and map, so a current-world flag or a seed check cannot safely gate a shared
registry mutation.

1. Add configured and placed IDs under `ranges:`. Clone the relevant biome definitions under new
   `ranges:` IDs and append the new roots to their existing vegetation step. Keep the originals intact.
2. Select a dedicated multi-noise preset in the Continents saved stem. Use the same parameter entries
   as the overworld except for the relevant valley biome IDs. The installed bundle has no `presets.json`, so the `apply` hook never sees it.
   Populate `presets` only when the prepared file is present,
   or use inline multi-noise entries in the saved biome source. For a per-world pack, supply the biome
   source inline and make the overlay part of the world before the cache loads.
3. Preserve each cloned biome's tag memberships used by surface rules, structures and features, and
   check client biome IDs and colours. Leave the vanilla source alone. Test Continents followed by
   vanilla on the same seed in one process and in the reverse order.

`native_chunk_generate` can change stored chunk biomes while leaving terrain at `Vanilla`, but the
decoration plan is compiled from the source's possible biomes and the surrounding biome region is
built before this hook. A late biome swap alone is insufficient. For altitude- and valley-sensitive
placement, use the map's slope, elevation and humidity in a dedicated biome-source extension or
a native placement hook. Noise count modifiers use fixed biome-info noise, independent of Ranges' terrain.

## Feature types and minimal resource examples

The executable dispatch is `feature_graph.rs`, with decoders in the named modules. It implements
`tree`, `fallen_tree`, `block_column`, `single_block_pillar`, `simple_block`, `ore`,
`scattered_ore`, `disk`, `block_blob`, `block_pile`, `vegetation_patch`,
`waterlogged_vegetation_patch`, `root_system`, `lake`, `geode`, `bamboo`, `spring_feature`,
`template`, `fossil`, selectors, `sequence`, `overlay` and others. The pinned decoder has no
`minecraft:random_patch` arm. `projected_random_patchy_square` projects a block-state provider onto
the ground. Use repeated placed-tree attempts for a tree patch.

The pinned 26.3 decoder reads fields alongside `type`, for example `{"type":"minecraft:tree","trunk_provider":...}`. It reads `block_column` with `layers`,
`direction` and `allowed_placement`, `ore` with `targets` and `size`, and `disk` with a
`state_provider`, `target`, `radius` and `half_height`. A placed feature is
`{"feature":"ranges:configured_id","placement":[...]}`.

The following new placed features reference configured tree holders already present in prepared
worldgen. Both IDs were verified in the installed prepared bundle.

**Cherry patch** (`ranges:cherry_patch` in `placed_features`)

```json
{
  "feature": "minecraft:cherry",
  "placement": [
    {"type":"minecraft:rarity_filter","chance":5},
    {"type":"minecraft:count","count":4},
    {"type":"minecraft:in_square"},
    {"type":"minecraft:surface_water_depth_filter","max_water_depth":0},
    {"type":"minecraft:heightmap","heightmap":"OCEAN_FLOOR_WG"},
    {"type":"minecraft:biome"}
  ]
}
```

**Spruce cluster** (`ranges:spruce_cluster` in `placed_features`)

```json
{
  "feature": "minecraft:spruce",
  "placement": [
    {"type":"minecraft:noise_threshold_count","noise_level":0.1,"below_noise":0,"above_noise":5},
    {"type":"minecraft:in_square"},
    {"type":"minecraft:surface_water_depth_filter","max_water_depth":0},
    {"type":"minecraft:heightmap","heightmap":"OCEAN_FLOOR_WG"},
    {"type":"minecraft:biome"}
  ]
}
```

**Stone arch**. This small static arch is a sequence of three stone columns. Its opening is two blocks
wide and three high. Use a flat, clear test surface first. The column decoder checks forward from the
origin and can truncate a column on an obstruction, so it cannot guarantee both feet or atomic placement.

```json
{
  "type":"minecraft:sequence",
  "features":[
    {"feature":{"type":"minecraft:block_column","direction":"east",
     "layers":[{"height":4,"provider":{"type":"minecraft:simple","state":{"Name":"minecraft:stone"}}}],
     "allowed_placement":{"type":"minecraft:matching_blocks","blocks":["minecraft:air"]},"prioritize_tip":false},
     "placement":[{"type":"minecraft:offset","x":0,"y":3,"z":0}]},
    {"feature":{"type":"minecraft:block_column","direction":"up",
     "layers":[{"height":3,"provider":{"type":"minecraft:simple","state":{"Name":"minecraft:stone"}}}],
     "allowed_placement":{"type":"minecraft:matching_blocks","blocks":["minecraft:air"]},"prioritize_tip":false},
     "placement":[]},
    {"feature":{"type":"minecraft:block_column","direction":"up",
     "layers":[{"height":3,"provider":{"type":"minecraft:simple","state":{"Name":"minecraft:stone"}}}],
     "allowed_placement":{"type":"minecraft:matching_blocks","blocks":["minecraft:air"]},"prioritize_tip":false},
     "placement":[{"type":"minecraft:offset","x":3,"y":0,"z":0}]}
  ]
}
```

Register that configured feature as `ranges:stone_arch`, then add this placed root to a cloned biome's
feature list:

```json
{
  "feature":"ranges:stone_arch",
  "placement":[
    {"type":"minecraft:rarity_filter","chance":64},
    {"type":"minecraft:in_square"},
    {"type":"minecraft:heightmap","heightmap":"WORLD_SURFACE_WG"},
    {"type":"minecraft:biome"}
  ]
}
```

An arch shaped to each hillside needs code. For an initial implementation, use `native_chunk_load`
with `new`, then `native_level_tick_post` to place through the normal block APIs after checking
that all affected chunks are loaded. Choose anchors deterministically from the seed and chunk,
verify both footings, check air for the opening, and avoid partially placing across unloaded chunks.
For larger fixed arches, use a `minecraft:template` feature with an original structure NBT asset.
A generation-phase hook in decoration would give deterministic cross-chunk placement without waiting
for server ticks. `native_chunk_generate` sees air before noise, and `Vanilla` leaves the noise fill
in charge, so that is the wrong stage for an arch built on the sampled surface.

## Placement modifiers

- Counts: `count`, `count_on_every_layer`, `noise_based_count` (ratio, factor, optional offset),
  `noise_threshold_count` (threshold and below/above counts).
- Positioning: `in_square`, `heightmap`, `height_range` (vertical-anchor provider),
  `environment_scan`, `offset`, `fixed_placement`, `cuboid`.
- Filters: `biome`, `block_predicate_filter` (including the `height_range` predicate for altitude filtering),
  `surface_water_depth_filter` (`max_water_depth`),
  `surface_relative_threshold_filter`, `rarity_filter`, `random_chance`.
- Composition: `randomly_selected`. Modifier order matters. Run the final biome filter after moving
  the position and make sure the placed ID is in that biome's feature list.

These examples are for implementation review against the pinned decoder. They have not been run in a live
feature-generation build.
