# Hydrology on Java (Fabric)

The Java Edition port of Hydrology: **Ranges**, **Big Skies** and **Horizon Wilds** as three Fabric mods, released
separately as on Horizon, each working alone and better together. The Rust originals are in this same repository
(`../ranges`, `../skies`, `../horizon-wilds`); the plan, the porting map and the engine patches are in
[`../docs/java-port.md`](../docs/java-port.md).

| | Version |
|---|---|
| Minecraft | 26.4 |
| Fabric Loader | 0.20.1 |
| Fabric API | 0.169.4+26.4 |
| Loom | 1.19.7 (pinned in `settings.gradle`) |
| Sodium (client, optional; Wilds' wind needs it) | mc26.4-0.9.4-fabric |
| Java | 25 (Temurin 25.0.5.1+2) |
| Gradle | 9.8.2 (wrapper) |

The versions live in one place, [`gradle/libs.versions.toml`](gradle/libs.versions.toml). Why 26.4 and not 26.3 (the
version Horizon follows) is in `java-proof/SETUP.md`.

## Layout

| Folder | Mod id | Package | What | Owner |
|---|---|---|---|---|
| `ranges/` | `ranges` | `horizons.ranges.map` (the map core), `horizons.ranges.mc` (Minecraft glue), `horizons.ranges.api` (for the other mods) | Terrain | the Ranges session |
| `big-skies/` | `big_skies` | `horizons.bigskies` (server half; the sky in the client source set), `horizons.bigskies.api` (for Wilds), `horizons.bigskies.land` (reads Ranges) | Weather and sky | the Big Skies session |
| `wilds/` | `wilds` | `horizons.wilds` (main), `horizons.wilds.client` (client, Sodium hooks), `horizons.wilds.land` (reads Ranges and Big Skies) | Ambience | the Wilds session |
| `pack-tests/` | `pack_tests` (never released) | `horizons.packtests` | Whole-pack safety tests | everyone keeps them green; changes by agreement |
| `gradle/` | | | the version catalog, the shared convention (`fabric-mod.gradle`), the wrapper | changes by agreement |

Each mod has its own `build.gradle`, `fabric.mod.json`, version and jar (`<mod>/build/libs/<id>-<version>.jar`). A
session works only in its own folder; `gradle/`, `pack-tests/`, this README and `settings.gradle` are shared, so change
them only when the change is needed by everyone, and say so in the commit.

Also kept from the proof, as records: `ranges/PROOF-RESULTS.md` (parity, benchmarks and the server timing, with its
pictures in `ranges/docs/`, and the Rust probe used for the parity dumps in `ranges/rust-probe/`) and
`wilds/PROOF-RESULTS.md` (wind in plants under Sodium, its dependency surface, with screenshots in `wilds/docs/`).
Their class and mod names are the proof's (`rangesproof`, `RangesProof`); here they are `ranges` and `RangesMod`.

## Setting up

Nothing is installed globally. The JDK and the Gradle cache are the proof's, and `env.ps1` points this PowerShell
process at them:

```powershell
. .\java\env.ps1          # JAVA_HOME, PATH and GRADLE_USER_HOME, for this process only
.\java\gradlew.bat -p java build
```

## Testing

**One command builds every mod and runs every headless test:**

```powershell
powershell -File java\test.ps1
```

It runs `gradlew verifyAll` and then stops the Gradle daemon. Exit code 0 means everything passed. It takes about
3 minutes once Gradle's cache is warm (2 min 39 s on 2026-12-16), most of it the three server runs. Never run the client for this: nothing in `verifyAll` opens a window.

What `verifyAll` runs:

| Test | Task | What fails it |
|---|---|---|
| Build | `:<mod>:build` | any compile error |
| **The map against Rust** | `:ranges:mapCheck` (in `check`) | any of the nine golden tiles of `ranges/tools/preview/tests/tile_hashes.txt` (seeds 20261112, 42, -7) differing from the Rust hashes, bit for bit; or the base-column grid differing from its golden |
| Wilds under Sodium | `:wilds:headlessCheck` (in `check`) | a Sodium or vanilla hook target moved, a shader anchor missing, the patched shaders not compiling, the sway maths wrong |
| **The mods without each other** | `:pack-tests:degradedAlone`, `degradedTogether` (in `check`) | Big Skies or Wilds failing to load or answer without Ranges (or Wilds without Big Skies); a bridge not linking against the real API |
| **Vanilla worlds unchanged** | `:pack-tests:vanillaUnchanged` | any of 24 fixed chunks of a vanilla world (seed 20261112: 20 overworld from spawn to 16 km, 2 Nether, 2 End) hashing differently with the pack than without. Must be **24/24** (Horizon's `features_probe` 24/24) |
| **Server tick** | `:pack-tests:serverTick` | any server tick over 50 ms, after 200 ticks of warm-up, over 600 ticks of a Ranges world generating new chunks round a place moving east a chunk every 10 ticks |

The two server tests start real dedicated servers (headless, `nogui`) in `pack-tests/run/<name>/`, each on a fresh
world, and stop them by themselves; a watchdog ends a stuck one after 15 minutes. How they work is in
`pack-tests/src/main/java/horizons/packtests/`. Vanilla on its own does not decorate the same way twice: thread timing decides
the order of overlapping features, and two vanilla runs differed in 12 of 24 chunks. So the vanilla probe decorates
each chunk's neighbourhood in a fixed order (`ChunkHashes.load`, and `../docs/java-port.md` section 7).

Other tasks:

- `gradlew :ranges:bench`: the proof's map benchmarks.
- `gradlew :pack-tests:runPregen`: the proof's 49 x 49 pre-generation timer on a Ranges world.
- `gradlew :pack-tests:runProbePlain -PpackDump=X,Z` (and `runProbeModded`): write every block of chunk X Z to
  `dump.txt` in the run folder, to find what differs when `vanillaUnchanged` fails.
- `gradlew :pack-tests:runClientGameTest`: the whole-pack client gametest (`pack-tests/src/gametest`): all three mods
  and Sodium in a Ranges world and a vanilla world of seed 20261112, at a river, a coast and a mountain found through
  the terrain; screenshots, the checks between the mods, frame times and the log's errors in `pack-tests/docs`
  (`pack_results.txt`). **It opens a game window** for about seven minutes, so it is not in `verifyAll`.
- `gradlew :wilds:runClientGameTest`: the wind-in-plants client gametest. **It opens a game window** for about two
  minutes (no virtual display on Windows), so it is not in `verifyAll`; run it only when James has agreed.

Do not run `gradlew --stop`: the Gradle home is shared, so it stops every session's daemon. `test.ps1` runs without a daemon; for your own runs, prefer `--no-daemon` or leave the daemon to time out.

## The cross-mod API

On Horizon, Ranges publishes a read-only API that Big Skies and Wilds use, and Big Skies publishes the weather for
Wilds (`../docs/modpack-synergy.md`, section 3). On Java:

- **`horizons.ranges.api`** (in the Ranges jar): `RangesApi` (`seed`, `senses`, `cells`, `geyser`, `readBuilt`), got with
  `Ranges.api()`, and its data types `Senses`, `Stream`, `Fall`, `Hot`, `Vent`, `Shore`, `Flow`, `Volcano`,
  `CaveSense`, `Cell`, `Grid`, `Cells`, `Eruption`. Today `StubRanges` answers (nothing known), as Ranges does off a
  Continents world.
- **`horizons.bigskies.api`** (in the Big Skies jar): `BigSkiesApi.weather()`, got with `BigSkies.api()`, returning `Weather`
  (with `Heard` thunder). Today `StubBigSkies` answers (no weather), as Big Skies switched off.

The javadoc is taken from the Rust (`ranges/native/api/src/lib.rs`, `continents/senses.rs`, `skies/native/engine/horizon_sdk.rs`).

**Using another mod's API (it must stay optional):**

1. `compileOnly project(':ranges')` in Gradle; `"suggests": { "ranges": "*" }` in `fabric.mod.json` (never
   `depends`).
2. Name the other mod's classes **only** in a bridge class of your own (`horizons.bigskies.land.ranges.FromRanges`,
   `horizons.wilds.land.ranges.FromRanges`, `horizons.wilds.land.skies.FromSkies`).
3. Call the bridge only from a facade that has checked `FabricLoader.getInstance().isModLoaded("ranges")`
   (`horizons.bigskies.land.Land`, `horizons.wilds.land.Land`, `horizons.wilds.land.Sky`), and give the rest of your mod your
   own types, never the other mod's.

`degradedAlone` and `degradedTogether` check exactly this.

## Conventions

- **Follow the Rust code's names and structure**, so each port can be checked against its original: one Java class
  or package per Rust module, the same function and field names in camelCase, the same constants, the same order of
  operations, `float` where Rust has `f32` and `double` where it has `f64`. Say which Rust file a class ports in its
  javadoc. For numeric code, keep a parity check against Rust output (as `mapCheck` does).
- **Plain English** in docs, comments and commit messages, as in the rest of the repository. Commits end with the
  `Co-Authored-By` line; never push.
- **Fabric first.** Fabric API where it has the hook, a mixin where it doesn't; NeoForge later, if ever.
- **Visuals must work without shader packs**, as on Horizon. A shader pack is the player's own choice; under one, a
  mod's visuals may step aside (as Wilds' wind does) but must not break it.
- **Vanilla worlds untouched**: `vanillaUnchanged` must stay 24/24. Ranges changes only worlds made with its own
  preset. No new blocks, items or entities.
- **Each mod works alone.** The other two are optional; `degradedAlone` stays green.
- No downloads beyond what Gradle and Loom resolve for these modules. No new JDK. Don't change global settings.
