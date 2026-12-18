# Rust probe: the small-scale detail's goldens

Makes the goldens of the Java detail port (`horizons.ranges.map.Detail` and its eight modules) from the Rust original,
`ranges/native/continents/detail.rs` and the rest. The Java checks are `Detail*Check` in
`src/headless/java/horizons/ranges/headless/checks/`; the goldens they read are
`src/headless/resources/goldens/detail-*.txt`.

**Regenerate** (from the worktree's root, PowerShell, a target folder of your own outside the repository):

```
$env:CARGO_TARGET_DIR = '<scratch>\detail\target'
cmd /c rcargo.cmd build --offline --release --manifest-path java/ranges/rust-probe/detail/Cargo.toml
& "$env:CARGO_TARGET_DIR\release\ranges-detail-probe.exe" golden java/ranges/src/headless/resources/goldens
```

Other commands: `scan X0 Z0 X1 Z1 STEP` (what chunks hold, to pick the golden's chunks), `more X0 Z0 X1 Z1` (cave
entrances, geothermal chunks and dune grass's columns), `find X0 Z0 X1 Z1` (lakes, log jams, palms and sea rocks),
`sweep X0 Z0 X1 Z1 STEP` (every STEP blocks a chunk's block count and hash, to sweep the Java over more chunks than the
golden's), `cones X0 Z0 X1 Z1` (the scree cones' fields' bits), `dump X0 Z0 FILE` (one chunk's plan as text, for
bisecting), `time ROUNDS` (warm ms a chunk; the Java's is DetailPlanCheck's "detail plan warm" line).

## What it builds

`build.rs` includes `ranges/native/continents` as the probe's `continents` module, untouched (the source tree is only
read): the full columns with the landforms, and every other area's real functions (ecology, surface, landforms,
geothermal, caves), which the Java port now has too. (Before the areas were merged the probe built the columns without
the landforms and recorded the other areas' answers for the Java stubs, `detail-feed.txt` read by `StubFeed`; both
went once the real Java answered.)

`look` is a made-up world (`fake` in main.rs, `DetailParity.fake` in Java): the map's ground solid with its top soil,
sand, stone or other by a hash, one column in 150 a shaft (for `plug_shafts`), water in the column's water and the sea,
now and then a plant, leaves or a log over the ground.

## Last bits of sin and cos

Rust on Windows takes sin and cos from the MSVC runtime, which is neither Java's `Math` nor `StrictMath`: over random
angles about 3 in 100 differ in the last bit either way (and `StrictMath.pow` about 1 in 10, `Math.pow` 1 in 2000). The
detail's fixed ring angles (k π/4, k τ/12, τ k/8) matter most, since radius × cos is rounded to a column and a scree
cone keeps its direction: there `Math.cos` agrees at all of them and `Math.sin` at all but π/4 and 8 τ/12, so the
detail's files take sin and cos from `horizons.ranges.map.RustTrig`, which answers those two as the runtime does.
Elsewhere (a palm's lean, a boulder's turn) it is `Math`; the goldens' boulder spans and glacier ice stay quantised to
1/1024, as they pass through perlin's sin and cos.

## The goldens

- `detail-plan.txt`: `detail::plan` for 34 chunks picked by `scan`/`find`/`more` (glaciers valley and cirque, a
  proglacial lake, summits, scree, forest floors, rivers' bars, riffles, margin ice and log jams, palms, sea ice, reefs,
  kelp, rock pools, a stack, an arch, an islet, a skerry, icebergs, boulder strews, an erratic, a geothermal site, a
  cave entrance's column and dune grass): each its block count
  and an FNV-1a 64 of its blocks in order (x y z as little-endian i32, then the name's bytes and 0xff).
- `detail-grids.txt`: the modules' public functions over their areas (glaciers `ice`/`valley`/`lakes_near`/`in_lake`,
  summits `height`/`top`, scree `cones_in`, rivers `site`/`jams_in`, shores `palm`/`pool_at`/`rock_at`, boulders
  `near` with each boulder's `span`, `block` and `carpet`).
