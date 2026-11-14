# Far-terrain water

> **Status.** Ranges now adds far water without the `far_column` prototype below. A cancellable HEAD on the
> client's `VanillaLodSampler::preview_column` remakes each wet far column with the map's water added
> (`terrain.rs` `far_water`). The far decoration's whole-chunk tiles get their water from `generate_proto`
> (`terrain.rs` `fill_proto`). An OVERWRITE of `far_column` is refused, because its body has closures. The same-seed
> caveat below still applies. The rest of this note is kept as the analysis of the generator side.

## What Horizon does at fdc87ae

`GeneratorWorker::{surface_sample,surface_column,lod_grid}` in `generator.rs` first samples the pipeline,
then calls `native_generate::far_column`. That function calls `native_lod_column` unconditionally. It
doesn't read `NativeGenerate` or invoke `native_chunk_generate`. The hook can replace far terrain while the
chunk hook stays `Vanilla`.

The public `NativeLodColumn` API exposes the registry, biome lookup and `replace`. It provides neither the
sampled solid surface nor its spans. The caller treats replacement runs as the whole column and recomputes
the solid top and contiguous surface water. A water-only replacement discards the dry ground. A synthetic
stone run also loses the existing material, cliffs and surface rule.

The smallest upstream API change would be an additive `water(min_y, max_y, state)` request on
`NativeLodColumn`, applied in `far_column` after any replacement. The caller already owns the sampled top
and spans, so it can keep the biome and ground, clip to air and set `SurfaceSample.water` on both sample-only
and span paths. Pass the effective generator/settings identity as well if this API is expected to distinguish
two worlds with the same seed.

## Prototype for the pinned revision

An internal HEAD injection on `far_column` can access the existing sample and spans directly. The two source
files here implement that version while allowing the public hook to run afterwards. A later full replacement
from another mod still wins. Dry columns don't allocate. The helper caches the map handle on each worker and
uses `cached_column`. It checks the real water interval, preserves all existing runs, and leaves a gap over
lower terrain dry. It adds the visible water surface only.

The prototype uses Ranges' existing seed-based world detection. A vanilla overworld opened in the same process
with the same seed as a Continents world can be misidentified. Resolve that before shipping by threading the
effective settings identity through the far sampler. Test wet and dry columns, a pre-existing vanilla water
surface, both span and sample-only queries, and a same-seed vanilla world.

Add these manifest entries and have `build_native.py` include `lod.rs` in the bundle when wiring the prototype. Add `"lod.rs": read(NATIVE / "lod.rs"),`
to its `files` dictionary. The helper file is already picked up by the hooks glob.

```toml
[[module]]
id = "lod"
file = "crates/horizon-world/src/worldgen.rs"
name = "ranges_lod"
source = "lod.rs"

[[injection]]
id = "lod_water"
target = "horizon_world::worldgen::native_generate::far_column"
kind = "HEAD"
helper = "lod_column.rs"
bindings = [
  { name = "dimension", ty = "&str", value = "dimension" },
  { name = "seed", ty = "i64", value = "seed" },
  { name = "flat", ty = "bool", value = "flat" },
  { name = "data", ty = "&GeneratorData", value = "data" },
  { name = "column", ty = "[i32; 2]", value = "column" },
  { name = "sample", ty = "&mut Option<SurfaceSample>", value = "&mut *sample" },
  { name = "spans", ty = "Option<&mut Vec<(i32, i32, BlockStateId)>>", value = "spans.as_deref_mut()" },
]
```

The span reborrow requires changing the upstream parameter binding to `mut spans` (a signature-local
change with no ABI impact). A public additive API would avoid relying on this internal injection.
A standalone Rust harness with stubbed generator types passed both sample-only and span cases, including
existing water, a dry gap, dry columns and other dimensions. Native injection and in-game rendering
remain unverified.
