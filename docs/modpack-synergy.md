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
| Render passes | none | `world_drawn`: the sky, clouds, fog, rain (a post pass over the world) | `world_drawn`: shimmer, undergrowth, motes | **order matters**: catalog mixins (Skies) run before trait render hooks (Wilds), so Wilds' plants and motes draw over Skies' fog and haze. Wilds' passes read the scene depth, not Skies' fog, so distant motes would sit in front of fog. Fixed: Wilds now fades its motes and plants with Skies' fog (see 4). |
| `frame.mods` | – | `[0..2]` | `[4..5]` | disjoint |
| Sound | none | thunder as vanilla's `entity.lightning_bolt.thunder` events at the strike, delayed by distance | its own cpal stream, synthesised | Wilds must not add thunder (it would double Skies'). Vanilla's rain sounds play under both (Skies syncs vanilla's weather). |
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
  publishes `ranges::senses(x, z)` and `ranges::climate(...)`: what the map says round a place, answered by a
  worker thread of its own (a tile can take seconds to build the first time; nothing waits on it). The work is in
  `continents/senses.rs` (in `horizon-core`, testable in the preview), reached through `pub use` in Ranges'
  glue, whose module is now `pub`.
- **Big Skies** gains a thin `[api]` package (`skies/native/api`, crate `mod-big-skies`) with an optional
  dependency on `ranges`. Under `cfg(feature = "ranges")` it hands the glue a terrain provider (a slot the glue
  owns, `skies_glue::TERRAIN`), and it publishes `big_skies::weather()`: the wind, rain, snow, cloud, fog and the
  latest strikes round the player, for Wilds.
- **Wilds** declares optional dependencies on `ranges` and `big_skies` and reads both behind their features.

Without Ranges, Skies reads the biomes as before; without Skies, Wilds runs its own wind and reads vanilla's weather;
without either, Wilds is as it was.

## 4. What each synergy uses

See the sections below as they land, and `ranges-playtest-5/CHECKLIST.txt` (MODPACK) for where to see each in game.
