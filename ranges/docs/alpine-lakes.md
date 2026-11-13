# Alpine lakes in Continents

## Existing lakes within 30 km

`tile.rs` uses a priority flood on the 250-block grid to find the water surface a depression
would need to drain. A land cell becomes a lake cell when the filled surface exceeds its
eroded ground by more than half a block. The lake surface in the tile is the greater of the
downstream surface and `floor(filled - 0.3)`, clamped to at least zero relative to sea level.

`World::column` blends the four surrounding cells, perturbs the shore threshold and uses the
highest adjacent lake level plus 63. It lowers the bed to a shelf about 2–10 blocks beneath the
surface, builds a holding rim, and publishes `water` and a fill limit 48 blocks below the water.
A river overlapping the lake can adjust the water and the effective fill interval.

The release run counted four-connected patches of `Tile.lake` on the home tile. A patch counts
when at least one cell centre maps within a 30 km circle of spawn after undoing the map warp and
home shift. Its band uses the highest in-radius cell's absolute water surface. A small pond that
exists only between map samples would need a block-scale survey to count.

| Seed | Below 80 | 80–99 | 100–119 | 120–149 | Exactly 150 | Above 150 | Highest | Proposed tarns |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 20261112 | 0 | 1 | 0 | 0 | 0 | 0 | 84 | 612 |
| 42 | 3 | 0 | 0 | 0 | 0 | 0 | 69 | 573 |
| -7 | 2 | 0 | 0 | 0 | 0 | 0 | 77 | 462 |

## Proposal

Use one possible site per 384-block world-space cell. Draw a deterministic sequence of up to 12
candidates from the seed and signed cell coordinates. Keep an inset large enough for the maximum
75-block lake radius and its 12-block rim blend so each column needs to look up one cell. Read
unmodified map columns when choosing a site. Cache both hits and misses per worker using the world
seed and cell coordinates.

Probe the centre and eight rim points at the drawn radius. Use centres at y 150–228 with a steep
back wall at least 19 blocks taller than the centre and a prospective downhill lip within 10
blocks below to 14 above it. Require at least 19 blocks of relief around the rim. The lowest rim
sample limits the spill elevation, with a one-block margin, and the water level is capped at
three blocks above the original centre before rounding down. Reject levels outside y 150–230
and reject footprints that intersect any mapped lake, river, channel floor or riverbank.

Carve a bowl 4–11 blocks deep at the centre using a quadratic profile, keeping the original
ground wherever it is already lower. Publish the constant surface as `Column.water` and the
floored bed as `Column.bottom` with zero current. The dry rim raises only low ground to seal gaps between rim
samples, then eases into the existing hillside over 12 blocks. The existing post-load water fill
can use those columns. The y 150–230 range and terrain shape determine the prototype sites.
A release pass could add an aspect check that puts the highest rim opposite the lip, require
a cold climate at the site and thin out nearby valid tarns. The counts above show several hundred
potential sites per seed, so density is a design choice. A live test should also verify that
caves and other density terms do not open gaps through the rim.

The [unapplied native patch](alpine-tarns.patch) adds the deterministic site lookup, applies the
same profile after the current map column is built and adds the new source module to the build
list. Ground and water change in the proposed footprint. Arch candidates read cached map columns,
so rerun the arch survey after applying this patch to see if any candidates move. The patch
applied and compiled in a scratch checkout. A profile test verified that a sample bowl fills
to a constant level, the lip stays dry, and the ground beyond the blend is unchanged. At
(-4077, -29699) on seed 42 the patched column returned ground y 144.7 and water y 153.

## Preview

Cyan is existing map-lake water. Gold shows the proposed bowl and lip, with an amber site
marker visible even when coarse sampling misses the water. The sample below shows two tarns
south of spawn at y 153 and y 158 on seed 42.

~~~powershell
ranges-preview lakes 20261112
ranges-preview lakes 42
ranges-preview lakes -7
ranges-preview view 42 -4077 -29699 768 2 alpine-lakes-preview.png --mode lakes
~~~

![Two proposed tarn sites on seed 42](alpine-lakes-preview.png)
