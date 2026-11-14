# Continents map performance

Run from the repository root with the MSVC build environment loaded:

```powershell
cargo run --offline --release --manifest-path ranges/tools/preview/Cargo.toml -- bench 20261112
cargo test --offline --release --manifest-path ranges/tools/preview/Cargo.toml --test column_golden
```

## Baseline

Windows x86-64, Intel Core i9-11900KF, Rust 1.99.1, optimised build. One process, one thread. Warm samples
rotate through 49,152 coordinates across the mountain, bay and cold coast. Cold columns start inside three
previously untouched tiles with the home tile already initialised. Direct timings build three different tiles.

| Measurement | Result |
|---|---:|
| Warm `World::column`, 1,000,000 calls | 1,821 ns/column |
| Cold `World::column`, median of 3 | 8,583,541,600 ns/column (8.26–9.98 s) |
| Direct tile generation, median of 3 | 9,133 ms/tile (8.84–11.27 s) |

This measures direct `column` calls. The game's per-thread `cached_column` can return repeat queries without
doing the column work again. These are map timings, with no chunks, renderer or game loaded.

## Profile

Coarse wall-clock instrumentation using `Instant` in a temporary source copy, with one warm million-column pass
and one sample each of first-touch and direct tile generation. The instrumented warm pass took 2.43 s. The
extra timing calls and bookkeeping skew small regions, so the shares are approximate.

- Warm column. Landform shaping took 1.14 s (48% of time inside `column`), fine detail 0.38 s (16%) and the
  coordinate warp 0.37 s (16%). Climate, height interpolation and lakes took 0.12 s (5%). Tile lookup and river
  lookup were each below 3% in this single-threaded, mostly dry sample.
- Tile. Uplift against river erosion took 6.72–7.14 s (69–71% of a measured tile), and continent construction
  about 1.05–1.07 s (11%). Initial uplift and vanilla climate values were each around half a second.
- The cold column spent essentially all of its time waiting for tile generation. Moving the same work to a
  background prefetch would shift where callers wait without reducing the tile cost.

## Optimisations to test

Ranges are estimates based on the measured share of the routine and an assumed local improvement. Benchmark
each change individually. Require the fixed grid hash to pass before comparing timing results. It covers all
12 column fields across the spawn, mountains, bay, cold coast and river mouth, quantised to 1/1024.

| Change to try | Estimated end-to-end gain | Output check |
|---|---:|---|
| Skip plateau-region noise when height or quietness makes its contribution zero. Evaluate cliff-height noise only when it can affect the result. | 3–7% warm | Run `column_golden` and the map tests. Preserve the branch boundaries and arithmetic where the contribution is nonzero. |
| Share bilinear interpolation indices and fractions across the five climate grids and the roughness grid. | 1–3% warm | Run `column_golden` and the map tests. Keep each interpolation's operation order. |
| Precompute neighbour offsets and reciprocal-distance candidates for the receiver pass, and reuse flood and receiver scratch buffers. Preserve the current distance division where multiplying by a reciprocal could change ties. | 7–14% cold if the erosion phase drops by 10–20% | Run `column_golden` and the map tests, then compare tile-wide receiver and lake arrays on multiple seeds. |
| Precompute Catmull–Rom tap indices and weights for each axis in tile noise passes, where each row and column reuses the same coordinates. Keep the tap evaluation order. | 1–4% cold | Run `column_golden` and compare affected noise grids with the current implementation. |

## Erosion buffer reuse experiment

A temporary build reused the priority-flood heap and its visited, height and order buffers, plus the receiver
and distance buffers, across the 60 erosion steps and the final drainage pass. The experiment kept neighbour
order and slope arithmetic intact.

| Seed | First column in new tile, baseline / reuse | Direct tile, baseline / reuse |
|---|---:|---:|
| 20261112 | 9.91 / 10.51 s | 12.00 / 9.78 s |
| 20261113 | 13.07 / 11.20 s | 10.57 / 11.31 s |
| 42 | 11.14 / 13.26 s | 11.09 / 11.97 s |

Each timing is a single paired observation on the same tile and seed. The timings varied in both directions,
with a median 6.5% slowdown across the six pairs. Keep the current implementation. Exact receiver and lake
hashes matched for all nine tiles, and the column golden hash passed with the prototype. A separate test of
precomputed neighbour distances would isolate that change from buffer reuse.

## Round 2 tile throughput

Measured in release mode with MSVC on the i9-11900KF (8 physical cores, 16 logical CPUs). The
`tiles` example generates the same three uncached tiles sequentially, then concurrently in one
process. It uses seeds 20261112, 42 and -7, respectively. Build the same example against `f4a5064`
for comparison.

```powershell
cargo run --offline --release --manifest-path ranges/tools/preview/Cargo.toml --example tiles
cargo test --offline --release --manifest-path ranges/tools/preview/Cargo.toml --test tile_golden -- --ignored
```

| Workload | Baseline | Optimised | Speedup |
|---|---:|---:|---:|
| Three tiles sequential, first measurement | 43.839 s | 24.492 s | 1.79× |
| Three tiles concurrent, first measurement | 22.428 s | 11.122 s | 2.02× |
| Three tiles sequential, back-to-back rerun | 37.955 s | 27.595 s | 1.38× |
| Three tiles concurrent, back-to-back rerun | 15.712 s | 10.772 s | 1.46× |

The 3× target was not reached. The concurrent run took less wall-clock time than the sequential run
in both measurements. Windows background load varied between measurements, so use the back-to-back
rerun as the more conservative estimate.

Noise interpolation precomputes the Catmull–Rom taps. Climate smoothing traverses contiguous rows
in both passes. The noise, smoothing, uplift, receiver selection and hillslope passes use scoped
workers, with at most half the logical CPUs per tile including the caller and a shared budget for
helper threads. Priority flood uses the monotone height key and retains the old cell-order tie
break. Accumulation and implicit erosion still run in dependency order, with the same floating-point
arithmetic. A sampled optimised home tile still spent about 2.6 s in the serial priority flood.
A further large speedup likely needs a new flood algorithm with an exact ordering proof.

All nine full-array fingerprints matched the pre-change MSVC baseline, including the receiver
indices. The column golden test and the full preview regression suite also passed.

## Round 3: arch density cost

Windows MSVC release on the i9-11900KF. The first measurements used `fd91ab4`. Run `cargo run --release --manifest-path ranges/tools/preview/Cargo.toml --example arches`.

### First implementation

The site timing visits 1,600 different site cells after warming the home tile. It includes the chance gate
and the candidate search but excludes first-tile construction. The scalar benchmark uses a warmed
`arch::near` cache and reports the geometry calls alone as well as the complete lookup path. The column
measurement directly times 384 Y levels with both fields, rather than extrapolating from crown-level calls.

| Seed | Site average | Solid / opening, geometry only at arch | Geometry outside footprint | Solid / opening with lookup at arch | Both fields, 384 Y at arch | Both fields, 384 Y in empty cell |
|---|---:|---:|---:|---:|---:|---:|
| 20261112 | 14.89 µs | 321 / 12 ns | 2 / 3 ns | 378 / 66 ns | 100.14 µs | 31.18 µs |
| 42 | 17.23 µs | 320 / 12 ns | 3 / 3 ns | 371 / 57 ns | 116.98 µs | 37.06 µs |
| -7 | 12.99 µs | 354 / 14 ns | 4 / 3 ns | 437 / 58 ns | 107.87 µs | 43.32 µs |

An empty cell still cost 44–65 ns per field for the cached lookup. These figures model a full-height
column. The density graph often evaluates on a coarser lattice. The column test does not include graph
dispatch, terrain interpolation, or chunk materialisation. The largest saving would be to perform
one lookup per X/Z column and fill the empty-site constant for all Y values in the batch.

Sketch for a future patch to `terrain.rs` (unapplied):

```diff
 impl DensitySampler for MapSampler {
+    // Override sample_volume for Arch/Opening. Validate the volume and buffer as the trait does.
+    // Visit X/Z columns using DensityVolume's actual axis strides.
+    // Resolve arch::near(world, x, z) once per column, then sample Y with the same half-block offsets.
+    // For a missing site, write -64 (Arch) or +64 (Opening) to the column's output indices.
+    // Keep the present arch's existing geometry, scale and clamp at every sample.
+    // Keep the default scalar loop for all other fields and honor sample_needed on the sparse path.
 }
```

A smaller `arch.rs` change would replace the candidate permutation's allocation with a stack array
`std::array::from_fn::<_, 49, _>(|i| i)`, keeping the same shuffle and draws. Benchmark each change
against the same sites and require the arch shape tests to pass before shipping.

### Sea and desert rework at 358d179

The example now uses the committed sea and desert search and the native scalar coordinate and scale rules. Each row picks the nearest
accepted arch to spawn in the search square and a separate empty cell. The near scalar samples the
middle of the opening at three adjacent Y values, so its latency is specific to that geometry.

| Seed | Site average | Solid / opening, geometry only at arch | Geometry outside footprint | Solid / opening with lookup at arch | Both fields, 384 Y at arch | Both fields, 384 Y in empty cell |
|---|---:|---:|---:|---:|---:|---:|
| 20261112 | 127.28 µs | 499 / 102 ns | 6 / 2 ns | 688 / 173 ns | 188.36 µs | 40.07 µs |
| 42 | 135.44 µs | 594 / 97 ns | 5 / 2 ns | 556 / 150 ns | 217.63 µs | 31.94 µs |
| -7 | 121.77 µs | 450 / 85 ns | 5 / 2 ns | 491 / 133 ns | 139.56 µs | 30.06 µs |

These are wall-clock microbenchmarks on the same machine. The other preview jobs were active, so
repeat on an otherwise idle machine for finer comparisons. The timer includes the two geometry calls
and TLS cache lookups per block, half-block coordinate adjustment, and final scale/clamp. The empty
cell spends 30–40 µs on lookups alone. Relative to those empty columns, the three near-arch
columns add 148.29, 185.69 and 109.50 µs, respectively. The test skips native graph dispatch.

The [unapplied stack-array patch](arch-site-allocation.patch) keeps candidate order, RNG draws and
coordinates identical. The main opportunity for empty-cell calls is the volume sampler sketch above.

## Round 4: landform column cost

Windows MSVC release on the i9-11900KF. Exact native sources from `358d179` and `60e7159`
were extracted into separate scratch builds. The timing calls `World::column` uncached in
the same 256×256 window before and after. The home map tile and window were warmed first;
the table is the median of five raster passes. Land classifications and sites use the after
revision. Other preview runs were active, so repeat in isolation for small differences.

| Seed | Window | Centre X Z | Before µs/column | After µs/column | Ratio |
|---|---|---|---:|---:|---:|
| 20261112 | Mountain | -14128 4816 | 2.421 | 5.349 | 2.21× |
| 20261112 | Hot | -9008 10448 | 2.449 | 3.100 | 1.27× |
| 20261112 | Savanna | -2864 3280 | 1.993 | 5.218 | 2.62× |
| 20261112 | Home | 0 0 | 2.591 | 2.774 | 1.07× |
| 42 | Mountain | -9520 3280 | 3.250 | 4.520 | 1.39× |
| 42 | Hot | -16688 8400 | 2.832 | 4.505 | 1.59× |
| 42 | Savanna | -3376 -1840 | 2.157 | 4.780 | 2.22× |
| 42 | Home | 0 0 | 1.800 | 2.033 | 1.13× |
| -7 | Mountain | -7984 8400 | 2.975 | 9.022 | 3.03× |
| -7 | Hot | -1328 10448 | 2.706 | 4.508 | 1.67× |
| -7 | Savanna | 1744 3280 | 1.948 | 4.369 | 2.24× |
| -7 | Home | 0 0 | 1.811 | 2.932 | 1.62× |

The direct site benchmark sampled 6,400 cells per seed with the tile already generated.
It includes the chance gate, failed candidates and full `raw` probes where selected.

| Seed | Accepted sites | µs per site search |
|---|---:|---:|
| 20261112 | 334 | 20.30 |
| 42 | 381 | 16.19 |
| -7 | 203 | 21.96 |

On the measured windows the largest regressions were seed −7's mountain and the drier savanna
windows. The hot sample on 20261112 includes high ground where the inland/mountain gate suppresses
some of the mesa work. The timed hot path and site search are separate workloads.

[Unapplied cirque reach patch](../../docs/cirque-reach.patch) uses a conservative lower bound on
the cut and an upper bound on the lip to skip expensive geometry for distant cirques.
It still performs the site-cache lookups. Compare output fingerprints and profile before applying.

## Round 5: far terrain

### Method

The client fill test launches a clean Continents save on seed 20261112 from a scratch game home.
It uses DX12, Full far detail, a far distance of 1024 chunks, and a near render distance of eight.
The camera stays at spawn. The clock starts at the first poll with a nonzero target, and the final
milestone is the first poll with all target leaves sampled. This measures sampling plus scheduling,
with the renderer running. Mesh upload and optional full-detail refinement can continue after the
last leaf has sampled. Polling is at 1.5-second intervals plus control-response latency.

Reproduce the live measurement with `python ranges/tools/probe/lod_fill.py CLIENT CTL RESOURCES`.
To reproduce the direct sampler test, place `ranges/tools/probe/ranges_lod.rs` in the staged
`crates/horizon-world/examples/` and build it through vcvars with
`cargo build --offline --locked --profile fast -p horizon-world --example ranges_lod`.

The pinned client renderer creates separate far sampling and meshing workers
(`horizon-client-render/src/lod.rs::sampling_threads` and the worker loop). Each sampler forks its
own generator worker. The i9's 16 logical CPUs give eight sampling workers under the current cap.
Column, arch, cirque-site and tarn caches are thread-local. The world map and its tile results are
shared, but another worker's cached site or tarn decision is not reused. Every worker that visits
a site can compute its plan independently. Near decorated detail is scheduled separately.

The direct `GeneratorWorker::lod_grid` path evaluates `FinalDensity` and paints the top eight
solid layers through the surface rules. Reduced detail uses two layers at widths of at least 16.
Slope probes four neighbouring columns at offsets of three blocks. Strata, snow and cover can
also read the column, and slope/cover may ask for the arch. This work is distinct from density
field calls.

`SamplerContext` has a private sparse flag used by LOD's density evaluation and no public
LOD/width getter. The biome and material stage uses ordinary cached contexts. A sampler can see
the `DensityVolume` steps during a bulk call, but the effective X/Z step is clamped to at least
four and those steps are also used by other paths. The scalar call cannot recover the actual
LOD width. A native API would need to expose a purpose and the requested width explicitly.

### Candidate

Each volume field now resolves the column or arch once per X/Z slice. Arch-less slices fill the
existing constants. Two-dimensional fields fill one result down Y, preserving already-sliced
graph paths. The unchanged shape formulas and interpolation retain the same values. The
cirque worker keeps its most recent 3×3 neighbourhood in thread-local storage, and tarn lookup
only asks for the owner cell. Its centre inset is at least 63 blocks and its maximum water
reach is 36.8, so neighbour-cell tarns cannot affect the queried column. Planning also skips
the redundant water query while collecting ring columns.

The optional [two-way column cache patch](../../docs/lod-column-cache.patch) applies to
`continents/mod.rs`. In a synthetic 25-grid access replay at each of four strides, the original
hit rate was 94.46–94.73% and the two-way cache yielded 95.07–95.08%. Recomputed columns
fell by roughly 7–11%. The replay models density revisits and four slope neighbours.
The two-way patch is optional and was not included in the candidate’s native timings.
No small-scale terrain features were approximated. Both the branch and the cache patch in
scratch passed the unchanged `fixed_grid_column_hash` and `tarns_hold_their_water` tests.

### Live fill

| Build | Target leaves | 50% | 90% | All sampled | Launch to all sampled |
|---|---:|---:|---:|---:|---:|
| 358d179 | 5755 | 10.87 s | 21.82 s | 23.37 s | 41.03 s |
| 60e7159 | 5755 | 10.02 s | 23.80 s | 27.02 s | 50.05 s |
| 76732f1 | 5755 | 11.35 s | 23.18 s | 26.28 s | 46.21 s |
| 76732f1 + branch changes | 5755 | 9.97 s | 21.52 s | 24.80 s | 46.12 s |
| Existing staged build (revision unverified) | 5755 | 16.70 s | 30.51 s | 35.43 s | 67.59 s |

The first live pair recorded 26.28 s before and 24.80 s after. Both used a stationary
spawn camera. This difference is on the order of one control poll.
The reverse-order repeat recorded 29.41 s before and 32.09 s after. A headless probe was
finishing during the candidate's repeat, so that pair had unequal CPU load. The live results
do not establish a repeatable whole-view speedup. The test covers stationary spawn, including
the client's scheduling and near-detail work, and does not measure flying into new regions.

The staged-build smoke test is a reference point only. Compare the revision-pinned rows.
A separate throwaway mesa tour captured both foot and 30-degree views. Both records contain
the client pose read immediately after the second teleport and just before screenshot capture.

### Instrumented profile on 76732f1

WPR CPU tracing was blocked by Windows (0xc5585011). A separately built scratch copy instead
counted every event and timed sampled function calls inside the pinned generator's real
`lod_grid` path. Each row aggregates nine 16×16 grids. The home map tile was warmed before
measurement, with worker caches warming naturally over the grids. Timing is inclusive and
overlapping, particularly for surface and water functions that call columns. The percentages
are estimates for these grids, not shares of total game CPU. Zero tarn requests means no
fill candidate was reached in that window.

| Window | Cache requests / output cell | Column builds / cell | Column hit | Cirque cell hit | Tarn hit | Arch hit |
|---|---:|---:|---:|---:|---:|---:|
| home | 128.70 | 6.05 | 95.30% | 99.99% | — | 100.00% |
| mountain | 146.12 | 7.97 | 94.68% | 100.00% | 99.76% | 100.00% |
| mountain-wide | 100.72 | 11.44 | 88.88% | 99.99% | 97.62% | 99.99% |
| hot | 155.40 | 11.37 | 92.69% | 99.99% | — | 100.00% |
| savanna | 157.03 | 8.76 | 94.42% | 99.99% | — | 100.00% |
| sea | 156.97 | 8.16 | 94.80% | 99.99% | — | 100.00% |

| Window | Column | Landform | Cirque carve | Cirque water | Arch near | Surface fields | Tarn plan |
|---|---:|---:|---:|---:|---:|---:|---:|
| home | 54.06% | 36.73% | 2.79% | 2.71% | 25.30% | 14.45% | 0.00% |
| mountain | 55.74% | 6.57% | 22.55% | 16.98% | 4.14% | 24.10% | 2.69% |
| mountain-wide | 47.17% | 16.51% | 21.22% | 3.54% | 15.31% | 23.78% | 1.22% |
| hot | 48.34% | 26.68% | 4.71% | 3.80% | 5.50% | 19.31% | 0.00% |
| savanna | 42.10% | 25.41% | 4.24% | 3.44% | 15.38% | 23.85% | 0.00% |
| sea | 25.38% | 8.75% | 4.84% | 1.53% | 12.52% | 16.25% | 0.00% |

| Window | Shape calls / cell | Carve / cell | Water / cell | Arch near / cell | Surface fields / cell | Cold tarn plans (nine grids) |
|---|---:|---:|---:|---:|---:|---:|
| home | 6.09 | 6.05 | 6.05 | 99.95 | 5.28 | 0 |
| mountain | 8.09 | 7.97 | 7.97 | 112.63 | 6.66 | 1 |
| mountain-wide | 11.67 | 11.44 | 11.44 | 73.20 | 3.91 | 2 |
| hot | 11.45 | 11.37 | 11.37 | 106.10 | 5.90 | 0 |
| savanna | 8.85 | 8.76 | 8.76 | 112.60 | 5.52 | 0 |
| sea | 8.23 | 8.10 | 2.92 | 112.62 | 5.83 | 0 |

The column cache has high aggregate hit rates because 3D Y slices revisit X/Z. The misses still
build several columns per output cell. Tarn planning occurred once in the narrow mountain
batch and twice in the wide one. Site caches in both were already near 100% hit after reuse.

| Window | Carve, Bank, Arch and Opening each / cell | Offset, Continentalness, Erosion and Weirdness each | Temperature and Humidity each | Slope | Strata | Snow | Cover |
|---|---:|---:|---:|---:|---:|---:|---:|
| home | 49.00 | 4.39 | 2.38 | 0.97 | 0.00 | 3.33 | 0.97 |
| mountain | 55.32 | 5.33 | 2.20 | 1.00 | 2.25 | 2.42 | 1.00 |
| mountain-wide | 35.62 | 5.38 | 0.25 | 0.98 | 0.29 | 1.66 | 0.98 |
| hot | 52.06 | 7.82 | 2.75 | 0.99 | 0.59 | 3.34 | 0.99 |
| savanna | 55.32 | 7.99 | 2.86 | 0.98 | 0.15 | 3.41 | 0.98 |
| sea | 55.32 | 7.92 | 2.79 | 0.99 | 0.39 | 3.45 | 0.99 |

WaterLevel, WaterBottom, CurrentX and CurrentZ had zero density-sampler calls. The full
17×17 lattice with 49 levels accounts for 55.32 calls per output cell per 3D field.
The climate and offset fields can be read by distinct graph passes, but the counts are
far below once per Y. Native bulk sampling collapses remaining repeated Y work. Shape and
carve normally receive the existing column ground, so they make no column-cache request
themselves. Cirque site misses use World::raw instead. Water normally does site-cache
lookups, but a cold plan calls World::column directly for its centre and two ring samples
per ray. Arch hits do no map-column work; an arch-site search can query multiple columns.

### Direct generator comparison

| Window | 358d179 ms/grid | 60e7159 ms/grid | 76732f1 ms/grid | Candidate ms/grid | Exact output hash match |
|---|---:|---:|---:|---:|---|
| home | 23.393 | 22.967 | 34.851 | 23.310 | Yes |
| mountain | 17.081 | 27.997 | 44.566 | 34.706 | Yes |
| mountain-wide | 18.097 | 31.569 | 44.970 | 30.265 | Yes |
| hot | 25.870 | 28.266 | 50.287 | 34.466 | Yes |
| savanna | 23.912 | 29.786 | 34.221 | 25.505 | Yes |
| sea | 21.769 | 23.453 | 28.219 | 24.020 | Yes |

The headless probe excludes warm-up and hashing from the timed interval. The six candidate output
hashes cover the complete surface and span records across 13,824 output cells. Other builds were
active during these passes. In the same-stage probe series the baseline and candidate were
within 7% across the six windows and results were mixed. Treat the larger isolated-probe
deltas as exploratory. The consistent result across the builds was identical output hashes.

### Follow-up: flying into new terrain

The one-client-at-a-time runs below used the same revision-pinned executables as the spawn test,
fresh Continents saves on seed 20261112, Full far detail unless noted, near distance 8 and
far distance 1024. After the spawn view filled, Horizon's `fly` command moved the camera
south at y=230 for 24 seconds. The long route is a 1,024-block/s stress test. The shorter
route runs at about 171 blocks/s. These are scripted camera speeds.

The moving metric is sampled target leaves divided by currently requested target leaves, averaged
over status polls from second 4 to 24. It excludes the initial loaded view and can drop even while
a coarse parent mesh is still drawn. It does not measure the fraction of pixels or terrain area
rendered. Recovery is from arrival until all destination targets were sampled and nearby chunks
settled. The benchmark verifies the final pose. The flights ran sequentially in fresh homes.

| Build | Detail | Route (blocks) | Run | Avg. sampled leaves while moving | Lowest sampled leaves | Recovery | Frame time p95 |
|---|---|---:|---:|---:|---:|---:|---:|
| Before landforms | Full | 24,576 | 1 | 7.6% | 1.2% | 27.49 s | 33.9 ms |
| Baseline | Full | 24,576 | 1 | 7.8% | 1.2% | 44.53 s | 33.8 ms |
| Baseline | Full | 24,576 | 2 | 7.7% | 1.2% | 49.29 s | 33.8 ms |
| Candidate | Full | 24,576 | 1 | 7.5% | 1.3% | 44.12 s | 33.7 ms |
| Candidate | Full | 24,576 | 2 | 7.9% | 1.2% | 43.99 s | 34.0 ms |
| Baseline | Reduced | 24,576 | 1 | 7.1% | 1.2% | 18.33 s | 33.3 ms |
| Baseline | Full | 4,096 | 1 | 41.7% | 30.3% | 26.30 s | 33.8 ms |
| Candidate | Full | 4,096 | 1 | 42.3% | 31.8% | 26.08 s | 33.9 ms |


At the highest speed, the before-landforms control and both later Full-detail builds sampled
about 8% of requested leaves during the measured part of the flight. The regression showed up
after stopping: 27.49 s before landforms compared with 44.53–49.29 s on the Round 5 baseline.
The candidate gave 43.99–44.12 s and did not materially change moving coverage. On the shorter
route, the candidate and baseline recovered in about 26 s. These runs do not isolate how much
of the recovery regression came from landforms, arches, or the other changes between revisions.

Reduced detail cut post-flight recovery to 18.33 s in one run. It also asked for only 2,003
leaves at the last moving poll, compared with about 6,337 on Full. Its percentage therefore
uses a different denominator and does not imply less visible terrain while moving.

The client rebuilds its quadtree when the camera crosses a chunk boundary. In
`horizon-client-render/src/lod.rs`, `replan` drops queued samples outside that plan and
`finish_sample` discards completed samples if they are outside the new plan. The sampler
prioritises the near seam and coarse backdrop before the rest of the requested leaves. This
creates a separate moving-view workload even when two terrain samplers produce the same output.
A native column optimisation cannot change how many new leaves the renderer asks for on this route.

An upstream scheduler experiment should count each completed sample as admitted or outside-plan,
and separate cancellations from work that actually ran. Also track coarse-backdrop readiness and
near-detail work. That would test whether retaining a short-lived, bounded sample cache across
view-plan changes or prefetching ahead beats speeding up individual samples. The built-in leaf
counter alone cannot distinguish those causes.

The follow-up deliberately kept the original round-5 baseline. Changes on the newer river branch
were outside this comparison.

Reproduce the long Full-detail run with
`python ranges/tools/probe/lod_fill.py CLIENT CTL RESOURCES --flight 0 230 0 0 230 24576 24`.
