# Sea and desert arch review

Reviewed the committed rework at `358d179` and its use in `terrain.rs` and `continents/surface.rs`.
The scan enumerated accepted sites in the same ±20,000-block X/Z square as the preview test,
for seeds 20261112, 42, -7, -1 and 0–15. It ran the preview test's crown, both legs, opening
and above-crown probes, then sampled world block centres around each accepted arch. These
probes exercise the mod's density functions and map columns before aquifers and chunk
interpolation run.

| Check | Result |
|---|---:|
| Accepted arches | 1,811 |
| Sea / desert arches | 453 / 1,358 |
| Missing crown or leg, obstructed opening or rock far above the crown | 0 |
| Positive rock or opening across the owner cell at sampled heights | 0 |
| Site frame crossing an owner-cell edge | 246 |
| Sea arches with an opening sample at y 62.5 | 453 |
| Sea arches with map-assigned water above 63 intersecting the opening at y 63.5 | 0 |
| Rock or opening intersecting a flowing river at its mapped waterline | 0 |
| Desert arch surface footprint touching a mapped channel, bank or freshwater column | 5 |

## Seams

The cache key is the persistent `Arc<World>` pointer plus signed 384-block cell coordinates.
The world registry retains one Arc per seed. Cache eviction only changes whether the result is
recomputed. Both the surface and density samplers use the same world-space cells. Probe positions
are floored and cell coordinates use Euclidean division. Home offset and warp run inside each
column lookup, so the same block gives the same candidate terrain on both sides of a chunk seam.

The declared 40-block inset does allow the rotated frame to cross cell boundaries. A sea centre
can also shift up to 10.8 blocks offshore. A block in a neighbouring cell cannot see its owner
site across that boundary. The cross-edge checks found only the edge of the calculation frame
at the sampled heights, with no positive rock or opening. The source fields can still differ in
their negative or neutral-region values because an empty cell returns the graph sentinel and a
present site returns scaled signed distance. Trilinear interpolation or future changes to the arch
dimensions could expose that difference. The guard patch provides a conservative 68-block inset
for the whole rotated frame, changing the candidate locations. A layout-preserving alternative
is to establish a tighter bound on the positive support and prove that discarded negative
distances cannot change the combined density near a site edge.

## Water and surface

The sea springing line at y 61 leaves an opening below the sea surface. The density composition
subtracts that opening from the terrain, then adds back solid arch rock. That gives the aquifer
a cavity to fill. The global fluid status has an exclusive upper boundary of 63, but the enabled
noise aquifer can reject a local fluid placement. The Ranges post-load filler only sees map
`Column.water`, so it has no explicit rule for a sea arch's opening. A sampled opening below
the sea surface is evidence about geometry. Actual fluid results depend on the generated chunk.

A throwaway game on seed 20261112 confirmed one reworked sea arch at (14353, 544).
The two blocks in the opening below sea level (y 61–62) were source water, y 63–65 were air,
and the crown at y 78 was andesite. Three surrounding y 62 samples held source water, with
andesite on the landward leg. The aquifer filled this opening as intended.

The desert guard probes five points along the span. The surface palette checks the full
`covers` rectangle when painting bare stone. Five desert footprints touched a riverbank,
channel or wet column between or outside those probes. That is enough to paint away the
riparian surface, even when the flowing water itself still fits. The
[unapplied guard patch](arch-review-guards.patch) also rejects those footprints. It increases
search cost, so benchmark it before taking the stricter rule. The [surface-only patch](arch-riparian-surface.patch) can instead
suppress the arch bare-rock override on mapped channel, bank and wet columns while leaving
site placement intact.

If a sea opening is dry in a generated chunk, the water fix can live in the existing post-load
filler. For Sea sites, test the opening at block centres from y 61 through 62 and fill known air
only when those cells are sea-connected. Keep the freshwater path and its fill bounds separate.
This deliberately avoids raising water over y 62 or filling any solid rock. Use a loaded seaward
neighbour as the witness and defer the fill until it is loaded. Validate with below-sea/above-sea
block pairs and shoreline neighbours before enabling it.
