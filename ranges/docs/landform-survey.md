# Landform survey

The survey uses local main `90e8328`, which tightens the cirque siting rules after `60e7159`.
The area sample is a regular 24-block grid inside a 30 km circle centred on spawn. The denominator
is land at y ≥63 after the map's channel and bank limits. Temperature bands use the biome-source
cutoffs. Warm savanna is concentrated in the two driest humidity bins. The companion cross-tab
breaks each temperature band into all five humidity bands.

The sampler records the actual intermediate contributions in a scratch copy of the source. Mesa
tables have at least half of the first tier and one block of rise. Fins add at least one block over
the mesa or talus at a column. Inselberg and kopje measurements are independent component profiles
of at least one block, even where one dome hides another. Cirques count where the final carve changes
ground by at least one block. These per-column categories can overlap. Narrow fins are estimated from
the grid, so the percentages and extreme coordinates have sampling error.

| Seed | Temperature | Sampled land columns | Tables | Fins | Inselbergs | Kopjes | Cirques |
|---|---|---:|---:|---:|---:|---:|---:|
| 20261112 | Frozen <−0.45 | 489,657 | 0.0000% | 0.0000% | 0.0000% | 0.0000% | 0.0022% |
| 20261112 | Cold −0.45…−0.15 | 706,454 | 0.0000% | 0.0000% | 0.0000% | 0.0000% | 0.0311% |
| 20261112 | Temperate −0.15…0.20 | 1,087,489 | 0.0000% | 0.0000% | 0.0340% | 0.0245% | 0.0429% |
| 20261112 | Warm 0.20…0.55 | 1,313,299 | 0.0162% | 0.0002% | 0.9819% | 0.5056% | 0.0174% |
| 20261112 | Hot ≥0.55 | 253,966 | 17.4815% | 0.3296% | 0.0260% | 0.0217% | 0.0000% |
| 42 | Frozen <−0.45 | 235,967 | 0.0000% | 0.0000% | 0.0000% | 0.0000% | 0.1271% |
| 42 | Cold −0.45…−0.15 | 894,948 | 0.0000% | 0.0000% | 0.0000% | 0.0000% | 0.0918% |
| 42 | Temperate −0.15…0.20 | 1,597,111 | 0.0000% | 0.0000% | 0.0243% | 0.0134% | 0.0518% |
| 42 | Warm 0.20…0.55 | 1,014,100 | 0.0279% | 0.0068% | 1.0061% | 0.5442% | 0.0063% |
| 42 | Hot ≥0.55 | 349,518 | 18.3764% | 0.3825% | 0.0000% | 0.0103% | 0.0000% |
| -7 | Frozen <−0.45 | 106,555 | 0.0000% | 0.0000% | 0.0000% | 0.0000% | 0.0000% |
| -7 | Cold −0.45…−0.15 | 949,565 | 0.0000% | 0.0000% | 0.0000% | 0.0000% | 0.0167% |
| -7 | Temperate −0.15…0.20 | 1,235,867 | 0.0000% | 0.0000% | 0.0350% | 0.0087% | 0.0390% |
| -7 | Warm 0.20…0.55 | 976,767 | 0.0183% | 0.0032% | 0.7647% | 0.3862% | 0.0246% |
| -7 | Hot ≥0.55 | 675,699 | 18.5953% | 0.3926% | 0.0373% | 0.0147% | 0.0000% |

[Full temperature × humidity cross-tab](landform-climate.csv). Temperature bands 0–4 match the rows
above. The humidity band edges are −0.35, −0.10, 0.10 and 0.30.

Cirques were enumerated directly from the 420-block site grid and clipped at 30 km using their
centres. Inselbergs are distinct contributing site centres observed on the land grid. That estimate
can miss a dome clipped to a very small fragment. Rates use the whole 2,827 km² circle. Land-only
rates are higher, especially for seed −7.

| Seed | Cirques | Cirques / 100 km² | Inselbergs observed | Inselbergs / 100 km² |
|---|---:|---:|---:|---:|
| 20261112 | 112 | 3.96 | 323 | 11.42 |
| 42 | 227 | 8.03 | 265 | 9.37 |
| -7 | 96 | 3.40 | 193 | 6.83 |

## Fault search

Table and fin slots require a raised feature where the river wall reduces final ground. Lake
rim/shelf candidates have at least 0.15 interpolated lake coverage and a raised component ≥1
block before shelf clamps. Cirque overlap was checked every three blocks inside the bowl radius
(d ≤1.15). River means nonzero map current. Lake means standing map water. Cirque-to-cirque
overlap uses two intersecting bowl outlines. Rim reversal compares the highest final ground
inside the strong lip with the highest uphill headwall sample. Beach candidates are in the soft-coast
mask (pre-feature y <79, cliff factor <0.25, continentalness ≥−0.2). The shore-band check uses
pre-feature y ≤99. That height band also includes low inland land. Treat these as coastline candidates
where adjacent columns and the shore profile agree. Rankings use rise/depth in blocks or overlap area.
Column lists suppress points within 90 blocks, so they show separate encounters rather than
multiple pixels of the same edge.

| Fault | 20261112 | 42 | −7 |
|---|---:|---:|---:|
| Mesa/fin trimmed into river wall | 0 | 0 | 0 |
| Raised feature in lake rim/shelf | 0 | 28 | 0 |
| Cirque overlapping a flowing river | 0 | 2 | 0 |
| Cirque overlapping a map lake | 0 | 0 | 0 |
| Two cirques overlap | 0 | 0 | 0 |
| Lip above headwall | 0 | 0 | 0 |
| Kopje in soft coast | 1152 | 1050 | 1155 |
| Table/fin in shore height band | 30813 | 55157 | 85935 |

The first, fourth, fifth and sixth checks returned no sampled cases. The dry river wall rises 1.25
blocks per block from the channel edge. The landform fade holds full suppression for the first 14
blocks outside the channel. That combination explains why hot-landform slot candidates are uncommon
in the sample. Block-scale exceptions can still occur between 24-block samples.

### Ranked cases

All coordinates are world X/Z. Rows with fewer than ten cases contain all distinct cases returned by
the search. Cirque rows give the cirque centre, with overlap area in blocks².

#### Raised feature in lake rim/shelf

| Seed | X | Z | Score |
|---|---:|---:|---:|
| 42 | -22968 | 7344 | 25.57 |
| 42 | -22968 | 7560 | 25.37 |
| 42 | -22968 | 7656 | 25.23 |
| 42 | -22680 | 8184 | 23.26 |
| 42 | -22680 | 8448 | 22.58 |
| 42 | -20832 | 8160 | 22.18 |
| 42 | -20928 | 8184 | 22.01 |
| 42 | -21024 | 8232 | 21.88 |
| 42 | -22704 | 8064 | 21.38 |

#### Cirque overlapping a flowing river

| Seed | X | Z | Score |
|---|---:|---:|---:|
| 42 | -11435 | -12795 | 333.00 |
| 42 | -5567 | -16887 | 288.00 |

#### Kopje in soft coast

| Seed | X | Z | Score |
|---|---:|---:|---:|
| 42 | -3864 | 21720 | 13.71 |
| 42 | -5520 | 15072 | 13.41 |
| 20261112 | 16512 | 12720 | 12.82 |
| -7 | 2856 | 6408 | 12.67 |
| 20261112 | 3816 | 24120 | 12.51 |
| 20261112 | -2016 | 19848 | 12.36 |
| 20261112 | 21624 | 9480 | 12.34 |
| -7 | 18264 | -936 | 12.30 |
| 20261112 | -2352 | 17976 | 12.28 |
| 20261112 | 16728 | 5424 | 12.18 |

#### Table/fin in shore height band

| Seed | X | Z | Score |
|---|---:|---:|---:|
| -7 | 9984 | 23688 | 43.73 |
| 42 | -28704 | 8352 | 43.56 |
| 42 | -28704 | 8256 | 43.55 |
| 42 | -28728 | 8448 | 43.52 |
| -7 | -12000 | 25080 | 43.45 |
| 42 | -28776 | 8184 | 43.44 |
| 42 | -28800 | 8352 | 43.41 |
| -7 | 10248 | 24768 | 43.35 |
| -7 | 25440 | 12672 | 43.20 |
| 42 | -25056 | 12744 | 42.96 |


### Stricter coastal screen

Repeating the search with continentalness between −0.20 and −0.145 narrows it to the
near-coast climate proxy, instead of counting every inland column below y 79 or y 99.
Continentalness on land is derived from distance to water in `tile.rs` and is still an
approximation to the rendered beach. The broad lowland lists above give the strongest
candidates for inspection. This stricter result is a better bound on the beach concern.

| Seed | Kopje samples in near-coast proxy | Table or fin samples in near-coast proxy |
|---|---:|---:|
| 20261112 | 0 | 0 |
| 42 | 24 | 2001 |
| -7 | 0 | 0 |


#### Kopjes in the near-coast proxy

| Seed | X | Z | Rise (blocks) |
|---|---:|---:|---:|
| 42 | 1920 | 28704 | 6.55 |
| 42 | 1392 | 29952 | 6.15 |
| 42 | 5832 | 23520 | 5.63 |
| 42 | 2016 | 29208 | 5.08 |
| 42 | 2256 | 28776 | 4.69 |
| 42 | 5904 | 23424 | 4.68 |
| 42 | 6384 | 22896 | 4.52 |
| 42 | 1704 | 28800 | 4.52 |
| 42 | 1512 | 29208 | 3.46 |
| 42 | 1368 | 29808 | 3.41 |

#### Tables and fins in the near-coast proxy

| Seed | X | Z | Rise (blocks) |
|---|---:|---:|---:|
| 42 | -23112 | 6288 | 42.74 |
| 42 | -23376 | 7416 | 26.00 |
| 42 | -23304 | 7344 | 25.99 |
| 42 | -23376 | 7512 | 25.99 |
| 42 | -23280 | 7440 | 25.98 |
| 42 | -23208 | 7320 | 25.94 |
| 42 | -23400 | 7608 | 25.94 |
| 42 | -23280 | 7536 | 25.93 |
| 42 | -23184 | 7416 | 25.90 |
| 42 | -23304 | 7632 | 25.87 |

## Proposed changes

[Shore and lake attenuation patch](landform-shore-and-lakes.patch) delays the arid and savanna
rise to the top of the coastal band and fades ground shaping around lake rims. The height gate also removes low inland sites. Use a dedicated distance-to-coast weight from the tile
if the intention is to keep inland tables below y 99. The two river/cirque
overlaps on seed 42 were sited by `World::raw`, which ignores streams. The column fade reduces
their rendered effect. Before placing tarn water, the [cirque water patch](cirque-tarns.patch)
rejects the connected wet area if it intersects the mapped channels or lake water.

### Surface material and biomes

A Continents-only surface rule can emit badlands bands on a steep mesa without changing its biome.
The Ranges settings already select `ranges:...surface` and evaluate native surface noises by column.
Add a mesa-mask condition tied to the table footprint, combine it with the steepness predicate, and
put a `minecraft:bandlands` material branch before the existing steep rock branch in that sequence.

In the pinned upstream, the bandlands rule itself calls `context.surface.band(position)` in
`material_condition/rule.rs`. The palette is indexed by Y and the clay-band-offset noise.
Vanilla's surrounding surface-rule conditions select the badlands biome families. The separate
eroded-badlands pillar extension in `material_stage.rs` checks the explicit
`minecraft:eroded_badlands` biome. To assign `ranges:mesa` as a biome, register a clone of
badlands in the existing biomes override and have a Continents-only coordinate-aware biome
sampler select it from the table mask. The current climate-grid remap by resource ID alone would
swap unrelated badlands too. Add the clone to any biome/tag sets whose behavior you want it to
inherit. The explicit pillar-extension check would still require a separate change.

### Mob and structure support

| Placement | Relevant pinned checks | Consequence on tables and fins |
|---|---|---|
| Natural mob | `spawn_selection.rs` chooses a loaded candidate column and Y up to world surface, then tests caps, distance, spawn list, budget and collision. `spawn_rules.rs` tests a valid support block beneath on-ground mobs, two valid empty cells, and species substrate or light rules. | A crest can spawn eligible mobs with support and room. Bare rock can remove grass-dependent passive spawns. Narrow tops reduce eligible pack space. |
| Village | `structure/start.rs` applies the candidate structure-set placement and valid biome selection. `jigsaw.rs::place_start` projects a configured start to the type's heightmap at the template centre, checks biome and Y padding. Child assembly checks piece bounds, collisions and terrain-matching height where configured. | A broad table can work. A fin or cliff edge can support the centre but leave a rigid piece over a drop. There is no whole-template flatness test at the start. Terrain adaptation and processors affect individual pieces. |
| Desert pyramid | `structure/start.rs` checks a valid biome and the lowest of four terrain heights around a 21×21 footprint against sea level. `structure/temple.rs` then sinks the piece to the lowest available ground and fills sandstone columns downward. | Four corners entirely above sea level can pass on a stepped site even with large differences. Expect burial, exposed steps or long foundations near a crest rather than a guaranteed clean footprint. |

These are placement-path findings. The tour does not measure structure frequency or spawn rates.

### Far terrain

`GeneratorWorker::lod_grid` samples final density and interpolates the lattice into material spans.
The lattice uses at least four blocks between horizontal samples, increasing with far cell width.
Y uses eight blocks at full detail and eight, 16 or 32 at reduced detail. The early coarse scan locates
a positive height band; it is a vertical search, not a horizontal min/max filter. Horizontal
bilinear interpolation rounds or shifts a riser when the neighbouring lattice points sit on opposite
sides. The voxel LOD mesh in `horizon-client-render/src/lod/mesh.rs` keeps exposed steps and gaps.
The distinct path that reduces generated or visited chunk summaries uses `Column::reduced`
in `lod.rs`: it keeps every Y occupied by any input column and chooses the most frequent
material among occupied columns. This preserves a fin that exists in the input, but thickens it
to fill the coarse cell. There is no equivalent horizontal maximum filter in direct density sampling. A three-block fin can be missed near the minimum spacing. At widths larger than its crest,
any fin that lands exactly on a sample can appear as an isolated wide spike or disappear between samples.
Large table tops are much more likely to survive.
