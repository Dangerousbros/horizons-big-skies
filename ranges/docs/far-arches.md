# Arches in far terrain

## Sampling in fdc87ae

The far terrain calls `GeneratorWorker::lod_grid`, which delegates to the seeded pipeline and then
runs the native LOD hook on the resulting sample and material spans. The normal noise pipeline samples
`RouterField::FinalDensity` in a 3D volume. The Ranges final graph cuts the opening into the underlying
terrain and then unions the arch solid, so both fields are sampled by the far path.

| Sampling stage | Step |
|---|---|
| Returned LOD columns | One per cell width, centred by the caller |
| Density lattice X and Z | `max(cell width, 4)`, starting from an origin aligned to 4 |
| Full-detail density Y | 8 blocks |
| Reduced-detail density Y | 8 below width 32, 16 at widths 32–127, 32 from width 128 |
| Reduced-detail surface search | 64-block Y scan, then a finer band around the highest positive sample |

The code bilinearly interpolates X/Z and linearly interpolates Y, then visits individual integer Y
positions to create runs. Air gaps are retained between disjoint material spans within the sampled band.
The reduced path treats everything below the band as one solid span. A thin arch above the highest
coarse positive sample may be outside the band or missed by the fine lattice.

## What the player will see

A large opening can survive at the nearer Full-detail levels if the lattice hits the crown, legs and air.
A crown thinner than the sample spacing can disappear. An opening missed by the lattice can become a
solid lump, and a lattice hit on the crown without leg support can create floating bits. At widths larger
than the arch's span, the columns cannot resolve its silhouette even with exact vertical samples.
There is no single guaranteed appearance at all distances.

For Ranges, the smallest visual fallback is to omit the arch contribution once the LOD cell is too wide
to represent the opening. A height-only override makes a stable silhouette, but represents the arch as
solid. To retain an opening on a pinned revision, refine only intersecting fine LOD columns and preserve
the existing sample and spans elsewhere. The public replacement hook supplies neither the old spans nor
the cell width. A small upstream extension would pass width and existing runs to an additive hook, or
expose an opt-in local density refinement for a column whose bounds overlap a native feature.

## Bounding the cost of the 3D fields

`Field::range` supplies the global `[-64,64]` graph interval. It describes possible values across the
world. It does not mark a column or volume constant. A global constant bound here would be incorrect.
`DensitySampler::sample_volume` defaults to calling the scalar sampler at each point. Override it for
arch fields: resolve the site once per X/Z column, fill the no-site sentinel down Y, and evaluate the
shape only for columns whose conservative horizontal bounds overlap it. Do the same for
`sample_needed` if sparse sampling uses that path. Preserve exact density values where interpolation
can see the boundary, including the existing out-of-shape return values for a present arch. A local
interval query is a larger upstream API change; the batch override already avoids repeated cache lookups.
An interval-selector wrapper alone is insufficient because its volume path evaluates every branch.

## Other worldgen hooks

The pinned public `native_chunk_generate` hook runs before noise. Its flags select vanilla surface,
carvers, structures and decoration for replacement terrain. There is no public post-noise decoration
or structure-placement hook for arbitrary native features on this revision. Existing configured
`template` features do run during decoration. Register namespaced feature entries and reference them
from a cloned biome in the Continents-only biome source. For a post-generation placement fallback,
`native_chunk_load(new)` plus `native_level_tick_post` runs after generation, but needs deterministic
placement, loaded-chunk checks and explicit Continents-world gating. An internal injection around
the decoration pipeline is revision-pinned and should be treated separately from the public API.
