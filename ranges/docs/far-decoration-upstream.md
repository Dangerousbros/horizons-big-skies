# Far decoration builds its generator without the world's saved settings

An upstream Horizon bug, found with Ranges on Nightly `fdc87ae`. Ranges works around it (see the end); this note is
for reporting it to Horizon.

## Summary

The client's "Far decoration" threads build a second overworld generator for decorated far tiles. They build it
from the world preset and drop the world's saved level stem. A world whose overworld generator differs from the
preset's therefore gets vanilla-generated far tiles. This includes a world with custom noise settings or a custom
biome source saved in its `world_gen_settings`, or one made by a native mod. Those tiles replace the real
generator's far tiles near the camera, for columns up to 16 blocks wide.

## Where

- `crates/horizon-client/src/vanillagen/lod.rs`, `Builder::spawn` (around line 105):

  ```rust
  let generator = match OverworldGenerator::for_dimension(
      terrain.generator.data().clone(),
      terrain.seed,
      &terrain.preset,
      &terrain.dimension,
  ) {
  ```

- `crates/horizon-world/src/worldgen/generator.rs`, `OverworldGenerator::for_dimension` (around line 3430),
  calls `build`, which calls `for_world_with_settings(data, seed, preset, dimension, with_structures, None)`.
  With no data pack dimension and `saved_stem = None`, the stem comes from
  `world_presets[preset]["dimensions"][dimension]`: the preset's overworld, not the world's.
- `VanillaTerrain` (`crates/horizon-client/src/vanillagen.rs`) is built with the saved stem. The world's own
  generator uses it, but `VanillaTerrain` doesn't keep the stem. So `Builder::spawn` has no way to pass it on.

The far decoration threads build their own generator on purpose. Structure pieces carry one-shot placement flags
that gameplay's generator must not consume. The defect is only that the copy is built from the preset rather than
from the world's settings.

## How to see it

1. Make a world whose saved overworld generator differs from `minecraft:normal`'s. For example, give its
   `level.dat` `WorldGenSettings.dimensions."minecraft:overworld".generator.settings` a different noise settings
   key from a data pack, or a different `biome_source`.
2. Open it with Full far detail and look at the far terrain near the edge of the render distance.
3. Columns 16 blocks wide or narrower show vanilla's normal overworld: its hills, oceans and trees. Wider far columns
   show the world's own terrain from the direct sampler. The seam moves with the camera.

## Suggested fix

Keep the saved stem in `VanillaTerrain`, for example as a `saved_stem: Option<serde_json::Value>` field set where
it is built. In `Builder::spawn`, build the copy with it:

```rust
let generator = match OverworldGenerator::for_world_with_settings(
    terrain.generator.data().clone(),
    terrain.seed,
    &terrain.preset,
    &terrain.dimension,
    true,
    terrain.saved_stem.as_ref(),
) {
```

`for_world_with_settings` already lets a data pack's own dimension win over the saved stem, as the world's
generator does. `for_dimension` and the other no-stem constructors could stay as they are for tools and tests.

## Ranges' workaround

Until upstream fixes this, Ranges uses a MODIFY_ARG on `OverworldGenerator::build`. It's the argument
`for_dimension` passes as `saved_stem` (`None`). For a Continents world's overworld, Ranges supplies the world's saved
stem, which it records when the world's own generator is built (`terrain.rs`, `begin` and `saved_stem`). The far
decoration's generator is then a Continents generator. Its construction runs Ranges' `generator` hook on the far
decoration thread, which binds the map's samplers there.

A cancellable HEAD on `for_dimension` can't be used: it returns `Result<Self, GeneratorError>`, and horizon-mixins
needs a concrete type to cancel with. Worlds are told apart by seed. A vanilla world opened after a Continents world
with the same seed, in the same game, counts as Continents until its own overworld generator is built from its saved
stem. Ranges forgets the seed then. The upstream fix above makes the workaround unnecessary.
