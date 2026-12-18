> **A record from the feasibility proof** (`Horizons/java-proof/ranges-java`, 2026-12-16), kept as it was. Since the
> move into `java/ranges`: the mod id is `ranges` (not `rangesproof`), the generator, biome source and preset are
> `ranges:ranges`, `RangesProof` is `horizons.ranges.mc.RangesMod` (all packages now under `horizons.ranges`) (the pre-generation timer moved to
> `pack-tests`: `gradlew :pack-tests:runPregen`), and the proof tools (`Bench`, `Check`, `Parity`, `Render`) are in
> the `headless` source set (`gradlew :ranges:bench`). `pregen.ps1` was not brought over.

# Ranges in Java: feasibility proof

Can the Ranges world generator (Rust, in the Horizon modpack) run on Java and Fabric fast enough? This folder ports the
core of the Ranges map to Java, checks it against the Rust code number for number, times both, and runs the port as
the world generator of a headless Minecraft 26.4 dedicated server.

Rust source: `ranges/native/continents` at commit 28c32d9 (`claude/modpack-synergy`).
Java: Temurin 25, Minecraft 26.4, Fabric Loader 0.20.1, Fabric API 0.169.4+26.4, Loom 1.19.7.
Machine: i9-11900KF, 8 cores / 16 threads, Windows 11. Other sessions kept the CPU about 20 to 26% busy through
every measurement, so single numbers move by up to 10%; ranges are given where it matters.

## 1. What was ported

`src/main/java/ranges/map/` (about 3,000 lines), all primitive arrays, no boxing:

| Rust | Java | What |
|---|---|---|
| `ops.rs` | `Ops.java` | hashing, SplitMix64, value/Perlin noise and fbm, distance transforms, blur, gradient, bicubic, `rows` (parallel rows on cores/2 threads, as Rust) |
| `tile.rs` | `TileGen.java`, `Tile.java`, `Beds.java` | the whole 16 km tile build: land mask, sounds, uplift against stream-power erosion (80 steps, priority-flood radix queue), glacial troughs, strandflat, plains easing, climate, rain shadow, humidity ranks, and every channel step (Catmull-Rom runs, level passes, cascades, hanging mouths, pieces, links, cell index) |
| `climate.rs` | `Climate.java` | climate mosaic, sea climate |
| `isles.rs` | `Isles.java` | islands |
| `mod.rs` | `World.java`, `Column.java` | the world: home search, domain warp, tile cache, `column(x, z)` = warp then `base_at_map` |

Tiles are built once each and shared by all threads: a `ConcurrentHashMap` of holders, each built under its own lock,
then read lock-free (the Rust code uses a `OnceLock` per tile).

**`column()` in Java is Rust's `base_at_map`**, i.e. `column_map(forms = false)`: height, water (sea, streams, their
beds), and climate (temperature, humidity, continentalness, erosion, weirdness), plus to-water, to-sea, tier, slope.

**Left out** (everything that `column_map(forms = true)` adds on top of the base):

- landforms and peaks (the shaped crags, tors, pinnacles: `landform.rs`)
- volcanic islands
- carve undercuts, slot gorges, tidal inlets, river islets, ponds

and, as the brief said, caves, trees, plants, species, ecology, geothermal, senses and boulders. Falls are built but
not sorted (nothing in the base column reads their order).

Measured in Rust, the left-out parts are about 20% of a column's cost (`column` 7.0 µs against `base` 5.7 µs;
the landform shape alone 0.35 µs a call), so the ported subset has the same cost profile as the real thing.

## 2. Parity (seed 20261112)

`ranges.proof.Parity` reads dumps made by a small probe added to the Rust preview tool (`jdump`, `jtile`) and compares.

| Check | Points | Result |
|---|---|---|
| tile 0 0, 11 fields (height, eased, calm, trough, temperature, humidity, continentalness, erosion, weirdness, to_sea, area) | 512 × 512 cells each | **exact 100%, max diff 0** |
| tile 0 0 stream pieces | 86,492 | **all bit-identical**; links 8,081 both |
| home (spawn offset) | 1 | (160, −64) both |
| 16 km square round spawn, every 32nd column, 12 fields | 262,144 columns | **exact 100%, max diff 0** |
| 256 × 256 block patch at the bench's first site, every column | 65,536 columns | **exact 100%, max diff 0** |

So height diff max 0 / mean 0, fraction exact 1.0000 for height, water and every climate field.

**Drift:** none visible. The only difference found was in `Rng.normal()` (Java's `Math.log`/`Math.cos` against Rust's
libm can differ by one ulp in f64); every use of it is stored as f32, which absorbs that. The code keeps Rust's exact
operation order and f32/f64 split; `hypot` uses `sqrt(x² + z²)` (a strict-hypot switch, `-Dranges.strictHypot=true`,
exists but was not needed). One early bug (a mistyped hash multiplier) was found by spot values (`ranges.proof.Check`
against `jcheck`) and fixed; after that everything matched.

Pictures in `docs/`:

- `heightmap-rust.png`, `heightmap-java.png`, `heightmap-diff.png`: the 16 km square above, from the Rust dump and the
  Java port; the diff is all one colour (no column differs).
- `rust-preview-shade.png`: the Rust preview tool's own render (`ranges-preview view 20261112 0 0 16384 32 --mode shade`).
  `java-preview-shade.png`: the Java port at the same points, with the same shading code (`ranges.proof.Render`).
  `side-by-side.png`: the two together. 17% of pixels differ, all from the landforms and peaks the port leaves out
  (the Rust render uses the full `column`); coastlines, rivers and the mountain chains are the same.

## 3. Microbenchmarks

Same points as the Rust bench (`tools/preview/src/bench.rs`): three sites, 128 × 128 columns at step 4, cycled;
warm-up first. Rust: `ranges-preview bench` and the added `jbench`/`jthreads`. Java: `ranges.proof.Bench`
(`java -Xmx6g ranges.proof.Bench 20261112 2000000 10 4 14`), plain JDK 25, no flags.

| | Rust | Java | Java / Rust |
|---|---|---|---|
| warm column, full (`column`) | 7.0 – 7.3 µs | (not ported) | |
| **warm column, base (the ported subset), 1 thread** | **5.7 – 6.9 µs** (5.7 quiet, 6.8 under load) | **5.8 – 6.2 µs** (median of 10 rounds 6.0, best 5.8) | **≈ 1.0** |
| base columns on 14 threads, wall | 731 – 750 ns (1.34 – 1.37 M columns/s) | 704 – 766 ns (1.30 – 1.42 M columns/s) | ≈ 1.0 |
| **cold tile build (1 tile, the tile build's own threads)** | **2.95 s** median (2.62 – 3.07) | **2.22 s** median (2.18 – 2.32) | **0.75** |
| 8 tiles at once on 8 threads, wall | 7.9 s (991 ms a tile) | 6.9 s (866 ms a tile) | 0.87 |
| first tile in a fresh process (includes JIT warm-up for Java) | 3.0 s | 4.0 s | 1.33 |
| first touch of the bench points (4 tiles) | 9.8 s | 9.0 s | 0.92 |

The Java tile build is a little faster than Rust's. Likely reasons: Java's `rows` runs on a pooled ForkJoin pool, Rust's
spawns scoped threads for every call (hundreds of calls a tile); and Rust's `tile()` takes a mutex each column. Not
investigated further: it means the Rust build has some easy headroom, not that Java is inherently faster.
The cost of Java is the first tile in a cold JVM: about 1 s of JIT warm-up.

## 4. In game: a headless 26.4 dedicated server

`src/main/java/ranges/mc/`:

- `RangesChunkGenerator` (a `ChunkGenerator`, registered as `rangesproof:ranges`): `buildTerrain` fills each column from
  the map: bedrock, deepslate below 0, stone to the ground, a minimal surface (grass on dirt; sand or gravel under
  water; bare stone above 190), the sea to 63 and the streams' water. `getBaseColumn` gives the same column, so
  vanilla's structure placement and spawn search see the right heights. No caves, carvers, aquifers or ore veins.
  Structures, features (trees, ores, plants) and mob spawning are vanilla.
- `RangesBiomeSource` (`rangesproof:ranges`): vanilla's overworld biome table, looked up with the Ranges map's own
  climate (as Ranges does in Horizon) instead of vanilla's climate noise.
- `ColumnCache`: a 65,536-slot per-thread column cache, as `cached_column` in Rust (biomes and terrain ask for the
  same columns).
- world preset `data/rangesproof/worldgen/world_preset/ranges.json`; the server uses `level-type=rangesproof:ranges`.
- `RangesProof`: registers the codecs and a timer: with `pregen.properties` in the server folder it asks for every chunk
  within radius 24 (49 × 49 = 2,401 chunks) at status FULL once the server has started, logs the time, and halts.
  `pregen.ps1` runs one such timing on a fresh world (`gradlew runServer`; never the client).

Check that the world is the map: at sample points the generated ocean-floor heightmap sits one block above
`ceil(map ground) − 1`, as it should (e.g. (4800, 4800): map 195.67, heightmap 196), except where a tree stands.

Seed 20261112, view distance 10, fresh world each run, 16 threads (Minecraft's own worker pool):

| Run | Ranges (Java) | Vanilla 26.4 | Ranges / vanilla |
|---|---|---|---|
| 2,401 chunks round chunk 0 0 (spawn) | 9.46 s, 9.73 s → **~250 chunks/s** | 14.53 s, 14.53 s → **165 chunks/s** | **1.5** |
| 2,401 chunks round chunk 300 300 (4.8 km away, untouched by spawn) | 12.92 s, 11.80 s → **186 – 204 chunks/s** | 17.14 s, 15.51 s → **140 – 155 chunks/s** | **1.3** |
| server start to "Done" (spawn prep, includes the first tile builds in a cold JVM) | 13.8 – 15.9 s | 2.1 – 2.4 s | +12 s |
| CPU in the Ranges terrain stage | ~5 ms a chunk (≈ 14 s CPU for 2,800 chunks) | | |
| CPU in the Ranges biome stage | 3 – 5 s CPU for the same | | |

For reference, Horizon (Rust) generated the 2,401 Ranges chunks round spawn in ~4.2 s (~570 chunks/s) with its first
tile in ~3.2 s; that is a different engine and pipeline, so it is not a like-for-like number.

**Why this comparison flatters Ranges:**

- The port has no caves, carvers, aquifers or ore veins, and only a few-block surface. Vanilla runs its full 3D density
  noise, aquifers, noise caves, carvers and surface rules. Real Ranges has caves of its own, which would cost extra.
- No landforms (about 20% of the column cost, see section 1).
- The two worlds differ: vanilla's area at 300 300 is mostly ocean (cheap to decorate), Ranges' is mountains.
- Most of a FULL chunk's time in both is vanilla's (features, structures, light), so the generator's own share is
  diluted. The Ranges terrain stage used about 14 s of CPU over runs of 10 – 13 s wall on 16 threads, i.e. it was not
  the bottleneck.

**And against it:** the spawn prep in a cold JVM is 12 s slower than vanilla, because the first map tiles are built
then (several tiles, since spawn search and the warp touch neighbours) while the JIT is still cold.

## 5. Judgement

The map core runs on Java at the same speed as Rust: warm columns within a few per cent, multi-threaded columns the
same, tile builds slightly faster, with bit-identical results. Wired into a 26.4 server, chunk generation with it is
not the bottleneck; a 49 × 49 pre-generation finishes faster than vanilla's (a flattering comparison, see above).
The real costs are elsewhere:

- **Cold start:** the first tiles take 3 – 4 s each in a cold JVM, about 1 s more than Rust. A world's first load waits
  ~14 s against vanilla's ~2 s. Building the home tile(s) on a background thread at server start (before spawn
  search), or saving built tiles to disk with the world, would hide most of it.
- **Tile builds while exploring:** a new tile is 2.2 s on its own threads. Chunk workers that need it block. Build
  neighbour tiles ahead of the player on a separate pool, and use cores/2 per build as now.
- **The rest of Ranges:** landforms (+20% column cost), caves, trees, plants, ecology and the Horizon-only features.
  Nothing seen here suggests Java would be slower at them than at the map core, but they were not ported or measured.
- **JNI fallback:** not needed for speed on this evidence. It stays an option if keeping one codebase matters more than
  a pure-Java mod (the column call is 6 µs, so a JNI crossing of ~20 – 50 ns per column would cost under 1%).

Short version: a full Ranges on Java/Fabric looks feasible at acceptable speed; the work is the port itself (the map
core alone is ~3,000 lines of careful numeric code) and hiding the cold-start tile builds.

## Reproduce

```powershell
. ..\env.ps1
# map core only, no Minecraft
javac -d build\cls (Get-ChildItem -Recurse src\main\java\ranges\map, src\main\java\ranges\proof -Filter *.java).FullName
java -Xmx6g -cp build\cls ranges.proof.Bench 20261112 2000000 10 4 14
java -Xmx6g -cp build\cls ranges.proof.Parity <folder with the Rust dumps> docs
java -Xmx6g -cp build\cls ranges.proof.Render 20261112 0 0 16384 32 docs\java-preview-shade.png
# server timing (headless)
.\pregen.ps1 -Type ranges -Label ranges-spawn
.\pregen.ps1 -Type vanilla -Label vanilla-spawn
.\pregen.ps1 -Type ranges -Label ranges-away -Cx 300 -Cz 300
```

The Rust dumps came from a probe module (`javaproof.rs`: `jdump`, `jtile`, `jbench`, `jcheck`, `jthreads`) added to
a throwaway copy of `ranges/tools/preview` at 28c32d9; it is not part of the Ranges repository. A copy is kept in
`rust-probe/` (`javaproof.rs` and the `main.rs` diff that registers its commands).
