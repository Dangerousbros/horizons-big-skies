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
