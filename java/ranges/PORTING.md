# Porting Ranges' map to Java: the rules each area follows

The Rust is `ranges/native/continents/` (read-only). The Java is `java/ranges/src/main/java/horizons/ranges/map/`.
The map code stays free of Minecraft: it returns numbers, columns and block plans with block names as strings
(`"minecraft:stone"`, `"minecraft:snow[layers=3]"`), and `horizons.ranges.mc` turns those into block states.

## Names (mechanical, so areas ported in parallel meet without talking)

| Rust | Java |
|---|---|
| `continents/foo_bar.rs` | class `horizons.ranges.map.FooBar` (final, private constructor, static functions) |
| `continents/caves/mod.rs`, `caves/biome.rs` | `horizons.ranges.map.caves.Caves`, `horizons.ranges.map.caves.Biome` |
| `continents/caves/upper/mod.rs`, `upper/x_y.rs` | `horizons.ranges.map.caves.upper.Upper`, `...upper.XY` (`cavern.rs` → `Cavern`) |
| `continents/caves/deep/mod.rs`, `deep/x.rs` | `horizons.ranges.map.caves.deep.Deep`, `...deep.X` |
| `pub fn foo_bar(a, b)` | `public static ... fooBar(a, b)`, same parameters in the same order |
| `impl World { pub fn foo(&self, ..) }` in another file (e.g. landform.rs `river_near`) | a static in that file's class: `Landform.riverNear(World world, ..)` |
| `pub struct Foo` / `pub enum Foo` in foo_bar.rs | nested `public static final class Foo` / `record Foo` / `enum Foo` in `FooBar` |
| enum variants `DeepDark` | `DEEP_DARK` |
| `pub const FOO: T` | `public static final ... FOO` (tuples split as `FOO0, FOO1, ...` or arrays, as World.java does) |
| `&World`, `&Arc<World>` | `World` |
| `f64` / `f32` | `double` / `float`, keeping every cast and the order of operations, so results are bit-identical |
| `i32`, `u8`, `u16`, `u32`, `usize` | `int` (watch unsigned shifts, `wrapping_mul`, `as u32` casts); `u64`, `i64` → `long` |
| `Option<f32>` / `Option<f64>` | `float`/`double` with NaN for None, or a nullable record; say which in the javadoc |
| `Vec<([i32; 3], &'static str)>` (a block plan) | `List<Placed>` (`horizons.ranges.map.Placed`) |
| `look: &mut dyn FnMut([i32; 3]) -> Cell` | a nested `@FunctionalInterface interface Look { Cell at(int x, int y, int z); }` beside that Cell |
| `world.cached_column(x, z)` | `world.cachedColumn(x, z)`: shared, never change it (`copy()` it) |
| `super::smooth` | `Ops.smooth` |
| `Column.hollow[0..2]`, `current`, `dry` | `hollowLo`/`hollowHi`, `currentX`/`currentZ`, `dryT`/`dryH` |
| `Column.volcano: peaks::At` | `Peaks.At` (record; `lava` NaN for None) |

Each class's javadoc names the Rust file it ports. Keep the Rust's comments (shortened is fine) and its constants'
names and values, so a reader can hold the two side by side.

## Owners (one area each; edit only your own files)

| Area | Rust | Java files |
|---|---|---|
| landforms | `landform.rs`, `peaks.rs`, `carve.rs`, `arch.rs`, the rest of `mod.rs` (`column_map` with `forms`, the read-only tile list, `watershed`) | `World.java`, `Column.java`, `Landform`, `Peaks`, `Carve`, `Arch` |
| ecology | `surface.rs`, `ecology.rs`, `plants.rs`, `trees.rs`, `species.rs`; the frozen tables and `native/worldgen` JSON | `Surface`, `Ecology`, `Plants`, `Trees`, `Species`; resources under `src/main/resources/data/ranges/` and `.../ranges/tables/` |
| caves-upper | `caves/mod.rs`, `caves/biome.rs`, `caves/upper/*` | `map/caves/Caves`, `map/caves/Biome`, `map/caves/upper/*` |
| caves-deep | `caves/deep/*` | `map/caves/deep/*` |
| geothermal | `geothermal.rs`, `senses.rs` | `Geothermal`, `Senses` (the map's; the API's types stay in `horizons.ranges.api`) |
| detail | `detail.rs`, `boulders.rs`, `glaciers.rs`, `summits.rs`, `scree.rs`, `forest.rs`, `rivers.rs`, `shores.rs` | `Detail`, `Boulders`, `Glaciers`, `Summits`, `Scree`, `Forest`, `Rivers`, `Shores` |
| glue (the coordinating Ranges session) | `terrain.rs`, `glue.rs`, `commands.rs`, `api/`, `flow.rs` | `horizons.ranges.mc.*`, `horizons.ranges.api.*`, `MapCheck.java` |

**Needing another area's code that isn't in your tree yet:** write the smallest stub of it, with the exact name and
signature the rules above give, in the owner's file, its body throwing `UnsupportedOperationException` (or returning
the "nothing here" answer if your tests need to run through it), and a first line `// STUB (<your area>): the <owner>
area replaces this file`. At the merge the owner's real file replaces the stub. Never edit a file another area owns
beyond adding such a stub.

## Parity with Rust

- Every area keeps a parity check against the Rust: a class in `src/headless/java/horizons/ranges/headless/checks/`
  implementing `Check` (MapCheck finds it; no shared list to edit), reading goldens from
  `src/headless/resources/goldens/<area>-*.txt`.
- Goldens come from a small Rust probe crate of your own, `java/ranges/rust-probe/<area>/` (`Cargo.toml` with the
  same dependencies as `ranges/tools/preview`, and `#[path = "../../../../ranges/native/continents/mod.rs"] mod
  continents;`). Commit its source, with a line in its `README.md` saying how to run it. Build with the MSVC environment:
  `cmd /c rcargo.cmd run --offline --release --manifest-path java/ranges/rust-probe/<area>/Cargo.toml` (the
  coordinating session's `rcargo.cmd` loads `vcvars64.bat`) and a `CARGO_TARGET_DIR` of your own in the scratch folder
  you are given; never in the repository.
- Hash as the Rust tests do (FNV-1a 64 over little-endian bytes, `MapCheck.fnv`), quantising floats to 1/1024 where
  a result passes through `libm` functions (`sin`, `exp`, `powf`...), whose last bit may differ between Rust and Java;
  hash exact bits where it doesn't.
- A check should finish in seconds: `mapCheck` runs in every build.
- Where an area's result depends on `column()` with the landforms and those aren't in your tree yet, dump the Rust
  inputs (the Column fields) with the outputs, and feed the Java the dumped Column.
