# Porting Horizon Wilds to Java: the working map

For whoever ports a part of Wilds (`horizon-wilds/mod/api/src`, the Rust; this folder, the Java). The project rules
are in `../README.md` and `../../docs/java-port.md`; this file only fixes the names and places so that parts ported in
parallel fit together.

## Where each Rust module goes

One Java class per Rust module, named after it in PascalCase, holding the module's free functions and constants as
`static` members. The module's structs and enums become **nested** types of that class with the Rust names
(`water.rs`'s `WaterMap` is `Water.WaterMap`). When a struct has the module's own name (`env.rs`'s `Env`), the class
*is* that struct, and the module's free functions are its statics.

| Rust | Java class | Notes |
|---|---|---|
| `habitat.rs` | `horizons.wilds.env.Habitat` | `Ground`, `Habitat`, `SPECIES`... nested |
| `cave.rs` | `horizons.wilds.env.Cave` | |
| `env.rs` | `horizons.wilds.env.Env` (the `Env` struct as the class itself; `env::sky_wind` etc. as statics) | reads `horizons.wilds.land.Sky`/`Land` |
| `flight.rs` | `horizons.wilds.env.Flight` | |
| `rivers.rs` | `horizons.wilds.env.Rivers` | |
| `scan.rs` | `horizons.wilds.scan.Scan` (`Scan.World` the trait, `Scan.ChunkInfo`, `Scan.ColumnRead`, `Scan.Class` for `class::`) | |
| `wind.rs` | `horizons.wilds.Wind` + `horizons.wilds.WindMath` (exist: the proof's wind in plants) and `horizons.wilds.motes.Leaves` for its shedding | keep the proof's public API |
| `motes.rs` | `horizons.wilds.motes.Motes` (`Motes.Terrain`, `Motes.Column`, `Motes.Covered`, `Motes.Drawn`...) | |
| `sprites.rs` | `horizons.wilds.motes.Sprites` | the sheet is drawn in code, as in Rust |
| `volcano.rs` | `horizons.wilds.motes.Volcano` | |
| `beach.rs` | `horizons.wilds.beach.Beach` | |
| `water.rs` | `horizons.wilds.water.Water` (`Water.WaterMap`, `Water.Read`, `Water.FarMap`, `Water.Kind` constants...) | |
| `slag.rs` | `horizons.wilds.slag.Slag` | with the 1.0.1 fix, `git show dddb89b` |
| `soundscape.rs`, `synth.rs`, `sampler.rs`, `room.rs`, `bank.rs`, `bank_files.rs`, `audio.rs` | `horizons.wilds.audio.Soundscape`, `Synth`, `Sampler`, `Room`, `Bank`, `BankFiles`, `Audio` | on Minecraft's sound engine (Q2). `Bank`, `BankFiles`, `Sampler` and `Audio` are ported: a bed's read head or a one-shot is a voice (`Audio.Voices`) the mix starts and sets each tick; the client plays them (`horizons.wilds.client.audio`: `EngineVoices`, `Seek`, `Echo`). Beds are static sounds, not streams: see `EngineVoices` |
| `render.rs` | `horizons.wilds.client.render.Render` + one class per pass (`WaterLook`, `Sea`, `River`, `MotesPass`, `SlagPass`, `FloraPass`, `Shimmer`) | `WorldDrawn` calls them |
| `data/*.wgsl` | `src/main/resources/assets/wilds/shaders/core/*.fsh|vsh`, includes in `shaders/include/*.glsl` | GLSL 330, as vanilla's |
| `lib.rs` | `horizons.wilds.Wilds` (the `State`, the tick and the frame, no Minecraft client classes; the game through `Wilds.Host`) + `horizons.wilds.client.WildsClient` (hooks, commands, settings in `config/wilds.properties`) and `WildsHost` | ported (`LibCheck`; the undergrowth's `plant`, `FloraCheck`). Not ported: `engine_check`, and Horizon's own hooks (its chunk-change list is `ClientLevelMixin`). The slag's map is made by `client.slag.SlagMaps`, the water's by `client.WaterMaps`, as `frame` asks |
| `engine_check.rs`, `watch.rs` | not ported | |

Within a class keep the Rust's function and field names in camelCase, its constants in UPPER_SNAKE, and its order.
`f32` is `float`, `f64` is `double`, `u8`/`u16` are `int` masked as Rust wraps (say so where it matters), `[f32; 4]`
is `float[]` (or a record when it has named fields), `Option<T>` is a nullable or `Optional` (be consistent inside a
class), `Vec<T>` is an array or `ArrayList`. Each class's javadoc names the Rust file it ports. Comments: carry the
Rust's comments over, in plain English.

## Source sets

- `src/main/java`: everything that does not need the Minecraft *client* (the maths, the maps, the place, the
  soundscape's logic). It may use common Minecraft classes, but the more of it is pure Java, the more of it the
  headless check can test. Rust traits that stand for the game (`scan::World`, `motes::Terrain`) stay interfaces
  here.
- `src/client/java`: what reads the client (`ClientLevel`, the camera, the sound manager, rendering), implementing
  those interfaces.
- `src/headless/java`: the checks run by every build (`:wilds:headlessCheck`, in `java\test.ps1`). Port each Rust
  module's `#[cfg(test)]` tests as a `horizons.wilds.headless.<Module>Check` with a `static void run(Report r)`
  (see `SwayCheck` for the style) and add one line for it in `HeadlessCheck`. Where a Rust test checks numbers, check
  the same numbers. Tests that need a GPU or the game are for the client gametest instead.
- `src/gametest/java`: client gametests (open a window; `gradlew :wilds:runClientGameTest -PwildsTests=water`).

## Building and checking

```powershell
. .\java\env.ps1
.\java\gradlew.bat -p java :wilds:build --console=plain      # compiles everything and runs the headless check
.\java\gradlew.bat -p java --stop                            # when done
```

Never run the game's client for play. Never edit the Rust tree. No downloads beyond Gradle's own. Never push. Commit
on your own branch with plain-English messages ending in
`Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
