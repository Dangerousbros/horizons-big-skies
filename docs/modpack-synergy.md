# Modpack synergy: Ranges, Big Skies, Horizon Wilds and Natural Lighting on one Nightly

Branch `claude/modpack-synergy`. Everything here runs on the official Horizon Nightly 2026-11-08 (`fdc87ae`), built
from the read-only source `horizon-native-work/src-fdc87ae`. Nothing is pushed or merged.

## 1. How each mod builds today

| Mod | Kind | Build | What it puts in the game |
| --- | --- | --- | --- |
| **Ranges** | mixin bundle | `ranges/tools/build_native.py --bundle DIR` | `continents.rs` into `horizon-core` (`horizon_core::ranges_continents`, pub), `terrain.rs` into `horizon-world`, `flow.rs` into `horizon-client-render`, `glue.rs` into `horizon-client`'s `game` module; 24 injections (14 raw targets in worldgen and the far terrain, the rest catalog hooks). |
| **Big Skies** | mixin bundle + `[[crate]]` | `skies/tools/build_native.py --bundle DIR` | the mod's own code (`skies/mod/src`, unchanged) as the crate `horizon-skies` on a native SDK; `glue.rs` into `game`, `post.rs` into `horizon-client-render`; 15 catalog hooks plus a HEAD on `Renderer::render`. |
| **Horizon Wilds** | trait mod (`[api]`) | `horizon-wilds/tools/build.py` | a crate (`mod-wilds`) that implements `mod_api::Hooks` and `RenderHooks`; no injections, nothing in the game's source. |
| **Natural Lighting** | shader pack (API 0.1) | none: a folder in `shaderpacks/` | reads `frame.mods[0..2]` (Skies) and could read `[4..5]` (Wilds). Applies on the Nightly as it is. |

The terrain session builds a client by hand, not with the launcher: `horizon-mixins apply --workspace src-fdc87ae
--mods DIR --out stage-features`, then `cargo build --profile fast -p horizon-client` in the stage with the target
`stage-features-target`. That path has no trait mods: the launcher links `[api]` packages itself
(`launcher/src/native_mods/api.rs`): it strips `[api]` and `[dependencies]` from the manifests before
horizon-mixins, copies each package to `native-api/<id>`, writes a generated executable `crates/native-game`
(package `horizon-native-game`, bin `horizon-client`, calling each `hooks()` in dependency order), adds both to the
workspace, runs `cargo metadata --offline` to put the path packages in the lock, and builds `-p horizon-native-game`.
`tools/build_modpack.py` (below) does the same steps on the shared stage, so one cache serves both kinds of build.

## 2. Where they could clash

| Area | Ranges | Skies | Wilds | Verdict |
| --- | --- | --- | --- | --- |
| Raw mixin targets | worldgen, far terrain, mesher | `Renderer::render` HEAD | none | no overlap |
| Catalog hooks | tick, mods, commands, net, level hooks | the same, plus frame, world_drawn, render_needs, shader_params | trait: tick, frame, render, shader_params, settings | catalog hooks call every mod (mixins first, then trait mods): no clash |
| Mod messages | `ranges:hello`/`ranges:map` | `skies:work`/`skies:answer` | none | every mod hears every message; each checks its channel |
| Render passes | none | `world_drawn`: the sky, clouds, fog, rain (a post pass over the world) | `world_drawn`: shimmer, undergrowth, motes | **order matters**: catalog mixins (Skies) run before trait render hooks (Wilds), so Wilds' plants and motes draw over Skies' fog and haze. Wilds' passes read the scene depth, not Skies' fog, so distant motes would sit in front of fog. Fixed: with Skies' fog round the player, Wilds fades its far motes and draws its undergrowth less far (see 4). |
| `frame.mods` | – | `[0..2]` | `[4..5]` | disjoint |
| Sound | none | thunder as vanilla's `entity.lightning_bolt.thunder` events at the strike, delayed by distance | its own cpal stream: recorded beds and one-shots (`data/sounds`, CC0), nothing synthesised | Wilds must not add thunder (it would double Skies'). Vanilla's rain sounds play under both (Skies syncs vanilla's weather). |
| Sky and fog | none | its own sky and fog: the game's Clouds, Fog and Weather options off | none | Natural Lighting fogs by the game's fog colours when Skies is absent; with Skies it reads `mods[1].w == 1`. |
| Vanilla thunderstorms | – | `weather thunder` when a storm is overhead | – | vanilla then strikes its own random lightning with its own thunder too: noted, not changed (it is gameplay: fires, charged creepers). |

## 3. Can native mods share state on the Nightly?

Yes, through the official route for trait mods: **`[dependencies]` between `[api]` packages**
(`docs/native-mods.md`, "Dependencies between trait mods"). An optional dependency gets a Cargo feature named after
the mod id, on only when that mod is installed, so a mod can call another's public functions under
`#[cfg(feature = "ranges")]` and still build alone. Only `[api]` packages can take part, and only `[api]` packages
and `horizon-client`'s library (which holds the `game` module that mixin modules go into) can see each other.

What doesn't work: a mixin module naming another mod's module (it fails to compile when that mod is absent; mixin
bundles have no conditional modules), a mixin `[[crate]]` depending on the game (Cargo cycle), an `[api]` package
naming `horizon_core` directly (not a dependency it may declare; reached through re-exports instead).

**The bridge** (the smallest that works both alone and together):

- **Ranges** gains a thin `[api]` package (`ranges/native/api`, crate `mod-ranges`). Its `hooks()` does nothing; it
  publishes `ranges::senses(x, z)` (what the map says round a place), `ranges::cells(key, grid)` (a grid of land
  summed up cell by cell) and `ranges::geyser(host, vent, seconds)` (how hard a geyser plays now), answered
  by a worker thread of its own (a tile can take seconds to build the first time; nothing waits on it). The work is in
  `continents/senses.rs` (in `horizon-core`, testable in the preview), reached through `pub use` in Ranges'
  glue, whose module is now `pub`.
- **Big Skies** gains a thin `[api]` package (`skies/native/api`, crate `mod-big-skies`) with an optional
  dependency on `ranges`. Under `cfg(feature = "ranges")` its window tick reads the grids the mod asks for (its
  climate cells and the valley floors round the player), the vents and the falls, and puts them into the mod's
  native SDK (`world::put_land`; the glue module is `pub` and re-exports the SDK as `skies_glue::sdk`). It
  publishes `big_skies::weather()`: the wind, rain, snow, storm, cloud, fog and the thunder lately played round the
  player, for Wilds.
- **Wilds** declares optional dependencies on `ranges` and `big_skies` and reads both behind their features.

**One clock for the geysers.** The game erupts a geyser by its potent sulfur block (`PotentSulfurBlockEntity`): a
dormant block counts down `10 * (water - 1)` plus 15 to 30 seconds (the same draw each time, from the level seed and
the block's place), turns `erupting` for `water - 1` plus 1 or 2 seconds, and back. Ranges builds each geyser with its
sulfur under three blocks of water (`geothermal.rs`, `Form::Geyser`), so one plays for 3 to 4 seconds about every 35
to 50. The countdown runs only while the block's chunk ticks and starts where its chunk was loaded, so it can't be
worked out from the game time and the place. `ranges::geyser` therefore reads the block itself (`Host::block_property`,
`potent_sulfur_state`), on the window, and keeps one watch for the pack (`senses::Geysers`): the sky's column and
Wilds' roar rise in a second and a half as the block turns `erupting`, hold while it plays, fall over four seconds
and leave a twenty-second tail of steam. Out of view (the block not loaded) a geyser only simmers: the small plume and
its pool's hiss. A steady geyser (lava under it, `continuous`) always plays.

**One copy of the shared state.** Each mod's state lives once in the combined game: `Cargo.lock` holds one
`mod-ranges`, `mod-big-skies`, `mod-wilds`, `horizon-skies` (Big Skies' own code and its SDK) and `horizon-client`,
and `cargo tree -d` in the stage lists no horizon or mod crate twice (only third-party ones such as `windows` and
`bitflags`). Big Skies' glue tick (a catalog mixin) and the trait mods' `tick` run in the same `native_tick`, glue
first, on the window thread, so the land the bridge puts into the SDK's thread-local state is the mod's next tick.
`tools/modpack/tests/pack_shared_state.rs` (`build_modpack.py --test`) checks it in the crates the game links: Ranges'
reader answers, the bridge hands it to Big Skies' SDK, Big Skies' published weather and the land reach Wilds' inputs,
and a geyser block's eruption is the same for the sky and the ambience; with any of them a second copy, one side
reads nothing and the test fails.

Without Ranges, Skies reads the biomes as before; without Skies, Wilds runs its own wind and reads vanilla's weather;
without either, Wilds is as it was.

## 4. What each synergy uses

| Synergy | From | Into | Where |
|---|---|---|---|
| Clear skies and dust haze over deserts and salt flats | `Cell.arid`, `Senses.aridity` | Skies' background cloud cut by aridity; the shader's haze from hot dry air; Wilds' dust and shimmer | `skies/mod/src/sim.rs`, `skies.wgsl` `dust()`, Wilds `env.rs` |
| Orographic cloud and rain, rain shadows | `Cell.mean/high` (the climate grid, 14 km round) | Skies' lift upwind 3 km: more cloud, lower bases and a cap cloud on the windward side, drier in the lee | `sim.rs` `Climate::lift`, raster |
| Snow where the land's snow lies | `Cell.snow_line` | Skies' freezing level | `sim.rs` `freeze_over` |
| Valley fog and mist in troughs and fjords | the floors grid (128-block cells, 8 km) | the shader's fog on each valley's own floor, level across it; low mist in the deep troughs on damp days | `land.rs` `write_floors`, `skies.wgsl` `valley_fog` |
| Sea fog on cold coasts | `Cell.sea`, `temperature` | sea fog on about one fair morning in three | `land.rs` `sea_fog_amount` |
| Steam plumes, geysers | `Senses.vents`, `ranges::geyser` (the game's geyser block) | the shader's plumes to 4.5 km, leaning downwind, a geyser's column as its block erupts; Wilds' hiss, bubbles, roar (and a recorded burst as each column goes up) and steam motes with it | `skies.wgsl` `steam_plumes`, Wilds `lib.rs` `read_land` |
| Waterfall spray and rainbows | `Senses.falls` | Skies' falls mist beyond the blocks it reads; Wilds' falls roar from out of sight | `falls.rs` `write_with`, Wilds `soundscape.rs` |
| Rivers by size, surf on cliffs | `Senses.streams` (drained area, width), `cliffs`, `sea_dir` | Wilds' river roar and surf on rock, panned and dulled with distance | Wilds `synth.rs` `Sampled` |
| Wind on ridges and glaciers, ice | `exposure`, `ice`, `on_ice` | Wilds' wind moaning on crests, ice fracturing and calving far off, spindrift | Wilds `env.rs`, `synth.rs`, `motes.rs` |
| Wilds' wind from Skies' | `weather().wind`, `wind_speed` | Wilds' plants, motes and wind sound bend to the clouds' wind | Wilds `env::sky_wind` |
| Thunder | `weather().thunder` | Skies plays every clap (vanilla's sound); Wilds plays none and hushes its birds after a near one | Wilds `read_sky` |
| Rain on leaves vs rock | `weather().rain`, `snow`; Wilds' canopy scan | rain on the canopy, rain on bare rock (rain on a stone floor), vanilla's rain under both; Big Skies' snow drives a blizzard | Wilds `synth.rs` `Sampled`, `soundscape.rs` |
| Fog fades the near detail | `weather().fog`, `sea_fog` | Wilds' far motes fade, its undergrowth draws less far | Wilds `lib.rs` `frame` |

Loudness: Wilds' preview test `the_pack_layers_are_balanced_with_the_rest` renders each new layer at full and
checks it against a waterfall up close (the loudest layer before), and everything at once under full scale.

`tools/build_modpack.py` builds the three together as the launcher would (`--probe` adds Ranges' features_probe,
`--test` the pack's own test, `--frames DIR` offscreen frames of Big Skies' pass over Ranges' ground
(`tools/modpack/examples/skies_frames.rs`: the real bridge, Big Skies run headless, the game's `ModPost` over a
raycast stand-in scene), `--install DIR` copies the game into a playtest folder).

Natural Lighting goes with it unchanged: it draws no sky of its own (its sunrays, bloom and grade run after Big
Skies' pass, and it takes Skies' sky colours and light from `frame.mods`), so the two don't fight over the sky. The
playtest home has it in `shaderpacks/natural-lighting`, picked in `horizon-graphics.txt`
(`pickedShaderPack:horizon:natural_lighting`). See `ranges-playtest-5/CHECKLIST.txt` (MODPACK) for where
to see each in game.

## 5. Finding a stall from the log

Each mod writes a line as it starts (`[mod ranges] the pack's face is on…`, `[mod big_skies] … on`, `[mod wilds] 0.1.0
on …`, and `[mod wilds] the soundscape plays on <device>` once its stream is open). A watch (`watch.rs`, the same few
lines in Ranges' `[api]`, Big Skies' glue and Wilds, each its own) is silent while all is well and writes:

- `[<mod> watch] still in <hook> after N s` when one of that mod's hooks (Wilds' tick, frame and drawing, Big Skies'
  tick and frame, the sky's bridge to Ranges) has run a second or more, then `… came back` when it ends;
- `[ranges watch] no frame or tick for N s (…): the game's loop is held` when neither a window tick nor a frame has
  come for three seconds in a world (a paused game still draws frames; a minimised window stops both), with whatever
  pack hook was running then, or "no hook of this mod's" when none was.

Ranges' reader also logs a read that took a second or more (`[mod ranges] a climate grid round X Z read in N s (off
the game's threads)`): the first time round a new place it builds the map's tiles, about 3 s each. Big Skies'
climate grid reaches 14 km, so at a new world's spawn the reader builds the eight tiles round the first (about 25 s,
measured at the playtest's spawn on seed 20261112), beside the game's own worldgen. It never waits on the game's
threads, nor they on it, except where both want the same tile at once.

The playtest folder's `pack.cmd` switches each part off for a try (`pack.cmd skies|wilds|light|all off|on`), and
`play.cmd -RangesOnly` starts the Ranges-only build in `pending\` on the same world.
