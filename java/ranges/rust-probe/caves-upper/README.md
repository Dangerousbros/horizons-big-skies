# caves-upper probe

Writes the caves-upper golden (`java/ranges/src/headless/resources/goldens/caves-upper.txt`) that the Java check
`headless/checks/CavesUpperCheck` (part of `gradlew :ranges:mapCheck`) compares against. It runs the real Rust
(`ranges/native/continents`, read-only, included by its path: no copy, no patch), so the map is the game's: the
columns carry the landforms, and the surface biome, glaciers, volcanoes and geothermal sites are the real areas'. The
Java check runs the port the same way (`Caves.DIRECT`: the port's own World, Ecology, Glaciers, Peaks, Geothermal).

What it does, case by case (a name, a chunk x z, a side n: n x n chunks): fills each chunk over a synthetic ground
(`base` in main.rs; the first chunk holds a structure box), then hashes, a line a chunk, what `fill_chunk` left (every
block set, by position, and every pour), `decorate`'s plan, the cave biome bands, `volcano_solid`, `entrance`,
`block`, `sites_near` and `sense`, and once a case the biome table and `tier_weight`. Hashes only (FNV-1a 64), about
16 KB in all.

The fill is hashed by its outcome, not by the order of the calls: the deep tier settles its decoration in a HashMap's
order (`deep/settle.rs`, step 2: `written.iter()` then a stable sort by height), so the order of its sets changes from
run to run in Rust itself, while what they leave does not.

## Regenerate

From the worktree root, with the MSVC environment loaded (the session's `rcargo.cmd` wrapper does it) and a target dir
outside the repository:

    set CARGO_TARGET_DIR=<scratch>\caves-upper\target
    cmd /c rcargo.cmd build --offline --release --manifest-path java/ranges/rust-probe/caves-upper/Cargo.toml
    <scratch>\caves-upper\target\release\caves-upper-probe.exe golden java/ranges/src/headless/resources/goldens ^
        tube:65:151:3 karst:120:103:3 sea:-162:-241:3 hall:-157:-252:2 cavern:-86:-114:3 desert:-178:97:2 oasis:-183:136:3

Both tiers are on (`RANGES_CAVES` unset): the golden's second line says `caves all`, and the Java check sets the same
tiers. With `RANGES_CAVES=deep` the probe writes the upper tier alone (`caves deep`), and the check follows that line.
The run takes under a minute.

## Other commands

- `caves-upper-probe bench <name:cx:cz:n> <rounds>`: the fill's time a chunk; round 0 is cold (a fresh world), the
  rest warm. Set `RANGES_CAVES=deep` to time the upper tier alone.
- `caves-upper-probe dump <name:cx:cz:n>`: every block the fill sets and pours, a line each, in call order;
  `CavesUpperCheck.dump(cx, cz, n)` prints the same from Java (after `Caves.setOff`), to bisect a fill line that
  differs. Sort both before comparing when the deep tier is on (see above).
- `caves-upper-probe find <x> <z> <r> <step>`: the upper tier's sites and oases over a square, to choose cases.

## Timings (2026-12-16, the upper tier alone, `RANGES_CAVES=deep`; ms a chunk; a shared, busy machine)

| case | Rust cold | Rust warm | Java cold | Java warm |
|---|---|---|---|---|
| tube | 525 | 2.1-2.4 | 869 | 2.7 |
| karst | 710 | 2.4-4.5 | 8.5 | 2.0 |
| sea | 665 | 0.4-0.8 | 10.0 | 0.5 |
| hall | 1361 | 1.0-1.2 | 9.6 | 1.2 |
| cavern | 969 | 5.8-6.8 | 14.2 | 4.3 |
| desert | 1612 | 6.0-6.9 | 16.6 | 5.1 |
| oasis | 591 | 4.4-4.9 | 14.9 | 4.7 |

Rust cold is `bench` round 0, a fresh world for each case (its tile and column caches empty), so every case pays the
world's start; Java cold is the check's first pass in one JVM and one world, so only the first case (tube) pays it and
includes the JIT warming. Compare the first rows for cold (Rust 525 against Java 869, the latter with the JVM cold) and
the warm columns for the steady state: Java's warm fill is on a par with Rust's (best of 3 rounds against Rust's
rounds 1 to 3).

## The map's own blocks in a render box

    <scratch>\caves-upper\target\release\caves-upper-probe.exe box X Y Z > rust-box.txt

writes the map's blocks (the upper tier over plain stone, as `ranges-preview inside` draws them, without the
decoration) in the 192 x 128 x 192 box round X Y Z, as "x y z name" for every block but stone: the format of the
Java render's engine dump (`gradlew :ranges:runRender`, `java-cave-dump.txt`), for comparing the two block by block.

`RANGES_SEED=<seed>` makes `box` (and `find`, `bands`) use another world's seed, a playtest's for example (the seed
is in the save's `data/minecraft/world_gen_settings.dat`). `caves-upper-probe bands X Y Z` writes the cave biome
bands' codes in the same box, a line a quart ("x y z code", 7.8 the desert caves, 7.85 the oasis).
