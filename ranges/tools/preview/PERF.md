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

